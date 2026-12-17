//! The party change in the field (YS::CHANGEIN), recovered from the
//! executable: a member leaves and the world's reserve takes its place.
//!
//! Two things start it (FUN_1403e8f80):
//! * a Party-list entry (execute 73, FUN_140405440): Sora plays motion 0x89
//!   with no blend and an emptied queue, calls the reserve by name
//!   (FUN_1403d7ec0 -> FUN_1403cdaa0, the line `voice_partner::sound` names,
//!   asked at priority 0) and the entry's member leaves;
//! * a KO of a member whose own ability block holds ability 130 (Auto
//!   Change; FUN_1403c33d0 and FUN_1403c2a70, before the dead bit is set).
//!
//! Both need FUN_1403e8f30 (no limit running, a reserve in slot 3 of the
//! world's row, the change flags of DAT_142a10504 clear, which a summon sets
//! as well) and, for the member, FUN_1403c3950 with FUN_1403e37f0: in the
//! field, not in a limit's motion (+0x18c bit 14), held by nothing, and not
//! locked in the row (slot 0, bit 7, or taken by a form or summon). The
//! Party list greys an entry that fails (FUN_1403f3000 with FUN_1403c38f0,
//! which also asks that the member is up).
//!
//! The task (FUN_1403e9020 -> FUN_1403e90e0 mode 0) marks the leaver
//! (+0x9b8 bit 4) and fades it from 1 to 0 in 8 ticks (FUN_1403b7810 with
//! DAT_140623bac), waits until it has left the object list (FUN_1403bfb70),
//! loads the reserve and places it (FUN_1403c2fc0: `finish_replace`); then
//! FUN_1403e9090 moves the leaver into the row's slot 3 (FUN_1403e33f0) and
//! clears the flag. The fade is drawn on the leaver's body and weapon
//! (`party_room::present`); FUN_1403e90e0 has no fade for the newcomer, who
//! stands there at once. [I] The leaver keeps its HP in the reserve's record
//! (0 after a KO); what the executable writes there was not traced.
use super::party_room::{self, Reserve};
use super::{AreaRes, Game, game_save, voice_slot};
use bevy::prelude::*;
use player::party_members::Follower;

/// Sora's motion as he calls the reserve (FUN_140405440, blend 0).
pub const CALL_MOTION: u16 = 0x89;
/// FUN_1403b7810's fade length (DAT_140623bac).
const FADE: f32 = 8.;
/// The row's empty byte.
const NO_MEMBER: u8 = 0x12;

/// A change running: the leaving member (its index in `Game::party`), its
/// fade, and whether the reserve is loading in its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChangeIn {
    pub member: usize,
    pub alpha: f32,
    pub loading: bool,
    /// A KO started it (ability 130) rather than the Party list.
    pub ko: bool,
    /// A code mod sent the member out (`party_out`): at the fade's end it
    /// leaves the field and no one comes in (`send_out`).
    pub out: bool,
}

impl ChangeIn {
    fn new(member: usize, ko: bool) -> Self {
        ChangeIn {
            member,
            alpha: 1.,
            loading: false,
            ko,
            out: false,
        }
    }

    /// The fade has ended: the leaver is out of the field.
    pub fn gone(&self) -> bool {
        self.loading || self.alpha <= 0.
    }
}

/// A limit runs (FUN_1403d8ad0: the limit object, DAT_142a24cc0).
pub fn limit_running(game: &Game) -> bool {
    game.limits.party_limit.is_some() || game.drive.as_ref().is_some_and(|d| d.limit_running)
}

/// FUN_1403e8f30: no limit running, a reserve in the world's row, and no
/// change or summon holding the flags.
pub fn can_start(game: &Game, world: u8) -> bool {
    let row = game_save::world_party(&game.save.party_table, world);
    let reserve = game_save::party_type(row[3]) != NO_MEMBER
        && game
            .party_state
            .reserve
            .as_ref()
            .is_some_and(|r| r.object != 0);
    !limit_running(game) && reserve && game.party_state.change_in.is_none() && game.summon.is_none()
}

/// FUN_1403c3950 with FUN_1403e37f0 for member `i`: in the field, out of a
/// limit's motion, not being rebuilt, and not locked in the world's row. A
/// member the row does not hold is not locked (FUN_1403e3830 gives -1).
pub fn member_free(game: &Game, i: usize, world: u8) -> bool {
    let Some(m) = game.party.get(i) else {
        return false;
    };
    if m.stored || m.away || m.limit.is_some() || m.replacing.is_some() || m.reload.is_some() {
        return false;
    }
    let row = game_save::world_party(&game.save.party_table, world);
    let absent: Vec<u8> = game
        .party
        .iter()
        .filter(|m| m.stored)
        .map(|m| game_save::character_type(m.kind.character))
        .collect();
    let t = game_save::character_type(m.kind.character);
    (0..4)
        .find(|&k| game_save::party_type(row[k]) == t)
        .is_none_or(|k| !game_save::party_locked(&row, k, &absent))
}

/// FUN_1403c38f0, the Party list's test: [`member_free`] and up.
pub fn member_ready(game: &Game, i: usize, world: u8) -> bool {
    member_free(game, i, world) && game.party.get(i).is_some_and(|m| m.hp > 0)
}

/// FUN_1403e8f80: the change task starts for member `i`.
fn start(game: &mut Game, i: usize, ko: bool, tick: u64) {
    game.party_state.change_in = Some(ChangeIn::new(i, ko));
    let character = game.party.get(i).map(|m| m.kind.character);
    let reserve = game.party_state.reserve.as_ref().map(|r| r.character);
    game.event(serde_json::json!({"event":"party_change_start","tick":tick,
        "member":character,"reserve":reserve,"ko":ko}));
}

/// FUN_140405440's execute 73: Sora's call, then the change.
fn call(game: &mut Game, i: usize, tick: u64) {
    game.sora.player.play_motion(CALL_MOTION, 0., &game.clips);
    game.sora.player.queue_motion(0, 0.);
    if let Some(r) = game.party_state.reserve.as_ref().map(|r| r.character) {
        sora_calls(game, r);
    }
    start(game, i, false, tick);
}

/// FUN_1403d7ec0: Sora (character 1) says `character`'s name: the sound
/// FUN_1403cdaa0 picks (`voice_partner::sound`) asked of his voice player
/// at priority 0 (FUN_1403dad90).
pub fn sora_calls(game: &mut Game, character: u8) {
    let Some(v) = game.voices.as_ref() else {
        return;
    };
    if let Some(index) = super::voice_partner::sound(1, character, v.story) {
        let line = v.line(index);
        voice_slot::request(game, super::motion_sound::Owner::Sora, line, 0);
    }
}

/// FUN_1403e33f0 for a leaver of type `t`: the slot holding it trades with
/// slot 3 (their lock bits dropped); none holding it, slot 3 takes it.
pub fn row_out(row: &mut [u8; 4], t: u8) {
    match (1..3).find(|&k| game_save::party_type(row[k]) == t) {
        Some(k) => game_save::to_reserve(row, k),
        None => row[3] = t,
    }
}

/// The fade's end: the reserve's record and the leaver's swap places and
/// the reserve loads in the leaver's slot (as the camp's swap does,
/// FUN_14036b400), the leaver out of the field meanwhile. The row moves
/// the leaver to slot 3 now, as the camp's swap writes it first: the
/// room's reserve follows the row every tick (`keep_reserve`). [I] The
/// executable writes it after the load (FUN_1403e9090).
fn swap(game: &mut Game, i: usize, object: u16, world: u8) -> bool {
    let Some(new) = game.party_state.reserve.take() else {
        return false;
    };
    let m = &game.party[i];
    let old = Reserve {
        character: m.kind.character,
        object,
        save: m.save,
        hp: m.hp,
        max_hp: m.max_hp,
        mp: m.mp.cur,
        max_mp: m.mp.max,
    };
    party_room::start_replace(game, i, new.clone());
    if game.party[i].replacing.is_none() {
        // Nothing to load it from: the change is dropped.
        game.party_state.reserve = Some(new);
        return false;
    }
    let mut row = game_save::world_party(&game.save.party_table, world);
    row_out(&mut row, game_save::character_type(old.character));
    if let Some(to) = game.save.party_table.get_mut(world as usize) {
        *to = row;
    }
    game.party_state.reserve = Some(old);
    let m = &mut game.party[i];
    // The newcomer is a new object: no KO, act or effect carries over.
    let (position, yaw, slot) = (m.follower.position, m.follower.yaw, m.follower.slot);
    let personality = m.follower.personality;
    m.follower = Follower::spawn(position, yaw, slot).with_personality(personality);
    m.cast = None;
    m.ko_fx = false;
    m.auto_change = false;
    m.stored = true;
    m.away = true;
    true
}

/// One frame of YS::CHANGEIN: the Party list's request, a KO's Auto Change,
/// the fade, the load and the row.
pub fn tick(mut game: ResMut<Game>, area: Option<Res<AreaRes>>) {
    let game = &mut *game;
    let tick = game.tick.saturating_sub(1);
    let world = area.as_deref().map_or(0, |a| a.current.world);
    if super::party_change_tour::on() {
        super::party_change_tour::step(game, world, tick);
    }
    if super::guest_limit_tour::on() {
        super::guest_limit_tour::step(game, world, tick);
    }
    // A code mod managing the party (`party_manage`) gets the Party list's
    // choice and the Auto Change as events and decides.
    let managed = crate::mods::code::party_managed();
    if let Some(character) = game.party_state.party_change_request.take() {
        let i = game
            .party
            .iter()
            .position(|m| m.kind.character == character);
        match i {
            Some(_) if managed => {
                game.party_state.mod_events.push((
                    code_mods::frame::event::PARTY_COMMAND,
                    i32::from(character),
                    0,
                ));
                game.event(serde_json::json!({"event":"party_change_mod","tick":tick,
                    "member":character}));
            }
            Some(i) if can_start(game, world) && member_ready(game, i, world) => {
                call(game, i, tick);
            }
            _ => game.event(serde_json::json!({"event":"party_change_refused",
                "tick":tick,"member":character})),
        }
    }
    // FUN_1403c33d0: the KO asked this tick; the member's own test runs
    // as it was before the dead bit.
    for i in 0..game.party.len() {
        if !std::mem::take(&mut game.party[i].auto_change) {
            continue;
        }
        if managed {
            let character = game.party[i].kind.character;
            game.party_state.mod_events.push((
                code_mods::frame::event::PARTY_AUTO_CHANGE,
                i32::from(character),
                0,
            ));
        } else if can_start(game, world) && member_free(game, i, world) {
            start(game, i, true, tick);
        }
    }
    let Some(mut c) = game.party_state.change_in.take() else {
        return;
    };
    if c.member >= game.party.len() {
        return;
    }
    if !c.loading {
        c.alpha -= 1. / FADE;
        if c.alpha <= 0. && c.out {
            gone(game, c.member, tick);
            return;
        }
        if c.alpha <= 0. {
            c.alpha = 0.;
            let leaver = game.party[c.member].kind.character;
            let object = area
                .as_deref()
                .and_then(|a| {
                    a.current
                        .members
                        .objects
                        .get(game_save::character_type(leaver) as usize)
                        .copied()
                })
                .unwrap_or(0);
            if !swap(game, c.member, object, world) {
                game.event(serde_json::json!({"event":"party_change_refused",
                    "tick":tick,"member":leaver,"stage":"load"}));
                return;
            }
            c.loading = true;
        }
        game.party_state.change_in = Some(c);
        return;
    }
    let m = &game.party[c.member];
    if m.replacing.is_some() || m.reload.is_some() {
        game.party_state.change_in = Some(c);
        return;
    }
    // FUN_1403e9090: the newcomer stands in the field and the flag clears.
    let newcomer = m.kind.character;
    let m = &mut game.party[c.member];
    m.stored = false;
    m.away = false;
    let row = game_save::world_party(&game.save.party_table, world);
    let left = game.party_state.reserve.as_ref().map(|r| r.character);
    game.event(serde_json::json!({"event":"party_change_end","tick":tick,
        "member":newcomer,"left":left,"row":row,"ko":c.ko}));
}

/// A code mod's `party_out`: member `i` fades out of the field as a
/// party change's leaver does; no one comes in. [rewrite design]
pub fn send_out(game: &mut Game, i: usize, tick: u64) {
    start(game, i, false, tick);
    if let Some(c) = game.party_state.change_in.as_mut() {
        c.out = true;
    }
}

/// `send_out`'s fade has ended: the member is out of the field.
fn gone(game: &mut Game, i: usize, tick: u64) {
    let Some(m) = game.party.get_mut(i) else {
        return;
    };
    m.away = true;
    m.stored = true;
    m.follower.attack = None;
    m.cast = None;
    m.auto_change = false;
    let character = m.kind.character;
    game.event(serde_json::json!({"event":"party_out","tick":tick,"member":character}));
}

/// A code mod's `party_call`: Sora's call motion, and he says the member's
/// name (as he calls the reserve, FUN_140405440).
pub fn call_out(game: &mut Game, character: u8) {
    game.sora.player.play_motion(CALL_MOTION, 0., &game.clips);
    game.sora.player.queue_motion(0, 0.);
    sora_calls(game, character);
}

/// A member out of the field stands in it again at `at` (a code mod's
/// `party_out`): a new object, as a reserve comes in (no KO, act or effect
/// carries over); one sent out while down gets back a quarter of its HP.
/// [rewrite design]
pub fn come_back(game: &mut Game, i: usize, at: [f32; 3], yaw: f32) {
    let m = &mut game.party[i];
    let (slot, personality) = (m.follower.slot, m.follower.personality);
    m.follower = Follower::spawn(at, yaw, slot).with_personality(personality);
    m.cast = None;
    m.ko_fx = false;
    m.auto_change = false;
    m.away = false;
    m.stored = false;
    if m.hp <= 0 {
        m.hp = (m.max_hp / 4).max(1);
        m.event = 4;
    }
    party_room::finish_replace(game, i);
}
