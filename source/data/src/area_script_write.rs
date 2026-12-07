//! Writing an area's spawn scripts for OpenKH mods' `areadatascript`
//! (docs/mods.md): programs written in the text OpenKH's spawn script tool
//! writes (`Program 0x7C`, then one command a line, `If Entrance n` blocks
//! with their commands indented by a tab, `AreaSettings` followed by its
//! indented settings) compiled to the game's bytes, and put in place of the
//! programs with the same ids in a type-13 script entry, or added.
//! [rewrite design; the text format and the command table are OpenKH's]
//!
//! Follows OpenKh.Kh2/Ard/AreaDataScript.cs (Compile, Write, the command
//! classes and their readers and writers) and PatchAreaDataScript in
//! OpenKh.Patcher/PatcherProcessor.cs at commit
//! 41ac7b5fc542e92aa56b6b9b89973360877a5d96 (Apache-2.0, see NOTICE). The
//! block layout is the one `ard::program` reads.
//!
//! OpenKH reads every program of the entry into its own classes and writes
//! them all out again; here the programs a mod leaves alone keep their
//! bytes, so a program with a command OpenKH cannot read stays as it is.
//! A text with no `Program` line adds nothing (OpenKH would add an empty
//! program 0).
use std::io;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// One argument of a command, as the text gives it and the bytes hold it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arg {
    Int,
    /// A short that may be written `Default` (zero).
    Music,
    /// Up to four characters, in quotes.
    Name,
    /// Up to 32 characters, in quotes.
    Text,
    /// One of `PARTY`.
    Party,
    /// Every following token a four-character name.
    Names,
}

/// The commands by opcode (AreaDataScript._idType) and their arguments;
/// `If` (0x1c) and `AreaSettings` (0x0c) are written by their own rules.
#[rustfmt::skip]
const COMMANDS: [(&str, u16, &[Arg]); 30] = [
    ("Spawn", 0x00, &[Arg::Name]),
    ("MapVisibility", 0x01, &[Arg::Int, Arg::Int]),
    ("RandomSpawn", 0x02, &[Arg::Names]),
    ("CasualSpawn", 0x03, &[Arg::Int, Arg::Name]),
    ("Capacity", 0x04, &[Arg::Int]),
    ("AllocEnemy", 0x05, &[Arg::Int]),
    ("Unk06", 0x06, &[Arg::Int]),
    ("Unk07", 0x07, &[Arg::Int]),
    ("SpawnAlt", 0x09, &[Arg::Name]),
    ("MapScript", 0x0a, &[Arg::Int]),
    ("BarrierFlag", 0x0b, &[Arg::Int, Arg::Int]),
    ("AreaSettings", 0x0c, &[]),
    ("Unk0e", 0x0e, &[Arg::Int]),
    ("Party", 0x0f, &[Arg::Party]),
    ("Bgm", 0x10, &[Arg::Music, Arg::Music]),
    ("MsgWall", 0x11, &[Arg::Int]),
    ("AllocPacket", 0x12, &[Arg::Int]),
    ("Camera", 0x13, &[Arg::Int]),
    ("StatusFlag3", 0x14, &[]),
    ("Mission", 0x15, &[Arg::Int, Arg::Text]),
    ("Layout", 0x16, &[Arg::Text]),
    ("StatusFlag5", 0x17, &[]),
    ("AllocEffect", 0x18, &[Arg::Int, Arg::Int]),
    ("Progress", 0x19, &[Arg::Int]),
    ("VisibilityOn", 0x1a, &[Arg::Int]),
    ("VisibilityOff", 0x1b, &[Arg::Int]),
    ("If", 0x1c, &[]),
    ("Unk1d", 0x1d, &[Arg::Int]),
    ("BattleLevel", 0x1e, &[Arg::Int]),
    ("Unk1f", 0x1f, &[Arg::Name]),
];

/// `AreaSettings`' settings by opcode (AreaDataScript._idSetType).
const SETTINGS: [&str; 9] = [
    "SetEvent",
    "SetJump",
    "SetProgressFlag",
    "SetMenuFlag",
    "SetMember",
    "SetUnk05",
    "SetInventory",
    "SetPartyMenu",
    "SetUnkFlag",
];

/// `Party`'s values (AreaDataScript.PartyValues).
const PARTY: [&str; 7] = [
    "NO_FRIEND",
    "DEFAULT",
    "W_FRIEND",
    "W_FRIEND_IN",
    "W_FRIEND_FIX",
    "W_FRIEND_ONLY",
    "DONALD_ONLY",
];

/// The world ids `SetJump World` names (Constants.WorldIds).
const WORLDS: [&str; 19] = [
    "zz", "es", "tt", "di", "hb", "bb", "he", "al", "mu", "po", "lk", "lm", "dc", "wi", "nm", "wm",
    "ca", "tr", "eh",
];

type Parsed<T> = Result<T, String>;

/// The line's words: split at spaces, a quoted run kept whole with its
/// quotes (AreaDataScript.Tokenize).
fn tokenize(row: usize, line: &str) -> Parsed<Vec<String>> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
        } else if c == '"' {
            word.push(c);
            loop {
                let c = chars
                    .next()
                    .ok_or_else(|| format!("line {row}: a '\"' is missing"))?;
                word.push(c);
                if c == '"' {
                    break;
                }
            }
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    Ok(out)
}

fn token(row: usize, tokens: &[String], i: usize) -> Parsed<&str> {
    tokens.get(i).map(String::as_str).ok_or_else(|| {
        format!(
            "line {row}: word {} is missing from: {}",
            i + 1,
            tokens.join(" ")
        )
    })
}

/// A number: decimal, or hexadecimal after `0x` (up to eight digits, so
/// `0xffffffff` is -1), as AreaDataScript.ParseAsInt reads it.
fn int(row: usize, text: &str) -> Parsed<i32> {
    let bad = || format!("line {row}: '{text}' is not a number");
    match text.strip_prefix("0x").filter(|_| text.len() > 2) {
        Some(hex) if hex.len() <= 8 => u32::from_str_radix(hex, 16)
            .map(|v| v as i32)
            .map_err(|_| bad()),
        Some(_) => Err(bad()),
        None => text.trim().parse::<i32>().map_err(|_| bad()),
    }
}

fn short(row: usize, text: &str) -> Parsed<i16> {
    let v = int(row, text)?;
    i16::try_from(v).map_err(|_| format!("line {row}: {v} does not fit in a short"))
}

/// The text between a token's quotes, at most `max` characters.
fn quoted(row: usize, text: &str, max: usize) -> Parsed<String> {
    let inner = text
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .filter(|_| text.len() >= 2)
        .ok_or_else(|| format!("line {row}: expected text in quotes but got '{text}'"))?;
    if inner.chars().count() > max {
        return Err(format!(
            "line {row}: '{inner}' is longer than {max} characters"
        ));
    }
    Ok(inner.to_owned())
}

/// A four-character name as the script writer packs it: its first three
/// characters and a fourth, or one or two characters, the rest zero.
fn put_name(name: &str, out: &mut Vec<u8>) {
    let chars: Vec<u8> = name.chars().map(|c| c as u8).collect();
    let mut data = [0u8; 4];
    let n = if chars.len() > 2 {
        chars.len().min(4)
    } else {
        chars.len()
    };
    data[..n].copy_from_slice(&chars[..n]);
    out.extend(data);
}

/// A command's arguments written from its words.
fn put_args(row: usize, args: &[Arg], tokens: &[String], out: &mut Vec<u8>) -> Parsed<()> {
    for (i, arg) in args.iter().enumerate() {
        let word = || token(row, tokens, i + 1);
        match arg {
            Arg::Int => out.extend(int(row, word()?)?.to_le_bytes()),
            Arg::Music => {
                let w = word()?;
                let v = if w == "Default" { 0 } else { short(row, w)? };
                out.extend(v.to_le_bytes());
            }
            Arg::Name => put_name(&quoted(row, word()?, 4)?, out),
            Arg::Text => {
                let text = quoted(row, word()?, 32)?;
                out.resize(out.len().next_multiple_of(4), 0);
                let mut data = [0u8; 32];
                for (d, c) in data.iter_mut().zip(text.chars()) {
                    *d = if c.is_ascii() { c as u8 } else { b'?' };
                }
                out.extend(data);
            }
            Arg::Party => {
                let w = word()?;
                let v = PARTY.iter().position(|p| *p == w).ok_or_else(|| {
                    format!("line {row}: '{w}' is not one of {}", PARTY.join(", "))
                })?;
                out.extend((v as i32).to_le_bytes());
            }
            Arg::Names => {
                for t in &tokens[1..] {
                    put_name(&quoted(row, t, 4)?, out);
                }
            }
        }
    }
    Ok(())
}

/// A command's opcode and its argument bytes, as `{op, count}` then the
/// bytes. The count is the bytes' length in words, rounded down, as
/// AreaDataScript.Write counts it.
fn put_command(op: u16, args: &[u8], out: &mut Vec<u8>) {
    out.extend(op.to_le_bytes());
    out.extend(((args.len() / 4) as i16).to_le_bytes());
    out.extend(args);
}

/// One `AreaSettings` setting: its opcode as a short and its fields.
fn put_setting(row: usize, tokens: &[String], out: &mut Vec<u8>) -> Parsed<()> {
    let name = tokens[0].as_str();
    let op = SETTINGS
        .iter()
        .position(|s| *s == name)
        .ok_or_else(|| format!("line {row}: '{name}' is not a setting"))?;
    out.extend((op as i16).to_le_bytes());
    match name {
        "SetEvent" => {
            out.extend(short(row, token(row, tokens, 3)?)?.to_le_bytes());
            put_name(&quoted(row, token(row, tokens, 1)?, 4)?, out);
        }
        "SetJump" => {
            // Padding, Type, World, Area, Entrance, LocalSet, FadeType;
            // given as name and value pairs in any order.
            let mut fields = [0i16; 7];
            let mut i = 1;
            while i < tokens.len() {
                let key = tokens[i].as_str();
                i += 1;
                let slot = match key {
                    "Type" => 1,
                    "World" => 2,
                    "Area" => 3,
                    "Entrance" => 4,
                    "LocalSet" => 5,
                    "FadeType" => 6,
                    _ => {
                        i += 1;
                        continue;
                    }
                };
                let value = token(row, tokens, i)?;
                i += 1;
                if slot == 2 {
                    if let Some(w) = WORLDS.iter().position(|w| value.eq_ignore_ascii_case(w)) {
                        fields[2] = w as i16;
                    }
                } else {
                    fields[slot] = short(row, value)?;
                }
            }
            for v in fields {
                out.extend(v.to_le_bytes());
            }
        }
        "SetInventory" => {
            out.extend(((tokens.len() - 1) as i16).to_le_bytes());
            for t in &tokens[1..] {
                out.extend(int(row, t)?.to_le_bytes());
            }
        }
        "SetUnkFlag" => {}
        _ => out.extend(short(row, token(row, tokens, 1)?)?.to_le_bytes()),
    }
    Ok(())
}

/// A program's commands while it is being read: `If` blocks keep their
/// commands apart until the program is written.
enum Item {
    Plain(u16, Vec<u8>),
    If(i32, Vec<(u16, Vec<u8>)>),
}

fn finish(items: Vec<Item>) -> Vec<u8> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Plain(op, args) => put_command(op, &args, &mut out),
            Item::If(entrance, inner) => {
                let mut args = entrance.to_le_bytes().to_vec();
                for (op, a) in inner {
                    put_command(op, &a, &mut args);
                }
                put_command(0x1c, &args, &mut out);
            }
        }
    }
    out
}

/// The programs a text describes, each its id and its commands' bytes, in
/// the text's order (AreaDataScript.Compile).
pub fn compile(text: &str) -> io::Result<Vec<(i16, Vec<u8>)>> {
    compile_text(text).map_err(invalid)
}

fn compile_text(text: &str) -> Parsed<Vec<(i16, Vec<u8>)>> {
    let text = text
        .replace("\n\r", "\n")
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let words = |row: usize, line: &str| tokenize(row, line.split('#').next().unwrap_or(""));
    let mut programs = Vec::new();
    let mut current: Option<(i16, Vec<Item>)> = None;
    let mut in_if = false;
    let mut row = 0;
    while row < lines.len() {
        let line = lines[row];
        row += 1;
        let indented = in_if && line.starts_with('\t');
        let tokens = words(row, line)?;
        let Some(first) = tokens.first().map(String::as_str) else {
            continue;
        };
        if first == "Program" {
            let id = short(row, token(row, &tokens, 1)?)?;
            if let Some((id, items)) = current.take() {
                programs.push((id, finish(items)));
            }
            current = Some((id, Vec::new()));
            in_if = false;
            continue;
        }
        let Some((_, items)) = current.as_mut() else {
            return Err(format!("line {row}: a script starts with 'Program'"));
        };
        let (name, op, args) = COMMANDS
            .iter()
            .find(|(name, _, _)| *name == first)
            .ok_or_else(|| format!("line {row}: '{first}' is not a command"))?;
        match *name {
            "AreaSettings" => {
                let mut bytes = Vec::new();
                bytes.extend(short(row, token(row, &tokens, 1)?)?.to_le_bytes());
                bytes.extend((int(row, token(row, &tokens, 2)?)? as i16).to_le_bytes());
                // Its settings: the lines after it that are empty or start
                // with a space or tab.
                while row < lines.len() && lines[row].chars().next().is_none_or(char::is_whitespace)
                {
                    row += 1;
                    let tokens = words(row, lines[row - 1])?;
                    if !tokens.is_empty() {
                        put_setting(row, &tokens, &mut bytes)?;
                    }
                }
                items.push(Item::Plain(*op, bytes));
                in_if = false;
            }
            "If" => {
                let keyword = token(row, &tokens, 1)?;
                if keyword != "Entrance" {
                    return Err(format!(
                        "line {row}: expected 'Entrance' but got '{keyword}'"
                    ));
                }
                items.push(Item::If(int(row, token(row, &tokens, 2)?)?, Vec::new()));
                in_if = true;
            }
            _ => {
                let mut bytes = Vec::new();
                put_args(row, args, &tokens, &mut bytes)?;
                match items.last_mut() {
                    Some(Item::If(_, inner)) if indented => inner.push((*op, bytes)),
                    _ => {
                        items.push(Item::Plain(*op, bytes));
                        in_if = false;
                    }
                }
            }
        }
    }
    if let Some((id, items)) = current {
        programs.push((id, finish(items)));
    }
    Ok(programs)
}

/// The programs of a type-13 script entry, each its id and its whole block
/// (header included), when it ends with the terminator; else none (as
/// OpenKH starts from nothing when IsValid fails).
fn blocks(old: &[u8]) -> Vec<(i16, &[u8])> {
    if old.len() < 4 || old[old.len() - 4..] != [0xff, 0xff, 0, 0] {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at + 4 <= old.len() {
        let id = i16::from_le_bytes([old[at], old[at + 1]]);
        let size = u16::from_le_bytes([old[at + 2], old[at + 3]]) as usize;
        if id == -1 && size == 0 {
            break;
        }
        if size < 4 || at + size > old.len() {
            break;
        }
        out.push((id, &old[at..at + size]));
        at += size;
    }
    out
}

/// The script entry `old` with `programs` (id, commands) in place of the
/// programs with the same ids, the others after them.
pub fn patch(old: &[u8], programs: &[(i16, Vec<u8>)]) -> io::Result<Vec<u8>> {
    let mut list: Vec<(i16, Vec<u8>)> = blocks(old)
        .into_iter()
        .map(|(id, block)| (id, block.to_vec()))
        .collect();
    for (id, body) in programs {
        let size = u16::try_from(body.len() + 4)
            .ok()
            .filter(|s| *s <= i16::MAX as u16)
            .ok_or_else(|| invalid(format!("program {id:#x} is too long")))?;
        let mut block = Vec::with_capacity(body.len() + 4);
        block.extend(id.to_le_bytes());
        block.extend(size.to_le_bytes());
        block.extend(body);
        match list.iter_mut().find(|(old_id, _)| old_id == id) {
            Some(slot) => slot.1 = block,
            None => list.push((*id, block)),
        }
    }
    let mut out = Vec::with_capacity(old.len());
    for (_, block) in &list {
        out.extend(block);
    }
    out.extend([0xff, 0xff, 0, 0]);
    Ok(out)
}

/// The script entry `old` with the commands `text` gives (no `Program`
/// line) put at the end of every one of its programs (Mythril Studio's Area
/// step, `creator::area`: a room's own programs keep theirs and run these
/// after, whichever program the story picks). An entry with no programs
/// stays as it is.
pub fn append(old: &[u8], text: &str) -> io::Result<Vec<u8>> {
    let mut programs = compile(&format!("Program 0
{text}"))?;
    let Some((_, more)) = programs.pop() else {
        return Ok(old.to_vec());
    };
    if more.is_empty() {
        return Ok(old.to_vec());
    }
    let found = blocks(old);
    if found.is_empty() {
        return Ok(old.to_vec());
    }
    let list: Vec<(i16, Vec<u8>)> = found
        .into_iter()
        .map(|(id, block)| {
            let mut body = block[4..].to_vec();
            body.extend(&more);
            (id, body)
        })
        .collect();
    patch(old, &list)
}

fn i32_at(b: &[u8], at: usize) -> Parsed<i32> {
    crate::bytes::i32_le(b, at).ok_or_else(|| "the script ends early".to_owned())
}

fn i16_at(b: &[u8], at: usize) -> Parsed<i16> {
    crate::bytes::i16_le(b, at).ok_or_else(|| "the script ends early".to_owned())
}

fn name_at(b: &[u8], at: usize, len: usize) -> Parsed<String> {
    let bytes = b
        .get(at..at + len)
        .ok_or_else(|| "the script ends early".to_owned())?;
    let end = bytes.iter().position(|c| *c == 0).unwrap_or(len);
    Ok(format!(
        "\"{}\"",
        bytes[..end].iter().map(|c| *c as char).collect::<String>()
    ))
}

fn decompile_commands(bytes: &[u8], indent: &str, out: &mut String) -> Parsed<()> {
    let mut at = 0;
    while at + 4 <= bytes.len() {
        let op = u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let count = usize::from(u16::from_le_bytes([bytes[at + 2], bytes[at + 3]]));
        let args = bytes
            .get(at + 4..at + 4 + count * 4)
            .ok_or_else(|| "a command runs past its program".to_owned())?;
        at += 4 + count * 4;
        let (name, _, kinds) = COMMANDS
            .iter()
            .find(|(_, o, _)| *o == op)
            .ok_or_else(|| format!("opcode {op:#x} is not one OpenKH knows"))?;
        out.push_str(indent);
        out.push_str(name);
        match *name {
            "If" => {
                out.push_str(&format!(" Entrance {}\n", i32_at(args, 0)?));
                decompile_commands(&args[4..], "\t", out)?;
                continue;
            }
            "AreaSettings" => {
                out.push_str(&format!(" {} {}\n", i16_at(args, 0)?, i16_at(args, 2)?));
                let mut p = 4;
                while p + 2 <= args.len() {
                    let op = i16_at(args, p)?;
                    p += 2;
                    let setting = usize::try_from(op)
                        .ok()
                        .and_then(|i| SETTINGS.get(i))
                        .ok_or_else(|| format!("setting {op} is not one OpenKH knows"))?;
                    out.push_str(&format!("\t{setting}"));
                    match *setting {
                        "SetEvent" => {
                            let kind = i16_at(args, p)?;
                            out.push_str(&format!(" {} Type {kind}", name_at(args, p + 2, 4)?));
                            p += 6;
                        }
                        "SetJump" => {
                            let v: Vec<i16> = (1..7)
                                .map(|i| i16_at(args, p + i * 2))
                                .collect::<Parsed<_>>()?;
                            let world = usize::try_from(v[1])
                                .ok()
                                .and_then(|w| WORLDS.get(w))
                                .map_or("zz".to_owned(), |w| w.to_uppercase());
                            out.push_str(&format!(
                                " Type {} World {world} Area {} Entrance {} LocalSet {} FadeType {}",
                                v[0], v[2], v[3], v[4], v[5]
                            ));
                            p += 14;
                        }
                        "SetInventory" => {
                            let n = i16_at(args, p)?;
                            p += 2;
                            for _ in 0..n {
                                out.push_str(&format!(" {}", i32_at(args, p)?));
                                p += 4;
                            }
                        }
                        "SetUnkFlag" => {}
                        _ => {
                            out.push_str(&format!(" {}", i16_at(args, p)?));
                            p += 2;
                        }
                    }
                    out.push('\n');
                }
                continue;
            }
            _ => {}
        }
        let mut p = 0;
        for kind in kinds.iter() {
            out.push(' ');
            match kind {
                Arg::Int => {
                    out.push_str(&i32_at(args, p)?.to_string());
                    p += 4;
                }
                Arg::Music => {
                    out.push_str(&i16_at(args, p)?.to_string());
                    p += 2;
                }
                Arg::Name => {
                    out.push_str(&name_at(args, p, 4)?);
                    p += 4;
                }
                Arg::Text => {
                    p = p.next_multiple_of(4);
                    out.push_str(&name_at(args, p, 32)?);
                    p += 32;
                }
                Arg::Party => {
                    let v = i32_at(args, p)?;
                    let name = usize::try_from(v).ok().and_then(|i| PARTY.get(i));
                    out.push_str(name.ok_or_else(|| format!("party {v} has no name"))?);
                    p += 4;
                }
                Arg::Names => {
                    let names = (0..args.len() / 4)
                        .map(|i| name_at(args, i * 4, 4))
                        .collect::<Parsed<Vec<_>>>()?;
                    out.push_str(&names.join(" "));
                }
            }
        }
        out.push('\n');
    }
    Ok(())
}

/// A script entry's programs in OpenKH's text (for checking that `compile`
/// writes them back).
pub fn decompile(old: &[u8]) -> io::Result<String> {
    let mut out = String::new();
    for (id, block) in blocks(old) {
        out.push_str(&format!("Program {:#x}\n", id as u16));
        decompile_commands(&block[4..], "", &mut out).map_err(invalid)?;
        out.push('\n');
    }
    Ok(out)
}
