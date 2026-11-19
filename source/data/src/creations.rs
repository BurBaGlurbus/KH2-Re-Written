//! New things a mod adds to the game with the Creator Kit
//! (docs/creator-kit.md): so far, attacks. A creation names what it is
//! modelled on and what differs; this module picks free numbers for it in
//! the installed game and writes the rows and motion slots the game reads.
//! [rewrite design: the original has no such tool]
//!
//! What an attack is in the game's files, as the rewrite reads them:
//! - a `ptya` record in `00battle.bin` chooses it (0x44 bytes: its id, the
//!   flags and bands that say when, the motion's number);
//! - the motion is a group of four slots in the character's motion set
//!   (`motion::motion_set_index`), each a BAR holding the motion and its
//!   triggers;
//! - the same slots of the weapon's motion set carry the hit windows:
//!   range trigger 10, start frame, end frame, `[attack row, shape]`;
//! - an `atkp` row in `00battle.bin` holds the damage.
//!
//! A created attack copies an existing motion into a new motion number in
//! both sets, rewrites the weapon copy's hit windows to new `atkp` rows
//! (copies of existing ones with the recipe's changes), and inserts a
//! `ptya` record modelled on an existing one. Numbers are taken after the
//! installed game's highest, in the order the creations are listed, so the
//! same mods always get the same numbers.
use crate::bar::{self, BarData, BarItem};
use crate::motion_trigger::{self, RangeTrigger};
use std::io;
use std::sync::OnceLock;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// A `ptya` record's size, and an `atkp` row's.
const RECORD: usize = 0x44;
const ATTACK_ROW: usize = 48;
/// The range trigger that opens a hit window.
const HIT_TRIGGER: u8 = 10;
/// BAR entry type of a motion slot.
const ANB: u16 = 17;
/// `ptya` record flags.
const FLAG_AIR: u32 = 1;
const FLAG_FINISHER: u32 = 4;

/// One hit window of a created attack.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// First and last frame of the window.
    pub frames: [i16; 2],
    /// The existing attack row it is a copy of.
    pub like: u16,
    pub power: Option<u16>,
    pub element: Option<u8>,
}

/// One attack a mod adds.
#[derive(Debug, Clone, PartialEq)]
pub struct AttackCreation {
    /// For messages: the mod and the recipe.
    pub name: String,
    /// The game's path of the file with `ptya` and `atkp` (`00battle.bin`).
    pub battle_file: String,
    /// The character's motion set and the weapon's.
    pub body_set: String,
    pub weapon_set: String,
    /// The character's `ptya` set (the pointer slot).
    pub record_set: usize,
    /// The existing motion it plays a copy of.
    pub animation: u16,
    /// The existing record (by id) whose conditions it copies, and before
    /// which it is placed, so it is chosen first where both fit.
    pub like_record: u8,
    pub air: Option<bool>,
    pub finisher: Option<bool>,
    /// The band of distances to the target.
    pub distance: Option<[f32; 2]>,
    pub hits: Vec<Hit>,
}

// (Its numbers are plain values read from a recipe.)
impl Eq for AttackCreation {}

/// The numbers given to one creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbers {
    pub motion: u16,
    pub record: u8,
    /// One attack row id per hit.
    pub attacks: Vec<u16>,
}

/// Every creation of the enabled mods, numbered together.
#[derive(Debug, Default)]
pub struct Set {
    pub attacks: Vec<AttackCreation>,
    numbers: OnceLock<Result<Vec<Numbers>, String>>,
}

fn word(bytes: &[u8], at: usize) -> io::Result<u32> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| invalid("the table is cut short"))
}

/// The payload of the BAR entry named `name` in `archive`.
fn entry<'a>(archive: &'a bar::Bar, name: &[u8; 4]) -> io::Result<&'a [u8]> {
    archive
        .items
        .iter()
        .find_map(|item| match &item.data {
            BarData::Bytes(bytes) if item.name_bytes == *name => Some(bytes.as_slice()),
            _ => None,
        })
        .ok_or_else(|| {
            invalid(format!(
                "no \"{}\" table in the file",
                String::from_utf8_lossy(name).trim_end_matches('\0')
            ))
        })
}

/// Where set `set` of a `ptya` table starts, and its record count.
fn record_set(ptya: &[u8], set: usize) -> io::Result<(usize, usize)> {
    let count = word(ptya, 4)? as usize;
    if set >= count {
        return Err(invalid(format!("the game has no attack set {set}")));
    }
    let offset = word(ptya, 8 + set * 4)? as usize;
    let records = word(ptya, offset)? as usize;
    if records > 1024 || offset + 4 + records * RECORD > ptya.len() {
        return Err(invalid("an attack set runs past its table"));
    }
    Ok((offset, records))
}

/// The ids of the records of set `set`, in order.
fn record_ids(ptya: &[u8], set: usize) -> io::Result<Vec<u8>> {
    let (offset, records) = record_set(ptya, set)?;
    Ok((0..records)
        .map(|i| ptya[offset + 4 + i * RECORD])
        .collect())
}

/// `ptya` with `record` inserted in set `set` before the record at
/// `index`: the set's count grows and every set stored after it moves.
fn insert_record(
    ptya: &[u8],
    set: usize,
    index: usize,
    record: &[u8; RECORD],
) -> io::Result<Vec<u8>> {
    let (offset, records) = record_set(ptya, set)?;
    let at = offset + 4 + index.min(records) * RECORD;
    let mut out = Vec::with_capacity(ptya.len() + RECORD);
    out.extend(&ptya[..at]);
    out.extend(record);
    out.extend(&ptya[at..]);
    out[offset..offset + 4].copy_from_slice(&(records as u32 + 1).to_le_bytes());
    let pointers = word(ptya, 4)? as usize;
    for i in 0..pointers {
        let slot = 8 + i * 4;
        let pointer = word(ptya, slot)? as usize;
        if pointer > offset {
            out[slot..slot + 4].copy_from_slice(&((pointer + RECORD) as u32).to_le_bytes());
        }
    }
    Ok(out)
}

/// The rows of an `atkp` table: where they start, how many, and the
/// highest row id.
fn attack_rows(atkp: &[u8]) -> io::Result<(usize, u16)> {
    let count = word(atkp, 4)? as usize;
    if 8 + count * ATTACK_ROW > atkp.len() {
        return Err(invalid("the attack table's count runs past its end"));
    }
    let highest = (0..count)
        .map(|i| u16::from_le_bytes([atkp[8 + i * ATTACK_ROW + 2], atkp[8 + i * ATTACK_ROW + 3]]))
        .max()
        .unwrap_or(0);
    Ok((count, highest))
}

/// `atkp` with a copy of every row of attack `like` added under the id
/// `id`, with the hit's changes.
fn add_attack(atkp: &[u8], hit: &Hit, id: u16) -> io::Result<Vec<u8>> {
    let (count, _) = attack_rows(atkp)?;
    let end = 8 + count * ATTACK_ROW;
    let mut rows: Vec<u8> = Vec::new();
    for row in atkp[8..end].as_chunks::<ATTACK_ROW>().0 {
        if u16::from_le_bytes([row[2], row[3]]) != hit.like {
            continue;
        }
        let mut new = row.to_vec();
        new[2..4].copy_from_slice(&id.to_le_bytes());
        if let Some(power) = hit.power {
            new[6..8].copy_from_slice(&power.to_le_bytes());
        }
        if let Some(element) = hit.element {
            new[9] = element;
        }
        rows.extend(new);
    }
    if rows.is_empty() {
        return Err(invalid(format!("the game has no attack row {}", hit.like)));
    }
    let added = rows.len() / ATTACK_ROW;
    let mut out = Vec::with_capacity(atkp.len() + rows.len());
    out.extend(&atkp[..end]);
    out.extend(rows);
    // (The names OpenKH calls the table's end bytes stay after the rows.)
    out.extend(&atkp[end..]);
    out[4..8].copy_from_slice(&((count + added) as u32).to_le_bytes());
    Ok(out)
}

/// How many motion numbers a motion set holds (four slots each).
fn motion_count(set: &[u8]) -> io::Result<usize> {
    Ok(bar::read_bar(set)?.entries.len().div_ceil(4))
}

/// The motion set with motion `from`'s four slots copied to motion `to`,
/// each filled slot passed through `edit`.
fn copy_motion(
    set: &[u8],
    from: u16,
    to: u16,
    edit: &dyn Fn(&[u8]) -> io::Result<Vec<u8>>,
) -> io::Result<Vec<u8>> {
    let mut archive = bar::parse_bar(set)?;
    let (from, to) = (usize::from(from) * 4, usize::from(to) * 4);
    if from + 4 > archive.items.len().next_multiple_of(4) {
        return Err(invalid(format!(
            "the motion set has no motion {}",
            from / 4
        )));
    }
    let empty = || BarItem {
        entry_type: ANB,
        index: 1,
        name_bytes: *b"DUMM",
        data: BarData::Bytes(Vec::new()),
    };
    while archive.items.len() < to + 4 {
        archive.items.push(empty());
    }
    let mut filled = 0;
    for slot in 0..4 {
        let mut item = archive
            .items
            .get(from + slot)
            .cloned()
            .unwrap_or_else(empty);
        if let BarData::Bytes(bytes) = &item.data
            && !bytes.is_empty()
        {
            item.data = BarData::Bytes(edit(bytes)?);
            filled += 1;
        }
        archive.items[to + slot] = item;
    }
    if filled == 0 {
        return Err(invalid(format!(
            "motion {} is empty in the motion set",
            from / 4
        )));
    }
    // New slots: the recorded layout no longer holds them.
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

/// A weapon motion slot with its hit windows replaced by `hits` (each with
/// its attack row's id); a window's second number, the attack shape, is
/// the first old window's.
fn retime_hits(slot: &[u8], hits: &[(&Hit, u16)]) -> io::Result<Vec<u8>> {
    let mut archive = bar::parse_bar(slot)?;
    let triggers = archive
        .items
        .iter_mut()
        .find(|item| {
            item.entry_type == 16 && matches!(&item.data, BarData::Bytes(b) if !b.is_empty())
        })
        .ok_or_else(|| invalid("the weapon's motion has no hit timing to model on"))?;
    let BarData::Bytes(bytes) = &triggers.data else {
        unreachable!("found by its bytes")
    };
    let mut table = motion_trigger::read(bytes)?;
    let shape = table
        .ranges
        .iter()
        .find(|r| r.trigger == HIT_TRIGGER)
        .and_then(|r| r.parameters.get(1).copied())
        .unwrap_or(0);
    table.ranges.retain(|r| r.trigger != HIT_TRIGGER);
    for (i, (hit, id)) in hits.iter().enumerate() {
        table.ranges.insert(
            i,
            RangeTrigger {
                start_frame: hit.frames[0],
                end_frame: hit.frames[1],
                trigger: HIT_TRIGGER,
                parameters: vec![*id as i16, shape],
            },
        );
    }
    triggers.data = BarData::Bytes(motion_trigger::write(&table));
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

impl Set {
    pub fn new(attacks: Vec<AttackCreation>) -> Self {
        Self {
            attacks,
            numbers: OnceLock::new(),
        }
    }

    /// The game files the creations change.
    pub fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for a in &self.attacks {
            for path in [&a.battle_file, &a.body_set, &a.weapon_set] {
                if !files.contains(path) {
                    files.push(path.clone());
                }
            }
        }
        files
    }

    /// Gives every creation its numbers from the installed game's files
    /// (`read`: a file by its path), once; later calls return the same.
    pub fn number(&self, read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> Result<&[Numbers], String> {
        self.numbers
            .get_or_init(|| self.pick(read).map_err(|e| e.to_string()))
            .as_deref()
            .map_err(Clone::clone)
    }

    fn pick(&self, read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<Vec<Numbers>> {
        let mut next_motion = 0usize;
        let mut next_attack = 0u16;
        let mut seen: Vec<&str> = Vec::new();
        // (set, ids in use)
        let mut records: Vec<((String, usize), Vec<u8>)> = Vec::new();
        for a in &self.attacks {
            for set in [&a.body_set, &a.weapon_set] {
                if !seen.contains(&set.as_str()) {
                    seen.push(set);
                    next_motion = next_motion.max(motion_count(&read(set)?)?);
                }
            }
            if !seen.contains(&a.battle_file.as_str()) {
                seen.push(&a.battle_file);
                let battle = bar::parse_bar(&read(&a.battle_file)?)?;
                next_attack = next_attack.max(attack_rows(entry(&battle, b"atkp")?)?.1 + 1);
            }
            let key = (a.battle_file.clone(), a.record_set);
            if !records.iter().any(|(k, _)| *k == key) {
                let battle = bar::parse_bar(&read(&a.battle_file)?)?;
                records.push((key, record_ids(entry(&battle, b"ptya")?, a.record_set)?));
            }
        }
        let mut out = Vec::with_capacity(self.attacks.len());
        for a in &self.attacks {
            let motion = u16::try_from(next_motion)
                .ok()
                .filter(|m| *m < 4000)
                .ok_or_else(|| invalid("no motion number is left"))?;
            next_motion += 1;
            let ids = &mut records
                .iter_mut()
                .find(|(k, _)| k.0 == a.battle_file && k.1 == a.record_set)
                .expect("listed above")
                .1;
            let record = (0..=u8::MAX)
                .rev()
                .take_while(|id| !ids.contains(id))
                .last()
                .ok_or_else(|| invalid(format!("{}: no attack id is left in the set", a.name)))?;
            ids.push(record);
            let mut attacks = Vec::with_capacity(a.hits.len());
            for _ in &a.hits {
                attacks.push(next_attack);
                next_attack = next_attack
                    .checked_add(1)
                    .ok_or_else(|| invalid("no attack row id is left"))?;
            }
            out.push(Numbers {
                motion,
                record,
                attacks,
            });
        }
        Ok(out)
    }

    /// The game file at `path` (`old`: its bytes as read, other mods'
    /// changes included) with every creation's part in it added.
    pub fn apply(
        &self,
        path: &str,
        old: &[u8],
        read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
    ) -> io::Result<Vec<u8>> {
        let numbers = self.number(read).map_err(invalid)?;
        let mut out = old.to_vec();
        for (a, n) in self.attacks.iter().zip(numbers) {
            let named = |e: io::Error| invalid(format!("{}: {e}", a.name));
            if path == a.battle_file {
                out = battle_with(&out, a, n).map_err(named)?;
            }
            if path == a.body_set {
                out = copy_motion(&out, a.animation, n.motion, &|slot| Ok(slot.to_vec()))
                    .map_err(named)?;
            }
            if path == a.weapon_set {
                let hits: Vec<(&Hit, u16)> = a.hits.iter().zip(n.attacks.iter().copied()).collect();
                out = copy_motion(&out, a.animation, n.motion, &|slot| {
                    retime_hits(slot, &hits)
                })
                .map_err(named)?;
            }
        }
        Ok(out)
    }
}

/// `00battle.bin` with the creation's attack rows and its record.
fn battle_with(battle: &[u8], a: &AttackCreation, n: &Numbers) -> io::Result<Vec<u8>> {
    let mut archive = bar::parse_bar(battle)?;
    let mut atkp = entry(&archive, b"atkp")?.to_vec();
    for (hit, id) in a.hits.iter().zip(&n.attacks) {
        atkp = add_attack(&atkp, hit, *id)?;
    }
    let ptya = entry(&archive, b"ptya")?.to_vec();
    let ids = record_ids(&ptya, a.record_set)?;
    let index = ids
        .iter()
        .position(|id| *id == a.like_record)
        .ok_or_else(|| invalid(format!("the set has no attack {}", a.like_record)))?;
    let (offset, _) = record_set(&ptya, a.record_set)?;
    let at = offset + 4 + index * RECORD;
    let mut record: [u8; RECORD] = ptya[at..at + RECORD].try_into().unwrap();
    record[0] = n.record;
    // No stand-in record, the new motion, no ability needed.
    record[2] = 0xff;
    record[8..10].copy_from_slice(&n.motion.to_le_bytes());
    record[0x40..0x42].copy_from_slice(&0u16.to_le_bytes());
    let mut flags = u32::from_le_bytes(record[4..8].try_into().unwrap());
    for (bit, wanted) in [(FLAG_AIR, a.air), (FLAG_FINISHER, a.finisher)] {
        match wanted {
            Some(true) => flags |= bit,
            Some(false) => flags &= !bit,
            None => {}
        }
    }
    record[4..8].copy_from_slice(&flags.to_le_bytes());
    if let Some([near, far]) = a.distance {
        record[0x20..0x24].copy_from_slice(&near.to_le_bytes());
        record[0x24..0x28].copy_from_slice(&far.to_le_bytes());
    }
    let ptya = insert_record(&ptya, a.record_set, index, &record)?;
    for item in &mut archive.items {
        match &item.name_bytes {
            b"atkp" => item.data = BarData::Bytes(atkp.clone()),
            b"ptya" => item.data = BarData::Bytes(ptya.clone()),
            _ => {}
        }
    }
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}
