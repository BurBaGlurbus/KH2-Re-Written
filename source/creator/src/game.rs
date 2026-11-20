//! The installed game, for the `kh2create` command: found through the
//! launcher's own settings, bound and checked as every program of the
//! rewrite does, and only read.
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Names another game folder and source manifest than the launcher's.
pub const GAME_ENV: &str = "KH2RW_GAME";
pub const MANIFEST_ENV: &str = "KH2RW_MANIFEST";
const READ_LIMIT: u32 = 64 << 20;

/// The installed game's files, by the path the game uses.
pub struct Game {
    library: Mutex<Library>,
    pub folder: PathBuf,
}

/// The folders the launcher may keep its settings in: `.local/test-room`
/// near the program or the current folder (a build in its checkout), then
/// `KH2FinalRewrite` under the system's local data folder.
fn settings_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    let starts = [
        std::env::current_exe().ok(),
        std::env::current_dir().ok().map(|d| d.join("x")),
    ];
    for start in starts.into_iter().flatten() {
        for up in start.ancestors().skip(1).take(5) {
            folders.push(up.join(".local/test-room"));
        }
    }
    folders.extend(validation::host::local_data_root().map(|d| d.join("KH2FinalRewrite")));
    folders
}

/// The folder the launcher's settings (`launcher.json`) were found in.
pub fn settings_folder() -> Option<PathBuf> {
    settings_folders()
        .into_iter()
        .find(|dir| dir.join("launcher.json").is_file())
}

impl Game {
    /// Finds and opens the game the launcher last used (or the one the
    /// environment names). The reason, in words, when there is none.
    pub fn find() -> Result<Self, String> {
        let named = std::env::var_os(GAME_ENV).zip(std::env::var_os(MANIFEST_ENV));
        let (folder, manifest) = match named {
            Some((folder, manifest)) => (PathBuf::from(folder), PathBuf::from(manifest)),
            None => settings_folders()
                .iter()
                .find_map(|dir| {
                    let text = std::fs::read(dir.join("launcher.json")).ok()?;
                    let value: serde_json::Value = serde_json::from_slice(&text).ok()?;
                    Some((
                        PathBuf::from(value.get("game_folder")?.as_str()?),
                        PathBuf::from(value.get("manifest")?.as_str()?),
                    ))
                })
                .ok_or(
                    "the game folder is not known yet: start the game once so the launcher finds it"
                        .to_owned(),
                )?,
        };
        Self::open(&folder, &manifest)
    }

    pub fn open(folder: &Path, manifest: &Path) -> Result<Self, String> {
        let source = ProbeSource::bind_session(folder, manifest)
            .and_then(|source| {
                source.verify_session()?;
                Ok(source)
            })
            .map_err(|e| format!("the game folder could not be checked: {e}"))?;
        let library = Library::open(&source)
            .map_err(|e| format!("the game's files could not be opened: {e}"))?;
        Ok(Self {
            library: Mutex::new(library),
            folder: folder.to_path_buf(),
        })
    }

    /// The game's own file at `path`.
    pub fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        let mut library = self
            .library
            .lock()
            .map_err(|_| io::Error::other("the game's files are unavailable"))?;
        library
            .read_limited(path, READ_LIMIT)
            .map_err(|e| io::Error::other(e.to_string()))
    }

    /// The PC picture stored after the game's file at `path` whose name
    /// ends in `suffix` (such as `_2ld7.png`), decoded: width, height and
    /// RGBA. Read from the install each time; nothing is kept on disk.
    pub fn picture(&self, path: &str, suffix: &str) -> io::Result<(u32, u32, Vec<u8>)> {
        let mut library = self
            .library
            .lock()
            .map_err(|_| io::Error::other("the game's files are unavailable"))?;
        let all = library
            .read_replacements(path)
            .map_err(|e| io::Error::other(e.to_string()))?;
        let found = all
            .iter()
            .find(|r| {
                let name = &r.metadata.name_bytes;
                let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
                String::from_utf8_lossy(&name[..end])
                    .to_ascii_lowercase()
                    .ends_with(suffix)
            })
            .ok_or_else(|| io::Error::other(format!("{path} has no picture {suffix}")))?;
        let d = data::hd_image::decode_hd_image(
            &found.bytes,
            found.metadata.declared_decompressed_length as usize,
        )?;
        Ok((d.width, d.height, d.pixels_rgba))
    }
}

/// One hit window of an existing attack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitInfo {
    pub frames: [i16; 2],
    pub row: u16,
    pub power: Option<u16>,
}

/// One of a character's existing attacks, as a creator needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct AttackInfo {
    pub id: u8,
    /// The name a recipe can use in place of its numbers.
    pub name: String,
    pub air: bool,
    pub finisher: bool,
    /// How it is chosen: against the current target, against any enemy,
    /// always, or only by the game's own code.
    pub chosen: &'static str,
    pub distance: [f32; 2],
    pub animation: u16,
    /// The ability bit it needs (0: none), and that ability's name when
    /// the lister looked it up.
    pub ability: u16,
    pub ability_name: Option<String>,
    pub hits: Vec<HitInfo>,
}

impl AttackInfo {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id, "name": self.name, "air": self.air, "finisher": self.finisher,
            "chosen": self.chosen,
            "distance": self.distance, "animation": self.animation,
            "needs_ability_bit": self.ability, "needs_ability": self.ability_name,
            "hits": self.hits.iter().map(|h| serde_json::json!({
                "frames": h.frames, "row": h.row, "power": h.power})).collect::<Vec<_>>(),
        })
    }

    /// One line for a person.
    pub fn line(&self) -> String {
        let hits: Vec<String> = self
            .hits
            .iter()
            .map(|h| {
                format!(
                    "frames {}-{} row {}{}",
                    h.frames[0],
                    h.frames[1],
                    h.row,
                    h.power.map_or(String::new(), |p| format!(" (power {p})"))
                )
            })
            .collect();
        format!(
            "attack {:>3} {:<22} {}{}, chosen {}, distance {}-{}, animation {}{}; hits: {}",
            self.id,
            self.name,
            if self.air { "air" } else { "ground" },
            if self.finisher { " finisher" } else { "" },
            self.chosen,
            self.distance[0],
            self.distance[1],
            self.animation,
            match (&self.ability_name, self.ability) {
                (_, 0) => String::new(),
                (Some(name), _) => format!(", needs the ability {name}"),
                (None, bit) => format!(", needs ability bit {bit}"),
            },
            if hits.is_empty() {
                "none of its own".to_owned()
            } else {
                hits.join(", ")
            }
        )
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn bar_entry<'a>(archive: &'a [u8], name: &[u8; 4]) -> io::Result<&'a [u8]> {
    let table = data::bar::read_bar(archive)?;
    table
        .entries
        .iter()
        .find(|e| e.name_bytes == *name && e.offset >= 0)
        .and_then(|e| archive.get(e.offset as usize..e.offset as usize + e.size as usize))
        .ok_or_else(|| invalid("a table is missing from the game's battle file"))
}

/// The existing attacks of `character` (a `recipe::CHARACTERS` entry), in
/// the order the game tries them, each with its name, its weapon's hit
/// windows and the ability it needs.
pub fn attacks(game: &Game, character: &crate::recipe::Character) -> io::Result<Vec<AttackInfo>> {
    let battle = game.read(character.battle_file)?;
    let atkp = bar_entry(&battle, b"atkp")?;
    let table = data::creations::attack_table(
        &battle,
        &game.read(character.weapon_set)?,
        character.record_set,
    )?;
    let abilities =
        data::creations::ability_names(&game.read(character.system_file)?, &messages(game)?)?;
    let names = data::creations::attack_names(&table, &abilities);
    let rows = atkp
        .get(4..8)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        .unwrap_or(0);
    let power = |row: u16| {
        (0..rows)
            .filter_map(|i| atkp.get(8 + i * 48..8 + (i + 1) * 48))
            .find(|r| u16::from_le_bytes([r[2], r[3]]) == row)
            .map(|r| u16::from_le_bytes([r[6], r[7]]))
    };
    Ok(table
        .iter()
        .zip(names)
        .map(|(row, name)| AttackInfo {
            id: row.id,
            name,
            air: row.air,
            finisher: row.finisher,
            chosen: match row.chosen {
                1 => "against the current target",
                2 => "against any enemy in reach",
                3 => "always",
                _ => "only by the game's own code",
            },
            distance: row.distance,
            animation: row.animation,
            ability: row.ability,
            ability_name: abilities
                .get(&row.ability)
                .filter(|_| row.ability != 0)
                .cloned(),
            hits: row
                .hits
                .iter()
                .map(|&(frames, row)| HitInfo {
                    frames,
                    row,
                    power: power(row),
                })
                .collect(),
        })
        .collect())
}

/// The game's system messages in English, by id.
pub fn messages(game: &Game) -> io::Result<std::collections::HashMap<u16, String>> {
    data::creations::message_texts(&game.read(crate::recipe::NAMES_FILE)?)
}

/// One of the game's abilities, as a creator needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbilityInfo {
    /// The item's number.
    pub id: u16,
    pub name: String,
    pub help: String,
    /// The ability's bit, which an attack's `needs_ability` names.
    pub bit: u16,
    pub ap: u8,
    /// "action", "growth" or "support".
    pub kind: &'static str,
}

impl AbilityInfo {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id, "name": self.name, "help": self.help, "bit": self.bit,
            "ap": self.ap, "kind": self.kind,
        })
    }

    pub fn line(&self) -> String {
        format!(
            "ability {:>4}: {:<22} {:<7} AP {:>2}  bit {:>3}  {}",
            self.id, self.name, self.kind, self.ap, self.bit, self.help
        )
    }
}

/// The ability rows of the game's item table, in its order.
pub fn abilities(game: &Game) -> io::Result<Vec<AbilityInfo>> {
    let system = game.read("03system.bin")?;
    let items = data::item_table::read(bar_entry(&system, b"item")?)?;
    let text = messages(game)?;
    let say = |id: u16| text.get(&(id & 0x7fff)).cloned().unwrap_or_default();
    Ok(items
        .iter()
        .filter(|i| i.kind == data::creations::ABILITY_KIND)
        .map(|i| AbilityInfo {
            id: i.id,
            name: say(i.name),
            help: say(i.description),
            bit: i.amount,
            ap: (i.weapon_stats >> 8) as u8,
            kind: match i.weapon_stats as u8 {
                0 => "support",
                3 => "growth",
                _ => "action",
            },
        })
        .collect())
}

/// One tier of one of the game's spells, as a creator needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct SpellInfo {
    /// The spell a recipe names with `like`, and the tier.
    pub like: &'static str,
    pub tier: u8,
    pub name: String,
    pub cost: u8,
    /// The attack rows its program hits with, each with its power.
    pub attacks: Vec<(u16, Option<u16>)>,
    /// The numbers a recipe can change: name, this tier's value, meaning.
    pub numbers: Vec<(&'static str, f32, &'static str)>,
}

impl SpellInfo {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "like": self.like, "tier": self.tier, "name": self.name, "cost": self.cost,
            "attacks": self.attacks.iter().map(|(row, power)| serde_json::json!({
                "row": row, "power": power})).collect::<Vec<_>>(),
            "numbers": self.numbers.iter().map(|(name, value, meaning)| serde_json::json!({
                "name": name, "value": value, "meaning": meaning})).collect::<Vec<_>>(),
        })
    }

    /// Lines for a person.
    pub fn lines(&self) -> String {
        let attacks: Vec<String> = self
            .attacks
            .iter()
            .map(|(row, power)| match power {
                Some(power) => format!("row {row} (power {power})"),
                None => format!("row {row}"),
            })
            .collect();
        let mut out = format!(
            "{} tier {}: {}, MP {}; hits with {}",
            self.like,
            self.tier,
            self.name,
            if self.cost == 255 {
                "all".to_owned()
            } else {
                self.cost.to_string()
            },
            attacks.join(", ")
        );
        for (name, value, meaning) in &self.numbers {
            out.push_str(&format!("\n    {name} = {value}: {meaning}"));
        }
        out
    }
}

/// The game's spells a new one can be like: each of the six at each tier,
/// with the values of the numbers a recipe can change.
pub fn spells(game: &Game) -> io::Result<Vec<SpellInfo>> {
    let battle = game.read("00battle.bin")?;
    let system = game.read("03system.bin")?;
    let (magc, atkp) = (bar_entry(&battle, b"magc")?, bar_entry(&battle, b"atkp")?);
    let commands = data::command_table::read(bar_entry(&system, b"cmd\0")?)?;
    let magi = bar_entry(bar_entry(&system, b"pref")?, b"magi")?;
    let text = messages(game)?;
    let word = |bytes: &[u8], at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    };
    // A numbers row by its place (an empty place reads the first row).
    let row = |index: usize| -> Option<&[u8]> {
        let count = word(magi, 0)? as usize;
        let offset = |i: usize| word(magi, 4 + i * 4).map(|o| o as usize);
        let at = (index < count)
            .then(|| offset(index))
            .flatten()
            .filter(|o| *o != 0)
            .or_else(|| offset(0))?;
        magi.get(at..at + 124)
    };
    let rows = word(atkp, 4).unwrap_or(0) as usize;
    // An attack's power at a tier: the row of that id whose sub-number is
    // the tier's place (2 x tier - 2), else the id's first row.
    let power = |id: u16, tier: u8| {
        let of_id = || {
            (0..rows)
                .filter_map(|i| atkp.get(8 + i * 48..8 + (i + 1) * 48))
                .filter(move |r| u16::from_le_bytes([r[2], r[3]]) == id)
        };
        let place = 2 * u16::from(tier) - 2;
        of_id()
            .find(|r| u16::from_le_bytes([r[0], r[1]]) == place)
            .or_else(|| of_id().next())
            .map(|r| u16::from_le_bytes([r[6], r[7]]))
    };
    let count = word(magc, 4).unwrap_or(0) as usize;
    let mut out = Vec::new();
    for behaviour in &crate::recipe::BEHAVIOURS {
        for tier in 1..=3u8 {
            let Some(record) = (0..count)
                .filter_map(|i| magc.get(8 + i * 0x38..8 + (i + 1) * 0x38))
                .find(|r| r[0] == behaviour.magic_type && r[1] == tier && r[2] == 0)
            else {
                continue;
            };
            let command = u16::from_le_bytes([record[0x26], record[0x27]]);
            let command = commands.iter().find(|c| c.id == command);
            let numbers = row(2 * usize::from(tier) - 2);
            out.push(SpellInfo {
                like: behaviour.name,
                tier,
                name: command
                    .and_then(|c| text.get(&(c.name as u16 & 0x7fff)).cloned())
                    .unwrap_or_default(),
                cost: command.map_or(0, |c| c.cost),
                attacks: behaviour
                    .attacks
                    .iter()
                    .map(|&id| (id, power(id, tier)))
                    .collect(),
                numbers: behaviour
                    .numbers
                    .iter()
                    .filter_map(|&(name, field, meaning)| {
                        let bits = word(numbers?, field * 4)?;
                        Some((name, f32::from_bits(bits), meaning))
                    })
                    .collect(),
            });
        }
    }
    Ok(out)
}

/// One of a character's animations, as a creator needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationInfo {
    /// The number a recipe's `animation` names.
    pub number: u16,
    /// Its length in sixtieths of a second, the unit hit frames count in.
    pub frames: u32,
    /// The frames a second it was made at.
    pub rate: f32,
    /// The ids of the attacks that play it.
    pub attacks: Vec<u8>,
    /// The weapon's own hit windows in it, the windows in which the next
    /// combo press is taken, and those from which the character can act
    /// again: first and last frame each.
    pub hits: Vec<[u32; 2]>,
    pub combo: Vec<[u32; 2]>,
    pub free: Vec<[u32; 2]>,
}

impl AnimationInfo {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "number": self.number, "frames": self.frames, "frames_per_second": self.rate,
            "used_by_attacks": self.attacks,
        })
    }

    pub fn line(&self) -> String {
        let used = if self.attacks.is_empty() {
            String::new()
        } else {
            let ids: Vec<String> = self.attacks.iter().map(u8::to_string).collect();
            format!(", played by attack {}", ids.join(", "))
        };
        format!(
            "animation {:>4}: {:>4} frames long, made at {} a second{used}",
            self.number, self.frames, self.rate
        )
    }
}

/// Every animation of `character`'s motion set that the weapon's set has
/// too (so an attack can play it), by number.
pub fn animations(
    game: &Game,
    character: &crate::recipe::Character,
) -> io::Result<Vec<AnimationInfo>> {
    let body = game.read(character.body_set)?;
    let weapon = game.read(character.weapon_set)?;
    let (slots, weapon_slots) = (data::bar::read_bar(&body)?, data::bar::read_bar(&weapon)?);
    let attacks = attacks(game, character)?;
    let filled = |table: &data::bar::BarInventory, number: usize| {
        (0..4)
            .filter_map(|v| table.entries.get(number * 4 + v))
            .find(|e| e.offset > 0 && e.size > 0)
            .map(|e| (e.offset as usize, e.size as usize))
    };
    let mut out = Vec::new();
    for number in 0..slots.entries.len().div_ceil(4) {
        let (Some((at, size)), Some(_)) = (filled(&slots, number), filled(&weapon_slots, number))
        else {
            continue;
        };
        let Some(Ok([first, last, rate])) =
            body.get(at..at + size).map(data::creations::motion_window)
        else {
            continue;
        };
        if rate.is_nan() || rate <= 0. || last <= first {
            continue;
        }
        let frames = ((last - first.max(0.)) * 60. / rate).round() as u32;
        // The windows a slot's triggers give (an end of -1 is the motion's).
        let windows = |set: &[u8], table: &data::bar::BarInventory, wanted: &[u8]| {
            let mut found: Vec<[u32; 2]> = Vec::new();
            let slot = filled(table, number).and_then(|(at, size)| set.get(at..at + size));
            for triggers in slot
                .and_then(|anb| data::motion_trigger::inspect_anb(anb).ok())
                .unwrap_or_default()
            {
                for range in &triggers.records.ranges {
                    if wanted.contains(&range.trigger) {
                        let end = if range.end_frame < 0 {
                            frames
                        } else {
                            range.end_frame as u32
                        };
                        found.push([range.start_frame.max(0) as u32, end]);
                    }
                }
            }
            found
        };
        out.push(AnimationInfo {
            number: number as u16,
            frames,
            rate,
            hits: windows(&weapon, &weapon_slots, &[10]),
            combo: windows(&body, &slots, &[11]),
            free: windows(&body, &slots, &[0, 1, 2]),
            attacks: attacks
                .iter()
                .filter(|a| usize::from(a.animation) == number)
                .map(|a| a.id)
                .collect(),
        });
    }
    Ok(out)
}

/// What kind of item an item row is, in words (the item table's `+2`).
pub fn item_kind(kind: u8) -> &'static str {
    match kind {
        0 => "Item",
        1 => "Boost",
        2 => "Keyblade",
        3 => "Donald's staff",
        4 => "Goofy's shield",
        5..=13 => "Ally weapon",
        14 => "Armor",
        15 => "Accessory",
        16 => "Synthesis material",
        17 => "Recipe",
        18 => "Magic",
        19 => "Ability",
        20 => "Summon",
        21 => "Drive Form",
        22 => "Map",
        23 => "Report",
        _ => "Other",
    }
}

/// One of the game's items, as KH2 Mod Studio's item editor needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: u16,
    pub kind: u8,
    pub name: String,
    pub description: String,
    /// The message numbers of its name and description (in `sys.bar`).
    pub name_text: u16,
    pub description_text: u16,
    /// Its numbers row (`tables::STAT_FIELDS` order), for equipment.
    pub row: Option<Vec<i64>>,
}

/// The numbers rows of the item table, 16 bytes each, by id.
fn stat_rows(bytes: &[u8]) -> io::Result<Vec<[u8; 16]>> {
    let word = |at: usize| -> io::Result<usize> {
        bytes
            .get(at..at + 4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize)
            .ok_or_else(|| invalid("the item table is cut short"))
    };
    let start = 8 + word(4)? * data::item_table::RECORD_SIZE;
    let count = word(start + 4)?;
    let records = bytes
        .get(start + 8..start + 8 + count * 16)
        .ok_or_else(|| invalid("the item numbers table is cut short"))?;
    Ok(records.as_chunks::<16>().0.to_vec())
}

/// The game's items with their names, descriptions and numbers.
pub fn items(game: &Game) -> io::Result<Vec<ItemInfo>> {
    let system = game.read("03system.bin")?;
    let table = bar_entry(&system, b"item")?;
    let items = data::item_table::read(table)?;
    let rows = stat_rows(table)?;
    let text = messages(game)?;
    let say = |id: u16| text.get(&(id & 0x7fff)).cloned().unwrap_or_default();
    Ok(items
        .iter()
        .map(|i| {
            let row = i.equipment_stats_id().and_then(|stat| {
                rows.iter()
                    .find(|r| u16::from_le_bytes([r[0], r[1]]) == stat)
                    .map(|r| {
                        let mut out = vec![
                            i64::from(u16::from_le_bytes([r[0], r[1]])),
                            i64::from(u16::from_le_bytes([r[2], r[3]])),
                        ];
                        out.extend(r[4..].iter().map(|b| i64::from(*b)));
                        out
                    })
            });
            ItemInfo {
                id: i.id,
                kind: i.kind,
                name: say(i.name),
                description: say(i.description),
                name_text: i.name & 0x7fff,
                description_text: i.description & 0x7fff,
                row,
            }
        })
        .collect())
}

/// Every text of the game's system messages (`msg/us/sys.bar`), by number.
pub fn texts(game: &Game) -> io::Result<Vec<(u16, String)>> {
    let mut all: Vec<(u16, String)> = messages(game)?
        .into_iter()
        .filter(|(_, t)| !t.trim().is_empty())
        .collect();
    all.sort();
    Ok(all)
}
