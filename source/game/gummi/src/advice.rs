//! The Gummi advice (`gumibattle/advice.bin`) and which page's notice the
//! flight's opening shows (FUN_140233a40).
//!
//! A record is 0x40 bytes from +8 (a count at +4): +0 its id, +4 the kind
//! of its condition, +8 the condition's argument, +0xc its order, +0x10 a
//! message (0 for none), +0x14 the page number the Advice Log shows. An id
//! seen has its bit in the save (DAT_1409ba868, FUN_1402c7e20 /
//! FUN_1402c7e70); several records can share an id.

/// The seen-advice bits (save +0x10fb8, u32 words; DAT_1409ba868).
pub const ADVICE_BITS: usize = 0x10fb8;

/// The opening's Decide is ignored until this many frames have run while
/// a notice was picked (DAT_140623bf8).
pub const NOTICE_HOLD: f32 = 300.;

/// The notice window's sounds: shown (FUN_14023c980 state 2) and closing
/// (state 4).
pub const NOTICE_SOUND: u32 = 0xf3729;
pub const NOTICE_CLOSE_SOUND: u32 = 0xf3730;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Advice {
    pub id: u32,
    pub kind: u32,
    pub arg: u32,
    pub order: u32,
    pub message: u32,
    pub page: i32,
}

pub fn read(bytes: &[u8]) -> Vec<Advice> {
    let u = |a: usize| {
        bytes
            .get(a..a + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let n = u(4).unwrap_or(0) as usize;
    (0..n.min(1024))
        .map_while(|k| {
            let at = 8 + k * 0x40;
            Some(Advice {
                id: u(at)?,
                kind: u(at + 4)?,
                arg: u(at + 8)?,
                order: u(at + 0xc)?,
                message: u(at + 0x10)?,
                page: u(at + 0x14)? as i32,
            })
        })
        .collect()
}

/// Whether advice `id` was seen (FUN_1402c7e20).
pub fn seen(save: &[u8], id: u32) -> bool {
    let at = ADVICE_BITS + (id as usize >> 5) * 4;
    save.get(at..at + 4)
        .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
        .is_some_and(|w| w >> (id & 31) & 1 != 0)
}

/// Marks advice `id` seen (FUN_1402c7e70).
pub fn set_seen(save: &mut [u8], id: u32) {
    let at = ADVICE_BITS + (id as usize >> 5) * 4;
    if let Some(w) = save.get_mut(at..at + 4) {
        let v = u32::from_le_bytes([w[0], w[1], w[2], w[3]]) | 1 << (id & 31);
        w.copy_from_slice(&v.to_le_bytes());
    }
}

/// What FUN_140233a40 asks of the flight: the route (FUN_140151b20), the
/// mission level (FUN_140151ae0) and whether the record is a level-1 one
/// never cleared (FUN_140209980).
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub route: u8,
    pub level: u8,
    pub first: bool,
}

/// FUN_140233a40: of the records whose id is not seen and whose condition
/// holds, the one of the lowest order (the first of equals):
/// - kind 0: no argument, or advice `arg` seen;
/// - kind 1: the route is `arg` and the record is not a first one;
/// - kind 2: the Gummi stock holds item `arg` (DAT_1409ba710);
/// - kind 5: the record is not a first one and the level is `arg`;
/// - [Not built] kinds 3 and 4 ask the chosen ship for block `arg`
///   (FUN_1401fb510 over the ship and its two partners, FUN_1401fb450);
///   the flight has no blueprint, so they never hold.
///
/// Other kinds are never picked here.
pub fn pick<'a>(records: &'a [Advice], save: &[u8], flight: Flight) -> Option<&'a Advice> {
    let stock = |item: u32| {
        save.get(crate::record::ITEM_COUNTS + item as usize)
            .is_some_and(|&n| n != 0)
    };
    let mut best: Option<&Advice> = None;
    for r in records {
        if seen(save, r.id) {
            continue;
        }
        let holds = match r.kind {
            0 => r.arg == 0 || seen(save, r.arg),
            1 => u32::from(flight.route) == r.arg && !flight.first,
            2 => stock(r.arg),
            5 => !flight.first && u32::from(flight.level) == r.arg,
            _ => false,
        };
        if holds && best.is_none_or(|b| r.order < b.order) {
            best = Some(r);
        }
    }
    best
}

/// What the result's start sets for its notices: FUN_140209b50's flags
/// (DAT_140af7210 a first clear opened levels 1 and 2, DAT_140af7211 level
/// 3 opened, DAT_140af7214.. this level's EX opened) and FUN_1402080f0's
/// DAT_140af5734 (the item for every treasure was given).
#[derive(Clone, Copy, Debug, Default)]
pub struct ResultFlags {
    pub first: bool,
    pub third: bool,
    pub ex: bool,
    pub all_treasures: bool,
}

/// gb::MENU_RESULT state 6 (FUN_140238820): the notices to show before the
/// result's columns, in the order of its list (DAT_1405b6280's 6, 7, 8, 10,
/// then 9 and 11 from the stack), each the first record of its kind
/// (FUN_140233c10; kind 11's with `arg` = the level, FUN_140233c90). Kind 9
/// comes once per blueprint the result's start gave (FUN_140205a40's list,
/// DAT_140af0690, counted by +0x1c8), carrying the item for its message.
pub fn result_notices(
    records: &[Advice],
    flags: ResultFlags,
    level: u8,
    blueprints: &[u32],
) -> Vec<(Advice, Option<u32>)> {
    let first_of = |kind: u32| records.iter().find(|r| r.kind == kind).copied();
    let mut out = Vec::new();
    for (kind, on) in [
        (6, flags.first),
        (7, flags.third),
        (8, flags.all_treasures),
        (10, flags.all_treasures),
    ] {
        if on && let Some(r) = first_of(kind) {
            out.push((r, None));
        }
    }
    if let Some(r) = first_of(9) {
        out.extend(blueprints.iter().map(|&item| (r, Some(item))));
    }
    if flags.ex
        && let Some(r) = records
            .iter()
            .find(|r| r.kind == 11 && r.arg == u32::from(level))
    {
        out.push((*r, None));
    }
    out
}

/// FUN_1403ae030 as kind 9's message uses it: the item's name in place of
/// the message's 0x0d [I: the code's other forms not traced].
pub fn with_name(message: &[u8], name: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(message.len() + name.len());
    for &b in message {
        if b == 0x0d {
            out.extend_from_slice(name);
        } else {
            out.push(b);
        }
    }
    out
}

/// State 7 takes Decide once the result has run this long (DAT_140623bd4;
/// the panel's timer, which the banner's wait has already run up).
pub const RESULT_NOTICE_WAIT: u32 = 60;
