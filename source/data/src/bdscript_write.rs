//! Writing an enemy script (`bdx`) for OpenKH mods' `bdscript`
//! (docs/mods.md): the text OpenKH's bdscript tool writes (a YAML header
//! between two `---` lines, then assembly: `section .text` / `.bss`,
//! labels, `equ`, `db` / `dw` / `resb` / `resw` and the instructions)
//! assembled to the bytes `bdscript` reads.
//! [rewrite design; the text format, the instruction table and the
//! encoding rules are OpenKH's]
//!
//! Follows OpenKh.Command.Bdxio at commit
//! 41ac7b5fc542e92aa56b6b9b89973360877a5d96 (Apache-2.0, see NOTICE):
//! Antlr4/BdxScript.g4 (the grammar, read here by hand line by line),
//! Utils/BdxEncoder.cs (three passes, number rules, segments and labels),
//! Utils/BdxAsciiModel.cs, Models/BdxHeader.cs, Models/BdxInstruction.cs
//! and Models/BdxInstructionDescs.cs (the table below), and PatchBdscript
//! in OpenKh.Patcher/PatcherProcessor.cs. OpenKH's number readers'
//! quirks are kept (a float where a whole number is expected is refused, a
//! negative decimal `dw` keeps its low byte), so a script assembles to what
//! OpenKH would write. `%include` is refused: OpenKH's patcher reads the
//! file's name as its text, so it cannot work there either.
use std::collections::BTreeMap;
use std::io;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// An instruction argument (BdxInstructionDesc.ArgType, with IsRelative).
#[derive(Clone, Copy, PartialEq, Eq)]
enum A {
    Ssub,
    Imm16,
    Rel16,
    Imm32,
    Rel32,
    Float,
}

/// An instruction: its name, its code word and the bits that identify it,
/// its size in words, its arguments and its older names.
struct I {
    name: &'static str,
    code: u16,
    mask: u16,
    size: i32,
    args: &'static [A],
    old: &'static [&'static str],
}

#[rustfmt::skip]
const INSTRUCTIONS: [I; 72] = [
    I { name: "push", code: 0x0000, mask: 0x003f, size: 3, args: &[A::Imm32], old: &["pushImm"] },
    I { name: "push.s", code: 0x0010, mask: 0x003f, size: 3, args: &[A::Float], old: &["pushImmf"] },
    I { name: "push.sp", code: 0x0020, mask: 0xffff, size: 2, args: &[A::Imm16], old: &["pushFromPSp"] },
    I { name: "push.wp", code: 0x0060, mask: 0xffff, size: 2, args: &[A::Imm16], old: &["pushFromPWp"] },
    I { name: "push.sp.d", code: 0x00a0, mask: 0xffff, size: 2, args: &[A::Imm16], old: &["pushFromPSpVal"] },
    I { name: "push.bd", code: 0x00e0, mask: 0xffff, size: 2, args: &[A::Imm16], old: &["pushFromPAi"] },
    I { name: "push.d.sp", code: 0x0030, mask: 0xffff, size: 2, args: &[A::Imm16], old: &["pushFromFSp"] },
    I { name: "push.d.wp", code: 0x0070, mask: 0xffff, size: 2, args: &[A::Imm16], old: &["pushFromFWp"] },
    I { name: "push.d.sp.d", code: 0x00b0, mask: 0xffff, size: 2, args: &[A::Imm16], old: &["pushFromFSpVal"] },
    I { name: "push.d.bd", code: 0x00f0, mask: 0xffff, size: 2, args: &[A::Imm16], old: &["pushFromFAi"] },
    I { name: "pop.sp", code: 0x0001, mask: 0xffcf, size: 2, args: &[A::Imm16], old: &["popToSp"] },
    I { name: "pop.wp", code: 0x0041, mask: 0xffcf, size: 2, args: &[A::Imm16], old: &["popToWp"] },
    I { name: "pop.sp.d", code: 0x0081, mask: 0xffcf, size: 2, args: &[A::Imm16], old: &["popToSpVal"] },
    I { name: "pop.bd", code: 0x00c1, mask: 0xffcf, size: 2, args: &[A::Imm16], old: &["popToAi"] },
    I { name: "memcpy.sp", code: 0x0002, mask: 0xffcf, size: 3, args: &[A::Imm16, A::Imm16], old: &["memcpyToSp"] },
    I { name: "memcpy.wp", code: 0x0042, mask: 0xffcf, size: 3, args: &[A::Imm16, A::Imm16], old: &["memcpyToWp"] },
    I { name: "memcpy.sp.d", code: 0x0082, mask: 0xffcf, size: 3, args: &[A::Imm16, A::Imm16], old: &["memcpyToSpVal"] },
    I { name: "memcpy.bd", code: 0x00c2, mask: 0xffcf, size: 3, args: &[A::Imm16, A::Imm16], old: &["memcpyToSpAi"] },
    I { name: "push.d.pop", code: 0x0003, mask: 0x000f, size: 2, args: &[A::Imm16], old: &["fetchValue"] },
    I { name: "memcpy", code: 0x0004, mask: 0x000f, size: 1, args: &[A::Ssub], old: &[] },
    I { name: "cvt.w.s", code: 0x0005, mask: 0xffff, size: 1, args: &[], old: &["citf"] },
    I { name: "neg", code: 0x0085, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "not", code: 0x00c5, mask: 0xffff, size: 1, args: &[], old: &["inv"] },
    I { name: "seqz", code: 0x0105, mask: 0xffff, size: 1, args: &[], old: &["eqz"] },
    I { name: "abs", code: 0x0145, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "sltz", code: 0x0185, mask: 0xffff, size: 1, args: &[], old: &["msb"] },
    I { name: "slez", code: 0x01c5, mask: 0xffff, size: 1, args: &[], old: &["info"] },
    I { name: "seqz", code: 0x0205, mask: 0xffff, size: 1, args: &[], old: &["eqz"] },
    I { name: "snez", code: 0x0245, mask: 0xffff, size: 1, args: &[], old: &["neqz"] },
    I { name: "sgez", code: 0x0285, mask: 0xffff, size: 1, args: &[], old: &["msbi"] },
    I { name: "sgtz", code: 0x02c5, mask: 0xffff, size: 1, args: &[], old: &["ipos"] },
    I { name: "cvt.s.w", code: 0x0055, mask: 0xffff, size: 1, args: &[], old: &["cfti"] },
    I { name: "neg.s", code: 0x0095, mask: 0xffff, size: 1, args: &[], old: &["negf"] },
    I { name: "abs.s", code: 0x0155, mask: 0xffff, size: 1, args: &[], old: &["absf"] },
    I { name: "sltz.s", code: 0x0195, mask: 0xffff, size: 1, args: &[], old: &["infzf"] },
    I { name: "slez.s", code: 0x01d5, mask: 0xffff, size: 1, args: &[], old: &["infoezf"] },
    I { name: "seqz.s", code: 0x0215, mask: 0xffff, size: 1, args: &[], old: &["eqzf"] },
    I { name: "snez.s", code: 0x0255, mask: 0xffff, size: 1, args: &[], old: &["neqzf"] },
    I { name: "sgez.s", code: 0x0295, mask: 0xffff, size: 1, args: &[], old: &["supoezf"] },
    I { name: "sgtz.s", code: 0x02d5, mask: 0xffff, size: 1, args: &[], old: &["supzf"] },
    I { name: "add", code: 0x0006, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "sub", code: 0x0046, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "mul", code: 0x0086, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "div", code: 0x00c6, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "mod", code: 0x0106, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "and", code: 0x0146, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "or", code: 0x0186, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "xor", code: 0x01c6, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "sll", code: 0x0206, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "sra", code: 0x0246, mask: 0xffff, size: 1, args: &[], old: &[] },
    I { name: "land", code: 0x0286, mask: 0xffff, size: 1, args: &[], old: &["eqzv"] },
    I { name: "lor", code: 0x02c6, mask: 0xffff, size: 1, args: &[], old: &["neqzv"] },
    I { name: "add.s", code: 0x0016, mask: 0xffff, size: 1, args: &[], old: &["addf"] },
    I { name: "sub.s", code: 0x0056, mask: 0xffff, size: 1, args: &[], old: &["subf"] },
    I { name: "mul.s", code: 0x0096, mask: 0xffff, size: 1, args: &[], old: &["mulf"] },
    I { name: "div.s", code: 0x00d6, mask: 0xffff, size: 1, args: &[], old: &["divf"] },
    I { name: "mod.s", code: 0x0116, mask: 0xffff, size: 1, args: &[], old: &["modf"] },
    I { name: "b", code: 0x0007, mask: 0xffcf, size: 2, args: &[A::Rel16], old: &["jmp"] },
    I { name: "beqz", code: 0x0047, mask: 0xffcf, size: 2, args: &[A::Rel16], old: &["jz"] },
    I { name: "bnez", code: 0x0087, mask: 0xffcf, size: 2, args: &[A::Rel16], old: &["jnz"] },
    I { name: "jal", code: 0x0008, mask: 0x000f, size: 2, args: &[A::Ssub, A::Rel16], old: &["gosub"] },
    I { name: "halt", code: 0x0009, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "exit", code: 0x0049, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "ret", code: 0x0089, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "drop", code: 0x00c9, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "dup", code: 0x0149, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "sin", code: 0x0189, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "cos", code: 0x01c9, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "degr", code: 0x0209, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "radd", code: 0x0249, mask: 0xffcf, size: 1, args: &[], old: &[] },
    I { name: "syscall", code: 0x000a, mask: 0x000f, size: 2, args: &[A::Ssub, A::Imm16], old: &[] },
    I { name: "jal32", code: 0x000b, mask: 0x000f, size: 3, args: &[A::Ssub, A::Rel32], old: &["gosub32"] },
];

/// The instruction a name stands for: its own name first, then the older
/// names, the first in the table winning.
fn instruction(name: &str) -> Option<&'static I> {
    INSTRUCTIONS
        .iter()
        .find(|i| i.name == name)
        .or_else(|| INSTRUCTIONS.iter().find(|i| i.old.contains(&name)))
}

/// A written number or name, as the grammar's `numberdata` / `id`.
#[derive(Clone, Debug)]
enum Arg {
    Dec(String),
    Hex(String),
    Float(String),
    Id(String),
}

fn is_hex_digits(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_dec(t: &str) -> bool {
    let digits = t.strip_prefix(['-', '+']).unwrap_or(t);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// FLOATNUM: `[-+]?[0-9]*.[0-9]+` or `[0-9]+[eE][-+]?[0-9]+`. A word of hex
/// digits only (`1e5`) is HEX to OpenKH's lexer, so a name.
fn is_float(t: &str) -> bool {
    if is_hex_digits(t) {
        return false;
    }
    let body = t.strip_prefix(['-', '+']).unwrap_or(t);
    if let Some((int, frac)) = body.split_once('.') {
        return int.bytes().all(|b| b.is_ascii_digit())
            && !frac.is_empty()
            && frac.bytes().all(|b| b.is_ascii_digit());
    }
    if body.len() != t.len() {
        return false;
    }
    match body.split_once(['e', 'E']) {
        Some((m, e)) => {
            let e = e.strip_prefix(['-', '+']).unwrap_or(e);
            is_dec(m)
                && !m.starts_with(['-', '+'])
                && !e.is_empty()
                && e.bytes().all(|b| b.is_ascii_digit())
        }
        None => false,
    }
}

fn arg(t: &str) -> Arg {
    if let Some(hex) = t.strip_prefix("0x") {
        Arg::Hex(hex.to_owned())
    } else if is_dec(t) {
        Arg::Dec(t.to_owned())
    } else if is_float(t) {
        Arg::Float(t.to_owned())
    } else {
        Arg::Id(t.to_owned())
    }
}

type Parsed<T> = Result<T, String>;

/// A whole number (Helper.GetAsInt32 / NumberdataContextToInt32...): a
/// decimal as unsigned 32-bit, else signed; a hexadecimal as unsigned
/// 32-bit; a float refused.
fn int32(a: &Arg, at: &str) -> Parsed<i32> {
    match a {
        Arg::Dec(t) => t
            .strip_prefix('+')
            .unwrap_or(t)
            .parse::<u32>()
            .map(|v| v as i32)
            .or_else(|_| t.parse::<i32>())
            .map_err(|_| format!("{at} must be a 32-bit number")),
        Arg::Hex(t) => u32::from_str_radix(t, 16)
            .map(|v| v as i32)
            .map_err(|_| format!("{at} must be a 32-bit number")),
        Arg::Float(_) => Err(format!("{at} a float number is not allowed here")),
        Arg::Id(_) => unreachable!("names are looked up by the caller"),
    }
}

/// What a name stands for.
#[derive(Clone, Copy)]
enum Label {
    /// An instruction address (in words from byte 16).
    Code(i32),
    /// A byte offset in the work area.
    Work(i32),
    /// An `equ` value.
    Const(i32),
}

impl Label {
    fn value(self) -> i32 {
        match self {
            Label::Code(v) | Label::Work(v) | Label::Const(v) => v,
        }
    }
}

/// One line of the script, read.
struct Line {
    row: usize,
    label: Option<String>,
    statement: Statement,
}

enum Statement {
    None,
    Section(bool),
    Equ(String, Arg),
    Db(Vec<Result<Arg, Vec<u8>>>),
    Dw(Vec<Arg>),
    Resb(Arg),
    Resw(Arg),
    Instruction(String, Vec<Arg>),
}

/// The line's words: split at spaces, tabs and commas, a `'...'` string
/// kept whole with its quotes; a `;` starts a comment.
fn words(row: usize, line: &str) -> Parsed<Vec<String>> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ';' => break,
            ' ' | '\t' | ',' => {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
            }
            ':' => {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                out.push(":".to_owned());
            }
            '\'' | '"' => {
                word.push(c);
                loop {
                    let next = chars
                        .next()
                        .ok_or_else(|| format!("line {row}: a {c} is not closed"))?;
                    word.push(next);
                    if next == c {
                        break;
                    }
                }
            }
            _ => word.push(c),
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    Ok(out)
}

fn read_lines(script: &str, first_row: usize) -> Parsed<Vec<Line>> {
    let mut out = Vec::new();
    for (i, text) in script.split('\n').enumerate() {
        let row = first_row + i + 1;
        let mut w = words(row, text.trim_end_matches('\r'))?;
        let mut label = None;
        if w.len() >= 2 && w[1] == ":" {
            label = Some(w[0].clone());
            w.drain(..2);
        }
        let statement = match w.first().map(String::as_str) {
            None => Statement::None,
            Some("section") => match w.get(1).map(String::as_str) {
                Some(".text") => Statement::Section(false),
                Some(".bss") => Statement::Section(true),
                other => {
                    return Err(format!(
                        "line {row}: unknown section {}",
                        other.unwrap_or("")
                    ));
                }
            },
            Some("%include") => {
                return Err(format!(
                    "line {row}: %include is not supported (OpenKH's patcher cannot read it either)"
                ));
            }
            Some("db") => Statement::Db(
                w[1..]
                    .iter()
                    .map(
                        |t| match t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
                            Some(text) => Err(text
                                .chars()
                                .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
                                .collect()),
                            None => Ok(arg(t)),
                        },
                    )
                    .collect(),
            ),
            Some("dw") => Statement::Dw(w[1..].iter().map(|t| arg(t)).collect()),
            Some("resb") | Some("resw") => {
                let a = arg(w
                    .get(1)
                    .ok_or_else(|| format!("line {row}: a size is missing"))?);
                if w[0] == "resb" {
                    Statement::Resb(a)
                } else {
                    Statement::Resw(a)
                }
            }
            Some(_) if w.get(1).map(String::as_str) == Some("equ") => {
                let value = w
                    .get(2)
                    .ok_or_else(|| format!("line {row}: equ has no value"))?;
                Statement::Equ(w[0].clone(), arg(value))
            }
            Some(name) => {
                Statement::Instruction(name.to_owned(), w[1..].iter().map(|t| arg(t)).collect())
            }
        };
        if label.is_some() || !matches!(statement, Statement::None) {
            out.push(Line {
                row,
                label,
                statement,
            });
        }
    }
    Ok(out)
}

/// The header's fields (BdxHeader): its name, sizes and triggers (key and
/// address, the address a number or a label).
struct Header {
    name: [u8; 16],
    work: i32,
    stack: i32,
    temp: i32,
    triggers: Vec<(i32, Arg)>,
    empty: bool,
}

fn header(text: &str) -> Parsed<Header> {
    let value = crate::yaml_subset::parse(text)?;
    let empty_map = serde_json::Map::new();
    let map = value.as_object().unwrap_or(&empty_map);
    let get = |key: &str| {
        map.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    };
    let number = |key: &str| -> Parsed<i32> {
        match get(key).and_then(|v| v.as_str()) {
            None => Ok(0),
            Some(t) => int32(&arg(t.trim()), key),
        }
    };
    let mut name = [0u8; 16];
    if let Some(text) = get("Name").and_then(|v| v.as_str()) {
        for (d, c) in name.iter_mut().zip(text.chars()) {
            *d = if c.is_ascii() { c as u8 } else { b'?' };
        }
    }
    let mut triggers = Vec::new();
    for item in get("Triggers")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        let field = |key: &str| {
            item.as_object()
                .and_then(|m| m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)))
                .and_then(|(_, v)| v.as_str())
                .unwrap_or("0")
                .trim()
                .to_owned()
        };
        let key = int32(&arg(&field("Key")), "a trigger's Key")?;
        triggers.push((key, arg(&field("Addr"))));
    }
    Ok(Header {
        name,
        work: number("WorkSize")?,
        stack: number("StackSize")?,
        temp: number("TempSize")?,
        triggers,
        empty: get("IsEmpty")
            .and_then(|v| v.as_str())
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("true")),
    })
}

/// The script a bdscript text describes (BdxEncoder): three passes, the
/// first placing code and labels, the second resolving `equ`, the last
/// writing.
pub fn assemble(text: &str) -> io::Result<Vec<u8>> {
    assemble_text(text).map_err(invalid)
}

fn assemble_text(text: &str) -> Parsed<Vec<u8>> {
    // (A lone `\r` ends a line too, as OpenKH's grammar has it.)
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let separators: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| **l == "---")
        .map(|(i, _)| i)
        .take(2)
        .collect();
    let [first, second] = separators[..] else {
        return Err("a bdscript text has its header between two '---' lines".to_owned());
    };
    let head = header(&lines[first + 1..second].join("\n"))?;
    let script = lines[second + 1..].join("\n");
    if script.trim().is_empty() && head.empty {
        return Ok(Vec::new());
    }
    let program = read_lines(&script, second + 1)?;
    let mut labels: BTreeMap<String, Label> = BTreeMap::new();
    let mut last_bss = 0;
    let mut out = Vec::new();
    for pass in 0..3 {
        let (bytes, bss) = run_pass(&head, &program, &mut labels, pass == 0, last_bss)?;
        last_bss = bss;
        out = bytes;
    }
    Ok(out)
}

fn run_pass(
    head: &Header,
    program: &[Line],
    labels: &mut BTreeMap<String, Label>,
    first: bool,
    last_bss: i32,
) -> Parsed<(Vec<u8>, i32)> {
    let mut words: Vec<u8> = Vec::new();
    words.extend(head.name);
    let work = if !first && head.work < last_bss {
        last_bss
    } else {
        head.work
    };
    words.extend(work.to_le_bytes());
    words.extend(head.stack.to_le_bytes());
    words.extend(head.temp.to_le_bytes());
    let lookup = |labels: &BTreeMap<String, Label>, name: &str, at: &str| -> Parsed<Label> {
        labels
            .get(name)
            .copied()
            .ok_or_else(|| format!("{at} label {name} not found"))
    };
    let value = |labels: &BTreeMap<String, Label>, a: &Arg, at: &str| -> Parsed<i32> {
        if first {
            return Ok(0);
        }
        match a {
            Arg::Id(name) => lookup(labels, name, at).map(Label::value),
            other => int32(other, at),
        }
    };
    for (key, addr) in &head.triggers {
        words.extend(key.to_le_bytes());
        words.extend(value(labels, addr, "a trigger's Addr:")?.to_le_bytes());
    }
    words.extend([0; 8]);
    let mut in_bss = false;
    let mut bss = 0i32;
    let align = |words: &mut Vec<u8>| {
        if words.len() % 2 == 1 {
            words.push(0);
        }
    };
    let pc = |words: &Vec<u8>| (words.len() / 2) as i32 - 8;
    for line in program {
        let at = format!("line {}:", line.row);
        let add = |labels: &mut BTreeMap<String, Label>, name: &str, label: Label| {
            if first && labels.contains_key(name) {
                return Err(format!("{at} label {name} is defined twice"));
            }
            labels.insert(name.to_owned(), label);
            Ok(())
        };
        if let Statement::Equ(name, number) = &line.statement {
            add(labels, name, Label::Const(int32(number, &at)?))?;
        }
        if let Some(name) = &line.label {
            align(&mut words);
            let label = if in_bss {
                Label::Work(bss)
            } else {
                Label::Code(pc(&words))
            };
            add(labels, name, label)?;
        }
        let no_data = || format!("{at} `section .bss` cannot hold data; use resb or resw");
        match &line.statement {
            Statement::None | Statement::Equ(..) => {}
            Statement::Section(bss_section) => in_bss = *bss_section,
            Statement::Db(items) => {
                for item in items {
                    if in_bss {
                        return Err(no_data());
                    }
                    match item {
                        Err(text) => words.extend(text),
                        Ok(Arg::Id(name)) => {
                            let v = if first {
                                0
                            } else {
                                lookup(labels, name, &at)?.value()
                            };
                            words.push(v as u8);
                        }
                        Ok(Arg::Dec(t)) => words.push(
                            t.parse::<u8>()
                                .or_else(|_| t.parse::<i8>().map(|v| v as u8))
                                .map_err(|_| format!("{at} {t} must be a byte"))?,
                        ),
                        Ok(Arg::Hex(t)) => words.push(
                            u8::from_str_radix(t, 16)
                                .map_err(|_| format!("{at} 0x{t} must be a byte"))?,
                        ),
                        Ok(Arg::Float(_)) => {
                            return Err(format!("{at} a float number is not allowed here"));
                        }
                    }
                }
            }
            Statement::Dw(items) => {
                align(&mut words);
                for item in items {
                    if in_bss {
                        return Err(no_data());
                    }
                    let v: u16 = match item {
                        Arg::Id(name) => {
                            let v = if first {
                                0
                            } else {
                                lookup(labels, name, &at)?.value()
                            };
                            if !(-127..=255).contains(&v) {
                                return Err(format!("{at} {name} must be from -127 to 255 here"));
                            }
                            v as u16
                        }
                        // A negative decimal keeps its low byte, as OpenKH's
                        // GetAsUInt16 does.
                        Arg::Dec(t) => t
                            .strip_prefix('+')
                            .unwrap_or(t)
                            .parse::<u16>()
                            .or_else(|_| t.parse::<i16>().map(|v| u16::from(v as u8)))
                            .map_err(|_| format!("{at} {t} must be 16-bit"))?,
                        Arg::Hex(t) => u16::from_str_radix(t, 16)
                            .map_err(|_| format!("{at} 0x{t} must be 16-bit"))?,
                        Arg::Float(_) => {
                            return Err(format!("{at} a float number is not allowed here"));
                        }
                    };
                    words.extend(v.to_le_bytes());
                }
            }
            Statement::Resb(size) | Statement::Resw(size) => {
                let n = match size {
                    Arg::Id(name) => {
                        if first {
                            0
                        } else {
                            lookup(labels, name, &at)?.value()
                        }
                    }
                    other => int32(other, &at)?,
                };
                let n = if matches!(line.statement, Statement::Resw(_)) {
                    n.wrapping_mul(2)
                } else {
                    n
                };
                if in_bss {
                    bss = bss.wrapping_add(n);
                } else {
                    let n = usize::try_from(n).map_err(|_| format!("{at} a negative size"))?;
                    if n > 1 << 24 {
                        return Err(format!("{at} {n} bytes is too many"));
                    }
                    words.resize(words.len() + n, 0);
                }
            }
            Statement::Instruction(name, args) => {
                let desc = instruction(name)
                    .ok_or_else(|| format!("{at} unknown instruction '{name}'"))?;
                if in_bss {
                    return Err(format!("{at} this must be in `section .text`"));
                }
                if args.len() < desc.args.len() {
                    return Err(format!("{at} {name} takes {} arguments", desc.args.len()));
                }
                let here = pc(&words);
                let ranged = |a: &Arg, min: i64, max: i64| -> Parsed<i32> {
                    let v = value(labels, a, &at)?;
                    // A number is range-checked; a label's value is not.
                    if !matches!(a, Arg::Id(_)) && !(min..=max).contains(&i64::from(v)) {
                        return Err(format!("{at} the value must be from {min} to {max}"));
                    }
                    Ok(v)
                };
                let mut code = desc.code;
                for (kind, a) in desc.args.iter().zip(args) {
                    if *kind == A::Ssub {
                        let v = ranged(a, -2048, 4095)?;
                        code = (code & !(0xfff << 6)) | (((v as u32 & 0xfff) << 6) as u16);
                    }
                }
                words.extend(code.to_le_bytes());
                for (kind, a) in desc.args.iter().zip(args) {
                    let back = -here - desc.size;
                    match kind {
                        A::Ssub => {}
                        A::Imm16 => words.extend((ranged(a, -32768, 65535)? as u16).to_le_bytes()),
                        A::Rel16 => words.extend(
                            (back.wrapping_add(ranged(a, -32768, 32767)?) as u16).to_le_bytes(),
                        ),
                        A::Imm32 => words.extend(
                            (ranged(a, i32::MIN.into(), i32::MAX.into())? as u32).to_le_bytes(),
                        ),
                        A::Rel32 => words.extend(
                            (back.wrapping_add(ranged(a, i32::MIN.into(), i32::MAX.into())?)
                                as u32)
                                .to_le_bytes(),
                        ),
                        A::Float => {
                            let v: f32 = if first {
                                0.0
                            } else {
                                match a {
                                    Arg::Id(name) => match lookup(labels, name, &at)? {
                                        Label::Const(v) => v as f32,
                                        _ => {
                                            return Err(format!(
                                                "{at} label {name} cannot be used here"
                                            ));
                                        }
                                    },
                                    Arg::Dec(t) | Arg::Float(t) => t
                                        .parse::<f32>()
                                        .map_err(|_| format!("{at} {t} is not a number"))?,
                                    Arg::Hex(t) => {
                                        return Err(format!("{at} 0x{t} is not a float number"));
                                    }
                                }
                            };
                            words.extend(v.to_le_bytes());
                        }
                    }
                }
            }
        }
    }
    align(&mut words);
    Ok((words, bss))
}

/// A model file (`obj/<name>.mdlx`, a BAR) with `script` in place of its
/// own: its first type-3 entry that holds one, the entry
/// `enemy_pattern::patch_model` writes a pattern into. A model with no
/// script is refused, and so is an empty `script`: nothing is added to a
/// model and nothing taken from it.
pub fn replace_in_model(model: &[u8], script: Vec<u8>) -> io::Result<Vec<u8>> {
    use crate::bar::BarData;
    if script.is_empty() {
        return Err(invalid("the script is empty"));
    }
    let mut archive = crate::bar::parse_bar(model)?;
    let item = archive
        .items
        .iter_mut()
        .find(|i| i.entry_type == 3 && matches!(&i.data, BarData::Bytes(b) if !b.is_empty()))
        .ok_or_else(|| invalid("this model has no script"))?;
    item.data = BarData::Bytes(script);
    // The entry changed size: the recorded layout no longer holds it.
    archive.layout = None;
    Ok(crate::bar::write_bar(&archive))
}

/// A script as text the assembler reads back to the same bytes (for
/// checking `assemble`; not OpenKH's own decoder output): the header, then
/// each word that is an instruction OpenKH knows as that instruction,
/// targets of branches as word addresses, anything else as `dw`.
pub fn disassemble(bytes: &[u8]) -> io::Result<String> {
    let word = |at: usize| -> io::Result<u32> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| invalid("the script ends inside its header"))
    };
    let name: String = bytes
        .get(..16)
        .ok_or_else(|| invalid("the script ends inside its header"))?
        .iter()
        .take_while(|b| **b != 0)
        .map(|b| *b as char)
        .collect();
    let mut out = format!(
        "---\nName: '{}'\nWorkSize: {}\nStackSize: {}\nTempSize: {}\nTriggers:\n",
        name.replace('\'', "''"),
        word(16)? as i32,
        word(20)? as i32,
        word(24)? as i32
    );
    let mut at = 28;
    loop {
        let (key, addr) = (word(at)?, word(at + 4)?);
        at += 8;
        if key == 0 && addr == 0 {
            break;
        }
        out.push_str(&format!("- Key: {}\n  Addr: {}\n", key as i32, addr as i32));
    }
    out.push_str("---\nsection .text\n");
    let half = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    while at + 2 <= bytes.len() {
        let pc = (at / 2) as i32 - 8;
        let code = half(at);
        let found = INSTRUCTIONS
            .iter()
            .find(|i| code & i.mask == i.code)
            .filter(|i| {
                let ssub = if i.args.contains(&A::Ssub) {
                    code & !0x3f
                } else {
                    0
                };
                // (A name that stands for another code, as the second `seqz`
                // does, is written as `dw`.)
                i.code | ssub == code
                    && at + i.size as usize * 2 <= bytes.len()
                    && instruction(i.name).is_some_and(|named| named.code == i.code)
            });
        let line = found.and_then(|i| {
            let mut args = Vec::new();
            let mut p = at + 2;
            for kind in i.args {
                match kind {
                    A::Ssub => args.push(((code >> 6) & 0x3ff).to_string()),
                    A::Imm16 => {
                        args.push(half(p).to_string());
                        p += 2;
                    }
                    A::Rel16 => {
                        args.push((pc + i.size + i32::from(half(p) as i16)).to_string());
                        p += 2;
                    }
                    A::Imm32 | A::Rel32 => {
                        let v = u32::from(half(p)) | u32::from(half(p + 2)) << 16;
                        let v = if *kind == A::Rel32 {
                            pc.wrapping_add(i.size).wrapping_add(v as i32)
                        } else {
                            v as i32
                        };
                        args.push(v.to_string());
                        p += 4;
                    }
                    A::Float => {
                        let v = f32::from_bits(u32::from(half(p)) | u32::from(half(p + 2)) << 16);
                        if !v.is_finite() || (v == 0.0 && v.is_sign_negative()) {
                            return None;
                        }
                        args.push(format!("{v}"));
                        p += 4;
                    }
                }
            }
            Some((format!("{} {}", i.name, args.join(", ")), i.size as usize))
        });
        match line {
            Some((text, size)) => {
                out.push_str(&text);
                out.push('\n');
                at += size * 2;
            }
            None => {
                out.push_str(&format!("dw 0x{code:04x}\n"));
                at += 2;
            }
        }
    }
    if at < bytes.len() {
        out.push_str(&format!("db 0x{:02x}\n", bytes[at]));
    }
    Ok(out)
}
