//! The levels and bonus levels of everyone but Sora.
//!
//! The party shares Sora's EXP: each gain raises every character record (1 to
//! 13, in the party or not) while the total reaches the next row of that
//! character's own LVUP block, teaches the row's ability and shows a panel
//! for whoever is in this world's party (`FUN_1403ecf30`, `FUN_1403ed7d0`).
//! A bonus level's rows (`FUN_1403edca0`, `FUN_1403edf90`) go to the records
//! they name: maximum HP and MP, item, accessory and armor slots, abilities.
use super::game_save;
use super::level_growth::{self, Panel};
use super::party_room::{self, ReloadSource, Reserve};
use super::room_enemy::EnemyRuntime;
use super::room_load::bar_entry;
use super::room_state::Game;
use super::spell_fx;
use data::battle_tables::{self, Bonus, PlayerLevel};
use player::party_roster::stats_character;
use player::{combat, enemy_prizes};
use save::state::{Persistent, Record};
use visual::level_up::Kind;

/// The characters whose records gain levels (the loop's 1..=13 without Sora).
const RECORDS: std::ops::RangeInclusive<u8> = 2..=13;
/// Mulan and Ping, who share one record (`FUN_1403e60c0`).
const MULAN: u8 = 6;
const PING: u8 = 15;

/// What the game so far has earned the party, from which a record first made
/// now catches up.
#[derive(Clone, Default)]
pub struct Earned {
    pub exp: u32,
    pub bonuses: Vec<u8>,
    pub critical: bool,
}

impl Earned {
    pub fn of(rt: Option<&EnemyRuntime>) -> Earned {
        rt.map_or_else(Earned::default, |rt| Earned {
            exp: rt.exp_total,
            bonuses: rt.bonus_taken.clone(),
            critical: rt.difficulty == combat::Difficulty::Critical,
        })
    }
}

/// What a record grows by: 00battle's `lvup` and `bons`, and the items.
pub struct Tables<'a> {
    lvup: &'a [u8],
    bons: &'a [u8],
    items: &'a [data::item_table::Item],
}

impl<'a> Tables<'a> {
    pub fn of(src: &'a ReloadSource) -> Tables<'a> {
        Tables {
            lvup: bar_entry(&src.battle, b"lvup").unwrap_or(&[]),
            bons: bar_entry(&src.battle, b"bons").unwrap_or(&[]),
            items: &src.items,
        }
    }

    /// The LVUP row of `character` at `level` (`FUN_1403ed2e0`).
    fn row(&self, character: u8, level: u8) -> Option<PlayerLevel> {
        battle_tables::character_level(self.lvup, u32::from(character), level).ok()
    }
}

/// `FUN_1403c3f00`: an ability goes to the record's first free slot, off
/// (`FUN_1403a1330`). Anything else a row names is Sora's to stock.
fn learn(r: &mut Reserve, src: &Tables, item: u16, stock: &mut Vec<u16>) {
    if item == 0 {
        return;
    }
    let ability = (src.items.iter().find(|i| i.id == item))
        .is_none_or(|i| i.kind == data::creations::ABILITY_KIND);
    if !ability {
        stock.push(item);
    } else if let Some(free) = r.save.abilities.iter_mut().find(|s| **s & 0x7fff == 0) {
        *free = item & 0x7fff;
    }
}

/// The levels `exp` brings the record to, each with its row and the one below.
fn raise(
    r: &mut Reserve,
    src: &Tables,
    exp: u32,
    stock: &mut Vec<u16>,
) -> Vec<(u8, PlayerLevel, PlayerLevel)> {
    let character = r.character;
    let of = |level| src.row(character, level);
    let from = r.save.level.max(1);
    let to = enemy_prizes::level_for(exp, from, |l| of(l).map(|r| r.exp));
    let steps: Vec<_> = (from + 1..=to)
        .filter_map(|l| Some((l, of(l - 1)?, of(l)?)))
        .collect();
    r.save.level = to;
    for (_, _, new) in &steps {
        // (The members' records hold growth column 0.)
        learn(r, src, new.abilities[0], stock);
    }
    steps
}

/// One bonus row on the record it names.
fn take_bonus(r: &mut Reserve, src: &Tables, b: &Bonus, critical: bool, stock: &mut Vec<u16>) {
    let (hp, mp) = level_growth::bonus_points(b, critical);
    r.max_hp += i32::from(hp);
    r.hp = (r.hp + i32::from(hp)).min(r.max_hp);
    r.max_mp += i32::from(mp);
    r.mp = (r.mp + i32::from(mp)).min(r.max_mp);
    let more = |slots: &mut u8, n: u8| *slots = slots.saturating_add(n).min(8);
    more(&mut r.save.item_slots, b.item_slots);
    more(&mut r.save.accessory_slots, b.accessory_slots);
    more(&mut r.save.armor_slots, b.armor_slots);
    for id in b.abilities {
        learn(r, src, id, stock);
    }
}

/// A record the game had not made before now (the exe makes them all as a new
/// game starts), or one an earlier version of this program wrote (its members
/// never grew), at what the story so far has earned it.
pub fn catch_up(r: &mut Reserve, src: &Tables, earned: &Earned, fresh: bool) {
    let grown =
        r.save.level > 1 || (src.row(r.character, 1)).is_none_or(|first| earned.exp < first.exp);
    if grown && !fresh {
        return;
    }
    let mut stock = Vec::new();
    for &id in &earned.bonuses {
        for b in battle_tables::bonus_rows(src.bons, id).unwrap_or_default() {
            if stats_character(b.character) == stats_character(r.character) {
                take_bonus(r, src, &b, earned.critical, &mut stock);
            }
        }
    }
    raise(r, src, earned.exp, &mut stock);
}

/// [`catch_up`] for the records a save holds.
pub fn catch_up_save(p: &mut Persistent, src: &Tables, earned: &Earned) {
    for (i, record) in p.records.iter_mut().enumerate().skip(1) {
        if record.max_hp == 0 {
            continue;
        }
        let mut r = game_save::reserve_of(i as u8 + 1, record);
        catch_up(&mut r, src, earned, false);
        *record = Record {
            growth_column: record.growth_column,
            ..game_save::record_of(&r)
        };
    }
}

/// Where a character's record is kept while a room runs.
enum Place {
    Member(usize),
    Replacing(usize),
    Joining,
    Reserve,
    Save,
}

fn place(game: &Game, character: u8) -> Place {
    let is = |r: &Reserve| r.character == character;
    for (i, m) in game.party.iter().enumerate() {
        if m.replacing.as_ref().is_some_and(is) {
            return Place::Replacing(i);
        }
        if m.replacing.is_none() && m.kind.character == character {
            return Place::Member(i);
        }
    }
    if game
        .party_state
        .joining
        .as_ref()
        .is_some_and(|j| is(&j.new))
    {
        Place::Joining
    } else if game.party_state.reserve.as_ref().is_some_and(is) {
        Place::Reserve
    } else {
        Place::Save
    }
}

fn held(game: &Game, at: &Place, character: u8) -> Option<Reserve> {
    match *at {
        Place::Member(i) => Some(party_room::record_of(&game.party[i])),
        Place::Replacing(i) => game.party[i].replacing.clone(),
        Place::Joining => game.party_state.joining.as_ref().map(|j| j.new.clone()),
        Place::Reserve => game.party_state.reserve.clone(),
        Place::Save => {
            let record = Record::read(&game.save.base, game_save::record_index(character));
            (record.max_hp != 0).then(|| game_save::reserve_of(character, &record))
        }
    }
}

fn put(game: &mut Game, at: &Place, r: Reserve) {
    match *at {
        Place::Member(i) => {
            let m = &mut game.party[i];
            m.save = r.save;
            (m.hp, m.max_hp) = (r.hp, r.max_hp);
            m.mp.max = r.max_mp;
            m.mp.cur = r.mp;
        }
        Place::Replacing(i) => game.party[i].replacing = Some(r),
        Place::Joining => {
            if let Some(j) = game.party_state.joining.as_mut() {
                j.new = r;
            }
        }
        Place::Reserve => game.party_state.reserve = Some(r),
        Place::Save => game_save::store_reserve(&r, &mut game.save.base),
    }
}

/// Once per field tick: the party's share of the EXP and the bonus levels
/// Sora took since the last one.
pub fn tick(game: &mut Game) {
    let Some(src) = game.party_state.party_reload.clone() else {
        return;
    };
    let Some(rt) = game.enemy.as_mut() else {
        return;
    };
    let bonuses = std::mem::take(&mut rt.party_bonuses);
    if rt.party_exp == rt.exp_total && bonuses.is_empty() {
        return;
    }
    rt.party_exp = rt.exp_total;
    let (exp, critical) = (rt.exp_total, rt.difficulty == combat::Difficulty::Critical);
    let (tick, tables) = (game.tick, Tables::of(&src));
    let mut stock = Vec::new();
    for record in RECORDS {
        // Ping's gains are Mulan's while Ping is the guest.
        let guest = record == MULAN && !matches!(place(game, PING), Place::Save);
        let character = if guest { PING } else { record };
        let at = place(game, character);
        let Some(mut r) = held(game, &at, character) else {
            continue;
        };
        let mine: Vec<_> = (bonuses.iter())
            .filter(|b| stats_character(b.character) == record)
            .collect();
        for b in &mine {
            take_bonus(&mut r, &tables, b, critical, &mut stock);
        }
        let steps = raise(&mut r, &tables, exp, &mut stock);
        if mine.is_empty() && steps.is_empty() {
            continue;
        }
        game.event(serde_json::json!({"event":"party_level","tick":tick,
            "character":character,"level":r.save.level,"max_hp":r.max_hp,"max_mp":r.max_mp,
            "bonuses":mine.len(),"abilities":r.save.abilities.iter().filter(|&&a| a != 0).count()}));
        put(game, &at, r);
        // FUN_1403e37a0: a level's panel only for the world's own party.
        if matches!(at, Place::Save) {
            continue;
        }
        if let Some(rt) = game.enemy.as_mut() {
            rt.panels
                .extend(steps.iter().map(|(level, old, new)| Panel {
                    kind: Kind::Level,
                    character: level_growth::character_index(character),
                    name: character,
                    level: *level,
                    // (Critical's AP share is Sora's alone, FUN_1403eda00.)
                    lines: level_growth::level_lines(old, new, false, 0),
                }));
        }
        // The level-up effect on the member itself (system element 15).
        if let Place::Member(i) = at
            && !steps.is_empty()
            && !game.party[i].away
            && !game.party[i].stored
        {
            let pax = game.drive.as_ref().and_then(|d| d.src.system_pax.clone());
            game.fx_state.fx_calls.push(spell_fx::Call {
                pax,
                fx: player::magic::Fx::Start {
                    key: party_room::level_fx(i),
                    id: 15,
                    bound: Some(player::magic::Anchor::Party(i + 1)),
                    at: None,
                },
            });
        }
    }
    if !stock.is_empty()
        && let Some(rt) = game.enemy.as_mut()
    {
        rt.learned.extend(stock);
        rt.numbers_dirty = true;
    }
}
