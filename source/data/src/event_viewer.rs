//! `eventviewer.bar`: the Theater's chapters and scenes (FUN_1402b9360 reads
//! the BAR's first entry; FUN_1402baf50 groups its rows).
//!
//! Payload: `u32 version (1)`, `i32 count`, then `count` rows of 12 bytes:
//! `u16 kind` (0 a chapter header, else a scene), `u16 message` (title.bar),
//! `u16 world`, `u16 program` and `u16 program_variant` (a jump's program,
//! the second for builds with the voice toggle), `i16 flag` (a progress flag
//! that must be set; 0 always).
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: u16,
    pub message: u16,
    pub world: u16,
    pub program: u16,
    pub program_variant: u16,
    pub flag: i16,
}

/// A chapter: its header row and its scenes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub header: Row,
    pub scenes: Vec<Row>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// The rows of an `eventviewer.bar` file, grouped into chapters.
pub fn read(bytes: &[u8]) -> io::Result<Vec<Chapter>> {
    let table = crate::bar::read_bar(bytes)?;
    let entry = table
        .entries
        .first()
        .ok_or_else(|| invalid("eventviewer.bar has no entry"))?;
    let body = bytes
        .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
        .ok_or_else(|| invalid("eventviewer entry outside the file"))?;
    read_payload(body)
}

/// The entry payload's rows, grouped (FUN_1402baf50: each kind-0 row opens
/// a chapter; the rows after it are its scenes).
pub fn read_payload(body: &[u8]) -> io::Result<Vec<Chapter>> {
    let word = |at: usize| {
        body.get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| invalid("eventviewer header truncated"))
    };
    if word(0)? != 1 {
        return Err(invalid("eventviewer version is not 1"));
    }
    let count = word(4)? as usize;
    let rows = body
        .get(8..8 + 12 * count)
        .ok_or_else(|| invalid("eventviewer rows truncated"))?;
    let mut chapters: Vec<Chapter> = Vec::new();
    for r in rows.as_chunks::<12>().0 {
        let h = |i: usize| u16::from_le_bytes([r[2 * i], r[2 * i + 1]]);
        let row = Row {
            kind: h(0),
            message: h(1),
            world: h(2),
            program: h(3),
            program_variant: h(4),
            flag: h(5) as i16,
        };
        if row.kind == 0 {
            chapters.push(Chapter {
                header: row,
                scenes: Vec::new(),
            });
        } else if let Some(c) = chapters.last_mut() {
            c.scenes.push(row);
        }
    }
    Ok(chapters)
}
