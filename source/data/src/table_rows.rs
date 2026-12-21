//! Numbers changed in place in the rows of the game's tables that have no
//! other writer, for the Creator Kit's row recipes (`creator::game_rows`):
//! the Journal's tables (`menu/<lang>/jiminy.bar`, read by
//! `journal_table`), the Moogle's collection lists and levels (`mixdata`),
//! and the Gummi blocks and their parts' numbers (`gumiblockdata.bin`,
//! `decogumiparam.bin`). [rewrite design: the original has no such tool]
//!
//! A row is found by its place in the table (`row`, from 0) or by its id,
//! and only the fields a change names are written, at the places the
//! readers read them. Every other byte stays as it is, so a table changed
//! by nothing comes back byte for byte, and no row is added or removed:
//! the game's saves and other tables count on the rows there are.
//!
//! The changes are a YAML list, each `{ row: 3, exp: 500 }` (or `id:` /
//! `kind:` for a table found by id), as `game_lists::patch` hands them on.
use crate::bar::{self, BarData};
use serde_json::Value;
use std::io;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// A number's width and sign in a row.
#[derive(Clone, Copy)]
enum N {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F32,
}

impl N {
    fn size(self) -> usize {
        match self {
            N::U8 | N::I8 => 1,
            N::U16 | N::I16 => 2,
            N::U32 | N::I32 | N::F32 => 4,
        }
    }

    /// The least and most a whole number of this kind holds.
    fn range(self) -> (i64, i64) {
        match self {
            N::U8 => (0, 0xff),
            N::I8 => (-0x80, 0x7f),
            N::U16 => (0, 0xffff),
            N::I16 => (-0x8000, 0x7fff),
            N::U32 => (0, 0xffff_ffff),
            N::I32 | N::F32 => (-0x8000_0000, 0x7fff_ffff),
        }
    }
}

/// A field: its name in a change, its place in the row and its kind.
type Field = (&'static str, usize, N);

/// How a change names its row.
#[derive(Clone, Copy)]
enum Find {
    /// `row`: its place in the table, from 0.
    Row,
    /// The first row whose number here is the one given (as the game's own
    /// lookups take the first).
    Id(Field),
}

struct Shape {
    kind: &'static str,
    /// The BAR entry the table is, found by its name as the Journal finds
    /// it; none when what is patched is the table itself.
    entry: Option<&'static [u8; 4]>,
    /// Where the 32-bit count is, and where the rows start.
    count_at: usize,
    rows_at: usize,
    /// A row's bytes; 0 when the rows share the rest of the file evenly
    /// (`decogumiparam.bin`, read so by `gummi::blueprint::read_deco`).
    size: usize,
    find: Find,
    fields: &'static [Field],
}

/// A Journal table: a 16-byte header with the count at +8.
const fn journal(
    kind: &'static str,
    entry: &'static [u8; 4],
    size: usize,
    fields: &'static [Field],
) -> Shape {
    Shape {
        kind,
        entry: Some(entry),
        count_at: 8,
        rows_at: 0x10,
        size,
        find: Find::Row,
        fields,
    }
}

/// A list of `mixdata.bar` (the entry itself): the same header.
const fn synthesis(kind: &'static str, fields: &'static [Field]) -> Shape {
    Shape {
        kind,
        entry: None,
        count_at: 8,
        rows_at: 0x10,
        size: 0xc,
        find: Find::Row,
        fields,
    }
}

/// The places are the ones `journal_table`, `mixdata` and
/// `gummi::blueprint` read.
#[rustfmt::skip]
static SHAPES: [Shape; 13] = [
    journal("jiminy_worl", b"worl", 16, &[
        ("world", 0, N::I8), ("name", 4, N::U16), ("name_2", 6, N::U16),
        ("unlock", 8, N::U16), ("alt_name", 0xa, N::U16), ("alt_name_2", 0xc, N::U16),
        ("alt_flag", 0xe, N::U16),
    ]),
    journal("jiminy_stor", b"stor", 12, &[
        ("world", 0, N::I8), ("summary", 4, N::U16), ("objective", 6, N::U16),
        ("entry", 8, N::U16), ("flag", 0xa, N::U16),
    ]),
    journal("jiminy_limi", b"limi", 8, &[
        ("id", 0, N::U16), ("name", 2, N::U16), ("description", 4, N::U16),
    ]),
    journal("jiminy_ques", b"ques", 16, &[
        ("world", 0, N::U16), ("heading", 2, N::U16), ("text", 4, N::U16),
        ("flags", 6, N::U16), ("available", 8, N::U16), ("record", 0xa, N::U16),
        ("threshold", 0xc, N::U16), ("done", 0xe, N::U16),
    ]),
    journal("jiminy_mini", b"mini", 8, &[
        ("world", 0, N::U16), ("name", 2, N::U16), ("label", 4, N::U16),
        ("record", 6, N::U16),
    ]),
    journal("jiminy_char", b"char", 36, &[
        ("world", 0, N::I8), ("image", 1, N::U8), ("frame", 2, N::U8), ("bit", 4, N::U16),
        ("name", 6, N::U16), ("description", 8, N::U16), ("origin", 0xa, N::U16),
        ("object", 0xc, N::U16), ("motion", 0xe, N::U16), ("flags", 0x10, N::U16),
        ("small_x", 0x12, N::I16), ("small_y", 0x14, N::I16), ("small_turn", 0x16, N::I16),
        ("big_x", 0x18, N::I16), ("big_y", 0x1a, N::I16),
        ("small_scale", 0x1c, N::F32), ("big_scale", 0x20, N::F32),
    ]),
    journal("jiminy_albu", b"albu", 12, &[
        ("world", 0, N::I8), ("flag", 6, N::U16), ("title", 8, N::U16),
        ("caption", 0xa, N::U16),
    ]),
    journal("jiminy_anse", b"anse", 8, &[
        ("item", 0, N::U16), ("title", 2, N::U16), ("text", 4, N::U16),
    ]),
    journal("jiminy_puzz", b"puzz", 16, &[("name", 2, N::U16), ("reward", 4, N::U16)]),
    synthesis("mixdata_cond", &[
        ("text", 0, N::U16), ("reward", 2, N::U16), ("kind", 4, N::U8),
        ("material_type", 5, N::U8), ("material_rank", 6, N::U8), ("count_kinds", 7, N::U8),
        ("count", 8, N::I16), ("flag", 0xa, N::I16),
    ]),
    synthesis("mixdata_leve", &[
        ("name", 0, N::U16), ("description", 2, N::U16), ("bit", 4, N::I32),
        ("exp", 8, N::U32),
    ]),
    Shape {
        kind: "gummi_block",
        entry: None,
        count_at: 0,
        rows_at: 4,
        size: 0x80,
        find: Find::Id(("id", 0, N::U16)),
        fields: &[("cost", 0xc, N::I16), ("attack", 0x14, N::I16)],
    },
    Shape {
        kind: "gummi_deco",
        entry: None,
        count_at: 4,
        rows_at: 8,
        size: 0,
        find: Find::Id(("kind", 0, N::I32)),
        fields: &[("hp", 4, N::I16), ("attack", 6, N::I16), ("flight_attack", 8, N::I16)],
    },
];

/// The kinds `patch` knows.
pub const KINDS: [&str; 13] = {
    let mut kinds = [""; 13];
    let mut i = 0;
    while i < SHAPES.len() {
        kinds[i] = SHAPES[i].kind;
        i += 1;
    }
    kinds
};

/// A name a change may use, with the least and most its number holds (none
/// for a decimal).
pub type Named = (&'static str, Option<(i64, i64)>);

/// What a change to a table of kind `kind` names: first what finds its row
/// (`row`, or the id's name), then each number it may change.
pub fn fields(kind: &str) -> Option<Vec<Named>> {
    let shape = SHAPES.iter().find(|s| s.kind == kind)?;
    let range = |kind: N| (!matches!(kind, N::F32)).then(|| kind.range());
    let key = match shape.find {
        Find::Row => ("row", range(N::U32)),
        Find::Id((name, _, kind)) => (name, range(kind)),
    };
    let rest = shape
        .fields
        .iter()
        .map(|(name, _, kind)| (*name, range(*kind)));
    Some(std::iter::once(key).chain(rest).collect())
}

/// A change's value as a number of kind `kind`, in its bytes.
fn number(kind: N, value: &Value, field: &str) -> io::Result<Vec<u8>> {
    let text = match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => return Err(invalid(format!("{field} must be one number"))),
    };
    if let N::F32 = kind {
        let v = text
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| invalid(format!("{field}: \"{text}\" is not a number")))?;
        return Ok(v.to_le_bytes().to_vec());
    }
    let (least, most) = kind.range();
    let v = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => text.parse::<i64>().ok(),
    }
    .filter(|v| (least..=most).contains(v))
    .ok_or_else(|| {
        invalid(format!(
            "{field}: \"{text}\" is not a whole number from {least} to {most}"
        ))
    })?;
    Ok(v.to_le_bytes()[..kind.size()].to_vec())
}

/// The changes made in `table`'s rows.
fn set_rows(table: &mut [u8], shape: &Shape, yaml: &Value) -> io::Result<()> {
    let short = || invalid("the table is shorter than its rows");
    let count = table
        .get(shape.count_at..shape.count_at + 4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
        .ok_or_else(short)?;
    let body = table.len().checked_sub(shape.rows_at).ok_or_else(short)?;
    let size = match shape.size {
        0 => body.checked_div(count).unwrap_or(0),
        size => size,
    };
    let needed = shape
        .fields
        .iter()
        .map(|(_, at, kind)| at + kind.size())
        .max()
        .unwrap_or(0);
    if size < needed || count.checked_mul(size).is_none_or(|n| n > body) {
        return Err(short());
    }
    let changes = match yaml {
        Value::Array(changes) => changes.as_slice(),
        Value::Null => &[],
        _ => return Err(invalid("the changes must be a list")),
    };
    for change in changes {
        let map = change
            .as_object()
            .ok_or_else(|| invalid("a change must be a set of named values"))?;
        let (key, row) = match shape.find {
            Find::Row => {
                let given = map
                    .get("row")
                    .ok_or_else(|| invalid("a change has no row"))?;
                let bytes = number(N::U32, given, "row")?;
                let row = u32::from_le_bytes(bytes.try_into().unwrap()) as usize;
                if row >= count {
                    return Err(invalid(format!(
                        "the table has no row {row} (it has {count})"
                    )));
                }
                ("row", row)
            }
            Find::Id((name, at, kind)) => {
                let given = map
                    .get(name)
                    .ok_or_else(|| invalid(format!("a change has no {name}")))?;
                let id = number(kind, given, name)?;
                let row = (0..count)
                    .find(|k| {
                        let start = shape.rows_at + k * size + at;
                        table[start..start + id.len()] == id[..]
                    })
                    .ok_or_else(|| invalid(format!("the table has no row with that {name}")))?;
                (name, row)
            }
        };
        for (name, value) in map.iter().filter(|(name, _)| *name != key) {
            let (_, at, kind) = shape
                .fields
                .iter()
                .find(|(field, ..)| field == name)
                .ok_or_else(|| invalid(format!("the table has no field \"{name}\"")))?;
            let bytes = number(*kind, value, name)?;
            let start = shape.rows_at + row * size + at;
            table[start..start + bytes.len()].copy_from_slice(&bytes);
        }
    }
    Ok(())
}

/// The table of kind `kind` (one of `KINDS`) in `old` with the changes of
/// `yaml` made in its rows. `old` is the table itself, or for a Journal
/// table its whole file, a BAR, which comes back with every other entry
/// and its layout as they were.
pub fn patch(kind: &str, old: &[u8], yaml: &Value) -> io::Result<Vec<u8>> {
    let shape = SHAPES
        .iter()
        .find(|s| s.kind == kind)
        .ok_or_else(|| invalid(format!("the table \"{kind}\" is not one changed in place")))?;
    let Some(name) = shape.entry else {
        let mut table = old.to_vec();
        set_rows(&mut table, shape, yaml)?;
        return Ok(table);
    };
    let mut archive = bar::parse_bar(old)?;
    let table = archive
        .items
        .iter_mut()
        .find_map(|item| match &mut item.data {
            BarData::Bytes(bytes) if &item.name_bytes == name && !bytes.is_empty() => Some(bytes),
            _ => None,
        })
        .ok_or_else(|| {
            invalid(format!(
                "the file has no {} table",
                String::from_utf8_lossy(name)
            ))
        })?;
    set_rows(table, shape, yaml)?;
    Ok(bar::write_bar(&archive))
}
