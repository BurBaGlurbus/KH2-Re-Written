//! What a long session keeps: a census of everything that can grow (one
//! `census` line in the run's log every few seconds), so a long run shows
//! whether anything grows without bound.
use super::extension::hooks;
use super::room_area::AreaRes;
use super::room_effects::Effects;
use super::room_music::MUSIC_KEYS;
use super::room_sound::{AMBIENT_KEY, Audio, SE_LOW_HP};
use super::room_state::Game;
use super::{drive_fx, drive_room, enemy_gallery, rival, spell_fx};
use bevy::ecs::entity::Entities;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::sync::Arc;
use visual::area_fog::FogMaterial;
use visual::effect_draw::EffectMaterial;

/// Real seconds between census lines.
const CENSUS_EVERY: f64 = 5.;

/// How many of one effect presenter's things are alive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FxCount {
    pub running: usize,
    pub spawned: usize,
    pub models: usize,
    pub materials: usize,
    pub pages: usize,
    pub dpds: usize,
    pub batches: usize,
    pub parts: usize,
}

impl FxCount {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({"running":self.running,"spawned":self.spawned,"models":self.models,
            "materials":self.materials,"pages":self.pages,"dpds":self.dpds,
            "batches":self.batches,"parts":self.parts})
    }
}

/// The resources the census reads.
#[derive(SystemParam)]
pub struct Census<'w> {
    meshes: Res<'w, Assets<Mesh>>,
    images: Res<'w, Assets<Image>>,
    fog: Res<'w, Assets<FogMaterial>>,
    effect_materials: Res<'w, Assets<EffectMaterial>>,
    standard: Res<'w, Assets<StandardMaterial>>,
    drive: Res<'w, drive_fx::DriveFx>,
    spell: Res<'w, spell_fx::SpellFx>,
    effects: Res<'w, Effects>,
    audio: Res<'w, Audio>,
    gallery: Res<'w, enemy_gallery::EnemyGallery>,
    area: Option<Res<'w, AreaRes>>,
}

/// One Sora's Drive state, for the census.
fn sora_line(slot: u8, drive: Option<&drive_room::DriveRt>) -> serde_json::Value {
    let Some(d) = drive else {
        return serde_json::json!({"slot":slot});
    };
    serde_json::json!({"slot":slot,"form":d.form,"shown":d.shown,"active":d.active,
        "change":d.change.is_some(),"after":d.afterimage(),"overlay":d.overlay,
        "bullets":d.bullets.len(),"requests":d.fx_requests.len()})
}

/// The effect textures' bytes: the remaster pages every loaded container
/// holds, and the presenters' page images in main memory and as texels.
fn effect_memory(census: &Census) -> serde_json::Value {
    let (spell_cpu, spell_texels) = census.spell.pages().bytes(&census.images);
    let (drive_cpu, drive_texels) = census.drive.pages().bytes(&census.images);
    let (decodes, decode_max_us) = data::object_effect::hd_decodes();
    let (held, texels) = data::object_effect::hd_bytes_held();
    serde_json::json!({"hd_pages":held,"hd_page_texels":texels,
        "hd_decodes":decodes,"hd_decode_max_us":decode_max_us,
        "page_images":spell_cpu + drive_cpu,"page_texels":spell_texels + drive_texels})
}

/// Writes a `census` line every few seconds of real time.
pub fn census(
    census: Census,
    entities: &Entities,
    real: Res<Time<Real>>,
    mut game: ResMut<Game>,
    mut next: Local<f64>,
) {
    let now = real.elapsed_secs_f64();
    if now < *next || game.log.is_none() {
        return;
    }
    *next = now + CENSUS_EVERY;
    let (banks, bank_bytes, clips, clip_bytes) = census.audio.banks.census();
    let mixer = census
        .audio
        .output
        .as_ref()
        .and_then(|o| o.mixer.lock().ok().map(|m| m.census()));
    let voices = mixer.as_ref().map(|m| m.voices);
    let mut soras = vec![sora_line(game.local_slot, game.drive.as_ref())];
    soras.extend(
        game.rivals
            .iter()
            .map(|r| sora_line(r.slot, r.own.drive.as_ref())),
    );
    let net = (hooks().census)(&game);
    let assets = serde_json::json!({"meshes":census.meshes.len(),"images":census.images.len(),
        "fog_materials":census.fog.len(),"effect_materials":census.effect_materials.len(),
        "standard_materials":census.standard.len()});
    let effects = serde_json::json!({"drive":census.drive.count().json(),
        "owners":census.drive.owners(),"spell":census.spell.count().json(),
        "legacy":census.effects.running.len(),"enemy_paxes":census.effects.enemy_paxes.len(),
        "enemy_banks":census.effects.enemy_banks.len(),
        "memory":effect_memory(&census)});
    let sound = serde_json::json!({"banks":banks,"bank_bytes":bank_bytes,"clips":clips,
        "clip_bytes":clip_bytes,"voices":voices,
        "loops":mixer.as_ref().map(|m| m.loops),"paused":mixer.as_ref().map(|m| m.paused),
        "muted":mixer.as_ref().map(|m| m.muted),"silent":mixer.as_ref().map(|m| m.silent),
        "loop_keys":mixer.as_ref().map(|m| m.loop_keys.clone()),
        "placed":census.audio.placed.len(),"owned":census.audio.owned.len(),
        "ambient":census.audio.ambient,
        "main_decodes":census.audio.banks.main_decodes(),
        "read_ahead":crate::area::read_ahead::held()});
    let place = serde_json::json!({"actors":census.gallery.actors.len(),
        "actor_garbage":census.gallery.garbage_len(),
        "npc_kinds":census.area.as_ref().map(|a| a.source.kinds.len()),
        "npcs":census.area.as_ref().map(|a| a.current.npcs.len()),
        "world":census.area.as_ref().map(|a| a.current.world),
        "area":census.area.as_ref().map(|a| a.current.area)});
    let maps = serde_json::json!({"victim_hits":game.hit_state.victim_hits.len(),
        "actor_poses":game.actor_state.actor_poses.len(),"actor_bones":game.actor_state.actor_bones.len(),
        "actor_scan":game.actor_state.actor_scan.len(),"voice_slots":game.sound_requests.enemy_voice_slots.len(),
        "fx_live":game.fx_state.fx_live.len(),"motion_sounds":game.sound_requests.motion_sounds.len(),
        "actor_held":game.actor_held.len(),"actor_centres":game.actor_state.actor_centres.len(),
        "actor_stopped":game.sound_state.actor_stopped.len(),"party_voices":game.sound_state.party_voices.len(),
        "mission_damage_seen":game.mission_state.mission_damage_seen.len(),
        "voice_banks":game.sound_requests.enemy_voice_banks.len(),
        "reflected":game.magic.as_ref().map(|m| m.reflected.len()),
        "spells":game.magic.as_ref().map(|m| m.spells.len()),
        "enemy_seen":game.enemy.as_ref().map(|r| r.instance_seen.len()),
        "enemy_previous":game.enemy.as_ref().map(|r| r.previous.len() + r.claw_previous.len())});
    let queues = serde_json::json!({"sound":game.sound_requests.sound_queue.len(),
        "sound_stops":game.sound_state.sound_stops.len(),"loop_stops":game.sound_state.loop_stops.len(),"fx":game.fx_state.fx_queue.len(),
        "styled":game.fx_state.fx_styled.len(),"calls":game.fx_state.fx_calls.len(),
        "release":game.fx_state.fx_release.len(),"effects":game.fx_state.effect_queue.len(),
        "party_items":game.party_state.party_items.len()});
    let line = serde_json::json!({"event":"census","tick":game.tick,"seconds":now,
        "entities":entities.count_spawned(),"assets":assets,"effects":effects,"sound":sound,
        "place":place,"maps":maps,"queues":queues,"soras":soras,"net":net});
    game.event(line);
}

/// What a cleanup is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// A duel round was decided: the result holds on screen.
    RoundEnd,
    /// The next round's (or the next match's) countdown begins.
    RoundStart,
    /// The match is over, or its session went.
    MatchEnd,
    /// A new area was loaded.
    RoomChange,
    /// Every `SWEEP_TICKS` of field time: caches let go of what nothing
    /// holds and the ceilings are applied, with nothing that plays or shows
    /// ended (a room left for long has no door to clean up at).
    Sweep,
}

/// What each scope ends; all of it data, so the table says what a round's
/// end does.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Policy {
    /// The Soras' effects and spells end and loops nothing holds fade; off,
    /// nothing running is touched.
    ends: bool,
    /// The Soras' elements end over this many event frames (0: at once).
    fade: f32,
    /// Forms end on the instance that simulates them; off, a form's own
    /// effects stay on Sora with it.
    forms: bool,
    /// Effects queued but not started are dropped.
    queues: bool,
    /// The battle actors' per-actor maps are forgotten.
    actors: bool,
    /// Caches let go of what nothing else holds.
    caches: bool,
}

const fn policy(scope: Scope) -> Policy {
    match scope {
        Scope::RoundEnd => Policy {
            ends: true,
            fade: FIGHTER_FADE,
            forms: true,
            queues: false,
            actors: false,
            caches: false,
        },
        Scope::RoundStart => Policy {
            ends: true,
            fade: 0.,
            forms: true,
            queues: true,
            actors: false,
            caches: true,
        },
        Scope::MatchEnd => Policy {
            ends: true,
            fade: FIGHTER_FADE,
            forms: true,
            queues: false,
            actors: false,
            caches: true,
        },
        // A form stays through a door (the owner's rule, 2026-10-30); what it
        // left in the old room does not.
        Scope::RoomChange => Policy {
            ends: true,
            fade: 0.,
            forms: false,
            queues: true,
            actors: true,
            caches: true,
        },
        Scope::Sweep => Policy {
            ends: false,
            fade: 0.,
            forms: false,
            queues: false,
            actors: false,
            caches: true,
        },
    }
}

/// Field ticks between sweeps (one minute).
pub const SWEEP_TICKS: u64 = 3600;

/// A round's leftovers fade quickly (event frames: two ticks each).
const FIGHTER_FADE: f32 = 8.;
/// Looping sounds nothing holds fade over this (seconds).
const LOOP_FADE: f32 = 0.25;
/// The ceiling on one presenter's running elements (the unattended soaks
/// peak near 20) and on the meshes it draws them with (they peak near 15).
pub const MAX_RUNNING: usize = 512;
pub const MAX_EFFECT_ENTITIES: usize = 256;
/// The ceiling on a request queue that is emptied every tick the field runs;
/// past it (a field held for long) the oldest requests go.
pub const MAX_QUEUE: usize = 1024;
/// Per-actor and per-attack maps are forgotten past this many entries.
const MAX_MAP: usize = 4096;
/// Decoded sounds kept past a cleanup (the soaks reach about 40 MiB).
const MAX_CLIP_BYTES: usize = 256 << 20;

/// What a presenter's caches let go of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Released {
    pub dpds: usize,
    pub pages: usize,
    pub materials: usize,
    pub models: usize,
}

/// Takes the DPDs only this list still holds out of it; returns their
/// addresses, the caches' keys.
pub fn stale_dpds(dpds: &mut Vec<Arc<data::object_effect::Dpd>>) -> Vec<usize> {
    let mut stale = Vec::new();
    dpds.retain(|d| {
        let only = Arc::strong_count(d) == 1;
        if only {
            stale.push(Arc::as_ptr(d) as usize);
        }
        !only
    });
    stale
}

/// The sounds of the elements that just finished (`ended`) that no running
/// element still follows (`followed`) go on `stops`, once each: their loops
/// end with them.
pub fn end_element_loops(ended: Vec<u32>, followed: impl Fn(u32) -> bool, stops: &mut Vec<u32>) {
    for id in ended {
        if !followed(id) && !stops.contains(&id) {
            stops.push(id);
        }
    }
}

/// Past `max` the oldest entries go; returns how many.
pub fn cap<T>(queue: &mut Vec<T>, max: usize) -> usize {
    let over = queue.len().saturating_sub(max);
    queue.drain(..over);
    over
}

/// Runs `f` on each Sora in turn, his state swapped in.
pub fn each_sora(game: &mut Game, mut f: impl FnMut(&mut Game)) {
    f(game);
    let mut rivals = std::mem::take(&mut game.rivals);
    for r in &mut rivals {
        rival::swap(game, r);
        f(game);
        rival::swap(game, r);
    }
    game.rivals = rivals;
}

/// The queues' ceilings, every frame; returns how many requests went.
fn cap_queues(game: &mut Game) -> usize {
    let over = cap(&mut game.sound_requests.sound_queue, MAX_QUEUE)
        + cap(&mut game.sound_state.sound_stops, MAX_QUEUE)
        + cap(&mut game.sound_state.loop_stops, MAX_QUEUE)
        + cap(&mut game.fx_state.fx_queue, MAX_QUEUE)
        + cap(&mut game.fx_state.fx_styled, MAX_QUEUE)
        + cap(&mut game.fx_state.fx_calls, MAX_QUEUE)
        + cap(&mut game.fx_state.fx_release, MAX_QUEUE)
        + cap(&mut game.fx_state.fx_clear_map, MAX_QUEUE)
        + cap(&mut game.fx_state.effect_queue, MAX_QUEUE)
        + cap(&mut game.party_state.party_items, MAX_QUEUE);
    if let Some(rt) = game.enemy.as_mut()
        && rt.previous.len() + rt.claw_previous.len() > MAX_MAP
    {
        rt.previous.clear();
        rt.claw_previous.clear();
    }
    if game.hit_state.victim_hits.len() > MAX_MAP {
        game.hit_state.victim_hits.clear();
    }
    over
}

/// The central pass: the ceilings every frame, then the cleanups asked for,
/// one `cleanup` line each.
#[allow(clippy::too_many_arguments)]
pub fn run(
    mut game: ResMut<Game>,
    mut drive: ResMut<drive_fx::DriveFx>,
    mut spell: ResMut<spell_fx::SpellFx>,
    mut legacy: ResMut<Effects>,
    mut audio: ResMut<Audio>,
    mut evicted: Local<usize>,
    mut swept: Local<u64>,
) {
    let game = &mut *game;
    *evicted += cap_queues(game);
    *evicted += cap(&mut legacy.running, MAX_RUNNING);
    // A door's cleanup restarts the clock.
    if game.fx_state.cleanups.contains(&Scope::RoomChange) || game.tick < *swept {
        *swept = game.tick;
    } else if game.tick >= *swept + SWEEP_TICKS {
        *swept = game.tick;
        if game.fx_state.cleanups.is_empty() {
            game.fx_state.cleanups.push(Scope::Sweep);
        }
    }
    if game.fx_state.cleanups.is_empty() {
        return;
    }
    for scope in std::mem::take(&mut game.fx_state.cleanups) {
        let started = std::time::Instant::now();
        let plan = policy(scope);
        let mut forms = 0;
        if !game.replica && plan.ends {
            each_sora(game, |g| {
                if plan.forms {
                    forms +=
                        usize::from(g.drive.as_ref().is_some_and(|d| d.shown != 0 || d.active));
                    drive_room::end_form(g);
                } else if let Some(d) = g.drive.as_mut() {
                    d.end_shots();
                }
                if let Some(m) = g.magic.as_mut() {
                    m.end_spells();
                }
            });
        }
        // The kit whose elements stay bound to Sora through a door.
        let kept = (!plan.forms)
            .then(|| game.drive.as_ref().map(|d| d.shown))
            .flatten()
            .filter(|&shown| shown != 0);
        let (mut drive_fx, mut spell_fx, mut legacy_fx, mut loops) = (0, 0, 0, 0);
        if plan.ends {
            let mut stops = std::mem::take(&mut game.sound_state.sound_stops);
            drive_fx = drive.end_fighters(plan.fade, &mut stops, kept);
            game.sound_state.sound_stops = stops;
            spell_fx = spell.end_all(plan.fade);
            legacy_fx = legacy.running.len();
            for r in &mut legacy.running {
                r.instance.fade_out(plan.fade);
            }
            let held = drive.held_sounds();
            loops = audio.output.as_ref().map_or(0, |o| {
                o.mixer.lock().map_or(0, |mut m| {
                    m.stop_loops(LOOP_FADE, |key| {
                        MUSIC_KEYS.contains(&key)
                            || (hooks().keeps_loop)(key)
                            || key & AMBIENT_KEY != 0
                            || key == SE_LOW_HP
                            || held.contains(&key)
                    })
                })
            });
        }
        let mut dropped = 0;
        if plan.queues {
            dropped += game.fx_state.fx_queue.len()
                + game.fx_state.fx_styled.len()
                + game.fx_state.fx_calls.len()
                + game.fx_state.effect_queue.len();
            game.fx_state.fx_queue.clear();
            game.fx_state.fx_styled.clear();
            game.fx_state.fx_calls.clear();
            game.fx_state.effect_queue.clear();
        }
        if plan.actors {
            game.actor_state.actor_poses.clear();
            game.actor_state.actor_bones.clear();
            game.actor_state.actor_centres.clear();
            game.actor_state.actor_scan.clear();
            game.actor_held.clear();
            game.hit_state.victim_hits.clear();
            game.sound_requests.enemy_voice_slots.clear();
        }
        let (mut caches, mut clips) = (Released::default(), 0);
        if plan.caches {
            let (a, b) = (drive.release_unused(), spell.release_unused());
            caches = Released {
                dpds: a.dpds + b.dpds,
                pages: a.pages + b.pages,
                materials: a.materials + b.materials,
                models: a.models + b.models,
            };
            clips = audio.banks.trim_clips(MAX_CLIP_BYTES);
        }
        let ms = started.elapsed().as_secs_f64() * 1e3;
        info!(
            "Cleanup {scope:?}: {forms} forms, {drive_fx}+{spell_fx}+{legacy_fx} effects, \
             {loops} loops, {dropped} queued, {} containers, {} pages, {} materials, {} models, \
             {clips} clips, {} over the ceilings ({ms:.2} ms)",
            caches.dpds, caches.pages, caches.materials, caches.models, *evicted
        );
        let tick = game.tick;
        let line = serde_json::json!({"event":"cleanup","tick":tick,"scope":format!("{scope:?}"),
            "forms":forms,"drive_fx":drive_fx,"spell_fx":spell_fx,"legacy_fx":legacy_fx,
            "loops":loops,"queued":dropped,"dpds":caches.dpds,"pages":caches.pages,
            "materials":caches.materials,"models":caches.models,"clips":clips,
            "over_ceiling":*evicted,"ms":ms});
        game.event(line);
        *evicted = 0;
    }
}
