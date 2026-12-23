//! King Mickey's turn in the field (`player::mickey`): the roll at Sora's
//! fall (FUN_1403fc7a0 mode 0), the prompt the game over opens for it (pause
//! definition 10, `game_over.rs`), Mickey made beside him and given the
//! controls (FUN_1404158c0, here Sora's body worn as Mickey's object), the
//! friends leaving the field (FUN_140400a30), his own HP (his party record,
//! FUN_1403c0620 -> FUN_1403c1d90), his deck's record 1 (FUN_140414eb0), the
//! commands his own handler takes (FUN_140415500), his own Strength, Magic
//! and Defence (FUN_1403c1d90 on his record), and the hand-back when the
//! revive lands (FUN_140416100: element 7 on Sora, Sora's stand-up from
//! Mickey's slot 0xfd, every party record's HP and MP filled by
//! FUN_1403a5650(10)). Mickey's own fall goes on to the game over
//! (FUN_1404150e0 -> command 0x22a).
//!
//! Sora's object is never unloaded under Mickey: he lies in Mickey's slot
//! 0xfc from the arrival (FUN_1404158c0 -> FUN_1403c6cc0), drawn here as a
//! second body (`Lying`, `present`), and his own kit is built ahead
//! (`DriveRt::prefetch`) so the hand-back swaps it in on its frame. Mickey's
//! object is loaded while the prompt is up (FUN_140415880), so his kit is
//! built ahead from the roll too. His init (YS::MICKEY slot 1,
//! FUN_140414e30) plays his motion 0xbf and his archive's event "00" on
//! himself; the revive starts its event "10" on Sora (FUN_1403db2f0, event
//! kind 0xb: a camera only, the player keeps control, 03system `evtp`).
//!
//! His messages (`player::mickey::messages`) show in the information bar;
//! the friends made anew after the revive fade in over 15 frames
//! (`friends_fade`); the scripts' `event_is_exec` sees his events
//! ([`event_current`]); his list deck and its `comd` art are
//! `mickey_deck.rs`.
use super::clip_poses::ClipPoses;
use super::room_area::{AreaRes, SceneRoot};
use super::room_effects::EffectRequest;
use super::room_enemy::enemy_targets;
use super::room_spawn::{spawn_model, spawn_skinned_model};
use super::room_state::Game;
use super::{
    boss, drive_fx, drive_room, enemy_prepare, fighter, game_save, magic_room, mickey_deck,
    party_room, spell_fx, wall_hit,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use data::{bar, model_inspection};
use player::Action;
use player::mickey::{self, Requests, Turn};
use std::sync::Arc;
use visual::area_fog::FogMaterial;
use visual::hud::Sheet;

/// The reaction search's owner for Mickey's offers.
pub const OWNER: u32 = 0xffff_0003;
/// Mickey's objentry character (+0x4c): P_EX200 and P_EX220.
pub const CHARACTER: u16 = 4;
/// [I] The blend of Mickey's own motions (DAT_140623bac, as FUN_140415500).
const BLEND: f32 = 8.;
/// The spell-effect key of the system element started on Sora as Mickey
/// comes (FUN_1404158c0: 00effect element 0x11).
const ARRIVAL_FX: u64 = 0x4d43_4b59_0000_0011;
/// The system element FUN_1404158c0 starts on Sora.
const ARRIVAL_ELEMENT: u16 = 0x11;
/// FUN_140414eb0: the elements of Mickey's own container started once his
/// light is full (FUN_1403b6670 for 10 up to, not including, 0x16).
const LIGHT_ELEMENTS: std::ops::Range<u16> = 10..0x16;

/// The turn under way.
pub struct MickeyTurn {
    pub turn: Turn,
    /// Mickey's objentry (memt slot 10): his set holds Sora's stand-up.
    pub object: u16,
    /// Where Sora fell and his yaw: the revive's target and where he stands up.
    pub sora_at: [f32; 3],
    pub sora_yaw: f32,
    /// SSTM +0xd4: frames to a point of light.
    pub point_frames: f32,
    /// Mickey fell: the game over runs, and no new roll comes until Sora
    /// is up again.
    pub fell: bool,
    /// Sora's own numbers while Mickey's stand in their place.
    pub sora_vitals: fighter::Vitals,
    pub sora_mp: player::magic::Mp,
    /// The friends FUN_140400a30 took off the field.
    pub left: Vec<usize>,
    /// Pearl's cost the press stored (obj+0xd58), spent at the motion's
    /// trigger (FUN_1403d7e90).
    pub pearl_cost: i32,
    /// Pearl's orbs in flight (`player::pearl`) and the serial of their
    /// attack and effect keys.
    pub pearls: Vec<player::pearl::Pearl>,
    pub pearl_serial: u64,
    /// Orb effects to fade (Some(frames)) or end (None) this tick, by effect
    /// key; `drive_fx` acts on them.
    pub pearl_ends: Vec<(u64, Option<f32>)>,
    /// 0x1c8 was taken: motion 0xc0 runs toward its revive trigger.
    pub reviving: bool,
    /// The tick the revive lands (the trigger's thread waits 30 frames).
    pub revive_at: Option<u64>,
    /// His init (FUN_140414e30) has run: it waits for his kit.
    pub started: bool,
    /// Sora's abilities while Mickey's own stand in their place.
    pub sora_abilities: player::abilities::Abilities,
    /// The events of his archive (P_EX200.a.us, BAR type 22) by name.
    pub events: Vec<([u8; 4], Vec<u8>)>,
    /// His message ring (+0xe18), and the texts read for its ids.
    pub messages: mickey::messages::Messages,
    pub texts: Vec<(u32, Option<Vec<u8>>)>,
    /// The place's world, for its message table.
    pub world: u8,
    /// His archive's `comd` art for his list deck (`mickey_deck`).
    pub comd: Option<Arc<Sheet>>,
}

/// What the base of an event of Mickey's follows (FUN_1403db2f0's third
/// argument, FUN_1403ad270).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventBase {
    Mickey,
    Sora,
}

/// Sora's body lying in Mickey's motion slot 0xfc while Mickey plays
/// (FUN_1404158c0: FUN_1403c6cc0(mickey+0x158, sora, 0xfc, 0)): base Sora's
/// model and the capture clip's poses from his kit, where he fell.
pub struct Lying {
    pub actor: Arc<model_inspection::InspectionModel>,
    pub poses: Arc<Vec<ClipPoses>>,
    /// The clip's entry in `poses`, and the clip (its loop).
    pub index: usize,
    pub clip: player::Clip,
    pub at: [f32; 3],
    pub yaw: f32,
    /// The tick the capture started (blend 0).
    pub start: u64,
}

impl Lying {
    /// The motion frame at `tick`: a capture with nothing queued behind it
    /// keeps looping from its return frame, as the player's own does.
    pub fn frame(&self, tick: u64) -> usize {
        let t = u32::try_from(tick.saturating_sub(self.start)).unwrap_or(u32::MAX);
        self.clip.looped_frame(t) as usize
    }

    /// Where the body stands at `tick`: the fall's place moved by the clip's
    /// root curve (turned by his yaw).
    pub fn root(&self, tick: u64) -> Vec3 {
        let p = &self.poses[self.index];
        let f = self.frame(tick).min(p.root.len().saturating_sub(1));
        let r = match (p.root.get(f), p.root.first()) {
            (Some(a), Some(b)) => *a - *b,
            _ => Vec3::ZERO,
        };
        Vec3::from_array(self.at) + Quat::from_rotation_y(self.yaw) * r
    }
}

/// Mickey's archive's events FUN_1403db2f0 starts: "00" on himself in his
/// init (FUN_140414e30, DAT_1405c9f1c) and "10" on Sora at the revive
/// (FUN_140416100, DAT_1405d1748).
const ARRIVAL_EVENT: [u8; 4] = *b"00\0\0";
const REVIVE_EVENT: [u8; 4] = *b"10\0\0";
/// FUN_140414e30: Mickey's first motion, then 0.
const ARRIVAL_MOTION: u16 = 0xbf;
/// FUN_140414e30: FUN_1403db140(obj, 1), his own command-menu art.
const DECK_MODE: u8 = 1;

/// FUN_140400440: the friends' fade-in (DAT_140623bc0).
const FRIEND_FADE_FRAMES: f32 = 15.;

/// Motion 0xc0's frame trigger 1 argument that starts the revive thread
/// (TR16 n = 6, frame 138), and the thread's wait before
/// `obj_recov_holylight` (FUN_140416100).
const REVIVE_TRIGGER: i16 = 6;
const REVIVE_WAIT: u64 = 30;
/// The element of Mickey's container the revive thread binds to Sora
/// (`obj_effect_start_bind_other(obj, 7, target, 1, 0)`).
const REVIVE_ELEMENT: u16 = 7;
/// Mickey's motion slot FUN_140416100 plays on Sora (his stand-up).
const STAND_UP_SLOT: i32 = 0xfd;

/// Pearl's attack and effect keys (beside the Wisdom bullets' 1 << 60).
pub const PEARL_KEYS: u64 = 1 << 59;

/// SSTM words (DAT_142ae5760): +0xd4 light step, +0xd8 base, +0xdc least.
fn sstm(game: &Game, offset: usize) -> Option<f32> {
    game.drive.as_ref()?.src.sstm_f32(offset)
}

/// FUN_1403fc7a0's roll, when Sora has fallen: true when Mickey may come.
/// The game over then opens its prompt (definition 10) in place of its list,
/// and [`arrive`] runs when result 9 is picked.
pub fn roll(game: &mut Game, area: Option<&AreaRes>) -> bool {
    if game.mickey.is_some() || game.versus {
        return false;
    }
    let mission = game.mission.as_ref().map(|m| m.flags);
    let friend_standing = game
        .party
        .iter()
        .any(|m| !m.stored && m.follower.down.is_none());
    let appearances = game.save.base.u16_at(mickey::SAVE_APPEARANCES);
    let (Some(base), Some(least)) = (sstm(game, 0xd8), sstm(game, 0xdc)) else {
        return false;
    };
    let roll = game.mickey_state.mickey_rng.step();
    let tick = game.tick;
    // [I] With no Mickey object for the place (memt's slot 10, which
    // FUN_140415880 loads) there is nothing to make, so no prompt.
    let comes = mickey::comes(mission, friend_standing, appearances, base, least, roll)
        && mickey_object(area).is_some();
    // FUN_1403fc7a0 step 4 loads Mickey's object (FUN_140415880) before the
    // prompt opens: his kit is built while it is up.
    if comes && let (Some(o), Some(d)) = (mickey_object(area), game.drive.as_mut()) {
        d.prefetch(Some(u32::from(o)));
    }
    game.event(
        serde_json::json!({"event":"mickey_roll","tick":tick,"mission":mission,
        "friend_standing":friend_standing,"appearances":appearances,"base":base,
        "least":least,"comes":comes}),
    );
    comes
}

/// memt's member slot 10 for the place (FUN_1403e2e40 + 0x24).
pub fn mickey_object(area: Option<&AreaRes>) -> Option<u16> {
    area.and_then(|a| a.current.members.objects.get(mickey::MEMBER_SLOT).copied())
        .filter(|&o| o != 0)
}

/// Mickey's party record (FUN_1403c0620 -> FUN_1403c04e0 -> FUN_1403a14e0:
/// record `character - 1`). [Test-room choice] A save with no numbers in it
/// (a room started without a story save) gives his new-game row instead, as
/// the members get theirs.
fn mickey_record(game: &Game) -> Option<save::state::Record> {
    let r = save::state::Record::read(&game.save.base, usize::from(CHARACTER) - 1);
    if r.max_hp != 0 {
        return Some(r);
    }
    let src = &game.drive.as_ref()?.src;
    let mut r = src.mickey_new_game?;
    // (A record the game made at its start would have shared the EXP since.)
    let exp = game.enemy.as_ref().map_or(0, |rt| rt.exp_total);
    r.level = player::enemy_prizes::level_for(exp, r.level.max(1), |l| {
        src.mickey_levels.get(usize::from(l) - 1).map(|row| row.exp)
    });
    Some(r)
}

/// Mickey's HP (FUN_1403c1d90: HP is the lesser of +4 and +5, the maximum
/// +5). [I] With no record at all he keeps Sora's maximum.
fn mickey_hp(game: &Game) -> Option<(i32, i32)> {
    let r = mickey_record(game)?;
    (r.max_hp != 0).then(|| (i32::from(r.hp.min(r.max_hp)), i32::from(r.max_hp)))
}

/// Mickey's MP: his record's maximum (+7), filled at once by FUN_1403c2040.
/// [I] With no record he keeps Sora's MP.
fn mickey_mp(game: &Game) -> Option<i32> {
    let r = mickey_record(game)?;
    (r.max_mp != 0).then_some(i32::from(r.max_mp))
}

/// Mickey's Strength, Magic and Defence and the resists his gear leaves, as
/// FUN_1403c1d90 builds them from his party record: the LVUP row of
/// character 4 at the record's level (FUN_1403ed2e0) plus the record's
/// bonus bytes (+9, +0xa, +0xb), then each weapon, armour and accessory's
/// stat row (FUN_1403c1190). None without a record.
fn mickey_stats(game: &Game) -> Option<(i32, i32, i32, [i32; 7], u8)> {
    let r = mickey_record(game)?;
    let row = game
        .drive
        .as_ref()?
        .src
        .mickey_levels
        .get(usize::from(r.level.max(1)) - 1)
        .copied()?;
    let gear = game
        .sora_record
        .ability_source
        .gear(&game_save::equipment_of(&r), None);
    Some((
        i32::from(row.strength) + i32::from(r.strength) + i32::from(gear.strength),
        i32::from(row.magic) + i32::from(r.magic) + i32::from(gear.magic),
        i32::from(row.defense) + i32::from(r.defense) + i32::from(gear.defense),
        gear.resist.map(i32::from),
        r.level.max(1),
    ))
}

/// Mickey's abilities (FUN_1403c1d90 on his record: his gear's stat rows,
/// then his equipped slots, FUN_1404014a0), and the equipped slot ids.
fn mickey_abilities(game: &Game) -> Option<(player::abilities::Abilities, Vec<u16>)> {
    let r = mickey_record(game)?;
    let equipped = r
        .abilities
        .iter()
        .filter(|&&a| a & 0x8000 != 0)
        .map(|&a| a & 0x7fff)
        .collect();
    let built = game
        .sora_record
        .ability_source
        .build(&r.abilities, &game_save::equipment_of(&r));
    Some((built, equipped))
}

/// The type-22 entries (events) of Mickey's archive (his object's
/// `obj/<model>.a.us`, +0x928), by name.
fn archive_events(game: &Game, object: u16) -> Vec<([u8; 4], Vec<u8>)> {
    let Some(source) = game.drive.as_ref().map(|d| d.source()) else {
        return Vec::new();
    };
    let Some(model) = enemy_prepare::objects(&source).ok().and_then(|objects| {
        let o = objects.iter().find(|o| o.object_id == u32::from(object))?;
        let name: Vec<u8> = o
            .model_name
            .iter()
            .copied()
            .take_while(|&b| b != 0)
            .collect();
        Some(String::from_utf8_lossy(&name).into_owned())
    }) else {
        return Vec::new();
    };
    let Ok(bytes) = enemy_prepare::read(&source, &format!("obj/{model}.a.us")) else {
        return Vec::new();
    };
    let Ok(table) = bar::read_bar(&bytes) else {
        return Vec::new();
    };
    table
        .entries
        .iter()
        .filter(|e| e.entry_type == 22 && e.offset >= 0 && e.size > 0)
        .filter_map(|e| {
            let at = usize::try_from(e.offset).ok()?;
            Some((e.name_bytes, bytes.get(at..at + e.size as usize)?.to_vec()))
        })
        .collect()
}

/// FUN_1403db2f0: the event `name` of Mickey's archive becomes the current
/// one, based on `base` (FUN_1403ad270 -> FUN_140406bc0 state 3 for camera
/// type 2: the object's yaw taken now, its place followed). A new event
/// ends the one running (FUN_1403ad2d0).
fn start_event(game: &mut Game, events: &[([u8; 4], Vec<u8>)], name: [u8; 4], base: EventBase) {
    let tick = game.tick;
    let yaw = game.sora.player.yaw;
    let at = Vec3::from_array(game.sora.player.position);
    let overlay = events
        .iter()
        .find(|(n, _)| *n == name)
        .and_then(|(_, b)| boss::Overlay::at(b, yaw, at));
    let started = overlay.is_some();
    game.mickey_state.mickey_event = overlay.map(|o| (o, base));
    game.screen_state.mickey_camera = None;
    game.event(serde_json::json!({"event":"mickey_event","tick":tick,
        "name":String::from_utf8_lossy(&name).trim_end_matches('\0'),
        "base":format!("{base:?}"),"started":started,"yaw":yaw,"at":at.to_array()}));
}

/// One frame of Mickey's event: its frame advances at the event rate (30 a
/// second) times the game speed, its base follows the object (the one body
/// here is Mickey's while he plays, Sora's after), and its camera takes the
/// view (`camera_control`). It ends at its EndFrame (op 0x31's frame 0
/// gives the field camera back).
fn event_tick(game: &mut Game) {
    let step =
        crate::cutscene::EVENT_FPS / crate::cutscene::TICK_HZ as f32 * game.battle_rules.game_speed;
    let at = Vec3::from_array(game.sora.player.position);
    let sora = (game.sora.player.yaw, at);
    let tick = game.tick;
    let Some((o, _)) = game.mickey_state.mickey_event.as_mut() else {
        game.screen_state.mickey_camera = None;
        return;
    };
    // Its Tags go through FUN_1403ac630 as every camera event's: [I] no
    // dead boss is kept here, so a tag 2 leaves the base where it is.
    let (view, tags) = o.follow(step, at, sora, None);
    for tag in tags {
        game.event(serde_json::json!({"event":"mickey_event_tag","tick":tick,"tag":tag}));
    }
    let Some((o, base)) = game.mickey_state.mickey_event.as_mut() else {
        return;
    };
    let base = *base;
    let running = o.is_running();
    game.screen_state.mickey_camera = view;
    if !running {
        game.mickey_state.mickey_event = None;
        game.event(serde_json::json!({"event":"mickey_event_end","tick":tick,
            "base":format!("{base:?}")}));
    } else if tick.is_multiple_of(30)
        && let Some(v) = view
    {
        game.event(
            serde_json::json!({"event":"mickey_event_camera","tick":tick,
            "eye":v.eye.to_array(),"target":v.target.to_array(),"fov":v.fov}),
        );
    }
}

/// FUN_1403ac220 (DAT_142a11478 != 0): an event is current, his own
/// (FUN_1403db2f0 -> FUN_1403ad2d0) or another maker's (current_event.rs:
/// a mission's overlay, the game over's, a limit's camera, a big chest's).
/// His update, his messages and the scripts' `event_is_exec` (1:34,
/// FUN_140430630) all read it.
pub fn event_current(game: &Game) -> bool {
    super::current_event::is_current(game)
}

/// Sora's body for slot 0xfc: base Sora's model and the capture's clip in
/// his kit on screen. [I] None while another body or a form is worn (the
/// room's kits hold the capture for base Sora only).
fn lying_body(game: &Game, object: u16, at: [f32; 3], yaw: f32) -> Option<Lying> {
    let d = game.drive.as_ref()?;
    if d.shown != 0 || d.outfit.is_some() {
        return None;
    }
    let clip = boss::capture_clip(u32::from(object), mickey::SORA_DOWN_SLOT)?;
    let index = [false, true]
        .iter()
        .find_map(|&armed| game.poses.get(&(Action::Scripted(clip), armed)))
        .copied()?;
    let c = game.clips.scripted_clip(clip)?.1.clone();
    Some(Lying {
        actor: Arc::clone(&d.models.get(&0)?.0),
        poses: Arc::clone(&game.clip_poses),
        index,
        clip: c,
        at,
        yaw,
        start: game.tick,
    })
}

/// FUN_1404158c0 (step 7 of the game over, after result 9): Mickey is made
/// beside Sora and takes the controls; the appearances count up.
pub fn arrive(game: &mut Game, area: Option<&AreaRes>) -> bool {
    let Some(object) = mickey_object(area) else {
        return false;
    };
    let Some(step) = sstm(game, 0xd4) else {
        return false;
    };
    let tick = game.tick;
    let appearances = game.save.base.u16_at(mickey::SAVE_APPEARANCES);
    let n = mickey::counted(appearances);
    game.save.base.set_u16(mickey::SAVE_APPEARANCES, n);
    let readout = game.save.base.u16_at(mickey::SAVE_APPEAR_READOUT);
    game.save
        .base
        .set_u16(mickey::SAVE_APPEAR_READOUT, mickey::counted(readout));
    // FUN_140400a30(0) (step 4): each friend still listed fades off the field.
    let mut left = Vec::new();
    for (i, m) in game.party.iter_mut().enumerate() {
        if !m.stored {
            m.stored = true;
            m.follower.attack = None;
            left.push(i);
        }
    }
    let sora_at = game.sora.player.position;
    let sora_yaw = game.sora.player.yaw;
    // FUN_1404158c0: Sora stays where he fell, captured into Mickey's slot
    // 0xfc with blend 0 (FUN_1403c6cc0), drawn by `present`.
    let lying = lying_body(game, object, sora_at, sora_yaw);
    let events = archive_events(game, object);
    let comd = mickey_deck::load_art(game, object);
    let comd_groups = comd.as_ref().map(|s| s.sequence.groups.len());
    let sora_abilities = game.sora.player.abilities.clone();
    // FUN_1404158c0: Mickey round Sora (FUN_1403f3fa0, 200 out), facing him.
    let front = Vec3::new(sora_yaw.sin(), 0., sora_yaw.cos());
    let at = Vec3::from_array(sora_at) + front * mickey::ARRIVE_RADIUS;
    let sora_vitals = game.sora.vitals.clone();
    let sora_mp = game.sora.player.mp;
    if let Some(mp) = mickey_mp(game) {
        game.sora.player.mp = player::magic::Mp::new(mp);
        game.sora.player.mp_charging = false;
    }
    game.sora.player.position = at.to_array();
    game.sora.player.yaw = (-front.x).atan2(-front.z);
    game.sora.player.revive();
    let sora_max = game.sora.vitals.target.max_hp;
    let (hp, max) = mickey_hp(game).unwrap_or((sora_max, sora_max));
    game.sora.vitals.target.max_hp = max;
    game.sora.vitals.hp = hp;
    game.sora.vitals.ko_ticks = 0;
    // His own numbers stand in Sora's while he plays: Pearl's Magic and the
    // Defence hits on him meet. [I] A record with no numbers keeps Sora's.
    let stats = mickey_stats(game);
    let sora_stats = (
        game.sora.vitals.attacker.strength,
        game.sora.vitals.attacker.magic,
        game.sora.vitals.target.defense,
    );
    if let Some((strength, magic, defense, resist, _)) = stats {
        let v = &mut game.sora.vitals;
        v.attacker.strength = strength;
        v.attacker.magic = magic;
        v.target.defense = defense;
        v.target.weakness = resist;
    }
    // His abilities stand in Sora's (FUN_1403c1d90 builds them for his own
    // object from his record).
    let abilities = mickey_abilities(game);
    if let Some((a, _)) = &abilities {
        game.sora.player.abilities = a.clone();
    }
    drive_room::set_outfit(game, Some(u32::from(object)));
    // His kit, built while the prompt was up, swaps in now.
    drive_room::rebuild_weapons(game);
    let kit_on = game
        .drive
        .as_ref()
        .is_some_and(|d| d.outfit == Some(u32::from(object)) && !d.outfit_pending);
    let lying_drawn = lying.is_some();
    game.mickey_state.mickey_lying = lying;
    // FUN_1404158c0: his ring starts with 0xbbc2 (FUN_14042af30).
    let mut messages = mickey::messages::Messages::default();
    messages.restart(mickey::messages::ARRIVAL, mickey::messages::FRAMES);
    // FUN_1404158c0: system element 0x11 plays on Sora where he lies (and
    // ends when he gets up).
    let system_pax = game.drive.as_ref().and_then(|d| d.src.system_pax.clone());
    game.fx_state.fx_calls.push(spell_fx::Call {
        pax: system_pax,
        fx: player::magic::Fx::Start {
            key: ARRIVAL_FX,
            id: ARRIVAL_ELEMENT,
            bound: None,
            at: Some(sora_at),
        },
    });
    game.mickey = Some(MickeyTurn {
        turn: Turn::default(),
        object,
        sora_at,
        sora_yaw,
        point_frames: step,
        fell: false,
        sora_vitals,
        sora_mp,
        left,
        pearl_cost: 0,
        pearls: Vec::new(),
        pearl_serial: 0,
        pearl_ends: Vec::new(),
        reviving: false,
        revive_at: None,
        started: false,
        sora_abilities,
        events,
        messages,
        texts: Vec::new(),
        world: area.map_or(0, |a| a.current.world),
        comd,
    });
    game.event(
        serde_json::json!({"event":"mickey_comes","tick":tick,"object":object,
        "appearances":n,"at":at.to_array(),"hp":hp,"max_hp":max,
        "stats":stats.map(|(s, m, d, _, l)| serde_json::json!({"level":l,
            "strength":s,"magic":m,"defense":d})),"sora_stats":sora_stats,
        "abilities":abilities.as_ref().map(|(_, ids)| ids.clone()),
        "kit_on":kit_on,"sora_lying":lying_drawn,"comd_groups":comd_groups}),
    );
    if let Some(mut m) = game.mickey.take() {
        start(game, &mut m);
        game.mickey = Some(m);
    }
    true
}

/// YS::MICKEY's init (slot 1, FUN_140414e30), on his first update once his
/// kit is on: motion 0xbf plays (FUN_1403c86a0, blend 0) with 0 behind it
/// (FUN_1403c8310), and FUN_1403db2f0 starts his event "00" on himself.
/// Its FUN_1403db140(obj, 1), his archive's `comd` art for the list deck of
/// mode 1 (FUN_1403b2a90), is worn from here on (`mickey_deck`).
fn start(game: &mut Game, m: &mut MickeyTurn) {
    if m.started
        || !game
            .drive
            .as_ref()
            .is_some_and(|d| d.outfit == Some(u32::from(m.object)) && !d.outfit_pending)
    {
        return;
    }
    m.started = true;
    let tick = game.tick;
    let played = game
        .sora
        .player
        .capture_motion(ARRIVAL_MOTION, 0., &game.clips);
    if played {
        game.sora.player.queue_motion(0, 0.);
        game.hit_state.action_started = tick;
    }
    game.event(serde_json::json!({"event":"mickey_init","tick":tick,
        "deck_mode":DECK_MODE,"motion":ARRIVAL_MOTION,"played":played}));
    let events = std::mem::take(&mut m.events);
    start_event(game, &events, ARRIVAL_EVENT, EventBase::Mickey);
    m.events = events;
}

/// Sora's own numbers back, and the friends Mickey's arrival took away.
/// Sora's own numbers and abilities back (Mickey's go with his object), and
/// the friends Mickey's arrival took away.
fn hand_back(game: &mut Game, m: &MickeyTurn) {
    let hp = game.sora.vitals.hp;
    game.sora.vitals = m.sora_vitals.clone();
    game.sora.vitals.hp = hp;
    game.sora.player.mp = m.sora_mp;
    game.sora.player.abilities = m.sora_abilities.clone();
    game.mickey_state.mickey_lying = None;
    for &i in &m.left {
        if let Some(member) = game.party.get_mut(i) {
            member.stored = false;
        }
    }
}

/// [Tour aid] `KH2RW_TOUR_MICKEY=1`: the unattended Mickey tour (see
/// `tick`); an `--autoplay` run of it opens no camp.
pub fn tour() -> bool {
    visual::env::var("KH2RW_TOUR_MICKEY").is_some_and(|v| v == "1")
}

/// One frame of Mickey's turn (FUN_140414eb0) and his fall.
pub fn tick(mut game: ResMut<Game>) {
    let tick = game.tick;
    // [Tour aid] With `KH2RW_TOUR_MICKEY=1`, the party is knocked out five
    // ticks before `KH2RW_TOUR_DEFEAT`'s fall, so Mickey's roll can pass.
    let tour = tour();
    if tour
        && visual::env::var("KH2RW_TOUR_DEFEAT")
            .and_then(|t| t.parse::<u64>().ok())
            .is_some_and(|t| tick + 5 == t)
    {
        for member in &mut game.party {
            member.follower.ko(3600.);
        }
    }
    stand_up(&mut game);
    event_tick(&mut game);
    step_friends_fade(&mut game);
    let Some(mut m) = game.mickey.take() else {
        return;
    };
    if !m.fell {
        // His init waits for his kit (built ahead from the roll).
        start(&mut game, &mut m);
        // Sora's own object stays loaded under him: his kit is built ahead
        // for the hand-back (again after a capture change drops it).
        if m.started
            && let Some(d) = game.drive.as_mut()
        {
            d.prefetch(None);
        }
    }
    if m.fell {
        // The game over's reload stands Sora up: the next fall rolls again.
        if game.sora.vitals.hp > 0 && !game.sora.player.dead() {
            return;
        }
        game.mickey = Some(m);
        return;
    }
    // FUN_1404150e0: Mickey falls; the game over follows (the task's own
    // check sees the player down again; Sora's body is worn back for it).
    if game.sora.vitals.hp == 0 {
        game.event(serde_json::json!({"event":"mickey_falls","tick":tick}));
        drive_room::set_outfit(&mut game, None);
        hand_back(&mut game, &m);
        game.sora.vitals.hp = 0;
        m.fell = true;
        game.mickey = Some(m);
        return;
    }
    // [Tour aid] `KH2RW_TOUR_MICKEY=1`: Triangle every 20 ticks of his turn,
    // and Square (Pearl) at ticks 10 and 70 of each 300.
    if tour && tick.is_multiple_of(20) && !(0..120).contains(&(tick % 300)) {
        game.input_queues.rc_queued = true;
    }
    if tour && matches!(tick % 300, 10 | 70) {
        game.input_queues.face_queued |= mickey::PEARL_FACE_BIT;
    }
    // [I] FUN_1403c7e70 (a motion of his runs) is taken to hold while the
    // light motion's time runs.
    // Motion 0xc0's trigger 6 (frame 138) starts the revive thread, which
    // waits 30 frames and hands the controls back.
    if m.reviving && m.revive_at.is_none() {
        let player = &game.sora.player;
        let clip = player.clip(&game.clips);
        if player.action == Action::Scripted(mickey::motion::REVIVE as u16)
            && clip
                .effects
                .iter()
                .any(|&(f, n)| n == REVIVE_TRIGGER && player.passed(f))
        {
            m.revive_at = Some(tick + REVIVE_WAIT);
            game.event(serde_json::json!({"event":"mickey_revive_trigger","tick":tick}));
        }
    }
    if m.revive_at.is_some_and(|t| tick >= t) {
        revive(&mut game, &m);
        return;
    }
    let r = m.turn.tick(m.turn.gathering > 0., m.point_frames);
    apply(&mut game, &r);
    if r.lit {
        // FUN_140414eb0 (+0xe10 still 0): his own elements 10..0x15, bound
        // to him (FUN_1403b6670), the first time the light is full.
        let mut started = Vec::new();
        if let Some(d) = game.drive.as_mut()
            && let Some(pax) = d.paxes.get(&d.shown).cloned()
        {
            for id in LIGHT_ELEMENTS {
                if pax.by_id(id).is_some() {
                    started.push(id);
                }
                d.fx_requests.push(drive_fx::FxRequest {
                    pax: pax.clone(),
                    id,
                    owner: d.shown,
                });
            }
        }
        game.event(serde_json::json!({"event":"mickey_light_full","tick":tick,"elements":started}));
        // The same first frame: his ring restarts on 0xbbc3, then 0xbbc4
        // (FUN_14042af30, FUN_14042aec0).
        m.messages
            .restart(mickey::messages::LIGHT_FULL[0], mickey::messages::FRAMES);
        m.messages
            .push(mickey::messages::LIGHT_FULL[1], mickey::messages::FRAMES);
    }
    show_message(&mut game, &mut m);
    game.mickey = Some(m);
}

/// FUN_14042ae10 at the end of his update: the ring's message for the
/// information bar (FUN_14017b710 -> FUN_14018dcd0), its text found by
/// FUN_1403ad9a0 (the place's world table, then sys.bar).
fn show_message(game: &mut Game, m: &mut MickeyTurn) {
    let Some(id) = m.messages.tick(event_current(game), 1.) else {
        return;
    };
    let text = match m.texts.iter().find(|(i, _)| *i == id) {
        Some((_, t)) => t.clone(),
        None => {
            let t = game
                .drive
                .as_ref()
                .and_then(|d| boss::mission_text(&d.source(), m.world, id as u16));
            m.texts.push((id, t.clone()));
            t
        }
    };
    let tick = game.tick;
    game.event(serde_json::json!({"event":"mickey_message","tick":tick,
        "id":id,"found":text.is_some(),"bytes":text.as_ref().map(Vec::len)}));
    if let Some(t) = text {
        game.unattended.info_texts.push(t);
    }
}

/// FUN_1403b77c0 on each friend's +0xa08 ramp, once a frame.
fn step_friends_fade(game: &mut Game) {
    let tick = game.tick;
    let mut shown = Vec::new();
    for (i, f) in &mut game.mickey_state.mickey_friends_fade {
        if f.step(1.) && f.rate == 0. {
            shown.push(*i);
        }
    }
    game.mickey_state
        .mickey_friends_fade
        .retain(|(_, f)| f.rate != 0.);
    for i in shown {
        game.event(serde_json::json!({"event":"mickey_friend_shown","tick":tick,"member":i}));
    }
}

/// Draws the friends' fade-in (the object's alpha, +0xa08): each body part's
/// colour alpha, and its weapon's times its own [I: the weapon object is
/// taken to follow its owner's alpha, as Sora's first-person fade does].
/// Runs after `party_room::present`; a body is opaque again once its ramp
/// is done.
pub fn friends_fade(
    game: Res<Game>,
    mut materials: ResMut<Assets<FogMaterial>>,
    parts: Query<(&party_room::PartyPart, &MeshMaterial3d<FogMaterial>)>,
    mut faded: Local<Vec<usize>>,
) {
    let now: Vec<usize> = game
        .mickey_state
        .mickey_friends_fade
        .iter()
        .map(|(i, _)| *i)
        .collect();
    if now.is_empty() && faded.is_empty() {
        return;
    }
    for (part, material) in &parts {
        let alpha = match game
            .mickey_state
            .mickey_friends_fade
            .iter()
            .find(|(i, _)| *i == part.member)
        {
            Some((_, f)) => f.value.clamp(0., 1.),
            None if faded.contains(&part.member) && !part.weapon => 1.,
            None => continue,
        };
        let Some(mut m) = materials.get_mut(&material.0) else {
            continue;
        };
        // The weapon's own alpha as `party_room::present` gives it.
        let alpha = match game.party.get(part.member) {
            Some(member) if part.weapon && member.shield.is_none() => {
                member.weapon_draw.alpha * alpha
            }
            _ => alpha,
        };
        if (m.base.base_color.alpha() - alpha).abs() > 1e-4 {
            m.base.base_color = m.base.base_color.with_alpha(alpha);
            m.base.alpha_mode = visual::actor_alpha::at(alpha);
        }
    }
    *faded = now;
}

/// FUN_140415500: a command taken from Mickey's record 1.
pub fn press(game: &mut Game, command: u16) {
    let Some(mut m) = game.mickey.take_if(|m| !m.fell) else {
        return;
    };
    let tick = game.tick;
    // FUN_140415500 (vtable +0x138) stores Pearl's cost (the command's +0x1c,
    // 18) in obj+0xd58; the motion's trigger spends it (`pearl`). [I] Without
    // the MP the command is not taken.
    if command == mickey::command::PEARL {
        let cost = game
            .limits
            .second_deck
            .as_ref()
            .and_then(|d| d.commands.get(&command))
            .map_or(18, |c| i32::from(c.cost));
        if game.sora.player.mp.cur < cost || game.sora.player.mp_charging {
            game.event(
                serde_json::json!({"event":"mickey_pearl_refused","tick":tick,
                "mp":game.sora.player.mp.cur,"cost":cost}),
            );
            game.mickey = Some(m);
            return;
        }
        m.pearl_cost = cost;
    }
    let r = m.turn.press(command);
    game.event(
        serde_json::json!({"event":"mickey_command","tick":tick,"command":command,
        "light":[m.turn.light.lights, m.turn.light.points]}),
    );
    let revive = r.as_ref().is_some_and(|r| r.revive);
    if let Some(r) = r {
        apply(game, &r);
    }
    // 0x1c8's press frees Mickey's lock-on record (FUN_1403dd510) and plays
    // motion 0xc0; the revive itself comes from its frame trigger (`tick`).
    m.reviving |= revive;
    game.mickey = Some(m);
}

/// The revive lands (Mickey's program, TR16 n = 6 + 30 frames): element 7
/// of Mickey's container starts bound to Sora (`obj_effect_start_bind_other`
/// 1:149 -> FUN_1403b6670), then FUN_140416100 hands the controls back
/// (FUN_1403bd2e0), plays Mickey's slot 0xfd on Sora with blend 0
/// (FUN_1403c6cc0) and queues his motion 0 (FUN_1403c8310), and
/// FUN_1403a5650(10) fills every party record's HP and MP (FUN_1403c0860
/// adds the maximum, FUN_1403c2040). Sora stands where he fell.
fn revive(game: &mut Game, m: &MickeyTurn) {
    let tick = game.tick;
    // Mickey's container is still the worn kit's until the swap. [D]
    // Element 7 has flag 0x200, which keeps it across an object swap, so it
    // takes the owner that a swap does not fade.
    let mickey_pax = game
        .drive
        .as_ref()
        .and_then(|d| d.paxes.get(&d.shown).cloned());
    let element = mickey_pax
        .as_ref()
        .and_then(|p| p.by_id(REVIVE_ELEMENT))
        .is_some();
    if let Some(pax) = mickey_pax.filter(|_| element) {
        game.fx_state.fx_queue.push(drive_fx::Placed {
            req: drive_fx::FxRequest {
                pax,
                id: REVIVE_ELEMENT,
                owner: 0xff,
            },
            anchor: drive_fx::Anchor::Sora,
        });
    }
    // Sora's own kit, built ahead, swaps back in now (his object was never
    // unloaded in the game).
    let ahead = game.drive.as_ref().is_some_and(|d| d.prefetched(None));
    drive_room::set_outfit(game, None);
    drive_room::rebuild_weapons(game);
    hand_back(game, m);
    game.sora.player.position = m.sora_at;
    game.sora.player.yaw = m.sora_yaw;
    game.sora.vitals.hp = game.sora.vitals.target.max_hp;
    let max_mp = game.sora.player.mp.max;
    game.sora.player.mp = player::magic::Mp::new(max_mp);
    game.sora.player.mp_charging = false;
    for member in &mut game.party {
        member.hp = member.max_hp;
        member.mp = player::magic::Mp::new(member.mp.max);
    }
    friends_back(game, &m.left);
    game.fx_state.fx_calls.push(spell_fx::Call {
        pax: None,
        fx: player::magic::Fx::Kill(ARRIVAL_FX),
    });
    game.event(
        serde_json::json!({"event":"mickey_revives_sora","tick":tick,
        "element":element,"mp":max_mp,"kit_ahead":ahead}),
    );
    // FUN_140416100: Mickey's slot 0xfd on Sora, then his event "10" based
    // on Sora. The stand-up waits for Sora's own kit when it was not built
    // ahead (`stand_up`).
    game.mickey_state.mickey_stand_up = Some(m.object);
    stand_up(game);
    start_event(game, &m.events, REVIVE_EVENT, EventBase::Sora);
}

/// FUN_140400440, when Mickey's object is freed after the hand-back (his
/// slot 0, FUN_140414dd0; FUN_1403b4700 marks him gone in FUN_1404151e0):
/// each friend FUN_140400a30 took away is made anew from its record
/// (FUN_1403c2fc0 -> FUN_1401b06e0): standing, not knocked out, with the HP
/// and MP FUN_1403a5650(10) filled, round Sora (200 to 300 out, 100 above
/// his feet) and facing him, fading in from 0 to 1 over 15 frames
/// (FUN_1403b7810(+0xa08, 0, DAT_140623a80 = 1, DAT_140623bc0 = 15); a new
/// object's +0x9b8 bit 4 is clear). [I] On the hand-back's frame; the list
/// frees the object on its next pass.
fn friends_back(game: &mut Game, left: &[usize]) {
    for &i in left {
        let mut f = enemy::sysobj::Fade::default();
        f.start(0., 1., FRIEND_FADE_FRAMES);
        game.mickey_state
            .mickey_friends_fade
            .retain(|(k, _)| *k != i);
        game.mickey_state.mickey_friends_fade.push((i, f));
    }
    let sora = Vec3::from_array(game.sora.player.position);
    let yaw = game.sora.player.yaw;
    for &i in left {
        if let Some(member) = game.party.get_mut(i) {
            let old = member.follower;
            let mut f = player::party_members::Follower::spawn(sora.to_array(), yaw, old.slot);
            f.personality = old.personality;
            member.follower = f;
            member.stored = false;
        }
    }
    drive_room::place_returning(game, left);
    let tick = game.tick;
    let placed: Vec<_> = left
        .iter()
        .filter_map(|&i| game.party.get(i))
        .map(|m| serde_json::json!({"at":m.follower.position,"hp":m.hp,"max_hp":m.max_hp}))
        .collect();
    game.event(
        serde_json::json!({"event":"mickey_friends_back","tick":tick,
        "members":placed}),
    );
}

/// FUN_140416100's motion for Sora: Mickey's slot 0xfd (a capture slot
/// holding Sora's rig "0010"), then motion 0. [I] It plays once Sora's own
/// kit is back, a few frames after the hand-back here, not on the frame.
fn stand_up(game: &mut Game) {
    let Some(object) = game.mickey_state.mickey_stand_up else {
        return;
    };
    if !game
        .drive
        .as_ref()
        .is_some_and(|d| d.outfit.is_none() && !d.outfit_pending)
    {
        return;
    }
    game.mickey_state.mickey_stand_up = None;
    let tick = game.tick;
    let clip = boss::capture_clip(u32::from(object), STAND_UP_SLOT);
    let played = clip.is_some_and(|c| game.sora.player.capture_motion(c, 0., &game.clips));
    if played {
        game.sora.player.queue_motion(0, 0.);
        game.hit_state.action_started = tick;
    }
    game.event(serde_json::json!({"event":"mickey_stand_up","tick":tick,
        "object":object,"clip":clip,"played":played}));
}

fn apply(game: &mut Game, r: &Requests) {
    let Game { sora, clips, .. } = game;
    let Some(slot) = r.motion else {
        return;
    };
    let started = sora.player.capture_motion(slot as u16, BLEND, clips);
    if started {
        if let Some(next) = r.then {
            sora.player.queue_motion(next as u16, BLEND);
        }
        game.hit_state.action_started = game.tick;
    }
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"mickey_motion","tick":tick,"slot":slot,
        "started":started}),
    );
}

/// The enemies Pearl may aim at: the room's enemy and the battle actors.
/// Keys are the struck objects' (`magic_room::MagicRt::struck`).
fn pearl_candidates(game: &Game) -> Vec<player::pearl::Candidate> {
    let mut out = Vec::new();
    if let Some(rt) = game.enemy.as_ref().filter(|rt| rt.enemy.targetable())
        && let Some(t) = enemy_targets(rt).first()
    {
        out.push(player::pearl::Candidate {
            key: magic_room::ROOM_ENEMY,
            centre: t.centre,
        });
    }
    for g in &game.party_state.gallery_targets {
        out.push(player::pearl::Candidate {
            key: g.key,
            centre: g.centre.to_array(),
        });
    }
    out
}

/// Pearl in the field (Mickey's `mickey` program, `player::pearl`): motion
/// 0xc2's frame trigger 1 with argument 1 (frame 40) spends the stored cost
/// (trap 1:276, FUN_1403d7e90) and fires one orb from the weapon tip (where
/// element 1 starts, bone 0x4003). Each orb is element 2 on Mickey's PAX
/// carrying an ATKP 1151 volume; hitting its own target bounces it on.
pub fn pearl_tick(game: &mut Game) {
    let Some(mut m) = game.mickey.take() else {
        return;
    };
    if !m.fell {
        pearl(game, &mut m);
    }
    game.mickey = Some(m);
}

fn pearl(game: &mut Game, m: &mut MickeyTurn) {
    use player::pearl::{self, Pearl};
    let tick = game.tick;
    let list = pearl_candidates(game);
    let mickey_at = game.sora.player.position;
    // Orbs whose attack struck last tick: the hit callback (L894) clears
    // the flight when the struck object is its target (obj_cmp, 1:130).
    let struck = game
        .magic
        .as_ref()
        .map(|mg| mg.last_struck.clone())
        .unwrap_or_default();
    for p in &mut m.pearls {
        let on_target = p
            .target
            .is_some_and(|t| struck.iter().any(|&(k, v)| k == p.key && v == t));
        if on_target {
            m.pearl_serial += 1;
            let key = PEARL_KEYS | m.pearl_serial;
            p.bounce(key, mickey_at, &list);
            game.event(serde_json::json!({"event":"pearl_bounce","tick":tick,
                "key":key,"target":p.target}));
        }
    }
    // The trigger: TR16 n = 1 at frame 40 of motion 0xc2.
    let clip = game.sora.player.clip(&game.clips);
    let fired = game.sora.player.action == Action::Scripted(mickey::motion::PEARL as u16)
        && clip
            .effects
            .iter()
            .any(|&(f, n)| n == pearl::TRIGGER && game.sora.player.passed(f));
    if fired {
        let cost = std::mem::take(&mut m.pearl_cost);
        game.sora
            .player
            .mp
            .change(-cost, player::magic::CHARGE_LENGTH);
        game.sora.player.mp_charging = game.sora.player.mp.charging();
        let p = game.sora.player.position;
        let muzzle =
            drive_fx::blade_tip(game, 0).map_or([p[0], p[1] + 100., p[2]], |t| t.to_array());
        let lock = game
            .target_state
            .selected_target
            .filter(|_| game.target_state.target_locked)
            .and_then(|at| {
                list.iter()
                    .min_by(|a, b| {
                        let d = |c: &pearl::Candidate| {
                            (0..3).map(|k| (c.centre[k] - at[k]).powi(2)).sum::<f32>()
                        };
                        d(a).total_cmp(&d(b))
                    })
                    .map(|c| c.key)
            });
        m.pearl_serial += 1;
        let key = PEARL_KEYS | m.pearl_serial;
        let orb = Pearl::launch(key, muzzle, game.sora.player.yaw, mickey_at, lock, &list);
        game.event(
            serde_json::json!({"event":"pearl_fired","tick":tick,"key":key,
            "cost":cost,"mp":game.sora.player.mp.cur,"target":orb.target,"at":muzzle}),
        );
        if let Some(d) = game.drive.as_ref()
            && let Some(pax) = d.paxes.get(&d.shown).cloned()
        {
            let owner = d.shown;
            game.fx_state.fx_queue.push(drive_fx::Placed {
                req: drive_fx::FxRequest {
                    pax,
                    id: pearl::ORB_ELEMENT,
                    owner,
                },
                anchor: drive_fx::Anchor::Bullet(orb.fx),
            });
        }
        m.pearls.push(orb);
    }
    // The flight, its map test, then each orb's volume for the hit pass.
    let row = game.wall.row(pearl::ATKP);
    let world = &game.world;
    let ends = &mut m.pearl_ends;
    let mut on_map = Vec::new();
    let mut map_ends = Vec::new();
    m.pearls.retain_mut(|p| {
        // `attack_is_hit_bg` at the top of the flight: the effect is killed
        // at once and the thread ends.
        if p.on_map() {
            ends.push((p.fx, None));
            map_ends.push(p.key);
            return false;
        }
        let target = p
            .target
            .and_then(|k| list.iter().find(|c| c.key == k))
            .map(|c| c.centre);
        let was_fading = p.fading();
        let live = p.step(target);
        if !was_fading && p.fading() {
            ends.push((p.fx, Some(pearl::FADE)));
        }
        if !live {
            ends.push((p.fx, None));
            return false;
        }
        // FUN_1404376b0 -> FUN_1403d0bb0 on the attack's move this frame.
        if let (Some(row), Some((from, to))) = (row, p.map_segment())
            && let Some(c) =
                wall_hit::map_contact(world, row, Vec3::from_array(from), Vec3::from_array(to))
        {
            p.met_map();
            on_map.push((p.key, row.effect, c));
        }
        true
    });
    for key in map_ends {
        game.event(serde_json::json!({"event":"pearl_map_end","tick":tick,"key":key}));
    }
    // FUN_1403d1960: the wall bit (or the floor bit on surface class 1) and
    // the hit element of the attack's container, the owner's (Mickey's),
    // for this surface. [I] No clank: the owner is no weapon object
    // (obj+0x6c8 bit 6).
    let mickey_pax = game
        .drive
        .as_ref()
        .and_then(|d| d.paxes.get(&d.shown).cloned());
    for (key, effect, c) in on_map {
        if effect != 0 && mickey_pax.is_some() {
            game.fx_state.effect_queue.push(EffectRequest::Wall {
                second: false,
                container: mickey_pax.clone(),
                effect,
                material: c.material,
                contact: c.point,
                pitch: c.pitch,
                yaw: c.yaw,
            });
        }
        game.event(
            serde_json::json!({"event":"pearl_map_hit","tick":tick,"key":key,
            "at":c.point.to_array(),"floor":c.material == 1,"effect":effect}),
        );
    }
    if let Some(mg) = game.magic.as_mut() {
        for p in m.pearls.iter().filter(|p| p.speed > 0.) {
            mg.volumes.push(player::magic::Volume {
                key: p.key,
                atkp: pearl::ATKP,
                sub: 0,
                centre: p.pos,
                radius: pearl::RADIUS,
                height: pearl::RADIUS,
                previous: p.previous(),
                moving: Some(p.dir),
                role: player::magic::Role::Damage,
            });
        }
    }
}

/// Record 1's offer while Mickey plays: his light, or the revive on Sora.
/// FUN_140414eb0 offers nothing for the light (0x1c7) while an event is
/// current (FUN_1403ac220); the revive's offer has no such test.
pub fn offer(game: &Game) -> Option<u16> {
    game.mickey
        .as_ref()
        .filter(|m| !m.fell)
        .map(|m| m.turn.command())
        .filter(|&c| c != mickey::command::LIGHT || !event_current(game))
}

/// The root of Sora's lying body, and its mesh parts.
#[derive(Component)]
pub struct LyingRoot;
#[derive(Component)]
pub struct LyingPart(usize);

/// `present`'s system parameters.
#[derive(SystemParam)]
pub struct PresentParams<'w, 's> {
    commands: Commands<'w, 's>,
    game: Res<'w, Game>,
    world: Option<Res<'w, SceneRoot>>,
    roots: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Transform,
            Option<&'static mut visual::skin::SkinPose>,
        ),
        With<LyingRoot>,
    >,
    parts: Query<'w, 's, (&'static LyingPart, &'static Mesh3d)>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<FogMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    shown: Local<'s, Option<(u64, u64)>>,
    indices: Local<'s, Vec<Vec<u32>>>,
}

/// Draws Sora's body lying in Mickey's slot 0xfc while Mickey plays: spawned
/// from base Sora's model when the turn starts (skinned on the GPU as his
/// own body is, when it can be), posed by the capture clip each tick, and
/// freed when he gets up or Mickey falls.
pub fn present(params: PresentParams) {
    let PresentParams {
        mut commands,
        game,
        world,
        mut roots,
        parts,
        mut meshes,
        mut materials,
        mut images,
        mut shown,
        mut indices,
    } = params;
    let Some(l) = game.mickey_state.mickey_lying.as_ref() else {
        for (e, ..) in &roots {
            commands.entity(e).despawn();
        }
        *shown = None;
        return;
    };
    let tick = game.tick;
    let frame = l.frame(tick);
    let clip = &l.poses[l.index];
    if roots.is_empty() {
        let Some(world) = world else { return };
        let root = commands
            .spawn((
                LyingRoot,
                ChildOf(world.0),
                Transform::from_translation(l.root(tick))
                    .with_rotation(Quat::from_rotation_y(l.yaw)),
                Visibility::default(),
            ))
            .id();
        let rigid = l.actor.skinning.rigid().filter(|_| visual::skin::enabled());
        let bones = clip.frame_bones(frame);
        let spawned = match rigid {
            Some(rigid) if bones.len() == l.actor.skinning.bones.len() => {
                commands
                    .entity(root)
                    .insert(visual::skin::SkinPose::new(bones));
                spawn_skinned_model(
                    &mut commands,
                    &l.actor,
                    &rigid,
                    root,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                )
            }
            _ => spawn_model(
                &mut commands,
                &l.actor,
                &clip.frame(frame),
                root,
                &mut meshes,
                &mut materials,
                &mut images,
            ),
        };
        indices.clear();
        for (ordinal, entity) in spawned {
            indices.push(l.actor.parts[ordinal].indices.clone());
            if let Some(e) = entity {
                commands.entity(e).insert(LyingPart(indices.len() - 1));
            }
        }
        *shown = Some((l.start, tick));
        return;
    }
    // The pose changes once a tick.
    if *shown == Some((l.start, tick)) {
        return;
    }
    *shown = Some((l.start, tick));
    for (_, mut t, skin) in &mut roots {
        t.translation = l.root(tick);
        t.rotation = Quat::from_rotation_y(l.yaw);
        match skin {
            Some(mut s) => {
                let bones = clip.frame_bones(frame);
                if s.matrices.len() == bones.len() && s.matrices != bones {
                    s.matrices.copy_from_slice(&bones);
                }
            }
            None => {
                let v = clip.frame(frame);
                for (part, handle) in &parts {
                    let Some(list) = indices.get(part.0) else {
                        continue;
                    };
                    let positions = list
                        .iter()
                        .filter_map(|&i| v.get(i as usize))
                        .map(|p| p.to_array());
                    visual::room::set_positions(&mut meshes, &handle.0, positions);
                }
            }
        }
    }
}

/// The motions Mickey's kit loads for his own commands, and his init's.
pub fn scripted() -> Vec<u16> {
    use player::mickey::motion;
    [
        ARRIVAL_MOTION as i32,
        motion::PEARL,
        motion::PEARL_NEXT,
        motion::LIGHT,
        motion::REVIVE,
        motion::LIGHT_DONE,
    ]
    .iter()
    .map(|&m| m as u16)
    .collect()
}
