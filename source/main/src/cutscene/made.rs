//! A made cutscene in the event player: a mod's `create/cutscenes` scene
//! (Mythril Studio's Cutscene Maker, `crate::mods::scenes`) played from the
//! document itself, sampled at each frame with `creator::scene` as the
//! Studio's stage samples it, so it looks the same in both.
//!
//! The event player's own parts run as for the game's scenes: the room
//! drawn by the field's renderer (`setup`, when the scene names one), the
//! pause list with Continue / Skip Scene, the clock (`tick`), the scene
//! picture and its blur pass, the unattended captures and the hand-off back
//! to the room, the Theater or the title (`finish`). What the event script
//! has no words for is this file's: the actors' eased places and turns,
//! their animation clips mixed by set and number (or a cutscene motion, or
//! the mod's own `.glb`), attachments to bones, the cameras and shots, the
//! fades, bars, shake and slow motion, the subtitles as text, the 2D faces
//! (`faces`), and every sound clip (event voices, bank sounds, music and
//! the mod's own `.wav` and `.ogg`). The models are drawn as the Studio
//! draws them (`test_room::spawn_model`), on the Studio's floor when the
//! scene names no room, and its effect tracks as the Studio's stage plays
//! them (`effects`). The game's own scenes never come here: with no made scene the
//! player is as it was. [rewrite design: the original has no made scenes]
//!
//! Frames here are the document's (60 a second); the event clock's frame
//! is half of it. `--captures` with a made scene names the scene's frames.
pub mod effects;
pub mod faces;
pub mod pictures;

use super::{
    Audio, BgGroups, Event, EventCamera, Overlay, Pause, Startup, StartupRes, blur, fx, layout,
    load, stage,
};
use crate::test_room::{FogMaterial, spawn_model};
use bevy::prelude::*;
use creator::scene::{self, Kind, Motion, Sound};
use data::model_inspection::InspectionModel;
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use event::Timeline;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use visual::area_fog::AddFogged;
use visual::overlay::Ui2dFrame;

/// The made scene an event run asks for: `--made <mod id>/<slug>`, an
/// `--event made:<mod id>/<slug>` (the Theater's queue), or the game's
/// scene `--event` names when a mod's scene replaces it. None: the game's
/// own scene plays.
pub fn wanted(args: &[PathBuf]) -> Option<&'static crate::mods::scenes::Scene> {
    let mut options = args.iter().skip(2);
    let mut event = None;
    while let Some(o) = options.next() {
        match o.to_str() {
            Some("--made") => {
                return options
                    .next()
                    .and_then(|v| v.to_str())
                    .and_then(crate::mods::scenes::find);
            }
            Some("--event") => event = options.next().and_then(|v| v.to_str()),
            _ => {}
        }
    }
    let event = event?;
    if let Some(key) = event.strip_prefix("made:") {
        return crate::mods::scenes::find(key);
    }
    let found = crate::mods::scenes::replacing(event);
    if let Some(s) = found {
        eprintln!(
            "{}",
            serde_json::json!({"event":"made_replaces","scene":s.key,"replaced":event})
        );
    }
    found
}

/// A motion read: sampled from the game's keys from its first tick for its
/// length, or a mod's animation laid on the skeleton frame by frame.
enum MotionData {
    Sampled {
        motion: Box<data::motion::InterpolatedMotion>,
        start: f32,
        length: f32,
    },
    Frames(Vec<Vec<[[f32; 4]; 4]>>),
}

impl MotionData {
    fn length(&self) -> f32 {
        match self {
            MotionData::Sampled { length, .. } => *length,
            MotionData::Frames(f) => (f.len() as f32).max(1.),
        }
    }
}

/// A sound clip playing: (track, clip, its first frame), its mixer key,
/// its fade-out in seconds (0 once started), and the frames it fades out
/// at and stops at.
type Playing = ((u64, usize, i64), u32, f32, f32, f32);

/// One actor or prop of the scene.
struct Actor {
    id: u64,
    model: Arc<InspectionModel>,
    root: Option<Entity>,
    entities: Vec<(usize, Entity)>,
    /// Its parts once spawned: ordinal, mesh and material.
    parts: Vec<(usize, Handle<Mesh>, Handle<FogMaterial>)>,
    own: HashMap<AssetId<FogMaterial>, (Color, AlphaMode)>,
    opacity: f32,
    posed: Option<String>,
    bones: Vec<scene::Matrix>,
    face: faces::Player,
    /// The bone its head turns by for a look (`scene::look`).
    look: Option<usize>,
    /// A `.glb` of the mod's own, posed by its own clips
    /// (`creator::scene::glb`; its `model` is then empty).
    glb: Option<Arc<scene::glb::GlbActor>>,
}

#[derive(Resource)]
pub(super) struct Made {
    doc: Value,
    key: String,
    length: f32,
    /// The scene's frame (60 a second) and the event tick it was moved at.
    frame: f32,
    last_tick: u64,
    actors: Vec<Actor>,
    /// Motions by what they are (imported ones by their actor too).
    motions: HashMap<(u64, Motion), Arc<MotionData>>,
    sounds: HashMap<Sound, audio::Clip>,
    /// Sound clips playing (track, clip, its first frame), their mixer
    /// keys and the frames they fade out at and stop at.
    started: Vec<Playing>,
    pitch: f32,
    next_key: u32,
    pictures: faces::Pictures,
    /// No room: the Studio's floor is drawn.
    floor: bool,
    /// The frame last shown and the places of what was posed at it.
    shown: f32,
    places: scene::Places,
}

/// The Studio stage's backdrop (`cutscene/stage.rs`), behind the floor.
const BACKDROP: [u8; 3] = [0x12, 0x16, 0x22];

/// A model of the game as the Studio's stage reads it
/// (`preview::read_model`): the archive's model and textures, its parts
/// merged by texture; and its look bone (`scene::look::look_bone`).
fn read_model(
    library: &mut Library,
    path: &str,
) -> Result<(InspectionModel, Option<usize>), String> {
    let archive = library.read(path).map_err(|e| format!("{path}: {e}"))?;
    let look = scene::look::look_bone(&archive);
    let table = data::bar::read_bar(&archive).map_err(|e| e.to_string())?;
    let slice = |kind: u16| {
        let e = table
            .entries
            .iter()
            .find(|e| e.entry_type == kind && e.size > 0)?;
        let at = e.offset as usize;
        Some((archive.get(at..at + e.size as usize)?, at))
    };
    let (payload, _) = slice(4).ok_or_else(|| format!("{path} has no model"))?;
    let bank = slice(7).map(|(b, at)| (b, at, 0));
    let mut model = data::model_inspection::model_from_payload(payload, bank, &[])
        .map_err(|e| format!("{path}: {e}"))?;
    model.merge_parts_by_texture();
    Ok((model, look))
}

/// The first tick and length (60 a second) of a motion's window.
fn window(motion: &data::motion::InterpolatedMotion) -> Result<(f32, f32), String> {
    let (start, end, fps, _) = motion.frame_window().map_err(|e| e.to_string())?;
    let fps = if (1. ..=240.).contains(&fps) {
        fps
    } else {
        60.
    };
    let ticks = |f: f32| f * 60. / fps;
    Ok((ticks(start), ticks((end - start).max(1.))))
}

/// A motion of the game or the mod, as the Studio's stage reads it.
fn read_motion(
    library: &mut Library,
    made: &crate::mods::scenes::Scene,
    model: &InspectionModel,
    m: &Motion,
) -> Result<MotionData, String> {
    match m {
        Motion::Set(path, id) => {
            let set = library.read(path).map_err(|e| format!("{path}: {e}"))?;
            let table = data::bar::read_bar(&set).map_err(|e| e.to_string())?;
            let present = |slot: usize| {
                table
                    .entries
                    .get(slot)
                    .is_some_and(|e| e.offset > 0 && e.size > 0)
            };
            let slot = data::motion::motion_set_index(present, *id, true, true)
                .ok_or_else(|| format!("{path} has no motion {id}"))?;
            let e = &table.entries[slot];
            let anb = set
                .get(e.offset as usize..e.offset as usize + e.size as usize)
                .ok_or("the motion runs past its set")?;
            let motion = data::motion::read_anb(anb, slot)
                .map_err(|e| e.to_string())?
                .motion;
            let (start, length) = window(&motion)?;
            Ok(MotionData::Sampled {
                motion: Box::new(motion),
                start,
                length,
            })
        }
        Motion::Anb(path) => {
            let bytes = library.read(path).map_err(|e| format!("{path}: {e}"))?;
            let motion = data::motion::read_anb(&bytes, 0)
                .map_err(|e| format!("{path}: {e}"))?
                .motion;
            let (start, length) = window(&motion)?;
            Ok(MotionData::Sampled {
                motion: Box::new(motion),
                start,
                length,
            })
        }
        Motion::Imported { file, clip } => {
            let bytes = made.read_file(file)?;
            let m = creator::import::read_gltf(&bytes)?;
            let index = match clip {
                Some(name) => m.clips.iter().position(|x| &x.name == name).unwrap_or(0),
                None => 0,
            };
            let clip = creator::import::clip(&m, index)?;
            let skin = &model.skinning;
            let parents: Vec<i32> = skin.bones.iter().map(|b| b.header_i32[1]).collect();
            let rest: Vec<[f32; 16]> = skin
                .bind_pose(data::model_pose::PoseProfile::Legacy)
                .map_err(|e| e.to_string())?
                .matrix_bits
                .iter()
                .map(|m| m.map(f32::from_bits))
                .collect();
            let frames = data::clip_import::on_skeleton(&clip, &parents, &rest)
                .map_err(|e| e.to_string())?;
            Ok(MotionData::Frames(
                frames
                    .into_iter()
                    .map(|f| {
                        f.into_iter()
                            .map(|m| std::array::from_fn(|c| std::array::from_fn(|r| m[c * 4 + r])))
                            .collect()
                    })
                    .collect(),
            ))
        }
    }
}

/// The first piece of audio of sound `n` of a bank.
fn bank_clip(bytes: &[u8], n: usize) -> Option<audio::Clip> {
    let bank = data::scd::read(bytes).ok()?;
    let sound = bank.sound(n).ok()??;
    let piece = sound
        .audio
        .first()
        .copied()
        .or_else(|| sound.items.iter().find_map(|i| i.audio))?;
    let pcm = bank.decode(usize::from(piece)).ok()??;
    Some(audio::Clip {
        channels: pcm.channels.max(1),
        rate: pcm.rate,
        samples: pcm.samples.into(),
        loop_frames: None,
        bus: sound.bus,
    })
}

fn read_sound(
    library: &mut Library,
    made: &crate::mods::scenes::Scene,
    s: &Sound,
) -> Result<audio::Clip, String> {
    let game = |library: &mut Library, p: &str| {
        library
            .read_limited(p, 256 << 20)
            .map_err(|e| format!("{p}: {e}"))
    };
    match s {
        Sound::Voice(p) => {
            let mut c =
                bank_clip(&game(library, p)?, 0).ok_or_else(|| format!("{p} has no voice"))?;
            c.bus = audio::VOICE_BUS;
            Ok(c)
        }
        Sound::Bank(p, n) => bank_clip(&game(library, p)?, usize::from(*n))
            .ok_or_else(|| format!("{p} has no sound {n}")),
        Sound::Music(p) => {
            bank_clip(&game(library, p)?, 0).ok_or_else(|| format!("{p} has no music"))
        }
        Sound::File(p) => {
            let pcm =
                data::sound_file::read(p, &made.read_file(p)?).map_err(|e| format!("{p}: {e}"))?;
            Ok(audio::Clip {
                channels: pcm.channels.max(1),
                rate: pcm.rate,
                samples: pcm.samples.into(),
                loop_frames: None,
                bus: 0,
            })
        }
    }
}

/// Reads everything `made` plays and builds the event player's part for it.
/// `args` are the event player's own (`super::prepare`).
pub fn prepare(
    args: Vec<PathBuf>,
    made: &'static crate::mods::scenes::Scene,
) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    let mut theater = None;
    let mut theater_queue = None;
    let mut cutscenes = None;
    let mut ending = false;
    let mut ending_queue = None;
    let mut journal = None;
    let mut then_title = None;
    let mut then_room = None;
    let mut then_map = None;
    let mut party_notice = None;
    let mut resume = None;
    let mut autoplay: Option<PathBuf> = None;
    let mut pause_at = None;
    let mut captures: Vec<f32> = vec![30., 120., 300.];
    let mut load_only = false;
    let mut options = args[2..].iter();
    while let Some(option) = options.next() {
        let value = |o: &mut std::slice::Iter<'_, PathBuf>| o.next().cloned();
        let text = |o: &mut std::slice::Iter<'_, PathBuf>| {
            o.next().and_then(|v| v.to_str()).map(str::to_owned)
        };
        match option.to_str() {
            Some("--theater") => theater = text(&mut options),
            Some("--theater-queue") => theater_queue = text(&mut options),
            Some("--cutscenes") => cutscenes = text(&mut options),
            // A replaced scene of the ending chain goes on to the chain's
            // next scene, as the game's own scene would (`super::finish`).
            Some("--ending") => ending = true,
            Some("--ending-queue") => ending_queue = text(&mut options),
            Some("--journal") => journal = text(&mut options),
            Some("--then-title") => then_title = text(&mut options),
            Some("--then-room") => {
                let config = value(&mut options).ok_or("room config absent")?;
                then_room = Some([args[0].clone(), args[1].clone(), config]);
            }
            Some("--then-map") => {
                let config = value(&mut options).ok_or("field config absent")?;
                then_map = Some([args[0].clone(), args[1].clone(), config]);
            }
            Some("--party-notice") => party_notice = value(&mut options),
            Some("--resume") => resume = value(&mut options),
            Some("--autoplay") => autoplay = value(&mut options),
            Some("--pause-at") => {
                pause_at = Some(
                    text(&mut options)
                        .ok_or("pause frame absent")?
                        .parse::<f32>()?
                        / 2.,
                )
            }
            Some("--captures") => {
                captures = text(&mut options)
                    .ok_or("captures absent")?
                    .split(',')
                    .map(|v| v.parse::<f32>())
                    .collect::<Result<_, _>>()?;
            }
            // Read where the game's own scene would use them; a made scene
            // needs no event, programs or save of the room.
            Some("--event" | "--made" | "--programs" | "--bg-mask") => {
                options.next();
            }
            Some("--load-only") => load_only = true,
            Some("--party-save" | "--field-kept" | "--demo") => {}
            _ => return Err("unknown/duplicate event option".into()),
        }
    }
    let source = Arc::new(ProbeSource::bind_session(&args[0], &args[1])?);
    if let Some(dir) = &autoplay {
        source.output_path(&dir.join("event-00.png"))?;
        if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
            return Err("autoplay capture directory must exist and be empty".into());
        }
    }
    eprintln!(
        "Validating the selected KH2FM source, then reading the made scene {}...",
        made.key
    );
    source.verify_session()?;
    let mut library = Library::open(&source)?;
    let doc = made.doc.clone();
    // The stage: the room the scene names, else the Studio's floor.
    let map = scene::stage_map(&doc);
    let (room, floor) = match &map {
        Some(r) => {
            // (A made world's room: by the world's file code of this run.)
            let name = data::worlds::path_in_run(&r.map_path()).into_owned();
            let bytes = library.read(&name).map_err(|e| format!("{name}: {e}"))?;
            let replacements = library.read_map_replacements(&name).unwrap_or_default();
            (
                visual::room::load_room_archive(&bytes, None, &replacements)?,
                false,
            )
        }
        None => (visual::room::arena(4500., 800., 300.).0, true),
    };
    let pause = load::load_pause(
        &source,
        &mut library,
        if theater.is_some() {
            load::THEATER_PAUSE_DEFINITION
        } else {
            load::PAUSE_DEFINITION
        },
    )?;
    let font = visual::hud::load_fonts(
        &source,
        load::locator(&library, "msg/us/fontimage.bar")?,
        load::locator(&library, "msg/us/fontinfo.bar")?,
        &[b"evt\0"],
    )
    .into_iter()
    .next()
    .ok_or("the event font was not read")??;
    // The actors and props, their motions and the sounds.
    let mut actors = Vec::new();
    let mut motions: HashMap<(u64, Motion), Arc<MotionData>> = HashMap::new();
    let mut sounds = HashMap::new();
    let mut models: HashMap<String, (Arc<InspectionModel>, Option<usize>)> = HashMap::new();
    for t in scene::tracks(&doc) {
        let id = scene::id_of(t);
        match scene::kind_of(t) {
            Some(Kind::Actor | Kind::Prop) => {
                let Some(path) = t.get("model").and_then(Value::as_str) else {
                    continue;
                };
                // A `.glb` of the mod's own: drawn from its own parts.
                if scene::glb::is_glb(path) {
                    let g = made
                        .read_file(path)
                        .and_then(|b| scene::glb::GlbActor::read(&b))
                        .map_err(|e| format!("{path}: {e}"))?;
                    actors.push(Actor {
                        id,
                        model: Arc::new(InspectionModel::empty()),
                        root: None,
                        entities: Vec::new(),
                        parts: Vec::new(),
                        own: HashMap::new(),
                        opacity: 1.,
                        posed: None,
                        bones: Vec::new(),
                        face: faces::Player::default(),
                        look: None,
                        glb: Some(Arc::new(g)),
                    });
                    continue;
                }
                let (model, look) = match models.get(path) {
                    Some(m) => m.clone(),
                    None => {
                        let (m, look) = read_model(&mut library, path)?;
                        let m = (Arc::new(m), look);
                        models.insert(path.to_owned(), m.clone());
                        m
                    }
                };
                let mut wanted: Vec<Motion> = scene::clips(t, "clips")
                    .iter()
                    .filter(|c| !scene::is_off(c))
                    .filter_map(|c| scene::motion_of(t, c))
                    .collect();
                // Its rest pose: motion 0 of its set.
                if let Some(set) = t
                    .get("set")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    wanted.push(Motion::Set(set.to_owned(), 0));
                }
                for m in wanted {
                    let key = (
                        if matches!(m, Motion::Imported { .. }) {
                            id
                        } else {
                            0
                        },
                        m,
                    );
                    if motions.contains_key(&key) {
                        continue;
                    }
                    match read_motion(&mut library, made, &model, &key.1) {
                        Ok(d) => {
                            motions.insert(key, Arc::new(d));
                        }
                        Err(e) => eprintln!(
                            "made scene: a motion of {} left out: {e}",
                            scene::name_of(t)
                        ),
                    }
                }
                actors.push(Actor {
                    id,
                    model,
                    root: None,
                    entities: Vec::new(),
                    parts: Vec::new(),
                    own: HashMap::new(),
                    opacity: 1.,
                    posed: None,
                    bones: Vec::new(),
                    face: faces::Player::default(),
                    look,
                    glb: None,
                });
            }
            Some(Kind::Audio) => {
                for c in scene::clips(t, "clips")
                    .iter()
                    .filter(|c| !scene::is_off(c))
                {
                    if let Some(s) = scene::sound_of(c)
                        && !sounds.contains_key(&s)
                    {
                        match read_sound(&mut library, made, &s) {
                            Ok(clip) => {
                                sounds.insert(s, clip);
                            }
                            Err(e) => eprintln!("made scene: a sound left out: {e}"),
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let made_fx = effects::read(&mut library, &doc);
    let mut banks = visual::sound::Banks::default();
    // se000 holds the pause list's sounds.
    banks.insert(library.read("se/se000.win32.scd")?)?;
    let output = match audio::Output::open() {
        Ok(o) => Some(o),
        Err(e) => {
            eprintln!("Sound output unavailable: {e}");
            None
        }
    };
    let length = scene::length(&doc);
    let shown_pictures = pictures::read(made, &doc);
    println!(
        "{}",
        serde_json::json!({"event":"made_loaded","scene":made.key,"name":made.name,
        "length":length,"actors":actors.len(),"motions":motions.len(),"sounds":sounds.len(),
        "pictures":shown_pictures.count(),
        "map":map.as_ref().map(|r| r.map_path()),"effects":effects::count(&made_fx)})
    );
    if load_only {
        return Ok(crate::host::Part::finished());
    }
    let timeline = Timeline::default();
    let layouts = layout::Layouts::new(Vec::new(), &timeline);
    let autoplaying = autoplay.is_some();
    let source_args = [args[0].clone(), args[1].clone()];
    let key = made.key.clone();
    Ok(crate::host::Part::new(
        "Kingdom Hearts II Re:Written (event; rewrite)",
        move |app| {
            app.insert_resource(Event {
                timeline,
                actors: Vec::new(),
                chests: Vec::new(),
                objects_shown: Vec::new(),
                frame: 0.,
                tick: 0,
                finished: false,
                skipped: false,
                voices_started: 0,
                autoplay,
                then_room,
                resume,
                then_map,
                party_notice,
                theater,
                cutscenes,
                theater_queue,
                ending,
                ending_queue,
                journal,
                then_title,
                source_args,
                // The event clock runs at half the scene's frames.
                captures: captures.iter().map(|c| c / 2.).collect(),
                captures_taken: 0,
                capture_pending: false,
                rendered_frames: 0,
                started: false,
                log: vec![serde_json::json!({"event":"made_scene","scene":key})],
            })
            .insert_resource(Audio {
                output,
                voices: HashMap::new(),
                music: HashMap::new(),
                music_cues: Vec::new(),
                music_next: 0,
                music_slots: Default::default(),
                field_track: None,
                field_resumed: false,
                banks,
                effects: Vec::new(),
                effects_started: 0,
                effect_slots: HashMap::new(),
                effect_keys: Vec::new(),
                ambient: None,
                ambient_state: super::AmbientState::Waiting,
                ambient_fade_at: None,
            })
            .insert_resource(Pause {
                src: pause,
                menu: None,
                last: None,
                art_sheet: None,
                font_sheet: None,
                at: pause_at.filter(|_| autoplaying),
                ticks: 0,
                snap: None,
            })
            .insert_resource(Overlay {
                font,
                font_sheet: None,
                white_sheet: None,
                scene_sheet: None,
                scene: Handle::default(),
                messages: HashMap::new(),
            })
            .insert_resource(fx::Fx::new(
                load::EffectFiles {
                    paxes: Vec::new(),
                    triggers: HashMap::new(),
                    crowds: Vec::new(),
                    map: None,
                    points: Vec::new(),
                },
                None,
                &[],
            ))
            .insert_resource(StartupRes(Some(Startup { room })))
            .insert_resource(stage::Balloons::default())
            .insert_resource(layouts)
            .insert_resource(stage::MovieState::none())
            .insert_resource(BgGroups {
                initial: u64::MAX,
                shown: None,
                fog: None,
                sky: true,
            })
            .insert_resource(Made {
                doc,
                key: made.key.clone(),
                length,
                frame: 0.,
                last_tick: 0,
                actors,
                motions,
                sounds,
                started: Vec::new(),
                pitch: 1.,
                next_key: 0,
                pictures: faces::Pictures::default(),
                floor,
                shown: 0.,
                places: scene::Places::default(),
            })
            .insert_resource(made_fx)
            .insert_resource(shown_pictures)
            .insert_resource(Time::<Fixed>::from_hz(super::TICK_HZ))
            .insert_resource(ClearColor(Color::BLACK))
            .insert_resource(visual::frame_limit::FrameLimit::new(
                visual::frame_limit::ORIGINAL_FPS,
            ))
            .add_systems(Startup, (super::setup, setup).chain())
            .add_systems(FixedUpdate, (super::tick, tick).chain())
            .add_systems(
                Update,
                (
                    present,
                    held,
                    effects::system,
                    blur::drive,
                    super::glow_switch,
                    super::focus_switch,
                    super::room_animation,
                    super::resize_scene,
                    compose,
                    super::finish,
                )
                    .chain(),
            );
            app.add_systems(Startup, |mut time: ResMut<Time<Virtual>>| {
                time.pause();
                time.set_max_delta(std::time::Duration::from_secs(super::MAX_CATCH_UP));
            });
        },
    ))
}

/// The actors' models, the Studio's floor when there is no room, and the
/// scene camera's lens as the Studio's.
#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    mut made: ResMut<Made>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<
        (
            &mut Camera,
            &mut Projection,
            Option<&mut visual::glow::Glow>,
        ),
        With<EventCamera>,
    >,
) {
    let floor = made.floor;
    // (A scene whose ground is its own model, as Birth by Sleep's map prop
    // is, says `"floor": false`: no plain floor under it, as the Studio's
    // stage shows it.)
    let own_ground = made
        .doc
        .get("stage")
        .and_then(|s| s.get("floor"))
        .and_then(Value::as_bool)
        == Some(false);
    if floor && !own_ground {
        let (_, arena) = visual::room::arena(4500., 800., 300.);
        let (w, h, rgba) = arena.texture;
        let texture = visual::room::rgba_image(w, h, rgba, &mut images);
        commands.spawn((
            Mesh3d(meshes.add(visual::room::mesh(arena.positions, arena.uvs, arena.colors))),
            MeshMaterial3d(materials.add_fogged(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(texture),
                unlit: true,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            Visibility::default(),
        ));
    }
    for a in &mut made.actors {
        let root = commands
            .spawn((Transform::default(), Visibility::Hidden))
            .id();
        if let Some(g) = &a.glb {
            let rest = g.posed(g.rest());
            for (ordinal, e) in crate::imported_model::spawn_posable(
                &mut commands,
                &g.model,
                &rest,
                root,
                None,
                &mut meshes,
                &mut materials,
                &mut images,
            )
            .into_iter()
            .enumerate()
            {
                a.entities.push((ordinal, e));
            }
            a.root = Some(root);
            continue;
        }
        let rest: Vec<Vec3> = scene::rest(&a.model)
            .verts
            .into_iter()
            .map(Vec3::from_array)
            .collect();
        for (ordinal, e) in spawn_model(
            &mut commands,
            &a.model,
            &rest,
            root,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            if let Some(e) = e {
                // Its faces are played from the scene's frame (`faces`).
                commands
                    .entity(e)
                    .remove::<crate::test_room::face_animation::FacePage>();
                a.entities.push((ordinal, e));
            }
        }
        a.root = Some(root);
    }
    for (mut camera, mut projection, glow) in &mut cameras {
        if floor {
            let [r, g, b] = BACKDROP;
            let backdrop = Color::srgb_u8(r, g, b);
            camera.clear_color = ClearColorConfig::Custom(backdrop);
            // The glow pass clears with its own colour (`visual::glow`).
            if let Some(mut glow) = glow {
                glow.clear = Some(backdrop);
            }
        }
        if let Projection::Perspective(p) = projection.as_mut() {
            p.near = 1.;
            p.far = 100_000.;
        }
    }
}

/// The scene's clock on the event clock (one scene frame a tick, times
/// its slow motion), its sounds, and its end. A sound starts, fades and
/// stops on its frame as it is seen: as the game's own scenes do
/// (`super::sound_delay`), a little after its frame when the picture
/// reaches the screen later than the sound (nothing at 60 FPS and up).
fn tick(
    mut made: ResMut<Made>,
    mut event: ResMut<Event>,
    mut audio: ResMut<Audio>,
    real: Res<Time<Real>>,
    mut frame_time: Local<f32>,
) {
    let dt = real.delta_secs();
    if dt > 0. {
        *frame_time = if *frame_time == 0. {
            dt
        } else {
            *frame_time + (dt.min(0.25) - *frame_time) * 0.05
        };
    }
    if event.tick == made.last_tick || event.finished {
        return;
    }
    made.last_tick = event.tick;
    let speed = scene::screen_at(&made.doc, made.frame).speed.max(0.01);
    made.frame += speed;
    event.frame = made.frame / 2.;
    let frame = made.frame;
    let delay = super::sound_delay(*frame_time);
    // (The event's own tick logs the delay.)
    let heard = frame - delay * scene::FPS * speed;
    let Made {
        doc,
        sounds,
        started,
        pitch,
        next_key,
        ..
    } = &mut *made;
    let Audio {
        output,
        effect_keys,
        ..
    } = &mut *audio;
    let mut mixer = output.as_ref().and_then(|o| o.mixer.lock().ok());
    // Slow motion slows the sounds: at a change of speed, what plays starts
    // again from where it is at the new speed (as the Studio plays them).
    let now_pitch = scene::pitch_at(doc, heard, 1.);
    if (now_pitch - *pitch).abs() > 0.001 {
        *pitch = now_pitch;
        if let Some(m) = mixer.as_mut() {
            for s in started.iter() {
                m.stop(s.1);
            }
        }
        started.clear();
    }
    // Fades out and ends of what plays.
    started.retain(|s| {
        if heard >= s.4 {
            if let Some(m) = mixer.as_mut() {
                m.stop(s.1);
            }
            return false;
        }
        true
    });
    for s in started.iter_mut() {
        if heard >= s.3 && s.2 > 0. {
            if let Some(m) = mixer.as_mut() {
                m.fade(s.1, 0., s.2, audio::FadeEnd::Stop);
            }
            s.2 = 0.;
        }
    }
    let mut log = Vec::new();
    for t in scene::tracks(doc)
        .iter()
        .filter(|t| scene::kind_of(t) == Some(Kind::Audio) && !scene::is_off(t))
    {
        let id = scene::id_of(t);
        for (i, c) in scene::clips(t, "clips").iter().enumerate() {
            let Some([a, b]) = scene::frames(c) else {
                continue;
            };
            let tag = (id, i, a as i64);
            if scene::is_off(c) || !(a <= heard && heard < b) || started.iter().any(|s| s.0 == tag)
            {
                continue;
            }
            let (Some(source), Some(at)) =
                (scene::sound_of(c), scene::sound_start(c, heard, *pitch))
            else {
                continue;
            };
            let Some(clip) = sounds.get(&source) else {
                continue;
            };
            let key = super::SE_KEY + 1 + (*next_key % (super::MENU_KEY - super::SE_KEY - 1));
            *next_key += 1;
            effect_keys.push(key);
            let ch = usize::from(clip.channels.max(1));
            let skip =
                ((at.offset.max(0.) * clip.rate as f32) as usize * ch).min(clip.samples.len());
            let mut clip = clip.clone();
            if skip > 0 {
                clip.samples = clip.samples[skip..].into();
            }
            if let Some(m) = mixer.as_mut() {
                m.play(
                    clip,
                    key,
                    if at.fade_in > 0. { 0. } else { at.gain },
                    at.pitch,
                );
                if at.fade_in > 0. {
                    m.fade(key, at.gain, at.fade_in, audio::FadeEnd::Hold);
                }
            }
            // The frame its fade-out starts at, in scene frames.
            let fade_frames = at.fade_out * at.pitch * scene::FPS;
            started.push((tag, key, at.fade_out, b - fade_frames, b));
            log.push(serde_json::json!({"event":"made_sound","frame":frame,
                "track":id,"clip":i,"source":format!("{source:?}"),"offset":at.offset}));
        }
    }
    drop(mixer);
    let length = made.length;
    if frame >= length {
        event.finished = true;
        log.push(serde_json::json!({"event":"made_end","frame":frame}));
    }
    event.log.extend(log);
}

/// The actors posed and placed and the camera looking through the shot,
/// at the scene's frame.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn present(
    mut commands: Commands,
    mut made: ResMut<Made>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time<Virtual>>,
    event: Res<Event>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    parts: Query<(&Mesh3d, &MeshMaterial3d<FogMaterial>)>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<EventCamera>>,
) {
    let made = &mut *made;
    // Between ticks the frame runs on, as the event's own picture does; a
    // held clock (a capture, the pause list) shows its frame exactly.
    let mut frame = made.frame;
    if !time.is_paused() && event.started && !event.finished {
        frame += fixed.overstep_fraction() * scene::screen_at(&made.doc, frame).speed;
    }
    let frame = frame.min(made.length);
    let doc = &made.doc;
    // Each actor's head in its own space, for the looks at it.
    let heads: HashMap<u64, [f32; 3]> = made
        .actors
        .iter()
        .map(|a| (a.id, scene::look::head_of(&a.model, a.look)))
        .collect();
    for a in &mut made.actors {
        let (Some(root), Some(t)) = (a.root, scene::track(doc, a.id)) else {
            continue;
        };
        if a.parts.is_empty() && !a.entities.is_empty() {
            a.parts = a
                .entities
                .iter()
                .filter_map(|(o, e)| {
                    let (mesh, mat) = parts.get(*e).ok()?;
                    Some((*o, mesh.0.clone(), mat.0.clone()))
                })
                .collect();
            if a.parts.is_empty() {
                continue;
            }
            let mine: Vec<(usize, Handle<FogMaterial>)> =
                a.parts.iter().map(|(o, _, m)| (*o, m.clone())).collect();
            a.face = faces::player(&a.model, &mine);
        }
        let opacity = scene::sample(t, "opacity", frame)[0].clamp(0., 1.);
        commands
            .entity(root)
            .insert(if opacity <= 0.001 || scene::is_off(t) {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        if let Some(set) = &a.model.textures {
            faces::show(
                &mut a.face,
                set,
                t,
                frame,
                &mut made.pictures,
                &mut materials,
                &mut images,
            );
        }
        // A `.glb` of the mod's own, posed by its own clips; its moving
        // pictures asked the scene's faces.
        if let Some(g) = a.glb.clone() {
            commands
                .entity(root)
                .insert(crate::test_room::face_animation::FaceAsks(scene::faces_at(
                    t, frame,
                )));
            let clip_of = |c: &Value| match scene::motion_of(t, c) {
                Some(Motion::Imported { clip, .. }) => g.clip(clip.as_deref()),
                _ => None,
            };
            let list = scene::clips(t, "clips");
            let layers: Vec<(usize, f32, f32)> =
                scene::layers(t, frame, |c| clip_of(c).and_then(|i| g.length(i)))
                    .iter()
                    .filter_map(|l| Some((clip_of(&list[l.clip])?, l.tick, l.weight)))
                    .collect();
            // A turn of its head (a Birth by Sleep scene's neck turn), in
            // its neck.
            let turn = scene::look::look_at(t, frame).and_then(|(target, w)| match target {
                scene::look::Target::Turn(a) => Some((a, w)),
                _ => None,
            });
            let sign = format!("{layers:?}{turn:?}");
            if a.posed.as_deref() != Some(sign.as_str()) {
                let mut bones = g.bones(&layers);
                if let Some((turn, w)) = turn
                    && let Some(neck) = g.node("kubi").or_else(|| g.node("neck"))
                {
                    g.turn(&mut bones, neck, turn[0], turn[1], w);
                }
                let posed = g.posed(&bones);
                for (ordinal, mesh, _) in &a.parts {
                    if let (Some(verts), Some(mut m)) = (posed.get(*ordinal), meshes.get_mut(mesh))
                    {
                        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, verts.clone());
                    }
                }
                a.bones = bones;
                a.posed = Some(sign);
            }
        }
        // Its pose: its clips' layers, the one on top faded in over the
        // ones under it; none: its set's motion 0, else its bind pose.
        let motion = |c: &Value| -> Option<Arc<MotionData>> {
            let m = scene::motion_of(t, c)?;
            let key = (
                if matches!(m, Motion::Imported { .. }) {
                    a.id
                } else {
                    0
                },
                m,
            );
            made.motions.get(&key).cloned()
        };
        let clips = scene::clips(t, "clips");
        let layers = scene::layers(t, frame, |c| motion(c).map(|m| m.length()));
        let mut sources: Vec<(Arc<MotionData>, f32, f32, bool)> = layers
            .iter()
            .filter_map(|l| {
                let c = &clips[l.clip];
                let travel = c.get("root").and_then(Value::as_bool) == Some(true);
                Some((motion(c)?, l.tick, l.weight, travel))
            })
            .collect();
        if sources.is_empty()
            && let Some(set) = t.get("set").and_then(Value::as_str)
            && let Some(m) = made.motions.get(&(0, Motion::Set(set.to_owned(), 0)))
        {
            sources.push((m.clone(), 0., 1., false));
        }
        let sign = format!(
            "{:?}{:?}",
            sources
                .iter()
                .map(|s| (Arc::as_ptr(&s.0) as usize, s.1, s.2, s.3))
                .collect::<Vec<_>>(),
            a.look.and(scene::look::look_sign(doc, t, frame))
        );
        if a.glb.is_none() && a.posed.as_deref() != Some(sign.as_str()) {
            let mut got: Option<scene::Pose> = None;
            for (m, tick, weight, travel) in &sources {
                let here = match &**m {
                    MotionData::Sampled {
                        motion,
                        start,
                        length,
                    } => scene::posed(&a.model, motion, *start, *length, *tick, *travel),
                    MotionData::Frames(frames) => frames
                        .len()
                        .checked_sub(1)
                        .and_then(|last| frames.get((tick.max(0.) as usize).min(last)))
                        .and_then(|f| scene::posed_with(&a.model, f)),
                };
                let Some(here) = here else { continue };
                got = Some(match got {
                    Some(under) => scene::mix(under, here, *weight),
                    None => here,
                });
            }
            let got = got.unwrap_or_else(|| scene::rest(&a.model));
            let got = scene::look::with_look(doc, t, &a.model, a.look, got, frame, |id| {
                heads.get(&id).copied()
            });
            for (ordinal, mesh, _) in &a.parts {
                if let Some(pm) = a.model.parts.get(*ordinal) {
                    visual::room::set_positions(
                        &mut meshes,
                        mesh,
                        pm.indices
                            .iter()
                            .map(|&i| got.verts.get(i as usize).copied().unwrap_or_default()),
                    );
                }
            }
            a.bones = got.bones;
            a.posed = Some(sign);
        }
        // Its opacity, on its materials.
        if (opacity - a.opacity).abs() > 0.001 {
            for (_, _, material) in &a.parts {
                let Some(mut mat) = materials.get_mut(material) else {
                    continue;
                };
                let (colour, mode) = *a
                    .own
                    .entry(material.id())
                    .or_insert((mat.base.base_color, mat.base.alpha_mode));
                let c = colour.to_linear();
                mat.base.base_color =
                    Color::LinearRgba(LinearRgba::new(c.red, c.green, c.blue, c.alpha * opacity));
                mat.base.alpha_mode = if opacity < 0.999 {
                    AlphaMode::Blend
                } else {
                    mode
                };
            }
            a.opacity = opacity;
        }
    }
    // Their places, attached ones in their actor's bone.
    let posed: Vec<(u64, Vec<scene::Matrix>)> = made
        .actors
        .iter()
        .filter(|a| !a.parts.is_empty())
        .map(|a| (a.id, a.bones.clone()))
        .collect();
    let (places, drawn) = scene::worlds(doc, frame, &posed);
    for a in &made.actors {
        if let (Some(root), Some(m)) = (a.root, drawn.get(&a.id)) {
            commands
                .entity(root)
                .insert(Transform::from_matrix(Mat4::from_cols_array(m)));
        }
    }
    made.places = places;
    made.shown = frame;
    // The camera the shot looks through.
    if let Some((_, view)) = scene::camera_at(doc, frame)
        && let Ok((mut transform, mut projection)) = cameras.single_mut()
    {
        *transform = Transform::from_translation(Vec3::from_array(view.eye))
            .looking_at(Vec3::from_array(view.target), Vec3::from_array(view.up));
        if let Projection::Perspective(p) = projection.as_mut() {
            p.fov = view.fov.to_radians();
        }
    }
}

/// The layer of a cross-dissolve's card: seen by the event camera only, not
/// by the held camera that draws the picture on it.
const HELD_LAYER: usize = 27;

/// A cross-dissolve's held camera (`scene::held_view`).
#[derive(Component)]
struct HeldCamera;

/// A cross-dissolve's card: the held camera's picture just before the
/// event camera.
#[derive(Component)]
struct HeldCard;

/// The held camera, its picture and the card, once the scene had a
/// dissolve.
struct HeldParts {
    camera: Entity,
    card: Entity,
    image: Handle<Image>,
    material: Handle<FogMaterial>,
}

/// A cross-dissolve (a `dissolve` screen clip, Birth by Sleep's fade kind
/// 4): the scene through the camera of the dissolve's first frame, drawn to
/// its own picture and laid over the event camera's on a card just before
/// it, as much as the dissolve has left. As the Studio's stage draws it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn held(
    mut commands: Commands,
    made: Res<Made>,
    overlay: Res<Overlay>,
    mut parts: Local<Option<HeldParts>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    events: Query<
        (Entity, &Camera, &Transform, &Projection),
        (With<EventCamera>, Without<HeldCamera>),
    >,
    mut cameras: Query<
        (&mut Camera, &mut Transform, &mut Projection),
        (With<HeldCamera>, Without<EventCamera>),
    >,
    mut cards: Query<
        (&mut Transform, &mut Visibility),
        (With<HeldCard>, Without<EventCamera>, Without<HeldCamera>),
    >,
) {
    let view = scene::held_view(&made.doc, made.shown);
    let Ok((event, event_camera, at, lens)) = events.single() else {
        return;
    };
    let Some(size) = images.get(&overlay.scene).map(|i| i.size()) else {
        return;
    };
    if view.is_some() && parts.is_none() {
        let clear = match event_camera.clear_color {
            ClearColorConfig::Custom(c) => c,
            _ => Color::BLACK,
        };
        let image = images.add(visual::room::render_target(
            size.x,
            size.y,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        ));
        let camera = commands
            .spawn((
                Camera {
                    order: -3,
                    is_active: false,
                    clear_color: ClearColorConfig::Custom(clear),
                    ..default()
                },
                bevy::camera::RenderTarget::Image(image.clone().into()),
                Projection::Perspective(PerspectiveProjection {
                    fov: 30f32.to_radians(),
                    near: 5.,
                    far: 200_000.,
                    ..default()
                }),
                Transform::default(),
                Msaa::Off,
                bevy::core_pipeline::tonemapping::Tonemapping::None,
                bevy::core_pipeline::tonemapping::DebandDither::Disabled,
                bevy::render::view::NoIndirectDrawing,
                visual::effect_draw::scene_compositing(),
                visual::glow::camera(true, Some(clear)),
                visual::focus::Focus::default(),
                HeldCamera,
            ))
            .id();
        let material = materials.add_fogged(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(image.clone()),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        let card = commands
            .spawn((
                Mesh3d(meshes.add(Rectangle::new(1., 1.))),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                Visibility::Hidden,
                bevy::camera::visibility::RenderLayers::layer(HELD_LAYER),
                HeldCard,
            ))
            .id();
        // The event camera sees the card too.
        commands
            .entity(event)
            .insert(bevy::camera::visibility::RenderLayers::layer(0).with(HELD_LAYER));
        *parts = Some(HeldParts {
            camera,
            card,
            image,
            material,
        });
    }
    let Some(h) = parts.as_ref() else {
        return;
    };
    if let Some(mut image) = images.get_mut(&h.image)
        && image.size() != size
    {
        image.resize(bevy::render::render_resource::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        });
    }
    if let Ok((mut camera, mut t, mut proj)) = cameras.get_mut(h.camera) {
        if camera.is_active != view.is_some() {
            camera.is_active = view.is_some();
        }
        if let Some((v, _)) = view {
            *t = Transform::from_translation(Vec3::from_array(v.eye))
                .looking_at(Vec3::from_array(v.target), Vec3::from_array(v.up));
            if let Projection::Perspective(p) = proj.as_mut() {
                p.fov = v.fov.to_radians();
            }
        }
    }
    if let Ok((mut t, mut shown)) = cards.get_mut(h.card) {
        match view {
            Some((_, amount)) => {
                // Filling the event camera's view a little past its near
                // plane.
                let (fov, near) = match lens {
                    Projection::Perspective(p) => (p.fov, p.near),
                    _ => (30f32.to_radians(), 5.),
                };
                let d = near * 2.;
                let tall = 2. * d * (fov / 2.).tan();
                let wide = tall * size.x as f32 / size.y.max(1) as f32;
                *t = at.mul_transform(
                    Transform::from_xyz(0., 0., -d).with_scale(Vec3::new(wide, tall, 1.)),
                );
                *shown = Visibility::Inherited;
                if let Some(mut m) = materials.get_mut(&h.material)
                    && (m.base.base_color.alpha() - amount).abs() > 1e-4
                {
                    m.base.base_color = Color::srgba(1., 1., 1., amount);
                }
            }
            None => {
                if *shown != Visibility::Hidden {
                    *shown = Visibility::Hidden;
                }
            }
        }
    }
}

/// The picture: the scene, its bars, its fade and its subtitles as the
/// Studio's Camera view lays them out, then the pause list.
fn compose(
    made: Res<Made>,
    overlay: Res<Overlay>,
    pause: Res<Pause>,
    mut frame: ResMut<Ui2dFrame>,
    blur: Res<blur::Blur>,
    mut shown_pictures: ResMut<pictures::Pictures>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(_), Some(font_sheet), Some(white)) =
        (overlay.scene_sheet, overlay.font_sheet, overlay.white_sheet)
    else {
        return;
    };
    let height = visual::overlay::HEIGHT;
    let half = frame.view_width() / 2.;
    let (l, r) = (256. - half, 256. + half);
    let quad = |rect: [f32; 4], colour: [f32; 4]| data::sprite_sequence::Quad {
        corners: [
            [rect[0], rect[1]],
            [rect[2], rect[1]],
            [rect[0], rect[3]],
            [rect[2], rect[3]],
        ],
        uv: [0, 0, 1, 1],
        colors: [colour; 4],
        blend: 0,
    };
    let sheet = blur.sheet();
    let [w, h] = frame.sheets[sheet].size;
    frame.draws.push((
        sheet,
        vec![data::sprite_sequence::Quad {
            uv: [0, 0, w as i32, h as i32],
            colors: [[1.; 4]; 4],
            ..quad([l, 0., r, height], [1.; 4])
        }],
    ));
    let s = scene::screen_at(&made.doc, made.frame);
    let bar = (height * scene::BARS).round();
    if s.bars {
        frame.draws.push((
            white,
            vec![
                quad([l, -1., r, bar], [0., 0., 0., 1.]),
                quad([l, height - bar, r, height + 1.], [0., 0., 0., 1.]),
            ],
        ));
    }
    if s.fade > 0. {
        let tone = if s.white { 1. } else { 0. };
        frame.draws.push((
            white,
            vec![quad([l, -1., r, height + 1.], [tone, tone, tone, s.fade])],
        ));
    }
    // The scene's pictures (a logo, a title card), over the bars and the fade.
    shown_pictures.draw(&made.doc, made.frame, &mut frame, &mut images, height);
    // Subtitles where the game's own events put theirs (`scene::
    // SUBTITLE_LINE`, at `SUBTITLE_SCALE`), bars or no bars; more than one
    // stand one over the other.
    let (mut line, scale) = (scene::SUBTITLE_LINE, scene::SUBTITLE_SCALE);
    for (speaker, text) in scene::subtitles_at(&made.doc, made.frame).iter().rev() {
        let (bytes, _) = scene::game_text(&scene::subtitle_line(speaker, text));
        let mut words = visual::dialogue::Text::new(bytes, 0x80f0_f0f0, &overlay.font.widths);
        let mut glyphs = Vec::new();
        let mut tall = 0;
        for _ in 0..4096 {
            tall = words.page_size().1;
            glyphs = words.draw(256, line as i32 - tall / 2, &overlay.font.widths);
            if words.complete {
                break;
            }
        }
        for g in &mut glyphs {
            g.rect = [
                256. + (g.rect[0] - 256.) * scale,
                line + (g.rect[1] - line) * scale,
                256. + (g.rect[2] - 256.) * scale,
                line + (g.rect[3] - line) * scale,
            ];
        }
        frame
            .draws
            .push((font_sheet, visual::dialogue::glyph_quads(&glyphs)));
        line -= (tall as f32 + 6.) * scale;
    }
    // The pause list (pause.2ld SEQD 0 and the system font), as the
    // event's own picture draws it.
    if let (Some(menu), Some(art), Some(font_sheet)) =
        (pause.menu.as_ref(), pause.art_sheet, pause.font_sheet)
    {
        let seq = &pause.src.layout.layout.sequences[0];
        let font = visual::field_command_menu::Font {
            widths: &pause.src.font.widths,
            pad: 1,
        };
        let draws = menu.draw(seq, &font);
        for (sheet, quads) in draws.below.into_iter().chain(draws.above) {
            let slot = match sheet {
                visual::sprite_player::Sheet::Art(_) => art,
                visual::sprite_player::Sheet::Font => font_sheet,
                visual::sprite_player::Sheet::Icon => continue,
            };
            frame.draws.push((slot, quads));
        }
    }
    let _ = &made.key;
}
