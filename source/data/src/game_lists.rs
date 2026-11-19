//! The game's tables as OpenKH mods change them (`listpatch`, docs/mods.md):
//! a table is read into records by its layout, the mod's YAML is merged in
//! by that table's own rule, and the table is written back.
//! [rewrite design; the layouts, field names and merge rules are OpenKH's]
//!
//! Follows OpenKH at commit 41ac7b5fc542e92aa56b6b9b89973360877a5d96
//! (Apache-2.0, see NOTICE): the record classes under OpenKh.Kh2/SystemData
//! and OpenKh.Kh2/Battle with BaseTable.cs, and PatchList in
//! OpenKh.Patcher/PatcherProcessor.cs. Field names are the ones a mod's
//! YAML uses. A table read and written with no change comes back byte for
//! byte (checked on the installed tables with the `list_roundtrip`
//! example), except that bytes after a table's last record are kept here
//! where OpenKH drops them.
//!
//! Where OpenKH's rule would write a record without its key because the
//! YAML left it out (a map from id to record whose record omits the id),
//! the key is filled in from the map.
use serde_json::{Map, Value};
use std::io;

type Rec = Map<String, Value>;
/// An enum's member names and values. Several names joined by `,` or `|`
/// add up (flags).
type Names = &'static [(&'static str, i64)];

#[derive(Clone, Copy)]
enum K {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F32,
    /// Fixed-length text: `count` is its bytes.
    Text,
    /// A named number of this many bytes.
    Enum(usize, Names),
    /// A record inside the record.
    Sub(&'static [Fd]),
}

/// One field: its YAML name, kind and how many (a list when over one).
#[derive(Clone, Copy)]
struct Fd {
    name: &'static str,
    kind: K,
    count: usize,
}

const fn f(name: &'static str, kind: K) -> Fd {
    Fd {
        name,
        kind,
        count: 1,
    }
}

const fn n(name: &'static str, kind: K, count: usize) -> Fd {
    Fd { name, kind, count }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn kind_size(kind: K) -> usize {
    match kind {
        K::U8 | K::I8 | K::Text => 1,
        K::U16 | K::I16 => 2,
        K::U32 | K::I32 | K::F32 => 4,
        K::Enum(bytes, _) => bytes,
        K::Sub(fields) => record_size(fields),
    }
}

fn record_size(fields: &[Fd]) -> usize {
    fields.iter().map(|fd| kind_size(fd.kind) * fd.count).sum()
}

fn read_one(kind: K, b: &[u8]) -> Value {
    let int = |v: i64| Value::from(v);
    match kind {
        K::U8 => int(i64::from(b[0])),
        K::I8 => int(i64::from(b[0] as i8)),
        K::U16 => int(i64::from(u16::from_le_bytes([b[0], b[1]]))),
        K::I16 => int(i64::from(i16::from_le_bytes([b[0], b[1]]))),
        K::U32 => int(i64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))),
        K::I32 => int(i64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))),
        // The bits, so a value that is not a number comes back the same.
        K::F32 => int(i64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))),
        K::Enum(bytes, _) => {
            let mut v = 0i64;
            for (i, byte) in b[..bytes].iter().enumerate() {
                v |= i64::from(*byte) << (8 * i);
            }
            int(v)
        }
        K::Sub(fields) => Value::Object(read_record(fields, b)),
        K::Text => unreachable!("text is read whole"),
    }
}

fn read_record(fields: &[Fd], bytes: &[u8]) -> Rec {
    let mut rec = Rec::new();
    let mut at = 0;
    for fd in fields {
        let size = kind_size(fd.kind);
        let value = if matches!(fd.kind, K::Text) {
            // The bytes as they are; text is written into them on a change.
            Value::Array(
                bytes[at..at + fd.count]
                    .iter()
                    .map(|b| Value::from(*b))
                    .collect(),
            )
        } else if fd.count == 1 {
            read_one(fd.kind, &bytes[at..])
        } else {
            Value::Array(
                (0..fd.count)
                    .map(|i| read_one(fd.kind, &bytes[at + i * size..]))
                    .collect(),
            )
        };
        at += size * fd.count;
        rec.insert(fd.name.to_owned(), value);
    }
    rec
}

fn write_one(kind: K, value: &Value, out: &mut Vec<u8>) {
    let v = value.as_i64().unwrap_or(0);
    match kind {
        K::U8 | K::I8 => out.push(v as u8),
        K::U16 | K::I16 => out.extend((v as u16).to_le_bytes()),
        K::U32 | K::I32 | K::F32 => out.extend((v as u32).to_le_bytes()),
        K::Enum(bytes, _) => out.extend(&v.to_le_bytes()[..bytes]),
        K::Sub(fields) => match value.as_object() {
            Some(rec) => write_record(fields, rec, out),
            None => out.extend(std::iter::repeat_n(0, record_size(fields))),
        },
        K::Text => unreachable!("text is written whole"),
    }
}

fn write_record(fields: &[Fd], rec: &Rec, out: &mut Vec<u8>) {
    let none = Value::Null;
    for fd in fields {
        let value = rec.get(fd.name).unwrap_or(&none);
        if matches!(fd.kind, K::Text) {
            let mut bytes: Vec<u8> = match value {
                Value::Array(items) => items
                    .iter()
                    .map(|b| b.as_i64().unwrap_or(0) as u8)
                    .collect(),
                Value::String(text) => text.as_bytes().to_vec(),
                _ => Vec::new(),
            };
            bytes.resize(fd.count, 0);
            out.extend(bytes);
        } else if fd.count == 1 {
            write_one(fd.kind, value, out);
        } else {
            let items = value.as_array().map(Vec::as_slice).unwrap_or_default();
            for i in 0..fd.count {
                write_one(fd.kind, items.get(i).unwrap_or(&none), out);
            }
        }
    }
}

/// A YAML scalar as a field's number: a number (also `0x` hexadecimal),
/// true or false, or enum names.
fn number(kind: K, value: &Value, field: &str) -> io::Result<Value> {
    let text = match value {
        Value::Null => return Ok(Value::from(0)),
        Value::String(text) => text.trim(),
        Value::Number(v) => return Ok(Value::from(v.as_i64().unwrap_or(0))),
        Value::Bool(b) => return Ok(Value::from(i64::from(*b))),
        _ => return Err(invalid(format!("{field} must be one value"))),
    };
    let plain = |text: &str| -> Option<i64> {
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let v = match digits
            .strip_prefix("0x")
            .or_else(|| digits.strip_prefix("0X"))
        {
            Some(hex) => i64::from_str_radix(hex, 16).ok()?,
            None => digits.parse::<i64>().ok()?,
        };
        Some(if negative { -v } else { v })
    };
    if let K::F32 = kind {
        return text
            .parse::<f32>()
            .map(|v| Value::from(i64::from(v.to_bits())))
            .map_err(|_| invalid(format!("{field}: \"{text}\" is not a number")));
    }
    if let Some(v) = plain(text) {
        return Ok(Value::from(v));
    }
    match text.to_ascii_lowercase().as_str() {
        "true" => return Ok(Value::from(1)),
        "false" => return Ok(Value::from(0)),
        _ => {}
    }
    if let K::Enum(_, names) = kind {
        let mut total = 0;
        for part in text
            .split([',', '|'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            total |= names
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(part))
                .map(|(_, v)| *v)
                .or_else(|| plain(part))
                .ok_or_else(|| invalid(format!("{field}: \"{part}\" is not one of its names")))?;
        }
        return Ok(Value::from(total));
    }
    Err(invalid(format!("{field}: \"{text}\" is not a number")))
}

/// `map[key]`, whatever the key's capitals.
fn get<'a>(map: &'a Rec, key: &str) -> Option<&'a Value> {
    map.get(key).or_else(|| {
        map.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    })
}

/// A YAML record as a table record: every field of the layout, the ones the
/// YAML leaves out at zero (as a new object's are in OpenKH).
fn typed(fields: &[Fd], yaml: &Value) -> io::Result<Rec> {
    let empty = Rec::new();
    let map = match yaml {
        Value::Object(map) => map,
        Value::Null => &empty,
        _ => return Err(invalid("a record must be a set of named values")),
    };
    let mut rec = Rec::new();
    for fd in fields {
        let given = get(map, fd.name).unwrap_or(&Value::Null);
        let one = |v: &Value| -> io::Result<Value> {
            match fd.kind {
                K::Sub(inner) => Ok(Value::Object(typed(inner, v)?)),
                kind => number(kind, v, fd.name),
            }
        };
        let value = if matches!(fd.kind, K::Text) {
            match given {
                Value::String(text) => Value::String(text.clone()),
                Value::Null => Value::String(String::new()),
                _ => return Err(invalid(format!("{} must be text", fd.name))),
            }
        } else if fd.count == 1 {
            one(given)?
        } else {
            let items = given.as_array().map(Vec::as_slice).unwrap_or_default();
            let mut list = Vec::with_capacity(fd.count);
            for i in 0..fd.count {
                list.push(one(items.get(i).unwrap_or(&Value::Null))?);
            }
            Value::Array(list)
        };
        rec.insert(fd.name.to_owned(), value);
    }
    Ok(rec)
}

fn int(rec: &Rec, key: &str) -> i64 {
    rec.get(key).and_then(Value::as_i64).unwrap_or(0)
}

/// A table of records after a count: OpenKH's BaseTable (two 32-bit words:
/// a version, the count) or BaseShortTable (two 16-bit words).
struct Table {
    version: i64,
    records: Vec<Rec>,
    /// The bytes after the last record.
    rest: Vec<u8>,
}

fn read_table(bytes: &[u8], fields: &[Fd], short: bool, version: i64) -> io::Result<Table> {
    if bytes.is_empty() {
        return Ok(Table {
            version,
            records: Vec::new(),
            rest: Vec::new(),
        });
    }
    let head = if short { 4 } else { 8 };
    if bytes.len() < head {
        return Err(invalid("the table is shorter than its header"));
    }
    let (version, count) = if short {
        (
            i64::from(i16::from_le_bytes([bytes[0], bytes[1]])),
            usize::from(u16::from_le_bytes([bytes[2], bytes[3]])),
        )
    } else {
        (
            i64::from(i32::from_le_bytes(bytes[0..4].try_into().unwrap())),
            u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize,
        )
    };
    let size = record_size(fields);
    let end = count
        .checked_mul(size)
        .and_then(|n| n.checked_add(head))
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| invalid("the table's count runs past its end"))?;
    Ok(Table {
        version,
        records: bytes[head..end]
            .chunks_exact(size)
            .map(|record| read_record(fields, record))
            .collect(),
        rest: bytes[end..].to_vec(),
    })
}

fn write_table(table: &Table, fields: &[Fd], short: bool, out: &mut Vec<u8>) {
    if short {
        out.extend((table.version as i16).to_le_bytes());
        out.extend((table.records.len() as u16).to_le_bytes());
    } else {
        out.extend((table.version as i32).to_le_bytes());
        out.extend((table.records.len() as u32).to_le_bytes());
    }
    for rec in &table.records {
        write_record(fields, rec, out);
    }
}

/// `new` in place of the first record equal to it in every one of `keys`,
/// else at the end.
fn upsert(records: &mut Vec<Rec>, new: Rec, keys: &[&str]) {
    match records
        .iter()
        .position(|old| keys.iter().all(|k| int(old, k) == int(&new, k)))
    {
        Some(i) => records[i] = new,
        None => records.push(new),
    }
}

/// The YAML's records, when it is a list.
fn items(yaml: &Value) -> io::Result<&[Value]> {
    match yaml {
        Value::Array(items) => Ok(items),
        Value::Null => Ok(&[]),
        _ => Err(invalid(
            "the list must be a YAML list (lines starting with -)",
        )),
    }
}

/// The YAML's entries, when it is a map.
fn entries(yaml: &Value) -> io::Result<Vec<(&String, &Value)>> {
    match yaml {
        Value::Object(map) => Ok(map.iter().collect()),
        Value::Null => Ok(Vec::new()),
        _ => Err(invalid("the list must be a YAML map (name: value lines)")),
    }
}

/// A plain keyed table: every YAML record replaces the one with the same
/// keys, or is added.
fn keyed(
    old: &[u8],
    yaml: &Value,
    fields: &[Fd],
    version: i64,
    keys: &[&str],
) -> io::Result<Vec<u8>> {
    let mut table = read_table(old, fields, false, version)?;
    for item in items(yaml)? {
        upsert(&mut table.records, typed(fields, item)?, keys);
    }
    let mut out = Vec::with_capacity(old.len());
    write_table(&table, fields, false, &mut out);
    out.extend(&table.rest);
    Ok(out)
}

/// The party members by OpenKH's names for them (PatcherProcessor's
/// characterMap).
const CHARACTERS: Names = &[
    ("Sora", 1),
    ("Donald", 2),
    ("Goofy", 3),
    ("Mickey", 4),
    ("Auron", 5),
    ("PingMulan", 6),
    ("Aladdin", 7),
    ("Sparrow", 8),
    ("Beast", 9),
    ("Jack", 10),
    ("Simba", 11),
    ("Tron", 12),
    ("Riku", 13),
    ("Roxas", 14),
    ("Ping", 15),
];

fn named(names: Names, text: &str, what: &str) -> io::Result<i64> {
    number(K::Enum(4, names), &Value::String(text.to_owned()), what)?
        .as_i64()
        .ok_or_else(|| invalid(format!("{what}: \"{text}\" is not known")))
}

const TRSR: &[Fd] = &[
    f("Id", K::U16),
    f("ItemId", K::U16),
    f("Type", K::Enum(1, &[("Chest", 0), ("Event", 1)])),
    f("World", K::U8),
    f("Room", K::U8),
    f("RoomChestIndex", K::U8),
    f("EventId", K::I16),
    f("OverallChestIndex", K::I16),
];

#[rustfmt::skip]
const ITEM_TYPES: Names = &[
    ("Consumable", 0), ("Boost", 1), ("Keyblade", 2), ("Staff", 3), ("Shield", 4),
    ("PingWeapon", 5), ("AuronWeapon", 6), ("BeastWeapon", 7), ("JackWeapon", 8),
    ("DummyWeapon", 9), ("RikuWeapon", 10), ("SimbaWeapon", 11),
    ("JackSparrowWeapon", 12), ("TronWeapon", 13), ("Armor", 14), ("Accessory", 15),
    ("Synthesis", 16), ("Recipe", 17), ("Magic", 18), ("Ability", 19), ("Summon", 20),
    ("Form", 21), ("Map", 22), ("Report", 23),
];

const ITEM: &[Fd] = &[
    f("Id", K::U16),
    f("Type", K::Enum(1, ITEM_TYPES)),
    f("Flag0", K::U8),
    f("Flag1", K::U8),
    f(
        "Rank",
        K::Enum(1, &[("C", 0), ("B", 1), ("A", 2), ("S", 3)]),
    ),
    f("StatEntry", K::U16),
    f("Name", K::U16),
    f("Description", K::U16),
    f("ShopBuy", K::U16),
    f("ShopSell", K::U16),
    f("Command", K::U16),
    f("Slot", K::U16),
    f("Picture", K::I16),
    f("Icon1", K::U8),
    f("Icon2", K::U8),
];

const ITEM_STAT: &[Fd] = &[
    f("Id", K::U16),
    f("Ability", K::U16),
    f("Attack", K::U8),
    f("Magic", K::U8),
    f("Defense", K::U8),
    f("AbilityPoints", K::U8),
    f("Unknown08", K::U8),
    f("FireResistance", K::U8),
    f("IceResistance", K::U8),
    f("LightningResistance", K::U8),
    f("DarkResistance", K::U8),
    f("Unknown0d", K::U8),
    f("GeneralResistance", K::U8),
    f("Unknown", K::U8),
];

const FMLV: &[Fd] = &[
    f("Unk0", K::U8),
    f("Unk1", K::U8),
    f("Ability", K::U16),
    f("Exp", K::I32),
];

const FORMS: Names = &[
    ("Summon", 0),
    ("Valor", 1),
    ("Wisdom", 2),
    ("Limit", 3),
    ("Master", 4),
    ("Final", 5),
    ("AntiForm", 6),
];

const LEVEL: &[Fd] = &[
    f("Exp", K::I32),
    f("Strength", K::U8),
    f("Magic", K::U8),
    f("Defense", K::U8),
    f("Ap", K::U8),
    f("SwordAbility", K::U16),
    f("ShieldAbility", K::U16),
    f("StaffAbility", K::U16),
    f("Padding", K::U16),
];

const BONS: &[Fd] = &[
    f("RewardId", K::U8),
    f("CharacterId", K::U8),
    f("HpIncrease", K::U8),
    f("MpIncrease", K::U8),
    f("DriveGaugeUpgrade", K::U8),
    f("ItemSlotUpgrade", K::U8),
    f("AccessorySlotUpgrade", K::U8),
    f("ArmorSlotUpgrade", K::U8),
    f("BonusItem1", K::U16),
    f("BonusItem2", K::U16),
    f("Padding", K::I32),
];

#[rustfmt::skip]
const ATKP: &[Fd] = &[
    f("SubId", K::U16),
    f("Id", K::U16),
    f("Type", K::Enum(1, &[
        ("NormalAttack", 0), ("PierceArmor", 1), ("Guard", 2), ("SGuard", 3),
        ("Special", 4), ("Cure", 5), ("CCure", 6),
    ])),
    f("CriticalAdjust", K::U8),
    f("Power", K::U16),
    f("Team", K::U8),
    f("Element", K::U8),
    f("EnemyReaction", K::U8),
    f("EffectOnHit", K::U8),
    f("KnockbackStrength1", K::I16),
    f("KnockbackStrength2", K::I16),
    f("Unknown", K::I16),
    f("Flags", K::Enum(1, &[
        ("BGHit", 1), ("LimitPAX", 2), ("Land", 4), ("CapturePAX", 8),
        ("ThankYou", 0x10), ("KillBoss", 0x20),
    ])),
    f("RefactSelf", K::Enum(1, REFACT)),
    f("RefactOther", K::Enum(1, REFACT)),
    f("ReflectedMotion", K::U8),
    f("ReflectHitBack", K::I16),
    f("ReflectAction", K::I32),
    f("ReflectHitSound", K::I32),
    f("ReflectRC", K::U16),
    f("ReflectRange", K::U8),
    f("ReflectAngle", K::I8),
    f("DamageEffect", K::U8),
    f("Switch", K::U8),
    f("Interval", K::U16),
    f("FloorCheck", K::U8),
    f("DriveDrain", K::U8),
    f("RevengeDamage", K::U8),
    f("AttackTrReaction", K::Enum(1, &[
        ("Attack", 0), ("Charge", 1), ("Crash", 2), ("Wall", 3),
    ])),
    f("ComboGroup", K::U8),
    f("RandomEffect", K::U8),
    f("Kind", K::Enum(1, &[
        ("ComboFinisher", 1), ("AirComboFinisher", 2), ("ReactionCommand", 4),
    ])),
    f("HpDrain", K::U8),
];

const REFACT: Names = &[("Reflect", 0), ("Guard", 1), ("Nothing", 2)];

const PLRP: &[Fd] = &[
    f("Id", K::U16),
    f("Character", K::U8),
    f("Hp", K::U8),
    f("Mp", K::U8),
    f("Ap", K::U8),
    f("Strength", K::U8),
    f("Magic", K::U8),
    f("Defense", K::U8),
    f("ArmorSlotMax", K::U8),
    f("AccessorySlotMax", K::U8),
    f("ItemSlotMax", K::U8),
    n("Items", K::U16, 32),
    n("Padding", K::U8, 52),
];

#[rustfmt::skip]
const CMD: &[Fd] = &[
    f("Id", K::U16),
    f("Execute", K::U16),
    f("Argument", K::I16),
    f("SubMenu", K::I8),
    f("CmdIcon", K::Enum(1, &[
        ("Null", 0), ("Attack", 1), ("Magic", 2), ("Item", 3), ("Form", 4),
        ("Summon", 5), ("Friend", 6), ("Limit", 7),
    ])),
    f("MessageId", K::I32),
    f("Flags", K::Enum(4, &[
        ("Cursor", 0x1), ("Land", 0x2), ("Force", 0x4), ("Combo", 0x8), ("Battle", 0x10),
        ("Secure", 0x20), ("Require", 0x40), ("NoCombo", 0x80), ("Drive", 0x100),
        ("Short", 0x200), ("DisableSora", 0x400), ("DisableRoxas", 0x800),
        ("DisableLionSora", 0x1000), ("DisableLimitForm", 0x2000), ("Unused", 0x4000),
        ("DisableSkateboard", 0x8000), ("InBattleOnly", 0x10000),
    ])),
    f("Range", K::F32),
    f("Dir", K::F32),
    f("DirRange", K::F32),
    f("Cost", K::U8),
    f("CmdCamera", K::Enum(1, &[
        ("Null", 0), ("Watch", 1), ("LockOn", 2), ("WatchLockOn", 3),
    ])),
    f("Priority", K::U8),
    f("CmdReceiver", K::Enum(1, &[("Player", 0), ("Target", 1), ("Both", 2)])),
    f("Time", K::U16),
    f("Require", K::U16),
    f("Mark", K::U8),
    f("CmdAction", K::Enum(1, &[("Null", 0), ("Idle", 1), ("Jump", 2)])),
    f("ReactionCount", K::U16),
    f("DistRange", K::U16),
    f("Score", K::U16),
    f("DisableForm", K::U16),
    f("Group", K::U8),
    f("Reserve", K::U8),
];

const ENMP: &[Fd] = &[
    f("Id", K::U16),
    f("Level", K::U16),
    n("Health", K::I16, 32),
    f("MaxDamage", K::U16),
    f("MinDamage", K::U16),
    f("PhysicalWeakness", K::U16),
    f("FireWeakness", K::U16),
    f("IceWeakness", K::U16),
    f("ThunderWeakness", K::U16),
    f("DarkWeakness", K::U16),
    f("LightWeakness", K::U16),
    f("GeneralWeakness", K::U16),
    f("Experience", K::U16),
    f("Prize", K::U16),
    f("BonusLevel", K::U16),
];

const PRZT: &[Fd] = &[
    f("Id", K::U16),
    f("SmallHpOrbs", K::U8),
    f("BigHpOrbs", K::U8),
    f("BigMoneyOrbs", K::U8),
    f("MediumMoneyOrbs", K::U8),
    f("SmallMoneyOrbs", K::U8),
    f("SmallMpOrbs", K::U8),
    f("BigMpOrbs", K::U8),
    f("SmallDriveOrbs", K::U8),
    f("BigDriveOrbs", K::U8),
    f("Padding", K::U8),
    f("Item1", K::U16),
    f("Item1Percentage", K::I16),
    f("Item2", K::U16),
    f("Item2Percentage", K::I16),
    f("Item3", K::U16),
    f("Item3Percentage", K::I16),
];

const MAGC: &[Fd] = &[
    f("Id", K::U8),
    f("Level", K::U8),
    f("World", K::U8),
    f("Padding", K::U8),
    n("FileName", K::Text, 32),
    f("Item", K::U16),
    f("Command", K::U16),
    f("GroundMotion", K::I16),
    f("GroundBlend", K::I16),
    f("FinishMotion", K::U16),
    f("FinishBlend", K::I16),
    f("AirMotion", K::I16),
    f("AirBlend", K::I16),
    f("Voice", K::I8),
    f("VoiceFinisher", K::I8),
    f("VoiceSelf", K::I8),
    f("Padding2", K::U8),
];

const SKLT: &[Fd] = &[
    f("CharacterId", K::U32),
    f("Bone1", K::I16),
    f("Bone2", K::I16),
];

const BTLV: &[Fd] = &[
    f("Id", K::I32),
    f("ProgressFlag", K::I32),
    f("WorldZZ", K::U8),
    f("WorldOfDarkness", K::U8),
    f("TwilightTown", K::U8),
    f("DestinyIslands", K::U8),
    f("HollowBastion", K::U8),
    f("BeastCastle", K::U8),
    f("OlympusColiseum", K::U8),
    f("Agrabah", K::U8),
    f("LandOfDragons", K::U8),
    f("HundredAcreWoods", K::U8),
    f("PrideLands", K::U8),
    f("Atlantica", K::U8),
    f("DisneyCastle", K::U8),
    f("TimelessRiver", K::U8),
    f("HalloweenTown", K::U8),
    f("WorldMap", K::U8),
    f("PortRoyal", K::U8),
    f("SpaceParanoids", K::U8),
    f("TheWorldThatNeverWas", K::U8),
    n("Padding", K::U8, 5),
];

const VTBL: &[Fd] = &[
    f("CharacterId", K::U8),
    f("Id", K::U8),
    f("Priority", K::U8),
    f("Reserved", K::U8),
    n(
        "Voices",
        K::Sub(&[f("VsbIndex", K::I8), f("Weight", K::I8)]),
        5,
    ),
];

#[rustfmt::skip]
const LIMIT_CHARACTERS: Names = &[
    ("None", 0), ("Sora", 1), ("Donald", 2), ("Goofy", 3), ("Mickey", 4), ("Auron", 5),
    ("Mulan", 6), ("Aladdin", 7), ("JackSparrow", 8), ("Beast", 9),
    ("JackSkellington", 10), ("Simba", 11), ("Tron", 12), ("Riku", 13), ("Roxas", 14),
    ("Ping", 15), ("Stitch", 200), ("Genie", 201), ("PeterPan", 202),
    ("ChickenLittle", 204),
];

const LIMT: &[Fd] = &[
    f("Id", K::U8),
    f("Character", K::Enum(1, LIMIT_CHARACTERS)),
    f("Summon", K::Enum(1, LIMIT_CHARACTERS)),
    f("Group", K::U8),
    n("FileName", K::Text, 32),
    f("SpawnId", K::U32),
    f("Command", K::U16),
    f("Limit", K::U16),
    f("World", K::U16),
    n("Padding", K::U8, 18),
];

/// The kinds of list `patch` knows.
pub const KINDS: [&str; 15] = [
    "trsr", "item", "fmlv", "lvup", "bons", "atkp", "plrp", "cmd", "enmp", "sklt", "przt", "magc",
    "btlv", "vtbl", "limt",
];

/// The table `old` of kind `kind` (an OpenKH list type; nothing: a new
/// table) with the mod's YAML `yaml` merged in by that kind's rule.
pub fn patch(kind: &str, old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    match kind {
        "trsr" => {
            let mut table = read_table(old, TRSR, true, 3)?;
            for (key, value) in entries(yaml)? {
                let id = named(&[], key, "a treasure's id")?;
                let mut new = typed(TRSR, value)?;
                if value.as_object().is_none_or(|map| get(map, "Id").is_none()) {
                    new.insert("Id".into(), Value::from(id));
                }
                match table.records.iter_mut().find(|r| int(r, "Id") == id) {
                    // Only what the chest holds, unless the YAML gives the
                    // whole record (a world).
                    Some(old) if int(&new, "World") == 0 => {
                        old.insert("ItemId".into(), new["ItemId"].clone());
                    }
                    Some(old) => *old = new,
                    None => table.records.push(new),
                }
            }
            let mut out = Vec::new();
            write_table(&table, TRSR, true, &mut out);
            out.extend(&table.rest);
            Ok(out)
        }
        "item" => {
            let mut list = read_table(old, ITEM, false, 6)?;
            let mut stats = read_table(&list.rest, ITEM_STAT, false, 0)?;
            let empty = Rec::new();
            let map = yaml.as_object().unwrap_or(&empty);
            for item in items(get(map, "Items").unwrap_or(&Value::Null))? {
                let new = typed(ITEM, item)?;
                let place = |key: &str| {
                    item.as_object()
                        .and_then(|m| get(m, key))
                        .and_then(|v| number(K::U16, v, key).ok())
                        .and_then(|v| v.as_i64())
                        .filter(|v| *v != 0)
                };
                let at = |records: &[Rec], id: i64| records.iter().position(|r| int(r, "Id") == id);
                if let Some(i) = at(&list.records, int(&new, "Id")) {
                    list.records[i] = new;
                } else if let Some(i) = place("InsertBefore").and_then(|id| at(&list.records, id)) {
                    list.records.insert(i, new);
                } else if let Some(i) = place("InsertBefore")
                    .is_none()
                    .then(|| place("InsertAfter").and_then(|id| at(&list.records, id)))
                    .flatten()
                {
                    list.records.insert(i + 1, new);
                } else {
                    list.records.push(new);
                }
            }
            for stat in items(get(map, "Stats").unwrap_or(&Value::Null))? {
                upsert(&mut stats.records, typed(ITEM_STAT, stat)?, &["Id"]);
            }
            let mut out = Vec::new();
            write_table(&list, ITEM, false, &mut out);
            write_table(&stats, ITEM_STAT, false, &mut out);
            out.extend(&stats.rest);
            Ok(out)
        }
        "fmlv" => {
            // Each form's levels in the table's order; a form's level N is
            // its Nth record.
            let mut table = read_table(old, FMLV, false, 2)?;
            for (form, levels) in entries(yaml)? {
                let form = named(FORMS, form, "a form")?;
                let of_form: Vec<usize> = (0..table.records.len())
                    .filter(|&i| int(&table.records[i], "Unk0") >> 4 == form)
                    .collect();
                for level in items(levels)? {
                    let empty = Rec::new();
                    let map = level.as_object().unwrap_or(&empty);
                    let field = |key: &str, kind: K| -> io::Result<Value> {
                        number(kind, get(map, key).unwrap_or(&Value::Null), key)
                    };
                    let n = field("FormLevel", K::I32)?.as_i64().unwrap_or(0);
                    let at = usize::try_from(n - 1)
                        .ok()
                        .and_then(|i| of_form.get(i).copied())
                        .ok_or_else(|| invalid(format!("the form has no level {n}")))?;
                    let rec = &mut table.records[at];
                    rec.insert("Ability".into(), field("Ability", K::U16)?);
                    rec.insert("Exp".into(), field("Experience", K::I32)?);
                    rec.insert("Unk1".into(), field("GrowthAbilityLevel", K::U8)?);
                }
            }
            let mut out = Vec::new();
            write_table(&table, FMLV, false, &mut out);
            out.extend(&table.rest);
            Ok(out)
        }
        "lvup" => lvup(old, yaml),
        "bons" => {
            let mut table = read_table(old, BONS, false, 2)?;
            for (reward, by_character) in entries(yaml)? {
                let reward = named(&[], reward, "a bonus's id")?;
                for (character, value) in entries(by_character)? {
                    let character = named(CHARACTERS, character, "a character")?;
                    let mut new = typed(BONS, value)?;
                    let given =
                        |key: &str| value.as_object().is_some_and(|m| get(m, key).is_some());
                    if !given("RewardId") {
                        new.insert("RewardId".into(), Value::from(reward));
                    }
                    if !given("CharacterId") {
                        new.insert("CharacterId".into(), Value::from(character));
                    }
                    match table.records.iter().position(|r| {
                        int(r, "RewardId") == reward && int(r, "CharacterId") == character
                    }) {
                        Some(i) => table.records[i] = new,
                        // With the reward's other characters, as OpenKH
                        // groups them.
                        None => {
                            let after = table
                                .records
                                .iter()
                                .rposition(|r| int(r, "RewardId") == reward)
                                .map_or(table.records.len(), |i| i + 1);
                            table.records.insert(after, new);
                        }
                    }
                }
            }
            let mut out = Vec::new();
            write_table(&table, BONS, false, &mut out);
            out.extend(&table.rest);
            Ok(out)
        }
        "atkp" => {
            let mut table = read_table(old, ATKP, false, 6)?;
            let before = table.records.len();
            for item in items(yaml)? {
                upsert(
                    &mut table.records,
                    typed(ATKP, item)?,
                    &["Id", "SubId", "Switch"],
                );
            }
            let mut out = Vec::new();
            write_table(&table, ATKP, false, &mut out);
            // The names after the records: kept while the table has not
            // grown, written again after it when it has (Atkp.Write).
            if table.records.len() > before && !old.is_empty() {
                out.extend(ATKP_END);
            } else {
                out.extend(&table.rest);
            }
            Ok(out)
        }
        "plrp" => keyed(old, yaml, PLRP, 1, &["Character", "Id"]),
        "cmd" => keyed(old, yaml, CMD, 2, &["Id"]),
        "enmp" => keyed(old, yaml, ENMP, 2, &["Id"]),
        "sklt" => keyed(old, yaml, SKLT, 2, &["CharacterId"]),
        "przt" => keyed(old, yaml, PRZT, 2, &["Id"]),
        "magc" => keyed(old, yaml, MAGC, 1, &["Id", "Level"]),
        "btlv" => keyed(old, yaml, BTLV, 1, &["Id"]),
        "vtbl" => keyed(old, yaml, VTBL, 1, &["Id", "CharacterId"]),
        "limt" => keyed(old, yaml, LIMT, 2, &["Id"]),
        other => Err(invalid(format!("the list type \"{other}\" is not built"))),
    }
}

/// The level-up table: a header, 14 offsets (in 4-byte words; the first
/// is unused), then 13 characters, each a count and its levels.
fn lvup(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    const CHARACTER_COUNT: usize = 13;
    let size = record_size(LEVEL);
    if old.len() < 0x40 {
        return Err(invalid("the level table is shorter than its header"));
    }
    let mut characters: Vec<Vec<Rec>> = Vec::with_capacity(CHARACTER_COUNT);
    let mut at = 0x40;
    for _ in 0..CHARACTER_COUNT {
        let count = old
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
            .ok_or_else(|| invalid("the level table ends inside a character"))?;
        let end = count
            .checked_mul(size)
            .and_then(|n| n.checked_add(at + 4))
            .filter(|end| *end <= old.len())
            .ok_or_else(|| invalid("the level table ends inside a character"))?;
        characters.push(
            old[at + 4..end]
                .chunks_exact(size)
                .map(|level| read_record(LEVEL, level))
                .collect(),
        );
        at = end;
    }
    let rest = &old[at..];
    for (character, levels) in entries(yaml)? {
        let index = named(CHARACTERS, character, "a character")? - 1;
        let list = usize::try_from(index)
            .ok()
            .and_then(|i| characters.get_mut(i))
            .ok_or_else(|| invalid(format!("{character} has no levels in this table")))?;
        for (level, value) in entries(levels)? {
            let level = named(&[], level, "a level")?;
            let i = usize::try_from(level - 1).map_err(|_| invalid("levels start at 1"))?;
            if i >= 1000 {
                return Err(invalid("a level over 1000"));
            }
            while list.len() <= i {
                list.push(typed(LEVEL, &Value::Null)?);
            }
            list[i] = typed(LEVEL, value)?;
        }
    }
    let mut out = old[..8].to_vec();
    out.extend([0; 0x38]);
    let mut offsets = vec![0u32];
    for levels in &characters {
        offsets.push((out.len() / 4) as u32);
        out.extend((levels.len() as u32).to_le_bytes());
        for level in levels {
            write_record(LEVEL, level, &mut out);
        }
    }
    for (i, offset) in offsets.iter().enumerate() {
        out[8 + i * 4..12 + i * 4].copy_from_slice(&offset.to_le_bytes());
    }
    out.extend(rest);
    Ok(out)
}

/// The names after the attack table's records, as OpenKH writes them when
/// the table grows (Atkp.cs `endBytes`).
#[rustfmt::skip]
const ATKP_END: &[u8] = &[
    0x66, 0x6f, 0x6f, 0x74, 0x77, 0x6f, 0x72, 0x6b, 0x00, 0x6d, 0x6f, 0x64, 0x65, 0x5f, 0x72,
    0x65, 0x76, 0x65, 0x6e, 0x67, 0x65, 0x00, 0x72, 0x65, 0x66, 0x5f, 0x62, 0x6c, 0x6f, 0x77,
    0x00, 0x64, 0x6f, 0x77, 0x6e, 0x00, 0x73, 0x74, 0x75, 0x6e, 0x00, 0x66, 0x69, 0x67, 0x68,
    0x74, 0x00, 0x66, 0x6f, 0x6f, 0x74, 0x77, 0x6f, 0x72, 0x6b, 0x5f, 0x73, 0x65, 0x61, 0x72,
    0x63, 0x68, 0x31, 0x00, 0x66, 0x6f, 0x6f, 0x74, 0x77, 0x6f, 0x72, 0x6b, 0x5f, 0x73, 0x65,
    0x61, 0x72, 0x63, 0x68, 0x32, 0x00, 0x69, 0x64, 0x6c, 0x65, 0x00, 0x61, 0x74, 0x6b, 0x5f,
    0x72, 0x69, 0x6e, 0x67, 0x5f, 0x65, 0x6e, 0x64, 0x00, 0x73, 0x65, 0x6c, 0x66, 0x5f, 0x72,
    0x65, 0x66, 0x00, 0x63, 0x68, 0x61, 0x6e, 0x67, 0x65, 0x00, 0x66, 0x6f, 0x6f, 0x74, 0x77,
    0x6f, 0x72, 0x6b, 0x5f, 0x61, 0x69, 0x72, 0x00, 0x6d, 0x6f, 0x76, 0x65, 0x5f, 0x64, 0x6f,
    0x77, 0x6e, 0x00, 0x74, 0x68, 0x69, 0x6e, 0x6b, 0x00, 0x6d, 0x6f, 0x64, 0x65, 0x5f, 0x62,
    0x61, 0x74, 0x74, 0x6c, 0x65, 0x5f, 0x62, 0x6f, 0x73, 0x73, 0x00, 0x72, 0x65, 0x66, 0x5f,
    0x73, 0x68, 0x6f, 0x75, 0x74, 0x00, 0x6d, 0x6f, 0x64, 0x65, 0x5f, 0x62, 0x61, 0x74, 0x74,
    0x6c, 0x65, 0x00, 0x6d, 0x6f, 0x64, 0x65, 0x5f, 0x72, 0x65, 0x76, 0x65, 0x6e, 0x67, 0x65,
    0x5f, 0x62, 0x6f, 0x73, 0x73, 0x00, 0x73, 0x68, 0x65, 0x6c, 0x6c, 0x5f, 0x72, 0x65, 0x66,
    0x00, 0x70, 0x75, 0x6e, 0x63, 0x68, 0x5f, 0x68, 0x69, 0x74, 0x00, 0x66, 0x61, 0x6c, 0x6c,
    0x5f, 0x72, 0x65, 0x66, 0x00, 0x70, 0x72, 0x65, 0x73, 0x73, 0x5f, 0x72, 0x65, 0x66, 0x00,
    0x73, 0x68, 0x6f, 0x63, 0x6b, 0x5f, 0x64, 0x6f, 0x77, 0x6e, 0x00, 0x62, 0x61, 0x6c, 0x6c,
    0x5f, 0x6c, 0x65, 0x61, 0x76, 0x65, 0x00, 0x72, 0x65, 0x66, 0x5f, 0x6d, 0x6f, 0x76, 0x65,
    0x00, 0x63, 0x72, 0x61, 0x73, 0x68, 0x00,
];
