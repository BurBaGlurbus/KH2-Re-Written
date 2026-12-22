//! The event player without its window: an event's records shown by the
//! code the game shows them with (`show_actor`, `attached_root`,
//! `camera_at`, `collide::step_objects`, `fx::Fx`, `subtitle_glyphs`), for a
//! viewer that asks for any frame in any order: the Studio's Cutscene Maker
//! plays a game cutscene on its stage with this, so an actor stands, moves,
//! holds and blends there as in the game. [rewrite design]
//!
//! What the event's records name is read as `load::load` reads it (the
//! stand-in objects of the world's party without a save, each object's
//! model unmerged with its look bone, map bodies, foot table and landing
//! motions, the motions with their triggers, the effect files, the map's
//! collision and effects, the event font and the subtitles' messages) and
//! kept in `Files` between replays, so an edited script is played again
//! without reading a file twice.
//!
//! The music is not played here but told (`music`: each track's stretch
//! with its level changes, as the player's own music records run, and
//! `Files::field_music`, the room's track under the event), for the viewer
//! to play.
//!
//! Left out (the stage has no use for them, or draws its own): sounds, the
//! pause list, balloons, layouts, movies, the room's chests and save
//! points, second skins and their fades, shadows.
use super::{
    ActorRuntime, EVENT_FPS, Light, NO_LIGHT_RIGS, Showing, TICK_HZ, collide, fx, landing,
    light_rig, load,
};
use bevy::prelude::*;
use data::{
    event_script::{Command, Load},
    model_inspection::InspectionModel,
    motion::InterpolatedMotion,
    object_effect::{self, Dpd, Pax},
    objentry,
    path_lookup::Library,
    probe_source::ProbeSource,
};
use event::Timeline;
use std::{collections::HashMap, sync::Arc};
use visual::effect_draw::EffectMaterial;
use visual::effect_mesh::EffectMesh;
use visual::hud::{self, SystemFont};

const LANGUAGE: &str = "us";
/// The objects' state is kept every this many ticks, to go back from.
const KEEP_EVERY: u64 = 120;
/// The effects are run from at most this many event frames before the
/// frame asked for (four seconds): an effect that began earlier is shown
/// younger than the game has it there.
const EFFECTS_BEFORE: f32 = 120.;

/// An object's files (`load::Actor`).
struct ActorFiles {
    model: Arc<InspectionModel>,
    model_name: String,
    look_bone: Option<usize>,
    body: Option<collision::Body>,
    root_motion: bool,
    tilt: Option<[data::object_collision::Entry; 2]>,
    landing: Option<landing::Motions>,
    feet: Vec<data::motion_eval::Foot>,
}

/// A motion with its triggers and its texture animation ranges.
struct MotionFiles {
    motion: Arc<InterpolatedMotion>,
    triggers: Vec<load::FrameTrigger>,
    ranges: Vec<load::TextureRange>,
}

/// A room's map: its bytes (for the crowds' floor), its collision and its
/// effects.
struct RoomFiles {
    map: Vec<u8>,
    collision: Option<collision::World>,
    effects: Option<Arc<Pax>>,
}

/// What was read for the replays so far.
#[derive(Default)]
pub struct Files {
    objects: Option<Arc<Vec<objentry::ObjectEntry>>>,
    /// By object (after the stand-in).
    actors: HashMap<u32, Result<Arc<ActorFiles>, String>>,
    /// By the motion's path in the install.
    motions: HashMap<String, Result<Arc<MotionFiles>, String>>,
    /// By the effect file's name.
    paxes: HashMap<String, Result<Arc<Pax>, String>>,
    /// The last room asked for.
    room: Option<((String, u8), Arc<RoomFiles>)>,
    party: Option<((String, u8), Option<load::Party>)>,
    common: Option<Option<Arc<Dpd>>>,
    fall_max: Option<f32>,
    font: Option<Option<Arc<SystemFont>>>,
    /// The messages of each world's file asked for so far, by id.
    messages: HashMap<String, HashMap<u16, Option<Vec<u8>>>>,
    /// 03system's `arif` table (empty: it could not be read).
    arif: Option<Vec<u8>>,
    /// The motions given from outside the install (`give_motion`), each
    /// with the stamp of the file it was read from.
    given: HashMap<String, u64>,
}

/// The objects' state at a tick, to go back to.
struct Kept {
    at: f32,
    ticks: u64,
    actors: HashMap<usize, collide::Ground>,
    on: HashMap<usize, bool>,
    landed: HashMap<usize, landing::Landed>,
}

/// One actor as the game draws it at a frame.
pub struct ActorShown {
    /// Each vertex and each bone's matrix, in model space (the model's
    /// parts index the vertices).
    pub positions: Vec<[f32; 3]>,
    pub bones: Vec<Mat4>,
    /// Its root in the scene (at its parent's bone when it is attached).
    pub root: Transform,
    /// The part of its bones' place that is its motion's own travel, in
    /// model space: the object stands there (zero for one that rides
    /// another).
    pub travel: Vec3,
    /// 0..=1.
    pub alpha: f32,
    /// The mesh groups that show, where the event lists them (none: all).
    pub groups: Option<Vec<i16>>,
    /// Each part's corner colours under the light rig the actor holds
    /// (0x4E), as the event player shades them (none: it holds no rig;
    /// an empty list: the part has no normals and keeps its colours).
    pub lit: Option<Vec<Vec<[f32; 4]>>>,
}

/// Each part's corner colours under the rig `actor` holds at `frame`, its
/// bones and root as given: the event player's shading (`cutscene.rs`).
fn lit(
    actor: &ActorRuntime,
    bones: &[Mat4],
    root: &Transform,
    frame: f32,
) -> Option<Vec<Vec<[f32; 4]>>> {
    if *NO_LIGHT_RIGS {
        return None;
    }
    let light = Light::new(light_rig(&actor.light_rigs, frame)?, root);
    Some(
        actor
            .model
            .parts
            .iter()
            .map(|part| {
                part.corner_normals
                    .iter()
                    .map(|n| {
                        let direction = Vec3::from_array(n.direction);
                        if direction == Vec3::ZERO {
                            return [1.; 4];
                        }
                        light.colour(
                            bones
                                .get(usize::from(n.bone))
                                .map_or(direction, |m| m.transform_vector3(direction)),
                        )
                    })
                    .collect()
            })
            .collect(),
    )
}

/// What an actor is at a frame.
pub enum Seen {
    /// Not in the scene (no motion plays on it).
    Away,
    /// Its pose could not be made: it stays as it was last drawn.
    Kept,
    Shown(Box<ActorShown>),
}

/// An event's records, ready to be shown at any frame.
pub struct Replay {
    timeline: Timeline,
    actors: Vec<ActorRuntime>,
    /// Each actor's model file's name (as `load::Actor::model_name`).
    models: Vec<String>,
    grounds: collide::Grounds,
    /// The event frame and tick the objects were stepped to.
    at: f32,
    ticks: u64,
    kept: Vec<Kept>,
    fx: fx::Fx,
    /// The event frame the effects were stepped to (none: not started).
    fx_at: Option<f32>,
    font: Option<Arc<SystemFont>>,
    messages: HashMap<u16, Vec<u8>>,
    /// What could not be read, in words.
    pub notes: Vec<String>,
}

fn words(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Files {
    fn objects(
        &mut self,
        library: &mut Library,
    ) -> Result<Arc<Vec<objentry::ObjectEntry>>, String> {
        if let Some(o) = &self.objects {
            return Ok(o.clone());
        }
        let bytes = library.read("00objentry.bin").map_err(words)?;
        let objects = Arc::new(objentry::read(&bytes).map_err(words)?);
        self.objects = Some(objects.clone());
        Ok(objects)
    }

    /// The object that plays `object` in the events of room `area` of
    /// `world` with no save: the party's own object or weapon for one of
    /// the game's stand-ins (`load::stand_in`), else itself.
    pub fn stands_for(&mut self, library: &mut Library, world: &str, area: u8, object: u16) -> u16 {
        match self.objects(library) {
            Ok(objects) => self.stand_in(library, world, area, &objects, object),
            Err(_) => object,
        }
    }

    fn room(
        &mut self,
        library: &mut Library,
        world: &str,
        area: u8,
    ) -> Result<Arc<RoomFiles>, String> {
        if let Some((key, room)) = &self.room
            && key.0 == world
            && key.1 == area
        {
            return Ok(room.clone());
        }
        let name = format!("map/{world}{area:02}.map");
        let map = library.read(&name).map_err(words)?;
        let replacements = library.read_map_replacements(&name).unwrap_or_default();
        let room = Arc::new(RoomFiles {
            collision: crate::area::map_collision(&map, u64::MAX).ok(),
            effects: crate::area::map_pax(&map, &replacements).map(Arc::new),
            map,
        });
        self.room = Some(((world.to_owned(), area), room.clone()));
        Ok(room)
    }

    /// The object an actor's object stands for in this room (`load::stand_in`
    /// with the party of a scene played without a save).
    fn stand_in(
        &mut self,
        library: &mut Library,
        world: &str,
        area: u8,
        objects: &[objentry::ObjectEntry],
        object: u16,
    ) -> u16 {
        if !self
            .party
            .as_ref()
            .is_some_and(|(key, _)| key.0 == world && key.1 == area)
        {
            let party = load::world_party(library, world, area, objects, None);
            self.party = Some(((world.to_owned(), area), party));
        }
        self.party
            .as_ref()
            .and_then(|(_, party)| party.as_ref())
            .map(|party| load::stand_in(object, party))
            .filter(|&o| objects.iter().any(|e| e.object_id == u32::from(o)))
            .unwrap_or(object)
    }

    fn actor(
        &mut self,
        source: &ProbeSource,
        library: &mut Library,
        entry: &objentry::ObjectEntry,
    ) -> Result<Arc<ActorFiles>, String> {
        if let Some(found) = self.actors.get(&entry.object_id) {
            return found.clone();
        }
        let read = load::read_actor(
            source,
            library,
            entry,
            0,
            String::new(),
            &load::model_options(),
        )
        .map(|a| {
            Arc::new(ActorFiles {
                model: Arc::new(a.model),
                model_name: a.model_name,
                look_bone: a.look_bone,
                body: a.body,
                root_motion: a.root_motion,
                tilt: a.tilt,
                landing: a.landing.map(|(land, after)| landing::Motions {
                    land: Arc::new(land),
                    after: after.map(Arc::new),
                }),
                feet: a.feet,
            })
        })
        .map_err(words);
        self.actors.insert(entry.object_id, read.clone());
        read
    }

    /// A motion that is not in the install (a mod's own:
    /// `creator::recipe::game_cutscene::OwnMotion`): from now on `path`
    /// reads as the ANB `anb` gives. `stamp` tells one state of the mod's
    /// file from another, and the bytes are asked for only when it changed.
    pub fn give_motion(&mut self, path: &str, stamp: u64, anb: impl FnOnce() -> Option<Vec<u8>>) {
        if self.given.get(path) == Some(&stamp) {
            return;
        }
        let read = anb()
            .ok_or_else(|| format!("{path}: the mod's motion file could not be read"))
            .and_then(|bytes| {
                load::motion_of(path, &bytes)
                    .map(|(motion, triggers, ranges)| {
                        Arc::new(MotionFiles {
                            motion: Arc::new(motion),
                            triggers,
                            ranges,
                        })
                    })
                    .map_err(words)
            });
        self.motions.insert(path.to_owned(), read);
        self.given.insert(path.to_owned(), stamp);
    }

    fn motion(&mut self, library: &mut Library, path: &str) -> Result<Arc<MotionFiles>, String> {
        if let Some(found) = self.motions.get(path) {
            return found.clone();
        }
        let read = load::read_motion(library, path)
            .map(|(motion, triggers, ranges)| {
                Arc::new(MotionFiles {
                    motion: Arc::new(motion),
                    triggers,
                    ranges,
                })
            })
            .map_err(words);
        self.motions.insert(path.to_owned(), read.clone());
        read
    }

    fn pax(&mut self, library: &mut Library, name: &str) -> Result<Arc<Pax>, String> {
        if let Some(found) = self.paxes.get(name) {
            return found.clone();
        }
        let read = object_effect::read_pax_file(library, &format!("event/effect/{name}.pax"))
            .map(Arc::new)
            .map_err(words);
        self.paxes.insert(name.to_owned(), read.clone());
        read
    }

    fn common(&mut self, library: &mut Library) -> Option<Arc<Dpd>> {
        self.common
            .get_or_insert_with(|| {
                object_effect::read_dpd_file(library, "effect/texcommon.dpd")
                    .ok()
                    .map(Arc::new)
            })
            .clone()
    }

    /// The event font (fontimage.bar's `evt` plane with its widths).
    fn font(&mut self, source: &ProbeSource, library: &Library) -> Option<Arc<SystemFont>> {
        self.font
            .get_or_insert_with(|| {
                let image =
                    load::locator(library, &format!("msg/{LANGUAGE}/fontimage.bar")).ok()?;
                let info = load::locator(library, &format!("msg/{LANGUAGE}/fontinfo.bar")).ok()?;
                hud::load_fonts(source, image, info, &[b"evt\0"])
                    .into_iter()
                    .next()?
                    .ok()
                    .map(Arc::new)
            })
            .clone()
    }

    /// The messages `ids` of the world's file, where it has them.
    fn messages(
        &mut self,
        source: &ProbeSource,
        library: &Library,
        world: &str,
        ids: &[u16],
    ) -> HashMap<u16, Vec<u8>> {
        let known = self.messages.entry(world.to_owned()).or_default();
        let wanted: Vec<u16> = ids
            .iter()
            .copied()
            .filter(|id| !known.contains_key(id))
            .collect();
        if !wanted.is_empty() {
            let read = load::locator(library, &format!("msg/{LANGUAGE}/{world}.bar"))
                .ok()
                .and_then(|(index, ordinal, hash)| {
                    let ids: Vec<u32> = wanted.iter().map(|&m| u32::from(m)).collect();
                    hud::load_messages_optional(source, index, ordinal, hash, &ids).ok()
                });
            match read {
                Some(texts) => known.extend(wanted.iter().copied().zip(texts)),
                None => known.extend(wanted.iter().map(|&id| (id, None))),
            }
        }
        ids.iter()
            .filter_map(|id| Some((*id, known.get(id)?.clone()?)))
            .collect()
    }

    /// 03system's `arif` table, read once.
    fn arif(&mut self, library: &mut Library) -> &[u8] {
        self.arif.get_or_insert_with(|| {
            library
                .read("03system.bin")
                .ok()
                .and_then(|system| {
                    let table = data::bar::read_bar(&system).ok()?;
                    let e = table.entries.iter().find(|e| e.name_bytes == *b"arif")?;
                    let at = usize::try_from(e.offset).ok()?;
                    system.get(at..at + e.size as usize).map(<[u8]>::to_vec)
                })
                .unwrap_or_default()
        })
    }

    /// Every room's field and battle tracks in `arif`, each of its eight
    /// pairs (the story moves a world from one pair to the next): the
    /// world's code, the room, the field track and the battle track (0:
    /// none).
    pub fn rooms_music(&mut self, library: &mut Library) -> Vec<(&'static str, u8, u16, u16)> {
        let arif = self.arif(library);
        let mut out = Vec::new();
        for (world, code) in ::area::progress::WORLDS.iter().enumerate() {
            for area in 0..=u8::MAX {
                let Some(row) = arif_row(arif, world, area) else {
                    break;
                };
                for pair in row[0x10..0x30].as_chunks::<4>().0 {
                    let (field, battle) = (
                        u16::from_le_bytes([pair[0], pair[1]]),
                        u16::from_le_bytes([pair[2], pair[3]]),
                    );
                    if field != 0 || battle != 0 {
                        out.push((*code, area, field, battle));
                    }
                }
            }
        }
        out
    }

    /// The field track (BGM slot 0) room `area` of `world` plays as its
    /// event `name` starts in a game with no save: the one the room's own
    /// scripts set (the map script's op 0x10) in a program whose event
    /// script names the event, as the Theater finds it
    /// (`crate::theater::scene_event`); else the room's first pair in
    /// `arif`. None: silence, or nothing could be read.
    ///
    /// [I] The story can have moved the room to a later pair of `arif` by
    /// the time the event plays, and the room keeps the track it was
    /// entered with; a scene on its own knows neither.
    pub fn field_music(
        &mut self,
        library: &mut Library,
        world: &str,
        area: u8,
        name: &str,
    ) -> Option<i16> {
        let index = ::area::progress::world_index(world)?;
        let by_scripts = (|| {
            let bytes = library
                .read(&format!("ard/{LANGUAGE}/{world}{area:02}.ard"))
                .ok()?;
            let table = data::bar::read_bar(&bytes).ok()?;
            let script = |tag: &str| {
                let tag = data::ard::tag(tag);
                table
                    .entries
                    .iter()
                    .find(|e| {
                        e.entry_type == 13
                            && e.offset >= 0
                            && u32::from_le_bytes(e.name_bytes) == tag
                    })
                    .and_then(|e| bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
            };
            let scripts = [script("map"), script("btl"), script("evt")];
            let mut programs = data::ard::program_ids(scripts[2]?).ok()?;
            programs.sort_unstable();
            programs.dedup();
            programs.into_iter().find_map(|program| {
                let location = ::area::script::Location {
                    world: index,
                    area,
                    entrance: 0,
                    programs: [program; 3],
                };
                let setup = ::area::script::run(
                    &location,
                    scripts,
                    &mut ::area::script::ScriptRandom::default(),
                    &mut NoSave,
                )
                .ok()?;
                let named = setup.events.iter().any(|e| {
                    e.event.is_some_and(|(n, _)| {
                        n.to_le_bytes()
                            .iter()
                            .take_while(|&&b| b != 0)
                            .map(|&b| b as char)
                            .eq(name.chars())
                    })
                });
                let field = setup.bgm.map(|pair| pair[0]).filter(|&b| b != 0)?;
                named.then_some(field)
            })
        })();
        by_scripts
            .or_else(|| {
                let row = arif_row(self.arif(library), usize::from(index), area)?;
                Some(u16::from_le_bytes([row[0x10], row[0x11]])).filter(|&b| b != 0)
            })
            .and_then(|b| i16::try_from(b).ok())
    }
}

/// The game's path of the motion an Animation record names `script`
/// (`anm_<folder>/<file>`) for the actor the event's loads name `actor`
/// (`load::motion_path`); none: the name is not a motion's.
pub fn motion_file(script: &str, actor: &str) -> Option<String> {
    load::motion_path(script, actor, LANGUAGE)
}

/// A room's 0x40-byte row in `arif` (`crate::area`'s `arif_row`): the
/// worlds' count at +4, then for each world a u16 count of rooms and a u16
/// offset to its rows, from +8.
fn arif_row(arif: &[u8], world: usize, area: u8) -> Option<&[u8]> {
    let word = |o: usize| arif.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let worlds = u32::from_le_bytes(arif.get(4..8)?.try_into().ok()?);
    if world as u32 >= worlds {
        return None;
    }
    let (count, offset) = (word(8 + world * 4)?, word(10 + world * 4)?);
    if u16::from(area) >= count {
        return None;
    }
    let at = usize::from(offset) + usize::from(area) * 0x40;
    arif.get(at..at + 0x40)
}

/// A game with no save, for the room's scripts: no progress flag is set.
struct NoSave;

impl ::area::script::Game for NoSave {
    fn flag_set(&self, _flag: u32) -> bool {
        false
    }
}

/// A stretch of music under an event: one track from where the event's
/// records (or the room, for its field track) start it to where another
/// start in its slot, a track put in slot 1 or the event's end stops it,
/// with the level changes the records make on it meanwhile.
#[derive(Clone, Debug, PartialEq)]
pub struct Music {
    /// The track (`bgm/music<bgm>.win32.scd`, three digits).
    pub bgm: i16,
    /// The BGM slot it plays in (0: the field's).
    pub slot: u8,
    /// Event frames. The room's track starts with the event: it plays on
    /// from where the room had it, which a scene on its own cannot know.
    pub start: i32,
    /// None: it plays on as the event ends.
    pub stop: Option<i32>,
    /// The level it starts at (`music_gain`).
    pub level: u16,
    /// Each change after that: its event frame, the level it goes to and
    /// over how many seconds.
    pub fades: Vec<(i32, u16, f32)>,
    /// The room's field track, which no record of the event starts.
    pub field: bool,
}

/// The gain the event's player gives an event voice
/// (`0x3fff / 16383 * 0.8` in its `mixer.play`), for a viewer to set the
/// music against.
pub const VOICE_GAIN: f32 = 0.8;

/// The gain of a music level, before the track's own (`sound::Music`'s
/// `volume`): the event's player plays a track at its own level times this.
pub fn music_gain(level: u16) -> f32 {
    f32::from(level) / 16383.
}

/// The music the event `commands` play, in the order it starts: the
/// event's music records (0x30 SetBgm, 0x2E PlayBgm) run as the event's
/// player runs them (`super::music_cues`, `super::bgm_action`), under the
/// room's `field` track when there is one (in slot 0 from the start, at
/// the level a start gives it).
pub fn music(commands: &[Command], field: Option<i16>) -> Vec<Music> {
    use super::{BgmAction, MusicCue};
    let mut out: Vec<Music> = Vec::new();
    // Each slot's track, and the stretch that plays in it.
    let mut tracks: [Option<i16>; 2] = [None; 2];
    let mut playing: [Option<usize>; 2] = [None; 2];
    if let Some(bgm) = field.filter(|&b| b > 0) {
        tracks[0] = Some(bgm);
        playing[0] = Some(0);
        out.push(Music {
            bgm,
            slot: 0,
            start: 0,
            stop: None,
            level: 0x3000,
            fades: Vec::new(),
            field: true,
        });
    }
    for cue in super::music_cues(commands) {
        match cue {
            MusicCue::Set { frame, slot, bgm } => {
                if let Some(i) = playing[1].take() {
                    out[i].stop = Some(frame);
                }
                tracks[usize::from(slot == 1)] = Some(bgm);
            }
            MusicCue::Play {
                frame,
                slot,
                start,
                end,
                fade,
            } => {
                let s = usize::from(slot.min(1));
                match super::bgm_action(start, end, fade, playing[0].is_some()) {
                    BgmAction::Start(level) => {
                        // (A slot with no track starts nothing.)
                        let Some(bgm) = tracks[s].filter(|&b| b > 0) else {
                            continue;
                        };
                        if let Some(i) = playing[s].take() {
                            out[i].stop = Some(frame);
                        }
                        playing[s] = Some(out.len());
                        out.push(Music {
                            bgm,
                            slot: s as u8,
                            start: frame,
                            stop: None,
                            level,
                            fades: Vec::new(),
                            field: false,
                        });
                    }
                    BgmAction::Fade(level, seconds) => {
                        if let Some(i) = playing[s] {
                            out[i].fades.push((frame, level, seconds));
                        }
                    }
                    BgmAction::Nothing => {}
                }
            }
        }
    }
    out
}

impl Replay {
    /// The event `commands` of room `world` `area`, read from the install.
    /// `texts` are messages given in place of the world's own (a subtitle
    /// the script's maker wrote), by id. A file that cannot be read leaves
    /// its actor, motion or effect out and a line in `notes`.
    pub fn load(
        source: &ProbeSource,
        library: &mut Library,
        files: &mut Files,
        world: &str,
        area: u8,
        commands: &[Command],
        texts: &[(u16, Vec<u8>)],
    ) -> Replay {
        let mut notes: Vec<String> = Vec::new();
        // What the records name (as `load::load` gathers it).
        let mut actor_names: HashMap<i16, (u16, String)> = HashMap::new();
        let mut motion_requests = Vec::new();
        let mut message_ids = Vec::new();
        let mut effect_files = Vec::new();
        for command in commands {
            match command {
                Command::Loads { loads, .. } => {
                    for l in loads {
                        match l {
                            Load::Actor {
                                object,
                                actor,
                                name,
                            } => {
                                actor_names.insert(*actor, (*object, name.clone()));
                            }
                            Load::Motion { actor, name, .. } => {
                                motion_requests.push((*actor, name.clone()))
                            }
                            Load::Effect { id, name } => effect_files.push((*id, name.clone())),
                            _ => {}
                        }
                    }
                }
                Command::Actor {
                    object,
                    actor,
                    name,
                } => {
                    actor_names
                        .entry(*actor)
                        .or_insert_with(|| (*object, name.clone()));
                }
                Command::Animation { actor, name, .. } => {
                    motion_requests.push((*actor, name.clone()))
                }
                Command::Subtitle { message, .. } => message_ids.push(*message),
                _ => {}
            }
        }
        let objects = files.objects(library).unwrap_or_else(|e| {
            notes.push(format!("the game's object list could not be read: {e}"));
            Arc::new(Vec::new())
        });
        let mut ids: Vec<i16> = actor_names.keys().copied().collect();
        ids.sort_unstable();
        let mut read: Vec<(i16, String, Arc<ActorFiles>)> = Vec::new();
        let mut crowd_actors: HashMap<i16, objentry::ObjectEntry> = HashMap::new();
        for id in ids {
            let (object, name) = actor_names[&id].clone();
            let object = files.stand_in(library, world, area, &objects, object);
            let Some(entry) = objects.iter().find(|o| o.object_id == u32::from(object)) else {
                notes.push(format!("{name}: the game has no object {object:#x}"));
                continue;
            };
            if load::is_crowd(entry) {
                crowd_actors.insert(id, entry.clone());
            }
            match files.actor(source, library, entry) {
                Ok(a) => read.push((id, name, a)),
                Err(e) => notes.push(format!("{name} could not be read: {e}")),
            }
        }
        let mut motions: HashMap<i16, HashMap<String, Arc<InterpolatedMotion>>> = HashMap::new();
        let mut ranges: HashMap<i16, HashMap<String, Vec<load::TextureRange>>> = HashMap::new();
        let mut triggers: HashMap<(i16, String), Vec<load::FrameTrigger>> = HashMap::new();
        let mut missing: Vec<String> = Vec::new();
        for (actor, script) in motion_requests {
            if motions.get(&actor).is_some_and(|m| m.contains_key(&script)) {
                continue;
            }
            let Some((_, actor_name)) = actor_names.get(&actor) else {
                continue;
            };
            let Some(path) = load::motion_path(&script, actor_name, LANGUAGE) else {
                continue;
            };
            match files.motion(library, &path) {
                Ok(m) => {
                    motions
                        .entry(actor)
                        .or_default()
                        .insert(script.clone(), m.motion.clone());
                    if !m.triggers.is_empty() {
                        triggers.insert((actor, script.clone()), m.triggers.clone());
                    }
                    if !m.ranges.is_empty() {
                        ranges
                            .entry(actor)
                            .or_default()
                            .insert(script, m.ranges.clone());
                    }
                }
                Err(e) => {
                    if !missing.contains(&path) {
                        notes.push(format!("{path} could not be read: {e}"));
                        missing.push(path);
                    }
                }
            }
        }
        let room = files.room(library, world, area).ok();
        if room.is_none() {
            notes.push(format!("the map of {world}{area:02} could not be read"));
        }
        let mut paxes = Vec::new();
        for (id, name) in effect_files {
            match files.pax(library, &name) {
                Ok(pax) => paxes.push((id, pax)),
                Err(e) => notes.push(format!("the effect {name} is left out: {e}")),
            }
        }
        let crowds = match &room {
            Some(room) if !crowd_actors.is_empty() => {
                load::event_crowds(library, commands, &crowd_actors, &room.map)
            }
            _ => Vec::new(),
        };
        let effects = load::EffectFiles {
            paxes,
            triggers,
            crowds,
            map: room.as_ref().and_then(|r| r.effects.clone()),
            points: Vec::new(),
        };
        let common = files.common(library);
        let fall_max = *files
            .fall_max
            .get_or_insert_with(|| load::sstm_fall_max(library).unwrap_or(16.));
        message_ids.sort_unstable();
        message_ids.dedup();
        let mut messages = files.messages(source, library, world, &message_ids);
        messages.extend(texts.iter().cloned());
        let font = files.font(source, library);
        let models = read.iter().map(|(_, _, a)| a.model_name.clone()).collect();
        let actors = read
            .into_iter()
            .map(|(id, name, a)| ActorRuntime {
                id,
                name,
                model: a.model.clone(),
                motions: motions.remove(&id).unwrap_or_default(),
                texture_ranges: ranges.remove(&id).unwrap_or_default(),
                // (Second skins are not drawn here.)
                texture_fades: Vec::new(),
                look_bone: a.look_bone,
                body: a.body,
                root_motion: a.root_motion,
                tilt: a.tilt,
                landing: a.landing.clone(),
                feet: a.feet.clone(),
                foot_ik: commands
                    .iter()
                    .filter_map(|c| match c {
                        Command::Ik { frame, actor, on } if *actor == id => {
                            Some((f32::from(*frame), *on))
                        }
                        _ => None,
                    })
                    .collect(),
                // The light rigs (0x4E) that shade it, as the event
                // player reads them (`ActorShown::lit`).
                light_rigs: commands
                    .iter()
                    .filter_map(|c| match c {
                        Command::Lights(rigs) => Some(rigs),
                        _ => None,
                    })
                    .flatten()
                    .filter(|r| r.actor == id)
                    .map(|r| (f32::from(r.start), f32::from(r.end), r.data))
                    .collect(),
            })
            .collect();
        Replay {
            timeline: Timeline::new(commands),
            actors,
            models,
            grounds: collide::Grounds::new(room.and_then(|r| r.collision.clone()), fall_max),
            at: 0.,
            ticks: 0,
            kept: Vec::new(),
            fx: fx::Fx::new(effects, common, commands),
            fx_at: None,
            font,
            messages,
            notes,
        }
    }

    /// The event's last frame.
    pub fn end_frame(&self) -> f32 {
        self.timeline.end_frame.max(1) as f32
    }

    /// The actors that could be read: the script's number, its model
    /// (unmerged, as the game draws it) and its model file's name.
    pub fn actors(&self) -> impl Iterator<Item = (i16, &Arc<InspectionModel>, &str)> {
        self.actors
            .iter()
            .zip(&self.models)
            .map(|(a, name)| (a.id, &a.model, name.as_str()))
    }

    /// One tick's advance of the event clock at `frame` (`stage::step`: two
    /// ticks an event frame, scaled by the game speed).
    fn tick_step(&self, frame: f32) -> f32 {
        (EVENT_FPS / TICK_HZ as f32 * self.timeline.screen.speed(frame)).max(0.01)
    }

    /// The objects stepped to `frame`, tick by tick as the game steps them
    /// (their motions' travel, the script's writes of their place, the
    /// map collision); gone back from the nearest state kept before it.
    pub fn seek(&mut self, frame: f32) {
        let frame = frame.clamp(0., self.end_frame());
        if frame + 1e-3 < self.at {
            while self.kept.last().is_some_and(|k| k.at > frame + 1e-3) {
                self.kept.pop();
            }
            match self.kept.last() {
                Some(k) => {
                    self.at = k.at;
                    self.ticks = k.ticks;
                    self.grounds.actors = k.actors.clone();
                    self.grounds.on = k.on.clone();
                    self.grounds.landed = k.landed.clone();
                }
                None => {
                    self.at = 0.;
                    self.ticks = 0;
                    self.grounds.actors.clear();
                    self.grounds.on.clear();
                    self.grounds.landed.clear();
                }
            }
        }
        loop {
            let next = self.at + self.tick_step(self.at);
            if next > frame + 1e-4 {
                break;
            }
            self.at = next;
            self.ticks += 1;
            collide::step_objects(
                &self.timeline,
                &self.actors,
                self.at,
                u64::MAX,
                &mut self.grounds,
                |_| {},
            );
            if self.ticks.is_multiple_of(KEEP_EVERY)
                && self.kept.last().is_none_or(|k| k.at < self.at)
            {
                self.kept.push(Kept {
                    at: self.at,
                    ticks: self.ticks,
                    actors: self.grounds.actors.clone(),
                    on: self.grounds.on.clone(),
                    landed: self.grounds.landed.clone(),
                });
            }
        }
    }

    /// Every actor at `frame` (after `seek` to it), in `actors` order, as
    /// the event player draws them.
    pub fn show(&self, frame: f32) -> Vec<Seen> {
        let frame = frame.clamp(0., self.end_frame());
        let mut bones: HashMap<usize, Vec<Mat4>> = HashMap::new();
        let mut placed: HashMap<usize, Transform> = HashMap::new();
        let mut seen: Vec<Seen> = Vec::with_capacity(self.actors.len());
        for index in 0..self.actors.len() {
            seen.push(
                match super::show_actor(&self.timeline, &self.actors, &self.grounds, index, frame) {
                    Showing::Hidden => Seen::Away,
                    Showing::Kept => Seen::Kept,
                    Showing::Shown(s) => {
                        bones.insert(index, s.bones.clone());
                        placed.insert(index, s.transform);
                        let lit = lit(&self.actors[index], &s.bones, &s.transform, frame);
                        Seen::Shown(Box::new(ActorShown {
                            positions: s.positions,
                            bones: s.bones,
                            root: s.transform,
                            travel: s.travel,
                            alpha: s.alpha,
                            groups: s.groups,
                            lit,
                        }))
                    }
                },
            );
        }
        for (index, actor) in self.actors.iter().enumerate() {
            if let Seen::Shown(shown) = &mut seen[index]
                && let Some(at) = super::attached_root(
                    &self.timeline,
                    &self.actors,
                    actor.id,
                    frame,
                    &bones,
                    &placed,
                )
            {
                shown.root = at;
            }
        }
        seen
    }

    /// The event's camera at `frame`: its place in the scene and its field
    /// of view in radians (none: no shot holds the frame), riding with the
    /// player's object while the event has it follow. The shake is left
    /// out.
    pub fn camera(&self, frame: f32) -> Option<(Transform, f32)> {
        let frame = frame.clamp(0., self.end_frame());
        let mut placed: HashMap<usize, Transform> = HashMap::new();
        if self.timeline.follows_player(frame)
            && let Some(id) = self.timeline.followed_actor()
            && let Some(index) = self.actors.iter().position(|a| a.id == id)
            && let Showing::Shown(s) =
                super::show_actor(&self.timeline, &self.actors, &self.grounds, index, frame)
        {
            placed.insert(index, s.transform);
        }
        super::camera_at(&self.timeline, &self.actors, &placed, frame)
    }

    /// The map's background groups that show at `frame`, and whether its
    /// sky does.
    pub fn room(&self, frame: f32) -> (u64, bool) {
        (
            self.timeline.bg_mask(u64::MAX, frame),
            self.timeline.screen.sky(frame),
        )
    }

    /// The screen's fade layers at `frame` in the order the event player
    /// draws them, each white (else black) and how opaque: two under the
    /// subtitles, then the curtain over them (the event's own fade in and
    /// the fades of kinds 6 and 7).
    pub fn fades(&self, frame: f32) -> [Option<(bool, f32)>; 3] {
        let layer = |index: usize| {
            let start = if index == 2 { self.timeline.fade_in } else { 0 };
            super::screen::layer_colour(&self.timeline.fades, index, start, frame)
                .map(|c| (c.white, c.alpha))
        };
        [layer(1), layer(0), layer(2)]
    }

    /// The event font's picture: straight RGBA, its size, and the HD
    /// texels to one of the font's own.
    pub fn font(&self) -> Option<(&[u8], [u32; 2], f32)> {
        self.font
            .as_ref()
            .map(|f| (f.rgba.as_slice(), f.size, f.texel_scale as f32))
    }

    /// The subtitles on screen at `frame`: quads of the event font in the
    /// game's overlay space (`visual::overlay`: 416 high, x 256 at the
    /// middle of the picture), laid out as the event player lays them.
    pub fn subtitles(&self, frame: f32) -> Vec<data::sprite_sequence::Quad> {
        let Some(font) = &self.font else {
            return Vec::new();
        };
        super::subtitle_glyphs(&self.timeline, &self.messages, &font.widths, frame)
            .iter()
            .flat_map(|glyphs| visual::dialogue::glyph_quads(glyphs))
            .collect()
    }

    /// The effects stepped to `frame` as the game steps them each tick
    /// (the script's effects, the ones the motions start, the map's, the
    /// crowds), seen from `camera` (the viewer's own, in the scene). Going
    /// back, or far ahead, starts them again at most `EFFECTS_BEFORE`
    /// frames before `frame`. True while something was stepped.
    pub fn effects_to(&mut self, frame: f32, camera: Transform) -> bool {
        let frame = frame.clamp(0., self.end_frame());
        let from = match self.fx_at {
            Some(at) if at <= frame + 1e-3 && frame - at <= EFFECTS_BEFORE => at,
            _ => {
                self.fx.rewind();
                (frame - EFFECTS_BEFORE).max(0.)
            }
        };
        let mut at = from;
        let mut stepped = self.fx_at != Some(from);
        loop {
            let next = at + self.tick_step(at);
            if next > frame + 1e-4 {
                break;
            }
            at = next;
            let mask = self.timeline.bg_mask(u64::MAX, at);
            self.fx
                .step_seen(at, &self.timeline, &self.actors, mask, Some(camera));
            self.fx.log.clear();
            stepped = true;
        }
        self.fx_at = Some(at);
        stepped
    }

    /// The effects' meshes as last stepped, made under `parent`.
    pub fn effects_present(
        &mut self,
        commands: &mut Commands,
        parent: Entity,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<EffectMaterial>,
        images: &mut Assets<Image>,
        seen: &mut Query<&mut Visibility, With<EffectMesh>>,
    ) {
        fx::present_under(
            commands,
            &mut self.fx,
            Some(parent),
            meshes,
            materials,
            images,
            seen,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(frame: i16, bank: i16, bgm: i16) -> Command {
        Command::SetBgm { frame, bank, bgm }
    }

    fn play(frame: i16, bank: u8, levels: (u8, u8), fade: u8) -> Command {
        Command::PlayBgm {
            frame,
            volume_continue: 0,
            volume_start: levels.0,
            volume_end: levels.1,
            fade,
            bank,
        }
    }

    /// The room's track fades out, the event's own starts in slot 1, is
    /// lowered and is replaced: each stretch is told with what the records
    /// do to it, as the event's player runs them.
    #[test]
    fn the_events_music_is_told_as_its_player_plays_it() {
        let commands = [
            play(10, 0, (0, 2), 1),
            set(40, 1, 118),
            play(40, 1, (0, 0), 0),
            play(90, 1, (0, 1), 0),
            set(200, 1, 119),
            play(230, 1, (0, 0), 0),
        ];
        let told = music(&commands, Some(51));
        assert_eq!(told.len(), 3);
        // The room's: from the start, faded to nothing over index 1's
        // length (0x28 * 8 / 240 s) by the first record.
        assert_eq!(
            told[0],
            Music {
                bgm: 51,
                slot: 0,
                start: 0,
                stop: None,
                level: 0x3000,
                fades: vec![(10, 0, 40. * 8. / 240.)],
                field: true,
            }
        );
        // Slot 1's first: started at 40, halved at 90, cut where the next
        // track is put in its slot (200), before that one starts (230).
        assert_eq!((told[1].bgm, told[1].slot), (118, 1));
        assert_eq!((told[1].start, told[1].stop), (40, Some(200)));
        assert_eq!(told[1].level, 0x3000);
        assert_eq!(told[1].fades, vec![(90, 0x1800, 20. * 8. / 240.)]);
        assert_eq!((told[2].bgm, told[2].start, told[2].stop), (119, 230, None));
        assert!(!told[2].field);
        // With no room's track and no record, nothing plays; a start in a
        // slot no record put a track in starts nothing.
        assert!(music(&[], None).is_empty());
        assert!(music(&[play(5, 1, (0, 0), 0)], None).is_empty());
        // Levels 1 and 1 start slot 1 at half while slot 0 is silent, and
        // only fade it (over 204.8 s) while slot 0 plays.
        let half = music(&[set(0, 1, 60), play(0, 1, (1, 1), 0)], None);
        assert_eq!((half[0].level, half[0].fades.len()), (0x1800, 0));
        let under = music(
            &[set(0, 1, 60), play(0, 1, (0, 0), 0), play(30, 1, (1, 1), 0)],
            Some(51),
        );
        assert_eq!(under[1].fades, vec![(30, 0x1800, 204.8)]);
        assert_eq!(music_gain(0x3000), 0x3000 as f32 / 16383.);
    }

    /// A room's row in `arif` is found by its world's count and offset.
    #[test]
    fn a_rooms_row_is_found_in_arif() {
        // Two worlds: the first with no rooms, the second with two rooms
        // from 0x10.
        let mut arif = vec![0u8; 0x10 + 0x80];
        arif[4] = 2;
        arif[12..14].copy_from_slice(&2u16.to_le_bytes());
        arif[14..16].copy_from_slice(&0x10u16.to_le_bytes());
        arif[0x10 + 0x40 + 0x10..0x10 + 0x40 + 0x12].copy_from_slice(&118u16.to_le_bytes());
        assert!(arif_row(&arif, 0, 0).is_none());
        assert!(arif_row(&arif, 2, 0).is_none());
        assert!(arif_row(&arif, 1, 2).is_none());
        let row = arif_row(&arif, 1, 1).unwrap();
        assert_eq!(u16::from_le_bytes([row[0x10], row[0x11]]), 118);
    }
}
