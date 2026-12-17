//! A mission (Mythril Studio's Mission kind): the record of a mission file
//! (`msn/<lang>/<name>.bar`, its type-2 entry) read into its header and its
//! blocks, changed as a recipe's `mission` block says, and written back
//! into a copy of the mission it starts from. The mission's own script, its
//! events and its HUD pictures stay the base mission's.
//! [rewrite design: the original has no such tool]
//!
//! The record (OpenKH's msn page, read as the game reads it in
//! `main::test_room::boss::Mission::load`): `u16 2`, `u16 id`, `u16 flags`,
//! `u16 information` (the world's `msg` text the information bar shows),
//! `u8 pause` (14mission.bar `slct` row), `u8`, `u16 pause text`,
//! `u8 help` (the help screen's BAR entry), `u8 bonus` (00battle.bin `bons`
//! row), `u8 antiform` (the Antiform chance's multiplier), `u8`,
//! `i32 start sound`, `i32 clear sound`, `i32 fail sound`; then blocks of
//! `u16 kind`, `u16 count`, `count` words, up to kind 0.
//!
//! ```json
//! "mission": {
//!   "base": "TT05_MS101",
//!   "flags": { "boss": false, "no_drive": false, "retry": true, ... },
//!   "information": 1234, "pause": 2, "pause_text": 0, "bonus": 0, "antiform": 1,
//!   "sounds": { "start": -1, "clear": 4, "fail": 5 },
//!   "blocks": [ { "kind": "timer", "first": 180, "max": 0, "warning": 30 },
//!               { "kind": "counter", "first": 0, "max": 10, "warning": -1 } ]
//! }
//! ```
//!
//! A widget block (timer, counter, gauge, combo, stopwatch) is the first
//! value, the maximum and the warning level, then its picture's BAR entry
//! (`layout`, 0 for none), its side and its number (`index`). The limit
//! cost, Drive refill ratio and Drive added are one value each. The
//! camera blocks (start, clear, fail, prize) and any other kind keep their
//! words as `values`.
use serde_json::{Map, Value, json};
use std::io;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// The record's header size.
const HEADER: usize = 0x1c;
/// The most blocks a recipe gives.
pub const MOST_BLOCKS: usize = 32;

/// The header's flag bits by the recipe's names (OpenKH's msn page).
pub const FLAGS: [(&str, u16); 14] = [
    ("boss", 0x0001),
    ("no_drive", 0x0002),
    ("enable_place", 0x0004),
    ("show_weapon", 0x0010),
    ("no_leave", 0x0020),
    ("no_prize", 0x0040),
    ("no_prize_box", 0x0080),
    ("hide_minimap", 0x0100),
    ("mickey", 0x0200),
    ("no_experience", 0x0400),
    ("no_magic", 0x0800),
    ("retry", 0x1000),
    ("summon_alone", 0x2000),
    ("no_summon", 0x4000),
];

/// The block kinds by the recipe's names.
pub const KINDS: [(&str, u16); 13] = [
    ("start_camera", 1),
    ("clear_camera", 2),
    ("fail_camera", 3),
    ("timer", 4),
    ("counter", 5),
    ("gauge", 6),
    ("combo", 7),
    ("score", 8),
    ("stopwatch", 9),
    ("limit_cost", 10),
    ("drive_rate", 11),
    ("add_drive", 12),
    ("prize_camera", 13),
];

/// A kind's name (or its number as text).
pub fn kind_name(kind: u16) -> String {
    KINDS
        .iter()
        .find(|(_, k)| *k == kind)
        .map_or_else(|| kind.to_string(), |(n, _)| (*n).to_owned())
}

fn kind_of(name: &Value) -> Option<u16> {
    match name {
        Value::Number(n) => n
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .filter(|&k| k != 0),
        Value::String(s) => KINDS.iter().find(|(n, _)| n == s).map(|(_, k)| *k),
        _ => None,
    }
}

fn is_widget(kind: u16) -> bool {
    matches!(kind, 4 | 5 | 6 | 7 | 9)
}

/// One block of the record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: u16,
    pub words: Vec<u32>,
}

/// A mission record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The header as it was (its padding kept).
    pub header: [u8; HEADER],
    pub blocks: Vec<Block>,
    /// What follows the end mark, kept.
    pub tail: Vec<u8>,
}

impl Record {
    fn u16_at(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.header[at], self.header[at + 1]])
    }
    fn i32_at(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.header[at..at + 4].try_into().unwrap())
    }
    fn put_u16(&mut self, at: usize, v: u16) {
        self.header[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put_i32(&mut self, at: usize, v: i32) {
        self.header[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// The record as a recipe's `mission` block gives it (without `base`).
    pub fn json(&self) -> Value {
        let flags = self.u16_at(4);
        let mut f = Map::new();
        for (name, bit) in FLAGS {
            f.insert(name.into(), json!(flags & bit != 0));
        }
        let blocks: Vec<Value> = self
            .blocks
            .iter()
            .map(|b| {
                let w = |i: usize| b.words.get(i).copied().unwrap_or(0);
                match b.kind {
                    k if is_widget(k) && b.words.len() >= 4 => json!({
                        "kind": kind_name(k),
                        "first": w(0) as i32,
                        "max": w(1),
                        "warning": w(2) as i32,
                        "layout": w(3) & 0xffff,
                        "side": (w(3) >> 16) & 0xff,
                        "index": w(3) >> 24,
                    }),
                    10 if b.words.len() == 1 => {
                        json!({ "kind": "limit_cost", "cost": w(0) as i32 })
                    }
                    11 if b.words.len() == 1 => {
                        json!({ "kind": "drive_rate", "rate": f64::from(f32::from_bits(w(0))) })
                    }
                    12 if b.words.len() == 1 => {
                        json!({ "kind": "add_drive", "amount": w(0) as i32 })
                    }
                    k => json!({ "kind": kind_name(k), "values": b.words }),
                }
            })
            .collect();
        json!({
            "id": self.u16_at(2),
            "flags": f,
            "information": self.u16_at(6),
            "pause": self.header[8],
            "pause_text": self.u16_at(0x0a),
            "help": self.header[0x0c],
            "bonus": self.header[0x0d],
            "antiform": self.header[0x0e],
            "sounds": { "start": self.i32_at(0x10), "clear": self.i32_at(0x14), "fail": self.i32_at(0x18) },
            "blocks": blocks,
        })
    }
}

/// Reads a mission record.
pub fn read(bytes: &[u8]) -> io::Result<Record> {
    let header: [u8; HEADER] = bytes
        .get(..HEADER)
        .ok_or_else(|| invalid("mission record shorter than its header"))?
        .try_into()
        .unwrap();
    let word = |at: usize| -> io::Result<u16> {
        bytes
            .get(at..at + 2)
            .map(|w| u16::from_le_bytes([w[0], w[1]]))
            .ok_or_else(|| invalid("mission record ends inside a block"))
    };
    let mut at = HEADER;
    let mut blocks = Vec::new();
    loop {
        let kind = word(at)?;
        if kind == 0 {
            break;
        }
        let count = word(at + 2)? as usize;
        let words = (0..count)
            .map(|i| {
                let o = at + 4 + 4 * i;
                bytes
                    .get(o..o + 4)
                    .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                    .ok_or_else(|| invalid("mission record ends inside a block"))
            })
            .collect::<io::Result<Vec<_>>>()?;
        blocks.push(Block { kind, words });
        at += 4 + 4 * count;
        if blocks.len() > 256 {
            return Err(invalid("mission record has no end mark"));
        }
    }
    Ok(Record {
        header,
        blocks,
        tail: bytes[at..].to_vec(),
    })
}

/// Writes a mission record.
pub fn write(record: &Record) -> Vec<u8> {
    let mut out = record.header.to_vec();
    for b in &record.blocks {
        out.extend_from_slice(&b.kind.to_le_bytes());
        out.extend_from_slice(&(b.words.len() as u16).to_le_bytes());
        for w in &b.words {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
    out.extend_from_slice(&record.tail);
    out
}

fn whole(v: Option<&Value>, at: &str, range: [i64; 2]) -> Result<Option<i64>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(n) => n
            .as_i64()
            .filter(|n| (range[0]..=range[1]).contains(n))
            .map(Some)
            .ok_or_else(|| {
                format!(
                    "{at} is not a whole number from {} to {}",
                    range[0], range[1]
                )
            }),
    }
}

/// The mission's name a recipe starts from (`base`).
pub fn base(v: &Value) -> Result<String, String> {
    v.get("base")
        .and_then(Value::as_str)
        .filter(|s| is_name(s))
        .map(str::to_owned)
        .ok_or_else(|| "mission.base is not a mission file's name (such as TT05_MS101)".into())
}

/// Whether `s` can name a mission file (`msn/us/<s>.bar`).
pub fn is_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Changes a record as a recipe's `mission` block says; what it leaves out
/// stays the base's.
pub fn apply(record: &mut Record, v: &Value) -> Result<(), String> {
    if let Some(id) = whole(v.get("id"), "mission.id", [0, 0xffff])? {
        record.put_u16(2, id as u16);
    }
    if let Some(f) = v.get("flags").filter(|f| !f.is_null()) {
        let f = f
            .as_object()
            .ok_or("mission.flags is not a set of yes/no flags")?;
        let mut flags = record.u16_at(4);
        for (name, on) in f {
            let bit = FLAGS
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, b)| *b)
                .ok_or_else(|| format!("mission.flags.{name} is not a mission flag"))?;
            match on.as_bool() {
                Some(true) => flags |= bit,
                Some(false) => flags &= !bit,
                None => return Err(format!("mission.flags.{name} is not true or false")),
            }
        }
        record.put_u16(4, flags);
    }
    if let Some(n) = whole(v.get("information"), "mission.information", [0, 0xffff])? {
        record.put_u16(6, n as u16);
    }
    if let Some(n) = whole(v.get("pause"), "mission.pause", [0, 0xff])? {
        record.header[8] = n as u8;
    }
    if let Some(n) = whole(v.get("pause_text"), "mission.pause_text", [0, 0xffff])? {
        record.put_u16(0x0a, n as u16);
    }
    if let Some(n) = whole(v.get("help"), "mission.help", [0, 0xff])? {
        record.header[0x0c] = n as u8;
    }
    if let Some(n) = whole(v.get("bonus"), "mission.bonus", [0, 0xff])? {
        record.header[0x0d] = n as u8;
    }
    if let Some(n) = whole(v.get("antiform"), "mission.antiform", [0, 0xff])? {
        record.header[0x0e] = n as u8;
    }
    if let Some(s) = v.get("sounds").filter(|s| !s.is_null()) {
        for (name, at) in [("start", 0x10), ("clear", 0x14), ("fail", 0x18)] {
            let range = [i64::from(i32::MIN), i64::from(i32::MAX)];
            if let Some(n) = whole(s.get(name), &format!("mission.sounds.{name}"), range)? {
                record.put_i32(at, n as i32);
            }
        }
    }
    if let Some(list) = v.get("blocks").filter(|b| !b.is_null()) {
        let list = list.as_array().ok_or("mission.blocks is not a list")?;
        if list.len() > MOST_BLOCKS {
            return Err(format!("mission.blocks holds at most {MOST_BLOCKS}"));
        }
        record.blocks = list
            .iter()
            .enumerate()
            .map(|(i, b)| block(b, &format!("mission.blocks[{i}]")))
            .collect::<Result<_, _>>()?;
    }
    Ok(())
}

fn block(b: &Value, at: &str) -> Result<Block, String> {
    let kind = b
        .get("kind")
        .and_then(kind_of)
        .ok_or_else(|| format!("{at}.kind is not a block kind"))?;
    let int = |name: &str, range: [i64; 2], or: i64| -> Result<i64, String> {
        Ok(whole(b.get(name), &format!("{at}.{name}"), range)?.unwrap_or(or))
    };
    let i32s = [i64::from(i32::MIN), i64::from(i32::MAX)];
    if let Some(values) = b.get("values") {
        let words = values
            .as_array()
            .filter(|w| w.len() <= 64)
            .ok_or_else(|| format!("{at}.values is not a list of words"))?
            .iter()
            .map(|w| {
                w.as_u64()
                    .and_then(|w| u32::try_from(w).ok())
                    .or_else(|| {
                        w.as_i64()
                            .and_then(|w| i32::try_from(w).ok())
                            .map(|w| w as u32)
                    })
                    .ok_or_else(|| format!("{at}.values holds a value that is not a word"))
            })
            .collect::<Result<_, _>>()?;
        return Ok(Block { kind, words });
    }
    let words = match kind {
        k if is_widget(k) => {
            let first = int("first", i32s, 0)? as i32 as u32;
            let max = int("max", [0, i64::from(u32::MAX)], 0)? as u32;
            let warning = int("warning", i32s, -1)? as i32 as u32;
            let layout = int("layout", [0, 0xffff], 0)? as u32;
            let side = int("side", [0, 0xff], 0)? as u32;
            let index = int("index", [0, 0xff], 0)? as u32;
            vec![first, max, warning, layout | side << 16 | index << 24]
        }
        10 => vec![int("cost", i32s, 0)? as i32 as u32],
        11 => {
            let rate = b
                .get("rate")
                .and_then(Value::as_f64)
                .filter(|r| (0. ..=100.).contains(r))
                .ok_or_else(|| format!("{at}.rate is not a number from 0 to 100"))?;
            vec![(rate as f32).to_bits()]
        }
        12 => vec![int("amount", i32s, 0)? as i32 as u32],
        _ => return Err(format!("{at} has no values")),
    };
    Ok(Block { kind, words })
}

/// The record of a mission file (its first type-2 entry with bytes).
fn record_item(bar: &mut crate::bar::Bar) -> io::Result<&mut crate::bar::BarItem> {
    bar.items
        .iter_mut()
        .find(|i| {
            i.entry_type == 2 && matches!(&i.data, crate::bar::BarData::Bytes(b) if !b.is_empty())
        })
        .ok_or_else(|| invalid("the mission file holds no record"))
}

/// A mission file's record.
pub fn record_of(file: &[u8]) -> io::Result<Record> {
    let mut bar = crate::bar::parse_bar(file)?;
    match &record_item(&mut bar)?.data {
        crate::bar::BarData::Bytes(b) => read(b),
        _ => Err(invalid("the mission file holds no record")),
    }
}

/// A copy of a mission file with its record changed as `v` says.
pub fn patch_file(file: &[u8], v: &Value) -> io::Result<Vec<u8>> {
    let mut bar = crate::bar::parse_bar(file)?;
    let item = record_item(&mut bar)?;
    let crate::bar::BarData::Bytes(bytes) = &item.data else {
        return Err(invalid("the mission file holds no record"));
    };
    let mut record = read(bytes)?;
    apply(&mut record, v).map_err(invalid)?;
    item.data = crate::bar::BarData::Bytes(write(&record));
    Ok(crate::bar::write_bar(&bar))
}
