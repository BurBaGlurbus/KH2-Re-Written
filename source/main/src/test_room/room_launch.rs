//! Starting the room: command-line and launch-file arguments, preparing the
//! app (`prepare_with`), the schedule of the room's systems and `main`.

use super::camp_load::{
    ELEMENT_ITEMS, ROOM_ITEM_SLOTS, ROOM_SHORTCUTS, ROOM_STOCK, room_equipment, room_stock,
};
use super::camp_menu::{
    CampRes, JournalSheets, camp_present, camp_setup, camp_tick, field_running,
};
use super::extension::{RoomExtension, RoomSet};
use super::field_npcs::{
    NPC_TOUR_CAPTURES, NPC_TOUR_END, Shape, Talk, dissolve_present, field_npc_present,
    field_npc_spawn_new, field_npc_tick, present_npc, talk_tick,
};
use super::menu_models::menu_model_present;
use super::room_area::{
    AreaRes, RoomWorld, Transition, area_glow, area_tick, area_transition, bg_visibility,
    bob_levels, bob_present, place_banner, texa_tick, transition_time, uv_scroll_tick,
};
use super::room_camera::{camera_control, camera_input, first_person_fade};
use super::room_effects::{Effects, SparkRing, effects_tick, present_effects};
use super::room_enemy::{EnemyRuntime, present_enemy, present_spells};
use super::room_hud::{hud_present, hud_tick};
use super::room_input::{
    AUTOPLAY_CAPTURES, AUTOPLAY_END, AUTOPLAY_TALK_CAPTURES, AUTOPLAY_TALK_END, pause_for_autoplay,
    read_pad, show_devices,
};
use super::room_load::{load, read_limited};
use super::room_music::{MusicRes, area_music, music_tick};
use super::room_present::{FrameStats, finish, frame_stats, present};
use super::room_simulate::simulate;
use super::room_sound::{
    Audio, play_sounds, room_ambient, room_rate, rumble_output, step_room_bank,
};
use super::room_spawn::{Startup, setup};
use super::room_state::{CameraCollision, CameraRig, FadeRamp, Game, Tours};
use super::screen_compose::{Afterimage, afterimage, compose_2d, resize_hud, resize_scene};
use super::{
    Stage, ability_inventory, area_enemies, area_reset, boss, boss_fight, carpet_room, chest,
    cleanup, command_layout, crowd, debug_menu, deck_tour, drive_fx, drive_room, enemy_assets,
    enemy_battle, enemy_battle_tour, enemy_catalog, enemy_gallery, enemy_target, enemy_tour,
    extension, field_tutorial, fighter, game_over, game_save, gear, gear_tour, item_drop_view,
    item_room, journal_model, journal_tour, level_growth, light_cycle_race, limit_form_tour,
    limit_tour, magic_room, magic_tour, menu_friend, mickey, minigame_room, mission_choice,
    move_runner, outfit, party_anim_tour, party_camp_tour, party_change, party_hit_tour,
    party_items_tour, party_room, party_warp, perf_overlay, piece, pooh_room, prize_room,
    reaction_command, rival, room_planes, room_touch, sephiroth, settings_room, shop_room,
    skateboard_room, soak_tour, spell_fx, spot_sounds, status_forms, story_events, struggle_orbs,
    summon, summon_picture, summon_tour, tutorial_pause, unlock_all, voice_partner, wall_hit,
    world_menu_room,
};
use crate::load_timer::LoadTimer;
use bevy::app::AppExit;
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use player::follow_camera::FollowCamera;
use player::shadow::{ScriptRandom, Shadow};
use player::{Player, combat, follow_camera, magic};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use visual::controller::Pad;
use visual::fade::Fade;
use visual::pause_menu::journal;
use visual::{controller, input, pause_menu, sound};

/// Double-click launch: with no arguments, read the three required paths
/// (and optional extra options) from a private launch file outside Git.
pub fn launch_file_args(name: &str) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    #[derive(Deserialize)]
    struct Launch {
        steam_root: PathBuf,
        manifest: PathBuf,
        config: PathBuf,
        #[serde(default)]
        options: Vec<String>,
    }
    // Search next to the checkout first (`.local/test-room/launch.json`, found
    // from the executable in `target/<profile>/`), then the local data folder.
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        for up in exe.ancestors().skip(1).take(4) {
            candidates.push(up.join(format!(".local/test-room/{name}.json")));
        }
    }
    if let Some(local) = validation::host::local_data_root() {
        candidates.push(local.join(format!("KH2FinalRewrite/test-room-{name}.json")));
    }
    let path = candidates.iter().find(|p| p.is_file()).ok_or_else(|| {
        format!(
            "no arguments and no launch file; looked in: {}",
            candidates
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join("; ")
        )
    })?;
    let launch: Launch = serde_json::from_slice(&read_limited(path)?)?;
    let mut args = vec![launch.steam_root, launch.manifest, launch.config];
    args.extend(launch.options.into_iter().map(PathBuf::from));
    Ok(args)
}

/// Runs the room as the first part, with an extension's hooks and systems
/// (`RoomExtension`). The room decodes before the window opens; a hand-over
/// from it loads the next part in the same window (`crate::host`).
pub fn run(
    args: Vec<PathBuf>,
    mut extension: Option<Box<dyn RoomExtension>>,
) -> Result<AppExit, Box<dyn std::error::Error>> {
    let Some(e) = extension.as_mut() else {
        return Ok(crate::host::run_command_line("room", args)?);
    };
    let unattended = crate::host::unattended(&args);
    let (part, args) = prepare_with(args, Some(&mut *e))?;
    let boot = crate::host::Boot {
        visible: true,
        unattended,
        prepare: crate::host::prepare,
    };
    Ok(crate::host::run_prepared(part, "room", boot, |app| {
        e.build_app(app, &args)
    }))
}

/// Decodes the room a program and its options start (`room`, `talk`,
/// `play`, `tt`, `eh`; no paths: their launch files, read here).
pub fn prepare(
    kind: crate::host::RoomKind,
    options: RoomOptions,
) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    use crate::host::RoomKind;
    let options = match &options.paths {
        Some(_) => options,
        None => {
            if options != RoomOptions::default() {
                return Err("room options need the Steam root, manifest and config".into());
            }
            let args = match kind {
                RoomKind::Room => launch_file_args("launch")?,
                RoomKind::Talk => launch_file_args("launch-talk")?,
                RoomKind::Play => crate::launcher::play_args()?,
                RoomKind::Tt | RoomKind::Eh => crate::launcher::field_args(kind.program())?,
            };
            RoomOptions::from_args(&args)?
        }
    };
    let Some(paths) = options.paths.clone() else {
        return Err("the room's launch file names no paths".into());
    };
    prepare_room(options, None, paths.to_vec()).map(|(part, _)| part)
}

/// What starts a room (`room`, `talk`, `play`, `tt`, `eh`): its paths and
/// what its options ask for. Paths and plain values only: the save image
/// is read as the room decodes.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomOptions {
    /// Steam root, manifest and test-room config. None: the program's
    /// launch file, read as the room decodes.
    pub paths: Option<[PathBuf; 3]>,
    pub log_path: Option<PathBuf>,
    limit: Option<u64>,
    autoplay: Option<PathBuf>,
    show_collision: bool,
    perf_overlay: bool,
    basic_fk: bool,
    input_assign: input::Assign,
    ability_tour: bool,
    gear_tour: bool,
    gear_tour_quick: bool,
    enemy_tour: bool,
    enemy_battle_tour: bool,
    pub boss_fight: bool,
    sephiroth: bool,
    sephiroth_result: Option<PathBuf>,
    sephiroth_tour: bool,
    magic_tour: bool,
    soak: bool,
    soak_ticks: u64,
    soak_rooms: Vec<(u8, u8)>,
    soak_rooms_every: u64,
    room_survey: bool,
    survey_rooms: Vec<(u8, u8)>,
    survey_ms: u64,
    survey_settle: u64,
    party_hit_tour: bool,
    party_anim_tour: bool,
    magic_form: u8,
    growth_tour: bool,
    prize_tour: bool,
    chest_tour: bool,
    crowd_tour: bool,
    piece_tour: bool,
    npc_tour: bool,
    save_point_tour: bool,
    badge_tour: bool,
    journal_tour: bool,
    deck_tour: bool,
    summon_tour: bool,
    limit_tour: bool,
    limit_form_tour: bool,
    outfit_tour: Option<usize>,
    place_tour: bool,
    party_items_tour: bool,
    party_camp_tour: bool,
    game_over_tour: bool,
    enemy_audit: Option<PathBuf>,
    // `--load-image <file>`: start from a save image (the title's Load, tests);
    // `--save-dump <file>`: each written save also goes to a file (tests).
    pub load_image: Option<PathBuf>,
    /// `--ahead-key <key>`: a landing decoded ahead from the world map
    /// (`world_landing`): the key only tells it apart; the save's clock is
    /// read again on entry.
    pub ahead_key: Option<String>,
    pub party_notice: Option<([u8; 4], i16)>,
    pub event_skipped: bool,
    pub story_resume: Option<([f32; 3], f32, bool)>,
    save_dump: Option<PathBuf>,
    // Capture ticks replacing the unattended run's own list (research).
    capture_at: Option<Vec<u64>>,
    // `--party-styles D:G` (or D,G): the members' battle styles [tour setup].
    party_styles: Vec<u8>,
    // `--perf <new-dir>`: the per-frame record (perf-diag builds).
    #[cfg(feature = "perf-diag")]
    perf_dir: Option<PathBuf>,
    // `--uncapped` / `--frame-cap N`: no V-Sync and no limit, or a cap of N
    // frames per second, whatever the settings say (frame-rate checks).
    frame_rate: Option<Option<u16>>,
    /// `--form-moves` / `--form-moves-chain`: the magic tour's form moves
    /// only, with Combo Master for the chain.
    form_moves: bool,
    form_moves_chain: bool,
}

impl Default for RoomOptions {
    fn default() -> Self {
        Self::defaults()
    }
}

impl RoomOptions {
    /// The room of this source and test-room config, with no options.
    pub fn new(root: PathBuf, manifest: PathBuf, config: PathBuf) -> Self {
        Self {
            paths: Some([root, manifest, config]),
            ..Self::defaults()
        }
    }

    /// The room of `paths` started from a save image (a field's hand-over).
    pub fn on_save(paths: [PathBuf; 3], image: PathBuf) -> Self {
        Self {
            paths: Some(paths),
            load_image: Some(image),
            ..Self::defaults()
        }
    }

    /// `room`'s command line: `<Steam-root> <manifest> <test-room-config>`
    /// and options, or nothing (the launch file).
    pub fn from_args(args: &[PathBuf]) -> Result<Self, String> {
        if args.is_empty() {
            return Ok(Self::defaults());
        }
        let [root, manifest, config, flags @ ..] = args else {
            return Err("usage: room <Steam-root> <manifest> <test-room-config> [--log new.jsonl] [--frames N] [--autoplay <new-capture-dir> | --ability-tour <new-capture-dir> | --gear-tour <new-capture-dir> | --enemy-tour <new-capture-dir>] [--enemy-audit <new-private-report.json>] [--gamepad] [--show-collision] [--basic-fk] [--uncapped | --frame-cap N] [--perf-overlay]".into());
        };
        let mut o = Self::new(root.clone(), manifest.clone(), config.clone());
        o.add_flags(flags)?;
        Ok(o)
    }

    /// The options after the three paths. Each option sets its field; an
    /// unknown or repeated one is an error.
    pub fn add_flags(&mut self, flags: &[PathBuf]) -> Result<(), String> {
        let mut options = flags.iter();
        while let Some(option) = options.next() {
            let known = match option.to_str() {
                Some(flag) => {
                    let o = &mut *self;
                    (|| -> Result<bool, Box<dyn std::error::Error>> {
                        Ok(run_option(o, flag, &mut options)?
                            || start_option(o, flag, &mut options)?
                            || soak_option(o, flag, &mut options)?
                            || tour_option(o, flag, &mut options)?)
                    })()
                    .map_err(|e| e.to_string())?
                }
                None => false,
            };
            if !known {
                return Err("unknown/duplicate test room option".into());
            }
        }
        Ok(())
    }

    /// Unattended (captures, tours): the window stays behind the owner's.
    pub fn unattended(&self) -> bool {
        self.autoplay.is_some() || self.outfit_tour.is_some()
    }

    /// Every option at its default (none given).
    fn defaults() -> Self {
        Self {
            paths: None,
            log_path: None,
            limit: None,
            autoplay: None,
            show_collision: false,
            perf_overlay: false,
            basic_fk: false,
            input_assign: input::Assign::Auto,
            ability_tour: false,
            gear_tour: false,
            gear_tour_quick: false,
            enemy_tour: false,
            enemy_battle_tour: false,
            boss_fight: false,
            sephiroth: false,
            sephiroth_result: None,
            sephiroth_tour: false,
            magic_tour: false,
            soak: false,
            soak_ticks: soak_tour::DEFAULT_TICKS,
            soak_rooms: Vec::new(),
            soak_rooms_every: soak_tour::DEFAULT_ROOMS_EVERY,
            room_survey: false,
            survey_rooms: Vec::new(),
            survey_ms: soak_tour::DEFAULT_SURVEY_MS,
            survey_settle: soak_tour::DEFAULT_SURVEY_SETTLE,
            party_hit_tour: false,
            party_anim_tour: false,
            magic_form: 0u8,
            growth_tour: false,
            prize_tour: false,
            chest_tour: false,
            crowd_tour: false,
            piece_tour: false,
            npc_tour: false,
            save_point_tour: false,
            badge_tour: false,
            journal_tour: false,
            deck_tour: false,
            summon_tour: false,
            limit_tour: false,
            limit_form_tour: false,
            outfit_tour: None,
            place_tour: false,
            party_items_tour: false,
            party_camp_tour: false,
            game_over_tour: false,
            enemy_audit: None,
            load_image: None,
            ahead_key: None,
            party_notice: None,
            event_skipped: false,
            story_resume: None,
            save_dump: None,
            capture_at: None,
            party_styles: Vec::new(),
            #[cfg(feature = "perf-diag")]
            perf_dir: None,
            frame_rate: None,
            form_moves: false,
            form_moves_chain: false,
        }
    }
}

/// Sets the option if it is one about how the run goes: frame rate,
/// overlays, input devices, the log, the frame limit, captures.
/// `Ok(false)` when the flag is not one of these (or is repeated where
/// repeats are refused).
fn run_option(
    o: &mut RoomOptions,
    flag: &str,
    options: &mut std::slice::Iter<'_, PathBuf>,
) -> Result<bool, Box<dyn std::error::Error>> {
    match flag {
        #[cfg(feature = "perf-diag")]
        "--perf" if o.perf_dir.is_none() => {
            o.perf_dir = Some(options.next().cloned().ok_or("perf directory absent")?);
        }
        "--uncapped" => o.frame_rate = Some(None),
        "--frame-cap" => {
            let cap = options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("frame cap absent")?
                .parse::<u16>()?;
            o.frame_rate = Some(Some(cap.max(1)));
        }
        // Pads are always read now; the flag is accepted for old launch files.
        "--gamepad" => {}
        "--show-collision" => o.show_collision = true,
        "--perf-overlay" => o.perf_overlay = true,
        "--basic-fk" => o.basic_fk = true,
        "--input" => {
            let v = options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("input devices absent")?;
            o.input_assign =
                input::Assign::parse(v).ok_or("--input takes auto, kbm, pad, pad:N or both")?;
        }
        "--enemy-audit" if o.enemy_audit.is_none() => {
            o.enemy_audit = Some(options.next().cloned().ok_or("enemy audit output absent")?);
        }
        "--log" if o.log_path.is_none() => o.log_path = options.next().cloned(),
        "--frames" if o.limit.is_none() => {
            o.limit = Some(
                options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("frame limit absent")?
                    .parse::<u64>()?,
            )
        }
        "--autoplay" if o.autoplay.is_none() => o.autoplay = options.next().cloned(),
        "--capture-at" if o.capture_at.is_none() => {
            o.capture_at = Some(
                options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("capture ticks absent")?
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>()?,
            )
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Sets the option if it is one about where the room starts from: a save
/// image, story resume, party setup, the form, the fight.
/// `Ok(false)` when the flag is not one of these (or is repeated where
/// repeats are refused).
fn start_option(
    o: &mut RoomOptions,
    flag: &str,
    options: &mut std::slice::Iter<'_, PathBuf>,
) -> Result<bool, Box<dyn std::error::Error>> {
    match flag {
        "--load-image" => {
            o.load_image = Some(options.next().cloned().ok_or("save image absent")?);
        }
        // A landing decoded ahead from the world map (`world_landing`):
        // the key only tells it apart; the clock is read again on entry.
        "--ahead-key" => {
            let key = options.next().ok_or("ahead key absent")?;
            o.ahead_key = Some(key.to_string_lossy().into_owned());
        }
        "--party-notice" => {
            let v = options.next().ok_or("party notice absent")?;
            o.party_notice = party_room::parse_notice(&v.to_string_lossy());
        }
        "--event-skipped" => o.event_skipped = true,
        "--story-resume" => {
            let v = options.next().ok_or("story resume place absent")?;
            o.story_resume = story_events::parse_resume(&v.to_string_lossy());
        }
        "--save-dump" => {
            o.save_dump = Some(options.next().cloned().ok_or("save dump file absent")?);
        }
        "--party-styles" => {
            o.party_styles = options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("party styles absent")?
                .split([',', ':'])
                .map(|s| s.trim().parse::<u8>().map(|v| v.min(5)))
                .collect::<Result<_, _>>()?;
        }
        "--outfit-tour" => o.outfit_tour = Some(0),
        "--place-tour" => {
            o.outfit_tour = Some(0);
            o.place_tour = true;
        }
        "--boss-fight" => o.boss_fight = true,
        "--sephiroth" => o.sephiroth = true,
        "--sephiroth-result" => {
            o.sephiroth_result = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("sephiroth result file absent")?,
            )
        }
        "--magic-form" => {
            o.magic_form = options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("magic form absent")?
                .parse::<u8>()?;
        }
        "--form-moves" => o.form_moves = true,
        "--form-moves-chain" => o.form_moves_chain = true,
        _ => return Ok(false),
    }
    Ok(true)
}

/// Sets the option if it is one of the long-run soak's or the room
/// survey's.
/// `Ok(false)` when the flag is not one of these (or is repeated where
/// repeats are refused).
fn soak_option(
    o: &mut RoomOptions,
    flag: &str,
    options: &mut std::slice::Iter<'_, PathBuf>,
) -> Result<bool, Box<dyn std::error::Error>> {
    match flag {
        "--soak" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.soak = true;
            o.autoplay = Some(options.next().cloned().ok_or("soak directory absent")?);
        }
        "--soak-ticks" => {
            o.soak_ticks = options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("soak ticks absent")?
                .parse()?;
        }
        "--soak-rooms" => {
            o.soak_rooms = options
                .next()
                .and_then(|v| v.to_str())
                .and_then(soak_tour::parse_rooms)
                .ok_or("soak rooms: world:area,...")?;
        }
        "--soak-rooms-every" => {
            o.soak_rooms_every = options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("soak room time absent")?
                .parse()?;
        }
        "--room-survey" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.room_survey = true;
            o.autoplay = Some(options.next().cloned().ok_or("survey directory absent")?);
        }
        "--survey-rooms" => {
            o.survey_rooms = options
                .next()
                .and_then(|v| v.to_str())
                .and_then(soak_tour::parse_rooms)
                .ok_or("survey rooms: world:area,...")?;
        }
        "--survey-ms" => {
            o.survey_ms = options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("survey time absent")?
                .parse()?;
        }
        "--survey-settle" => {
            o.survey_settle = options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("survey settle absent")?
                .parse()?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Sets the option if it starts one of the unattended tours (each with its
/// capture directory).
/// `Ok(false)` when the flag is not one of these (or is repeated where
/// repeats are refused).
fn tour_option(
    o: &mut RoomOptions,
    flag: &str,
    options: &mut std::slice::Iter<'_, PathBuf>,
) -> Result<bool, Box<dyn std::error::Error>> {
    match flag {
        "--enemy-tour" if o.autoplay.is_none() => {
            o.enemy_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("enemy tour capture directory absent")?,
            );
        }
        "--sephiroth-tour" if o.autoplay.is_none() => {
            o.sephiroth = true;
            o.sephiroth_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("Sephiroth tour capture directory absent")?,
            );
        }
        "--enemy-combat-tour" if o.autoplay.is_none() => {
            o.enemy_battle_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("enemy combat tour capture directory absent")?,
            );
        }
        "--magic-tour" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("magic tour capture directory absent")?,
            );
        }
        // The party-hit tour runs inside the magic tour's setup (an
        // invincible Sora, a frozen Shadow, no menus) with its own
        // schedule in place of the magic tour's.
        // The party-animation tour: the same setup, Sora walking on a
        // schedule (party_anim_tour.rs).
        "--party-anim-tour" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.party_anim_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("party animation tour capture directory absent")?,
            );
        }
        "--party-hit-tour" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.party_hit_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("party hit tour capture directory absent")?,
            );
        }
        flag @ ("--gear-tour" | "--gear-tour-quick") if o.autoplay.is_none() => {
            o.ability_tour = true;
            o.gear_tour = true;
            o.gear_tour_quick = flag == "--gear-tour-quick";
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("gear tour capture directory absent")?,
            );
        }
        "--game-over-tour" if o.autoplay.is_none() => {
            o.game_over_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("game over tour capture directory absent")?,
            );
        }
        "--save-point-tour" if o.autoplay.is_none() => {
            o.save_point_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("save point tour capture directory absent")?,
            );
        }
        "--npc-tour" if o.autoplay.is_none() => {
            o.npc_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("npc tour capture directory absent")?,
            );
        }
        // The deck tour runs in the magic tour's setup (Sora still, the
        // Shadow frozen nearby) with the magic schedule pushed away.
        "--command-deck-tour" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.deck_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("command deck tour capture directory absent")?,
            );
        }
        // So does the summon tour.
        "--summon-tour" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.summon_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("summon tour capture directory absent")?,
            );
        }
        // The limit tour too runs in the magic tour's setup.
        "--party-limit-tour" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.limit_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("party limit tour capture directory absent")?,
            );
        }
        // So does the Limit Form tour, in the form.
        "--limit-form-tour" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.limit_form_tour = true;
            o.magic_form = player::forms::LIMIT;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("limit form tour capture directory absent")?,
            );
        }
        // And the party items tour.
        "--party-items-tour" if o.autoplay.is_none() => {
            o.magic_tour = true;
            o.party_items_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("party items tour capture directory absent")?,
            );
        }
        // The party's camp pages.
        "--party-camp-tour" if o.autoplay.is_none() => {
            o.ability_tour = true;
            o.party_camp_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("party camp tour capture directory absent")?,
            );
        }
        "--journal-tour" if o.autoplay.is_none() => {
            o.ability_tour = true;
            o.journal_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("journal tour capture directory absent")?,
            );
        }
        "--badge-tour" if o.autoplay.is_none() => {
            o.ability_tour = true;
            o.badge_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("badge tour capture directory absent")?,
            );
        }
        "--chest-tour" if o.autoplay.is_none() => {
            o.chest_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("chest tour capture directory absent")?,
            );
        }
        "--piece-tour" if o.autoplay.is_none() => {
            o.piece_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("piece tour capture directory absent")?,
            );
        }
        "--crowd-tour" if o.autoplay.is_none() => {
            o.crowd_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("crowd tour capture directory absent")?,
            );
        }
        "--prize-tour" if o.autoplay.is_none() => {
            o.prize_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("prize tour capture directory absent")?,
            );
        }
        "--growth-tour" if o.autoplay.is_none() => {
            o.growth_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("growth tour capture directory absent")?,
            );
        }
        "--ability-tour" if o.autoplay.is_none() => {
            o.ability_tour = true;
            o.autoplay = Some(
                options
                    .next()
                    .cloned()
                    .ok_or("ability tour capture directory absent")?,
            );
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// The unattended tour a run plays. When several are asked for, the first
/// in this order wins, as `prepare_with`'s choices always did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ScheduledTour {
    PartyHit,
    Deck,
    Summon,
    LimitForm,
    PartyItems,
    Limit,
    PartyAnim,
    Journal,
    Npc,
    SavePoint,
    Soak,
    Survey,
    Magic,
    Chest,
    Crowd,
    Piece,
    Prize,
    Growth,
    GameOver,
    Sephiroth,
    EnemyBattle,
    Enemy,
    /// The room's own autoplay, an extension's schedule or the ability
    /// tours.
    Other,
}

impl ScheduledTour {
    fn of(o: &RoomOptions) -> Self {
        use ScheduledTour::*;
        [
            (o.party_hit_tour, PartyHit),
            (o.deck_tour, Deck),
            (o.summon_tour, Summon),
            (o.limit_form_tour, LimitForm),
            (o.party_items_tour, PartyItems),
            (o.limit_tour, Limit),
            (o.party_anim_tour, PartyAnim),
            (o.journal_tour, Journal),
            (o.npc_tour, Npc),
            (o.save_point_tour, SavePoint),
            (o.soak, Soak),
            (o.room_survey, Survey),
            (o.magic_tour, Magic),
            (o.chest_tour, Chest),
            (o.crowd_tour, Crowd),
            (o.piece_tour, Piece),
            (o.prize_tour, Prize),
            (o.growth_tour, Growth),
            (o.game_over_tour, GameOver),
            (o.sephiroth_tour, Sephiroth),
            (o.enemy_battle_tour, EnemyBattle),
            (o.enemy_tour, Enemy),
        ]
        .into_iter()
        .find(|(on, _)| *on)
        .map_or(Other, |(_, tour)| tour)
    }

    /// A form's change takes about 260 ticks before the first cast; the
    /// deck-driven tours never reach the magic tour's schedule.
    fn magic_shift(self, magic_form: u8) -> u64 {
        use ScheduledTour::*;
        match self {
            PartyHit | Deck | Summon | LimitForm | PartyItems | Limit | PartyAnim => 1 << 40,
            _ if magic_form != 0 => 260,
            _ => 0,
        }
    }

    /// The ticks captured.
    fn captures(
        self,
        magic_shift: u64,
        capture_at: Option<&Vec<u64>>,
        schedule: Option<&(Vec<u64>, u64)>,
        tour: Option<&ability_inventory::Tour>,
        talk_room: bool,
    ) -> Vec<u64> {
        use ScheduledTour::*;
        match self {
            // The tour asks for its captures as its cases happen.
            PartyHit => Vec::new(),
            Deck => deck_tour::captures(),
            Summon => summon_tour::captures(),
            LimitForm => limit_form_tour::captures(),
            PartyItems => party_items_tour::captures(),
            Limit => limit_tour::captures(),
            PartyAnim => party_anim_tour::captures(),
            Journal => journal_tour::captures(),
            Npc => capture_at
                .cloned()
                .unwrap_or_else(|| NPC_TOUR_CAPTURES.to_vec()),
            SavePoint => reaction_command::SAVE_TOUR_CAPTURES.to_vec(),
            Soak | Survey => capture_at.cloned().unwrap_or_default(),
            // `--capture-at` replaces the tour's own shots (frame-by-frame checks).
            Magic => capture_at
                .cloned()
                .unwrap_or_else(|| magic_tour::captures(magic_shift)),
            Chest => chest::CAPTURES.to_vec(),
            Crowd => crowd::CAPTURES.to_vec(),
            Piece => piece::CAPTURES.to_vec(),
            Prize => prize_room::CAPTURES.to_vec(),
            Growth => capture_at
                .cloned()
                .unwrap_or_else(|| level_growth::CAPTURES.to_vec()),
            GameOver => game_over::CAPTURES.to_vec(),
            Sephiroth => sephiroth::tour_captures(),
            EnemyBattle => enemy_battle_tour::captures(),
            Enemy => enemy_tour::CAPTURES.to_vec(),
            Other => match (schedule, tour) {
                (Some((captures, _)), _) => captures.clone(),
                (None, Some(t)) => t.captures.clone(),
                (None, None) if talk_room => capture_at
                    .cloned()
                    .unwrap_or_else(|| AUTOPLAY_TALK_CAPTURES.to_vec()),
                (None, None) => capture_at
                    .cloned()
                    .unwrap_or_else(|| AUTOPLAY_CAPTURES.to_vec()),
            },
        }
    }

    /// The tick the run ends on.
    fn end(
        self,
        magic_shift: u64,
        soak_ticks: u64,
        capture_at: Option<&Vec<u64>>,
        schedule: Option<&(Vec<u64>, u64)>,
        tour: Option<&ability_inventory::Tour>,
        talk_room: bool,
    ) -> u64 {
        use ScheduledTour::*;
        match self {
            PartyHit => party_hit_tour::END,
            Deck => deck_tour::end(),
            Summon => summon_tour::end(),
            LimitForm => limit_form_tour::end(),
            PartyItems => party_items_tour::end(),
            Limit => limit_tour::end(),
            PartyAnim => party_anim_tour::END,
            Journal => journal_tour::end(),
            Npc => NPC_TOUR_END,
            SavePoint => reaction_command::SAVE_TOUR_END,
            Soak => soak_ticks,
            // The survey sets its end when the last room is done.
            Survey => u64::MAX,
            Magic => magic_tour::end() + magic_shift,
            Chest => chest::END,
            Crowd => crowd::end(),
            Piece => piece::END,
            Prize => prize_room::END,
            Growth => level_growth::END,
            GameOver => game_over::END,
            Sephiroth => sephiroth::tour_end(),
            EnemyBattle => enemy_battle_tour::end(),
            Enemy => enemy_tour::END,
            Other => match (schedule, tour) {
                (Some((_, end)), _) => *end,
                (None, Some(t)) => t.end,
                (None, None) if talk_room => AUTOPLAY_TALK_END,
                // (A fight has its own end, `story_fights::tick`.)
                (None, None) if super::story_fights::on() => u64::MAX,
                (None, None) => capture_at
                    .and_then(|c| c.last())
                    .map_or(AUTOPLAY_END, |last| last + 2),
            },
        }
    }
}

/// `Game`'s `treasure` as the room starts.
fn start_treasure() -> super::room_state::Treasure {
    super::room_state::Treasure {
        treasure_items: Vec::new(),
        treasure_boxes: Vec::new(),
        treasure_events: Vec::new(),
        treasure_texts: Vec::new(),
        chest_wanted: None,
        jigsaw_got: Vec::new(),
    }
}

/// `Game`'s `vibrations` as the room starts.
fn start_vibrations(
    vibration: &mut Option<player::vibration::Library>,
) -> super::room_state::Vibrations {
    super::room_state::Vibrations {
        vibration: vibration.take(),
        rumble: player::vibration::Playback::default(),
        motors: [0; 2],
        motors_fresh: false,
        vibration_scan: None,
    }
}

/// `Game`'s `pose_display` as the room starts.
fn start_pose_display() -> super::room_state::PoseDisplay {
    super::room_state::PoseDisplay {
        display_frame: 0,
        display_bones: Vec::new(),
        blend_from_bones: Vec::new(),
        blend_from: None,
        display_joints: Vec::new(),
        blend_from_joints: Vec::new(),
        display_chains: Vec::new(),
        blend_from_chains: Vec::new(),
        shown_action: None,
    }
}

/// `Game`'s `summon_asks` as the room starts.
fn start_summon_asks() -> super::room_state::SummonAsks {
    super::room_state::SummonAsks {
        summon_request: None,
        summon_dismiss: false,
        summon_serial: 0,
        summon_octant: 0,
        summons_seen: 0,
        summon_form: 0,
        genie_command: None,
    }
}

/// `Game`'s `mickey_state` as the room starts.
fn start_mickey_state() -> super::room_state::MickeyState {
    super::room_state::MickeyState {
        mickey_rng: enemy::world::Lcg::default(),
        mickey_stand_up: None,
        mickey_event: None,
        mickey_lying: None,
        mickey_friends_fade: Vec::new(),
    }
}

/// `Game`'s `mission_state` as the room starts.
fn start_mission_state() -> super::room_state::MissionState {
    super::room_state::MissionState {
        mission_damage_seen: HashMap::new(),
        mission_tried: false,
        mission_failed: false,
        game_over_wanted: false,
        mission_cleared: false,
        no_gameover: false,
        no_gameover_raised: false,
        pete_curtain: false,
        command_cage: false,
        choice_wanted: None,
    }
}

/// `Game`'s `sound_state` as the room starts.
fn start_sound_state(
    step_info: &mut Option<(u8, visual::footsteps::WorldInfo)>,
    step_bank: Option<i16>,
    ambient: Option<u32>,
    warm_sounds: Vec<u32>,
) -> super::room_state::SoundState {
    super::room_state::SoundState {
        step_info: step_info.take(),
        step_bank,
        ambient,
        ambient_heard: None,
        step_scan: None,
        dust_scan: None,
        move_se_scan: None,
        sound_key_stops: Vec::new(),
        actor_stopped: std::collections::HashSet::new(),
        sound_mute: Vec::new(),
        sound_follow: Vec::new(),
        sound_range: audio::spatial::silence_range(-1),
        reverb_wet: audio::reverb::PRESET_WET * audio::reverb::level(-1),
        sound_frame: None,
        sound_stops: Vec::new(),
        loop_stops: Vec::new(),
        move_sound_ends: Vec::new(),
        move_sound_serial: 0,
        party_voices: HashMap::new(),
        keyblade_banks: [None; 2],
        pending_banks: Vec::new(),
        warm_sounds,
    }
}

/// `Game`'s `menu_asks` as the room starts.
fn start_menu_asks() -> super::room_state::MenuAsks {
    super::room_state::MenuAsks {
        camp_open_request: false,
        camp_request: None,
        start_pressed: false,
        menu_held: false,
        music_held: false,
        camp_press: 0,
        save_menu_wanted: false,
        shop_wanted: None,
        files_saved: 0,
        save_place: None,
    }
}

/// `Game`'s `input_queues` as the room starts.
fn start_input_queues() -> super::room_state::InputQueues {
    super::room_state::InputQueues {
        pad: Pad::default(),
        pad_data: controller::PadData::default(),
        lock_queued: false,
        cycle_queued: false,
        jump_queued: false,
        attack_queued: false,
        guard_queued: false,
        face_queued: 0,
        shortcut_queued: 0,
        back_queued: false,
        deck_queued: false,
        open_queued: false,
        menu_up_queued: false,
        menu_down_queued: false,
        rc_queued: false,
        flow_queued: false,
        advance_queued: false,
        decide_now: false,
    }
}

/// `Game`'s `target_state` as the room starts.
fn start_target_state(
    target_shape: Option<data::object_collision::Entry>,
    head_shape: Option<data::object_collision::Entry>,
    push_shapes: &[data::object_collision::Entry],
    obj_shapes: &[data::object_collision::Entry],
    item_point: Option<data::object_collision::Entry>,
) -> super::room_state::TargetState {
    super::room_state::TargetState {
        party_forced: [None; 3],
        selected_target: None,
        target_locked: false,
        player_target_shape: target_shape,
        player_head_shape: head_shape,
        player_push_shapes: push_shapes.to_vec(),
        sora_obj_shapes: obj_shapes.to_vec(),
        sora_item_point: item_point,
        camera_watch: None,
    }
}

/// `Game`'s `fx_state` as the room starts.
fn start_fx_state() -> super::room_state::FxState {
    super::room_state::FxState {
        fx_calls: Vec::new(),
        fx_owners: Vec::new(),
        fx_binds: Vec::new(),
        fx_live: HashMap::new(),
        effect_queue: Vec::new(),
        fx_queue: Vec::new(),
        fx_styled: Vec::new(),
        fx_release: Vec::new(),
        fx_fade: Vec::new(),
        fx_clear_map: Vec::new(),
        map_fx_pending: true,
        map_pax: None,
        trail_live: [false; 2],
        trail_length: [None; 2],
        cleanups: Vec::new(),
    }
}

/// `Game`'s `hit_state` as the room starts.
fn start_hit_state() -> super::room_state::HitState {
    super::room_state::HitState {
        hero_hit_tick: None,
        enemy_incoming_hits: 0,
        sora_damages: Vec::new(),
        enemy_outgoing_hits: 0,
        victim_hits: HashMap::new(),
        defeated_keys: Vec::new(),
        command_presses: Vec::new(),
        action_started: 0,
    }
}

/// `Game`'s `party_state` as the room starts.
fn start_party_state(
    party_hit_tour: bool,
    party_anim_tour: bool,
    party_reload: &mut Option<super::party_room::ReloadSource>,
    party_notice: Option<([u8; 4], i16)>,
) -> super::room_state::PartyState {
    super::room_state::PartyState {
        party_spells: !party_hit_tour && !party_anim_tour,
        party_battle: party_room::BattleMode::default(),
        party_reload: party_reload.take().map(Arc::new),
        prize_drain: false,
        change_in: None,
        party_change_request: None,
        party_hit_state: party_hit_tour::State::default(),
        party_anim_state: party_anim_tour::State::default(),
        enemy_guards: Vec::new(),
        party_volumes: Vec::new(),
        gallery_targets: Vec::new(),
        party_fixed_target: None,
        party_items: Vec::new(),
        party_struck: Vec::new(),
        talk_fade: None,
        cure_target: 0,
        cure_pick: None,
        reserve: None,
        joining: None,
        mod_ops: Default::default(),
        removing: Vec::new(),
        mod_events: Vec::new(),
        party_notice,
        party_push: Vec::new(),
    }
}

/// `Game`'s `body_display` as the room starts.
fn start_body_display(weapon_name: String) -> super::room_state::BodyDisplay {
    super::room_state::BodyDisplay {
        sora_skinned: false,
        weapon_skinned: false,
        weapon2_skinned: false,
        weapon_rigid: Vec::new(),
        display_hand: Transform::IDENTITY,
        weapon_indices: Vec::new(),
        weapon2_indices: Vec::new(),
        weapon_pax: None,
        weapon_pax_changed: false,
        weapon2_pax: None,
        weapon_name,
        part_indices: Vec::new(),
    }
}

/// `Game`'s `unattended` as the room starts.
#[allow(clippy::too_many_arguments)]
fn start_unattended(
    autoplay: Option<PathBuf>,
    show_collision: bool,
    perf_overlay: bool,
    captures: Vec<u64>,
    autoplay_end: u64,
    magic_tour: bool,
    outfit_tour: Option<usize>,
    room_survey: bool,
    soak: bool,
    magic_form: u8,
    magic_shift: u64,
) -> super::room_state::Unattended {
    super::room_state::Unattended {
        autoplay,
        captures_taken: 0,
        capture_pending: false,
        exit_code: None,
        show_collision,
        perf_overlay,
        rendered_frames: 0,
        autoplay_failed: false,
        info_texts: Vec::new(),
        captures,
        autoplay_end,
        debug_blow: false,
        cheats: debug_menu::Cheats {
            invincible: magic_tour || outfit_tour.is_some(),
            // The survey's rooms keep their enemies moving.
            enemy_frozen: magic_tour && !room_survey || outfit_tour.is_some(),
            ..Default::default()
        },
        soak,
        room_survey,
        magic_form,
        magic_shift,
    }
}

/// `Game`'s `sound_requests` as the room starts.
fn start_sound_requests() -> super::room_state::SoundRequests {
    super::room_state::SoundRequests {
        sound_queue: Vec::new(),
        sound_at: Vec::new(),
        move_sounds: Vec::new(),
        motion_sounds: HashMap::new(),
        sound_owned: Vec::new(),
        sound_keys: 0,
        sound_fades: Vec::new(),
        steps: visual::footsteps::Steps::default(),
        spots: Vec::new(),
        enemy_voice_slots: HashMap::new(),
        enemy_voice_banks: HashMap::new(),
    }
}

/// `Game`'s `screen_state` as the room starts.
fn start_screen_state() -> super::room_state::ScreenState {
    super::room_state::ScreenState {
        camera_warp: false,
        move_camera: (0., [0.; 2]),
        screen_fade: Fade::default(),
        overlay_camera: None,
        chest_camera: None,
        overlay_blur: None,
        scene_tint: [0x80; 3],
        mickey_camera: None,
        limit_camera: None,
        laser_show: None,
        laser_looks: None,
        laser_fx: None,
    }
}

/// `Game`'s `world_signals` as the room starts.
fn start_world_signals(
    event_skipped: bool,
    story_resume: Option<([f32; 3], f32, bool)>,
) -> super::room_state::WorldSignals {
    super::room_state::WorldSignals {
        gate_wanted: None,
        gate_object_wanted: None,
        world_menu_wanted: None,
        answer_signal: None,
        answer_jump: None,
        door_out: None,
        mission_signals: Vec::new(),
        map_groups: Vec::new(),
        script_groups: [0; 2],
        tutorials: Vec::new(),
        tutorial_open: false,
        balloons: Vec::new(),
        balloon_states: Vec::new(),
        warp_calls: Vec::new(),
        party_trail: Default::default(),
        party_warp: Default::default(),
        area_cost_rest: AREA_CAPACITY,
        cycle_prompt: Default::default(),
        cycle_prompt_plays: Vec::new(),
        story_signals: Vec::new(),
        sora_zone: None,
        actor_zones: Vec::new(),
        event_skipped,
        story_resume,
    }
}

/// `Game`'s `limits` as the room starts.
fn start_limits(
    limit: Option<u64>,
    second_deck: &mut Option<super::second_deck::SecondDeck>,
    party_limits: &mut super::party_limit::LimitSource,
) -> super::room_state::Limits {
    super::room_state::Limits {
        limit,
        second_deck: second_deck.take(),
        party_limits: Arc::new(std::mem::take(party_limits)),
        party_limit: None,
        limit_request: None,
        limit_decide: None,
        limit_event: None,
        deck_saved: None,
    }
}

/// `Game`'s `battle_rules` as the room starts.
fn start_battle_rules() -> super::room_state::BattleRules {
    super::room_state::BattleRules {
        battle_won: false,
        battle_style: 0,
        colosseum_prize: false,
        struggle_prize: false,
        struggle_orbs: Vec::new(),
        game_speed: 1.,
        speed_carry: 0.,
        field_step: true,
    }
}

/// `Game`'s `sora_record` as the room starts.
fn start_sora_record(
    abilities: super::room_load::AbilitySource,
    equipment: visual::pause_menu::items::Equipment,
    ability_slots: Vec<u16>,
    attack: &mut HashMap<u8, Vec<super::character_kit::AttackShape>>,
) -> super::room_state::SoraRecord {
    super::room_state::SoraRecord {
        ability_source: abilities,
        equipment,
        gear: player::equipment_stats::Totals::start(0, 0, 0, 0),
        ability_slots,
        sora_attack: std::mem::take(attack),
        sora_weight: 100.,
        shortcuts: ROOM_SHORTCUTS,
    }
}

/// The camp menu's state as the room starts: its source, the room's stock
/// and equipment, Sora's ability slots, and the journal and pictures.
fn start_camp(
    c: super::camp_load::CampSource,
    game: &Game,
    journal: Option<super::camp_load::JournalSource>,
    source: Arc<ProbeSource>,
    settings: &settings_room::SettingsRes,
    args: &[PathBuf],
) -> CampRes {
    CampRes {
        source: c,
        open: None,
        underneath: None,
        shop: None,
        world_menu: None,
        shop_art: None,
        shop_faces: Vec::new(),
        art_sheets: Default::default(),
        shop_flags: Vec::new(),
        memory: pause_menu::Memory::default(),
        memory_key: None,
        memory_row: None,
        // A new game's config (FUN_1402e4fc0) and Standard mode
        // (FUN_1401523a0) [test-room save].
        config_flags: 0x40b,
        game_mode: 1,
        pad: Pad::default(),
        art: [None; 4],
        font_sheet: 0,
        icon_sheet: 0,
        glyph: 0,
        keyboard_last: true,
        stock: gear::with_owned_equipment(room_stock(), &game.sora_record.ability_source.owned),
        starting: gear::with_owned_equipment(room_stock(), &game.sora_record.ability_source.owned)
            .into_keys()
            .collect(),
        seen: Vec::new(),
        shortcuts: ROOM_SHORTCUTS,
        no_charge: 0,
        equipment: room_equipment(),
        logged_equipment: None,
        ability_slots: game.sora_record.ability_slots.clone(),
        journal_source: journal,
        journal: None,
        curtain: None,
        journal_sheets: JournalSheets::default(),
        picture_source: Some(source),
        seen_chars: Vec::new(),
        seen_albums: Vec::new(),
        seen_limits: Vec::new(),
        seen_quests: Vec::new(),
        seen_minigames: Vec::new(),
        seen_story: Vec::new(),
        seen_synthesis: Vec::new(),
        seen_reports: Vec::new(),
        puzzles: journal::PuzzleSave::default(),
        seen_chests: Vec::new(),
        seen_maps: Vec::new(),
        picture_sheets: HashMap::new(),
        notice_sheets: HashMap::new(),
        lang: settings.loaded_or("us"),
        files: None,
        steam_root: args[0].clone(),
        ability_marks: HashMap::new(),
        form_marks: HashMap::new(),
        kills: HashMap::new(),
        command_uses: HashMap::new(),
        journal_save: Default::default(),
        status_seen: status_forms::ALL_SEEN,
    }
}

/// A party member as the room starts: slot `i` of the room's party at the
/// spawn point, its battle style from `--party-styles` or its new game's.
pub(crate) fn start_member(
    i: usize,
    kind: Arc<party_room::PartyKind>,
    spawn: [f32; 3],
    yaw: f32,
    party_styles: &[u8],
) -> party_room::MemberRt {
    party_room::MemberRt {
        guard_frames: 0.,
        replacing: None,
        away: false,
        hp: kind.hp,
        max_hp: kind.hp,
        mp: player::magic::Mp::new(kind.mp),
        kind: kind.clone(),
        follower: player::party_members::Follower::spawn(spawn, yaw, i as u8).with_personality(
            player::party_members::Personality {
                jump_max: kind.jump_max,
                ..kind.member.personality
            },
        ),
        started: 0,
        stored: false,
        weapon_draw: Default::default(),
        cast: None,
        casts: 0,
        armed: false,
        forced: None,
        voices: kind.voices.clone(),
        voice_at: (u16::MAX, 0),
        sounds_out: Vec::new(),
        voice_lines: Vec::new(),
        motion_sounds: Default::default(),
        item_fired: false,
        save: player::party_members::Save {
            style: party_styles.get(i).copied().unwrap_or(kind.new_game.style),
            ..kind.new_game
        },
        event: 0,
        blade: None,
        shield: None,
        bash_keys: Vec::new(),
        limit: None,
        fx_at: None,
        record: combat::HitRecord::new(true),
        gear: player::equipment_stats::Totals::start(0, 0, 0, 0),
        abilities: Default::default(),
        weapon_item: 0,
        reload: None,
        rebody: false,
        ko_fx: false,
        auto_change: false,
        heal_ticks: 0.,
        cast_motion: 0,
        reflected: false,
        targeting: player::party_style::Targeting::default(),
        attacker: None,
        riding: None,
    }
}

/// The parts of the room's decode the part goes in with (`RoomPart`).
struct PartLoaded {
    music: Option<[Vec<u8>; 2]>,
    camp: Option<super::camp_load::CampSource>,
    journal: Option<super::camp_load::JournalSource>,
    game_over: Option<game_over::Source>,
    spawn: Vec3,
    yaw: f32,
    room: visual::room::LoadedRoom,
    arena_mesh: Option<visual::room::ArenaMesh>,
    hud: Option<super::camp_load::HudSource>,
    menu_friends: Vec<Option<super::menu_friend::MenuFriend>>,
    kit: PartKit,
}

/// Sora's model and weapon from the decoded kit.
struct PartKit {
    actor: data::model_inspection::InspectionModel,
    weapon: data::model_inspection::InspectionModel,
}

/// What `prepare_with` decoded for the room, handed to `install_room` when
/// the host puts the part in.
struct RoomPart {
    area_res: Option<AreaRes>,
    talk: Option<Talk>,
    loaded: PartLoaded,
    game: Game,
    source: Arc<ProbeSource>,
    settings: settings_room::SettingsRes,
    args: Vec<PathBuf>,
    load_image: Option<save::data::SaveData>,
    game_over_tour: bool,
    soak: bool,
    soak_rooms: Vec<(u8, u8)>,
    soak_rooms_every: u64,
    room_survey: bool,
    survey_rooms: Vec<(u8, u8)>,
    survey_settle: u64,
    survey_ms: u64,
    controls: input::Controls,
    clock_from: Option<PathBuf>,
    enemy_model: Option<data::model_inspection::InspectionModel>,
    effect_atlas: Option<visual::effects::Atlas>,
    npc_model: Option<data::model_inspection::InspectionModel>,
    rig: CameraRig,
    started: Instant,
    audio: Audio,
    effects: Effects,
    drive_fx: drive_fx::DriveFx,
    spell_fx_resource: spell_fx::SpellFx,
    drop_view: item_drop_view::DropView,
    gallery: enemy_gallery::EnemyGallery,
}

/// The room's part going in: its resources (the game, area, camp, music,
/// effects, tours) and systems.
fn install_room(app: &mut crate::host::PartApp, room: RoomPart) {
    let RoomPart {
        area_res,
        talk,
        mut loaded,
        mut game,
        source,
        settings,
        args,
        load_image,
        game_over_tour,
        soak,
        soak_rooms,
        soak_rooms_every,
        room_survey,
        survey_rooms,
        survey_settle,
        survey_ms,
        controls,
        clock_from,
        enemy_model,
        effect_atlas,
        npc_model,
        rig,
        started,
        audio,
        effects,
        drive_fx,
        spell_fx_resource,
        drop_view,
        gallery,
    } = room;
    if let Some(area) = area_res {
        app.insert_resource(area);
    }
    if let Some(talk) = talk {
        app.insert_resource(talk);
    }
    if let Some(music) = loaded.music {
        let pending = music.map(|bytes| Some(sound::decode_music_in_background(bytes)));
        app.insert_resource(MusicRes {
            pending,
            clips: [None, None],
            started: false,
            battle: false,
            counter: 0,
            since_reset: 0,
            one_track: false,
        });
    }
    if let Some(mut c) = loaded.camp {
        // Development grant: keep native AP costs/toggles, with enough AP
        // to try every catalog entry. This is not campaign progression.
        c.numbers.ap = c
            .numbers
            .ap
            .max(game.sora_record.ability_source.inventory.ap);
        game.event(serde_json::json!({"event":"camp_loaded","props":c.menu.layout.props.len(),
        "scenes":c.menu.layout.scenes.len(),"sequences":c.menu.layout.sequences.len(),
        "replacements":c.menu.replacements.iter().map(|r| r.as_ref().map(|t| t.size)).collect::<Vec<_>>(),
        "entries":c.entries.len(),"stats":c.stats.len(),"config_rows":c.config.len(),
        "picture_groups":c.picture_sequence.as_ref().map(|s| s.groups.len())}));
        let mut camp = start_camp(c, &game, loaded.journal, source, &settings, &args);
        if let Some(image) = &load_image {
            game_save::apply_camp(&mut camp, &game_save::CampContext::of(&game, image), image);
        }
        app.insert_resource(camp);
    }
    if let Some(src) = loaded.game_over.take() {
        app.insert_resource(game_over::GameOverRes::new(
            src,
            (loaded.spawn.to_array(), loaded.yaw),
            game_over_tour,
        ));
    }
    if soak {
        app.insert_resource(soak_tour::SoakRooms::new(soak_rooms, soak_rooms_every));
        app.add_systems(Update, soak_tour::soak_rooms);
    }
    if room_survey {
        app.insert_resource(soak_tour::Survey::new(
            survey_rooms,
            survey_settle,
            survey_ms,
        ));
        app.add_systems(Last, soak_tour::survey);
    }
    app.add_systems(Last, cleanup::census);
    app.add_systems(Update, crate::area::read_ahead::upload_ahead);
    app.insert_resource(controls);
    app.add_systems(Update, show_devices);
    if let Some(path) = clock_from {
        app.add_systems(Startup, move |mut game: ResMut<Game>| {
            game_save::refresh_clock(&mut game, &path);
        });
    }
    app.insert_resource(game)
        .insert_resource(Startup {
            room: Some(loaded.room),
            arena_mesh: loaded.arena_mesh,
            actor: Some(loaded.kit.actor),
            weapon: Some(loaded.kit.weapon),
            hud: loaded.hud,
            enemy_model,
            effect_atlas,
            npc_model,
            menu_friends: std::mem::take(&mut loaded.menu_friends),
        })
        .insert_resource(rig)
        .init_resource::<summon_picture::Pictures>()
        .insert_resource(SparkRing::default())
        .insert_resource(FrameStats {
            started,
            first_frame: false,
            frames: 0,
            sum: 0.,
            worst: 0.,
            slow: 0,
            times: Vec::with_capacity(600),
        })
        .insert_resource(audio)
        .insert_resource(settings)
        .insert_resource(effects)
        .insert_resource(drive_fx)
        .insert_resource(spell_fx_resource)
        .insert_resource(drop_view)
        .insert_resource(gallery)
        .init_resource::<enemy_target::Targeting>()
        .insert_resource(Time::<Fixed>::from_hz(60.))
        .insert_resource(ClearColor(Color::srgb(0.06, 0.07, 0.09)));
    room_systems(app);
}

/// The room's decode; the arguments it returns are those an extension's
/// `build_app` sees (after its own options are taken).
pub(super) fn prepare_with(
    mut args: Vec<PathBuf>,
    mut extension: Option<&mut Box<dyn RoomExtension>>,
) -> Result<(crate::host::Part, Vec<PathBuf>), Box<dyn std::error::Error>> {
    if let Some(e) = &extension {
        extension::install(e.hooks());
    }
    // No arguments: the private launch file; `talk`: the talk-room one.
    if args.is_empty() {
        args = launch_file_args("launch")?;
    } else if args.len() == 1 && args[0].as_os_str() == "talk" {
        args = launch_file_args("launch-talk")?;
    }
    if let Some(e) = extension.as_mut()
        && args.len() >= 3
    {
        let kept = e.take_options(&args[3..])?;
        args.truncate(3);
        args.extend(kept);
    }
    // (An extension's room starts from its own command line.)
    let options = RoomOptions::from_args(&args)?;
    if options.paths.is_none() {
        return Err("the room's launch file names no paths".into());
    }
    prepare_room(options, extension, args)
}

/// The room's decode from its options; `args` are those an extension's
/// `setup_game` and `build_app` see (the three paths, then what the
/// extension kept of its command line), returned for `build_app`.
fn prepare_room(
    options: RoomOptions,
    mut extension: Option<&mut Box<dyn RoomExtension>>,
    args: Vec<PathBuf>,
) -> Result<(crate::host::Part, Vec<PathBuf>), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let schedule = extension.as_ref().and_then(|e| e.schedule());
    let scheduled = ScheduledTour::of(&options);
    // What the options switch on for the run (the magic tour's moves and
    // loop, a boss fight), and the save image, read here on the load worker.
    if options.boss_fight {
        enemy_battle::set_boss_fight();
    }
    if options.form_moves {
        magic_tour::set_moves_only();
    }
    if options.form_moves_chain {
        magic_tour::set_chain();
    }
    if options.soak {
        magic_tour::set_looped();
    }
    if options.room_survey {
        magic_tour::set_idle();
    }
    super::story_checkpoint::begin();
    let load_image = match &options.load_image {
        Some(path) => Some(game_save::read_image(path)?),
        None => None,
    };
    // A landing decoded ahead: its save file, whose clock is read again on
    // entry.
    let clock_from = options.ahead_key.as_ref().and(options.load_image.clone());
    let RoomOptions {
        log_path,
        limit,
        autoplay,
        show_collision,
        perf_overlay,
        basic_fk,
        input_assign,
        ability_tour,
        gear_tour,
        gear_tour_quick,
        enemy_tour,
        enemy_battle_tour,
        boss_fight,
        sephiroth,
        sephiroth_result,
        sephiroth_tour,
        magic_tour,
        soak,
        soak_ticks,
        soak_rooms,
        soak_rooms_every,
        room_survey,
        survey_rooms,
        survey_ms,
        survey_settle,
        party_hit_tour,
        party_anim_tour,
        magic_form,
        growth_tour,
        prize_tour,
        chest_tour,
        crowd_tour,
        piece_tour,
        npc_tour,
        save_point_tour,
        badge_tour,
        journal_tour,
        deck_tour,
        summon_tour,
        limit_tour,
        limit_form_tour,
        outfit_tour,
        place_tour,
        party_items_tour,
        party_camp_tour,
        game_over_tour,
        enemy_audit,
        party_notice,
        event_skipped,
        story_resume,
        save_dump,
        capture_at,
        party_styles,
        #[cfg(feature = "perf-diag")]
        perf_dir,
        frame_rate,
        paths: _,
        load_image: _,
        ahead_key: _,
        form_moves: _,
        form_moves_chain: _,
    } = options;
    let mut timer = LoadTimer::new();
    let source = Arc::new(ProbeSource::bind_session(&args[0], &args[1])?);
    timer.mark("source binding");
    if let Some(path) = enemy_audit {
        ProbeSource::bind(&args[0], &args[1])?.verify_full_source()?;
        source.verify_session()?;
        let catalog = enemy_catalog::Catalog::load(&source)?;
        let path = source.output_path(&path)?;
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        let report = catalog.audit(&source, basic_fk);
        serde_json::to_writer_pretty(&mut file, &report)?;
        file.write_all(b"\n")?;
        ProbeSource::bind(&args[0], &args[1])?.verify_full_source()?;
        eprintln!("Enemy corpus inspection complete; see retained per-entry verdicts.");
        return Ok((crate::host::Part::finished(), args));
    }
    // Validate the log path now; the file is created only after admission.
    let log_path = match log_path {
        Some(path) => {
            let path = source.output_path(&path)?;
            if path.exists() {
                return Err("test room log must be new".into());
            }
            Some(path)
        }
        None => None,
    };
    let autoplay = match autoplay {
        Some(dir) => {
            // Guard a file inside the directory: the directory itself exists.
            source.output_path(&dir.join("test-room-00.png"))?;
            if !dir.is_dir() || std::fs::read_dir(&dir)?.next().is_some() {
                return Err("autoplay capture directory must exist and be empty".into());
            }
            Some(dir)
        }
        None => None,
    };
    timer.mark("captures and options");
    eprintln!("Validating the selected KH2FM source, then decoding the test room...");
    let mut loaded = load(&source, &args[2], basic_fk, load_image.as_ref())?;
    // The motion sets the load read many times are not needed in play.
    data::motion::release_motion_sets();
    let mut timer = LoadTimer::new();
    let catalog = enemy_catalog::Catalog::load(&source)?;
    timer.mark("enemy catalog");
    eprintln!(
        "Enemy catalog: {} entries, {} unclassified candidates, {} classification issues",
        catalog.entries.len(),
        catalog
            .entries
            .iter()
            .filter(|e| e.category == enemy_catalog::Category::Unresolved)
            .count(),
        catalog.issues.len()
    );
    let mut gallery = enemy_gallery::EnemyGallery::new(source.clone(), catalog, basic_fk);
    gallery.target_params = Some(enemy_battle::target_params(&source)?);
    gallery.lock_range = Some(enemy_battle::lock_range(&source)?);
    timer.mark("enemy gallery");
    eprintln!(
        "Decoded in {:.0} ms.",
        started.elapsed().as_secs_f64() * 1e3
    );
    // Beside the room's configuration; unattended runs keep the defaults
    // unless `KH2RW_SETTINGS_FILE` names a file (measuring runs).
    let mut settings = settings_room::SettingsRes::new(
        source.clone(),
        autoplay
            .is_none()
            .then(|| {
                args[2]
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join("kh2fm-settings.json")
            })
            .or_else(|| std::env::var_os("KH2RW_SETTINGS_FILE").map(PathBuf::from)),
        loaded.language.take(),
    )?;
    if let Some(cap) = frame_rate {
        settings.current.vsync = false;
        settings.current.custom_frame_cap = cap.is_some();
        settings.current.frame_cap = 0;
        if let Some(cap) = cap {
            settings.current.custom_cap = cap;
        }
    }
    let log = match log_path {
        Some(path) => Some(OpenOptions::new().write(true).create_new(true).open(path)?),
        None => None,
    };
    let mut poses = HashMap::new();
    for (action, clip) in &loaded.kit.actions {
        poses.insert(*action, *clip);
    }
    let stay = loaded.stay;
    let arrival = loaded.arrival;
    let first_room = loaded.area.as_ref().map(|(_, a)| (a.world, a.area));
    let step_bank = loaded
        .area
        .as_ref()
        .and_then(|(_, a)| step_room_bank(&loaded.step_info, a.world, a.area));
    let ambient = loaded
        .area
        .as_ref()
        .and_then(|(_, a)| room_ambient(&loaded.step_info, a.world, a.area));
    let warm_sounds = loaded.area.as_ref().map_or_else(Vec::new, |(_, a)| {
        super::room_area::neighbour_ambients(&loaded.step_info, a)
    });
    let area_res = loaded.area.map(|area| {
        area_setup(
            area,
            arrival,
            !stay && !soak && !room_survey && !stay_test(),
        )
    });
    let talk_room = loaded.npc.is_some();
    let mut player = Player::new(loaded.spawn.to_array(), loaded.yaw);
    player.ceiling_stop = loaded.sstm.ceiling_stop;
    let equipment = room_equipment();
    let ability_slots = loaded.abilities.inventory.slots.clone();
    let tour = if ability_tour {
        let camp = loaded
            .camp
            .as_ref()
            .ok_or("ability tour requires camp assets")?;
        Some(if journal_tour {
            journal_tour::tour(&loaded.abilities.inventory)
        } else if party_camp_tour {
            party_camp_tour::tour(loaded.abilities.inventory.slots.clone())
        } else if badge_tour {
            prize_room::badge_tour(&loaded.abilities.inventory)
        } else if gear_tour {
            gear_tour::tour(
                &camp.items.table,
                &loaded.abilities.owned,
                loaded.abilities.inventory.slots.clone(),
                gear_tour_quick,
            )
        } else {
            ability_inventory::Tour::new(&camp.items.table, &loaded.abilities.inventory)
        })
    } else {
        None
    };
    let magic_shift = scheduled.magic_shift(magic_form);
    let captures = scheduled.captures(
        magic_shift,
        capture_at.as_ref(),
        schedule.as_ref(),
        tour.as_ref(),
        talk_room,
    );
    let autoplay_end = scheduled.end(
        magic_shift,
        soak_ticks,
        capture_at.as_ref(),
        schedule.as_ref(),
        tour.as_ref(),
        talk_room,
    );
    player.abilities = loaded.abilities.build(&ability_slots, &equipment);
    player.fmab = std::mem::take(&mut loaded.fmab);
    if autoplay.is_some() {
        // The unattended run strikes Sora with blows and recovers with
        // Retaliating Slash (ability bit 101) or Aerial Recovery, and guards;
        // the room starts with every ability unequipped.
        player.abilities.set(101);
        player.abilities.set(player::abilities::bit::GUARD);
        player
            .abilities
            .set(player::abilities::bit::AERIAL_RECOVERY);
    }
    if let Some(h) = &loaded.hud {
        player.mp = magic::Mp::new(h.stats.1);
    }
    // The rivals' kit: the room's starting one, shared with the room Sora.
    let base_clip_poses = Arc::new(std::mem::take(&mut loaded.kit.clip_poses));
    let rival_kit = Arc::new(rival::RivalKit {
        captures: super::boss::captures_registered(),
        params: loaded.params,
        clips: loaded.kit.clips.clone(),
        poses: poses.clone(),
        clip_poses: base_clip_poses.clone(),
        target_shape: loaded.kit.target_shape,
        body: loaded.kit.body.clone(),
        target_radius: loaded.kit.target_radius,
    });
    let spell_fx_resource =
        spell_fx::SpellFx::new(loaded.magic.as_ref().and_then(|m| m.texcommon.clone()));
    // The room's stock with every Keyblade, armor and accessory it owns.
    let owned_stock = gear::with_owned_equipment(room_stock(), &loaded.abilities.owned);
    crate::save_files::keep_chain_room(&args);
    let mut game = Game {
        tours: Tours {
            enemy: enemy_tour,
            enemy_battle: enemy_battle_tour,
            sephiroth: sephiroth_tour,
            magic: magic_tour,
            growth: growth_tour,
            prize: prize_tour,
            npc: npc_tour,
            save_point: save_point_tour,
            journal: journal_tour,
            badge: badge_tour,
            deck: deck_tour,
            limit: limit_tour,
            limit_form: limit_form_tour,
            place: place_tour,
            party_items: party_items_tour,
            party_camp: party_camp_tour,
            summon: summon_tour,
            party_hit: party_hit_tour,
            party_anim: party_anim_tour,
            chest: chest_tour,
            crowd: crowd_tour,
            piece: piece_tour,
        },
        ability_tour: tour,
        boss_fight,
        sephiroth,
        sephiroth_result,
        params: loaded.params,
        clips: loaded.kit.clips,
        world: loaded.world,
        sora: fighter::Fighter::new(player),
        rivals: Vec::new(),
        rival_kit: Some(rival_kit),
        ext: extension::no_extension(),
        room_start: (loaded.spawn.to_array(), loaded.yaw),
        versus: false,
        local_slot: 0,
        replica: false,
        poses,
        clip_poses: base_clip_poses,
        tick: 0,
        log,
        drive: None,
        voices: loaded.voices.take(),
        actor_held: HashMap::new(),
        party: loaded
            .party
            .into_iter()
            .enumerate()
            .map(|(i, kind)| {
                start_member(i, kind, loaded.spawn.to_array(), loaded.yaw, &party_styles)
            })
            .collect(),
        items: loaded.items.map(|src| {
            item_room::ItemRt::new(
                src,
                ROOM_ITEM_SLOTS.to_vec(),
                ROOM_ITEM_SLOTS.to_vec(),
                owned_stock,
            )
        }),
        magic: loaded.magic.map(|src| {
            let mut levels = [0u8; 6];
            for (t, item) in ELEMENT_ITEMS.iter().enumerate() {
                levels[t] = ROOM_STOCK
                    .iter()
                    .find(|(i, _)| i == item)
                    .map_or(0, |&(_, n)| n);
            }
            magic_room::MagicRt::new(src, levels)
        }),
        wall: wall_hit::WallHit::new(
            loaded.sstm,
            std::mem::take(&mut loaded.atkp),
            std::mem::take(&mut loaded.wall_blade),
        ),
        enemy: None,
        display: Vec::new(),
        summons: loaded.summons.take(),
        summon: None,
        // The camp's new-game config (FUN_1402e4fc0).
        config_flags: 0x40b,
        summon_stick: [0.; 3],
        outfit_tour,
        move_runner: move_runner::Runner::new(source.clone()),
        mod_attacks: Vec::new(),
        mod_ui: super::mod_ui::ModUi::default(),
        talking: false,
        save: game_save::SaveState {
            items: std::mem::take(&mut loaded.item_rows),
            dump: save_dump,
            args: args[..3].to_vec(),
            ..Default::default()
        },
        reaction_commands: None,
        reaction: Default::default(),
        offers_seen: 0,
        menu_object_skin: None,
        object_deck: None,
        partner_lead: None,
        mission: None,
        mickey: None,
        current_event: Default::default(),
        treasure: start_treasure(),
        vibrations: start_vibrations(&mut loaded.vibration),
        pose_display: start_pose_display(),
        summon_asks: start_summon_asks(),
        mickey_state: start_mickey_state(),
        mission_state: start_mission_state(),
        sound_state: start_sound_state(&mut loaded.step_info, step_bank, ambient, warm_sounds),
        menu_asks: start_menu_asks(),
        input_queues: start_input_queues(),
        target_state: start_target_state(
            loaded.kit.target_shape,
            loaded.kit.head_shape,
            &loaded.kit.push_shapes,
            &loaded.kit.obj_shapes,
            loaded.kit.item_point,
        ),
        fx_state: start_fx_state(),
        hit_state: start_hit_state(),
        party_state: start_party_state(
            party_hit_tour,
            party_anim_tour,
            &mut loaded.party_reload,
            party_notice,
        ),
        body_display: start_body_display(loaded.kit.weapon_name.clone()),
        unattended: start_unattended(
            autoplay,
            show_collision,
            perf_overlay,
            captures,
            autoplay_end,
            magic_tour,
            outfit_tour,
            room_survey,
            soak,
            magic_form,
            magic_shift,
        ),
        sound_requests: start_sound_requests(),
        screen_state: start_screen_state(),
        world_signals: start_world_signals(event_skipped, story_resume),
        actor_state: super::room_state::ActorState {
            actor_poses: HashMap::new(),
            actor_bones: HashMap::new(),
            actor_centres: HashMap::new(),
            actor_scan: HashMap::new(),
        },
        limits: start_limits(limit, &mut loaded.second_deck, &mut loaded.party_limits),
        battle_rules: start_battle_rules(),
        sora_record: start_sora_record(
            loaded.abilities,
            equipment,
            ability_slots,
            &mut loaded.kit.attack,
        ),
    };
    game.event(loaded.summary);
    if let Some(room) = first_room {
        first_room_sound(&mut game, room);
    }
    game.refresh_gear();
    {
        let Game {
            party,
            sora_record: crate::test_room::room_state::SoraRecord { ability_source, .. },
            ..
        } = &mut game;
        for m in party.iter_mut() {
            m.abilities = party_room::member_abilities(ability_source, &m.save);
        }
    }
    game.event(serde_json::json!({"event":"ability_inventory","slots":game.sora_record.ability_slots,
        "ap_budget":game.sora_record.ability_source.inventory.ap,"growth_tiers":game.sora_record.ability_source.inventory.growth}));
    let drop_view = item_drop_view::load(&source);
    let mut drive_fx = drive_fx::DriveFx::default();
    game.reaction_commands = loaded.reaction_commands.take();
    game.sora_record.sora_weight = loaded.sora_weight;
    if let Some(src) = loaded.forms.take() {
        drive_fx = drive_setup(
            &mut game,
            src,
            &source,
            loaded.enemy_character,
            loaded.kit.pax.take(),
            area_res.as_ref(),
        );
    }
    let output = if loaded.banks.numbers().is_empty() {
        None
    } else {
        match audio::Output::open() {
            Ok(output) => Some(output),
            Err(error) => {
                eprintln!("Sound output unavailable: {error}");
                None
            }
        }
    };
    game.event(
        serde_json::json!({"event":"audio","banks":loaded.banks.numbers(),
        "output":output.is_some(),"rate":audio::RATE}),
    );
    let audio = Audio {
        output,
        banks: loaded.banks,
        alarm: false,
        menu_pause: 0,
        ambient: None,
        placed: HashMap::new(),
        owned: HashMap::new(),
    };
    let (talk, npc_model) = talk_setup(&mut game, loaded.npc, loaded.area_talk, loaded.spawn);
    let (effects, effect_atlas) = effects_setup(&mut game, loaded.effects);
    super::area_enemies::end_walk();
    super::story_drive::part_start();
    if let Some(a) = &area_res {
        let setup = &a.current.state.setup;
        game.event(serde_json::json!({"event":"area_start","world":a.current.world,
            "area":a.current.area,"programs":a.current.programs,
            "shops":a.current.shops.iter().map(|s| s.signal).collect::<Vec<_>>(),
            "gates":a.current.gates.iter().map(|g| (g.signal, g.command)).collect::<Vec<_>>(),
            "enemy_level":a.source.progress().battle_level(setup.battle_level, a.current.world),
            "bob_models":a.current.bobs.models.len(),
            "bobs_unread":a.current.bobs.models.iter().filter(|m| m.is_none()).count(),
            "bob_levels":a.current.bobs.models.iter().flatten().map(|b| b.far.len() + 1).collect::<Vec<_>>(),
            "members":format!("{:x?}", a.current.members),
            "bg_mask":format!("{:#x}", setup.bg_mask),"battle_level":setup.battle_level,
            "bgm":setup.bgm,"camera_mode":setup.camera_mode,
            "events":setup.events.iter().map(|e| format!("{e:?}")).collect::<Vec<_>>(),
            "spawns":setup.spawns.iter().map(|r| format!("{:x}{}", r.name, if r.deferred {" (deferred)"} else {""})).collect::<Vec<_>>(),
            "save_points":a.current.save_points.iter().map(|(p, _)| p.to_array()).collect::<Vec<_>>()}));
    }
    let enemy_model = loaded.enemy.map(|e| {
        enemy_setup(
            &mut game,
            e,
            loaded.spawn,
            loaded.sstm,
            loaded.enemy_weight,
            loaded.sora_weight,
            &loaded.kit.obj_shapes,
            area_res.as_ref(),
        )
    });
    game.save.world = area_res.as_ref().map(|a| a.current.world);
    game.battle_rules.colosseum_prize = area_res
        .as_ref()
        .is_some_and(|a| boss::has_colosseum_prize(&a.current.state));
    game.battle_rules.struggle_prize = area_res
        .as_ref()
        .is_some_and(|a| struggle_orbs::has_prize(&a.current.state));
    if let Some(a) = area_res.as_ref() {
        struggle_orbs::note_hercules_prize(&a.current.state);
    }
    if let Some(image) = &load_image {
        game_save::apply_game(&mut game, image);
    }
    // The first area's members stand at its entrance's FRIEND places, not
    // inside Sora (party_room/entry.rs).
    if let Some(a) = &area_res {
        party_room::place_at_entrance(&mut game, party_room::friend_places(&a.current.spawns));
    }
    debug_menu::tour_spell_tiers(&mut game);
    // FUN_1403f2290 after the magic slots are built: the shortcut slots hold
    // their spells' current tiers.
    if let Some(m) = &game.magic {
        game.sora_record.shortcuts = m.current_shortcuts(game.sora_record.shortcuts);
    }
    let unattended_input = game.unattended.autoplay.is_some();
    if let Some(e) = extension.as_mut() {
        e.setup_game(&mut game, &args)?;
    }
    // The room's camera row (FUN_1403aa850 as the player is made).
    let row = area_res
        .as_ref()
        .and_then(|a| {
            follow_camera::area_row(
                a.current.state.setup.camera_mode,
                a.source.camera_row_flag(a.current.world, a.current.area),
            )
        })
        .unwrap_or(follow_camera::OUTDOOR);
    if let Some(a) = &area_res {
        game.event(
            serde_json::json!({"event":"camera_row","world":a.current.world,
            "area":a.current.area,"kind":a.current.state.setup.camera_mode,
            "radius":row.radius,"fov":row.fov}),
        );
    }
    let mut camera = FollowCamera::new(
        row,
        &camera_input(
            &game.sora.player,
            game.sora.player.position,
            game.params.run_speed,
        ),
    );
    if let Some(a) = &area_res {
        camera.enter_area_kind(a.current.state.setup.camera_mode);
    }
    let rig = CameraRig {
        camera,
        previous_position: game.sora.player.position,
        mouse_counts: Vec2::ZERO,
        mouse_gain: 1.,
        recenter_queued: false,
        was_first_person: false,
        was_aiming: false,
        fade: FadeRamp::SHOWN,
        collision_hits: 0,
        collision: CameraCollision::new(&loaded.room),
        extra_view: None,
    };
    eprintln!(
        "Test room ready (the original PC bindings). WASD moves (Left Alt walks), Space/Backspace jump, Enter/left-click decides (Attack), Up/Down choose a command, right-click/Right Shift guards, F/Right Ctrl reacts (Talk), M opens the menu, the mouse turns the camera, middle-click/Right Alt recentres, F3 opens the debug menu (F2 its help), Esc exits."
    );
    // The host adds the per-frame record (`--perf`) to the app (host::run).
    #[cfg(feature = "perf-diag")]
    let _ = perf_dir;
    let window_title = extension
        .as_ref()
        .and_then(|e| e.window_title())
        .unwrap_or_else(|| "Kingdom Hearts II Re:Written (test room; quarantined source) | WASD move, Space jump, Enter/LMB attack, RMB guard, F talk, M menu, F3 debug, Esc".into());
    // The PC version's key bindings; unattended runs keep the exe's
    // defaults so they read the same on any PC, and read no device at all
    // (a controller reaches every window, focused or not).
    let input_assign = if unattended_input {
        input::Assign::Fixed(input::Devices::None)
    } else {
        input_assign
    };
    let mut controls = crate::pc_controls::load(input_assign, unattended_input);
    // The Game Settings overlay's saved Key Configuration.
    if !unattended_input && let Some(keys) = &settings.current.keys {
        keys.apply(&mut controls.bindings);
    }
    let part_args = args.clone();
    let room = RoomPart {
        area_res,
        talk,
        loaded: PartLoaded {
            music: loaded.music,
            camp: loaded.camp,
            journal: loaded.journal,
            game_over: loaded.game_over,
            spawn: loaded.spawn,
            yaw: loaded.yaw,
            room: loaded.room,
            arena_mesh: loaded.arena_mesh,
            hud: loaded.hud,
            menu_friends: loaded.menu_friends,
            kit: PartKit {
                actor: loaded.kit.actor,
                weapon: loaded.kit.weapon,
            },
        },
        game,
        source,
        settings,
        args,
        load_image,
        game_over_tour,
        soak,
        soak_rooms,
        soak_rooms_every,
        room_survey,
        survey_rooms,
        survey_settle,
        survey_ms,
        controls,
        clock_from,
        enemy_model,
        effect_atlas,
        npc_model,
        rig,
        started,
        audio,
        effects,
        drive_fx,
        spell_fx_resource,
        drop_view,
        gallery,
    };
    let part = crate::host::Part::new(window_title, move |app: &mut crate::host::PartApp| {
        install_room(app, room);
    });
    Ok((part, part_args))
}

/// `KH2RW_ROOM_STAY=1` [test aid]: unattended area runs stand still instead
/// of walking anywhere, also those a chain starts (a room given back after
/// a made scene, whose config the game writes).
pub(super) fn stay_test() -> bool {
    visual::env::is_set("KH2RW_ROOM_STAY")
}

/// The first area's `AreaRes`: the script place, the world point, the music,
/// the banner and, after a world change, the fade in from black.
fn area_setup(
    (mut source, mut current): (crate::area::AreaSource, crate::area::LoadedArea),
    arrival: u8,
    explore: bool,
) -> AreaRes {
    let here = (current.world, current.area, current.state.entrance);
    enemy::world::set_place(enemy::world::Place {
        world: current.world,
        area: current.area,
        entrance: current.state.entrance,
        programs: current.programs,
    });
    if current.world_points.contains(&true) {
        source
            .progress_mut()
            .enter_world_point(current.world, current.area);
    }
    AreaRes {
        music: Some(std::mem::take(&mut current.music)),
        rendered: current.npcs.len(),
        loads: 0,
        bg_mask: current.state.setup.bg_mask,
        banner: place_banner(&source, current.world, current.area),
        guide: None,
        guide_hold: 0,
        visited: std::iter::once((current.world, current.area)).collect(),
        groups: Vec::new(),
        source,
        current,
        previous: None,
        came_from: None,
        pending: None,
        // FUN_1401561b0 mode 1: a world change fades in from black over
        // n = 15 with no iris.
        transition: (arrival == 1).then(|| {
            let mut fade = Fade::default();
            fade.fade_in(15, false);
            Transition {
                stage: Stage::Opening,
                iris: None,
                fade,
                target: here,
                arrival: None,
                job: None,
            }
        }),
        explore,
        talk_npc: None,
        was_talking: false,
    }
}

/// The first room's 12soundinfo row: 3D rate, reverb, spot sounds (a room
/// change sets them in `area_transition`).
fn first_room_sound(game: &mut Game, (world, area): (u8, u8)) {
    game.sound_state.sound_range =
        audio::spatial::silence_range(room_rate(&game.sound_state.step_info, world, area));
    let row = game
        .sound_state
        .step_info
        .as_ref()
        .filter(|(w, _)| *w == world);
    game.sound_state.reverb_wet =
        audio::reverb::PRESET_WET * audio::reverb::level(row.map_or(-1, |(_, i)| i.reverb(area)));
    if let RoomWorld::Map(map) = &game.world {
        game.sound_requests.spots =
            spot_sounds::collect(map.collision(), row.and_then(|(_, i)| i.spot(area)));
    }
}

/// The Drive forms (`DriveRt`), their effects and prize sprites
/// (`DriveFx`), the gauge, and the place's body from the first frame.
fn drive_setup(
    game: &mut Game,
    mut src: drive_room::FormSources,
    source: &Arc<ProbeSource>,
    enemy_character: u16,
    kit_pax: Option<data::object_effect::Pax>,
    area_res: Option<&AreaRes>,
) -> drive_fx::DriveFx {
    let drive_fx = drive_fx::DriveFx::new(
        src.texcommon.take(),
        src.prize_pax.take(),
        src.prize_tt_pax.take(),
        src.prize_po_pax.take(),
    );
    let mut d = drive_room::DriveRt::new(src, Arc::clone(source), enemy_character);
    if let Some(p) = kit_pax {
        d.paxes.insert(0, Arc::new(p));
    }
    game.sora.player.drive.max = drive_room::ROOM_DRIVE_MAX;
    // Test-room choice: the gauge starts full (FUN_1403c2020), so every
    // owned form can be tried at once; unattended runs keep it empty.
    if game.unattended.autoplay.is_none() {
        game.sora.player.drive.refill();
    }
    game.event(serde_json::json!({"event":"drive_forms","form_objects":d.src.form_objects,
        "commands":d.src.form_command,"owned":d.forms.owned,
        "records":d.forms.records.iter().map(|r| serde_json::json!({"level":r.level,"keyblade":r.keyblade,
            "abilities":r.abilities})).collect::<Vec<_>>(),"enemy_character":enemy_character}));
    game.drive = Some(d);
    // The room's body is the place's (`memt`), from its first frame.
    if let Some(area) = area_res {
        let player = player::light_cycle::place_player(
            area.current.members.player,
            area.current.state.setup.missions.iter().map(|m| m.0),
        );
        drive_room::start_on_place(game, player);
    }
    drive_fx
}

/// The room's own enemy (the Shadow): its runtime on `game`, Sora's
/// vitals against it and the gear refresh; returns its model.
#[allow(clippy::too_many_arguments)]
fn enemy_setup(
    game: &mut Game,
    e: super::room_enemy::EnemySource,
    spawn_at: Vec3,
    sstm: player::actor_physics::Sstm,
    enemy_weight: f32,
    sora_weight: f32,
    sora_obj_shapes: &[data::object_collision::Entry],
    area_res: Option<&AreaRes>,
) -> data::model_inspection::InspectionModel {
    let spawn = spawn_at + e.offset;
    let to_sora = spawn_at - spawn;
    let mut enemy = Shadow::new(spawn.to_array(), to_sora.x.atan2(to_sora.z), e.stats, sstm);
    // [Test] Mythril Studio's Play: the room's Shadow is never defeated.
    enemy.endless = visual::env::is_set("KH2RW_ENDLESS_SHADOW");
    game.event(serde_json::json!({"event":"enemy","hp":e.stats.max_hp,"defense":e.stats.defense,
        "damage_cap":e.stats.cap,"damage_min":e.stats.min,"sora_strength":e.sora.strength,
        "hit_spheres":e.body.len(),"blade_groups":e.blade.keys().collect::<Vec<_>>(),"position":spawn,
        "claw_groups":e.claws.iter().map(|(g, v)| (g.to_string(), v.len())).collect::<HashMap<_, _>>(),
        "claw_windows":e.clips.0.iter().filter(|(_, c)| !c.windows.is_empty()).map(|(s, c)| (s.to_string(), c.windows.clone())).collect::<HashMap<_, _>>(),
        "sora_hit_spheres":e.sora_body.len(),"target_reach":e.target_reach,"sora_target":format!("{:?}", e.sora_target),"shadow_attacker":format!("{:?}", e.shadow_attacker),
        "obj_shapes":format!("{:?}", e.obj_shapes),"weight":enemy_weight,
        "sora_obj_shapes":format!("{:?}", sora_obj_shapes),"sora_weight":sora_weight}));
    let model = e.model;
    game.sora.vitals = fighter::Vitals {
        attacker: e.sora,
        target: e.sora_target,
        hp: e.sora_target.max_hp,
        ..fighter::Vitals::default()
    };
    game.enemy = Some(EnemyRuntime {
        sora_target_radius: e.sora_target_radius,
        // The test room's own Shadow stays out of the Light Cycle's
        // missions (it is not in their spawn groups).
        // [Test] `KH2RW_NO_TEST_SHADOW=1` (Mythril Studio's Play, unless its
        // Settings ask for the Shadow) keeps it out too.
        enabled: !game.tours.enemy_battle
            && !game.sephiroth
            && !game.boss_fight
            && !visual::env::is_set("KH2RW_NO_TEST_SHADOW")
            && !area_res.is_some_and(|a| {
                a.current
                    .state
                    .setup
                    .missions
                    .iter()
                    .any(|(id, _)| player::light_cycle::MISSIONS.contains(id))
            }),
        // FUN_1403ee1d0 at the end of the area loader: the area's op
        // 0x1e level when it gives one (hb01 btl 75: 80), else the story's
        // `btlv` sum. With no area the config's level stands in.
        battle_level: area_res.map_or(e.battle_level, |a| {
            a.source
                .progress()
                .battle_level(a.current.state.setup.battle_level, a.current.world)
                as u16
        }),
        clips: e.clips,
        body: e.body,
        targets: e.targets,
        blade: [e.blade.clone(), e.blade],
        steps: e.steps,
        atkp: e.atkp,
        difficulty: e.difficulty,
        enemy,
        rng: ScriptRandom::default(),
        claws: e.claws,
        shadow_attacker: e.shadow_attacker,
        sora_body: e.sora_body,
        target_reach: e.target_reach,
        claws_now: Vec::new(),
        mod_claws: Vec::new(),
        mod_untouchable: Vec::new(),
        last_attacker: party_room::Attacker::Sora,
        hits_landed: 0,
        obj_shapes: e.obj_shapes,
        weight: enemy_weight,
        ids: combat::AttackIds::default(),
        instance_ids: HashMap::new(),
        instance_seen: HashMap::new(),
        next_group: 0x100,
        claw_previous: HashMap::new(),
        exp_rule: e.exp,
        prize: e.prize,
        sora_levels: e.sora_levels,
        exp_total: 0,
        party_exp: 0,
        party_bonuses: Vec::new(),
        munny: 0,
        orbs: Vec::new(),
        drops: Vec::new(),
        next_drop: 0,
        was_dead: false,
        learned: Vec::new(),
        numbers_dirty: false,
        panels: Vec::new(),
        level_effect: false,
        heal_ticks: 0.,
        bonus_taken: Vec::new(),
        exp_popups: Vec::new(),
        munny_pickups: Vec::new(),
        previous: HashMap::new(),
        indices: Vec::new(),
        hit_sounds: e.hit_sounds,
        hit_effects: e.hit_effects,
        rows: e.rows,
        sound_tick: None,
    });
    // The combat numbers start without the equipment's share: add it.
    game.sora_record.gear = player::equipment_stats::Totals::start(0, 0, 0, 0);
    game.refresh_gear();
    model
}

/// The room's talk window: the talk room's townsperson (and his model), or
/// the area's talk text for the townspeople, which `field_npc_tick` points
/// at the nearest one.
fn talk_setup(
    game: &mut Game,
    npc: Option<super::field_npcs::NpcSource>,
    area_talk: Option<super::room_area::AreaTalk>,
    spawn: Vec3,
) -> (
    Option<Talk>,
    Option<data::model_inspection::InspectionModel>,
) {
    match npc {
        Some(n) => {
            let position = spawn + n.offset;
            game.event(serde_json::json!({"event":"npc","position":position.to_array(),"yaw":n.yaw,
            "frames":n.frames.len(),"target_shape":format!("{:?}", n.target),
            "lines":n.lines.iter().map(|(k, v)| (format!("{k:#x}"), v.len())).collect::<HashMap<_, _>>(),
            "text_colour":format!("{:#010x}", n.colour),"window_texel_scale":n.sheet.texel_scale,
            "font_texel_scale":n.font.texel_scale}));
            (
                Some(Talk {
                    reaction_shape: None,
                    spawn_command: 0,
                    position,
                    yaw: n.yaw,
                    home_yaw: n.yaw,
                    tick: 0,
                    frames: n.frames,
                    bones: n.bones,
                    loop_start: n.loop_start,
                    target: n.target,
                    // Its TARGET shape (load_npc) is the marker's too.
                    mark: Some(n.target),
                    indices: Vec::new(),
                    sheet: n.sheet,
                    font: n.font,
                    lines: n.lines,
                    colour: n.colour,
                    palette: n.palette,
                    label: n.label,
                    script: n.script,
                    active: None,
                    current: None,
                    closing: Vec::new(),
                    wait: 0.,
                    camera: None,
                    dissolve: 0,
                    snapshot: false,
                    fade_in: false,
                    mod_window: None,
                }),
                Some(n.model),
            )
        }
        None => (
            area_talk.map(|t| Talk {
                reaction_shape: None,
                spawn_command: 0,
                // Pointed at the nearest townsperson by field_npc_tick; far
                // away until then so no reaction shows.
                position: Vec3::splat(1.0e9),
                yaw: 0.,
                home_yaw: 0.,
                tick: 0,
                frames: vec![Vec::new()],
                bones: vec![HashMap::new()],
                loop_start: 0,
                target: Shape {
                    bone: 0,
                    offset: Vec3::ZERO,
                    pos_h: 0.,
                    radius: 0.,
                    height: 0.,
                },
                mark: None,
                indices: Vec::new(),
                sheet: t.sheet,
                font: t.font,
                lines: HashMap::new(),
                colour: t.colour,
                palette: t.palette,
                label: t.label,
                script: Vec::new(),
                active: None,
                current: None,
                closing: Vec::new(),
                wait: 0.,
                camera: None,
                dissolve: 0,
                snapshot: false,
                fade_in: false,
                mod_window: None,
            }),
            None,
        ),
    }
}

/// The room's effects (the Keyblade's, the enemy's and the system's PAX)
/// and their texture atlas, from what the load read.
fn effects_setup(
    game: &mut Game,
    effects: Option<super::room_effects::EffectSources>,
) -> (Effects, Option<visual::effects::Atlas>) {
    match effects {
        Some(e) => {
            game.event(serde_json::json!({"event":"effects","weapon_pax":e.weapon.name,
            "weapon_elements":e.weapon.elements.len(),"enemy_pax":e.enemy.as_ref().map(|p| p.name.clone()),
            "atlas_size":e.atlas.size,"atlas_texels":e.atlas.texel_size,"atlas_hd":e.atlas.hd,
            "atlas_alignment":e.atlas.alignment}));
            let weapon = Arc::new(e.weapon);
            let size = if e.atlas.hd {
                e.atlas.size
            } else {
                e.atlas.texel_size
            };
            game.sound_requests.enemy_voice_banks = e.enemy_voices.clone();
            (
                Effects {
                    weapon: Some(Arc::clone(&weapon)),
                    room_weapon: Some(weapon),
                    enemy: e.enemy.map(Arc::new),
                    enemy_paxes: e
                        .enemy_paxes
                        .into_iter()
                        .map(|(id, p)| (id, Arc::new(p)))
                        .collect(),
                    enemy_banks: e.enemy_banks,
                    system: e.system.map(Arc::new),
                    running: Vec::new(),
                    rng: ::effect::Rng::default(),
                    quads: Vec::new(),
                    view_inverse: Mat4::IDENTITY,
                    uv_scale: [1. / size[0] as f32, 1. / size[1] as f32],
                    reported: Vec::new(),
                    hit_lcg: 1,
                },
                Some(e.atlas),
            )
        }
        None => (
            Effects {
                weapon: None,
                room_weapon: None,
                enemy: None,
                enemy_paxes: HashMap::new(),
                enemy_banks: HashMap::new(),
                system: None,
                running: Vec::new(),
                rng: ::effect::Rng::default(),
                quads: Vec::new(),
                view_inverse: Mat4::IDENTITY,
                uv_scale: [1.; 2],
                reported: Vec::new(),
                hit_lcg: 1,
            },
            None,
        ),
    }
}

/// The room's own resources and its systems, in order. `RoomSet` names the
/// places an extension can order its systems around.
pub fn room_systems(app: &mut crate::host::PartApp) {
    {
        app.init_resource::<debug_menu::DebugMenu>()
            .init_resource::<perf_overlay::PerfOverlay>()
            .init_resource::<enemy_battle_tour::Checks>()
            .init_resource::<area_enemies::AreaEnemies>()
            .init_resource::<sephiroth::Fight>()
            .init_resource::<boss_fight::Fight>()
            .init_resource::<minigame_room::Minigames>()
            .init_resource::<minigame_room::MinigameLink>()
            .init_resource::<skateboard_room::Boards>()
            .init_resource::<carpet_room::Carpet>()
            .init_resource::<super::nm_gun::NmGun>()
            .init_resource::<light_cycle_race::CycleBody>()
            .init_resource::<pooh_room::Pooh>()
            .init_resource::<pooh_room::PoohLink>()
            .add_systems(
                Startup,
                (
                    setup,
                    pause_for_autoplay,
                    camp_setup,
                    game_over::setup,
                    minigame_room::reset_course,
                ),
            )
            .add_systems(Update, settings_room::apply_settings)
            // A field whose arrival hands over to an event stays black.
            .init_resource::<story_events::ArrivalScreen>()
            .add_systems(Update, story_events::screen)
            .init_resource::<crate::game_settings::GameSettings>()
            .add_systems(
                Update,
                (
                    crate::game_settings::tick,
                    crate::game_settings::open_keys,
                    crate::game_settings::draw,
                )
                    .chain()
                    .in_set(RoomSet::GameSettings)
                    // Over everything the room draws.
                    .after(RoomSet::Finish),
            )
            .add_systems(Update, rumble_output)
            .add_systems(
                Update,
                room_touch::field_touch.run_if(crate::touch_controls::available),
            )
            .add_systems(
                FixedUpdate,
                (
                    read_pad.in_set(RoomSet::ReadPad),
                    (
                        shop_room::open,
                        world_menu_room::open,
                        camp_tick,
                        tutorial_pause::tick,
                        mission_choice::tick,
                        shop_room::shop_points,
                    )
                        .chain()
                        .in_set(RoomSet::CampTick),
                    game_over::tick,
                    command_layout::follow,
                    boss::mission_tick.in_set(RoomSet::MissionTick),
                    // An area change's leave over the still field (the field
                    // set does not run meanwhile, `field_running`).
                    area_tick
                        .run_if(super::room_area::area_held)
                        .before(RoomSet::Field),
                    (
                        // The command manager's reaction search and Triangle
                        // (FUN_1403b2340) run before Sora's update.
                        reaction_command::tick.in_set(RoomSet::ReactionCommand),
                        // A minigame has the last word on where Sora is.
                        (
                            simulate.in_set(RoomSet::Simulate),
                            minigame_room::tick,
                            skateboard_room::tick,
                            carpet_room::tick,
                            super::nm_gun::tick,
                            pooh_room::tick,
                        )
                            .chain()
                            .in_set(RoomSet::SoraMove),
                        (summon::tick, summon_picture::tick)
                            .chain()
                            .in_set(RoomSet::SummonTick),
                        area_tick,
                        enemy_battle::tick,
                        enemy_gallery::tick,
                        enemy_battle_tour::tick,
                        area_enemies::tick,
                        sephiroth::tick,
                        boss_fight::tick,
                        enemy_tour::tick,
                        (
                            field_npc_tick,
                            chest::tick,
                            mickey::tick,
                            crowd::tick,
                            piece::tick,
                            chest::count_journal,
                            unlock_all::sandbox_start,
                            chest::sync_holdings,
                            voice_partner::story_flags,
                            super::made_scenes::tick,
                            story_events::tick,
                            field_tutorial::tick,
                            area_reset::tick,
                            party_change::tick,
                            party_warp::tick,
                        )
                            .chain()
                            .in_set(RoomSet::FieldObjects),
                        talk_tick,
                        effects_tick.in_set(RoomSet::EffectsTick),
                        drive_fx::tick.in_set(RoomSet::DriveFxTick),
                        spell_fx::tick,
                        hud_tick.in_set(RoomSet::HudTick),
                        play_sounds.in_set(RoomSet::PlaySounds),
                        music_tick.in_set(RoomSet::MusicTick),
                    )
                        .chain()
                        .in_set(RoomSet::Field)
                        .run_if(field_running),
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    (
                        debug_menu::tick,
                        (
                            area_enemies::read_ahead,
                            boss::area_captures,
                            enemy_gallery::service,
                            enemy_assets::service,
                        )
                            .chain()
                            .in_set(RoomSet::EnemyService),
                        area_transition,
                        cleanup::run,
                        area_glow,
                        transition_time,
                        bg_visibility,
                        boss::map_tint,
                        area_music,
                        uv_scroll_tick,
                        texa_tick,
                        (bob_levels, bob_present).chain(),
                        field_npc_spawn_new,
                        (
                            field_npc_present,
                            chest::present,
                            mickey::present,
                            piece::present,
                            skateboard_room::present,
                            carpet_room::present,
                            super::nm_gun::present,
                            pooh_room::present,
                            light_cycle_race::present,
                        )
                            .in_set(RoomSet::ObjectPresent),
                        dissolve_present,
                        (camera_control, room_planes::apply).chain(),
                        first_person_fade,
                        game_over::camera,
                    )
                        .chain()
                        .in_set(RoomSet::AreaUpdate),
                    (
                        drive_room::present,
                        present.in_set(RoomSet::Present),
                        drive_room::thrown_keyblade.in_set(RoomSet::ThrownKeyblade),
                        present_enemy,
                        (enemy_gallery::present, present_spells, summon::present).chain(),
                        (
                            party_room::renumber,
                            party_room::swap_weapons,
                            party_room::present,
                            mickey::friends_fade,
                        )
                            .chain()
                            .in_set(RoomSet::PartyPresent),
                        drive_room::party_visibility,
                        present_npc,
                        present_effects,
                        (drive_fx::present, spell_fx::present).chain(),
                        item_drop_view::present,
                        (resize_hud, hud_present).chain(),
                        resize_scene,
                        afterimage.run_if(resource_exists::<Afterimage>),
                        compose_2d,
                        (
                            menu_friend::sync,
                            menu_model_present,
                            journal_model::present,
                        )
                            .chain()
                            .in_set(RoomSet::MenuModels),
                        (
                            camp_present,
                            game_over::present,
                            tutorial_pause::present,
                            mission_choice::present,
                            game_over::snap,
                            perf_overlay::sample,
                            perf_overlay::present.in_set(RoomSet::PerfPresent),
                        )
                            .chain()
                            .in_set(RoomSet::MenuPresent),
                        finish.in_set(RoomSet::Finish),
                        frame_stats,
                    )
                        .chain()
                        .in_set(RoomSet::Draw),
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    outfit::crown.after(drive_room::present),
                    (
                        super::face_animation::sora_asks,
                        super::face_animation::member_asks,
                        super::face_animation::npc_asks,
                        super::face_animation::animate,
                        crate::imported_model::animate,
                    )
                        .chain()
                        .after(drive_room::present)
                        .before(RoomSet::Finish),
                    super::user_look::present
                        .after(RoomSet::Present)
                        .before(RoomSet::Finish),
                    super::user_look::present_enemy
                        .after(RoomSet::Present)
                        .before(RoomSet::Finish),
                    outfit::hud_faces.before(RoomSet::Finish),
                ),
            );
    }
    // Code mods' hooks (docs/modding/code-mods-design.md).
    super::mod_hooks::add(app);
}

/// Runs this program with its arguments; `interactive` = started from the
/// launcher menu (keep the console open on an error).
pub fn main(args: Vec<PathBuf>, interactive: bool) -> std::process::ExitCode {
    match run(args, None) {
        Ok(AppExit::Success) => std::process::ExitCode::SUCCESS,
        Ok(_) => std::process::ExitCode::FAILURE,
        Err(e) => {
            eprintln!("Test room rejected: {e}");
            // Keep a double-clicked console open long enough to read the error.
            if interactive {
                eprintln!("Press Enter to close.");
                let _ = std::io::stdin().read_line(&mut String::new());
            }
            std::process::ExitCode::FAILURE
        }
    }
}

/// FUN_1403a2170's object budget before an area's op 4 sets it
/// (DAT_1405b22e4).
pub const AREA_CAPACITY: f32 = 10000.;
