//! Sound in the room: sound banks and their keys, slot and object sounds,
//! weapon sound owners, Sora's hurt/step/attack sounds, pad vibration and
//! the per-tick sound player (`play_sounds`).

use super::room_area::{RoomWorld, to_world};
use super::room_state::{CameraRig, Game, Hud};
use super::{form_blade_sound, member_sound, motion_sound, spot_sounds, summon, voice_slot};
use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use data::{bar, motion};
use std::collections::HashMap;
use visual::sound::Banks;

/// Sora's damage motions (10..19, Aerial Recovery 40, DEAD 54), in
/// `Clips::hurt` order, then the item-use motion (9).
pub const SORA_HURT: [u16; 13] = {
    let mut m = [9u16; 13];
    let mut i = 0;
    while i < 12 {
        m[i] = player::HURT_MOTIONS[i];
        i += 1;
    }
    m
};

/// How many of `SORA_HURT` are damage motions.
pub const HURT_COUNT: usize = 12;

/// Frame trigger 8 (FUN_14040dd70): id = p0·1000 + p1; with more than
/// three parameters and p3 set, only when p0 is the equipped weapon's bank.
pub fn sound_triggers(selected: &motion::SelectedMotion, weapon_bank: i16) -> Vec<(u32, u32)> {
    selected
        .triggers
        .iter()
        .flat_map(|t| &t.records.frames)
        .filter(|f| f.trigger == 8 && f.parameters.len() >= 2)
        .filter(|f| {
            f.parameters.len() <= 3 || f.parameters[3] == 0 || f.parameters[0] == weapon_bank
        })
        .filter(|f| f.parameters[0] >= 0 && f.parameters[1] >= 0)
        .map(|f| {
            (
                f.frame.max(0) as u32,
                f.parameters[0] as u32 * 1000 + f.parameters[1] as u32,
            )
        })
        .collect()
}

/// Sora's footstep bank in a room: the 12soundinfo row of the room's own
/// world, None for any other world or a room without a row.
pub fn step_room_bank(
    info: &Option<(u8, visual::footsteps::WorldInfo)>,
    world: u8,
    area: u8,
) -> Option<i16> {
    info.as_ref()
        .filter(|(w, _)| *w == world)
        .and_then(|(_, i)| i.sora_bank(area))
}

/// The room's ambient bed (a looped sound) from the same row.
/// The room's 12soundinfo 3D rate (−1 without a row).
pub fn room_rate(info: &Option<(u8, visual::footsteps::WorldInfo)>, world: u8, area: u8) -> i16 {
    info.as_ref()
        .filter(|(w, _)| *w == world)
        .map_or(-1, |(_, i)| i.rate(area))
}

pub fn room_ambient(
    info: &Option<(u8, visual::footsteps::WorldInfo)>,
    world: u8,
    area: u8,
) -> Option<u32> {
    info.as_ref()
        .filter(|(w, _)| *w == world)
        .and_then(|(_, i)| i.ambient(area))
}

/// Kingdom Key sound bank (its SEB stub's bank number, sound-01 §1.1).
pub const WEAPON_BANK: i16 = 500;

/// Largest sound bank read whole (the ambient banks exceed the 32 MiB
/// default).
pub const SOUND_BANK_LIMIT: u32 = 256 * 1024 * 1024;

/// Mixer key flag of the room's ambient bed, so that its stop and fade never
/// reach a sound request that has the same id.
pub const AMBIENT_KEY: u32 = 0x4000_0000;

/// System bank (se000, engine slot 2) sounds: cursor move, sub-menu open,
/// close, low-HP alarm (magicsfx-01 §5).
pub const SE_CURSOR: u32 = 1;

pub const SE_OPEN: u32 = 3;

pub const SE_CLOSE: u32 = 4;

/// The command deck swap (FUN_1403f2470).
pub const SE_DECK: u32 = 0x14;

pub const SE_LOW_HP: u32 = 9;

/// A treasure window opens (FUN_140159ed0, FUN_140159970).
pub const SE_TREASURE: u32 = 10;

/// Manual lock engaged, and released by the toggle (FUN_1401dd170(7) / (8) in
/// the lock manager, FUN_1403dd650 / FUN_1403dcd70).
pub const SE_LOCK: u32 = 7;

pub const SE_UNLOCK: u32 = 8;

/// Sound output and banks; requests resolve by id (bank·1000 + sound).
#[derive(Resource)]
pub struct Audio {
    pub output: Option<audio::Output>,
    pub banks: Banks,
    pub alarm: bool,
    /// The menus' sound pause in force (FUN_140138e80's mode, 0 none).
    pub menu_pause: u8,
    /// The ambient bed that is playing (its request id).
    pub ambient: Option<u32>,
    /// Placed requests that are playing: their raw volume, music flag and
    /// whether their bus is 3D, kept so a moved source is placed again.
    pub placed: HashMap<u32, (f32, bool, bool)>,
    /// Requests an object owns that are playing, by mixer key.
    pub owned: HashMap<u32, OwnedSound>,
}

/// A playing request an object owns (`motion_sound`): what is needed to
/// place it again each tick.
pub struct OwnedSound {
    pub id: u32,
    pub owner: motion_sound::Owner,
    pub link: motion_sound::Link,
    /// Its raw volume, music flag and 3D bus; the gain it plays at without
    /// a place.
    pub raw: f32,
    pub music: bool,
    pub positional: bool,
    pub volume: f32,
    /// Where it started, and whether a move away from there was logged.
    pub start: [f32; 3],
    pub moved: bool,
}

/// Sound requests with a place (`Game::sound_at`): (id, cause, position).
pub type PlacedSounds = Vec<(u32, &'static str, [f32; 3])>;

/// FUN_1403c8280 for one object's `slots`: a trigger-8 sound skipped while
/// its id is live, recorded under a new owned key, or (every slot busy)
/// played placed and not followed.
pub fn slot_sound(
    slots: &mut motion_sound::MotionSoundSlots,
    keys: &mut u32,
    owned: &mut Vec<motion_sound::Request>,
    sound_at: &mut PlacedSounds,
    (id, cause, owner, at): (u32, &'static str, motion_sound::Owner, [f32; 3]),
) {
    slot_sound_as(slots, keys, owned, sound_at, (id, id, cause, owner, at));
}

/// [`slot_sound`] for a trigger whose id (`slot_id`, p0 · 1000 + p1, the one
/// the slot keeps) FUN_1403dadf0 swapped into another bank (`id`, played).
pub fn slot_sound_as(
    slots: &mut motion_sound::MotionSoundSlots,
    keys: &mut u32,
    owned: &mut Vec<motion_sound::Request>,
    sound_at: &mut PlacedSounds,
    (slot_id, id, cause, owner, at): (u32, u32, &'static str, motion_sound::Owner, [f32; 3]),
) {
    match slots.admit(slot_id, || motion_sound::next_key(keys)) {
        motion_sound::Admit::Skip => {}
        motion_sound::Admit::Slot(key) => owned.push(motion_sound::Request {
            key,
            id,
            cause,
            owner: Some(owner),
            link: motion_sound::Link::Slot,
            at,
        }),
        motion_sound::Admit::Overflow => sound_at.push((id, cause, at)),
    }
}

/// A weapon object a weapon-bank sound plays from: its place and its own
/// sound bank (the obj+0xbb0 record's; None keeps the id's thousand).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundWeapon {
    pub at: [f32; 3],
    pub bank: Option<u16>,
}

/// FUN_1403dadf0 for a request of sound `id` an object makes at `at` (for a
/// hit, the struck target): a weapon-bank id (500000..500999) from a weapon
/// or a party-class object takes that weapon's bank thousand and plays at the
/// weapon (`weapon`: the weapon itself, or the party object's slot-0 weapon,
/// obj+0xd60) when there is one. Returns the id and the place.
pub fn object_sound(id: u32, at: [f32; 3], weapon: Option<SoundWeapon>) -> (u32, [f32; 3]) {
    match weapon {
        Some(w) if (500_000..501_000).contains(&id) => {
            (w.bank.map_or(id, |b| u32::from(b) * 1000 + id % 1000), w.at)
        }
        _ => (id, at),
    }
}

/// Sora's Keyblade of `slot` as a sound weapon, with the bank of the
/// Keyblade's own archive (`Game::keyblade_banks`); the room's Kingdom Key
/// bank is 500 itself ([`WEAPON_BANK`]), so its ids keep their thousand.
pub fn keyblade_sound_weapon(game: &Game, slot: usize) -> Option<SoundWeapon> {
    let bank = game.sound_state.keyblade_banks.get(slot).copied().flatten();
    keyblade_origin(game, slot).map(|at| SoundWeapon { at, bank })
}

/// FUN_1403b5b40 of Sora's weapon object of `slot`: the weapon hangs from
/// his hand bone (FUN_1403ef750 -> FUN_1403d9fe0), so its place is its
/// world matrix's translation (obj+0x70), here the slot's hand matrix of the
/// shown frame placed by Sora's origin and heading (the frame `sound_at`
/// takes). None without a weapon pose.
pub fn keyblade_origin(game: &Game, slot: usize) -> Option<[f32; 3]> {
    let clip = *game.poses.get(&game.sora.player.pose_key())?;
    let cp = game.clip_poses.get(clip)?;
    let frame = game.sora.player.motion_frame(&game.clips) as usize;
    let hands = if slot == 0 { &cp.weapon } else { &cp.weapon2 };
    let hand = hands.get(frame.min(hands.len().checked_sub(1)?))?;
    let at = Vec3::from_array(game.sora.player.position);
    let turn = Quat::from_rotation_y(game.sora.player.yaw);
    Some((at + turn * hand.transform_point3(Vec3::ZERO)).to_array())
}

/// Where an owned sound's owner is this tick (`motion_sound::Seen`), with
/// FUN_1403baad0's "stopped" (`motion_sound::stopped`): a gallery actor's
/// stop requests, and for any object neither PARTY nor WEAPON class the
/// summon appearing (DAT_142a24edc == 1). The other two terms are clear for
/// every owner here: no owner is a minigame pool object (+0x120 bit 10),
/// and the world map's event scenes (FUN_14038ee40) play in the world map,
/// where none of these objects runs.
pub(super) fn sound_owner_seen(game: &Game, owner: motion_sound::Owner) -> motion_sound::Seen {
    use motion_sound::{Owner, Seen, StopTerms};
    let appearing = summon::state_of(game) == summon::state::APPEARING;
    let party = |at| Seen::Here {
        at,
        stopped: motion_sound::stopped(StopTerms {
            party_or_weapon: true,
            summon_appearing: appearing,
            ..StopTerms::default()
        }),
    };
    let other = |at, requests| Seen::Here {
        at,
        stopped: motion_sound::stopped(StopTerms {
            requests,
            summon_appearing: appearing,
            ..StopTerms::default()
        }),
    };
    let sora = game.sora.player.position;
    match owner {
        Owner::Sora => party(sora),
        Owner::Keyblade(slot) => party(keyblade_origin(game, slot).unwrap_or(sora)),
        Owner::Member(i) => match game.party.get(i) {
            None => Seen::Gone,
            Some(m) if m.stored || m.away => Seen::Hidden,
            Some(m) => party(m.follower.position),
        },
        // The weapon object hangs from the member's hand (FUN_1403b5b40 of
        // an attached weapon: its world matrix's translation).
        Owner::MemberWeapon(i) => match game.party.get(i) {
            None => Seen::Gone,
            Some(m) if m.stored || m.away => Seen::Hidden,
            Some(m) => party(m.sound_weapon().map_or(m.follower.position, |w| w.at)),
        },
        Owner::Actor(id) => match game.actor_state.actor_poses.get(&id) {
            None => Seen::Gone,
            Some(p) => other(p.0.to_array(), game.sound_state.actor_stopped.contains(&id)),
        },
        Owner::RoomEnemy => match game.enemy.as_ref() {
            Some(rt) if !rt.enemy.gone => other(rt.enemy.position, false),
            _ => Seen::Gone,
        },
        Owner::Summon => match summon::frame(game) {
            Some((at, _)) => party(at.to_array()),
            None => Seen::Gone,
        },
    }
}

/// A world, its footstep table and its step banks' bytes by bank number.
pub type Footsteps = (
    u8,
    visual::footsteps::WorldInfo,
    Vec<(u16, Result<Vec<u8>, String>)>,
);

/// A world's footstep table (its 12soundinfo row) and every Sora step and
/// ambient bank it names (se<bank>.win32.scd), read but not registered.
pub fn read_footsteps(source: &ProbeSource, world: u8) -> Option<Footsteps> {
    let code = ::area::progress::world_code(world)?;
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let bytes = library.read("12soundinfo.bar").ok()?;
    let table = data::bar::read_bar(&bytes).ok()?;
    // (A made world without a table of its own steps as the world its
    // recipe names for that does.)
    let like = data::worlds::code_or_zz(data::worlds::asset(world, data::worlds::Asset::Steps));
    let named = |code: &str| {
        table
            .entries
            .iter()
            .find(|e| e.name_bytes[..2] == *code.as_bytes())
    };
    let entry = named(code).or_else(|| named(like))?;
    let start = entry.offset as usize;
    let info = visual::footsteps::WorldInfo::read(
        bytes.get(start..start.checked_add(entry.size as usize)?)?,
    )?;
    let read = info
        .sora_banks()
        .into_iter()
        .chain(info.ambient_banks())
        .map(|bank| {
            // An ambient bank is a long stream bank, past the 32 MiB default.
            let bytes = library
                .read_limited(&format!("se/se{bank:03}.win32.scd"), SOUND_BANK_LIMIT)
                .map_err(|e| e.to_string());
            (bank, bytes)
        })
        .collect();
    Some((world, info, read))
}

/// Frame-8 sound triggers of Sora's current clip (the Keyblade's motion)
/// reached since the last scan; a new action or a loop rescans from 0.
/// The battle archive's vibration waves: the `vbrt` block's `vibr` table and
/// its type 47 entries in order.
pub fn vibration_library(battle: &[u8]) -> Option<player::vibration::Library> {
    let table = bar::read_bar(battle).ok()?;
    let block = table.entries.iter().find(|e| e.name_bytes == *b"vbrt")?;
    let start = block.offset.max(0) as usize;
    let bytes = battle.get(start..start.checked_add(block.size as usize)?)?;
    let inner = bar::read_bar(bytes).ok()?;
    let slice = |e: &data::bar::BarEntry| {
        let at = e.offset.max(0) as usize;
        bytes.get(at..at.checked_add(e.size as usize)?)
    };
    let vibr = inner.entries.iter().find(|e| e.name_bytes == *b"vibr")?;
    let waves: Option<Vec<&[u8]>> = inner
        .entries
        .iter()
        .filter(|e| e.entry_type == 47)
        .map(slice)
        .collect();
    player::vibration::Library::read(slice(vibr)?, &waves?)
}

/// Frame trigger 31 on Sora's motion starts a wave, and the callback
/// (FUN_14019b1d0) turns the running one into this tick's motor bytes.
pub fn sora_vibration(game: &mut Game) {
    let key = (game.hit_state.action_started, game.sora.player.action);
    let frame = game.sora.player.motion_frame(&game.clips);
    let from = match game.vibrations.vibration_scan {
        Some((s, a, f)) if (s, a) == key && f <= frame => Some(f),
        _ => None,
    };
    game.vibrations.vibration_scan = Some((key.0, key.1, frame));
    let due: Vec<u8> = game
        .sora
        .player
        .clip(&game.clips)
        .vibrations
        .iter()
        .filter(|&&(at, _)| from.is_none_or(|f| at > f) && at <= frame)
        .map(|&(_, id)| id)
        .collect();
    for id in due {
        if let Some(wave) = game.vibrations.vibration.as_ref().and_then(|l| l.find(id)) {
            game.vibrations.rumble.start(wave);
            let tick = game.tick;
            game.event(serde_json::json!({"event":"vibration_start","tick":tick,"id":id}));
        }
    }
    game.vibrations.motors = game.vibrations.rumble.tick();
    game.vibrations.motors_fresh = true;
}

/// The pad's motors (FUN_14039bbe0 → XInputSetState): sent once per
/// simulation tick for one tick's length. The room has no Config page, so the
/// vibration bit (default on) is taken as set.
pub fn rumble_output(
    mut game: ResMut<Game>,
    // The touch controls' pad has no motors.
    pads: Query<Entity, (With<Gamepad>, Without<crate::touch_controls::VirtualPad>)>,
    mut requests: MessageWriter<GamepadRumbleRequest>,
) {
    if !std::mem::take(&mut game.vibrations.motors_fresh) {
        return;
    }
    let (strong_motor, weak_motor) = player::vibration::motors(game.vibrations.motors);
    for gamepad in &pads {
        if strong_motor == 0. && weak_motor == 0. {
            requests.write(GamepadRumbleRequest::Stop { gamepad });
        } else {
            requests.write(GamepadRumbleRequest::Add {
                gamepad,
                duration: std::time::Duration::from_secs_f32(1. / 60.),
                intensity: GamepadRumbleIntensity {
                    strong_motor,
                    weak_motor,
                },
            });
        }
    }
}

/// Sora's motion sounds, voices and footsteps play at his origin
/// (FUN_1403b5b40: obj+0x670) through FUN_1401de150; the 500xxx weapon ids
/// at the wielder (FUN_1403dadf0).
pub fn sora_sounds(game: &mut Game) {
    use motion_sound::Owner;
    let origin = game.sora.player.position;
    let clip = game.poses[&game.sora.player.pose_key()];
    let frame = game.sora.player.motion_frame(&game.clips);
    let started = game.hit_state.action_started;
    // A motion start (FUN_1403c8a40 -> FUN_1403c7300) fades the sounds of
    // Sora's slots and of his Keyblade's, before the new motion's triggers:
    // FUN_1403c8cd0 starts the same motion on the weapon's controller, which
    // FUN_1403c8e90 linked to his. [I] A new (start, action) here is such a
    // start.
    let key = (started, game.sora.player.action);
    if game
        .sound_state
        .move_se_scan
        .is_some_and(|(s, a, _)| (s, a) != key)
    {
        game.clear_slot_sounds(Owner::Sora);
        game.clear_slot_sounds(Owner::Keyblade(0));
        game.clear_slot_sounds(Owner::Keyblade(1));
    }
    let from = match game.sound_state.sound_frame {
        Some((s, f)) if s == started && f <= frame => Some(f),
        _ => None,
    };
    // The weapon motion's trigger 8 (the swing) is the Keyblade object's:
    // it plays at the Keyblade through its own slots, a weapon-bank id in
    // the Keyblade's own bank (FUN_1403dadf0, WEAPON class); the slot keeps
    // the trigger's id.
    let blade = keyblade_origin(game, 0).unwrap_or(origin);
    let weapon = SoundWeapon {
        at: blade,
        bank: game.sound_state.keyblade_banks[0],
    };
    let due: Vec<u32> = game.clip_poses[clip]
        .sounds
        .iter()
        .filter(|&&(at, _)| from.is_none_or(|f| at > f) && at <= frame)
        .map(|&(_, id)| id)
        .collect();
    for id in due {
        let (played, at) = object_sound(id, blade, Some(weapon));
        game.play_slot_sound_as(id, played, "swing", Owner::Keyblade(0), at);
    }
    form_blade_sound::play(game, clip, from, frame);
    game.sound_state.sound_frame = Some((started, frame));
    // Frame trigger 14 (FUN_140404d00 → FUN_1403d69b0): a battle voice,
    // none in Antiform.
    let anti = game
        .drive
        .as_ref()
        .is_some_and(|d| d.active && d.form == player::forms::ANTI);
    let clip = game.sora.player.clip(&game.clips);
    let raw = game.sora.player.frame;
    let mut said = Vec::new();
    if let Some(v) = game.voices.as_mut() {
        let from = match v.scan {
            Some((s, a, f)) if (s, a) == key && f <= raw => Some(f),
            _ => None,
        };
        v.scan = Some((key.0, key.1, raw));
        if !anti {
            // FUN_1403d5dc0 asks for voice 2 as Sora dies; his YS::VOICE
            // (FUN_1403ce580) then keeps it against the DEAD motion's voice 1
            // on the same tick by the rows' priorities.
            let dying = game.sora.player.dead() && from.is_none();
            if dying && let Some(line) = v.pick_line(1, 2) {
                said.push(line);
            }
            for &(at, n) in &clip.voices {
                if from.is_none_or(|f| at > f)
                    && at <= raw
                    && let Some(line) = v.pick_line(1, n)
                {
                    said.push(line);
                }
            }
        }
    }
    // Frame trigger 8 on Sora's own motion: cloth, jump and item-use sounds.
    // The looped frame, so a walking or running cycle plays its triggers
    // again each time it wraps (a wrap clears the scan, as for swings).
    let looped = game.sora.player.motion_frame(&game.clips);
    let from = match game.sound_state.move_se_scan {
        Some((s, a, f)) if (s, a) == key && f <= looped => Some(f),
        _ => None,
    };
    game.sound_state.move_se_scan = Some((key.0, key.1, looped));
    let moves: Vec<u32> = clip
        .sounds
        .iter()
        .filter(|&&(at, _)| from.is_none_or(|f| at > f) && at <= looped)
        .map(|&(_, id)| id)
        .collect();
    // Frame trigger 2: footsteps on the floor polygon's material. Only map
    // collision has materials; the arena's triangles do not.
    let from = match game.sound_state.step_scan {
        Some((s, a, f)) if (s, a) == key && f <= looped => Some(f),
        _ => None,
    };
    game.sound_state.step_scan = Some((key.0, key.1, looped));
    if let RoomWorld::Map(map) = &game.world {
        let material = visual::footsteps::forced_material(super::carpet_room::action())
            .unwrap_or_else(|| map.floor_ground());
        for &(at, p0) in &clip.steps {
            if from.is_none_or(|f| at > f)
                && at <= looped
                && let Some(id) =
                    game.sound_requests
                        .steps
                        .id(game.sound_state.step_bank, p0, material)
            {
                game.sound_requests.sound_at.push((id, "footstep", origin));
            }
        }
    }
    // His YS::VOICE takes the line by its priority (FUN_1403ce580); it
    // plays on his update and moves with him (FUN_1403ce260, play_sounds).
    for (id, priority) in said {
        voice_slot::request(game, Owner::Sora, id, priority);
    }
    // FUN_1403c8280: an id still live in Sora's slots is not restarted. A
    // weapon-bank id plays at his slot-0 Keyblade with its bank
    // (FUN_1403dadf0: Sora is of the PARTY class).
    let weapon = keyblade_sound_weapon(game, 0);
    for id in moves {
        let (played, at) = object_sound(id, origin, weapon);
        game.play_slot_sound_as(id, played, "move_se", Owner::Sora, at);
    }
}

/// Plays this tick's requests and keeps the low-HP alarm (system sound 9,
/// looped) in step with the gauge's low-HP state: started when HP <= max/4
/// and stopped when HP recovers or Sora is KO (FUN_14017f050).
pub fn play_sounds(
    mut game: ResMut<Game>,
    mut audio: ResMut<Audio>,
    hud: Option<Res<Hud>>,
    rig: Option<Res<CameraRig>>,
) {
    let tick = game.tick;
    // Sound banks a new kit read (its Keyblades' own); one whose number is
    // already held is not replaced.
    for bytes in std::mem::take(&mut game.sound_state.pending_banks) {
        if let Ok(number) = data::scd::read(&bytes).map(|b| b.number)
            && !audio.banks.numbers().contains(&number)
            && let Err(error) = audio.banks.insert(bytes)
        {
            eprintln!("Sound bank {number} not registered: {error}");
        }
    }
    // With the nearby-rooms setting, banks registered since last tick and the
    // next areas' ambient beds decode on a thread of their own before they
    // first play.
    let warm = std::mem::take(&mut game.sound_state.warm_sounds);
    audio.banks.warm_fresh(&warm, crate::preload::wanted());
    // The blows a party member takes play at it (FUN_1403dadf0 at the
    // struck target); its battle lines go to its voice player.
    let mut lines = Vec::new();
    {
        let g = &mut *game;
        for (i, m) in g.party.iter_mut().enumerate() {
            let at = m.follower.position;
            for (id, cause) in m.sounds_out.drain(..) {
                g.sound_requests.sound_at.push((id, cause, at));
            }
            lines.extend(m.voice_lines.drain(..).map(|l| (i, l)));
        }
    }
    for (i, (id, priority)) in lines {
        voice_slot::request(&mut game, motion_sound::Owner::Member(i), id, priority);
    }
    // The members' own motion sounds and their weapons' (trigger 8).
    member_sound::play(&mut game);
    // FUN_1403c7300's fades (10 units) and the stops of deleted objects'
    // voices (FUN_1403cd8e0).
    if let Some(output) = &audio.output
        && let Ok(mut mixer) = output.mixer.lock()
    {
        let mut faded = Vec::new();
        for key in std::mem::take(&mut game.sound_requests.sound_fades) {
            if mixer.playing(key) {
                mixer.fade(key, 0., motion_sound::SLOT_FADE, audio::FadeEnd::Stop);
                faded.push(key);
            }
        }
        if !faded.is_empty() {
            game.event(serde_json::json!({"event":"slot_sound_fade","tick":tick,"keys":faded}));
        }
        for key in std::mem::take(&mut game.sound_state.sound_key_stops) {
            mixer.stop(key);
        }
    } else {
        game.sound_requests.sound_fades.clear();
        game.sound_state.sound_key_stops.clear();
    }
    let mut requests = std::mem::take(&mut game.sound_requests.sound_queue);
    // A map effect that ended fades its sound over half a second
    // (FUN_1401de500 with 0x78 units).
    for id in std::mem::take(&mut game.sound_state.sound_stops) {
        if let Some(output) = &audio.output
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.fade(id, 0., 0.5, audio::FadeEnd::Stop);
        }
    }
    // A spell or Drive element that finished ends its looping sound the way
    // a map effect's does (Magnet's hum went on for good, and each cast
    // added another).
    let loop_stops = std::mem::take(&mut game.sound_state.loop_stops);
    if !loop_stops.is_empty()
        && let Some(output) = &audio.output
        && let Ok(mut mixer) = output.mixer.lock()
    {
        let mut ended = Vec::new();
        for id in loop_stops {
            if mixer.end_loops(id, 0.5) > 0 {
                ended.push(id);
            }
        }
        if !ended.is_empty() {
            game.event(serde_json::json!({"event":"element_loop_end","tick":tick,"ids":ended}));
        }
    }
    if let Some(hud) = hud {
        let s = hud.stats;
        let low = s.hp > 0 && s.hp <= s.max_hp / 4;
        if low && !audio.alarm {
            requests.push((SE_LOW_HP, "low_hp_alarm"));
        } else if !low && audio.alarm {
            if let Some(output) = &audio.output
                && let Ok(mut mixer) = output.mixer.lock()
            {
                mixer.stop(SE_LOW_HP);
            }
            game.event(serde_json::json!({"event":"sound_stop","tick":tick,"id":SE_LOW_HP}));
        }
        audio.alarm = low;
    }
    // The room's ambient bed (FUN_140154fd0 / FUN_140155380): a bed that
    // is unchanged continues; a changed one fades out over two seconds
    // while the new one starts at once.
    if game.sound_state.ambient != audio.ambient {
        if let Some(old) = audio.ambient
            && let Some(output) = &audio.output
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.fade(AMBIENT_KEY | old, 0., 2., audio::FadeEnd::Stop);
            game.event(serde_json::json!({"event":"sound_fade","tick":tick,"id":old}));
        }
        audio.ambient = game.sound_state.ambient;
        if let Some(id) = game.sound_state.ambient {
            requests.push((id | AMBIENT_KEY, "ambient"));
        }
    }
    // `sound_set_bgse_volume` (0:104, FUN_14041e840): the playing bed's
    // request (kind 2) is muted or heard again (+0x28 bit 3); a bed started
    // later is heard.
    if let Some(heard) = game.sound_state.ambient_heard.take()
        && let Some(id) = audio.ambient
        && let Some(output) = &audio.output
        && let Ok(mut mixer) = output.mixer.lock()
    {
        mixer.mute(AMBIENT_KEY | id, !heard);
        game.event(
            serde_json::json!({"event":"ambient_heard","tick":tick,"id":id,
            "heard":heard}),
        );
    }
    // The battle actors' voice slots (FUN_1403ce260): a gallery actor's
    // line plays at it and moves with it; the others' play centred.
    let mut slots = std::mem::take(&mut game.sound_requests.enemy_voice_slots);
    for (&speaker, slot) in slots.iter_mut() {
        let mixer = audio.output.as_ref().and_then(|o| o.mixer.lock().ok());
        let counter = &mut game.sound_requests.sound_keys;
        let (stop, play) = slot.update(
            |key| mixer.as_ref().is_some_and(|m| m.playing(key)),
            || motion_sound::next_key(counter),
        );
        if let (Some(key), Some(mut m)) = (stop, mixer) {
            m.stop(key);
        }
        if let Some((line, key)) = play {
            let pose = game
                .actor_state
                .actor_poses
                .get(&speaker)
                .map(|p| p.0.to_array());
            game.sound_requests.sound_owned.push(motion_sound::Request {
                key,
                id: line,
                cause: "enemy_voice",
                owner: pose.map(|_| motion_sound::Owner::Actor(speaker)),
                link: motion_sound::Link::Voice,
                at: pose.unwrap_or_default(),
            });
        }
    }
    game.sound_requests.enemy_voice_slots = slots;
    // Sora's and the members' voice players (FUN_1403ce260).
    {
        let mut mixer = audio.output.as_ref().and_then(|o| o.mixer.lock().ok());
        let stops = voice_slot::update(&mut game, |key| {
            mixer.as_ref().is_some_and(|m| m.playing(key))
        });
        if let Some(m) = mixer.as_mut() {
            for key in stops {
                m.stop(key);
            }
        }
    }
    for (id, cause) in requests {
        let Audio { output, banks, .. } = &mut *audio;
        // The ambient bed's mixer key carries a flag; the request id does
        // not.
        let request_id = match cause {
            "ambient" => id & !AMBIENT_KEY,
            _ => id,
        };
        let resolved = match banks.request(request_id) {
            Ok(r) => r,
            Err(error) => {
                eprintln!("Sound {request_id} failed to decode: {error}");
                None
            }
        };
        game.event(serde_json::json!({"event":"sound","tick":tick,"id":request_id,"cause":cause,
            "layers":resolved.as_ref().map(|r| r.layers.len()),
            "volume":resolved.as_ref().map(|r| r.volume),"looped":resolved.as_ref().map(|r| r.looped)}));
        if let (Some(output), Some(r)) = (output.as_ref(), resolved)
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, id, r.volume, 1.);
            }
        }
    }
    // Requests with a place (FUN_1401de150): a sound on a 3D bus is heard
    // from there, the camera listening (FUN_140137e20); one out of range
    // is silent.
    let listener = rig
        .as_ref()
        .map(|r| audio::spatial::Listener::looking(r.camera.eye, r.camera.look_at));
    let range = game.sound_state.sound_range;
    for (id, cause, at) in std::mem::take(&mut game.sound_requests.sound_at) {
        let placed = listener.map_or((1., audio::spatial::centred()), |l| {
            l.place(to_world(at), range)
        });
        let Audio {
            output,
            banks,
            placed: playing,
            ..
        } = &mut *audio;
        let resolved = match banks.request(id) {
            Ok(r) => r,
            Err(error) => {
                eprintln!("Sound {id} failed to decode: {error}");
                None
            }
        };
        let out = resolved.as_ref().map(|r| r.placed(placed));
        game.event(
            serde_json::json!({"event":"sound","tick":tick,"id":id,"cause":cause,
            "at":at,"gain":out.map(|o| o.0),"pan":out.map(|o| o.1)}),
        );
        if let (Some(output), Some(r), Some((gain, pan))) = (output.as_ref(), resolved, out)
            && let Ok(mut mixer) = output.mixer.lock()
        {
            // A followed request starts even when silent here: it may come
            // into range as its source moves.
            let follows = game.sound_state.sound_follow.iter().any(|f| f.0 == id);
            if gain > 0. || follows {
                playing.insert(id, (r.raw, r.music, r.positional()));
                // A 3D-bus sound also feeds the room reverb [I: which voices
                // send is not traced, FUN_1400cf070's wantReverb].
                let send = r.bus != 0 && visual::sound::bus_3d(r.bus);
                for layer in r.layers {
                    if send {
                        mixer.play_reverberant(layer, id, gain, 1., pan);
                    } else {
                        mixer.play_panned(layer, id, gain, 1., pan);
                    }
                }
            }
        }
    }
    // A created move's shaped sounds (`move_runner`): at their volume, the
    // start cut off, faded in; faded out before their end or at the frame
    // they stop. [rewrite design]
    for (id, at, shape, speed) in std::mem::take(&mut game.sound_requests.move_sounds) {
        let placed = listener.map_or((1., audio::spatial::centred()), |l| {
            l.place(to_world(at), range)
        });
        let Audio { output, banks, .. } = &mut *audio;
        let Ok(Some(r)) = banks.request(id) else {
            continue;
        };
        let (gain, pan) = r.placed(placed);
        let gain = gain * shape.volume;
        game.sound_state.move_sound_serial = game.sound_state.move_sound_serial.wrapping_add(1);
        let key = 0x6d00_0000 | (game.sound_state.move_sound_serial & 0xff_ffff);
        let mut longest = 0f32;
        if let Some(output) = output.as_ref()
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                let ch = usize::from(layer.channels.max(1));
                let skip =
                    ((shape.start * layer.rate as f32) as usize * ch).min(layer.samples.len());
                let clip = if skip > 0 {
                    audio::Clip {
                        samples: layer.samples[skip..].into(),
                        loop_frames: None,
                        ..layer
                    }
                } else {
                    layer
                };
                longest =
                    longest.max(clip.samples.len() as f32 / ch as f32 / clip.rate.max(1) as f32);
                let start = if shape.fade_in > 0. { 0. } else { gain };
                mixer.play_panned(clip, key, start, 1., pan);
            }
            if shape.fade_in > 0. {
                mixer.fade(key, gain, shape.fade_in / 60., audio::FadeEnd::Hold);
            }
        }
        // Its fade out starts so it ends at its stop frame or its own end.
        let fade = shape.fade_out / 60.;
        let end = match shape.end {
            Some(_) => tick as f32 + (shape.end_after(speed) - fade * 60.).max(0.),
            None if fade > 0. => tick as f32 + (longest - fade).max(0.) * 60.,
            None => f32::INFINITY,
        };
        if end.is_finite() {
            game.sound_state
                .move_sound_ends
                .push((key, end as u64, fade));
        }
        game.event(
            serde_json::json!({"event":"move_sound_shaped","tick":tick,"id":id,
            "key":key,"gain":gain,"volume":shape.volume,"start":shape.start,
            "fade_in":shape.fade_in,"fade_out":shape.fade_out,
            "fade_out_at":end.is_finite().then_some(end),"seconds":longest}),
        );
    }
    if !game.sound_state.move_sound_ends.is_empty() {
        let due: Vec<(u32, u64, f32)> = game
            .sound_state
            .move_sound_ends
            .iter()
            .copied()
            .filter(|e| e.1 <= tick)
            .collect();
        game.sound_state.move_sound_ends.retain(|e| e.1 > tick);
        if let Some(output) = audio.output.as_ref()
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for (key, _, fade) in due {
                mixer.fade(key, 0., fade.max(0.02), audio::FadeEnd::Stop);
                game.event(
                    serde_json::json!({"event":"move_sound_fade_out","tick":tick,
                    "key":key,"seconds":fade}),
                );
            }
        }
    }
    // Requests an object owns, each under its own key: placed at the owner
    // (or centred without one) and followed below while they play.
    for r in std::mem::take(&mut game.sound_requests.sound_owned) {
        let Audio {
            output,
            banks,
            owned,
            ..
        } = &mut *audio;
        let resolved = match banks.request(r.id) {
            Ok(r) => r,
            Err(error) => {
                eprintln!("Sound {} failed to decode: {error}", r.id);
                None
            }
        };
        let out = match r.owner {
            Some(_) => {
                let place = listener.map_or((1., audio::spatial::centred()), |l| {
                    l.place(to_world(r.at), range)
                });
                resolved.as_ref().map(|s| s.placed(place))
            }
            None => resolved.as_ref().map(|s| (s.volume, [1., 1.])),
        };
        game.event(
            serde_json::json!({"event":"sound","tick":tick,"id":r.id,"cause":r.cause,
            "at":r.owner.map(|_| r.at),"key":r.key,"owner":r.owner.map(|o| format!("{o:?}")),
            "gain":out.map(|o| o.0),"pan":out.map(|o| o.1)}),
        );
        let (Some(output), Some(s), Some((gain, pan))) = (output.as_ref(), resolved, out) else {
            continue;
        };
        let Ok(mut mixer) = output.mixer.lock() else {
            continue;
        };
        // An owned request starts even when silent here: it may come into
        // range as its owner moves.
        let send = r.owner.is_some() && s.bus != 0 && visual::sound::bus_3d(s.bus);
        if let Some(owner) = r.owner {
            owned.insert(
                r.key,
                OwnedSound {
                    id: r.id,
                    owner,
                    link: r.link,
                    raw: s.raw,
                    music: s.music,
                    positional: s.positional(),
                    volume: s.volume,
                    start: r.at,
                    moved: false,
                },
            );
        }
        for layer in s.layers {
            if send {
                mixer.play_reverberant(layer, r.key, gain, 1., pan);
            } else {
                mixer.play_panned(layer, r.key, gain, 1., pan);
            }
        }
    }
    // The room reverb's level (FUN_140137c00) and the spot sounds.
    if let Some(output) = audio.output.as_ref()
        && let Ok(mut mixer) = output.mixer.lock()
    {
        mixer.set_reverb(game.sound_state.reverb_wet);
    }
    if let Some(l) = listener.as_ref()
        && !game.sound_requests.spots.is_empty()
    {
        let (start, stop) = spot_sounds::step(&mut game.sound_requests.spots, l);
        let Audio { output, banks, .. } = &mut *audio;
        for (i, at) in start {
            let id = game.sound_requests.spots[i].sound;
            let key = spot_sounds::SPOT_KEY | i as u32;
            let Ok(Some(r)) = banks.request(id) else {
                continue;
            };
            let (gain, pan) = r.placed(l.place(at, range));
            game.sound_requests.spots[i].follow = Some((r.raw, r.music));
            let polygon = game.sound_requests.spots[i].polygon;
            game.event(serde_json::json!({"event":"spot_sound","tick":tick,"id":id,
                "polygon":polygon,"at":at,"gain":gain,"pan":pan}));
            if let Some(output) = output.as_ref()
                && let Ok(mut mixer) = output.mixer.lock()
            {
                for layer in r.layers {
                    mixer.play_reverberant(layer, key, gain, 1., pan);
                }
            }
        }
        if let Some(output) = output.as_ref()
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for i in stop {
                mixer.stop(spot_sounds::SPOT_KEY | i as u32);
                let polygon = game.sound_requests.spots[i].polygon;
                game.event(serde_json::json!({"event":"spot_sound_stop","tick":tick,
                    "polygon":polygon}));
            }
            // A playing spot is heard from its fixed place as the camera
            // moves (the LayoutManager's per-VSYNC distance and pan).
            for (i, s) in game.sound_requests.spots.iter().enumerate() {
                if let (spot_sounds::State::Playing(at), Some((raw, music))) = (&s.state, s.follow)
                {
                    let (v, pan) = l.place(*at, range);
                    let gain = audio::spatial::curve(raw * v, music);
                    mixer.place(spot_sounds::SPOT_KEY | i as u32, gain, pan);
                }
            }
        }
    }
    // A playing request follows its effect (FUN_1401deee0 every frame;
    // FUN_1401374e0 then moves the voice).
    let follow = std::mem::take(&mut game.sound_state.sound_follow);
    let mute = std::mem::take(&mut game.sound_state.sound_mute);
    let Audio {
        output,
        placed,
        owned,
        ..
    } = &mut *audio;
    if let Some(output) = output.as_ref()
        && let Ok(mut mixer) = output.mixer.lock()
    {
        placed.retain(|id, _| mixer.playing(*id));
        // FUN_1403c73c0 at the end of each object's update: motion-sound
        // slots whose own request has ended are freed (this tick's starts
        // count as live).
        for slots in game.sound_requests.motion_sounds.values_mut() {
            slots.refresh(|key| mixer.playing(key));
        }
        // The owned requests still playing follow their owner, or are
        // muted, let go, faded or stopped (`motion_sound::step`).
        owned.retain(|key, _| mixer.playing(*key));
        let mut log = Vec::new();
        owned.retain(|&key, o| {
            // A placed request stays where it started.
            let seen = match o.link {
                motion_sound::Link::Placed => motion_sound::Seen::Here {
                    at: o.start,
                    stopped: false,
                },
                _ => sound_owner_seen(&game, o.owner),
            };
            match motion_sound::step(o.link, seen) {
                motion_sound::Step::Move(at) => {
                    let (gain, pan) = if o.positional {
                        let (v, pan) = listener.map_or((1., audio::spatial::centred()), |l| {
                            l.place(to_world(at), range)
                        });
                        (audio::spatial::curve(o.raw * v, o.music), pan)
                    } else {
                        (o.volume, [1., 1.])
                    };
                    mixer.place(key, gain, pan);
                    let d = Vec3::from_array(at).distance(Vec3::from_array(o.start));
                    if !o.moved && d > 10. {
                        o.moved = true;
                        log.push(serde_json::json!({"event":"sound_moved","tick":tick,
                            "key":key,"id":o.id,"owner":format!("{:?}", o.owner),
                            "from":o.start,"to":at,"gain":gain,"pan":pan}));
                    }
                    true
                }
                motion_sound::Step::Mute => {
                    mixer.place(key, 0., [1., 1.]);
                    true
                }
                step => {
                    match step {
                        motion_sound::Step::Fade => {
                            mixer.fade(key, 0., motion_sound::SLOT_FADE, audio::FadeEnd::Stop)
                        }
                        motion_sound::Step::Stop => mixer.stop(key),
                        _ => {}
                    }
                    log.push(serde_json::json!({"event":"sound_owner_left","tick":tick,
                        "key":key,"id":o.id,"owner":format!("{:?}", o.owner),
                        "step":format!("{step:?}")}));
                    false
                }
            }
        });
        // FUN_1401df020: a request whose effect is not drawn (or whose
        // object is stopped) is muted for the frame; the next move clears
        // it (FUN_1401deee0).
        for id in mute {
            mixer.mute(id, true);
        }
        for (id, at) in follow {
            mixer.mute(id, false);
            let Some(&(raw, music, positional)) = placed.get(&id) else {
                continue;
            };
            if !positional {
                continue;
            }
            let (v, pan) = listener.map_or((1., audio::spatial::centred()), |l| {
                l.place(to_world(at), range)
            });
            mixer.place(id, audio::spatial::curve(raw * v, music), pan);
        }
        for v in log {
            game.event(v);
        }
    } else {
        // No output: nothing plays on, so every slot frees.
        for slots in game.sound_requests.motion_sounds.values_mut() {
            slots.refresh(|_| false);
        }
        owned.clear();
    }
}
