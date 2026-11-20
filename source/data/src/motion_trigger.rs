//! Explicit sequential MotionTrigger constructor profile (OpenKH pin in NOTICE).
//! Raw event IDs/frames/parameters do not establish installed event semantics.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RangeTrigger {
    pub start_frame: i16,
    pub end_frame: i16,
    pub trigger: u8,
    pub parameters: Vec<i16>,
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct FrameTrigger {
    pub frame: i16,
    pub trigger: u8,
    pub parameters: Vec<i16>,
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct MotionTriggers {
    pub declared_frame_offset: i16,
    pub sequential_frame_offset: usize,
    pub ranges: Vec<RangeTrigger>,
    pub frames: Vec<FrameTrigger>,
    pub trailing_bytes: Vec<u8>,
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn take<'a>(bytes: &'a [u8], cursor: &mut usize, length: usize) -> io::Result<&'a [u8]> {
    let end = cursor
        .checked_add(length)
        .ok_or_else(|| invalid("motion trigger range overflow"))?;
    let result = bytes
        .get(*cursor..end)
        .ok_or_else(|| invalid("truncated motion trigger record"))?;
    *cursor = end;
    Ok(result)
}
fn parameters(bytes: &[u8], cursor: &mut usize, count: u8) -> io::Result<Vec<i16>> {
    Ok(take(bytes, cursor, count as usize * 2)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|word| i16::from_le_bytes(*word))
        .collect())
}
pub fn read(bytes: &[u8]) -> io::Result<MotionTriggers> {
    if bytes.len() > 65_536 {
        return Err(invalid("motion trigger payload exceeds inspection bound"));
    }
    let mut cursor = 0;
    let header = take(bytes, &mut cursor, 4)?;
    // A list that ends before its counts are met keeps the whole records
    // read up to there. Motion sets made with modding tools state a
    // trigger entry shorter than its counts need (the game, walking the
    // file as one block, reads on into the next entry); the installed
    // lists all hold what they count.
    // [rewrite design: the cut-off record and those after it are dropped]
    let mut ranges = Vec::new();
    let mut whole = true;
    for _ in 0..header[0] {
        let mut next = cursor;
        let Ok(record) = take(bytes, &mut next, 6) else {
            whole = false;
            break;
        };
        let Ok(parameters) = parameters(bytes, &mut next, record[5]) else {
            whole = false;
            break;
        };
        cursor = next;
        ranges.push(RangeTrigger {
            start_frame: i16::from_le_bytes(record[..2].try_into().unwrap()),
            end_frame: i16::from_le_bytes(record[2..4].try_into().unwrap()),
            trigger: record[4],
            parameters,
        });
    }
    // Public constructor retains the declared offset but does not seek to it.
    let sequential_frame_offset = cursor;
    let mut frames = Vec::new();
    for _ in 0..if whole { header[1] } else { 0 } {
        let mut next = cursor;
        let Ok(record) = take(bytes, &mut next, 4) else {
            whole = false;
            break;
        };
        let Ok(parameters) = parameters(bytes, &mut next, record[3]) else {
            whole = false;
            break;
        };
        cursor = next;
        frames.push(FrameTrigger {
            frame: i16::from_le_bytes(record[..2].try_into().unwrap()),
            trigger: record[2],
            parameters,
        });
    }
    if !whole {
        cursor = bytes.len();
    }
    Ok(MotionTriggers {
        declared_frame_offset: i16::from_le_bytes(header[2..4].try_into().unwrap()),
        sequential_frame_offset,
        ranges,
        frames,
        trailing_bytes: bytes[cursor..].to_vec(),
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct SelectedTriggers {
    pub bar_ordinal: usize,
    pub sha256: String,
    pub records: MotionTriggers,
}
pub fn inspect_anb(bytes: &[u8]) -> io::Result<Vec<SelectedTriggers>> {
    let table = crate::bar::read_bar(bytes)?;
    let mut selected = Vec::new();
    for (bar_ordinal, entry) in table.entries.iter().enumerate() {
        if entry.entry_type != 16 || entry.offset < 0 || entry.size == 0 {
            continue;
        }
        if selected.len() == 8 {
            return Err(invalid("too many selected ANB trigger entries"));
        }
        let start = entry.offset as usize;
        let data = &bytes[start..start + entry.size as usize];
        selected.push(SelectedTriggers {
            bar_ordinal,
            sha256: format!("{:x}", Sha256::digest(data)),
            records: read(data)?,
        });
    }
    Ok(selected)
}
