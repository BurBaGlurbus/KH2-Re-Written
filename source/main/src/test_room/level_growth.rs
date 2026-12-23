//! Sora's level-up panels and bonus levels. `FUN_1403ecf30` raises each
//! level the EXP reaches and `FUN_1403ed7d0` builds the panel's lines (the
//! stats the new row raised, then the growth ability it teaches); a bonus
//! level (`FUN_1403edca0` → `FUN_1403edf90`, rows of 00battle `bons`) adds
//! Maximum HP, MP, Drive bars, slots and abilities and shows its own panel.
//! The panels are `dk::LEVELUP_INFO` queue A (`visual::level_up`).
use super::fighter::Fighter;
use super::room_enemy::EnemyRuntime;
use super::room_state::Game;
use super::{drive_room, prize_room};
use data::battle_tables::{self, PlayerLevel};
use player::combat;
use visual::level_up::{Entry, Kind};

/// sys.bar messages: "Strength Increased!", "Magic Increased!", "Defense
/// Increased!", "Maximum AP Increased!".
pub const STAT_MESSAGES: [u32; 4] = [0x8ade, 0x8adf, 0x8ae0, 0x8ae1];
/// "Maximum HP Increased!", "Maximum MP Increased!", "Drive Gauge Powered
/// Up!", "Gained Item Slot!", "Gained Accessory Slot!", "Gained Armor
/// Slot!".
pub const BONUS_MESSAGES: [u32; 6] = [0x8ae2, 0x8ae3, 0x8ae4, 0x8ae5, 0x8ae6, 0x8ae7];
/// The panel titles by character id (`FUN_1403e6090`'s table at 0x1405c8f60;
/// Sora's is the form panels' `sora_title`).
pub const NAMES: [(u8, u32); 12] = [
    (2, 0x8520),
    (3, 0x8521),
    (5, 0x8523),
    (6, 0x8525),
    (7, 0x8526),
    (8, 0x8527),
    (9, 0x8528),
    (10, 0x8529),
    (11, 0x852a),
    (12, 0x852b),
    (13, 0x852c),
    (15, 0x8524),
];
/// The unattended `--growth-tour`: EXP to level 7 at tick 100 (six panels,
/// four in the first batch), the bonus levels 3 and 51 at tick 420.
pub const CAPTURES: [u64; 9] = [90, 130, 200, 300, 380, 440, 480, 560, 640];
pub const END: u64 = 700;

/// The Drive gauge stops at nine bars (`FUN_1403edf90`).
const MAX_DRIVE: u8 = 9;

/// A line of a panel before its text is looked up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Stat(usize),
    Bonus(usize),
    Ability(u16),
}

/// One panel waiting for the HUD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub kind: Kind,
    /// 0 Sora, 1 Donald, 2 Goofy, 3 others (the group table's index).
    pub character: u8,
    /// The character's id, for its name.
    pub name: u8,
    /// The level, or the number of bonus levels taken for a bonus.
    pub level: u8,
    pub lines: Vec<Line>,
}

/// What the panels print: the stat and bonus messages and the `bons` table.
#[derive(Default)]
pub struct Texts {
    pub stat: [Vec<u8>; 4],
    pub bonus: [Vec<u8>; 6],
    /// The party members' names ([`NAMES`]).
    pub names: [Vec<u8>; 12],
    pub bons: Vec<u8>,
}

/// `FUN_1403ed7d0`'s lines for the step from row `old` to `new`: the raised
/// stats in order, then the growth ability of the chosen path. On Critical
/// Sora's AP counts one and a half times (`FUN_1403eda00`).
pub fn level_lines(old: &PlayerLevel, new: &PlayerLevel, critical: bool, path: usize) -> Vec<Line> {
    let ap = |v: u8| {
        if critical {
            (v as i32 * 3) >> 1
        } else {
            v as i32
        }
    };
    let mut lines = Vec::new();
    for (i, (a, b)) in [
        (old.strength as i32, new.strength as i32),
        (old.magic as i32, new.magic as i32),
        (old.defense as i32, new.defense as i32),
        (ap(old.ap), ap(new.ap)),
    ]
    .into_iter()
    .enumerate()
    {
        if b - a > 0 {
            lines.push(Line::Stat(i));
        }
    }
    if let Some(&ability) = new.abilities.get(path)
        && ability != 0
    {
        lines.push(Line::Ability(ability));
    }
    lines
}

/// The panels' entries with their text: the first two lines show
/// (`FUN_1403eda60` passes `list[0]` and `list[1]`).
pub fn entries(src: &drive_room::FormSources, panels: &[Panel]) -> Vec<Entry> {
    let text = |line: &Line| -> Option<Vec<u8>> {
        match *line {
            Line::Stat(i) => Some(src.growth.stat[i].clone()),
            Line::Bonus(i) => Some(src.growth.bonus[i].clone()),
            // `{icon}<name>!` (msg 0xae8); the icon glyph is not drawn [I].
            Line::Ability(item) => src.item_names.get(&item).map(|n| {
                let mut v = n.clone();
                v.push(0x48);
                v
            }),
        }
    };
    panels
        .iter()
        .filter_map(|p| {
            let mut lines = p.lines.iter().filter_map(text);
            let line1 = lines.next()?;
            Some(Entry {
                kind: p.kind,
                form: p.character,
                level: p.level,
                title: match p.character {
                    0 => src.sora_title.clone(),
                    _ => (NAMES.iter().position(|n| n.0 == p.name))
                        .map_or_else(Vec::new, |i| src.growth.names[i].clone()),
                },
                line1,
                line2: lines.next(),
            })
        })
        .collect()
}

/// The character index of a `bons` row's character id.
pub fn character_index(id: u8) -> u8 {
    match id {
        1..=3 => id - 1,
        _ => 3,
    }
}

/// The HP and MP a bonus row gives: Sora's, Donald's, Goofy's and Roxas's
/// halve on Critical (`FUN_1403edf90`).
pub fn bonus_points(row: &battle_tables::Bonus, critical: bool) -> (u8, u8) {
    if critical && matches!(row.character, 1..=3 | 14) {
        (row.hp >> 1, row.mp >> 1)
    } else {
        (row.hp, row.mp)
    }
}

/// `FUN_1403edca0`: takes bonus `id` once. Sora's row raises his maximum
/// HP / MP (healing the same amount), the Drive gauge (to nine bars) and
/// teaches its abilities; the others' rows go to their records
/// (`party_growth`). Every row shows a bonus panel. Returns whether the
/// bonus was new.
pub fn apply_bonus(
    rt: &mut EnemyRuntime,
    sora: &mut Fighter,
    bons: &[u8],
    id: u8,
) -> Result<bool, std::io::Error> {
    if rt.bonus_taken.contains(&id) {
        return Ok(false);
    }
    let rows = battle_tables::bonus_rows(bons, id)?;
    rt.bonus_taken.push(id);
    // The camp hands `learned` over (abilities to their slots, the magic
    // elements to the stock) at once, not at the next level-up.
    rt.numbers_dirty = true;
    let count = rt.bonus_taken.len() as u8;
    let critical = rt.difficulty == combat::Difficulty::Critical;
    let Fighter { player, vitals, .. } = sora;
    for row in rows {
        let (hp, mp) = bonus_points(&row, critical);
        if row.character == 1 {
            vitals.target.max_hp += hp as i32;
            vitals.hp = (vitals.hp + hp as i32).min(vitals.target.max_hp);
            player.mp.max += mp as i32;
            player.mp.cur = (player.mp.cur + mp as i32).min(player.mp.max);
            player.drive.max = (player.drive.max + row.drive).min(MAX_DRIVE);
            rt.learned
                .extend(row.abilities.iter().copied().filter(|&a| a != 0));
        } else {
            rt.party_bonuses.push(row);
        }
        let mut lines = Vec::new();
        for (i, v) in [
            hp,
            mp,
            row.drive,
            row.item_slots,
            row.accessory_slots,
            row.armor_slots,
        ]
        .into_iter()
        .enumerate()
        {
            if v != 0 {
                lines.push(Line::Bonus(i));
            }
        }
        lines.extend(
            row.abilities
                .iter()
                .filter(|&&a| a != 0)
                .map(|&a| Line::Ability(a)),
        );
        rt.panels.push(Panel {
            kind: Kind::Bonus,
            character: character_index(row.character),
            name: row.character,
            level: count,
            lines,
        });
    }
    Ok(true)
}

/// Sora's Drive maximum once every bonus level of the `bons` table is taken:
/// a new game's record has no bars (plrp key 0) and only the Drive rows of
/// the bonus levels raise it, each capped at nine (`FUN_1403edf90`).
pub fn story_drive_max(bons: &[u8]) -> u8 {
    let Some(count) = bons
        .get(4..8)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    else {
        return 0;
    };
    (0..count)
        .filter_map(|k| bons.get(8 + k * 0x10..8 + k * 0x10 + 0x10))
        .filter(|rec| rec[1] == 1)
        .fold(0u8, |max, rec| max.saturating_add(rec[4]).min(MAX_DRIVE))
}

/// The tour's scripted gains.
pub fn tour(game: &mut Game) {
    let tick = game.tick;
    let Game {
        enemy,
        sora,
        drive,
        log,
        ..
    } = game;
    let Some(rt) = enemy.as_mut() else { return };
    if tick == 100 {
        let exp = rt.sora_levels.get(6).map_or(0, |r| r.exp);
        prize_room::grant_exp(rt, &mut sora.vitals, exp, log, tick);
    }
    if tick == 420
        && let Some(d) = drive.as_ref()
    {
        let bons = d.src.growth.bons.clone();
        for id in [3, 51] {
            let taken = apply_bonus(rt, sora, &bons, id).unwrap_or(false);
            let Fighter { player, vitals, .. } = &*sora;
            prize_room::log_event(
                log,
                serde_json::json!({"event":"bonus_level","tick":tick,"id":id,
                "name":data::openkh_names::bonus_event(id),"taken":taken,
                "max_hp":vitals.target.max_hp,"hp":vitals.hp,"max_mp":player.mp.max,
                "mp":player.mp.cur,"drive_max":player.drive.max,"learned":rt.learned}),
            );
        }
    }
}
