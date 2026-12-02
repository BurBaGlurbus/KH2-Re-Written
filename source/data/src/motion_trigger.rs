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

/// The table as the game stores it: the two counts, where the frame
/// triggers start, the range triggers, the frame triggers, and the bytes
/// after them. A table read and written unchanged comes back the same;
/// one whose ranges changed gets its frame triggers' place written anew
/// (where the installed tables have it, right after the ranges).
pub fn write(table: &MotionTriggers) -> Vec<u8> {
    let mut body = Vec::new();
    for r in &table.ranges {
        body.extend(r.start_frame.to_le_bytes());
        body.extend(r.end_frame.to_le_bytes());
        body.push(r.trigger);
        body.push(r.parameters.len() as u8);
        for p in &r.parameters {
            body.extend(p.to_le_bytes());
        }
    }
    let frames_at = 4 + body.len();
    for f in &table.frames {
        body.extend(f.frame.to_le_bytes());
        body.push(f.trigger);
        body.push(f.parameters.len() as u8);
        for p in &f.parameters {
            body.extend(p.to_le_bytes());
        }
    }
    let declared = if usize::try_from(table.declared_frame_offset)
        .is_ok_and(|d| d == table.sequential_frame_offset)
    {
        frames_at as i16
    } else {
        table.declared_frame_offset
    };
    let mut out = vec![table.ranges.len() as u8, table.frames.len() as u8];
    out.extend(declared.to_le_bytes());
    out.extend(body);
    out.extend(&table.trailing_bytes);
    out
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
