//! [rewrite design: the original has no mods] The field's side of host API
//! 1.17: the room's mission read and started for a code mod, the shops and
//! what a mod adds to or takes from them, the world map's worlds, the menu
//! flags, chests, puzzle pieces and the workshop's stock, EXP and levels
//! given through the game's own level-up code, and the events that tell a
//! mod what the game did (an enemy came, munny, EXP, a door, a summon).
//! `mod_hooks::tick` builds the views and hands the asks over.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use code_mods::frame::{self as f, event};
use save::state;

use super::camp_menu::CampRes;
use super::room_area::AreaRes;
use super::room_state::Game;

/// What the mods ask of the game's progress this tick.
#[derive(Default)]
pub struct ModProgress {
    /// `mission_start`: the mission asked for, and by which mod. Taken by
    /// `boss::mission_tick`.
    pub mission_ask: Option<(usize, String)>,
    /// `mission_stop`: the mods that asked.
    stops: Vec<usize>,
    /// The mod that started the mission the room runs.
    pub mission_by: Option<usize>,
    /// `shop_open`: the shop to open.
    shop_open: Option<i16>,
    /// `shop_stock`: every mod's changes as the last whole tick left them,
    /// in the mods' order: shop, item, added (true) or taken out.
    pub shop_stock: Vec<(i16, u16, bool)>,
    /// The same of the tick being taken.
    shop_next: Vec<(i16, u16, bool)>,
}

impl ModProgress {
    /// The mods' tick begins.
    pub fn begin(&mut self) {
        self.stops.clear();
        self.shop_open = None;
        self.shop_next.clear();
    }

    /// One mod's asks of this tick.
    pub fn take(&mut self, slot: usize, r: &mut f::Requests) {
        if let Some(name) = r.mission.take()
            && self.mission_ask.is_none()
        {
            self.mission_ask = Some((slot, name));
        }
        if std::mem::take(&mut r.mission_stop) {
            self.stops.push(slot);
        }
        if let Some(signal) = r.shop_open.take() {
            self.shop_open.get_or_insert(signal);
        }
        self.shop_next.extend(r.shop_stock.iter().copied());
    }
}

/// The mods' tick is over: a mod's own mission dropped, a shop asked for.
pub fn end(game: &mut Game) {
    let p = &mut game.mod_ui.progress;
    p.shop_stock = std::mem::take(&mut p.shop_next);
    let stop = p.mission_by.is_some_and(|by| p.stops.contains(&by));
    let open = p.shop_open.take();
    if game.mission.is_none() && game.mod_ui.progress.mission_ask.is_none() {
        game.mod_ui.progress.mission_by = None;
    }
    if stop && game.mission.is_some() {
        // As a room change drops the old place's mission (FUN_1403a3460):
        // what its script changed in the room stays.
        game.mission = None;
        game.mod_ui.progress.mission_by = None;
        enemy::world::set_no_gameover(false);
        game.mission_state.mission_cleared = false;
        game.mission_state.mission_failed = false;
        game.battle_rules.battle_won = false;
        let tick = game.tick;
        game.event(serde_json::json!({"event":"mod_mission_stop","tick":tick}));
    }
    if let Some(signal) = open
        && game.menu_asks.shop_wanted.is_none()
    {
        game.menu_asks.shop_wanted = Some(signal);
        let tick = game.tick;
        game.event(serde_json::json!({"event":"mod_shop_open","tick":tick,"signal":signal}));
    }
}

/// The mods have stopped: nothing of theirs is held.
pub fn stopped(game: &mut Game) {
    let by = game.mod_ui.progress.mission_by;
    game.mod_ui.progress = ModProgress {
        mission_by: by,
        ..Default::default()
    };
}

/// `mission_start`'s ask, when the room can take a mission now: none runs
/// and its own (`room_pending`) is not still to come.
pub fn mission_ask(game: &mut Game, room_pending: bool) -> Option<(usize, String)> {
    let ask = game.mod_ui.progress.mission_ask.take()?;
    (game.mission.is_none() && !room_pending).then_some(ask)
}

/// The room's mission as the mods read it (`mission_state`).
pub fn mission(game: &Game, area: Option<&AreaRes>) -> Option<Arc<f::MissionView>> {
    let m = game.mission.as_ref()?;
    let teamwork = super::enemy_script::fighters_teamwork();
    let t = teamwork.lock().ok()?;
    let name = t.mission_name.clone();
    let by_mod = game.mod_ui.progress.mission_by;
    let id = match by_mod {
        Some(_) => 0,
        None => area
            .and_then(|a| {
                let list = &a.current.state.setup.missions;
                list.iter().find(|(_, n)| *n == name).map(|m| m.0)
            })
            .unwrap_or(0),
    };
    let state = if game.mission_state.mission_failed {
        3
    } else if m.end.is_some() || game.mission_state.mission_cleared {
        2
    } else {
        1
    };
    Some(Arc::new(f::MissionView {
        state,
        id,
        name,
        by_mod,
        timer: (t.timer.defined && t.timer.shown).then_some((t.timer.shown_frames, t.timer.down)),
        counts: std::array::from_fn(|k| t.counts[k].defined.then_some(t.counts[k].value)),
        combo: t.combo.defined.then_some(t.combo.value),
        watch: t.watch.defined.then_some(t.watch.value),
        end: m.end.map_or(0, |e| e.0),
    }))
}

/// A mod's changes to one shop's goods (`shop_stock`): an item added goes
/// to the end, when the shop's pages can show its kind.
pub fn shop_changes(
    changes: &[(i16, u16, bool)],
    signal: i16,
    kind: impl Fn(u16) -> Option<u8>,
    items: &mut Vec<u16>,
) {
    for &(shop, item, add) in changes {
        if shop != signal {
            continue;
        }
        if !add {
            items.retain(|&i| i != item);
        } else if !items.contains(&item)
            && kind(item).is_some_and(|k| data::shop_table::category(k) != 0)
        {
            items.push(item);
        }
    }
}

/// The game's shops and what each would sell now (`shop_goods`).
pub fn shops(game: &Game, area: Option<&AreaRes>, camp: Option<&CampRes>) -> Vec<f::Shop> {
    let Some((c, src)) = camp.and_then(|c| Some((c, c.source.shop.as_ref()?))) else {
        return Vec::new();
    };
    let kinds: HashMap<u16, u8> = c
        .source
        .items
        .table
        .iter()
        .map(|r| (r.id, r.kind))
        .collect();
    let kind = |id: u16| kinds.get(&id).copied();
    let set = |flag: i16| area.is_some_and(|a| a.source.progress().test(flag as u32));
    src.table
        .rows
        .iter()
        .filter_map(|row| {
            let mut goods = src.table.goods(row.signal, set, kind)?.items;
            shop_changes(
                &game.mod_ui.progress.shop_stock,
                row.signal,
                kind,
                &mut goods,
            );
            Some(f::Shop {
                signal: row.signal,
                goods,
            })
        })
        .collect()
}

/// The workshop's materials: every kind-0x10 item in the item table's
/// order (FUN_1402ab390).
fn materials(game: &Game) -> Vec<u16> {
    game.save
        .items
        .iter()
        .filter(|i| i.kind == 0x10)
        .take(player::synthesis::MATERIALS)
        .map(|i| i.id)
        .collect()
}

/// The progress the `save` group reads from 1.17 on.
pub fn view(game: &Game, area: &AreaRes, camp: Option<&CampRes>) -> f::ProgressView {
    let p = area.source.progress();
    let base = &game.save.base;
    let materials = materials(game);
    let synthesis = (!materials.is_empty()).then(|| {
        let s = player::synthesis::Save::read(|at| base.u8_at(at));
        f::Synthesis {
            level: s.level,
            exp: s.exp,
            known: s.known.count_ones(),
            made: s.made.count_ones(),
            store: materials
                .iter()
                .zip(s.store)
                .map(|(&id, n)| (id, n.min(u32::from(u16::MAX)) as u16))
                .collect(),
        }
    });
    f::ProgressView {
        worlds: p.world.records.iter().map(|r| r.state).collect(),
        menu_flags: p.world.menu_flags.to_vec(),
        chests: (0..state::CHEST_BYTES)
            .map(|k| base.u8_at(state::CHESTS + k))
            .collect(),
        pieces: camp.map_or_else(BTreeSet::new, |c| c.puzzles.owned.clone()),
        puzzles: if camp.is_some() {
            state::PUZZLE_COUNT as u8
        } else {
            0
        },
        synthesis,
    }
}

/// One of 1.17's changes to the game's progress. True when Sora's
/// abilities changed with it.
pub fn apply(
    game: &mut Game,
    mut camp: Option<&mut CampRes>,
    area: Option<&mut AreaRes>,
    op: f::SaveOp,
) -> bool {
    match op {
        f::SaveOp::World(world, to) => {
            if let Some(r) = area.and_then(|a| {
                a.source
                    .progress_mut()
                    .world
                    .records
                    .get_mut(usize::from(world))
            }) {
                // (FUN_1403f1e30's own setter counts a 3 on; a mod's state
                // is written as it is.)
                r.state = to;
                if to == 2 {
                    r.flags &= !1;
                }
            }
        }
        f::SaveOp::MenuFlag(flag, on) => {
            if let Some(a) = area {
                let p = a.source.progress_mut();
                if on {
                    p.set_menu_flag(flag);
                } else {
                    p.clear_menu_flag(flag);
                }
            }
        }
        f::SaveOp::Chest(bit, on) => {
            let at = state::CHESTS + usize::from(bit) / 8;
            let (b, mask) = (game.save.base.u8_at(at), 1 << (bit % 8));
            game.save
                .base
                .set_u8(at, if on { b | mask } else { b & !mask });
            if let Some(c) = camp.as_mut() {
                c.journal_save.opened_bits.retain(|&o| o != bit);
                if on {
                    c.journal_save.opened_bits.push(bit);
                }
            }
        }
        f::SaveOp::Piece(puzzle, piece, on) => {
            if let Some(c) = camp.as_mut() {
                if on {
                    c.puzzles.owned.insert((puzzle, piece));
                } else {
                    c.puzzles.owned.remove(&(puzzle, piece));
                }
            }
        }
        f::SaveOp::SynthesisStock(item, count) => {
            if let Some(k) = materials(game).iter().position(|&m| m == item) {
                let mut s = player::synthesis::Save::read(|at| game.save.base.u8_at(at));
                s.store[k] = u32::from(count).min(player::synthesis::STORE_CAP);
                s.write(|at, v| game.save.base.set_u8(at, v));
                if let Some(c) = camp.as_mut() {
                    c.journal_save.synthesis =
                        super::game_save::JournalSave::synthesis(&game.save.base);
                }
            }
        }
        f::SaveOp::Exp(exp) => {
            let tick = game.tick;
            let Game {
                enemy, sora, log, ..
            } = game;
            if let Some(rt) = enemy.as_mut() {
                super::prize_room::grant_exp(rt, &mut sora.vitals, exp, log, tick);
            }
        }
        f::SaveOp::FormLevel(form, level) => return form_level(game, camp, form, level),
        f::SaveOp::SummonLevel(level) => return summon_level(game, camp, level),
        _ => {}
    }
    false
}

/// `form_level_set`: the form gains the EXP each level still needs, by the
/// game's own level-up (FUN_1403e8380: its growth step, its ability for
/// Sora, the panel and the effect), until it stands at `level` or at the
/// game's cap.
fn form_level(game: &mut Game, camp: Option<&mut CampRes>, form: u8, level: u8) -> bool {
    let mut raised = false;
    for _ in 0..8 {
        let Some(d) = game.drive.as_ref() else { break };
        let Some(r) = d.forms.record(form) else { break };
        if r.level >= level {
            break;
        }
        let Some(row) = player::forms::level_row(&d.src.fmlv, form << 4 | r.level) else {
            break;
        };
        let (was, need) = (r.level, (row.exp as i32 - r.exp).max(1));
        super::drive_room::form_exp(game, form, need, None);
        let now = game
            .drive
            .as_ref()
            .and_then(|d| d.forms.record(form))
            .map_or(was, |r| r.level);
        if now == was {
            break;
        }
        raised = true;
    }
    if raised && let Some(c) = camp {
        c.ability_slots.clone_from(&game.sora_record.ability_slots);
    }
    // (`form_exp` has rebuilt his abilities.)
    false
}

/// `summon_level_set`: the summons gain the EXP each level still needs
/// (FUN_14040d530), as the bars a summon uses up give it: the level's
/// ability goes to Sora, its panel is queued and the level-up effect
/// plays, up to the game's cap for the charms owned.
fn summon_level(game: &mut Game, camp: Option<&mut CampRes>, level: u8) -> bool {
    use super::status_forms::{SUMMON_EXP, SUMMON_ITEMS, SUMMON_LEVEL, summon_cap};
    let Some(src) = game.drive.as_ref().map(|d| Arc::clone(&d.src)) else {
        return false;
    };
    let owned = SUMMON_ITEMS.map(|i| {
        game.items
            .as_ref()
            .is_some_and(|it| it.stock.get(&i).is_some_and(|&n| n > 0))
    });
    let mut gave = false;
    let mut levels = Vec::new();
    for _ in 0..8 {
        let now = game.save.base.u8_at(SUMMON_LEVEL).max(1);
        if now >= level {
            break;
        }
        let exp = game.save.base.u32_at(SUMMON_EXP) as i32;
        let Some(row) = player::forms::level_row(&src.fmlv, now) else {
            break;
        };
        let need = (row.exp as i32 - exp).max(1);
        let (new_level, new_exp, ups) =
            player::forms::summon_exp(now, exp, need, &src.fmlv, summon_cap(&owned), false);
        if new_level == now {
            break;
        }
        game.save.base.set_u8(SUMMON_LEVEL, new_level);
        game.save.base.set_u32(SUMMON_EXP, new_exp.max(0) as u32);
        for &(reached, ability) in &ups {
            levels.push(reached);
            if let Some(a) = ability
                && let Some(s) = game.sora_record.ability_slots.iter_mut().find(|s| **s == 0)
            {
                *s = a;
                gave = true;
            }
        }
    }
    if levels.is_empty() {
        return false;
    }
    let tick = game.tick;
    game.event(serde_json::json!({"event":"mod_summon_level","tick":tick,"levels":levels}));
    if let Some(d) = game.drive.as_mut() {
        d.summon_ups.extend(&levels);
        // FUN_1403ed390: system effect 16 on Sora.
        if let Some(p) = d.src.system_pax.clone() {
            d.fx_requests.push(super::drive_fx::FxRequest {
                pax: p,
                id: 16,
                owner: 0xff,
            });
        }
    }
    if gave && let Some(c) = camp {
        c.ability_slots.clone_from(&game.sora_record.ability_slots);
    }
    gave
}

/// What the last tick saw, for the events of 1.17 a change makes.
#[derive(Default)]
pub struct Seen {
    known: bool,
    munny: Option<u32>,
    exp: Option<u32>,
    down: HashMap<u8, bool>,
    door: bool,
    summon: Option<u16>,
    limit: Option<u16>,
    abilities: BTreeSet<u16>,
    /// The mission: running, ended, failed.
    mission: (bool, bool, bool),
}

/// The events of 1.17 that a change since the last tick makes.
pub fn changes(
    seen: &mut Seen,
    game: &Game,
    area: Option<&AreaRes>,
    party: Option<&f::PartyView>,
    mission: Option<&f::MissionView>,
    events: &mut Vec<f::Event>,
) {
    let mut tell = |kind: u32, a: i32, b: i32, c: i32| {
        events.push(f::Event {
            kind,
            a,
            b,
            c,
            ..Default::default()
        });
    };
    if crate::mods::code::take_progress_loaded() {
        // A save was loaded: its munny, EXP and abilities are where the
        // events start from, not a change.
        seen.known = false;
        seen.munny = None;
        seen.exp = None;
    }
    let known = std::mem::replace(&mut seen.known, true);
    // Munny and EXP.
    let rt = game.enemy.as_ref();
    let munny = rt.map(|rt| rt.munny);
    if let (Some(before), Some(now)) = (seen.munny, munny)
        && before != now
    {
        tell(
            event::MUNNY_CHANGED,
            now as i32 - before as i32,
            now as i32,
            0,
        );
    }
    seen.munny = munny;
    let exp = rt.map(|rt| rt.exp_total);
    if let (Some(before), Some(now)) = (seen.exp, exp)
        && now > before
    {
        tell(event::EXP_GAINED, (now - before) as i32, now as i32, 0);
    }
    seen.exp = exp;
    // The party members down and up again.
    if let Some(p) = party {
        for m in &p.members {
            let down = m.flags & f::party_flag::DOWN != 0;
            if seen.down.insert(m.character, down).unwrap_or(false) != down {
                tell(event::PARTY_KO, i32::from(m.character), i32::from(down), 0);
            }
        }
    }
    // The room is being left.
    let door = area.and_then(|a| a.transition.as_ref().map(|t| t.target));
    if let Some((world, place, entrance)) = door
        && !seen.door
    {
        tell(
            event::DOOR,
            i32::from(world),
            i32::from(place),
            i32::from(entrance),
        );
    }
    seen.door = door.is_some();
    // A summon and a party limit.
    let summon = game.summon.as_ref().map(|s| s.command);
    if summon != seen.summon {
        if let Some(c) = seen.summon {
            tell(event::SUMMON, 0, i32::from(c), 0);
        }
        if let Some(c) = summon {
            tell(event::SUMMON, 1, i32::from(c), 0);
        }
        seen.summon = summon;
    }
    let limit = game.limits.party_limit.as_ref().map(|r| r.command);
    if limit != seen.limit {
        if let Some(c) = seen.limit {
            tell(event::LIMIT, 0, i32::from(c), 0);
        }
        if let Some(c) = limit {
            tell(event::LIMIT, 1, i32::from(c), 0);
        }
        seen.limit = limit;
    }
    // An ability Sora's slots did not hold.
    let abilities: BTreeSet<u16> = game
        .sora_record
        .ability_slots
        .iter()
        .map(|s| s & 0x7fff)
        .filter(|&s| s != 0)
        .collect();
    if known {
        for &a in abilities.difference(&seen.abilities) {
            tell(event::ABILITY_LEARNED, i32::from(a), 0, 0);
        }
    }
    seen.abilities = abilities;
    // The mission.
    let now = (
        mission.is_some(),
        mission.is_some_and(|m| m.state == 2),
        mission.is_some_and(|m| m.state == 3),
    );
    let id = mission.map_or(0, |m| m.id as i32);
    if now.0 && !seen.mission.0 {
        tell(event::MISSION, 0, id, 0);
    }
    if now.1 && !seen.mission.1 {
        tell(event::MISSION, 1, id, mission.map_or(0, |m| m.end));
    }
    if now.2 && !seen.mission.2 {
        tell(event::MISSION, 2, id, 0);
    }
    seen.mission = now;
}
