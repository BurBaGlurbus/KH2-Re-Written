//! Writing game messages for OpenKH mods' `kh2msg` (docs/mods.md): the text
//! syntax OpenKH's message tools write (plain characters, `{...}` symbols,
//! `{:command arguments}`) turned into the International system encoding,
//! and messages replaced or added, by id, in a message file.
//! [rewrite design; the syntax and the command table are OpenKH's]
//!
//! Follows OpenKH's MsgSerializer.Text.cs (DeserializeText), MsgSerializer.cs
//! (the command names, their arguments and the icon names),
//! InternationalSystemEncode.cs and Msg.cs at commit
//! 41ac7b5fc542e92aa56b6b9b89973360877a5d96 (Apache-2.0, see NOTICE). The
//! characters are `message_text`'s table. The written file lists messages
//! by id with each one's bytes in turn; OpenKH's sharing of equal tails
//! between messages (WriteOptimized) is not done, so a file is larger but
//! reads the same.
use crate::{message, message_text};
use std::collections::BTreeMap;
use std::io;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// A command's name, its byte and how many argument bytes follow it.
const COMMANDS: [(&str, u8, usize); 30] = [
    ("end", 0x00, 0),
    ("reset", 0x03, 0),
    ("theme", 0x04, 1),
    ("unk05", 0x05, 6),
    ("unk06", 0x06, 1),
    ("color", 0x07, 4),
    ("unk08", 0x08, 3),
    ("icon", 0x09, 1),
    ("scale", 0x0a, 1),
    ("width", 0x0b, 1),
    ("linespacing", 0x0c, 1),
    ("unk0d", 0x0d, 0),
    ("unk0e", 0x0e, 1),
    ("unk0f", 0x0f, 5),
    ("clear", 0x10, 0),
    ("position", 0x11, 4),
    ("unk12", 0x12, 2),
    ("unk13", 0x13, 4),
    ("delay", 0x14, 2),
    ("chardelay", 0x15, 2),
    ("unk16", 0x16, 1),
    ("delayandfade", 0x17, 2),
    ("unk18", 0x18, 2),
    ("t2", 0x19, 1),
    ("t3", 0x1a, 1),
    ("t4", 0x1b, 1),
    ("t5", 0x1c, 1),
    ("t6", 0x1d, 1),
    ("t7", 0x1e, 1),
    ("t8", 0x1f, 1),
];

/// Bytes written as two-digit hexadecimal numbers with spaces between.
fn hex_bytes(text: &str) -> io::Result<Vec<u8>> {
    text.split(' ')
        .map(|part| {
            u8::from_str_radix(part, 16)
                .map_err(|_| invalid(format!("\"{part}\" is not a byte in hexadecimal")))
        })
        .collect()
}

/// One `{:name arguments}` command as its bytes.
fn command(inside: &str, out: &mut Vec<u8>) -> io::Result<()> {
    let (name, arguments) = match inside.split_once(' ') {
        Some((name, rest)) => (name, rest.trim()),
        None => (inside, ""),
    };
    // Bytes written out as they are.
    if name == "unk" {
        out.extend(hex_bytes(arguments)?);
        return Ok(());
    }
    if name == "tabulation" {
        out.push(
            message_text::tabulation_code().ok_or_else(|| invalid("no tab in this encoding"))?,
        );
        return Ok(());
    }
    let &(_, code, length) = COMMANDS
        .iter()
        .find(|(n, ..)| *n == name)
        .ok_or_else(|| invalid(format!("the command {{:{name}}} is not known")))?;
    let data = match name {
        "unk0d" | "clear" | "end" | "reset" => Vec::new(),
        "color" => {
            let digits = arguments.strip_prefix('#').unwrap_or(arguments);
            if digits.len() < 8 || !digits.is_ascii() {
                return Err(invalid(format!(
                    "\"{arguments}\" is not a colour (#RRGGBBAA)"
                )));
            }
            (0..4)
                .map(|i| u8::from_str_radix(&digits[i * 2..i * 2 + 2], 16))
                .collect::<Result<Vec<u8>, _>>()
                .map_err(|_| invalid(format!("\"{arguments}\" is not a colour (#RRGGBBAA)")))?
        }
        "icon" => vec![
            ICONS
                .iter()
                .find(|(_, icon)| *icon == arguments)
                .map(|(id, _)| *id)
                .ok_or_else(|| invalid(format!("the icon \"{arguments}\" is not known")))?,
        ],
        "scale" | "width" => vec![
            arguments
                .parse()
                .map_err(|_| invalid(format!("\"{arguments}\" is not a number from 0 to 255")))?,
        ],
        "position" => {
            let mut parts = arguments
                .split(',')
                .map(|p| p.trim().parse::<i16>().unwrap_or(0));
            let (x, y) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
            [x.to_le_bytes(), y.to_le_bytes()].concat()
        }
        _ => hex_bytes(arguments)?,
    };
    if data.len() < length {
        return Err(invalid(format!(
            "{{:{name}}} needs {length} byte{} after it",
            if length == 1 { "" } else { "s" }
        )));
    }
    out.push(code);
    out.extend(&data[..length]);
    Ok(())
}

/// `text` in OpenKH's message syntax as one encoded message, its end
/// included.
pub fn encode_text(text: &str) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() + 1);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '\r' => {}
            '\t' => out.push(
                message_text::tabulation_code()
                    .ok_or_else(|| invalid("no tab in this encoding"))?,
            ),
            '{' => {
                let end = rest.find('}').ok_or_else(|| invalid("a { is not closed"))?;
                let inside = &rest[..end];
                rest = &rest[end + 1..];
                match inside.strip_prefix(':') {
                    Some(inside) => command(inside, &mut out)?,
                    None => out.push(message_text::complex_code(inside).ok_or_else(|| {
                        invalid(format!(
                            "the symbol {{{inside}}} is not in the game's characters"
                        ))
                    })?),
                }
            }
            c => out.push(message_text::character_code(c).ok_or_else(|| {
                invalid(format!(
                    "the character \"{c}\" is not in the game's characters"
                ))
            })?),
        }
    }
    out.push(0);
    Ok(out)
}

/// An encoded message (International system) in OpenKH's message syntax,
/// as `encode_text` reads it back: its commands as `{:name arguments}`,
/// symbols as `{symbol}`, and bytes it cannot name as `{:unk XX}`; the
/// end left off. Mythril Studio's text editor shows the game's own words
/// with their codes this way, so a change keeps them.
pub fn decode_text(encoded: &[u8]) -> String {
    use crate::message_text::{InternationalContent as C, decode_international_system};
    let hex = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let Ok(segments) = decode_international_system(encoded) else {
        return crate::creations::plain_text(encoded);
    };
    let mut out = String::new();
    for segment in segments {
        let bytes = segment.encoded;
        match segment.content {
            C::Text(text) => out.push_str(&text),
            C::Complex(symbol) => {
                out.push('{');
                out.push_str(symbol);
                out.push('}');
            }
            C::Command => {
                let (Some(&code), arguments) = (bytes.first(), bytes.get(1..).unwrap_or(&[]))
                else {
                    continue;
                };
                if code == 0 {
                    continue;
                }
                if Some(code) == message_text::tabulation_code() {
                    out.push('\t');
                    continue;
                }
                let Some(&(name, _, length)) = COMMANDS.iter().find(|(_, c, _)| *c == code) else {
                    out.push_str(&format!("{{:unk {}}}", hex(bytes)));
                    continue;
                };
                if arguments.len() < length {
                    out.push_str(&format!("{{:unk {}}}", hex(bytes)));
                    continue;
                }
                let text = match name {
                    "reset" | "clear" | "unk0d" => format!("{{:{name}}}"),
                    "color" => format!("{{:color #{}}}", hex(arguments).replace(' ', "")),
                    "icon" => match ICONS.iter().find(|(id, _)| *id == arguments[0]) {
                        Some((_, icon)) => format!("{{:icon {icon}}}"),
                        None => format!("{{:unk {}}}", hex(bytes)),
                    },
                    "scale" | "width" => format!("{{:{name} {}}}", arguments[0]),
                    "position" => {
                        let x = i16::from_le_bytes([arguments[0], arguments[1]]);
                        let y = i16::from_le_bytes([arguments[2], arguments[3]]);
                        format!("{{:position {x},{y}}}")
                    }
                    _ => format!("{{:{name} {}}}", hex(arguments)),
                };
                out.push_str(&text);
            }
            C::Unsupported { .. } | C::UnmappedTable => {
                out.push_str(&format!("{{:unk {}}}", hex(bytes)));
            }
        }
    }
    out
}

/// The message file `original` (or nothing: a new one) with each of
/// `changes` (a message's id and its encoded bytes) replaced or added,
/// written in id order.
pub fn patch_messages(original: &[u8], changes: &[(u16, Vec<u8>)]) -> io::Result<Vec<u8>> {
    let mut messages: BTreeMap<i32, Vec<u8>> = BTreeMap::new();
    if !original.is_empty() {
        for entry in message::read_messages(original)?.entries {
            let start = entry.source_offset as usize;
            let bytes = original[start..start + entry.encoded_length as usize].to_vec();
            messages.entry(entry.id).or_insert(bytes);
        }
    }
    for (id, bytes) in changes {
        messages.insert(i32::from(*id), bytes.clone());
    }
    let table_end = 8 + messages.len() * 8;
    let mut out = Vec::with_capacity(table_end + messages.values().map(Vec::len).sum::<usize>());
    out.extend(1u32.to_le_bytes());
    out.extend((messages.len() as i32).to_le_bytes());
    let mut offset = table_end;
    for (id, bytes) in &messages {
        out.extend(id.to_le_bytes());
        out.extend((offset as i32).to_le_bytes());
        offset += bytes.len();
    }
    for bytes in messages.values() {
        out.extend(bytes);
    }
    Ok(out)
}

/// A message id as OpenKH's mods write it: a number, or `0x` and
/// hexadecimal digits.
pub fn message_id(text: &str) -> Option<u16> {
    let text = text.trim();
    text.parse().ok().or_else(|| {
        (text.len() > 2 && text.as_bytes()[1] == b'x')
            .then(|| u16::from_str_radix(&text[2..], 16).ok())
            .flatten()
    })
}

/// The icon names of `{:icon name}` and their numbers.
#[rustfmt::skip]
pub const ICONS: [(u8, &str); 239] = [
    (0, "item-consumable"), (1, "item-tent"), (2, "item-key"), (3, "ability-unequip"),
    (4, "weapon-keyblade"), (5, "weapon-staff"), (6, "weapon-shield"), (7, "armor"),
    (8, "magic"), (9, "material"), (10, "exclamation-mark"), (11, "question-mark"),
    (12, "auto-equip"), (13, "ability-equip"), (14, "weapon-keyblade-equip"),
    (15, "weapon-staff-equip"), (16, "weapon-shield-equip"), (17, "accessory"),
    (18, "magic-nocharge"), (19, "party"), (20, "button-select"), (21, "button-start"),
    (22, "button-dpad"), (23, "tranquil"), (24, "remembrance"), (25, "form"),
    (26, "ai-mode-frequent"), (27, "ai-mode-moderate"), (28, "ai-mode-rare"),
    (29, "ai-settings"), (30, "button-r1"), (31, "button-r2"), (32, "button-l1"),
    (33, "button-l2"), (34, "button-triangle"), (35, "button-cross"), (36, "button-square"),
    (37, "button-circle"), (38, "gem-dark"), (39, "gem-blaze"), (40, "gem-frost"),
    (41, "gem-lightning"), (42, "gem-power"), (43, "gem-lucid"), (44, "gem-dense"),
    (45, "gem-twilight"), (46, "gem-mythril"), (47, "gem-bright"), (48, "gem-energy"),
    (49, "gem-serenity"), (50, "gem-orichalcum"), (51, "rank-s"), (52, "rank-a"),
    (53, "rank-b"), (54, "rank-c"), (55, "gumi-brush"), (56, "gumi-blueprint"),
    (57, "gumi-ship"), (58, "gumi-block"), (59, "gumi-gear"), (60, "xb-analog"),
    (61, "xb-dpad-updown"), (62, "xb-dpad-leftright"), (63, "xb-dpad-up"), (64, "xb-dpad-down"),
    (65, "xb-dpad-left"), (66, "xb-dpad-right"), (67, "ps-triangle"), (68, "ps-cross"),
    (69, "ps-square"), (70, "ps-circle"), (71, "ps-r1"), (72, "ps-r2"), (73, "ps-l1"),
    (74, "ps-l2"), (75, "ps-r3"), (76, "ps-l3"), (77, "ps-analog-right"),
    (78, "ps-analog-left"), (79, "ps-touchpad"), (80, "ps-options"), (81, "ps-dpad"),
    (82, "ps-analog"), (83, "ps-dpad-updown"), (84, "ps-dpad-leftright"), (85, "ps-dpad-up"),
    (86, "ps-dpad-down"), (87, "ps-dpad-left"), (88, "ps-dpad-right"), (89, "gen-1"),
    (90, "gen-2"), (91, "gen-3"), (92, "gen-4"), (93, "gen-r1"), (94, "gen-r2"), (95, "gen-l1"),
    (96, "gen-l2"), (97, "gen-select"), (98, "gen-start"), (99, "xb-left-analog-up"),
    (100, "xb-left-analog-down"), (101, "xb-left-analog-left"), (102, "xb-left-analog-right"),
    (103, "xb-right-analog-up"), (104, "xb-right-analog-down"), (105, "xb-right-analog-left"),
    (106, "xb-right-analog-right"), (107, "ps-left-analog-up"), (108, "ps-left-analog-down"),
    (109, "ps-left-analog-left"), (110, "ps-left-analog-right"), (111, "kb-a"), (112, "kb-b"),
    (113, "kb-c"), (114, "kb-d"), (115, "kb-e"), (116, "kb-f"), (117, "kb-g"), (118, "kb-h"),
    (119, "kb-i"), (120, "kb-j"), (121, "kb-k"), (122, "kb-l"), (123, "kb-m"), (124, "kb-n"),
    (125, "kb-o"), (126, "kb-p"), (127, "kb-q"), (128, "kb-r"), (129, "kb-s"), (130, "kb-t"),
    (131, "kb-u"), (132, "kb-v"), (133, "kb-w"), (134, "kb-x"), (135, "kb-y"), (136, "kb-z"),
    (137, "kb-left-shift"), (138, "kb-right-shift"), (139, "kb-left-ctrl"),
    (140, "kb-right-crtl"), (141, "kb-left-alt"), (142, "kb-right-alt"), (143, "kb-enter"),
    (144, "kb-backspace"), (145, "kb-space"), (146, "kb-esc"), (147, "kb-insert"),
    (148, "kb-delete"), (149, "kb-1"), (150, "kb-2"), (151, "kb-3"), (152, "kb-4"),
    (153, "kb-5"), (154, "kb-6"), (155, "kb-7"), (156, "kb-8"), (157, "kb-9"), (158, "kb-0"),
    (159, "kb-numpad-1"), (160, "kb-numpad-2"), (161, "kb-numpad-3"), (162, "kb-numpad-4"),
    (163, "kb-numpad-5"), (164, "kb-numpad-6"), (165, "kb-numpad-7"), (166, "kb-numpad-8"),
    (167, "kb-numpad-9"), (168, "kb-numpad-0"), (169, "kb-numpad-divide"),
    (170, "kb-numpad-multiply"), (171, "kb-numpad-minus"), (172, "kb-numpad-plus"),
    (173, "kb-numpad-period"), (174, "kb-up"), (175, "kb-down"), (176, "kb-left"),
    (177, "kb-right"), (178, "kb-f1"), (179, "kb-f2"), (180, "kb-f3"), (181, "kb-f4"),
    (182, "kb-f5"), (183, "kb-f6"), (184, "kb-f7"), (185, "kb-f8"), (186, "kb-f9"),
    (187, "kb-f10"), (188, "kb-f11"), (189, "kb-f12"), (190, "mouse-left-click"),
    (191, "mouse-right-click"), (192, "mouse-middle-click"), (193, "mouse-extra-click1"),
    (194, "mouse-extra-click2"), (195, "mouse-up"), (196, "mouse-down"), (197, "mouse-left"),
    (198, "mouse-right"), (199, "mouse-scroll-up"), (200, "mouse-scroll-down"),
    (201, "mouse-neutral"), (202, "ps-right-analog-up"), (203, "ps-right-analog-down"),
    (204, "ps-right-analog-left"), (205, "ps-right-analog-right"), (206, "hash"),
    (218, "dynamic-cross"), (219, "dynamic-circle"), (220, "dynamic-circle-jp"),
    (221, "dynamic-cross-jp"), (222, "dynamic-square"), (223, "dynamic-triangle"),
    (224, "dynamic-l1"), (225, "dynamic-r1"), (226, "dynamic-l2"), (227, "dynamic-r2"),
    (228, "dynamic-l3"), (229, "dynamic-r3"), (230, "dynamic-select"), (231, "dynamic-start"),
    (232, "dynamic-left-analog"), (233, "dynamic-right-analog"), (234, "dynamic-analog"),
    (235, "dynamic-dpad"), (236, "dynamic-dpad-up-down"), (237, "dynamic-dpad-left-right"),
    (238, "dynamic-dpad-up"), (239, "dynamic-dpad-down"), (240, "dynamic-dpad-left"),
    (241, "dynamic-dpad-right"), (242, "dynamic-left-analog-up"),
    (243, "dynamic-left-analog-down"), (244, "dynamic-left-analog-left"),
    (245, "dynamic-left-analog-right"), (246, "dynamic-right-analog-up"),
    (247, "dynamic-right-analog-down"), (248, "dynamic-right-analog-left"),
    (249, "dynamic-right-analog-right"),
];
