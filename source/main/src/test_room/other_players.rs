//! Other players' Soras in the room (host API 1.7 `players`): each is a
//! rival Sora (rival.rs) shown from the states a code mod hands over from
//! the other games, as Kingdom Hearts: Connected's joiner shows the host's
//! Soras. The state, its bytes, the glide between states and the showing
//! of one are KHC's (`duel_wire.rs` `FighterState`, `put_fighter` and
//! `action_code`; `duel_sync.rs` `state_of`, `apply_state`, `glided` and
//! `show_snapshot`); the drawing is KHC's `rival_play.rs` `spawn_drawing`
//! and `present`, with the GPU skinning this room has since. Each game
//! simulates only its own Sora: the others stand, move, swing and change
//! forms as their games say, and this Sora walks into them as into a body.
//! Their spells and items start here when their games say they cast or
//! use one, and run on their own magic and items as KHC's rivals' do
//! (`rival_play.rs` `tick`), released at the frames they are shown at.
//! [rewrite design: the original has no multiplayer]

use super::extension::RoomSet;
use super::fighter::{Fighter, Vitals};
use super::rival::{Control, Rival};
use super::room_area::{AreaRes, RoomWorld, SceneRoot};
use super::room_spawn::{spawn_model, spawn_skinned_model};

use super::room_state::{Game, SoraPart, SoraRoot, WeaponPart, WeaponRoot};
use super::shared_clock::{self, CARRY, Clock, Ease};
use super::{
    FogMaterial, drive_fx, drive_room, item_room, magic_room, rival, room_effects, room_sound,
};
use bevy::prelude::*;
use code_mods::players::{self, Ask, Shown};
use player::{Action, Player, combat, magic};
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

/// States kept a player.
const KEPT: usize = 32;
/// Two Soras' bodies keep this far apart (twice the TARGET radius when the
/// kit has none).
const BODY: f32 = 40.;
/// The state's bytes' first byte: their version.
pub(super) const FORMAT: u8 = 10;
/// How long a state carries a cast after it started (sender's ticks).
const CASTS_KEPT: u64 = 30;
/// Item slots a state carries (KHC `MAX_ITEM_SLOTS`).
const ITEM_SLOTS: usize = 8;
/// Wisdom bullets a state carries (KHC carries up to `MAX_FLIGHTS` flying
/// things; a party state is held to the host API's 512 bytes: 22 each).
const BULLETS: usize = 12;
/// The bits of a bullet's key its own game numbers (`DriveRt::
/// offset_bullet_keys` puts a slot above them).
const BULLET_SERIAL: u64 = (1 << 40) - 1;

/// One Sora as his game has him (KHC's `FighterState`, without the KH3
/// layer, KH3's flying actors and the joiner's motion).
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub position: [f32; 3],
    pub yaw: f32,
    pub action: Action,
    pub frame: u32,
    pub armed: bool,
    pub blend: f32,
    /// Ticks since the action started (a new one restarts the blend).
    pub age: u32,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: [i32; 2],
    pub drive: [u8; 4],
    pub invulnerable: f32,
    /// His own invulnerable frames (a dodge roll's, Quick Run's): the duel
    /// misses him through them (`duel_hits::untouchable`).
    pub roll: f32,
    /// The Drive form his model shows (0 = none).
    pub form: u8,
    pub items: Vec<u16>,
    /// The spells he began lately: (ticks before this state, magic type).
    pub casts: Vec<(u8, u8)>,
    /// The items he began to use lately: (ticks before this state, slot).
    pub uses: Vec<(u8, u8)>,
    /// The floor material under him (his footsteps' sounds).
    pub ground: u8,
    /// His spells' levels by magic type (`MagicRt::levels`) and his Magic:
    /// what he casts is as strong here as in his own game.
    pub levels: [u8; 6],
    pub magic: i32,
    /// His Wisdom bullets: key (his game's serial), position, direction
    /// (KHC `FighterState::bullets`).
    pub bullets: Vec<(u64, [f32; 3], [f32; 3])>,
    /// What his game has to say of the fight with this one's enemies
    /// (`shared_fight::outgoing`).
    pub fight: Vec<u8>,
}

/// The action code of a motion another object captures him with: its slot is
/// the argument and the object's id follows, as each game gives these motions
/// ids of its own (`boss::capture_clip`).
const CAPTURED: u8 = 23;

/// The captured motion `action` is: the slot and the object.
fn captured(action: Action) -> Option<(u16, u32)> {
    let Action::Scripted(clip) = action else {
        return None;
    };
    let slot = super::boss::capture_slot(clip)?;
    Some((slot as u16, super::boss::capture_object(clip)?))
}

/// KHC `duel_wire::action_code`.
fn action_code(action: Action) -> (u8, u16) {
    let arg = |i: usize| u16::try_from(i).unwrap_or(u16::MAX);
    match action {
        Action::Idle => (0, 0),
        Action::Walk => (1, 0),
        Action::Run => (2, 0),
        Action::Jump => (3, 0),
        Action::Fall => (4, 0),
        Action::Land => (5, 0),
        Action::Attack(i) => (6, arg(i)),
        Action::AirAttack(i) => (7, arg(i)),
        Action::Cast(i) => (8, arg(i)),
        Action::AirCast(i) => (9, arg(i)),
        Action::Hurt(i) => (10, arg(i)),
        Action::Guard => (11, 0),
        Action::GuardRecoil => (12, 0),
        Action::WallRecoil => (13, 0),
        Action::Item => (14, 0),
        Action::Drive => (15, 0),
        Action::DriveIn => (16, 0),
        Action::HighJump => (17, 0),
        Action::Growth(m) => (18, m),
        Action::Scripted(m) => (19, m),
        Action::StanceSwitch => (20, 0),
        Action::LoweredWalk => (21, 0),
        Action::LoweredRun => (22, 0),
    }
}

/// KHC `duel_wire::action_from`.
fn action_from(code: u8, arg: u16) -> Option<Action> {
    let i = arg as usize;
    Some(match code {
        0 => Action::Idle,
        1 => Action::Walk,
        2 => Action::Run,
        3 => Action::Jump,
        4 => Action::Fall,
        5 => Action::Land,
        6 => Action::Attack(i),
        7 => Action::AirAttack(i),
        8 => Action::Cast(i),
        9 => Action::AirCast(i),
        10 => Action::Hurt(i),
        11 => Action::Guard,
        12 => Action::GuardRecoil,
        13 => Action::WallRecoil,
        14 => Action::Item,
        15 => Action::Drive,
        16 => Action::DriveIn,
        17 => Action::HighJump,
        18 => Action::Growth(arg),
        19 => Action::Scripted(arg),
        20 => Action::StanceSwitch,
        21 => Action::LoweredWalk,
        22 => Action::LoweredRun,
        _ => return None,
    })
}

/// KHC's number packing (`yaw_bits`, `fixed_bits`, `small`).
fn yaw_bits(yaw: f32) -> u16 {
    let turn = yaw.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    ((turn * 65536.).round() as u32 & 0xffff) as u16
}

fn yaw_of(bits: u16) -> f32 {
    let yaw = f32::from(bits) / 65536. * std::f32::consts::TAU;
    if yaw > std::f32::consts::PI {
        yaw - std::f32::consts::TAU
    } else {
        yaw
    }
}

fn fixed_bits(v: f32, scale: f32) -> u16 {
    (v * scale).round().clamp(0., 65535.) as u16
}

fn small(v: i32) -> u16 {
    v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16 as u16
}

fn small_of(bits: u16) -> i32 {
    i32::from(bits as i16)
}

impl State {
    /// KHC `put_fighter` with every group and no base: the whole Sora.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Vec::with_capacity(64);
        let u16 = |w: &mut Vec<u8>, v: u16| w.extend_from_slice(&v.to_le_bytes());
        w.push(FORMAT);
        for v in self.position {
            w.extend_from_slice(&v.to_le_bytes());
        }
        u16(&mut w, yaw_bits(self.yaw));
        let held = captured(self.action);
        let (code, arg) = held.map_or_else(|| action_code(self.action), |(s, _)| (CAPTURED, s));
        w.push(code);
        u16(&mut w, arg);
        if let Some((_, object)) = held {
            w.extend_from_slice(&object.to_le_bytes());
        }
        w.extend_from_slice(&self.age.to_le_bytes());
        u16(&mut w, self.frame.min(0xffff) as u16);
        u16(&mut w, fixed_bits(self.blend, 256.));
        u16(&mut w, small(self.hp));
        u16(&mut w, small(self.max_hp));
        u16(&mut w, fixed_bits(self.invulnerable, 16.));
        u16(&mut w, fixed_bits(self.roll, 16.));
        u16(&mut w, small(self.mp[0]));
        u16(&mut w, small(self.mp[1]));
        w.extend_from_slice(&self.drive);
        w.push(self.form);
        w.push(u8::from(self.armed));
        let items = &self.items[..self.items.len().min(ITEM_SLOTS)];
        w.push(items.len() as u8);
        for &id in items {
            u16(&mut w, id);
        }
        for list in [&self.casts, &self.uses] {
            let list = &list[..list.len().min(8)];
            w.push(list.len() as u8);
            for &(age, what) in list {
                w.push(age);
                w.push(what);
            }
        }
        w.push(self.ground);
        w.extend_from_slice(&self.levels);
        u16(&mut w, small(self.magic));
        let bullets = &self.bullets[..self.bullets.len().min(BULLETS)];
        w.push(bullets.len() as u8);
        for &(key, pos, dir) in bullets {
            w.extend_from_slice(&((key & BULLET_SERIAL) as u32).to_le_bytes());
            for v in pos {
                w.extend_from_slice(&v.to_le_bytes());
            }
            for v in dir {
                let v = (v.clamp(-1., 1.) * 32767.).round() as i16;
                w.extend_from_slice(&v.to_le_bytes());
            }
        }
        w.extend_from_slice(&self.fight);
        w
    }

    pub fn decode(b: &[u8]) -> Option<State> {
        let mut r = Reader { b, at: 0 };
        if r.u8()? != FORMAT {
            return None;
        }
        let position = [r.f32()?, r.f32()?, r.f32()?];
        let yaw = yaw_of(r.u16()?);
        let code = r.u8()?;
        let arg = r.u16()?;
        let action = if code == CAPTURED {
            // (One this game has not read stands still.)
            super::boss::capture_clip(r.u32()?, arg.into()).map_or(Action::Idle, Action::Scripted)
        } else {
            action_from(code, arg)?
        };
        let age = r.u32()?;
        let frame = u32::from(r.u16()?);
        let blend = f32::from(r.u16()?) / 256.;
        let hp = small_of(r.u16()?);
        let max_hp = small_of(r.u16()?);
        let invulnerable = f32::from(r.u16()?) / 16.;
        let roll = f32::from(r.u16()?) / 16.;
        let mp = [small_of(r.u16()?), small_of(r.u16()?)];
        let drive = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
        let form = r.u8()?;
        let armed = r.u8()? != 0;
        let count = usize::from(r.u8()?).min(ITEM_SLOTS);
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            items.push(r.u16()?);
        }
        let mut pairs = || -> Option<Vec<(u8, u8)>> {
            let count = usize::from(r.u8()?).min(8);
            (0..count).map(|_| Some((r.u8()?, r.u8()?))).collect()
        };
        let casts = pairs()?;
        let uses = pairs()?;
        let ground = r.u8()?;
        let mut levels = [0; 6];
        for l in &mut levels {
            *l = r.u8()?;
        }
        let magic = small_of(r.u16()?);
        let count = usize::from(r.u8()?).min(BULLETS);
        let mut bullets = Vec::with_capacity(count);
        for _ in 0..count {
            let key = u64::from(r.u32()?);
            let pos = [r.f32()?, r.f32()?, r.f32()?];
            let dir = [(); 3].map(|_| r.u16().map(|v| f32::from(v as i16) / 32767.));
            let [Some(x), Some(y), Some(z)] = dir else {
                return None;
            };
            bullets.push((key, pos, [x, y, z]));
        }
        let fight = r.b[r.at..].to_vec();
        position.iter().all(|v| v.is_finite()).then_some(State {
            position,
            yaw,
            action,
            frame,
            armed,
            blend,
            age,
            hp,
            max_hp,
            mp,
            drive,
            invulnerable,
            roll,
            form,
            items,
            casts,
            uses,
            ground,
            levels,
            magic,
            bullets,
            fight,
        })
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn bytes(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.at..self.at + n)?;
        self.at += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        let s = self.bytes(2)?;
        Some(u16::from_le_bytes([s[0], s[1]]))
    }
    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_bits(self.u32()?))
    }
    fn u32(&mut self) -> Option<u32> {
        let s = self.bytes(4)?;
        Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
}

/// The room's own Sora as a state (KHC `duel_sync::state_of`), with the
/// casts and item uses `begun` holds (game tick, item use, magic type or
/// slot).
pub fn state_of(game: &Game, begun: &VecDeque<(u64, bool, u8)>) -> State {
    let lately = |item: bool| -> Vec<(u8, u8)> {
        begun
            .iter()
            .filter(|(t, i, _)| *i == item && game.tick.saturating_sub(*t) <= CASTS_KEPT)
            .map(|&(t, _, what)| (game.tick.saturating_sub(t) as u8, what))
            .collect()
    };
    let (player, vitals) = (&game.sora.player, &game.sora.vitals);
    State {
        position: player.position,
        yaw: player.yaw,
        action: player.action,
        frame: player.frame,
        armed: player.armed,
        blend: player.blend,
        age: game
            .tick
            .saturating_sub(game.hit_state.action_started)
            .min(u64::from(u32::MAX)) as u32,
        hp: vitals.hp,
        max_hp: vitals.target.max_hp,
        mp: [player.mp.cur, player.mp.max],
        drive: [
            player.drive.level,
            player.drive.partial,
            player.drive.max,
            player.drive.bars,
        ],
        invulnerable: vitals.invulnerable,
        roll: player.invulnerable,
        form: game.drive.as_ref().map_or(0, |d| d.shown),
        items: game
            .items
            .as_ref()
            .map(|i| i.slots.clone())
            .unwrap_or_default(),
        casts: lately(false),
        uses: lately(true),
        ground: match &game.world {
            RoomWorld::Map(map) => map.floor_ground(),
            RoomWorld::Triangles(_) => 0,
        },
        levels: game.magic.as_ref().map_or([0; 6], |m| m.levels),
        magic: vitals.attacker.magic,
        bullets: game
            .drive
            .as_ref()
            .map(|d| d.bullets.iter().map(|b| (b.key, b.pos, b.dir)).collect())
            .unwrap_or_default(),
        fight: super::shared_fight::outgoing(game.tick),
    }
}

/// Puts a state's numbers on a Sora (KHC `duel_sync::apply_state`). Returns
/// whether a new action began (the presenter restarts its blend).
fn apply_state(s: &State, fighter: &mut Fighter) -> bool {
    let (player, vitals) = (&mut fighter.player, &mut fighter.vitals);
    let new_action = player.action != s.action || player.frame > s.frame;
    player.position = s.position;
    player.yaw = s.yaw;
    player.action = s.action;
    player.frame = s.frame;
    player.armed = s.armed;
    player.blend = s.blend;
    player.mp.cur = s.mp[0];
    player.mp.max = s.mp[1];
    [
        player.drive.level,
        player.drive.partial,
        player.drive.max,
        player.drive.bars,
    ] = s.drive;
    vitals.hp = s.hp;
    vitals.target.max_hp = s.max_hp;
    vitals.invulnerable = s.invulnerable;
    player.invulnerable = s.roll;
    new_action
}

/// Where a Sora is at his game's tick `play`, which way he faces and his
/// frame: between `from` and `to`, or carried on from `from` at `velocity`
/// when no newer one has come. Actions stay `from`'s (KHC
/// `duel_sync::glided`).
pub fn glided(
    from: (u64, &State),
    to: Option<(u64, &State)>,
    velocity: Option<[f32; 3]>,
    play: f64,
) -> ([f32; 3], f32, u32) {
    let (at, a) = from;
    let past = (play - at as f64).max(0.) as f32;
    let Some((to_at, b)) = to else {
        let v = velocity.unwrap_or([0.; 3]);
        // Carried on a few ticks at most: a player gone silent stops.
        let past = past.min(CARRY as f32);
        return (
            [0, 1, 2].map(|k| a.position[k] + v[k] * past),
            a.yaw,
            a.frame + past as u32,
        );
    };
    let span = to_at.saturating_sub(at).max(1) as f32;
    let t = (past / span).clamp(0., 1.);
    let far = shared_clock::length([0, 1, 2].map(|k| b.position[k] - a.position[k]));
    // One put elsewhere does not glide there (KHC `PUT_THERE`).
    if far > shared_clock::PUT_THERE * span {
        return (a.position, a.yaw, a.frame);
    }
    let turn = shared_clock::turn(a.yaw, b.yaw);
    let same = a.action == b.action && b.frame >= a.frame;
    let frame = if same {
        a.frame + ((b.frame - a.frame) as f32 * t).round() as u32
    } else {
        a.frame
    };
    (
        [0, 1, 2].map(|k| a.position[k] + (b.position[k] - a.position[k]) * t),
        a.yaw + turn * t,
        frame,
    )
}

/// One other player: his states by his game's tick, the one shown and how
/// he was moving at it.
#[derive(Default)]
struct Remote {
    states: BTreeMap<u64, State>,
    shown: Option<(u64, State)>,
    velocity: Option<[f32; 3]>,
    ease: Ease,
    /// His casts and item uses begun here, by his tick (doubled, plus 1
    /// for an item).
    cast: BTreeSet<u64>,
    /// The action and frame he was shown at last tick.
    last: Option<(Action, u32)>,
    /// The HP his party gauge showed last.
    gauge_hp: Option<i32>,
}

/// Another player's HP and MP for a party gauge, and the gauge's event of
/// this tick (`visual::gauge::FriendStats`).
pub struct GaugeStats {
    pub slot: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub event: u8,
}

/// The other players the mods show, by slot.
#[derive(Resource, Default)]
pub struct OtherPlayers {
    remotes: BTreeMap<u8, Remote>,
    /// Each one's clock, kept over a room change.
    clocks: BTreeMap<u8, Clock>,
    /// This Sora's casts and item uses lately (game tick, item use, magic
    /// type or slot) and the serial of the last cast seen.
    begun: VecDeque<(u64, bool, u8)>,
    cast_serial: Option<u64>,
}

impl OtherPlayers {
    /// The other players shown here, by slot, for the party gauges: a fall
    /// in HP flashes the gauge as a hit (to 0, as a KO hit), a rise as a
    /// heal. [rewrite design: the original's party gauges are Donald's and
    /// Goofy's]
    pub fn gauges(&mut self) -> Vec<GaugeStats> {
        let mut out = Vec::new();
        for (&slot, remote) in &mut self.remotes {
            let Some((_, s)) = &remote.shown else {
                continue;
            };
            let event = match remote.gauge_hp {
                Some(was) if s.hp < was && s.hp <= 0 => 3,
                Some(was) if s.hp < was => 1,
                Some(was) if s.hp > was => 4,
                _ => 0,
            };
            remote.gauge_hp = Some(s.hp);
            out.push(GaugeStats {
                slot,
                hp: s.hp,
                max_hp: s.max_hp,
                mp: s.mp[0],
                max_mp: s.mp[1],
                event,
            });
        }
        out
    }
}

/// Another player's Sora is in this room outside a duel: the field goes on
/// under this player's menus, as his does under theirs. [rewrite design]
pub fn here(game: &Game) -> bool {
    !game.versus && game.rivals.iter().any(|r| r.control == Control::Remote)
}

/// One of them is on his feet.
pub fn standing(game: &Game) -> bool {
    here(game)
        && game
            .rivals
            .iter()
            .any(|r| r.control == Control::Remote && r.fighter.vitals.hp > 0)
}

/// The field's tick for a menu that holds it still (its clock goes on). Under
/// another player's eyes the field runs and counts for itself.
pub fn count_held_tick(game: &mut Game) {
    if !game.versus && !here(game) {
        game.tick += 1;
    }
}

/// A rival for another player, standing where his first state puts him.
fn spawn(game: &mut Game, slot: u8, s: &State) -> bool {
    let mut player = Player::new(s.position, s.yaw);
    player.abilities = game.sora.player.abilities.clone();
    player.fmab = game.sora.player.fmab.clone();
    player.mp = player::magic::Mp::new(s.mp[1].max(0));
    player.drive = game.sora.player.drive;
    let mut vitals: Vitals = game.sora.vitals.clone();
    vitals.hp = s.hp;
    vitals.target.max_hp = s.max_hp;
    vitals.ko_ticks = 0;
    vitals.record = combat::HitRecord::new(true);
    let Some(rival) = Rival::new(game, slot, player, vitals, Control::Remote) else {
        return false;
    };
    game.rivals.retain(|r| r.slot != slot);
    game.rivals.push(rival);
    game.rivals.sort_by_key(|r| r.slot);
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"other_player_spawn","tick":tick,"slot":slot,
        "position":s.position}),
    );
    true
}

fn leave(game: &mut Game, slot: u8) {
    let before = game.rivals.len();
    game.rivals.retain(|r| r.slot != slot);
    if game.rivals.len() != before {
        let tick = game.tick;
        game.event(serde_json::json!({"event":"other_player_leave","tick":tick,"slot":slot}));
    }
    players::set_shown(slot, None);
    super::shared_fight::gone(slot);
}

/// A state's whole showing on a rival (KHC `duel_sync::show_snapshot`, the
/// rival's part): his form's kit first, as the action names one of its
/// motions; then his numbers.
fn show(game: &mut Game, slot: u8, s: &State, at: [f32; 3], yaw: f32, frame: u32) {
    let now = game.tick;
    let Some(i) = game.rivals.iter().position(|r| r.slot == slot) else {
        return;
    };
    let mut r = game.rivals.swap_remove(i);
    // An area's captured motions read since his kit was made: it is made
    // again with them, as this game's Sora's is (`boss::area_captures`).
    let captures = super::boss::captures_registered();
    if let Some(d) = r.own.drive.as_mut() {
        if !game.versus && r.own.captures != captures {
            r.own.captures = captures;
            d.base_kit_changed();
        }
        d.preload();
    }
    rival::swap(game, &mut r);
    drive_room::rebuild_weapons(game);
    let before = game.drive.as_ref().map(|d| d.shown);
    drive_room::show_form(game, s.form);
    let after = game.drive.as_ref().map(|d| d.shown);
    if let Some(it) = game.items.as_mut() {
        it.slots.clone_from(&s.items);
    }
    rival::swap(game, &mut r);
    if after != before {
        game.event(serde_json::json!({"event":"other_player_form","tick":now,
            "slot":slot,"form":after}));
    }
    // His bullets under keys of his slot, never this game's own Sora's
    // (KHC `show_bullets` on the rival's Drive state).
    if let Some(d) = r.own.drive.as_mut() {
        let slot_bits = (u64::from(slot) + 1) << 40;
        let shown: Vec<_> = s
            .bullets
            .iter()
            .map(|&(key, pos, dir)| (slot_bits | (key & BULLET_SERIAL), pos, dir))
            .collect();
        let before = d.bullets.len();
        d.show_bullets(&shown, &mut game.fx_state.fx_styled);
        if before == 0 && !shown.is_empty() {
            game.event(
                serde_json::json!({"event":"other_player_bullets","tick":now,
                "slot":slot,"bullets":shown.len()}),
            );
        }
    }
    if apply_state(s, &mut r.fighter) {
        r.started = now.saturating_sub(u64::from(s.age.min(600)));
    }
    let p = &mut r.fighter.player;
    p.position = at;
    p.yaw = yaw;
    p.frame = frame;
    game.rivals.insert(i.min(game.rivals.len()), r);
    game.rivals.sort_by_key(|r| r.slot);
}

/// Before the field's tick: what the mods asked (others in and out, their
/// states), then each other player where his clock (`shared_clock`) stands,
/// gliding between his states.
pub fn take(mut others: ResMut<OtherPlayers>, mut game: ResMut<Game>, area: Option<Res<AreaRes>>) {
    let game = &mut *game;
    // The field's place, for `area_entrance` and `area_programs`.
    code_mods::session::set_here(
        area.as_ref()
            .map(|a| &a.current)
            .map(|c| ((c.world, c.area, c.state.entrance), c.programs)),
    );
    code_mods::session::set_story(super::story_events::enabled());
    // No ship of this game is on the world map while it is in the field.
    players::set_ship(None);
    let (asks, cleared) = players::take();
    if cleared {
        others.clocks.clear();
        for slot in std::mem::take(&mut others.remotes).into_keys() {
            leave(game, slot);
        }
    }
    others.clocks.values_mut().for_each(Clock::begin);
    for a in asks {
        match a {
            Ask::Show { slot, tick, state } => {
                let Some(mut s) = State::decode(&state) else {
                    continue;
                };
                let tick = u64::from(tick);
                let clock = others.clocks.entry(slot).or_default();
                let again = clock.heard(tick);
                // His blows on this game's enemies land now, not when he is
                // shown at this state.
                let fight = std::mem::take(&mut s.fight);
                super::shared_fight::hear(slot, &fight, tick, clock.late(tick));
                let remote = others.remotes.entry(slot).or_default();
                // A game that started again counts from 0: start over.
                if again {
                    *remote = Remote::default();
                }
                // (One that comes when he is shown past it is of no more use.)
                if remote.shown.as_ref().is_some_and(|(t, _)| tick <= *t) {
                    continue;
                }
                remote.states.insert(tick, s);
                while remote.states.len() > KEPT {
                    remote.states.pop_first();
                }
            }
            Ask::Hide { slot } => {
                others.remotes.remove(&slot);
                leave(game, slot);
            }
            Ask::Ship { .. } | Ask::HideShip { .. } => {}
        }
    }
    let OtherPlayers {
        remotes, clocks, ..
    } = &mut *others;
    for (&slot, remote) in remotes {
        let Some(play) = clocks.get_mut(&slot).and_then(Clock::play) else {
            continue;
        };
        let mut begin = Vec::new();
        // States at or before the playhead become the one shown.
        while let Some((&t, _)) = remote.states.first_key_value() {
            if t as f64 > play {
                break;
            }
            let (t, s) = remote.states.pop_first().expect("first entry");
            for (item, list) in [(false, &s.casts), (true, &s.uses)] {
                for &(age, what) in list {
                    let at = t.saturating_sub(u64::from(age)) << 1 | u64::from(item);
                    if remote.cast.insert(at) {
                        begin.push((item, what));
                    }
                }
            }
            remote.velocity = remote
                .shown
                .as_ref()
                .map(|(ft, f)| shared_clock::pace(f.position, s.position, t.saturating_sub(*ft)));
            remote.shown = Some((t, s));
        }
        let Some((t, s)) = remote.shown.clone() else {
            continue;
        };
        if !game.rivals.iter().any(|r| r.slot == slot) && !spawn(game, slot, &s) {
            continue;
        }
        while remote.cast.len() > 16 {
            remote.cast.pop_first();
        }
        // What he casts goes by his own levels and Magic, not by those this
        // game's Sora has (`rival::own_from` copied them).
        if let Some(r) = game.rivals.iter_mut().find(|r| r.slot == slot) {
            r.fighter.vitals.attacker.magic = s.magic;
            if let Some(m) = r.own.magic.as_mut() {
                m.levels = s.levels;
            }
        }
        for (item, what) in begin {
            if item {
                use_item(game, slot, what);
            } else {
                cast(game, slot, what);
            }
        }
        let next = remote.states.first_key_value().map(|(t, s)| (*t, s));
        let carried = next.is_none().then(|| remote.velocity.unwrap_or_default());
        let (at, yaw, mut frame) = glided((t, &s), next, remote.velocity, play);
        let at = remote.ease.show(at, carried);
        // (Carried on a little too far, his motion waits rather than go back.)
        if let Some((action, f)) = remote.last
            && action == s.action
            && f > frame
            && f - frame <= CARRY as u32
        {
            frame = f;
        }
        show(game, slot, &s, at, yaw, frame);
        let from = match remote.last {
            Some((action, f)) if action == s.action && f <= frame => f + 1,
            _ => 1,
        };
        remote.last = Some((s.action, frame));
        spells(game, slot, from);
        sounds(game, slot, s.ground);
    }
}

/// Runs `f` on rival `slot` swapped in as the room's Sora, with no target
/// of the room Sora's and the room's action clock kept; then tags the
/// effects it started as his (KHC `rival_play::tick`, `retag_calls`).
fn as_rival(game: &mut Game, slot: u8, f: impl FnOnce(&mut Game)) {
    let Some(i) = game.rivals.iter().position(|r| r.slot == slot) else {
        return;
    };
    let mut r = game.rivals.swap_remove(i);
    let calls_before = game.fx_state.fx_calls.len();
    let target = game.target_state.selected_target.take();
    let started = game.hit_state.action_started;
    rival::swap(game, &mut r);
    f(game);
    rival::swap(game, &mut r);
    game.target_state.selected_target = target;
    game.hit_state.action_started = started;
    for c in &mut game.fx_state.fx_calls[calls_before..] {
        match &mut c.fx {
            magic::Fx::Start { key, bound, .. } => {
                *key = rival::tag_key(*key, slot);
                if matches!(bound, Some(magic::Anchor::Caster | magic::Anchor::Party(0))) {
                    *bound = Some(magic::Anchor::Rival(slot));
                }
            }
            magic::Fx::Pos(key, _)
            | magic::Fx::Dir(key, _)
            | magic::Fx::Scale(key, _)
            | magic::Fx::Rot(key, _)
            | magic::Fx::Fade(key, _)
            | magic::Fx::Kill(key)
            | magic::Fx::Pause(key, _)
            | magic::Fx::Colour(key, _)
            | magic::Fx::LoopEnd(key)
            | magic::Fx::Unbind(key) => *key = rival::tag_key(*key, slot),
        }
    }
    game.rivals.insert(i.min(game.rivals.len()), r);
    game.rivals.sort_by_key(|r| r.slot);
}

/// His game says he began spell `magic`: it begins here on his own magic
/// (its cast effect, voice and sound). His game has taken the cast, so this
/// one does not refuse it for MP: a charge the release began here would never
/// run down (he has no tick of his own here), and refuse every cast after it.
/// (`show` puts back the MP of his state.)
fn cast(game: &mut Game, slot: u8, magic: u8) {
    let tick = game.tick;
    as_rival(game, slot, |game| {
        let p = &mut game.sora.player;
        p.mp = magic::Mp::new(p.mp.max);
        p.mp_charging = false;
        // (He casts on his feet: this game may still show him lying there.)
        p.revive();
        let ok = magic_room::request(game, magic, tick);
        game.event(serde_json::json!({"event":"other_player_cast","tick":tick,
            "slot":slot,"magic":magic,"ok":ok}));
    });
}

/// His game says he began to use the item in his slot `slot`: his item
/// command runs here on his own items (the slots his state shows).
fn use_item(game: &mut Game, slot: u8, item_slot: u8) {
    let tick = game.tick;
    as_rival(game, slot, |game| {
        item_room::request(game, usize::from(item_slot), tick);
        let ok = game.items.as_ref().and_then(|i| i.using()).is_some();
        game.event(serde_json::json!({"event":"other_player_item","tick":tick,
            "slot":slot,"item_slot":item_slot,"ok":ok}));
    });
}

/// His spells' and items' tick: releases and the item trigger at the
/// frames he is shown at, then the spells in flight move and show, and his
/// item's sparkle starts on him.
fn spells(game: &mut Game, slot: u8, from: u32) {
    let tick = game.tick;
    let queued = game.fx_state.fx_queue.len();
    let mut given = Vec::new();
    as_rival(game, slot, |game| {
        game.sora.player.follow_shown(&game.clips, from);
        if game.magic.is_some() {
            magic_room::tick(game, tick);
        }
        item_room::tick(game, tick);
        if let Some(m) = game.magic.as_mut() {
            given.append(&mut m.given);
        }
        let item = game.items.as_mut().and_then(|i| i.given.take());
        given.extend(item.map(|hp| ([0.; 3], f32::INFINITY, hp)));
    });
    raised(game, slot, &given);
    // His item's effects start on his object (the hand point this game
    // knows is its own Sora's).
    for p in &mut game.fx_state.fx_queue[queued..] {
        p.anchor = drive_fx::Anchor::Rival(slot);
    }
}

/// This game's Sora, down (`game_over`), is stood up by another player's Cure
/// that reaches him or his item for the whole party, with what it heals but no
/// less than he gets up with by himself. [rewrite design]
fn raised(game: &mut Game, by: u8, given: &[([f32; 3], f32, i32)]) {
    if game.versus || game.sora.vitals.hp > 0 || !game.sora.player.dead() {
        return;
    }
    let most = game.sora.vitals.target.max_hp;
    let Some(hp) = raise_hp(game.sora.player.position, most, given) else {
        return;
    };
    super::game_over::stand(&mut game.sora.vitals, hp);
    let (tick, hp) = (game.tick, game.sora.vitals.hp);
    game.event(serde_json::json!({"event":"party_raised","tick":tick,"by":by,"hp":hp}));
}

/// The HP a Sora down at `at`, with `most` at most, gets up with from these
/// heals (centre, reach, HP); None when none of them reaches him.
fn raise_hp(at: [f32; 3], most: i32, given: &[([f32; 3], f32, i32)]) -> Option<i32> {
    let near = |c: &[f32; 3], reach: f32| {
        reach.is_infinite() || (at[0] - c[0]).hypot(at[2] - c[2]) < reach
    };
    let heals = given.iter().filter(|(c, reach, _)| near(c, *reach));
    let heal = heals.map(|g| g.2).max()?;
    Some(heal.max(most / 2).clamp(1, most.max(1)))
}

/// A fallen Sora lies there while a player of his party stands: no menu of
/// his stays or comes up over it.
pub fn lies_on(game: &Game) -> bool {
    !game.versus && (here(game) || players::fall_waits())
}

/// His swings, voices, cloth sounds, footsteps on his own floor and ground
/// dust, as the room's Sora's (KHC `rival_play::tick`), at the frames he is
/// shown at.
fn sounds(game: &mut Game, slot: u8, ground: u8) {
    as_rival(game, slot, |game| {
        // A motion this game has no pose for (a reaction command's or a
        // script's that his game loaded and this one did not) plays nothing.
        if !game.poses.contains_key(&game.sora.player.pose_key()) {
            return;
        }
        let room = match &game.world {
            RoomWorld::Map(map) => {
                let (normal, ground_was) = map.swap_floor_state(([0., -1., 0.], ground));
                map.swap_floor_state((normal, ground));
                Some((normal, ground_was))
            }
            RoomWorld::Triangles(_) => None,
        };
        room_sound::sora_sounds(game);
        room_effects::sora_dust(game);
        if let (Some(room), RoomWorld::Map(map)) = (room, &game.world) {
            map.swap_floor_state(room);
        }
    });
}

/// After this Sora moved: he is kept out of the others' bodies, and his
/// state is handed to the mods for the other games.
pub fn after_move(mut others: ResMut<OtherPlayers>, mut game: ResMut<Game>) {
    let game = &mut *game;
    let radius = game
        .rival_kit
        .as_ref()
        .map_or(BODY / 2., |k| k.target_radius.max(10.));
    let mine = Vec3::from_array(game.sora.player.position);
    let mut push = Vec3::ZERO;
    for r in game.rivals.iter().filter(|r| r.control == Control::Remote) {
        let other = Vec3::from_array(r.fighter.player.position);
        let d = Vec3::new(mine.x - other.x, 0., mine.z - other.z);
        let apart = d.length();
        // Bodies at different heights (one on a ledge, one jumping over)
        // pass.
        if (mine.y - other.y).abs() > radius * 3. || apart >= radius * 2. {
            continue;
        }
        let away = if apart > 0.01 {
            d / apart
        } else {
            Vec3::new(game.sora.player.yaw.sin(), 0., game.sora.player.yaw.cos())
        };
        push += away * (radius * 2. - apart) * 0.5;
    }
    if push != Vec3::ZERO {
        game.sora.player.position = (mine + push).to_array();
    }
    // A cast begun this tick (a new serial on an unreleased cast).
    let begun = game
        .magic
        .as_ref()
        .and_then(|m| m.cast.as_ref())
        .filter(|c| !c.released && game.sora.player.casting())
        .map(|c| (c.serial, c.magic_type));
    if let Some((serial, magic)) = begun
        && others.cast_serial != Some(serial)
    {
        others.cast_serial = Some(serial);
        others.begun.push_back((game.tick, false, magic));
    }
    // An item command taken this tick (its motion began on the tick just
    // run).
    if game.sora.player.action == Action::Item
        && game.hit_state.action_started + 1 == game.tick
        && let Some(slot) = game.items.as_ref().and_then(|i| i.using())
        && !others
            .begun
            .iter()
            .any(|&(t, item, _)| item && t == game.tick)
    {
        others.begun.push_back((game.tick, true, slot as u8));
    }
    let tick = game.tick;
    while others
        .begun
        .front()
        .is_some_and(|(t, ..)| tick.saturating_sub(*t) > CASTS_KEPT || *t > tick)
    {
        others.begun.pop_front();
    }
    // (Only code mods read it.)
    players::set_mine(crate::mods::code::running().then(|| state_of(game, &others.begun).encode()));
}

#[derive(Component)]
pub struct OtherRoot(pub u8);
#[derive(Component)]
pub struct OtherPart(pub u8, pub usize);
/// A rival's Keyblade hand: slot and hand (0, or 1 for a form's second).
#[derive(Component)]
pub struct OtherHand(pub u8, pub usize);
#[derive(Component)]
pub struct OtherWeaponPart(pub u8, pub usize, pub usize);
/// How a rival's body and Keyblades are drawn: skinned on the GPU (their
/// root's `SkinPose`) or posed vertex by vertex.
#[derive(Component, Clone, Copy)]
pub struct OtherSkin {
    body: bool,
    weapon: [bool; 2],
}

/// Gives each new other player copies of the room Sora's meshes (the same
/// materials) under the scene's root, a form's model when his form
/// changes, and removes the drawing of those who left (KHC
/// `rival_play::spawn_drawing`).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn spawn_drawing(
    mut commands: Commands,
    mut game: ResMut<Game>,
    scene: Option<Res<SceneRoot>>,
    sora: Query<
        (
            Option<&visual::actor_shadow::ShadowCaster>,
            Option<&visual::skin::SkinPose>,
        ),
        With<SoraRoot>,
    >,
    weapon_root: Query<Option<&visual::skin::SkinPose>, (With<WeaponRoot>, Without<SoraRoot>)>,
    parts: Query<(&SoraPart, &Mesh3d, &MeshMaterial3d<FogMaterial>)>,
    weapon_parts: Query<(&WeaponPart, &Mesh3d, &MeshMaterial3d<FogMaterial>)>,
    roots: Query<(Entity, &OtherRoot)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let game = &mut *game;
    for (entity, root) in &roots {
        if !game
            .rivals
            .iter()
            .any(|r| r.slot == root.0 && r.control == Control::Remote)
        {
            commands.entity(entity).despawn();
        }
    }
    let Some(scene) = scene else { return };
    let (shadow, body_skin) = sora.single().unwrap_or((None, None));
    let weapon_skin = weapon_root.iter().next().flatten();
    for rival in game
        .rivals
        .iter_mut()
        .filter(|r| r.control == Control::Remote)
    {
        let respawn = rival.own.drive.as_mut().and_then(|d| d.respawn.take());
        if rival.shown.spawned && respawn.is_none() {
            continue;
        }
        let slot = rival.slot;
        for (entity, root) in &roots {
            if root.0 == slot {
                commands.entity(entity).despawn();
            }
        }
        rival.shown.spawned = true;
        rival.shown.key = None;
        rival.shown.blend_from = None;
        rival.shown.action = None;
        let p = &rival.fighter.player;
        let root = commands
            .spawn((
                OtherRoot(slot),
                ChildOf(scene.0),
                Transform::from_translation(Vec3::from_array(p.position))
                    .with_rotation(Quat::from_rotation_y(p.yaw)),
                Visibility::default(),
            ))
            .id();
        if let Some(shadow) = shadow {
            commands
                .entity(root)
                .insert((shadow.clone(), visual::actor_light::LitActor::default()));
        }
        let hands = [0, 1].map(|h| {
            commands
                .spawn((
                    OtherHand(slot, h),
                    ChildOf(root),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id()
        });
        // A form's model from the rival's own Drive state.
        let model = respawn.and_then(|form| {
            let d = rival.own.drive.as_ref()?;
            let (actor, weapon, weapon2) = d.models.get(&form)?;
            Some((
                actor.clone(),
                weapon,
                weapon2.as_ref(),
                d.weapons.get(&form).copied().unwrap_or(1),
            ))
        });
        if let Some((actor, weapon, weapon2, count)) = model {
            let o = &rival.own;
            let idle = &o.clip_poses[o.poses[&(Action::Idle, false)]];
            let pose = idle.frame(0);
            // `spawn_sora_body` with this player's own part marker (the
            // room Sora's `SoraPart` would make it his).
            let rigid = actor.skinning.rigid().filter(|_| visual::skin::enabled());
            let bones = idle.frame_bones(0);
            let (skinned, spawned) = match rigid {
                Some(rigid) if bones.len() == actor.skinning.bones.len() => {
                    commands
                        .entity(root)
                        .insert(visual::skin::SkinPose::new(bones));
                    let spawned = spawn_skinned_model(
                        &mut commands,
                        &actor,
                        &rigid,
                        root,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                    );
                    (true, spawned)
                }
                _ => {
                    let spawned = spawn_model(
                        &mut commands,
                        &actor,
                        &pose,
                        root,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                    );
                    (false, spawned)
                }
            };
            let mut part_indices = Vec::new();
            for (ordinal, entity) in spawned {
                part_indices.push(actor.parts[ordinal].indices.clone());
                if let Some(entity) = entity {
                    commands.entity(entity).insert(OtherPart(slot, ordinal));
                }
            }
            rival.shown.part_indices = part_indices;
            let armed = &o.clip_poses[o.poses[&(Action::Idle, true)]];
            rival.shown.weapon_indices = [Vec::new(), Vec::new()];
            for (h, &hand) in hands.iter().enumerate().take(usize::from(count).min(2)) {
                let model = if h == 0 {
                    weapon
                } else {
                    weapon2.unwrap_or(weapon)
                };
                let pose = armed.weapon_frame(h, 0).unwrap_or_default();
                if pose.is_empty() {
                    continue;
                }
                for (ordinal, entity) in spawn_model(
                    &mut commands,
                    model,
                    &pose,
                    hand,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                ) {
                    rival.shown.weapon_indices[h].push(model.parts[ordinal].indices.clone());
                    if let Some(entity) = entity {
                        commands
                            .entity(entity)
                            .insert(OtherWeaponPart(slot, h, ordinal));
                    }
                }
            }
            commands.entity(root).insert(OtherSkin {
                body: skinned,
                weapon: [false; 2],
            });
            continue;
        }
        // The room Sora's own meshes: skinned on the GPU as his are.
        let skinned = game.body_display.sora_skinned;
        if skinned && let Some(pose) = body_skin {
            commands
                .entity(root)
                .insert(visual::skin::SkinPose::new(pose.matrices.clone()));
        }
        for (part, mesh, material) in &parts {
            let Some(copy) = meshes.get(&mesh.0).cloned() else {
                continue;
            };
            let e = commands
                .spawn((
                    OtherPart(slot, part.0),
                    ChildOf(root),
                    Mesh3d(meshes.add(copy)),
                    material.clone(),
                    Transform::default(),
                ))
                .id();
            if skinned {
                commands.entity(e).insert(visual::skin::SkinnedPart(root));
            }
        }
        rival.shown.part_indices = game.body_display.part_indices.clone();
        rival.shown.weapon_indices = [game.body_display.weapon_indices.clone(), Vec::new()];
        let weapon_skinned = game.body_display.weapon_skinned;
        if weapon_skinned && let Some(pose) = weapon_skin {
            commands
                .entity(hands[0])
                .insert(visual::skin::SkinPose::new(pose.matrices.clone()));
        }
        for (part, mesh, material) in &weapon_parts {
            let Some(copy) = meshes.get(&mesh.0).cloned() else {
                continue;
            };
            let e = commands
                .spawn((
                    OtherWeaponPart(slot, 0, part.0),
                    ChildOf(hands[0]),
                    Mesh3d(meshes.add(copy)),
                    material.clone(),
                    Transform::default(),
                ))
                .id();
            if weapon_skinned {
                commands
                    .entity(e)
                    .insert(visual::skin::SkinnedPart(hands[0]));
            }
        }
        commands.entity(root).insert(OtherSkin {
            body: skinned,
            weapon: [weapon_skinned, false],
        });
    }
}

/// Poses each other player from his own kit at the newest tick, with the
/// motion crossfade blended (KHC `rival_play::present`): his bones'
/// matrices when his body is skinned on the GPU, else its points. Writes
/// where each one stands for the mods.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn present(
    fixed: Res<Time<Fixed>>,
    virt: Res<Time<Virtual>>,
    mut game: ResMut<Game>,
    mut roots: Query<
        (
            &OtherRoot,
            &mut Transform,
            Option<&OtherSkin>,
            Option<&mut visual::skin::SkinPose>,
            &mut Visibility,
        ),
        Without<OtherHand>,
    >,
    mut hands: Query<
        (
            &OtherHand,
            &mut Transform,
            &mut Visibility,
            Option<&mut visual::skin::SkinPose>,
        ),
        Without<OtherRoot>,
    >,
    parts: Query<(&OtherPart, &Mesh3d)>,
    weapon_parts: Query<(&OtherWeaponPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<(&Camera, &GlobalTransform), super::room_state::CameraOnly>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut missed: Local<HashSet<(u8, Action, u8)>>,
) {
    let game = &mut *game;
    let now = game.tick;
    let mut misses = Vec::new();
    let camera = camera.single().ok();
    let aspect = window
        .single()
        .ok()
        .map_or(16. / 9., |w| w.width() / w.height().max(1.));
    // A name stands over the head: twice the TARGET radius above its centre.
    let top = game.rival_kit.as_ref().map_or(BODY, |k| k.target_radius) * 2.2;
    // A player with no Sora here has no place on the screen: his ship's
    // from the world map (or his Sora's from a room he left) would keep his
    // name hanging in the air.
    for slot in 1..players::SLOTS as u8 {
        let here = game
            .rivals
            .iter()
            .any(|r| r.control == Control::Remote && r.slot == slot);
        if !here && players::shown(slot).is_some() {
            players::set_shown(slot, None);
        }
    }
    for rival in game
        .rivals
        .iter_mut()
        .filter(|r| r.control == Control::Remote)
    {
        let skin = roots
            .iter()
            .find(|(root, ..)| root.0 == rival.slot)
            .and_then(|(_, _, s, ..)| s.copied());
        let Some(skin) = skin else { continue };
        let p = &rival.fighter.player;
        let o = &rival.own;
        // A motion this game has no pose for keeps his last pose; before
        // his first one he stands idle (not in the bind pose he was made
        // in).
        let (clip, frame) = match o.poses.get(&(p.action, p.armed)) {
            Some(&clip) => (clip, p.motion_frame(&o.clips) as usize),
            None if rival.shown.key.is_none() => match o
                .poses
                .get(&(Action::Idle, p.armed))
                .or_else(|| o.poses.get(&(Action::Idle, false)))
            {
                Some(&clip) => (clip, 0),
                None => continue,
            },
            None => {
                // Once for each motion: his form's kit has no pose for it.
                let form = rival.own.drive.as_ref().map_or(0, |d| d.shown);
                if missed.insert((rival.slot, p.action, form)) {
                    misses.push((rival.slot, format!("{:?}", p.action), form));
                }
                continue;
            }
        };
        let Some(cp) = o.clip_poses.get(clip) else {
            continue;
        };
        let shown = &mut rival.shown;
        if shown.action != Some((p.action, rival.started)) {
            if shown.action.is_some() && !shown.display.is_empty() {
                shown.blend_from = Some((shown.display.clone(), rival.started));
            }
            shown.action = Some((p.action, rival.started));
        }
        if shown.key != Some((clip, frame)) {
            shown.key = Some((clip, frame));
            // Skinned on the GPU the kept target is the bones' matrices,
            // as points (four a bone) so the crossfade blends them alike.
            shown.target = if skin.body {
                cp.frame_bones(frame)
                    .iter()
                    .flat_map(|m| {
                        let c = m.to_cols_array_2d();
                        c.map(|col| Vec3::new(col[0], col[1], col[2]))
                    })
                    .collect()
            } else {
                cp.frame(frame)
            };
        }
        let mut display = shown.target.clone();
        if let Some((from, start)) = &shown.blend_from {
            let overstep = if virt.is_paused() {
                0.
            } else {
                fixed.overstep_fraction()
            };
            let elapsed = now.saturating_sub(*start) as f32 + overstep;
            let weight = if p.blend > 2. {
                ((elapsed + 3.) / p.blend).clamp(0., 1.)
            } else {
                1.
            };
            if weight >= 1. || from.len() != display.len() {
                shown.blend_from = None;
            } else {
                for (d, f) in display.iter_mut().zip(from) {
                    *d = f.lerp(*d, weight);
                }
            }
        }
        // Host API 1.10: a code mod's pose for him (`other_pose`), blended
        // in and out over the frames Sora's own takes. [rewrite design]
        let mod_pose =
            players::pose(rival.slot).filter(|m| skin.body && m.bones.len() * 4 == display.len());
        if mod_pose.is_some() != shown.mod_posed {
            shown.mod_posed = mod_pose.is_some();
            shown.mod_blend = (!shown.display.is_empty()).then(|| (shown.display.clone(), 0.));
        }
        if let Some(m) = &mod_pose {
            display = m
                .bones
                .iter()
                .flat_map(|b| (0..4).map(move |c| Vec3::new(b[c * 4], b[c * 4 + 1], b[c * 4 + 2])))
                .collect();
        }
        if let Some((from, frames)) = shown.mod_blend.as_mut() {
            *frames += 1.;
            let weight = *frames / super::mod_hooks::POSE_BLEND;
            if weight >= 1. || from.len() != display.len() {
                shown.mod_blend = None;
            } else {
                for (d, f) in display.iter_mut().zip(from.iter()) {
                    *d = f.lerp(*d, weight);
                }
            }
        }
        let hide_weapon = mod_pose.as_ref().is_some_and(|m| m.hide_weapon);
        if skin.body {
            let bones: Vec<Mat4> = display
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| {
                    Mat4::from_cols(
                        c[0].extend(0.),
                        c[1].extend(0.),
                        c[2].extend(0.),
                        c[3].extend(1.),
                    )
                })
                .collect();
            for (root, _, _, pose, _) in &mut roots {
                if root.0 == rival.slot
                    && let Some(mut pose) = pose
                    && pose.matrices.len() == bones.len()
                {
                    pose.matrices.clone_from(&bones);
                }
            }
        } else {
            for (part, handle) in &parts {
                if part.0 != rival.slot {
                    continue;
                }
                if let Some(indices) = shown.part_indices.get(part.1) {
                    let positions = indices
                        .iter()
                        .filter_map(|&i| display.get(i as usize).map(|v| v.to_array()));
                    visual::room::set_positions(&mut meshes, &handle.0, positions);
                }
            }
        }
        shown.display = display;
        for (h, mut transform, mut visibility, pose) in &mut hands {
            if h.0 != rival.slot {
                continue;
            }
            let matrices = if h.1 == 0 { &cp.weapon } else { &cp.weapon2 };
            let has = !matrices.is_empty() && !shown.weapon_indices[h.1].is_empty();
            if let Some(m) = matrices.get(frame.min(matrices.len().saturating_sub(1))) {
                *transform = Transform::from_matrix(*m);
            }
            *visibility = if p.armed && has && !hide_weapon {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if skin.weapon[h.1]
                && let Some(mut pose) = pose
                && let Some(bones) = cp.weapon_bones(h.1, frame)
                && pose.matrices.len() == bones.len()
            {
                pose.matrices = bones;
            }
        }
        for h in 0..2 {
            if skin.weapon[h] {
                continue;
            }
            let Some(pose) = cp.weapon_frame(h, frame) else {
                continue;
            };
            for (part, handle) in &weapon_parts {
                if part.0 != rival.slot || part.1 != h {
                    continue;
                }
                if let Some(indices) = shown.weapon_indices[h].get(part.2) {
                    let positions = indices
                        .iter()
                        .filter_map(|&i| pose.get(i as usize).map(|v| v.to_array()));
                    visual::room::set_positions(&mut meshes, &handle.0, positions);
                }
            }
        }
        // [Rewrite] A mod draws this player itself (`other_body`, host API
        // 1.20): his body and Keyblade are not drawn; he is here as before.
        let unseen = players::body_hidden(rival.slot);
        for (root, mut transform, _, _, mut visibility) in &mut roots {
            if root.0 == rival.slot {
                transform.translation = Vec3::from_array(p.position);
                transform.rotation = Quat::from_rotation_y(p.yaw);
                let want = if unseen {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                if *visibility != want {
                    *visibility = want;
                }
            }
        }
        let centre = rival::rival_centre(rival);
        let head = Vec3::new(p.position[0], centre[1] + top, p.position[2]);
        players::set_shown(
            rival.slot,
            Some(Shown {
                at: p.position,
                yaw: p.yaw,
                top: head.y,
                screen: camera.and_then(|(c, at)| canvas_point(c, at, head, aspect)),
            }),
        );
    }
    for (slot, action, form) in misses {
        game.event(
            serde_json::json!({"event":"other_player_no_pose","tick":now,
            "slot":slot,"action":action,"form":form}),
        );
    }
}

/// A point of the scene on the HUD's canvas (720 high, centred on x 640),
/// or None behind the camera or off the screen.
pub fn canvas_point(
    camera: &Camera,
    at: &GlobalTransform,
    point: Vec3,
    aspect: f32,
) -> Option<[f32; 2]> {
    let ndc = camera.world_to_ndc(at, point)?;
    if !(0. ..=1.).contains(&ndc.z) || ndc.x.abs() > 1.2 || ndc.y.abs() > 1.2 {
        return None;
    }
    Some([640. + ndc.x * 360. * aspect, 360. - ndc.y * 360.])
}

/// The systems, with the code mods' (mod_hooks.rs `add`).
pub fn add(app: &mut crate::host::PartApp) {
    super::shared_enemies::add(app);
    super::duel_hits::add(app);
    app.init_resource::<super::party_bodies::PartyBodies>()
        .add_systems(
            Update,
            (
                super::party_bodies::present
                    .after(present)
                    .after(RoomSet::Present)
                    .before(RoomSet::Finish),
                super::party_bodies::faces.before(RoomSet::Finish),
            ),
        );
    app.init_resource::<OtherPlayers>()
        .add_systems(
            FixedUpdate,
            (
                take.after(super::mod_hooks::tick).before(RoomSet::CampTick),
                after_move
                    .after(RoomSet::SoraMove)
                    .before(RoomSet::SummonTick),
            ),
        )
        .add_systems(
            Update,
            (
                spawn_drawing.in_set(RoomSet::ObjectPresent),
                present.after(RoomSet::Present).before(RoomSet::Finish),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(position: [f32; 3], action: Action, frame: u32) -> State {
        State {
            position,
            yaw: 0.5,
            action,
            frame,
            armed: true,
            blend: 6.,
            age: 12,
            hp: 80,
            max_hp: 100,
            mp: [40, 120],
            drive: [3, 50, 5, 2],
            invulnerable: 0.,
            roll: 1.5,
            form: 2,
            items: vec![1, 0, 2],
            casts: vec![(3, 1), (0, 2)],
            uses: vec![(5, 0)],
            ground: 7,
            levels: [1, 2, 3, 0, 1, 2],
            magic: 42,
            bullets: vec![((3 << 40) | 9, [1., 2., 3.], [0., 0.6, 0.8])],
            fight: vec![2, 0, 9],
        }
    }

    #[test]
    fn a_state_survives_its_bytes() {
        let s = state([10., -4.5, 300.25], Action::Attack(3), 17);
        let back = State::decode(&s.encode()).expect("decodes");
        assert_eq!(back.position, s.position);
        assert_eq!(back.action, s.action);
        assert_eq!(back.frame, 17);
        assert_eq!(back.items, s.items);
        assert_eq!(back.fight, s.fight);
        assert_eq!((back.levels, back.magic), (s.levels, 42));
        // A bullet keeps its game's serial (not the slot bits) and its way.
        let (key, pos, dir) = back.bullets[0];
        assert_eq!((key, pos), (9, [1., 2., 3.]));
        assert!((dir[1] - 0.6).abs() < 1e-4 && (dir[2] - 0.8).abs() < 1e-4);
        assert_eq!(
            (back.hp, back.max_hp, back.mp, back.drive),
            (80, 100, [40, 120], [3, 50, 5, 2])
        );
        assert!((back.yaw - 0.5).abs() < 1e-3);
        assert!(State::decode(&s.encode()[..10]).is_none());
    }

    #[test]
    fn a_cure_in_reach_or_an_item_for_all_raises_the_fallen() {
        let cure = |x: f32, hp: i32| ([x, 0., 0.], 100., hp);
        let up = |most, given: &[_]| raise_hp([0.; 3], most, given);
        assert_eq!(up(100, &[cure(50., 80)]), Some(80), "what it heals");
        assert_eq!(up(100, &[cure(50., 10)]), Some(50), "no less than half");
        assert_eq!(up(100, &[cure(150., 80)]), None, "out of its reach");
        assert_eq!(up(100, &[cure(150., 90), cure(50., 60)]), Some(60));
        assert_eq!(up(60, &[([900.; 3], f32::INFINITY, 80)]), Some(60));
        assert_eq!(up(1, &[cure(0., 0)]), Some(1));
    }

    /// Why `cast` fills his MP: a charge the release of a Cure begins on his
    /// shown Sora runs down on no game, and a charging Sora is refused.
    #[test]
    fn a_shown_sora_s_charge_would_refuse_his_next_cast() {
        let mut mp = magic::Mp::new(100);
        mp.change(-255, magic::CHARGE_LENGTH);
        assert!(mp.charging());
        assert!(!magic::Mp::new(mp.max).charging());
    }

    #[test]
    fn a_sora_glides_between_states_and_his_action_does_not() {
        let a = state([0., 0., 0.], Action::Run, 4);
        let b = state([10., 0., 0.], Action::Run, 8);
        let (at, _, frame) = glided((10, &a), Some((12, &b)), None, 11.);
        assert_eq!(at, [5., 0., 0.]);
        assert_eq!(frame, 6);
        let put = state([5000., 0., 0.], Action::Idle, 0);
        assert_eq!(glided((10, &a), Some((11, &put)), None, 10.5).0, a.position);
    }
}
