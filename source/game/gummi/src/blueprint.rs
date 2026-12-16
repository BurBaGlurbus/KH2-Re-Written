//! Gummi blueprints: the blocks a ship plan uses (`gumimenu/gumiblockdata.bin`,
//! FUN_1405293d0) and the plans the blueprint items name
//! (`gumimenu/<lang>/planinfo.bar`, FUN_14052d070), and the check that gives a
//! blueprint once the stock could build its ship (FUN_140205a40 with
//! FUN_14052d140), at the result's start.
//!
//! The block table is a u32 count, then 0x80 bytes a block:
//! - +0 its id (u16, what plans' ability lists name);
//! - +0xc its cost (i16);
//! - +0x32 the stock item that counts it (i16). Item 1 is the shared pool
//!   that the plain blocks draw from (FUN_140529070(1)).
//!
//! planinfo.bar holds one entry (named "0000"), itself a BAR:
//! - its first "plan" entry pairs each plan id with its entry in that BAR;
//! - the second lists the blueprints, 0x20 bytes each: +0 a kind (0 for the
//!   items the check gives), +2/+4/+6 the plan ids of the ship and its two
//!   Teeny ships (-1 for none), +8 the description, +0xc the item.
//!
//! A plan counts its plain blocks at +8 and its other blocks at +0xa, both
//! kept 4 bytes each from +0xd8's offset, with the block table's index as the
//! first byte. Each block's colour is a byte from +0xe0's offset, indexing a
//! table of 4-byte entries at +0x10. Up to +0xc (at most 12) ability block
//! ids follow from +0xdc's offset, ended by one below 1.
use crate::record::ITEM_COUNTS;

/// The blueprint items FUN_140205a40 checks (FUN_140206040's table).
pub const BLUEPRINTS: std::ops::RangeInclusive<u32> = 0xd2..=0xef;

/// The block whose ability lists count as Teeny ship slots (block +0x32).
const TEENY_SLOT_ITEM: i16 = 0x8f;

/// The items a colour from 0x40 up needs: 0x40 + 8k.. takes item
/// DAT_140600488[k].
const COLOUR_ITEMS: [u32; 8] = [150, 151, 152, 153, 154, 155, 156, 157];

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn i16_at(b: &[u8], at: usize) -> Option<i16> {
    Some(i16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// One record of the block table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub id: u16,
    /// +2: its kind, which keys its `decogumiparam.bin` record.
    pub kind: u16,
    pub cost: i16,
    /// +0x14: the attack a part (the plan's second list) adds in ship
    /// select's stats (FUN_14052dfb0).
    pub attack: i16,
    pub item: i16,
    /// +0x34: the `menuentry.bar` record of its ability icon (the kind-12
    /// ability blocks' ABILITY_ICON*; -1 on the others).
    pub icon: i16,
}

/// `gumimenu/gumiblockdata.bin`'s blocks.
pub fn read_blocks(bytes: &[u8]) -> Option<Vec<Block>> {
    let count = usize::try_from(i32_at(bytes, 0)?).ok()?;
    (0..count)
        .map(|k| {
            let r = bytes.get(4 + k * 0x80..4 + (k + 1) * 0x80)?;
            Some(Block {
                id: u16_at(r, 0)?,
                kind: u16_at(r, 2)?,
                cost: i16_at(r, 0xc)?,
                attack: i16_at(r, 0x14)?,
                item: i16_at(r, 0x32)?,
                icon: i16_at(r, 0x34)?,
            })
        })
        .collect()
}

/// One `gumibattle/decogumiparam.bin` record (FUN_140528c90 finds it by
/// kind; "2i 11s 2c"): the shorts ship select's stats add up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deco {
    pub kind: i32,
    /// The shorts at +4 (HP), +6 (attack), +8, +0xa and +0xc.
    pub stats: [i16; 5],
}

/// One `gumibattle/abilityparam.bin` record (FUN_140206500 loads the file,
/// FUN_1402064c0 finds a record by its id): an ability block's id (its
/// block's +0x32), flags (+4) and the eleven shorts FUN_1401fb8b0 adds into
/// the ship's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ability {
    pub id: i32,
    pub flags: u32,
    /// +8..+0x1c. +8 raises the damage of shot kinds 1, 4 and 9, +0xa of
    /// kinds 2 and 3, +0xc of kind 7 ([`crate::ship::damage_factor`]);
    /// +0x12 is the pick-up reach. The rest go to ship numbers the rewrite
    /// does not use yet.
    pub values: [i16; 11],
}

/// `abilityparam.bin`: a count at +4, then 0x20-byte records from +8.
pub fn read_abilities(bytes: &[u8]) -> Option<Vec<Ability>> {
    let count = usize::try_from(i32_at(bytes, 4)?).ok()?;
    (0..count)
        .map(|k| {
            let r = bytes.get(8 + k * 0x20..8 + (k + 1) * 0x20)?;
            Some(Ability {
                id: i32_at(r, 0)?,
                flags: u32_at(r, 4)?,
                values: std::array::from_fn(|i| i16_at(r, 8 + 2 * i).unwrap_or(0)),
            })
        })
        .collect()
}

/// `decogumiparam.bin`: a count at +4, then records of the file's own
/// size from +8 ((length - 8) / count).
pub fn read_deco(bytes: &[u8]) -> Option<Vec<Deco>> {
    let count = usize::try_from(i32_at(bytes, 4)?).ok()?;
    let size = bytes.len().checked_sub(8)?.checked_div(count)?;
    if size < 0xe {
        return None;
    }
    (0..count)
        .map(|k| {
            let r = bytes.get(8 + k * size..8 + (k + 1) * size)?;
            Some(Deco {
                kind: i32_at(r, 0)?,
                stats: std::array::from_fn(|i| i16_at(r, 4 + 2 * i).unwrap_or(0)),
            })
        })
        .collect()
}

/// The block of id `id` (FUN_140528fb0); the table's first when none has it.
fn by_id(blocks: &[Block], id: i32) -> Option<&Block> {
    blocks
        .iter()
        .find(|b| i32::from(b.id) == id)
        .or_else(|| blocks.first())
}

/// The stock count of item `item` (FUN_140529070): item 1 is the plain block
/// pool, made of items 1 to 4 (one, five, ten and twenty blocks).
pub fn stock(save: &[u8], item: u32) -> i32 {
    let at = |i: u32| i32::from(save.get(ITEM_COUNTS + i as usize).copied().unwrap_or(0));
    if item == 1 {
        (at(2) + (at(3) + at(4) * 2) * 2) * 5 + at(1)
    } else {
        at(item)
    }
}

/// How many of a block the stock holds (FUN_140529210).
fn held(save: &[u8], block: &Block) -> i32 {
    u32::try_from(block.item).map_or(0, |i| stock(save, i))
}

/// The most characters a plan's name holds: they run from +0x92 to the
/// block offsets at +0xd8.
pub const NAME_CHARS: usize = (0xd8 - 0x92) / 2;
/// The text FUN_14052f180 gives the `k`th name of its table, and the one
/// past the table's 0x39.
pub const NAME_TEXTS: u32 = 0x5486;
const NAME_TEXTS_LISTED: usize = 0x39;
const NAME_TEXT_PAST: u32 = 0x8adc;

/// A plan's name: its count at +0x90 and its characters from +0x92, in the
/// game's character codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShipName {
    pub len: u16,
    pub chars: [u16; NAME_CHARS],
}

impl Default for ShipName {
    fn default() -> Self {
        Self {
            len: 0,
            chars: [0; NAME_CHARS],
        }
    }
}

/// What a ship's name shows (FUN_14052f180).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameText {
    None,
    /// A message id.
    Message(u32),
    /// The name itself as message bytes.
    Bytes(Vec<u8>),
}

impl ShipName {
    /// FUN_14052f180: no name gives no text. In any language but regions 0
    /// and 7 (Japanese; the Steam US build is neither), a name equal to an
    /// entry of the exe's table (`names`: each its count then its
    /// characters, compared up to the entry's end) gives text
    /// [`NAME_TEXTS`] + its index, or 0x8adc past the listed ones. Any
    /// other name is its characters made message bytes (FUN_1403ad8c0):
    /// 0 as 1, codes below 0xe0 plus 0x20, others two bytes,
    /// `((c - 0xe0) >> 8) + 0x19` then `(c - 0xe0) & 0xff`.
    pub fn text(&self, names: &[Vec<u16>]) -> NameText {
        if self.len == 0 {
            return NameText::None;
        }
        let own = std::iter::once(self.len).chain(self.chars.iter().copied());
        let listed = names.iter().position(|entry| {
            !entry.is_empty()
                && entry.len() <= NAME_CHARS + 1
                && entry.iter().copied().eq(own.clone().take(entry.len()))
        });
        if let Some(k) = listed {
            return NameText::Message(if k < NAME_TEXTS_LISTED {
                NAME_TEXTS + k as u32
            } else {
                NAME_TEXT_PAST
            });
        }
        let mut bytes = Vec::new();
        for &c in self.chars.iter().take(usize::from(self.len)) {
            match c {
                0 => bytes.push(1),
                c if c < 0xe0 => bytes.push((c as u8).wrapping_add(0x20)),
                c => {
                    let c = c - 0xe0;
                    bytes.push(((c >> 8) as u8).wrapping_add(0x19));
                    bytes.push(c as u8);
                }
            }
        }
        NameText::Bytes(bytes)
    }
}

/// A ship plan's bytes, as planinfo.bar or a saved ship keeps them.
#[derive(Clone, Copy)]
pub struct Plan<'a>(pub &'a [u8]);

impl Plan<'_> {
    /// The plan's name (+0x90, [`ShipName`]); a count past
    /// [`NAME_CHARS`] keeps the characters that fit.
    pub fn name(&self) -> ShipName {
        let mut name = ShipName {
            len: u16_at(self.0, 0x90).unwrap_or(0),
            ..ShipName::default()
        };
        for (k, c) in name.chars.iter_mut().enumerate() {
            *c = u16_at(self.0, 0x92 + 2 * k).unwrap_or(0);
        }
        name.len = name.len.min(NAME_CHARS as u16);
        name
    }

    /// No plain and no other blocks (+8 and +0xa below 1): ship select
    /// refuses it (FUN_14024f2c0, FUN_140278cb0's tab text).
    pub fn is_empty(&self) -> bool {
        self.plain() == 0 && self.other() == 0
    }

    /// FUN_1402929b0: the ability icons the ship select's box shows, one
    /// per ability block (its +0x34, found by id as FUN_140528fb0 does);
    /// none for an empty plan.
    pub fn ability_icons(&self, blocks: &[Block]) -> Vec<i16> {
        if self.is_empty() {
            return Vec::new();
        }
        self.abilities()
            .into_iter()
            .filter_map(|id| by_id(blocks, id).map(|b| b.icon))
            .collect()
    }

    /// Ship select's five stats, in its rows' order (FUN_14028ac40): HP
    /// (FUN_14052e5d0), attack (FUN_14052dfb0), and the sums of +0xa
    /// (FUN_14052fb30), +0xc (FUN_14052e1f0) and +8 (FUN_14052f960) [U:
    /// what those three measure]. Each block's byte names a block-table
    /// record whose id finds the block (FUN_140528fb0) and whose kind finds
    /// its `decogumiparam` record. HP is 1 with a block of kind 0x269; the
    /// attack takes a part's (second list) from its block's +0x14 instead.
    pub fn stats(&self, blocks: &[Block], deco: &[Deco]) -> [i32; 5] {
        let mut out = [0i32; 5];
        let plain = self.plain();
        let mut one_hp = false;
        for k in 0..plain + self.other() {
            let Some(block) = self
                .block(k)
                .and_then(|i| blocks.get(i))
                .and_then(|b| by_id(blocks, i32::from(b.id)))
            else {
                continue;
            };
            one_hp |= block.kind == 0x269;
            let d = deco
                .iter()
                .find(|d| d.kind == i32::from(block.kind))
                .map_or([0; 5], |d| d.stats.map(i32::from));
            out[0] += d[0];
            out[1] += if k < plain {
                d[1]
            } else {
                i32::from(block.attack)
            };
            out[2] += d[3];
            out[3] += d[4];
            out[4] += d[2];
        }
        if one_hp {
            out[0] = 1;
        }
        out
    }

    fn plain(&self) -> usize {
        i16_at(self.0, 8).map_or(0, |n| n.max(0) as usize)
    }

    fn other(&self) -> usize {
        i16_at(self.0, 0xa).map_or(0, |n| n.max(0) as usize)
    }

    /// Block `k`'s index in the block table.
    fn block(&self, k: usize) -> Option<usize> {
        let at = u32_at(self.0, 0xd8)? as usize;
        self.0.get(at + 4 * k).map(|&b| usize::from(b))
    }

    /// Block `k`'s colour (the table at +0x10 by the byte at +0xe0's
    /// offset).
    fn colour(&self, k: usize) -> Option<i16> {
        let at = u32_at(self.0, 0xe0)? as usize;
        let c = usize::from(*self.0.get(at + k)?);
        i16_at(self.0, 0x10 + c * 4)
    }

    /// FUN_1401fb8b0's loop over the ship's ability blocks: each block's
    /// ability id (FUN_14052de00: the block's +0x32) finds its
    /// `abilityparam` record, whose shorts are added up. An id with no
    /// record adds nothing (FUN_1402064c0 leaves its zeroed copy).
    pub fn ability_sums(&self, blocks: &[Block], abilities: &[Ability]) -> [i32; 11] {
        let mut out = [0i32; 11];
        for id in self.abilities() {
            let Some(block) = by_id(blocks, id) else {
                continue;
            };
            if let Some(a) = abilities.iter().find(|a| a.id == i32::from(block.item)) {
                for (o, v) in out.iter_mut().zip(a.values) {
                    *o += i32::from(v);
                }
            }
        }
        out
    }

    /// The `abilityparam` record values of each ability block that has
    /// one, in the order FUN_1401fb8b0 reads them (see
    /// [`crate::ship::AbilityNumbers::from_records`]).
    pub fn ability_records(&self, blocks: &[Block], abilities: &[Ability]) -> Vec<[i16; 11]> {
        self.abilities()
            .into_iter()
            .filter_map(|id| by_id(blocks, id))
            .filter_map(|b| abilities.iter().find(|a| a.id == i32::from(b.item)))
            .map(|a| a.values)
            .collect()
    }

    /// The ability block ids: +0xc's count (taken as 0 outside 0..=12), up
    /// to the first below 1.
    fn abilities(&self) -> Vec<i32> {
        let n = match self.0.get(0xc).map(|&b| b as i8) {
            Some(n @ 0..=12) => n as usize,
            _ => 0,
        };
        let Some(at) = u32_at(self.0, 0xdc) else {
            return Vec::new();
        };
        (0..n)
            .map_while(|k| i32_at(self.0, at as usize + 4 * k).filter(|&id| id >= 1))
            .collect()
    }
}

/// A colour from 0x40 up needs its item (FUN_140529340).
fn colour_held(save: &[u8], colour: i16) -> bool {
    if colour < 0x40 {
        return true;
    }
    let k = (i32::from(colour) - 0x40) >> 3;
    usize::try_from(k)
        .ok()
        .and_then(|k| COLOUR_ITEMS.get(k))
        .is_some_and(|&item| stock(save, item) != 0)
}

/// FUN_1405293b0: the Teeny ship slots, two once item 0xac is held (its
/// flag DAT_1409ba7bc is that item's count in the stock).
pub fn teeny_slots(save: &[u8]) -> i32 {
    if stock(save, 0xac) != 0 { 2 } else { 0 }
}

/// How many of a ship's abilities take a Teeny ship slot (block item 0x8f,
/// FUN_14052de00).
pub fn teeny_used(ship: &Plan, blocks: &[Block]) -> i32 {
    ship.abilities()
        .iter()
        .filter(|&&id| by_id(blocks, id).is_some_and(|b| b.item == TEENY_SLOT_ITEM))
        .count() as i32
}

/// FUN_14052d140 with its last argument 0: whether the stock builds the
/// ship and its Teeny ships.
pub fn buildable(save: &[u8], blocks: &[Block], parts: [Option<Plan>; 3]) -> bool {
    let [Some(ship), teeny1, teeny2] = parts else {
        return false;
    };
    let block_at = |i: usize| blocks.get(i);
    // How many parts to check: with a first Teeny ship, the slots (two with
    // item 0xac) less the ship's slot abilities must leave one, or two when
    // there is a second.
    let mut extra = 0;
    if teeny1.is_some() {
        extra = teeny_slots(save) - teeny_used(&ship, blocks);
        if extra == 2 {
            if teeny2.is_none() {
                extra = 1;
            }
        } else if extra != 1 || teeny2.is_some() {
            return false;
        }
    }
    let parts: Vec<Plan> = [Some(ship), teeny1, teeny2]
        .into_iter()
        .take(extra as usize + 1)
        .collect::<Option<_>>()
        .unwrap_or_default();
    if parts.is_empty() {
        return false;
    }
    // The plain blocks against the pool, the others against their items.
    let pool = stock(save, 1);
    let mut plain = 0;
    let mut counts = vec![0i32; 256];
    for p in &parts {
        plain += p.plain() as i32;
        if pool < plain {
            return false;
        }
        for k in p.plain()..p.plain() + p.other() {
            if let Some(i) = p.block(k) {
                counts[i] += 1;
            }
        }
    }
    for (i, b) in blocks.iter().enumerate().take(256) {
        if held(save, b) < counts[i] {
            return false;
        }
    }
    for (n, p) in parts.iter().enumerate() {
        // The cost cap: the ship's is (item 0xaa + 6) hundreds plus (item
        // 0xaf + 1) hundreds per slot ability; a Teeny ship's (0xaf + 1).
        let teeny_cap = (stock(save, 0xaf) + 1) * 100;
        let cap = if n == 0 {
            let slots = p
                .abilities()
                .iter()
                .filter(|&&id| by_id(blocks, id).is_some_and(|b| b.item == TEENY_SLOT_ITEM))
                .count() as i32;
            (stock(save, 0xaa) + 6) * 100 + slots * teeny_cap
        } else {
            teeny_cap
        };
        let cost: i32 = (0..p.plain() + p.other())
            .filter_map(|k| block_at(p.block(k)?))
            .map(|b| i32::from(b.cost))
            .sum();
        if cap < cost {
            return false;
        }
        if !(0..p.plain() + p.other()).all(|k| p.colour(k).is_none_or(|c| colour_held(save, c))) {
            return false;
        }
        // Each ability as many times as it is listed, and their cost
        // against (item 0xae) x 4 + 8.
        let abilities = p.abilities();
        let mut seen: Vec<(i32, i32)> = Vec::new();
        for &id in &abilities {
            match seen.iter_mut().find(|s| s.0 == id) {
                Some(s) => s.1 += 1,
                None => seen.push((id, 1)),
            }
        }
        for &(id, n) in &seen {
            if by_id(blocks, id).map_or(0, |b| held(save, b)) < n {
                return false;
            }
        }
        let cost: i32 = abilities
            .iter()
            .filter_map(|&id| by_id(blocks, id))
            .map(|b| i32::from(b.cost))
            .sum();
        if stock(save, 0xae) * 4 + 8 < cost {
            return false;
        }
    }
    true
}

/// A BAR's entries as (offset, size).
fn bar_entries(b: &[u8]) -> Option<Vec<(usize, usize)>> {
    if b.get(..3)? != b"BAR" {
        return None;
    }
    let n = usize::try_from(i32_at(b, 4)?).ok()?;
    (0..n)
        .map(|k| {
            let at = 0x10 + k * 0x10;
            Some((u32_at(b, at + 8)? as usize, u32_at(b, at + 12)? as usize))
        })
        .collect()
}

/// One row of planinfo's second "plan" entry: its kind (0: a blueprint's
/// ship and Teeny ships, 1: the 12 ships listed on ship select's second
/// page), plan ids (-1 none; FUN_1405301d0), name text (+8, FUN_140530130
/// with -1) and the item that unlocks it (+0xc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanRow {
    pub kind: i16,
    pub plans: [i16; 3],
    pub text: u32,
    pub item: u32,
}

/// planinfo.bar read for the check.
pub struct PlanInfo {
    inner: Vec<u8>,
    entries: Vec<(usize, usize)>,
}

impl PlanInfo {
    /// The file's first BAR entry ("0000", FUN_14052d070's pick).
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let (off, size) = *bar_entries(bytes)?.first()?;
        let inner = bytes.get(off..off + size)?.to_vec();
        let entries = bar_entries(&inner)?;
        Some(Self { inner, entries })
    }

    fn entry(&self, k: usize) -> Option<&[u8]> {
        let &(off, size) = self.entries.get(k)?;
        self.inner.get(off..off + size)
    }

    /// Plan `id` (FUN_1405301d0): the first "plan" entry's pair for it
    /// names its entry [I: the pair's second short taken as the entry's
    /// index; FUN_1403a6420's arguments are lost in the decompile].
    pub fn plan(&self, id: i16) -> Option<Plan<'_>> {
        if id < 0 {
            return None;
        }
        let index = self.entry(0)?;
        let n = usize::try_from(i32_at(index, 0)?).ok()?;
        let entry = (0..n)
            .find_map(|k| (i16_at(index, 4 + k * 8)? == id).then(|| i16_at(index, 6 + k * 8))?)?;
        self.entry(usize::try_from(entry).ok()?).map(Plan)
    }

    /// The second "plan" entry's rows (0x20 bytes each after a count;
    /// FUN_1405300e0 walks them by kind).
    pub fn rows(&self) -> Vec<PlanRow> {
        let Some(rows) = self.entry(1) else {
            return Vec::new();
        };
        let n = i32_at(rows, 0)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0);
        (0..n)
            .map_while(|k| {
                let at = 4 + k * 0x20;
                Some(PlanRow {
                    kind: i16_at(rows, at)?,
                    plans: [
                        i16_at(rows, at + 2)?,
                        i16_at(rows, at + 4)?,
                        i16_at(rows, at + 6)?,
                    ],
                    text: u32_at(rows, at + 8)?,
                    item: u32_at(rows, at + 0xc)?,
                })
            })
            .collect()
    }

    /// Blueprint `item`'s ship and Teeny ships (FUN_14052ce80: the second
    /// "plan" entry's kind-0 row for the item), or `None` without a row.
    pub fn blueprint(&self, item: u32) -> Option<[Option<Plan<'_>>; 3]> {
        let rows = self.entry(1)?;
        let n = usize::try_from(i32_at(rows, 0)?).ok()?;
        let row = (0..n).map(|k| 4 + k * 0x20).find(|&at| {
            i16_at(rows, at) == Some(0) && i32_at(rows, at + 0xc) == Some(item as i32)
        })?;
        Some(std::array::from_fn(|k| {
            i16_at(rows, row + 2 + 2 * k).and_then(|id| self.plan(id))
        }))
    }
}

/// FUN_140205a40: each blueprint item the stock holds none of whose ship
/// the stock could build is given (one queued, FUN_140209290) and listed
/// for the result's kind-9 notices (DAT_140af0690). Returns them in order.
pub fn give_blueprints(save: &mut [u8], blocks: &[Block], plans: &PlanInfo) -> Vec<u32> {
    let mut given = Vec::new();
    for item in BLUEPRINTS {
        if stock(save, item) >= 1 {
            continue;
        }
        if plans
            .blueprint(item)
            .is_some_and(|parts| parts[0].is_some() && buildable(save, blocks, parts))
        {
            given.push(item);
        }
    }
    for &item in &given {
        if let Some(n) = save.get_mut(ITEM_COUNTS + item as usize) {
            *n = n.wrapping_add(1);
        }
    }
    given
}
