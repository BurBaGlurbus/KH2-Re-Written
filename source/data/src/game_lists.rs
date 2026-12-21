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

/// The kinds `records` reads: tables a creation of Mythril Studio starts
/// from a copy of one record of (Mythril Studio's docs/creator-kit.md).
pub const RECORD_KINDS: [&str; 7] = ["enmp", "plrp", "cmd", "limt", "fmlv", "item", "atkp"];

/// The records of a table of kind `kind` (one of `RECORD_KINDS`), each with
/// every field by the name a mod's YAML uses, so a record changed and
/// given back to `patch` comes out as the same bytes but for what changed.
/// Fixed-length text comes out as text (up to its first zero).
pub fn records(kind: &str, bytes: &[u8]) -> io::Result<Vec<Map<String, Value>>> {
    let (fields, version) = match kind {
        "enmp" => (ENMP, 2),
        "plrp" => (PLRP, 1),
        "cmd" => (CMD, 2),
        "limt" => (LIMT, 2),
        "fmlv" => (FMLV, 2),
        // The items; their numbers rows after them are left out.
        "item" => (ITEM, 6),
        "atkp" => (ATKP, 6),
        other => {
            return Err(invalid(format!(
                "the list type \"{other}\" is not read as records"
            )));
        }
    };
    let table = read_table(bytes, fields, false, version)?;
    Ok(table
        .records
        .into_iter()
        .map(|mut rec| {
            for fd in fields.iter().filter(|fd| matches!(fd.kind, K::Text)) {
                if let Some(Value::Array(bytes)) = rec.get(fd.name) {
                    let bytes: Vec<u8> = bytes
                        .iter()
                        .map(|b| b.as_i64().unwrap_or(0) as u8)
                        .take_while(|b| *b != 0)
                        .collect();
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    rec.insert(fd.name.to_owned(), Value::String(text));
                }
            }
            rec
        })
        .collect())
}

/// The kinds `view` reads.
pub const VIEW_KINDS: [&str; 9] = [
    "prty", "fmab", "sstm", "lvup", "bons", "przt", "btlv", "trsr", "shop",
];

/// A record's decimal fields as decimals (`read_record` keeps their bits),
/// so the value shown and given back is the number a mod writes.
fn decimals(fields: &[Fd], mut rec: Rec) -> Rec {
    for fd in fields
        .iter()
        .filter(|fd| matches!(fd.kind, K::F32) && fd.count == 1)
    {
        if let Some(bits) = rec.get(fd.name).and_then(Value::as_i64) {
            let v = f32::from_bits(bits as u32);
            if v.is_finite() {
                rec.insert(fd.name.to_owned(), Value::from(f64::from(v)));
            }
        }
    }
    rec
}

fn name_of(names: Names, value: i64) -> Option<&'static str> {
    names.iter().find(|(_, v)| *v == value).map(|(n, _)| *n)
}

/// The table `bytes` of kind `kind` (one of `VIEW_KINDS`) in the shape
/// `patch` takes for it, every record whole, so a part of it given back to
/// `patch` changes nothing else: `prty` a map of character to record,
/// `fmab` `{ Entries: { level: record } }`, `sstm` one record, `lvup` a
/// map of character to `{ level: record }`, `bons` a map of reward to
/// `{ character: record }`, `przt` and `btlv` a list of records, `trsr` a
/// map of id to record, `shop` its four helper lists (`ShopEntryHelpers`,
/// `InventoryEntryHelpers` with `InventoryIndex`, `ProductEntryHelpers` and
/// `ValidProductEntryHelpers` with `ProductIndex`). Decimals come out as
/// decimals.
pub fn view(kind: &str, bytes: &[u8]) -> io::Result<Value> {
    let list = |records: Vec<Rec>| Value::Array(records.into_iter().map(Value::Object).collect());
    Ok(match kind {
        "prty" => {
            let mut out = Rec::new();
            for (name, index) in PRTY_CHARACTERS {
                if let Some(at) = offset_of(bytes, *index as usize + 1)? {
                    let rec = decimals(PRTY, record_at(bytes, at, PRTY)?);
                    out.insert((*name).to_owned(), Value::Object(rec));
                }
            }
            Value::Object(out)
        }
        "fmab" => {
            let mut entries = Rec::new();
            let count = u32_at(bytes, 0)? as usize;
            for level in 0..count.min(64) {
                if let Some(at) = offset_of(bytes, level)? {
                    let rec = decimals(FMAB, record_at(bytes, at, FMAB)?);
                    entries.insert(level.to_string(), Value::Object(rec));
                }
            }
            let mut out = Rec::new();
            out.insert("Entries".into(), Value::Object(entries));
            Value::Object(out)
        }
        "sstm" => Value::Object(decimals(SSTM, record_at(bytes, 0, SSTM)?)),
        "lvup" => {
            let size = record_size(LEVEL);
            let mut out = Rec::new();
            let mut at = 0x40;
            for character in 1..=13 {
                let count = u32_at(bytes, at)? as usize;
                let mut levels = Rec::new();
                for i in 0..count.min(1000) {
                    let rec = record_at(bytes, at + 4 + i * size, LEVEL)?;
                    levels.insert((i + 1).to_string(), Value::Object(rec));
                }
                at += 4 + count * size;
                let name = name_of(CHARACTERS, character)
                    .map_or_else(|| character.to_string(), str::to_owned);
                out.insert(name, Value::Object(levels));
            }
            Value::Object(out)
        }
        "bons" => {
            let mut out = Rec::new();
            for rec in read_table(bytes, BONS, false, 2)?.records {
                let Some(character) = name_of(CHARACTERS, int(&rec, "CharacterId")) else {
                    continue;
                };
                let reward = int(&rec, "RewardId").to_string();
                if let Some(by) = out
                    .entry(reward)
                    .or_insert_with(|| Value::Object(Rec::new()))
                    .as_object_mut()
                {
                    by.insert(character.to_owned(), Value::Object(rec));
                }
            }
            Value::Object(out)
        }
        "przt" => list(read_table(bytes, PRZT, false, 2)?.records),
        "btlv" => list(read_table(bytes, BTLV, false, 1)?.records),
        "trsr" => {
            let mut out = Rec::new();
            for rec in read_table(bytes, TRSR, true, 3)?.records {
                out.insert(int(&rec, "Id").to_string(), Value::Object(rec));
            }
            Value::Object(out)
        }
        "shop" => {
            const HEAD: usize = 0x10;
            let counts =
                [u16_at(bytes, 6)?, u16_at(bytes, 8)?, u16_at(bytes, 10)?].map(usize::from);
            let valid_at = u32_at(bytes, 12)? as usize;
            let (shop_size, stock_size) = (record_size(SHOP_ENTRY), record_size(INVENTORY));
            let stock_base = HEAD + counts[0] * shop_size;
            let product_base = stock_base + counts[1] * stock_size;
            let mut shops = Vec::new();
            for i in 0..counts[0] {
                let mut rec = record_at(bytes, HEAD + i * shop_size, SHOP_ENTRY)?;
                let start = (int(&rec, "InventoryOffset") - stock_base as i64) / stock_size as i64;
                rec.remove("InventoryOffset");
                rec.remove("Reserved");
                rec.insert("InventoryStartIndex".into(), Value::from(start));
                shops.push(rec);
            }
            let mut stocks = Vec::new();
            for i in 0..counts[1] {
                let mut rec = record_at(bytes, stock_base + i * stock_size, INVENTORY)?;
                let start = (int(&rec, "ProductOffset") - product_base as i64) / 2;
                rec.remove("ProductOffset");
                rec.remove("Reserved");
                rec.insert("ProductStartIndex".into(), Value::from(start));
                rec.insert("InventoryIndex".into(), Value::from(i as i64));
                stocks.push(rec);
            }
            let products = |at: usize, count: usize| -> io::Result<Vec<Rec>> {
                (0..count)
                    .map(|i| {
                        let mut rec = record_at(bytes, at + i * 2, PRODUCT)?;
                        rec.insert("ProductIndex".into(), Value::from(i as i64));
                        Ok(rec)
                    })
                    .collect()
            };
            let mut out = Rec::new();
            out.insert("ShopEntryHelpers".into(), list(shops));
            out.insert("InventoryEntryHelpers".into(), list(stocks));
            out.insert(
                "ProductEntryHelpers".into(),
                list(products(product_base, counts[2])?),
            );
            out.insert(
                "ValidProductEntryHelpers".into(),
                list(products(
                    valid_at,
                    bytes.len().saturating_sub(valid_at) / 2,
                )?),
            );
            Value::Object(out)
        }
        other => {
            return Err(invalid(format!("the list type \"{other}\" is not viewed")));
        }
    })
}

/// The kinds of list `patch` knows.
pub const KINDS: [&str; 30] = [
    "trsr",
    "item",
    "fmlv",
    "lvup",
    "bons",
    "atkp",
    "plrp",
    "cmd",
    "enmp",
    "sklt",
    "przt",
    "magc",
    "btlv",
    "vtbl",
    "limt",
    "went",
    "sstm",
    "prty",
    "fmab",
    "lvpm",
    "objentry",
    "slct",
    "localset",
    "jigsaw",
    "shop",
    "arif",
    "place",
    "soundinfo",
    "libretto",
    "memt",
];

/// The kinds of synthesis list (`synthpatch`) `patch` knows.
pub const SYNTH_KINDS: [&str; 3] = ["recipe", "condition", "level"];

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
                    // OpenKH keys a bonus's rows by the character's name as
                    // written; a name outside its list matches no row the
                    // game has and is added as its own, with the id the
                    // row itself gives (PatcherProcessor, "bons").
                    let character = named(CHARACTERS, character, "a character").ok();
                    let mut new = typed(BONS, value)?;
                    let given =
                        |key: &str| value.as_object().is_some_and(|m| get(m, key).is_some());
                    if !given("RewardId") {
                        new.insert("RewardId".into(), Value::from(reward));
                    }
                    if !given("CharacterId") {
                        new.insert("CharacterId".into(), Value::from(character.unwrap_or(0)));
                    }
                    match table.records.iter().position(|r| {
                        int(r, "RewardId") == reward && Some(int(r, "CharacterId")) == character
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
        "went" => went(old, yaml),
        "sstm" => {
            let mut out = old.to_vec();
            let mut rec = record_at(old, 0, SSTM)?;
            set_given(SSTM, &mut rec, yaml, "sstm")?;
            put_record(&mut out, 0, SSTM, &rec)?;
            Ok(out)
        }
        "prty" => prty(old, yaml),
        "fmab" => fmab(old, yaml),
        "lvpm" => {
            // Ninety-nine levels, no header; a level is its place.
            let mut out = old.to_vec();
            for item in items(yaml)? {
                let level = field_of(item, "Level", K::U16)?;
                let rec = typed(LVPM, item)?;
                let at = usize::try_from(level).unwrap_or(usize::MAX);
                put_record(&mut out, at.saturating_mul(record_size(LVPM)), LVPM, &rec)
                    .map_err(|_| invalid(format!("the table has no level {level}")))?;
            }
            Ok(out)
        }
        "objentry" => objentry(old, yaml),
        "slct" => keyed(old, yaml, SLCT, 2, &["Id"]),
        "localset" => keyed(old, yaml, LOCALSET, 1, &["ProgramId"]),
        "jigsaw" => {
            let mut table = read_table(old, JIGSAW, false, 2)?;
            for item in items(yaml)? {
                let item = squeezed(item, "World");
                upsert(
                    &mut table.records,
                    typed(JIGSAW, &item)?,
                    &["Picture", "Part"],
                );
            }
            let mut out = Vec::with_capacity(old.len());
            write_table(&table, JIGSAW, false, &mut out);
            out.extend(&table.rest);
            Ok(out)
        }
        "shop" => shop(old, yaml),
        "arif" => arif(old, yaml),
        "place" => {
            // Two numbers per room, no header.
            let size = record_size(PLACE);
            let whole = old.len() / size * size;
            let mut records: Vec<Rec> = old[..whole]
                .chunks_exact(size)
                .map(|r| read_record(PLACE, r))
                .collect();
            for item in items(yaml)? {
                let index = field_of(item, "Index", K::I32)?;
                put_at(&mut records, index, typed(PLACE, item)?, PLACE)?;
            }
            let mut out = Vec::with_capacity(old.len());
            for rec in &records {
                write_record(PLACE, rec, &mut out);
            }
            out.extend(&old[whole..]);
            Ok(out)
        }
        "soundinfo" => {
            // A 32-bit count, then the rooms.
            let count = if old.is_empty() {
                0
            } else {
                u32_at(old, 0)? as usize
            };
            let size = record_size(SOUNDINFO);
            let end = count
                .checked_mul(size)
                .and_then(|n| n.checked_add(4))
                .filter(|end| *end <= old.len().max(4))
                .ok_or_else(|| invalid("the table's count runs past its end"))?;
            let mut records: Vec<Rec> = old
                .get(4..end)
                .unwrap_or_default()
                .chunks_exact(size)
                .map(|r| read_record(SOUNDINFO, r))
                .collect();
            for item in items(yaml)? {
                let index = field_of(item, "Index", K::I32)?;
                put_at(&mut records, index, typed(SOUNDINFO, item)?, SOUNDINFO)?;
            }
            let mut out = (records.len() as u32).to_le_bytes().to_vec();
            for rec in &records {
                write_record(SOUNDINFO, rec, &mut out);
            }
            out.extend(old.get(end..).unwrap_or_default());
            Ok(out)
        }
        "libretto" => libretto(old, yaml),
        "memt" => memt(old, yaml),
        "recipe" => mixdata(old, yaml, RECIPE, b"MIRE", "Id", None),
        "condition" => mixdata(old, yaml, CONDITION, b"MICO", "TextId", None),
        "level" => mixdata(old, yaml, MOOGLE_LEVEL, b"MILV", "Title", None),
        // The Creator Kit's row recipes (`creator::game_rows`): a record
        // keeps every field the recipe leaves out (`merge_given`). The
        // Moogle's save has a bit for each result of 32 recipes
        // (`player::synthesis::Save::known`), so the table is not grown
        // past them.
        "recipe_given" => mixdata(old, yaml, RECIPE, b"MIRE", "Id", Some(32)),
        // (A puzzle piece the game does not have is not added: the save
        // has no place for it.)
        "jigsaw_given" => {
            let mut table = read_table(old, JIGSAW, false, 2)?;
            let most = table.records.len();
            for item in items(yaml)? {
                merge_given(&mut table.records, JIGSAW, item, &["Picture", "Part"], most)?;
            }
            let mut out = Vec::with_capacity(old.len());
            write_table(&table, JIGSAW, false, &mut out);
            out.extend(&table.rest);
            Ok(out)
        }
        // The tables with no writer but rows changed in place.
        other if crate::table_rows::KINDS.contains(&other) => {
            crate::table_rows::patch(other, old, yaml)
        }
        // Not a merge: the mod's YAML is the whole spawn set.
        "spawnpoint" => spawn_points(yaml),
        // Mythril Studio's room maker: the spawn set with its exits shut
        // (the YAML is not read).
        "spawnexits" => spawn_exits_off(old),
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

// The kinds below follow OpenKh.Kh2's Went, Pref/{Sstm,Prty,Fmab},
// Battle/Lvpm, Objentry, Slct, Localset, Jigsaw, SystemData/{Shop,Arif,Memt},
// Place, Soundinfo and Libretto, and their arms of PatchList.

fn u32_at(bytes: &[u8], at: usize) -> io::Result<u32> {
    crate::bytes::or_invalid(crate::bytes::u32_le(bytes, at), "the table ends early")
}

fn u16_at(bytes: &[u8], at: usize) -> io::Result<u16> {
    crate::bytes::or_invalid(crate::bytes::u16_le(bytes, at), "the table ends early")
}

/// The record of `fields` at byte `at`.
fn record_at(bytes: &[u8], at: usize, fields: &[Fd]) -> io::Result<Rec> {
    let size = record_size(fields);
    at.checked_add(size)
        .and_then(|end| bytes.get(at..end))
        .map(|b| read_record(fields, b))
        .ok_or_else(|| invalid("a record runs past the table's end"))
}

/// `rec` written over the bytes at `at`.
fn put_record(out: &mut [u8], at: usize, fields: &[Fd], rec: &Rec) -> io::Result<()> {
    let mut bytes = Vec::with_capacity(record_size(fields));
    write_record(fields, rec, &mut bytes);
    at.checked_add(bytes.len())
        .and_then(|end| out.get_mut(at..end))
        .ok_or_else(|| invalid("a record runs past the table's end"))?
        .copy_from_slice(&bytes);
    Ok(())
}

/// One number of a YAML record.
fn field_of(item: &Value, key: &str, kind: K) -> io::Result<i64> {
    let given = item
        .as_object()
        .and_then(|map| get(map, key))
        .unwrap_or(&Value::Null);
    Ok(number(kind, given, key)?.as_i64().unwrap_or(0))
}

/// Only the fields the YAML names changed (an unknown name is refused, as
/// OpenKH refuses it).
fn set_given(fields: &[Fd], rec: &mut Rec, yaml: &Value, what: &str) -> io::Result<()> {
    for (key, value) in entries(yaml)? {
        let fd = fields
            .iter()
            .find(|fd| fd.name.eq_ignore_ascii_case(key))
            .ok_or_else(|| invalid(format!("{what} has no field \"{key}\"")))?;
        let mut one = Rec::new();
        one.insert(fd.name.to_owned(), value.clone());
        let mut typed_one = typed(std::slice::from_ref(fd), &Value::Object(one))?;
        if let Some(v) = typed_one.remove(fd.name) {
            rec.insert(fd.name.to_owned(), v);
        }
    }
    Ok(())
}

/// A row recipe's record merged in field by field: the first record equal
/// to it in every one of `keys` keeps each field the YAML leaves out. With
/// no such record it is added, its other fields zero, while the table has
/// fewer than `most` records; after that it is refused.
fn merge_given(
    records: &mut Vec<Rec>,
    fields: &[Fd],
    item: &Value,
    keys: &[&str],
    most: usize,
) -> io::Result<()> {
    let key = typed(fields, item)?;
    let found = records
        .iter()
        .position(|old| keys.iter().all(|k| int(old, k) == int(&key, k)));
    let at = match found {
        Some(at) => at,
        None if records.len() < most => {
            records.push(typed(fields, &Value::Null)?);
            records.len() - 1
        }
        None => {
            let named: Vec<String> = keys
                .iter()
                .map(|k| format!("{k} {}", int(&key, k)))
                .collect();
            return Err(invalid(format!(
                "the table has no record with {} and takes no more than the {} it holds",
                named.join(", "),
                records.len()
            )));
        }
    };
    set_given(fields, &mut records[at], item, "the record")
}

/// `rec` at place `index` of `records`: in place of the one there, or
/// after blank records up to it.
fn put_at(records: &mut Vec<Rec>, index: i64, rec: Rec, fields: &[Fd]) -> io::Result<()> {
    let i = usize::try_from(index).map_err(|_| invalid(format!("{index} is not an index")))?;
    if i > 1 << 20 {
        return Err(invalid(format!("the index {index} is too large")));
    }
    while records.len() < i {
        records.push(typed(fields, &Value::Null)?);
    }
    if i == records.len() {
        records.push(rec);
    } else {
        records[i] = rec;
    }
    Ok(())
}

/// The YAML record with the spaces taken out of one text field ("End of
/// Sea" as `EndofSea`), as OpenKH reads world names.
fn squeezed(item: &Value, key: &str) -> Value {
    let mut item = item.clone();
    if let Some(map) = item.as_object_mut() {
        let found = map.keys().find(|k| k.eq_ignore_ascii_case(key)).cloned();
        if let Some(Value::String(text)) = found.and_then(|k| map.get_mut(&k)) {
            text.retain(|c| c != ' ');
        }
    }
    item
}

/// The worlds by OpenKH's names for them (PatcherProcessor's worldIndexMap
/// and Jigsaw's WorldList), spaces left out.
#[rustfmt::skip]
const WORLDS: Names = &[
    ("worldzz", 0), ("ZZ", 0), ("EndofSea", 1), ("TwilightTown", 2), ("DestinyIsland", 3),
    ("HollowBastion", 4), ("BeastsCastle", 5), ("OlympusColiseum", 6), ("Agrabah", 7),
    ("TheLandOfDragons", 8), ("100AcreWood", 9), ("HundredAcreWood", 9), ("PrideLand", 10),
    ("Atlantica", 11), ("DisneyCastle", 12), ("TimelessRiver", 13), ("HalloweenTown", 14),
    ("WorldMap", 15), ("PortRoyal", 16), ("SpaceParanoids", 17), ("TheWorldThatNeverWas", 18),
];

fn world(name: &str) -> io::Result<i64> {
    let name: String = name.chars().filter(|c| *c != ' ').collect();
    // (A made world is named by its own name or its code, `crate::worlds`.)
    match crate::worlds::index(&name).filter(|w| !crate::worlds::of_game(*w)) {
        Some(w) => Ok(i64::from(w)),
        None => named(WORLDS, &name, "a world"),
    }
}

/// The weapon lists' sets by OpenKH's names (wentNameMap).
#[rustfmt::skip]
const WENT_SETS: Names = &[
    ("Sora", 1), ("SoraNM", 11), ("Donald", 17), ("DonaldNM", 19), ("Goofy", 20),
    ("GoofyLK", 21), ("GoofyNM", 22), ("Aladdin", 23), ("Auron", 24), ("Mulan", 25),
    ("Ping", 26), ("Tron", 27), ("Mickey", 28), ("Beast", 31), ("Jack", 32), ("Simba", 33),
    ("Sparrow", 34), ("Riku", 35), ("SparrowHuman", 36), ("SoraTR", 37), ("SoraWI", 43),
    ("DonaldTR", 49), ("DonaldWI", 50), ("GoofyTR", 51), ("GoofyWI", 52),
];

/// The weapon lists: 70 offsets (in 4-byte words, several sharing a set),
/// then the sets, each its size in words (itself included) and its ids.
fn went(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    const HEADS: usize = 70;
    if old.len() < HEADS * 4 {
        return Err(invalid("the weapon table is shorter than its header"));
    }
    let heads: Vec<u32> = (0..HEADS)
        .map(|i| u32_at(old, i * 4))
        .collect::<io::Result<_>>()?;
    let mut offsets: Vec<u32> = heads.iter().copied().filter(|o| *o != 0).collect();
    offsets.sort_unstable();
    offsets.dedup();
    let mut sets: Vec<Vec<u32>> = Vec::with_capacity(offsets.len());
    let mut end = HEADS * 4;
    for &offset in &offsets {
        let at = offset as usize * 4;
        let size = u32_at(old, at)? as usize;
        let ids = (1..size.max(1))
            .map(|i| u32_at(old, at + i * 4))
            .collect::<io::Result<Vec<_>>>()?;
        end = end.max(at + size.max(1) * 4);
        sets.push(ids);
    }
    for (name, slots) in entries(yaml)? {
        let head = named(WENT_SETS, name, "a weapon set")? as usize;
        let offset = heads[head];
        if offset == 0 {
            continue;
        }
        let set = &mut sets[offsets.binary_search(&offset).unwrap()];
        for (slot, id) in entries(slots)? {
            let slot = usize::try_from(named(&[], slot, "a weapon slot")?)
                .ok()
                .filter(|s| *s < 1 << 16)
                .ok_or_else(|| invalid(format!("{slot} is not a weapon slot")))?;
            while set.len() <= slot {
                set.push(0);
            }
            set[slot] = number(K::U32, id, "a weapon id")?.as_i64().unwrap_or(0) as u32;
        }
    }
    let mut out = vec![0; HEADS * 4];
    let mut moved = Vec::with_capacity(offsets.len());
    for ids in &sets {
        moved.push((out.len() / 4) as u32);
        out.extend((ids.len() as u32 + 1).to_le_bytes());
        for id in ids {
            out.extend(id.to_le_bytes());
        }
    }
    for (i, head) in heads.iter().enumerate() {
        let new = match offsets.binary_search(head) {
            Ok(set) if *head != 0 => moved[set],
            _ => 0,
        };
        out[i * 4..i * 4 + 4].copy_from_slice(&new.to_le_bytes());
    }
    out.extend(old.get(end..).unwrap_or_default());
    Ok(out)
}

#[rustfmt::skip]
const SSTM: &[Fd] = &[
    f("MagicCode", K::I32), f("Unknown", K::I32), f("CeilingStop", K::F32),
    f("CeilingDisableCommandTime", K::F32), f("HangRangeH", K::F32), f("HangRangeL", K::F32),
    f("HangRangeXZ", K::F32), f("FallMax", K::F32), f("BlowBrakeXZ", K::F32),
    f("BlowMinXZ", K::F32), f("BlowBrakeUp", K::F32), f("BlowUp", K::F32),
    f("BlowSpeed", K::F32), f("BlowToHitBack", K::F32), f("HitBack", K::F32),
    f("HitBackSmall", K::F32), f("HitBackToJump", K::F32), f("FlyBlowBrake", K::F32),
    f("FlyBlowStop", K::F32), f("FlyBlowUpAdjust", K::F32), f("MagicJump", K::F32),
    f("LockOnRange", K::F32), f("LockOnReleaseRange", K::F32), f("StunRecovery", K::F32),
    f("StunRecoveryHp", K::F32), f("StunRelax", K::F32), f("DriveEnemy", K::F32),
    f("ChangeTimeEnemy", K::F32), f("DriveTime", K::F32), f("DriveTimeRelax", K::F32),
    f("ChangeTimeAddRate", K::F32), f("ChangeTimeSubRate", K::F32), f("MpDriveRate", K::F32),
    f("MpToMpDrive", K::F32), f("SummonTimeRelax", K::F32), f("SummonPrayTime", K::F32),
    f("SummonPrayTimeSkip", K::F32), f("AntiFormDriveCount", K::I32),
    f("AntiFormSubCount", K::I32), f("AntiFormDamageRate", K::F32), f("FinalFormRate", K::F32),
    f("FinalFormMulRate", K::F32), f("FinalFormMaxRate", K::F32), f("FinalFormSubCount", K::I32),
    f("AttackDistanceToSpeed", K::F32), f("AlCarpetDashInner", K::F32),
    f("AlCarpetDashDelay", K::F32), f("AlCarpetDashAcceleration", K::F32),
    f("AlCarpetDashBrake", K::F32), f("LkDashDriftInner", K::F32), f("LkDashDriftTime", K::F32),
    f("LkDashAccelerationDrift", K::F32), f("LkDashAccelerationStop", K::F32),
    f("LkDashDriftSpeed", K::F32), f("LkMagicJump", K::F32), f("MickeyChargeWait", K::F32),
    f("MickeyDownRate", K::F32), f("MickeyMinRate", K::F32), f("LmSwimSpeed", K::F32),
    f("LmSwimControl", K::F32), f("LmSwimAcceleration", K::F32),
    f("LmDolphinAcceleration", K::F32), f("LmDolphinSpeedMax", K::F32),
    f("LmDolphinSpeedMin", K::F32), f("LmDolphinSpeedMaxDistance", K::F32),
    f("LmDolphinSpeedMinDistance", K::F32), f("LmDolphinRotationMax", K::F32),
    f("LmDolphinRotationDistance", K::F32), f("LmDolphinRotationMaxDistance", K::F32),
    f("LmDolphinDistanceToTime", K::F32), f("LmDolphinTimeMax", K::F32),
    f("LmDolphinTimeMin", K::F32), f("LmDolphinNearSpeed", K::F32),
    f("DriveBerserkAttack", K::I32), f("MpHaste", K::F32), f("MpHastera", K::F32),
    f("MpHastega", K::F32), f("DrawRange", K::F32), f("ComboDamageUp", K::I32),
    f("ReactionDamageUp", K::I32), f("DamageDrive", K::F32), f("DriveBoost", K::F32),
    f("FormBoost", K::F32), f("ExpChance", K::F32), f("Defender", K::I32),
    f("ElementUp", K::I32), f("DamageAspir", K::F32), f("HyperHeal", K::F32),
    f("CombinationBoost", K::F32), f("PrizeUp", K::F32), f("LuckUp", K::F32),
    f("ItemUp", K::I32), f("AutoHeal", K::F32), f("SummonBoost", K::F32),
    f("DriveConvert", K::F32), f("DefenseMaster", K::F32), f("DefenseMasterRatio", K::I32),
];

#[rustfmt::skip]
const PRTY: &[Fd] = &[
    f("WalkSpeed", K::F32), f("RunSpeed", K::F32), f("JumpHeight", K::F32),
    f("TurnSpeed", K::F32), f("HangHeight", K::F32), f("HangMargin", K::F32),
    f("StunTime", K::F32), f("MpChargeTime", K::F32), f("UpDownSpeed", K::F32),
    f("DashSpeed", K::F32), f("Acceleration", K::F32), f("Brake", K::F32),
    f("Subjective", K::F32),
];

/// The movement records' owners (Prty.CharacterMap; the table's entry is
/// one more).
#[rustfmt::skip]
const PRTY_CHARACTERS: Names = &[
    ("Sora", 0), ("ValorForm", 1), ("WisdomForm", 2), ("MasterForm", 3), ("FinalForm", 4),
    ("AntiForm", 5), ("SoraLK", 6), ("SoraLM", 7), ("Donald", 8), ("DonaldLK", 9),
    ("DonaldLM", 10), ("Goofy", 11), ("GoofyLK", 12), ("Aladdin", 13), ("Auron", 14),
    ("Mulan", 15), ("Ping", 16), ("Tron", 17), ("Mickey", 18), ("Beast", 19), ("Jack", 20),
    ("Simba", 21), ("Sparrow", 22), ("Riku", 23), ("MagicCarpet", 24), ("LightCycle", 25),
    ("SoraDie", 26), ("Unknown1", 27), ("Unknown2", 28), ("GummiShip", 29),
    ("RedRocket", 30), ("Neverland", 31), ("Session", 32), ("LimitForm", 33),
];

/// A count and that many byte offsets: the record of entry `index`.
fn offset_of(old: &[u8], index: usize) -> io::Result<Option<usize>> {
    let count = u32_at(old, 0)? as usize;
    if index >= count {
        return Ok(None);
    }
    Ok(Some(u32_at(old, 4 + index * 4)? as usize))
}

/// Movement: only the named fields of a character's record change, where
/// the record is (characters can share one).
fn prty(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    let mut out = old.to_vec();
    for (character, fields) in entries(yaml)? {
        let index = named(PRTY_CHARACTERS, character, "a character")? as usize + 1;
        let at = offset_of(old, index)?
            .ok_or_else(|| invalid(format!("the table has no {character}")))?;
        let mut rec = record_at(&out, at, PRTY)?;
        set_given(PRTY, &mut rec, fields, character)?;
        put_record(&mut out, at, PRTY, &rec)?;
    }
    Ok(out)
}

#[rustfmt::skip]
const FMAB: &[Fd] = &[
    f("HighJumpHeight", K::F32), f("AirDodgeHeight", K::F32), f("AirDodgeSpeed", K::F32),
    f("AirSlideTime", K::F32), f("AirSlideSpeed", K::F32), f("AirSlideBrake", K::F32),
    f("AirSlideStopBrake", K::F32), f("AirSlideInvulnerableFrames", K::F32),
    f("GlideSpeed", K::F32), f("GlideFallRatio", K::F32), f("GlideFallHeight", K::F32),
    f("GlideFallMax", K::F32), f("GlideAcceleration", K::F32), f("GlideStartHeight", K::F32),
    f("GlideEndHeight", K::F32), f("GlideTurnSpeed", K::F32),
    f("DodgeRollInvulnerableFrames", K::F32),
];

/// Growth abilities by level: each `Entries` record given replaces that
/// level's whole record; a level the table does not have is skipped.
fn fmab(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    let mut out = old.to_vec();
    let empty = Rec::new();
    let map = yaml.as_object().unwrap_or(&empty);
    for (level, value) in entries(get(map, "Entries").unwrap_or(&Value::Null))? {
        let level = named(&[], level, "a level")?;
        let Some(at) = usize::try_from(level)
            .ok()
            .map(|i| offset_of(old, i))
            .transpose()?
            .flatten()
        else {
            continue;
        };
        put_record(&mut out, at, FMAB, &typed(FMAB, value)?)?;
    }
    Ok(out)
}

const LVPM: &[Fd] = &[
    f("HpMultiplier", K::U16),
    f("Strength", K::U16),
    f("Defense", K::U16),
    f("MaxStrength", K::U16),
    f("MinStrength", K::U16),
    f("Experience", K::U16),
];

#[rustfmt::skip]
const OBJECT_TYPES: Names = &[
    ("PLAYER", 0), ("FRIEND", 1), ("NPC", 2), ("BOSS", 3), ("ZAKO", 4), ("WEAPON", 5),
    ("E_WEAPON", 6), ("SP", 7), ("F_OBJ", 8), ("BTLNPC", 9), ("TREASURE", 0xa),
    ("SUBMENU", 0xb), ("L_BOSS", 0xc), ("G_OBJ", 0xd), ("MEMO", 0xe), ("RTN", 0xf),
    ("MINIGAME", 0x10), ("WORLDMAP", 0x11), ("PRIZEBOX", 0x12), ("SUMMON", 0x13),
    ("SHOP", 0x14), ("L_ZAKO", 0x15), ("MASSEFFECT", 0x16), ("E_OBJ", 0x17), ("JIGSAW", 0x18),
];

#[rustfmt::skip]
const OBJECT_FORMS: Names = &[
    ("SoraRoxasDefault", 0), ("ValorForm", 1), ("WisdomForm", 2), ("LimitForm", 3),
    ("MasterForm", 4), ("FinalForm", 5), ("AntiForm", 6), ("LionKingSora", 7),
    ("AtlanticaSora", 8), ("SoraCarpet", 9), ("RoxasDualWield", 0xa), ("Default", 0xb),
    ("CubeCardForm", 0xc),
];

#[rustfmt::skip]
const OBJENTRY: &[Fd] = &[
    f("ObjectId", K::U32),
    f("ObjectType", K::Enum(1, OBJECT_TYPES)),
    f("SubType", K::U8),
    f("DrawPriority", K::U8),
    f("WeaponJoint", K::U8),
    n("ModelName", K::Text, 32),
    n("AnimationName", K::Text, 32),
    f("Flags", K::U16),
    f("ObjectTargetType", K::Enum(1, &[("M", 0), ("S", 1), ("L", 2)])),
    f("Padding", K::U8),
    f("NeoStatus", K::U16),
    f("NeoMoveset", K::U16),
    f("Weight", K::F32),
    f("SpawnLimiter", K::U8),
    f("Page", K::U8),
    f("ObjectShadowSize", K::Enum(1, &[
        ("NoShadow", 0), ("SmallShadow", 1), ("MiddleShadow", 2), ("LargeShadow", 3),
        ("SmallMovingShadow", 4), ("MiddleMovingShadow", 5), ("LargeMovingShadow", 6),
    ])),
    f("ObjectForm", K::Enum(1, OBJECT_FORMS)),
    f("SpawnObject1", K::U16),
    f("SpawnObject2", K::U16),
    f("SpawnObject3", K::U16),
    f("SpawnObject4", K::U16),
];

/// The object flags OpenKH also reads one by one, by bit.
const OBJECT_FLAGS: [&str; 8] = [
    "NoApdx",
    "Before",
    "FixColor",
    "Fly",
    "Scissoring",
    "IsPirate",
    "WallOcclusion",
    "Hift",
];

/// The object list: a map from object id to its whole record; the list is
/// written in id order.
fn objentry(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    let mut table = read_table(old, OBJENTRY, false, 3)?;
    for (key, value) in entries(yaml)? {
        let id = named(&[], key, "an object's id")?;
        let mut new = typed(OBJENTRY, value)?;
        if let Some(map) = value.as_object() {
            if get(map, "ObjectId").is_none() {
                new.insert("ObjectId".into(), Value::from(id));
            }
            let mut flags = int(&new, "Flags");
            for (bit, name) in OBJECT_FLAGS.iter().enumerate() {
                if let Some(v) = get(map, name) {
                    let on = number(K::U8, v, name)?.as_i64().unwrap_or(0) != 0;
                    flags = if on {
                        flags | 1 << bit
                    } else {
                        flags & !(1 << bit)
                    };
                }
            }
            new.insert("Flags".into(), Value::from(flags));
        }
        match table.records.iter().position(|r| int(r, "ObjectId") == id) {
            Some(i) => table.records[i] = new,
            None => table.records.push(new),
        }
    }
    table.records.sort_by_key(|r| int(r, "ObjectId"));
    let mut out = Vec::with_capacity(old.len());
    write_table(&table, OBJENTRY, false, &mut out);
    out.extend(&table.rest);
    Ok(out)
}

const SLCT: &[Fd] = &[
    f("Id", K::U16),
    f("ChoiceNum", K::U8),
    f("ChoiceDefault", K::U8),
    n(
        "Choice",
        K::Sub(&[f("Id", K::I16), f("MessageId", K::I16)]),
        4,
    ),
    f("BaseSequence", K::I16),
    f("TitleSequence", K::I16),
    f("Information", K::I32),
    f("EntryId", K::I32),
    f("Task", K::I32),
    f("PauseMode", K::U8),
    f("Flag", K::U8),
    f("SoundPause", K::U8),
    n("Padding", K::U8, 25),
];

const LOCALSET: &[Fd] = &[f("ProgramId", K::U16), f("MapNumber", K::U16)];

#[rustfmt::skip]
const JIGSAW: &[Fd] = &[
    f("Picture", K::Enum(1, &[
        ("Awakening", 0), ("Heart", 1), ("Duality", 2), ("Frontier", 3), ("Daylight", 4),
        ("Sunset", 5),
    ])),
    f("Part", K::U8),
    f("Text", K::U16),
    f("World", K::Enum(1, WORLDS)),
    f("Room", K::U8),
    f("JigsawIdWorld", K::U8),
    f("Unk07", K::U8),
    f("Unk08", K::U16),
];

#[rustfmt::skip]
const SHOP_ENTRY: &[Fd] = &[
    f("CommandArgument", K::U16), f("UnlockMenuFlag", K::U16), f("NameID", K::U16),
    f("ShopKeeperEntityID", K::U16), f("PosX", K::I16), f("PosY", K::I16), f("PosZ", K::I16),
    f("ExtraInventoryBitMask", K::U8), f("SoundID", K::U8), f("InventoryCount", K::U16),
    f("ShopID", K::U8), f("Unk19", K::U8), f("InventoryOffset", K::U16), f("Reserved", K::U16),
];

#[rustfmt::skip]
const SHOP_HELPER: &[Fd] = &[
    f("CommandArgument", K::U16), f("UnlockMenuFlag", K::U16), f("NameID", K::U16),
    f("ShopKeeperEntityID", K::U16), f("PosX", K::I16), f("PosY", K::I16), f("PosZ", K::I16),
    f("ExtraInventoryBitMask", K::U8), f("SoundID", K::U8), f("InventoryCount", K::U16),
    f("ShopID", K::U8), f("Unk19", K::U8), f("InventoryStartIndex", K::U32),
];

const INVENTORY: &[Fd] = &[
    f("UnlockEventID", K::U16),
    f("ProductCount", K::U16),
    f("ProductOffset", K::U16),
    f("Reserved", K::U16),
];

const INVENTORY_HELPER: &[Fd] = &[
    f("UnlockEventID", K::U16),
    f("ProductCount", K::U16),
    f("ProductStartIndex", K::U32),
];

const PRODUCT: &[Fd] = &[f("ItemID", K::U16)];

/// The shops: a header, the shops (each pointing at its first stock list),
/// the stock lists (each pointing at its first product), the products,
/// then the products that count as valid. A mod gives the first three by
/// place and the shops by ShopID; the offsets are worked out again.
fn shop(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    const HEAD: usize = 0x10;
    if old.len() < HEAD {
        return Err(invalid("the shop table is shorter than its header"));
    }
    let counts = [u16_at(old, 6)?, u16_at(old, 8)?, u16_at(old, 10)?].map(usize::from);
    let valid_at = u32_at(old, 12)? as usize;
    let (shop_size, stock_size) = (record_size(SHOP_ENTRY), record_size(INVENTORY));
    let read = |at: usize, count: usize, fields: &[Fd]| -> io::Result<Vec<Rec>> {
        (0..count)
            .map(|i| record_at(old, at + i * record_size(fields), fields))
            .collect()
    };
    let stock_base = HEAD + counts[0] * shop_size;
    let product_base = stock_base + counts[1] * stock_size;
    let mut shops = read(HEAD, counts[0], SHOP_ENTRY)?;
    for rec in &mut shops {
        let start = (int(rec, "InventoryOffset") - stock_base as i64) / stock_size as i64;
        rec.insert("InventoryStartIndex".into(), Value::from(start));
    }
    let mut stocks = read(stock_base, counts[1], INVENTORY)?;
    for rec in &mut stocks {
        let start = (int(rec, "ProductOffset") - product_base as i64) / 2;
        rec.insert("ProductStartIndex".into(), Value::from(start));
    }
    let mut products = read(product_base, counts[2], PRODUCT)?;
    let mut valid = read(valid_at, old.len().saturating_sub(valid_at) / 2, PRODUCT)?;

    let empty = Rec::new();
    let map = yaml.as_object().unwrap_or(&empty);
    let list = |key: &str| items(get(map, key).unwrap_or(&Value::Null));
    for item in list("ShopEntryHelpers")? {
        let new = typed(SHOP_HELPER, item)?;
        upsert(&mut shops, new, &["ShopID"]);
    }
    for item in list("InventoryEntryHelpers")? {
        let index = field_of(item, "InventoryIndex", K::I32)?;
        put_at(
            &mut stocks,
            index,
            typed(INVENTORY_HELPER, item)?,
            INVENTORY_HELPER,
        )?;
    }
    for (key, records) in [
        ("ProductEntryHelpers", &mut products),
        ("ValidProductEntryHelpers", &mut valid),
    ] {
        for item in list(key)? {
            let index = field_of(item, "ProductIndex", K::I32)?;
            put_at(records, index, typed(PRODUCT, item)?, PRODUCT)?;
        }
    }

    let stock_base = HEAD + shops.len() * shop_size;
    let product_base = stock_base + stocks.len() * stock_size;
    let valid_at = product_base + products.len() * 2;
    let mut out = old[..6].to_vec();
    for count in [shops.len(), stocks.len(), products.len()] {
        out.extend((count as u16).to_le_bytes());
    }
    out.extend((valid_at as u32).to_le_bytes());
    for rec in &mut shops {
        let at = stock_base as i64 + int(rec, "InventoryStartIndex") * stock_size as i64;
        rec.insert("InventoryOffset".into(), Value::from(at));
        rec.insert("Reserved".into(), Value::from(0));
        write_record(SHOP_ENTRY, rec, &mut out);
    }
    for rec in &mut stocks {
        let at = product_base as i64 + int(rec, "ProductStartIndex") * 2;
        rec.insert("ProductOffset".into(), Value::from(at));
        rec.insert("Reserved".into(), Value::from(0));
        write_record(INVENTORY, rec, &mut out);
    }
    for rec in products.iter().chain(&valid) {
        write_record(PRODUCT, rec, &mut out);
    }
    Ok(out)
}

#[rustfmt::skip]
const ARIF: &[Fd] = &[
    f("Flags", K::Enum(4, &[
        ("IsKnownArea", 1), ("IndoorArea", 2), ("Monochrome", 4), ("NoShadow", 8),
        ("HasGlow", 0x10),
    ])),
    f("Reverb", K::I32),
    f("SoundEffectBank1", K::I32),
    f("SoundEffectBank2", K::I32),
    n("Bgms", K::Sub(&[f("BgmField", K::U16), f("BgmBattle", K::U16)]), 8),
    f("Voice", K::U16),
    f("NavigationMapItem", K::U16),
    f("Command", K::U8),
    n("Reserved", K::U8, 11),
];

/// The rooms' settings by world: a count of worlds, each world's count of
/// rooms and where they start, then the rooms. A mod's field changes the
/// room only where it is not zero (as OpenKH merges it); rooms past the
/// end are added. An unknown world is skipped (OpenKH warns and uses the
/// first world).
fn arif(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    let size = record_size(ARIF);
    let version = if old.is_empty() { 1 } else { u32_at(old, 0)? };
    let count = if old.is_empty() {
        0
    } else {
        u32_at(old, 4)? as usize
    };
    if count > 0x100 {
        return Err(invalid("the room table's world count is too large"));
    }
    let mut worlds = Vec::with_capacity(count);
    let mut end = 8 + count * 4;
    for i in 0..count {
        let rooms = usize::from(u16_at(old, 8 + i * 4)?);
        let at = usize::from(u16_at(old, 10 + i * 4)?);
        let list = (0..rooms)
            .map(|r| record_at(old, at + r * size, ARIF))
            .collect::<io::Result<Vec<_>>>()?;
        end = end.max(at + rooms * size);
        worlds.push(list);
    }
    for (name, rooms) in entries(yaml)? {
        let Some(w) = world(name).ok().and_then(|w| usize::try_from(w).ok()) else {
            continue;
        };
        // A made world's rows come after the game's worlds (the table
        // carries its own world count).
        if w >= worlds.len() && w < crate::worlds::count() && !worlds.is_empty() {
            worlds.resize(w + 1, Vec::new());
        }
        let Some(list) = worlds.get_mut(w) else {
            continue;
        };
        for (room, patch) in entries(rooms)? {
            let room = usize::try_from(named(&[], room, "a room")?)
                .ok()
                .filter(|r| *r < 0x400)
                .ok_or_else(|| invalid(format!("{room} is not a room number")))?;
            while list.len() <= room {
                list.push(typed(ARIF, &Value::Null)?);
            }
            let new = typed(ARIF, patch)?;
            let given = patch.as_object().cloned().unwrap_or_default();
            let rec = &mut list[room];
            for key in [
                "Flags",
                "Reverb",
                "SoundEffectBank1",
                "SoundEffectBank2",
                "Voice",
                "NavigationMapItem",
                "Command",
            ] {
                if int(&new, key) != 0 {
                    rec.insert(key.into(), new[key].clone());
                }
            }
            let bgms_given = get(&given, "Bgms")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            if let (Some(Value::Array(old_bgms)), Some(Value::Array(new_bgms))) =
                (rec.get_mut("Bgms"), new.get("Bgms"))
            {
                for (old_bgm, new_bgm) in old_bgms.iter_mut().zip(new_bgms).take(bgms_given) {
                    if let (Some(o), Some(n)) = (old_bgm.as_object_mut(), new_bgm.as_object()) {
                        for key in ["BgmField", "BgmBattle"] {
                            if int(n, key) != 0 {
                                o.insert(key.into(), n[key].clone());
                            }
                        }
                    }
                }
            }
            if get(&given, "Reserved").is_some_and(|v| !v.is_null()) {
                rec.insert("Reserved".into(), new["Reserved"].clone());
            }
        }
    }
    let mut out = Vec::with_capacity(old.len());
    out.extend(version.to_le_bytes());
    out.extend((worlds.len() as u32).to_le_bytes());
    let mut at = 8 + worlds.len() * 4;
    for list in &worlds {
        // (The table keeps a world's place in 16 bits.)
        let place = u16::try_from(at)
            .map_err(|_| invalid("the room table has no place left for more rooms"))?;
        out.extend((list.len() as u16).to_le_bytes());
        out.extend(place.to_le_bytes());
        at += list.len() * size;
    }
    for rec in worlds.iter().flatten() {
        write_record(ARIF, rec, &mut out);
    }
    out.extend(old.get(end..).unwrap_or_default());
    Ok(out)
}

const PLACE: &[Fd] = &[f("MessageId", K::U16), f("Padding", K::U16)];

#[rustfmt::skip]
const SOUNDINFO: &[Fd] = &[
    f("Reverb", K::I16), f("Rate", K::I16), f("EnvironmentWAV", K::I16),
    f("EnvironmentSEB", K::I16), f("EnvironmentNUMBER", K::I16), f("EnvironmentSPOT", K::I16),
    f("FootstepWAV", K::I16), f("FootstepSORA", K::I16), f("FootstepDONALD", K::I16),
    f("FootstepGOOFY", K::I16), f("FootstepWORLDFRIEND", K::I16), f("FootstepOTHER", K::I16),
];

const TALK_LINE: &[Fd] = &[
    f("CodeType", K::U16),
    f("Unknown", K::U16),
    f("TextId", K::U32),
];

/// Talk messages: a header and count, each message's id, type and where
/// its lines start, then each message's lines (ended by a zero word). A
/// mod's message replaces the one with its id (type and every line), or
/// is added.
///
/// Unlike OpenKH, which reads every message as lines and writes them all
/// out again, the messages a mod leaves alone keep their bytes where they
/// are, and new lines go after them: the world map's messages of type 4
/// hold something other than lines, which a rewrite would lose.
fn libretto(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    let magic = if old.is_empty() { 3 } else { u32_at(old, 0)? };
    let count = if old.is_empty() {
        0
    } else {
        u32_at(old, 4)? as usize
    };
    let head = count
        .checked_mul(8)
        .map(|n| n + 8)
        .filter(|end| *end <= old.len().max(8))
        .ok_or_else(|| invalid("the talk table's count runs past its end"))?;
    // Each message: id, type, where its lines are, its new lines if any.
    let mut messages: Vec<(i64, i64, u32, Option<Vec<Rec>>)> = (0..count)
        .map(|i| {
            let at = 8 + i * 8;
            Ok((
                i64::from(u16_at(old, at)?),
                i64::from(u16_at(old, at + 2)?),
                u32_at(old, at + 4)?,
                None,
            ))
        })
        .collect::<io::Result<_>>()?;
    for item in items(yaml)? {
        let id = field_of(item, "TalkMessageId", K::U16)?;
        let kind = field_of(item, "Type", K::U16)?;
        let given = item
            .as_object()
            .and_then(|m| get(m, "Contents"))
            .unwrap_or(&Value::Null);
        let lines = items(given)?
            .iter()
            .map(|line| typed(TALK_LINE, line))
            .collect::<io::Result<Vec<_>>>()?;
        match messages.iter_mut().find(|m| m.0 == id) {
            Some(message) => *message = (id, kind, 0, Some(lines)),
            None => messages.push((id, kind, 0, Some(lines))),
        }
    }
    // Added messages move the old lines along by their size.
    let moved = (messages.len() - count) as u32 * 8;
    let mut out = Vec::with_capacity(old.len());
    out.extend(magic.to_le_bytes());
    out.extend((messages.len() as u32).to_le_bytes());
    out.extend(std::iter::repeat_n(0, messages.len() * 8));
    out.extend(old.get(head..).unwrap_or_default());
    for (i, (id, kind, at, lines)) in messages.iter().enumerate() {
        let at = match lines {
            Some(lines) => {
                let at = out.len() as u32;
                for line in lines {
                    write_record(TALK_LINE, line, &mut out);
                }
                out.extend([0; 4]);
                at
            }
            None => at.wrapping_add(moved),
        };
        let entry = 8 + i * 8;
        out[entry..entry + 2].copy_from_slice(&(*id as u16).to_le_bytes());
        out[entry + 2..entry + 4].copy_from_slice(&(*kind as u16).to_le_bytes());
        out[entry + 4..entry + 8].copy_from_slice(&at.to_le_bytes());
    }
    Ok(out)
}

const fn memt_entry(members: usize) -> [Fd; 8] {
    [
        f("WorldId", K::I16),
        f("CheckStoryFlag", K::I16),
        f("CheckStoryFlagNegation", K::I16),
        f("CheckArea", K::U8),
        f("Padding", K::U8),
        f("PlayerSize", K::I32),
        f("FriendSize", K::I32),
        n("Members", K::I16, members),
    ]
}

const MEMT_FINAL_MIX: &[Fd] = &memt_entry(18);
const MEMT_VANILLA: &[Fd] = &memt_entry(16);

const MEMBER_INDICES: &[Fd] = &[
    f("Player", K::U8),
    f("Friend1", K::U8),
    f("Friend2", K::U8),
    f("FriendWorld", K::U8),
];

/// The party models by world and story: a table of entries, then seven
/// sets of member places. A mod's entry, by index, takes every field
/// given (a story flag can name its world, adding 1024 per world); entries
/// past the end are added.
fn memt(old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    const SETS: usize = 7;
    let count = if old.len() >= 8 {
        u32_at(old, 4)? as usize
    } else {
        0
    };
    let vanilla = count
        .checked_mul(record_size(MEMT_VANILLA))
        .is_some_and(|n| old.len() == 8 + n + SETS * 4);
    let fields = if vanilla {
        MEMT_VANILLA
    } else {
        MEMT_FINAL_MIX
    };
    let mut table = read_table(old, fields, false, 5)?;
    let set_size = record_size(MEMBER_INDICES);
    let mut sets: Vec<Rec> = table
        .rest
        .chunks_exact(set_size)
        .take(SETS)
        .map(|r| read_record(MEMBER_INDICES, r))
        .collect();
    while sets.len() < SETS {
        sets.push(typed(MEMBER_INDICES, &Value::Null)?);
    }
    let rest = table
        .rest
        .get(SETS * set_size..)
        .unwrap_or_default()
        .to_vec();

    let empty = Rec::new();
    let map = yaml.as_object().unwrap_or(&empty);
    for item in items(get(map, "MemtEntries").unwrap_or(&Value::Null))? {
        let index = field_of(item, "Index", K::I32)?;
        let given = item.as_object().cloned().unwrap_or_default();
        let mut new = typed(fields, item)?;
        for (flag, of_world) in [
            ("CheckStoryFlag", "FlagForWorld"),
            ("CheckStoryFlagNegation", "NegationFlagForWorld"),
        ] {
            let name = get(&given, of_world).and_then(Value::as_str).unwrap_or("");
            if !name.trim().is_empty() {
                let flag_value = int(&new, flag) + world(name)? * 1024;
                new.insert(flag.into(), Value::from(flag_value));
            }
        }
        let i = usize::try_from(index).map_err(|_| invalid(format!("{index} is not an index")))?;
        // (OpenKH fails on an entry with no members; the old ones are kept.)
        if get(&given, "Members").is_none()
            && let Some(old) = table.records.get(i)
        {
            new.insert("Members".into(), old["Members"].clone());
        }
        put_at(&mut table.records, index, new, fields)?;
    }
    for item in items(get(map, "MemberIndices").unwrap_or(&Value::Null))? {
        let index = field_of(item, "Index", K::I32)?;
        let set = usize::try_from(index)
            .ok()
            .and_then(|i| sets.get_mut(i))
            .ok_or_else(|| invalid(format!("there is no member set {index}")))?;
        *set = typed(MEMBER_INDICES, item)?;
    }
    let mut out = Vec::with_capacity(old.len());
    write_table(&table, fields, false, &mut out);
    for set in &sets {
        write_record(MEMBER_INDICES, set, &mut out);
    }
    out.extend(rest);
    Ok(out)
}

#[rustfmt::skip]
const RECIPE: &[Fd] = &[
    f("Id", K::U16),
    f("Unlock", K::Enum(1, &[
        ("Recipe", 0), ("FreeDevelopment1", 1), ("FreeDevelopment2", 2),
        ("FreeDevelopment3", 3),
    ])),
    f("Rank", K::U8), f("Item", K::U16), f("UpgradedItem", K::U16),
    f("Ingredient1", K::U16), f("Ingredient1Amount", K::U16),
    f("Ingredient2", K::U16), f("Ingredient2Amount", K::U16),
    f("Ingredient3", K::U16), f("Ingredient3Amount", K::U16),
    f("Ingredient4", K::U16), f("Ingredient4Amount", K::U16),
    f("Ingredient5", K::U16), f("Ingredient5Amount", K::U16),
    f("Ingredient6", K::U16), f("Ingredient6Amount", K::U16),
];

#[rustfmt::skip]
const CONDITION: &[Fd] = &[
    f("TextId", K::U16),
    f("Reward", K::I16),
    f("Type", K::Enum(1, &[("Item", 0), ("ShopUpgrade", 1)])),
    f("MaterialType", K::U8),
    f("MaterialRank", K::U8),
    f("ItemCollect", K::Enum(1, &[("Stack", 0), ("Unique", 1)])),
    f("Count", K::I16),
    f("ShopUnlock", K::I16),
];

const MOOGLE_LEVEL: &[Fd] = &[
    f("Title", K::U16),
    f("Stat", K::U16),
    f("Enable", K::I16),
    f("Padding", K::U16),
    f("Exp", K::I32),
];

/// A synthesis list (OpenKh.Kh2/Mixdata/{Reci,Cond,Leve}_LP.cs and
/// PatchSynth): a four-letter mark, a version, a count and a blank word,
/// then the records; a mod's record replaces the one with the same `key`
/// or is added. With `given` (the most records the list may hold), a
/// record is merged in field by field instead (`merge_given`).
fn mixdata(
    old: &[u8],
    yaml: &Value,
    fields: &[Fd],
    mark: &[u8; 4],
    key: &str,
    given: Option<usize>,
) -> io::Result<Vec<u8>> {
    let (version, count) = if old.is_empty() {
        (2, 0)
    } else {
        (u32_at(old, 4)?, u32_at(old, 8)? as usize)
    };
    let size = record_size(fields);
    let end = count
        .checked_mul(size)
        .map(|n| n + 16)
        .filter(|end| *end <= old.len().max(16))
        .ok_or_else(|| invalid("the synthesis list's count runs past its end"))?;
    let mut records: Vec<Rec> = old
        .get(16..end)
        .unwrap_or_default()
        .chunks_exact(size)
        .map(|r| read_record(fields, r))
        .collect();
    for item in items(yaml)? {
        match given {
            Some(most) => merge_given(&mut records, fields, item, &[key], most)?,
            None => upsert(&mut records, typed(fields, item)?, &[key]),
        }
    }
    let mut out = Vec::with_capacity(old.len());
    out.extend(old.get(..4).unwrap_or(mark));
    out.extend(version.to_le_bytes());
    out.extend((records.len() as u32).to_le_bytes());
    out.extend(old.get(12..16).unwrap_or(&[0; 4]));
    for rec in &records {
        write_record(fields, rec, &mut out);
    }
    out.extend(old.get(end..).unwrap_or_default());
    Ok(out)
}

// Spawn sets (`spawnpoint`), OpenKh.Kh2/Ard/SpawnPoint.cs: a version (2)
// and count, then each set's 0x2c-byte header and its lists. The YAML,
// as OpenKH's spawn script tool writes it, gives the whole file; the
// reserved words it does not name are written as zero, as OpenKH does.

#[rustfmt::skip]
const SPAWN_HEAD: &[Fd] = &[
    f("Type", K::U8), f("Flag", K::U8), f("Id", K::I16), f("EntityCount", K::I16),
    f("EventActivatorCount", K::I16), f("WalkPathCount", K::I16),
    f("ReturnParameterCount", K::I16), f("SignalCount", K::I16), f("Reserved0e", K::I16),
    f("Reserved10", K::I32), f("Reserved14", K::I32), f("Reserved18", K::I32),
    f("Place", K::U8), f("Door", K::U8), f("World", K::U8), f("Unknown", K::U8),
    f("Unk20", K::I32), f("Unk24", K::I32), f("Unk28", K::I32),
];

#[rustfmt::skip]
const SPAWN_ENTITY: &[Fd] = &[
    f("ObjectId", K::I32), f("PositionX", K::F32), f("PositionY", K::F32),
    f("PositionZ", K::F32), f("RotationX", K::F32), f("RotationY", K::F32),
    f("RotationZ", K::F32), f("SpawnType", K::U8), f("SpawnArgument", K::U8),
    f("Serial", K::I16), f("Argument1", K::I32), f("Argument2", K::I32),
    f("ReactionCommand", K::I16), f("SpawnDelay", K::I16), f("Command", K::I16),
    f("SpawnRange", K::I16), f("Level", K::U8), f("Medal", K::U8),
    f("Reserved32", K::I16), f("Reserved34", K::I32), f("Reserved38", K::I32),
    f("Reserved3c", K::I32),
];

#[rustfmt::skip]
const SPAWN_ACTIVATOR: &[Fd] = &[
    f("Shape", K::I16), f("Option", K::I16), f("PositionX", K::F32), f("PositionY", K::F32),
    f("PositionZ", K::F32), f("ScaleX", K::F32), f("ScaleY", K::F32), f("ScaleZ", K::F32),
    f("RotationX", K::F32), f("RotationY", K::F32), f("RotationZ", K::F32),
    f("Flags", K::I32), f("Type", K::I16), f("OnBgGroup", K::U8), f("OffBgGroup", K::U8),
    f("Padding30", K::I32), f("Padding34", K::I32), f("Padding38", K::I32),
    f("Padding3c", K::I32),
];

#[rustfmt::skip]
const SPAWN_PATH: &[Fd] = &[
    f("Serial", K::I16), f("Count", K::I16), f("Flag", K::U8), f("Id", K::U8),
    f("Reserved", K::I16),
];

const SPAWN_POSITION: &[Fd] = &[f("X", K::F32), f("Y", K::F32), f("Z", K::F32)];

#[rustfmt::skip]
const SPAWN_RETURN: &[Fd] = &[
    f("Id", K::U8), f("Type", K::U8), f("Rate", K::U8), f("EntryType", K::U8),
    f("Argument04", K::I32), f("Argument08", K::I32), f("Argument0c", K::I32),
];

#[rustfmt::skip]
const SPAWN_SIGNAL: &[Fd] = &[
    f("SignalId", K::U16), f("Argument", K::U16), f("Action", K::U8),
    f("Padding05", K::U8), f("Padding06", K::U8), f("Padding07", K::U8),
];

/// Whether OpenKH's records have the field: the entity's and activator's
/// reserved words (Reserved32.., Padding30..) are not in them, and OpenKH
/// writes them as zero.
fn public(name: &str) -> bool {
    !(name.starts_with("Reserved3") || name.starts_with("Padding3"))
}

/// The record's fields OpenKH's YAML has, floats as text.
fn yaml_record(fields: &[Fd], rec: &Rec) -> Value {
    let mut map = Rec::new();
    for fd in fields.iter().filter(|fd| public(fd.name)) {
        let value = &rec[fd.name];
        let value = match fd.kind {
            K::F32 => Value::String(format!(
                "{}",
                f32::from_bits(value.as_i64().unwrap_or(0) as u32)
            )),
            _ => value.clone(),
        };
        map.insert(fd.name.to_owned(), value);
    }
    Value::Object(map)
}

/// A spawn set with its exits shut: every point of type 1 (an entrance's
/// or an exit's) loses its zones, so no walk into one leaves the room.
/// Everything else is copied byte for byte. For a room a mod builds in
/// place of one of the game's, whose own ways out lead through walls that
/// are no longer there (`creator::area`, `close_exits`).
fn spawn_exits_off(old: &[u8]) -> io::Result<Vec<u8>> {
    if old.len() < 8 {
        return Ok(old.to_vec());
    }
    let count = u32_at(old, 4)? as usize;
    let mut out = old[..8].to_vec();
    let mut at = 8;
    let slice = |from: usize, len: usize| -> io::Result<&[u8]> {
        from.checked_add(len)
            .and_then(|end| old.get(from..end))
            .ok_or_else(|| invalid("the spawn set ends early"))
    };
    for _ in 0..count.min(0x1000) {
        let head = record_at(old, at, SPAWN_HEAD)?;
        let head_bytes = slice(at, record_size(SPAWN_HEAD))?;
        at += head_bytes.len();
        let n = |key: &str| usize::try_from(int(&head, key)).unwrap_or(0);
        let entities = slice(at, n("EntityCount") * record_size(SPAWN_ENTITY))?;
        at += entities.len();
        let zones = slice(at, n("EventActivatorCount") * record_size(SPAWN_ACTIVATOR))?;
        at += zones.len();
        let rest_from = at;
        for _ in 0..n("WalkPathCount") {
            let path = record_at(old, at, SPAWN_PATH)?;
            at += record_size(SPAWN_PATH);
            at += usize::try_from(int(&path, "Count")).unwrap_or(0) * record_size(SPAWN_POSITION);
        }
        at += n("ReturnParameterCount") * record_size(SPAWN_RETURN);
        at += n("SignalCount") * record_size(SPAWN_SIGNAL);
        let rest = slice(rest_from, at - rest_from)?;
        let shut = int(&head, "Type") == 1 && !zones.is_empty();
        let mut head_out = head_bytes.to_vec();
        if shut {
            // (EventActivatorCount, the i16 at +6.)
            head_out[6..8].copy_from_slice(&0i16.to_le_bytes());
        }
        out.extend(head_out);
        out.extend(entities);
        if !shut {
            out.extend(zones);
        }
        out.extend(rest);
    }
    // (Anything after the last point stays.)
    out.extend(old.get(at..).unwrap_or_default());
    Ok(out)
}

/// A spawn set as the YAML OpenKH's tool writes for it (field names and
/// nesting), for checking that `patch("spawnpoint")` writes it back.
pub fn spawn_points_yaml(bytes: &[u8]) -> io::Result<Value> {
    let count = if bytes.is_empty() {
        0
    } else {
        u32_at(bytes, 4)? as usize
    };
    let mut at = 8;
    let take = |fields: &[Fd], at: &mut usize| -> io::Result<Rec> {
        let rec = record_at(bytes, *at, fields)?;
        *at += record_size(fields);
        Ok(rec)
    };
    let mut sets = Vec::new();
    for _ in 0..count.min(0x1000) {
        let head = take(SPAWN_HEAD, &mut at)?;
        let mut set = Rec::new();
        for key in ["Type", "Flag", "Id"] {
            set.insert(key.into(), head[key].clone());
        }
        let mut teleport = Rec::new();
        for key in ["Place", "Door", "World", "Unknown"] {
            teleport.insert(key.into(), head[key].clone());
        }
        set.insert("Teleport".into(), Value::Object(teleport));
        for key in ["Unk20", "Unk24"] {
            set.insert(key.into(), head[key].clone());
        }
        let mut list = |key: &str, count: &str, fields: &[Fd], at: &mut usize| -> io::Result<()> {
            let items = (0..int(&head, count))
                .map(|_| take(fields, at).map(|r| yaml_record(fields, &r)))
                .collect::<io::Result<Vec<_>>>()?;
            set.insert(key.into(), Value::Array(items));
            Ok(())
        };
        list("Entities", "EntityCount", SPAWN_ENTITY, &mut at)?;
        list(
            "EventActivators",
            "EventActivatorCount",
            SPAWN_ACTIVATOR,
            &mut at,
        )?;
        let mut paths = Vec::new();
        for _ in 0..int(&head, "WalkPathCount") {
            let path = take(SPAWN_PATH, &mut at)?;
            let mut map = Rec::new();
            for key in ["Serial", "Flag", "Id"] {
                map.insert(key.into(), path[key].clone());
            }
            let positions = (0..int(&path, "Count"))
                .map(|_| take(SPAWN_POSITION, &mut at).map(|r| yaml_record(SPAWN_POSITION, &r)))
                .collect::<io::Result<Vec<_>>>()?;
            map.insert("Positions".into(), Value::Array(positions));
            paths.push(Value::Object(map));
        }
        let returns = (0..int(&head, "ReturnParameterCount"))
            .map(|_| take(SPAWN_RETURN, &mut at).map(|r| yaml_record(SPAWN_RETURN, &r)))
            .collect::<io::Result<Vec<_>>>()?;
        let signals = (0..int(&head, "SignalCount"))
            .map(|_| take(SPAWN_SIGNAL, &mut at).map(|r| yaml_record(SPAWN_SIGNAL, &r)))
            .collect::<io::Result<Vec<_>>>()?;
        set.insert("WalkPath".into(), Value::Array(paths));
        set.insert("ReturnParameters".into(), Value::Array(returns));
        set.insert("Signals".into(), Value::Array(signals));
        sets.push(Value::Object(set));
    }
    Ok(Value::Array(sets))
}

/// The YAML record without the fields OpenKH's record does not have.
fn public_only(fields: &[Fd], item: &Value) -> Value {
    match item {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| {
                    fields
                        .iter()
                        .find(|fd| fd.name.eq_ignore_ascii_case(k))
                        .is_some_and(|fd| public(fd.name))
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The spawn set the YAML describes.
fn spawn_points(yaml: &Value) -> io::Result<Vec<u8>> {
    let sets = items(yaml)?;
    let mut out = Vec::new();
    out.extend(2u32.to_le_bytes());
    out.extend((sets.len() as u32).to_le_bytes());
    let empty = Rec::new();
    for set in sets {
        let map = set.as_object().unwrap_or(&empty);
        let list = |key: &str| items(get(map, key).unwrap_or(&Value::Null));
        let mut head = typed(SPAWN_HEAD, &Value::Null)?;
        for (key, kind) in [
            ("Type", K::U8),
            ("Flag", K::U8),
            ("Id", K::I16),
            ("Unk20", K::I32),
            ("Unk24", K::I32),
        ] {
            head.insert(key.into(), Value::from(field_of(set, key, kind)?));
        }
        let teleport = get(map, "Teleport").unwrap_or(&Value::Null);
        for key in ["Place", "Door", "World", "Unknown"] {
            head.insert(key.into(), Value::from(field_of(teleport, key, K::U8)?));
        }
        for (key, count) in [
            ("Entities", "EntityCount"),
            ("EventActivators", "EventActivatorCount"),
            ("WalkPath", "WalkPathCount"),
            ("ReturnParameters", "ReturnParameterCount"),
            ("Signals", "SignalCount"),
        ] {
            head.insert(count.into(), Value::from(list(key)?.len()));
        }
        write_record(SPAWN_HEAD, &head, &mut out);
        for (key, fields) in [
            ("Entities", SPAWN_ENTITY),
            ("EventActivators", SPAWN_ACTIVATOR),
        ] {
            for item in list(key)? {
                let rec = typed(fields, &public_only(fields, item))?;
                write_record(fields, &rec, &mut out);
            }
        }
        for path in list("WalkPath")? {
            let given = path.as_object().and_then(|m| get(m, "Positions"));
            let positions = items(given.unwrap_or(&Value::Null))?;
            let mut head = typed(SPAWN_PATH, &Value::Null)?;
            for (key, kind) in [("Serial", K::I16), ("Flag", K::U8), ("Id", K::U8)] {
                head.insert(key.into(), Value::from(field_of(path, key, kind)?));
            }
            head.insert("Count".into(), Value::from(positions.len()));
            write_record(SPAWN_PATH, &head, &mut out);
            for position in positions {
                write_record(SPAWN_POSITION, &typed(SPAWN_POSITION, position)?, &mut out);
            }
        }
        for (key, fields) in [
            ("ReturnParameters", SPAWN_RETURN),
            ("Signals", SPAWN_SIGNAL),
        ] {
            for item in list(key)? {
                write_record(fields, &typed(fields, item)?, &mut out);
            }
        }
    }
    Ok(out)
}
