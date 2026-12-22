//! Field and battle music: the area's tracks, the battle switch by enemy
//! distance and the fades between them.

use super::enemy_gallery;
use super::game_over::GameOverRes;
use super::room_area::AreaRes;
use super::room_sound::Audio;
use super::room_state::Game;
use bevy::prelude::*;
use player::shadow;
use visual::sound;

/// Applies an area's music change: slots whose track changed fade out over
/// one second and the new track decodes in the background.
pub fn area_music(
    area: Option<ResMut<AreaRes>>,
    music: Option<ResMut<MusicRes>>,
    audio: Res<Audio>,
) {
    let (Some(mut area), Some(mut m)) = (area, music) else {
        return;
    };
    let Some(change) = area.music.take() else {
        return;
    };
    m.one_track = change.pair[0] != 0 && change.pair[0] == change.pair[1];
    for (k, slot) in change.slots.into_iter().enumerate() {
        let Some(slot) = slot else { continue };
        if let Some(output) = &audio.output
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.fade(MUSIC_KEYS[k], 0., 1., audio::FadeEnd::Stop);
        }
        m.clips[k] = None;
        m.pending[k] = slot.map(sound::decode_music_in_background);
        if k == 0 {
            m.started = false;
        }
    }
}

/// Field (slot 0) and battle (slot 1) music (FUN_140155840 / FUN_140155c30)
/// and the battle state (FUN_1403ab6f0, DAT_142a11404) driving the switch.
#[derive(Resource)]
pub struct MusicRes {
    pub pending: [Option<sound::MusicSlot>; 2],
    pub clips: [Option<sound::Music>; 2],
    pub started: bool,
    pub battle: bool,
    pub counter: u32,
    pub since_reset: u32,
    /// The area's field and battle tracks are one (hb01 under program 75:
    /// 188/188): the manager plays slot 0 and never switches (bgm-input
    /// A4.3 `switchOn` = 0).
    pub one_track: bool,
}

pub const MUSIC_KEYS: [u32; 2] = [9_000_000, 9_000_001];

/// BGM slot level 0x3000 / 16383.
pub const BGM_LEVEL: f32 = 0x3000 as f32 / 16383.;

/// Fade units are 1/240 s: 0xf0 = 1 s, 0x1e0 = 2 s, 0x2d0 = 3 s.
pub const BATTLE_IN: f32 = 1.;

pub const FIELD_PAUSE: f32 = 2.;

pub const BATTLE_OUT: f32 = 3.;

pub const FIELD_RESUME: f32 = 2.;

/// Sora's fall: the game-over task (FUN_1403fc7a0 -> FUN_140155800 ->
/// FUN_1401dc100(0x3c0)) fades both BGM slots to 0 over 0x3c0 units, 4 s
/// (FUN_1401df310: units / 240 * 1000 ms), and stops them. The ramp is
/// straight (DynamicValue FUN_1400861a0 with curve bits 0, read by
/// FUN_140086260) and music takes no volume curve (FUN_14007aab0).
pub const DEATH_FADE: f32 = 0x3c0 as f32 / 240.;

/// Battle when an enemy is within this horizontal distance; switch after
/// the target differs 45 frames (to battle) or 120 (to field), at once
/// in the first 30 frames after a reset.
pub const BATTLE_DISTANCE: f32 = 1200.;

/// FUN_1403ab6f0's target for the battle state DAT_142a11404: the room's
/// Shadow, or any battle actor (FUN_1403db9d0's enemy list) that is a
/// boss or a team-2 enemy within [`BATTLE_DISTANCE`]. The music and the
/// Drive gauge read the same state.
pub fn battle_target(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> bool {
    // FUN_1403d8ad0: a party limit is running (DAT_142a24cc0, the limit
    // manager's current limit, which FUN_1403d8a90 clears): the battle
    // state holds whatever the enemies do. So does FUN_1403c5bd0: the
    // running act scripts' list (DAT_142a23a70, FUN_1403c5170 adds a
    // special's act, FUN_1403c55f0 drops finished ones, FUN_1403c5440
    // empties it) holds one whose owner (+0x60) is a live party member
    // (+0x6c8 bit 14, not bit 22).
    if game.limits.party_limit.is_some() || game.party.iter().any(|m| m.follower.act_running()) {
        return true;
    }
    let p = game.sora.player.position;
    let room_enemy = game.enemy.as_ref().is_some_and(|rt| {
        let e = rt.enemy.position;
        rt.enabled
            && !matches!(
                rt.enemy.current_act(),
                Some(shadow::ActKind::Leave | shadow::ActKind::Dead)
            )
            && ((e[0] - p[0]).powi(2) + (e[2] - p[2]).powi(2)).sqrt() < BATTLE_DISTANCE
    });
    room_enemy
        || gallery.actors.iter().any(|a| {
            a.battle.as_ref().is_some_and(|b| {
                let character = gallery.catalog.entries[a.entry].character;
                b.brain.keeps_battle(character, p, BATTLE_DISTANCE)
            }) || a
                .drawn_fight
                .as_ref()
                .is_some_and(|f| f.keeps_battle(a.position, p, BATTLE_DISTANCE))
        })
}

pub fn music_tick(
    music: Option<ResMut<MusicRes>>,
    mut game: ResMut<Game>,
    audio: Res<Audio>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    area: Option<Res<AreaRes>>,
    game_over: Option<Res<GameOverRes>>,
    mut fell: Local<bool>,
) {
    let Some(mut m) = music else { return };
    let m = &mut *m;
    let tick = game.tick;
    for k in 0..2 {
        if let Some(slot) = &m.pending[k]
            && let Some(result) = slot.lock().ok().and_then(|mut r| r.take())
        {
            m.pending[k] = None;
            match result {
                Ok(music) => {
                    game.event(serde_json::json!({"event":"music_decoded","slot":k,"tick":tick,"stats":music.stats}));
                    m.clips[k] = Some(music);
                }
                Err(e) => game.event(
                    serde_json::json!({"event":"music_failed","slot":k,"tick":tick,"error":e}),
                ),
            }
        }
    }
    let Some(output) = &audio.output else { return };
    // Something else has the voices.
    if game.menu_asks.music_held {
        return;
    }
    // Sora's game over: the music fades out once and the manager is off
    // (FUN_140155800 clears DAT_140abad18) until the game over ends.
    if game_over.as_ref().is_some_and(|g| g.rt.is_some()) {
        if !*fell {
            *fell = true;
            if let Ok(mut mixer) = output.mixer.lock() {
                for key in MUSIC_KEYS {
                    mixer.fade(key, 0., DEATH_FADE, audio::FadeEnd::Stop);
                }
            }
            game.event(
                serde_json::json!({"event":"bgm_death_fade","tick":tick,"seconds":DEATH_FADE}),
            );
        }
        return;
    }
    if std::mem::take(&mut *fell) {
        // FUN_140155790 (Reraise, Mickey; a Continue reloads the room): the
        // field track starts again from its top at 0x3000 (FUN_1401dc2c0)
        // in field state. [inferred: the restart waits for the game over's
        // end here]
        crate::field_music::forget();
        m.started = false;
        m.battle = false;
        m.counter = 0;
        m.since_reset = 0;
        game.event(serde_json::json!({"event":"bgm_after_game_over","tick":tick}));
    }
    // The area's field track number (its pair's first).
    let field_track = area.as_ref().and_then(|a| {
        a.source.field_track(
            a.current.world,
            a.current.area,
            (a.current.world, a.current.area),
        )
    });
    // Room entry: the field track at full level, no fade.
    if !m.started
        && let Some(field) = &m.clips[0]
    {
        // The field track an event was playing goes on from where it was
        // (`crate::field_music`).
        let resumed = field_track.and_then(crate::field_music::resume);
        if let Ok(mut mixer) = output.mixer.lock() {
            mixer.play(
                field.clip.clone(),
                MUSIC_KEYS[0],
                BGM_LEVEL * field.volume,
                1.,
            );
            if let Some(seconds) = resumed {
                mixer.seek_seconds(MUSIC_KEYS[0], seconds);
            }
        }
        m.started = true;
        game.event(serde_json::json!({"event":"bgm_start","slot":0,"tick":tick,
            "track":field_track,"resumed_at":resumed}));
    } else if m.started
        && let Some(track) = field_track
        && let Ok(mixer) = output.mixer.lock()
        && let Some(seconds) = mixer.position_seconds(MUSIC_KEYS[0])
    {
        // Where the field track is, for an event that starts under it.
        crate::field_music::note(track, seconds);
    }
    // One track for field and battle: nothing switches. A forced battle
    // style (a mission's record flag bit 0, DAT_142a11404 = 2) also keeps
    // FUN_1403ab6f0 from changing the state.
    if m.one_track || game.battle_rules.battle_style == 2 {
        return;
    }
    // FUN_1403ab6f0: the target state and its hysteresis.
    let target = battle_target(&game, &gallery);
    m.since_reset = m.since_reset.saturating_add(1);
    if target != m.battle {
        m.counter += 1;
        let need = if target { 45 } else { 120 };
        // A track still decoding holds the switch until it is ready (the
        // state is not taken without its music).
        if (m.since_reset <= 30 || m.counter >= need)
            && let (Some(field), Some(battle)) = (&m.clips[0], &m.clips[1])
        {
            m.battle = target;
            m.counter = 0;
            if let Ok(mut mixer) = output.mixer.lock() {
                if target {
                    mixer.fade(MUSIC_KEYS[0], 0., FIELD_PAUSE, audio::FadeEnd::Pause);
                    mixer.stop(MUSIC_KEYS[1]);
                    mixer.play(battle.clip.clone(), MUSIC_KEYS[1], 0., 1.);
                    mixer.fade(
                        MUSIC_KEYS[1],
                        BGM_LEVEL * battle.volume,
                        BATTLE_IN,
                        audio::FadeEnd::Hold,
                    );
                } else {
                    mixer.fade(MUSIC_KEYS[1], 0., BATTLE_OUT, audio::FadeEnd::Stop);
                    mixer.resume(MUSIC_KEYS[0], BGM_LEVEL * field.volume, FIELD_RESUME);
                }
            }
            game.event(serde_json::json!({"event":"battle_music","tick":tick,"battle":target}));
        }
    } else {
        m.counter = 0;
    }
}

/// A code mod holds the field's music silent (`game_music_hold`, host API
/// 1.14): both tracks fade out and wait where they were while the manager
/// above stands still; when the mod lets go, turns off or the mods stop,
/// the track of the state the manager was in comes back from there.
/// [rewrite design: the original has no mods]
pub fn mod_hold(
    hooks: Res<super::mod_hooks::ModHooks>,
    music: Option<Res<MusicRes>>,
    mut game: ResMut<Game>,
    audio: Res<Audio>,
) {
    let want = hooks.music_hold;
    if want.is_some() == game.menu_asks.music_held {
        return;
    }
    let Some(output) = &audio.output else { return };
    let Ok(mut mixer) = output.mixer.lock() else {
        return;
    };
    match want {
        Some(fade) => {
            let seconds = (f32::from(fade) / 60.).max(1. / 60.);
            for key in MUSIC_KEYS {
                mixer.fade(key, 0., seconds, audio::FadeEnd::Pause);
            }
            game.menu_asks.music_held = true;
        }
        None => {
            game.menu_asks.music_held = false;
            let seconds = (f32::from(hooks.music_release) / 60.).max(1. / 60.);
            if let Some(m) = music.as_deref().filter(|m| m.started) {
                let k = usize::from(m.battle);
                if let Some(track) = &m.clips[k] {
                    mixer.resume(MUSIC_KEYS[k], BGM_LEVEL * track.volume, seconds);
                }
                if !m.battle {
                    mixer.stop(MUSIC_KEYS[1]);
                }
            }
        }
    }
}
