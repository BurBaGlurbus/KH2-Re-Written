//! A mod's made cutscene that plays when the player enters a room
//! (`creator::scene::Plays::enter`, `crate::mods::scenes`): on the room's
//! arrival the event player starts with the scene (`--made`) on the room's
//! hand-off save and gives the room back in place when it ends, Sora where
//! he stood (`--story-resume`, with no end signal: a made scene is none of
//! the area's own events). A scene with a `from` room plays only when the
//! player comes from that room. A scene marked `once` plays the first time only;
//! what has played is kept beside the mods' own choices
//! (`made-scenes-played.json` in `mods::state_dir`), for the install and
//! not for each save. [rewrite design: the original has no made scenes]
use super::camp_menu::CampRes;
use super::room_area::AreaRes;
use super::room_state::Game;
use super::{game_save, story_events};
use bevy::prelude::*;
use save::slots::field;

/// What has played, by scene key.
const PLAYED: &str = "made-scenes-played.json";

fn played() -> Vec<String> {
    std::fs::read(crate::mods::state_dir().join(PLAYED))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn note_played(key: &str) {
    let mut list = played();
    if !list.iter().any(|k| k == key) {
        list.push(key.to_owned());
        let dir = crate::mods::state_dir();
        let _ = std::fs::create_dir_all(&dir);
        let next = dir.join(format!("{PLAYED}.new"));
        if std::fs::write(&next, serde_json::to_vec_pretty(&list).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(next, dir.join(PLAYED));
        }
    }
}

/// Once per arrival, when the area is up: a made scene for this room plays.
pub fn tick(
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    camp: Option<Res<CampRes>>,
    mut arrived: Local<Option<u32>>,
) {
    let (Some(a), Some(camp)) = (area, camp) else {
        return;
    };
    if a.transition.is_some() || a.pending.is_some() || *arrived == Some(a.loads) {
        return;
    }
    *arrived = Some(a.loads);
    // Back from a scene that gave the room back in place: the story's
    // events take that over when they run; otherwise Sora stands where he
    // was, and nothing plays on this arrival.
    if game.world_signals.story_resume.is_some() {
        if !story_events::enabled()
            && let Some((position, yaw, _)) = game.world_signals.story_resume.take()
        {
            game.sora.player.position = position;
            game.sora.player.yaw = yaw;
        }
        return;
    }
    let (world, number) = (a.current.world, a.current.area);
    let done = played();
    let came_from = a.came_from;
    let Some(scene) = crate::mods::scenes::entering(world, number)
        .into_iter()
        .filter(|s| {
            // Only from its `from` room, when it names one.
            s.plays
                .enter
                .as_ref()
                .and_then(|e| e.from.as_ref())
                .is_none_or(|f| {
                    f.world_number()
                        .zip(came_from)
                        .is_some_and(|(w, c)| c == (w, f.area))
                })
        })
        .find(|s| !(s.plays.enter.as_ref().is_some_and(|e| e.once) && done.contains(&s.key)))
    else {
        return;
    };
    let tick = game.tick;
    // The room comes back at the entrance Sora came in by (its camera and
    // his place there; `--resume` then puts him where he stood): at
    // entrance 0 the field camera had to cross the room to find him.
    let entrance = a.current.state.entrance;
    let mut image = game_save::capture(&game, &camp, Some(&*a));
    image.set_u8(field::WORLD, world);
    image.set_u8(field::AREA, number);
    image.set_u8(field::ENTRANCE, entrance);
    image.seal();
    let args = game.save.args.clone();
    let code = ::area::progress::world_code(world);
    let config = code.zip(args.get(2)).and_then(|(code, arena)| {
        crate::launcher::landing_room_config(
            arena,
            code,
            number,
            entrance,
            Some(a.current.programs),
            &[],
        )
        .map_err(|e| eprintln!("The room could not be given back after the scene: {e}"))
        .ok()
    });
    let p = game.sora.player.position;
    let resume = (p, game.sora.player.yaw, false);
    // An unattended run stops at the hand-over, as the story's events do.
    let started = (game.unattended.autoplay.is_none() || crate::save_files::chain_test())
        && crate::save_files::write_handoff(&image).is_ok()
        && match (args.first(), args.get(1), &config) {
            (Some(root), Some(manifest), Some(config)) => {
                use crate::cutscene::EventOptions;
                crate::save_files::start_part(crate::host::Request::Event(EventOptions {
                    made: Some(scene.key.clone()),
                    party_save: true,
                    then_room: Some(config.clone()),
                    resume: Some(resume),
                    ..EventOptions::new(root.clone(), manifest.clone())
                }))
            }
            _ => false,
        };
    if started {
        if scene.plays.enter.as_ref().is_some_and(|e| e.once) {
            note_played(&scene.key);
        }
        game.limits.limit = Some(tick);
        // For code mods (host API 1.15): a made scene began.
        crate::mods::code::scene_began(None, crate::mods::code::SceneName::MADE);
    }
    game.event(serde_json::json!({"event":"made_scene_enter","tick":tick,
        "scene":scene.key,"world":world,"area":number,"started":started,
        "resume":super::story_events::resume_arg(resume)}));
}
