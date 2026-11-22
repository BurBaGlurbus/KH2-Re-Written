//! The Ability Builder (docs/creator-kit.md, "Ability Builder"): an
//! ability's or a spell's own window. The test room in the middle (the
//! caster with his Keyblade and the Shadow, playing at the playhead), a
//! video-editor timeline under it (a row for each clip: the animation,
//! hitboxes, effects, sounds, movement, states, camera), the library on
//! the left (Animations, Sounds, VFX, Nodes, with a search) to drag onto
//! the room or the timeline, the chosen clip's settings sliding in from the
//! right, and Play, Loop, speed, Undo, Redo and Test in game along the top. The same move shows as an ordered list of nodes (Animation, Wait,
//! Hitbox, Sound, Push...) in place of the timeline: two views of the one
//! recipe, which every change is written to at once (and kept in the
//! history). A move copies out and pastes in as a code (`creator::moves`).
//! Each track says whether it reaches the game or is preview only, and why.
//! [rewrite design: the original has no such tool]
use super::flow::{self, Make, Step};
use super::theme::{self, Btn, Ctx, Icon, grow, inside};
use super::{Act, Kind, Kit, Mouse, Opt, Rect, Row, Seg, Target, Ui, pages};
use crate::launcher::paint::{Face, rgba};
use bevy::prelude::Vec3;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The timeline counts in sixtieths of a second, as the game's triggers do.
pub const FPS: f32 = 60.;

/// The timeline's tracks, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Track {
    Animation,
    /// One animation of the move's own mix (`"animations"`): cut, moved,
    /// on top of or after another, faded in and out.
    Mix,
    Hitbox,
    Effect,
    Sound,
    Movement,
    Rule,
    Camera,
    /// Game moves: one of the game's spells' programs, on the Animation
    /// track's lane.
    GameMove,
}

pub const TRACKS: [Track; 8] = [
    Track::Animation,
    Track::Mix,
    Track::Hitbox,
    Track::Effect,
    Track::Sound,
    Track::Movement,
    Track::Rule,
    Track::Camera,
];

impl Track {
    /// The recipe's list the track's clips are (none: the animation).
    pub fn list(self) -> Option<&'static str> {
        match self {
            Track::Animation => None,
            Track::Mix => Some("animations"),
            Track::Hitbox => Some("hits"),
            Track::Effect => Some("effects"),
            Track::Sound => Some("sounds"),
            Track::Movement => Some("movement"),
            Track::Rule => Some("rules"),
            Track::Camera => Some("camera"),
            Track::GameMove => Some("programs"),
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Track::Animation => "Animation",
            Track::Mix => "Animations",
            Track::Hitbox => "Hitboxes",
            Track::Effect => "Effects",
            Track::Sound => "Sounds",
            Track::Movement => "Movement",
            Track::Rule => "States",
            Track::Camera => "Camera",
            Track::GameMove => "Game moves",
        }
    }

    pub fn one(self) -> &'static str {
        match self {
            Track::Animation | Track::Mix => "Animation",
            Track::Hitbox => "Hitbox",
            Track::Effect => "Effect",
            Track::Sound => "Sound",
            Track::Movement => "Push",
            Track::Rule => "Rule",
            Track::Camera => "Camera",
            Track::GameMove => "Game move",
        }
    }

    /// The track's own colour: its chip, clips, shapes on the stage and the
    /// inspector's header.
    pub fn colour(self) -> u32 {
        match self {
            Track::Animation | Track::Mix => 0xf5e88a,
            Track::Hitbox => 0xf7a8b8,
            Track::Effect => 0xee9cf0,
            Track::Sound => 0x8be8b5,
            Track::Movement => 0x9fdcf7,
            Track::Rule => 0xf7c97a,
            Track::Camera => 0x7de3e3,
            Track::GameMove => 0xc9b8ff,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Track::Animation | Track::Mix => Icon::Studio,
            Track::Hitbox => Icon::Attack,
            Track::Effect => Icon::Spell,
            Track::Sound => Icon::Audio,
            Track::Movement => Icon::Right,
            Track::Rule => Icon::Shield,
            Track::Camera => Icon::Eye,
            Track::GameMove => Icon::Spell,
        }
    }
}

/// Whether a track of a kind reaches the game, and the line that says so.
pub fn reach(make: Make, track: Track) -> (bool, &'static str) {
    match (make, track) {
        (Make::Ability, Track::Animation) => (
            true,
            "In the game: a copy of the motion, at its speed. Drag its ends to cut it, or add another animation to mix them.",
        ),
        (Make::Ability, Track::Mix) => (
            true,
            "In the game: the animations are mixed into one motion (their cuts, speeds and fades as here); the Keyblade is held in the hand.",
        ),
        (Make::Ability, Track::Hitbox) => (
            true,
            "In the game: Keyblade hits are the weapon's own windows; a sphere or oval is tested by the rewrite's move runner.",
        ),
        (Make::Ability, Track::Effect) => (
            true,
            "In the rewrite's test room (its move runner places them); the original game has no placed effect files.",
        ),
        (Make::Ability, Track::Sound) => (
            true,
            "In the game: the motion's own sound trigger. A bank plays only where it is loaded.",
        ),
        (Make::Ability, Track::Movement) => (
            true,
            "In the rewrite's test room: its move runner pushes Sora before collision.",
        ),
        (Make::Ability, Track::Rule) => (
            true,
            "In the game: the motion's own windows (cannot be hurt, next press, can act).",
        ),
        (Make::Magic, Track::Animation) => {
            (true, "In the game: the cast of the spell it moves like.")
        }
        (Make::Magic, Track::Hitbox) => (
            true,
            "In the rewrite's test room: a spell with a timeline runs it in place of the program it is like; each hit uses the spell's own attack row (a Keyblade swing becomes a sphere in front).",
        ),
        (Make::Magic, Track::Effect) => (
            true,
            "In the rewrite's test room: the move runner places them from the cast's start.",
        ),
        (Make::Magic, Track::Sound) => (
            true,
            "In the rewrite's test room: the move runner plays it (the cast motion is shared, so it is not written into it).",
        ),
        (Make::Magic, Track::Movement) => (
            true,
            "In the rewrite's test room: the move runner pushes Sora from the cast's start.",
        ),
        (_, Track::Camera) => (
            true,
            "In the rewrite's test room: its camera turns to the locked target or shakes over the window; the original game's motions have no camera of their own.",
        ),
        (_, Track::GameMove) => (
            true,
            "In the rewrite's test room: the move runner starts that spell's own program at this frame (its tier's record and rows).",
        ),
        (Make::Magic, Track::Rule) => (
            true,
            "I-frames: in the rewrite's test room. Combo window and Cancel window: preview only (a cast has no combo window of its own).",
        ),
        _ => (false, "Preview only."),
    }
}

/// One clip: its track and its place in the track's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Clip {
    pub track: Track,
    pub index: usize,
}

// ---------------------------------------------------------------------------
// Problems the check finds, at their clips.

/// A recipe field path (`hits[0].like`) as its list, place and the rest.
fn field_parts(field: &str) -> (&str, Option<usize>, &str) {
    let (head, rest) = field.split_once('.').unwrap_or((field, ""));
    match head.split_once('[') {
        Some((list, at)) => (list, at.trim_end_matches(']').parse().ok(), rest),
        None => (head, None, rest),
    }
}

/// The track (and clip) a problem's field is about.
pub fn problem_clip(field: &str) -> Option<(Track, Option<usize>)> {
    let (list, index, _) = field_parts(field);
    let track = match list {
        "animation" | "speed" | "imported_animation" => {
            return Some((Track::Animation, Some(0)));
        }
        "hits" => Track::Hitbox,
        "effects" => Track::Effect,
        "sounds" => Track::Sound,
        "movement" => Track::Movement,
        "rules" => Track::Rule,
        "camera" => Track::Camera,
        "programs" => Track::GameMove,
        _ => return None,
    };
    Some((track, index))
}

/// The numbers written in a sentence, in order.
fn numbers_in(text: &str) -> Vec<u64> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|w| w.parse().ok())
        .collect()
}

/// A problem the check found, in the Studio's words: what is wrong with
/// which part and what to change. No field paths, file paths, command
/// line hints or reader wording (`Problem::sentence` is the command
/// line's).
pub fn plain(p: &creator::recipe::Problem) -> String {
    let (list, index, rest) = field_parts(&p.field);
    let n = index.map_or(1, |i| i + 1);
    let what = |rest: &str| match rest.split('.').next().unwrap_or("") {
        "frames" | "frame" => "frames",
        "tint" => "colour",
        "scale" => "size",
        "offset" | "at" => "place",
        "push" => "distance",
        "strength" => "strength",
        "volume" | "start" | "fade_in" | "fade_out" => "volume or fade",
        "bank" => "bank",
        "power" => "power",
        "element" => "element",
        "shape" => "size, place or flight",
        _ => "setting",
    };
    let numbers = numbers_in(&p.problem);
    match (list, rest) {
        ("hits", "") if index.is_none() => {
            "A move needs one to eight hits: drag a hit from the Hits tab onto the timeline, or delete one past the eighth.".into()
        }
        ("hits", "like") => format!(
            "Hit {n} copies a hit the game does not have. Drop a hit from the Hits tab in its place."
        ),
        ("hits", _) => format!(
            "Hit {n}: its {} is out of range. Change it in the inspector.",
            what(rest)
        ),
        ("effects", "file") if p.problem.starts_with("names") => format!(
            "Effect {n} is not one of the game's effects. Drop an effect from the Effects tab in its place."
        ),
        ("effects", "file") => {
            format!("Effect {n} has no effect chosen. Drop one from the Effects tab in its place.")
        }
        ("effects", "element") => match numbers.as_slice() {
            [part, count, ..] => format!(
                "Effect {n} shows part {part}, but its file has {count} parts (0 to {}). Pick another part in the inspector.",
                count.saturating_sub(1)
            ),
            _ => format!("Effect {n}: its part is not in its file. Pick another in the inspector."),
        },
        ("effects", _) => format!(
            "Effect {n}: its {} is out of range. Change it in the inspector.",
            what(rest)
        ),
        ("sounds", "") if index.is_none() => "This move has more sounds and rules than one animation holds. Delete some.".into(),
        ("sounds", "sound") => match numbers.as_slice() {
            [sound, count, ..] => format!(
                "Sound {n} is sound {sound}, but its bank has {count} sounds (0 to {}). Pick another sound in the inspector.",
                count.saturating_sub(1)
            ),
            _ => format!("Sound {n} is not in its bank. Pick another sound in the inspector."),
        },
        ("sounds", _) => format!(
            "Sound {n}: its {} is out of range. Change it in the inspector.",
            what(rest)
        ),
        ("movement", _) => format!(
            "Push {n}: its {} is out of range (a push reaches at most 3000 units). Change it in the inspector.",
            what(rest)
        ),
        ("rules", "kind") => format!(
            "Rule {n} is not a rule the game knows. Drop a rule from the Moves tab in its place."
        ),
        ("rules", _) => format!(
            "Rule {n}: its {} is out of range. Change it in the inspector.",
            what(rest)
        ),
        ("camera", "kind") => format!(
            "Camera {n} is neither a look nor a shake. Drop one from the Moves tab in its place."
        ),
        ("camera", _) => format!(
            "Camera {n}: its {} is out of range. Change it in the inspector.",
            what(rest)
        ),
        ("programs", _) => format!(
            "Game move {n} is not one of the game's spells. Drop one from the Moves tab in its place."
        ),
        ("animation", _) => "This animation is not one Sora can play in the game. Pick another for the Animation clip, or drop a game move from the Moves tab.".into(),
        ("speed", _) => "This animation cannot play at another speed in the game. Set the Animation clip's speed back to 1.".into(),
        ("imported_animation", _) => {
            let why = p
                .problem
                .split_whitespace()
                .filter(|w| !w.contains('/') && !w.contains('\\'))
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "Your own animation cannot be used ({why}). Import it again on the Animation clip, or pick one of the game's."
            )
        }
        ("like", _) => "The attack this move goes ahead of is not one the game has. Pick another under Goes ahead of.".into(),
        ("when", _) => "A condition of this move is out of range. Change it under Conditions.".into(),
        ("unlock", _) => "The ability that unlocks this move is not written right. Change it in the Basics step.".into(),
        ("name", _) => "The name is not written right. Change it in the Basics step.".into(),
        _ if p.problem.starts_with("the file is not valid JSON") => {
            "The move's text has a typing mistake. Undo the last change, or fix it in the code view.".into()
        }
        _ if p.problem.starts_with("the game's file") => {
            "The game's files could not be read. Check the game folder in Settings, then try again.".into()
        }
        _ => {
            // The reader's own words, its hints and file paths left out.
            let text = p.problem.split(" (see:").next().unwrap_or(&p.problem);
            let words: Vec<&str> = text
                .split_whitespace()
                .filter(|w| !w.contains('/') && !w.contains('\\'))
                .collect();
            let mut text = words.join(" ");
            if let Some(first) = text.get(..1) {
                text = first.to_uppercase() + &text[1..];
            }
            if p.field.is_empty() {
                format!("{text}.")
            } else {
                format!("{}: {text}.", p.field.replace('_', " "))
            }
        }
    }
}

/// A problem with a recipe of a project, in the Studio's words, named by
/// the recipe's own name rather than its file.
pub fn plain_in(folder: &Path, file: &str, p: &creator::recipe::Problem) -> String {
    let v = pages::load(&folder.join(file));
    let name = v
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| stem(file).replace('-', " "));
    format!("{name}: {}", plain(p))
}

/// When the problem is in the move open in the builder (or one of its
/// variants): that recipe is shown, the clip it is about chosen and
/// marked with the plain message beside it, and a toast says so. True when
/// it was.
pub fn stop_at(k: &mut Kit, folder: &Path, file: &str, p: &creator::recipe::Problem) -> bool {
    if !active(k) {
        return false;
    }
    let Some((open_file, _)) = open(k) else {
        return false;
    };
    let path = folder.join(file);
    let same = |a: &Path, b: &Path| {
        a == b
            || std::fs::canonicalize(a)
                .ok()
                .zip(std::fs::canonicalize(b).ok())
                .is_some_and(|(a, b)| a == b)
    };
    if !same(&open_file, &path) {
        let Some((variant, _)) = variants(&open_file)
            .into_iter()
            .find(|(f, _)| same(f, &path))
        else {
            return false;
        };
        open_variant(k, variant);
    }
    let Some((file, _)) = open(k) else {
        return false;
    };
    // The clip chosen (its settings in the inspector), then its mark.
    if let Some((track, Some(index))) = problem_clip(&p.field) {
        run(k, Do::Select(Some(Clip { track, index })));
    }
    let words = plain(p);
    k.problem = Some(words.clone());
    k.problem_at = Some((file, p.field.clone()));
    super::actions::toast(k, format!("Fix the marked clip first: {words}"), None);
    true
}

/// The problem marked in the open move: its track and clip, and its words.
fn marked(k: &Kit, file: &Path) -> Option<(Track, Option<usize>, String)> {
    let words = k.problem.clone()?;
    let (at, field) = k.problem_at.as_ref()?;
    if at != file {
        return None;
    }
    let (track, index) = problem_clip(field)?;
    Some((track, index, words))
}

/// A clip that plays in the Studio's preview but not in the game (or not
/// in the test room), and why. [rewrite design]
fn preview_only(v: &Value, make: Make, clip: Clip) -> Option<String> {
    let item = clip
        .track
        .list()
        .and_then(|l| v.get(l)?.as_array()?.get(clip.index));
    match clip.track {
        Track::Sound => {
            let bank = item?.get("bank")?.as_u64()? as u16;
            (!banks().is_empty() && !resident(bank)).then(|| {
                format!(
                    "Preview only in the test room: bank {bank} is not loaded there. In the game it plays only where that bank is loaded."
                )
            })
        }
        Track::Rule if make == Make::Magic => {
            let kind = item?.get("kind")?.as_str()?;
            (kind != "invincible").then(|| {
                "Preview only: a cast has no combo window of its own, so the Combo and Cancel windows do nothing in the game.".to_owned()
            })
        }
        _ => None,
    }
}

/// The builder's buttons and keys.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Play,
    Loop,
    Rate,
    Nodes(bool),
    Fit,
    CopyCode,
    PasteCode,
    Tab(u8),
    /// Play speed: 0 a quarter, 1 half, 2 full.
    RateTo(u8),
    /// The ability's own settings in the panel (again: away).
    Details,
    /// The panel away.
    ClosePanel,
    /// Everything is saved as it is made: says so.
    Save,
    /// The playhead a frame back or on.
    StepFrame(i32),
    /// The timeline closer (1) or wider (-1), about the playhead.
    Zoom(i32),
    /// The builder's keys, listed.
    Keys,
    /// The room seen as it starts.
    ResetView,
    /// The menu bar's Edit: on the chosen clips.
    Copy,
    Cut,
    Paste,
    DeleteChosen,
    SelectAll,
    /// A clip switched off or back on.
    Mute(Clip),
    /// The chosen clips again, after themselves.
    Duplicate,
    Select(Option<Clip>),
    Delete(Clip),
    PlaySound(usize),
    /// Open one of the attack's variants (its recipe file).
    Variant(PathBuf),
    /// Add a variant: the air one (true) or a named one.
    AddVariant(bool),
}

/// A clip being moved or trimmed on the timeline: which part was taken,
/// where, and the clips with their frames when it started.
#[derive(Clone, Debug)]
pub struct ClipDrag {
    part: u8,
    grab: f32,
    /// Where the mouse took it (the drag starts once it has moved a few
    /// pixels: a click on a clip never moves it).
    took_x: f32,
    from: Vec<(Clip, [f32; 2])>,
    /// Frames moved, as the mouse says (`raw`) and after snapping.
    raw: f32,
    delta: f32,
    moved: bool,
}

/// What a press on the stage holds.
#[derive(Clone, Debug)]
pub enum StageDrag {
    Orbit([f32; 2]),
    /// A placed clip moved in the plane facing the camera (from where it
    /// was taken).
    Move {
        clip: Clip,
        start: Vec3,
        from: [f32; 2],
        moved: bool,
    },
    /// A hitbox's handle: 0 its width, 1 its height.
    Resize {
        clip: Clip,
        axis: u8,
        moved: bool,
    },
}

#[derive(Clone, Debug)]
pub enum Drag {
    Scrub,
    /// A box drawn on the rows from where the press was: what it touches
    /// is chosen (added to the choice with Ctrl or Shift).
    Marquee {
        from: [f32; 2],
        add: bool,
    },
    Clips(ClipDrag),
    Stage(StageDrag),
}

/// A preset taken from the palette: live once it has moved a little.
#[derive(Clone, Debug)]
pub struct Carry {
    pub tab: u8,
    pub item: usize,
    pub from: [f32; 2],
    pub live: bool,
}

/// The builder's state in the Studio.
pub struct State {
    pub file: Option<PathBuf>,
    pub sel: Vec<Clip>,
    pub tab: u8,
    pub palette_scroll: f32,
    pub nodes: bool,
    pub node_scroll: f32,
    /// The timeline's first frame shown and how many (none: all of it).
    pub view: Option<[f32; 2]>,
    pub drag: Option<Drag>,
    pub carry: Option<Carry>,
    pub clipboard: Vec<(Track, Value)>,
    pub loop_on: bool,
    pub rate: f32,
    /// The frame a drag last snapped to, and when (a small tick shows).
    pub snapped: Option<(f32, f32)>,
    /// Clips settling after a drop: frames they are still off by and when.
    pub settle: Vec<(Clip, f32, f32)>,
    /// The playhead last frame (sounds are played as it passes them).
    last_tick: f32,
    pub ins_scroll: usize,
    /// A placed clip being dragged or resized on the stage: shown in place
    /// of the recipe's until it is let go.
    pub live: Option<(Clip, Value)>,
    /// Where each flying hit started (its anchor as the playhead last
    /// reached its first frame), by its place in the hits.
    pub shot_start: Vec<(usize, Vec3)>,
    /// The settings panel: how far it is slid in (0 away, 1 in), and
    /// whether the ability's own settings were asked for.
    pub panel: f32,
    pub details: bool,
    /// The library's search words.
    pub search: String,
    /// How far the timeline's rows are scrolled.
    pub row_scroll: f32,
    /// An arrow key is held: when it next repeats.
    pub key_repeat: Option<f32>,
    /// W A S D are moving the room's camera.
    pub flying: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            file: None,
            sel: Vec::new(),
            tab: 0,
            palette_scroll: 0.,
            nodes: false,
            node_scroll: 0.,
            view: None,
            drag: None,
            carry: None,
            clipboard: Vec::new(),
            loop_on: true,
            rate: 1.,
            snapped: None,
            settle: Vec::new(),
            last_tick: 0.,
            ins_scroll: 0,
            live: None,
            shot_start: Vec::new(),
            panel: 0.,
            details: false,
            search: String::new(),
            row_scroll: 0.,
            key_repeat: None,
            flying: false,
        }
    }
}

impl State {
    /// Something of the builder is moving (a drag, a carry, a settle).
    pub fn busy(&self, now: f32) -> bool {
        self.drag.is_some()
            || self.carry.is_some()
            || self.settle.iter().any(|s| now - s.2 < SETTLE)
            || self.snapped.is_some_and(|s| now - s.1 < 0.2)
            || self.panel != self.panel_to()
            || self.key_repeat.is_some()
            || self.flying
    }

    /// Where the settings panel is going: in for a chosen clip or the
    /// ability's own settings, else away.
    pub fn panel_to(&self) -> f32 {
        if self.sel.is_empty() && !self.details {
            0.
        } else {
            1.
        }
    }
}

/// How long a dropped clip takes to settle.
const SETTLE: f32 = 0.16;

/// The builder is open: an ability's or a spell's Move step.
pub fn active(k: &Kit) -> bool {
    k.flow.as_ref().is_some_and(|f| {
        f.step() == Step::Move && matches!(f.make, Make::Ability | Make::Magic) && !k.store.classic
    }) && k.place == super::Place::Studio
        && k.tool == super::Tool::Project
}

fn open(k: &Kit) -> Option<(PathBuf, Make)> {
    let f = k.flow.as_ref()?;
    Some((f.file.clone(), f.make))
}

// ---------------------------------------------------------------------------
// The recipe as clips.

/// A clip as shown: its frames and its words.
#[derive(Clone, Debug)]
pub struct Shown {
    pub clip: Clip,
    pub frames: [f32; 2],
    pub name: String,
    pub detail: String,
}

fn frames_of(item: &Value) -> Option<[f32; 2]> {
    let f = item.get("frames")?;
    Some([f.get(0)?.as_f64()? as f32, f.get(1)?.as_f64()? as f32])
}

fn three(item: Option<&Value>) -> Vec3 {
    let at = |i: usize| {
        item.and_then(|v| v.get(i))
            .and_then(Value::as_f64)
            .unwrap_or(0.) as f32
    };
    Vec3::new(at(0), at(1), at(2))
}

fn stem(path: &str) -> String {
    path.rsplit('/')
        .next()
        .unwrap_or(path)
        .split('.')
        .next()
        .unwrap_or(path)
        .to_owned()
}

/// The animation's length in frames (its clip on the Animation track).
/// The animation of another body a recipe names (`"animation": { "set",
/// "number" }`): the set's entry in the game's lists, and the number.
pub fn borrowed_of<'a>(k: &'a Kit, v: &Value) -> Option<(&'a super::Borrowed, u16)> {
    let from = v.get("animation").filter(|a| a.is_object())?;
    let set = from.get("set").and_then(Value::as_str)?;
    let number = from.get("number").and_then(Value::as_u64)? as u16;
    let b = k.game.borrowed.iter().find(|b| b.set == set)?;
    Some((b, number))
}

fn animation_length(k: &Kit, v: &Value, make: Make) -> f32 {
    let from_game = match make {
        Make::Ability => pages::animation_of(v.get("animation"), &k.game)
            .map(|a| a.frames as f32)
            .or_else(|| {
                let (b, number) = borrowed_of(k, v)?;
                let frames = b.motions.iter().find(|m| m.0 == number)?.1;
                Some(frames as f32)
            }),
        _ => None,
    };
    let speed = match make {
        Make::Ability => v.get("speed").and_then(Value::as_f64).unwrap_or(1.) as f32,
        _ => 1.,
    };
    let own = if k.preview.ticks > 0. {
        Some(k.preview.ticks)
    } else {
        from_game.map(|f| f / speed.max(0.25))
    };
    own.unwrap_or(48.).max(1.)
}

fn anchor_word(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(n)) => format!("bone {n}"),
        Some(Value::String(s)) => match s.as_str() {
            "hand" => "Keyblade hand".into(),
            "tip" => "blade tip".into(),
            "caster" => "caster".into(),
            other if other.starts_with("hit ") => format!("rides {other}"),
            other => other.to_owned(),
        },
        _ => "caster".into(),
    }
}

/// Every clip of the recipe, track by track.
/// The move has its own mix of animations.
pub fn has_mix(v: &Value) -> bool {
    v.get("animations")
        .and_then(Value::as_array)
        .is_some_and(|l| !l.is_empty())
}

/// An animation's name: one of Sora's (by its number) or of another body's
/// set (`{ "set", "number" }`).
fn animation_word(k: &Kit, a: Option<&Value>) -> String {
    match a {
        Some(Value::Object(from)) => {
            let set = from.get("set").and_then(Value::as_str).unwrap_or("");
            let number = from.get("number").and_then(Value::as_u64).unwrap_or(0);
            match k.game.borrowed.iter().find(|b| b.set == set) {
                Some(b) => format!("{} {number}", b.owner),
                None => format!("{} {number}", stem(set)),
            }
        }
        Some(v) => match v.as_u64() {
            Some(n) => animation_name(n as u16, &k.game).0,
            None => pages::shown(Some(v)),
        },
        None => "Animation".into(),
    }
}

/// An animation's own length in sixtieths of a second, as the game has it.
fn natural_length(k: &Kit, a: Option<&Value>) -> Option<f32> {
    match a? {
        Value::Object(from) => {
            let set = from.get("set").and_then(Value::as_str)?;
            let number = from.get("number").and_then(Value::as_u64)? as u16;
            let b = k.game.borrowed.iter().find(|b| b.set == set)?;
            Some(b.motions.iter().find(|m| m.0 == number)?.1 as f32)
        }
        other => pages::animation_of(Some(other), &k.game).map(|a| a.frames as f32),
    }
}

/// The move's one animation made the first clip of its own mix (its cut,
/// speed and place then change as any clip's). False where it cannot be:
/// a spell, or an imported animation.
fn to_mix(k: &mut Kit) -> bool {
    let Some((file, make)) = open(k) else {
        return false;
    };
    if make != Make::Ability {
        return false;
    }
    let v = pages::load(&file);
    if has_mix(&v) {
        return true;
    }
    if v.get("imported_animation").is_some_and(Value::is_object) {
        super::actions::toast(
            k,
            "Your own imported animation cannot be cut or mixed yet.",
            None,
        );
        return false;
    }
    let animation = match borrowed_of(k, &v) {
        Some((b, number)) => json!({ "set": b.set, "number": number }),
        None => match pages::animation_of(v.get("animation"), &k.game) {
            Some(a) => json!(a.number),
            None => return false,
        },
    };
    let speed = v
        .get("speed")
        .and_then(Value::as_f64)
        .unwrap_or(1.)
        .clamp(0.1, 4.);
    let length = natural_length(k, Some(&animation)).unwrap_or(48.) / speed as f32;
    let mut first = json!({ "animation": animation, "frames": [0, length.round().max(2.) as i64] });
    if (speed - 1.).abs() > 0.005 {
        first["speed"] = json!(speed);
    }
    change(k, |v| {
        if let Some(map) = v.as_object_mut() {
            map.remove("speed");
            map.insert("animations".into(), json!([first]));
        }
    });
    true
}

pub fn clips(k: &Kit, v: &Value, make: Make) -> Vec<Shown> {
    let mut out = vec![Shown {
        clip: Clip {
            track: Track::Animation,
            index: 0,
        },
        frames: [0., animation_length(k, v, make)],
        name: match make {
            // (`"imported_animation": null` is the game's animation.)
            Make::Ability => match v.get("imported_animation").filter(|b| b.is_object()) {
                Some(_) => "Your own animation".into(),
                None => match borrowed_of(k, v) {
                    Some((b, number)) => format!("{} {number}", b.owner),
                    None => pages::shown(v.get("animation")),
                },
            },
            _ => {
                let from = v.get("moves_like").filter(|m| m.is_object()).unwrap_or(v);
                format!(
                    "Cast like {}",
                    from.get("like").and_then(Value::as_str).unwrap_or("fire")
                )
            }
        },
        detail: String::new(),
    }];
    if has_mix(v) {
        out.clear();
    }
    for track in TRACKS.into_iter().skip(1).chain([Track::GameMove]) {
        let Some(list) = track.list() else { continue };
        let Some(items) = v.get(list).and_then(Value::as_array) else {
            continue;
        };
        for (index, item) in items.iter().enumerate() {
            let frames = frames_of(item)
                .or_else(|| {
                    let f = item.get("frame")?.as_f64()? as f32;
                    Some([f, f + 40.])
                })
                .unwrap_or([0., 10.]);
            let (name, detail) = match track {
                Track::Mix => {
                    let fade = |key: &str| item.get(key).and_then(Value::as_f64).unwrap_or(0.);
                    let mut detail = Vec::new();
                    if fade("fade_in") > 0. {
                        detail.push(format!("fade in {}", fade("fade_in")));
                    }
                    if fade("fade_out") > 0. {
                        detail.push(format!("fade out {}", fade("fade_out")));
                    }
                    if let Some(speed) = item.get("speed").and_then(Value::as_f64) {
                        detail.push(format!("{speed}x"));
                    }
                    (animation_word(k, item.get("animation")), detail.join(" · "))
                }
                Track::Hitbox => {
                    let shape = item.get("shape").filter(|s| s.is_object());
                    let power = item
                        .get("power")
                        .and_then(Value::as_u64)
                        .map_or_else(|| "copied power".to_owned(), |p| format!("power {p}"));
                    match shape {
                        Some(s) => {
                            let r = s.get("radius").and_then(Value::as_f64).unwrap_or(40.);
                            let h = s.get("height").and_then(Value::as_f64).unwrap_or(r);
                            (
                                format!(
                                    "Hit {} · {}",
                                    index + 1,
                                    if travel_of(item).is_some() {
                                        "projectile"
                                    } else if (r - h).abs() < 0.5 {
                                        "sphere"
                                    } else {
                                        "oval"
                                    }
                                ),
                                format!("{power} · {}", anchor_word(s.get("at"))),
                            )
                        }
                        None => (format!("Hit {} · Keyblade", index + 1), power),
                    }
                }
                Track::Effect => (
                    effect_name(k, item.get("file").and_then(Value::as_str).unwrap_or("")),
                    anchor_word(item.get("at")),
                ),
                Track::Sound => {
                    let number = item.get("bank").and_then(Value::as_u64).unwrap_or(0);
                    let name = banks()
                        .iter()
                        .find(|b| u64::from(b.number) == number)
                        .map_or_else(|| format!("Bank {number}"), bank_name);
                    (
                        format!(
                            "{name} #{}",
                            item.get("sound").and_then(Value::as_u64).unwrap_or(0)
                        ),
                        format!("bank {number}"),
                    )
                }
                Track::Movement => {
                    let p = three(item.get("push"));
                    let words = if p.y.abs() > p.z.abs().max(p.x.abs()) {
                        if p.y > 0. { "Hop up" } else { "Drop down" }
                    } else if p.z.abs() >= p.x.abs() {
                        if p.z >= 0. {
                            "Push forward"
                        } else {
                            "Step back"
                        }
                    } else {
                        "Push sideways"
                    };
                    (words.into(), format!("{:.0} units", p.length()))
                }
                Track::Rule => (
                    match item.get("kind").and_then(Value::as_str) {
                        Some("invincible") => "I-frames",
                        Some("next_press") => "Combo window",
                        Some("can_act") => "Cancel window",
                        _ => "Rule",
                    }
                    .into(),
                    String::new(),
                ),
                Track::Camera => (
                    if item.get("kind").and_then(Value::as_str) == Some("shake") {
                        "Camera shake".into()
                    } else {
                        "Look at target".into()
                    },
                    item.get("strength")
                        .and_then(Value::as_f64)
                        .map_or_else(String::new, |s| format!("strength {s:.0}")),
                ),
                Track::GameMove => (
                    format!(
                        "{} tier {}",
                        item.get("like").and_then(Value::as_str).unwrap_or("fire"),
                        item.get("tier").and_then(Value::as_u64).unwrap_or(1)
                    ),
                    "its program".into(),
                ),
                Track::Animation => (String::new(), String::new()),
            };
            // (A name of its own, given in its settings.)
            let name = item
                .get("label")
                .and_then(Value::as_str)
                .filter(|l| !l.trim().is_empty())
                .map_or(name, str::to_owned);
            out.push(Shown {
                clip: Clip { track, index },
                frames,
                name,
                detail,
            });
        }
    }
    out
}

/// A clip's entry in the recipe (none: the animation).
fn clip_item(v: &Value, c: Clip) -> Option<&Value> {
    v.get(c.track.list()?)?.get(c.index)
}

/// The clip is switched off: it stays on the timeline and does nothing.
fn is_off(v: &Value, c: Clip) -> bool {
    clip_item(v, c)
        .and_then(|i| i.get("off"))
        .and_then(Value::as_bool)
        == Some(true)
}

/// The colour tags a clip can take in place of its kind's colour.
pub const TAGS: [(&str, u32); 8] = [
    ("yellow", 0xf5e88a),
    ("pink", 0xee9cf0),
    ("rose", 0xf7a8b8),
    ("green", 0x8be8b5),
    ("blue", 0x9fdcf7),
    ("amber", 0xf7c97a),
    ("cyan", 0x7de3e3),
    ("violet", 0xc9b8ff),
];

/// The clip's colour: its tag, else its kind's.
fn colour_of(v: &Value, c: Clip) -> u32 {
    clip_item(v, c)
        .and_then(|i| i.get("colour"))
        .and_then(Value::as_str)
        .and_then(|name| TAGS.iter().find(|t| t.0 == name))
        .map_or(c.track.colour(), |t| t.1)
}

/// Whether a kind of clip can be switched off (a hit cannot yet: other
/// clips name hits by their place).
fn can_mute(track: Track) -> bool {
    matches!(
        track,
        Track::Mix | Track::Effect | Track::Sound | Track::Movement | Track::Rule | Track::Camera
    )
}

/// An effect file's name: its spell's when it is one, else the file's.
fn effect_name(k: &Kit, file: &str) -> String {
    match file.to_ascii_lowercase().as_str() {
        "obj/p_ex100.a.us" => return "Sora's own effects".into(),
        "obj/w_ex010.a.us" => return "Kingdom Key's effects".into(),
        _ => {}
    }
    let short = file.rsplit('/').next().unwrap_or(file);
    let t = &k.game.tables;
    t.spell_files
        .iter()
        .find(|(_, _, f)| f.eq_ignore_ascii_case(short) || f.eq_ignore_ascii_case(file))
        .and_then(|(ty, tier, _)| {
            let like = creator::recipe::BEHAVIOURS
                .iter()
                .find(|b| b.magic_type == *ty)?
                .name;
            k.game
                .spells
                .iter()
                .find(|s| s.like.eq_ignore_ascii_case(like) && s.tier == *tier)
                .map(|s| format!("{} effect", s.name))
        })
        .unwrap_or_else(|| stem(file))
}

// ---------------------------------------------------------------------------
// The palette's presets.

/// A preset: the track it makes a clip on, its words, the recipe entry it
/// makes (without frames) and how long the clip is.
#[derive(Clone, Debug)]
pub struct Item {
    pub track: Track,
    pub name: String,
    pub detail: String,
    pub value: Value,
    pub length: f32,
    /// It is placed where it is dropped on the stage.
    pub placed: bool,
}

pub const TABS: [&str; 5] = ["Animations", "Sounds", "VFX", "Nodes", "Presets"];

/// A sound bank of the install: its file, the number its ids carry and how
/// many sounds it holds.
#[derive(Clone, Debug)]
pub struct Bank {
    pub file: String,
    pub number: u16,
    pub sounds: usize,
}

/// The install's sound banks, read once in the background.
static BANKS: Mutex<Option<Vec<Bank>>> = Mutex::new(None);
static BANKS_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn banks() -> Vec<Bank> {
    BANKS
        .lock()
        .ok()
        .and_then(|b| b.clone())
        .unwrap_or_default()
}

/// A bank's bytes: a file of the install, or (`archive#name`) a bank kept
/// inside an object's archive as a remaster replacement (the Keyblade's
/// swings, `obj/W_EX010.a.us#se/obj/se500`).
pub fn read_bank(game: &creator::game::Game, file: &str) -> Option<Vec<u8>> {
    match file.split_once('#') {
        None => game.read(file).ok(),
        Some((archive, name)) => game
            .with_library(|lib| {
                lib.read_replacements(archive)
                    .ok()?
                    .into_iter()
                    .find_map(|r| {
                        let n = &r.metadata.name_bytes;
                        let end = n.iter().position(|&b| b == 0).unwrap_or(n.len());
                        (&n[..end] == name.as_bytes()).then_some(r.bytes)
                    })
            })
            .flatten(),
    }
}

/// The Keyblade's own bank (500), as the test room loads it.
pub const KEYBLADE_BANK: &str = "obj/W_EX010.a.us#se/obj/se500";

fn ask_banks(files: Vec<String>) {
    if BANKS_ASKED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let Ok(game) = creator::game::Game::find() else {
            return;
        };
        let mut out = Vec::new();
        let extra = [KEYBLADE_BANK.to_owned()];
        for file in extra.iter().chain(&files) {
            let Some(bytes) = read_bank(&game, file) else {
                continue;
            };
            if let Ok(bank) = data::scd::read(&bytes) {
                out.push(Bank {
                    file: file.clone(),
                    number: bank.number,
                    sounds: bank.sound_count(),
                });
            }
        }
        if let Ok(mut b) = BANKS.lock() {
            *b = Some(out);
        }
    });
}

/// The banks the rewrite's test room has loaded: the menu sounds, the
/// Keyblade's, the Shadow's and the resident second bank.
fn resident(number: u16) -> bool {
    matches!(number, 500 | 201 | 999) || banks().first().is_some_and(|_| number == menu_bank())
}

fn menu_bank() -> u16 {
    banks()
        .iter()
        .find(|b| b.file == "se/se000.win32.scd")
        .map_or(u16::MAX, |b| b.number)
}

fn bank_name(b: &Bank) -> String {
    match b.number {
        500 => "Keyblade swings and hits".into(),
        201 => "Shadow".into(),
        999 => "Common battle sounds".into(),
        _ if b.file == "se/se000.win32.scd" => "Menu sounds".into(),
        _ => format!("Bank {}", stem(&b.file).trim_start_matches("se")),
    }
}

/// Sora's animations by what they are: a name and a group for each number.
/// An attack's animation takes its attack's name and kind; the rest come
/// from the motion numbers the rewrite's own code names, then from the
/// band of numbers they sit in.
pub fn animation_name(number: u16, game: &super::GameData) -> (String, &'static str) {
    let words = |name: &str| {
        let mut out = String::new();
        for (i, part) in name.split('-').enumerate() {
            if i > 0 {
                out.push(' ');
            }
            let mut letters = part.chars();
            match letters.next() {
                Some(first) if i == 0 => {
                    out.extend(first.to_uppercase());
                    out.push_str(letters.as_str());
                }
                Some(first) => {
                    out.push(first);
                    out.push_str(letters.as_str());
                }
                None => {}
            }
        }
        out
    };
    if let Some(a) = game.attacks.iter().find(|a| a.animation == number) {
        let group = if a.finisher {
            "Finishers"
        } else if a.air {
            "Air attacks"
        } else {
            "Attacks"
        };
        return (words(&a.name), group);
    }
    // A spell's cast: on the ground, as a combo's finisher, in the air.
    for (ty, tier, casts) in &game.tables.spell_casts {
        let Some(place) = casts.iter().position(|m| *m >= 0 && *m as u16 == number) else {
            continue;
        };
        let spell = creator::recipe::BEHAVIOURS
            .iter()
            .find(|b| b.magic_type == *ty)
            .and_then(|b| {
                game.spells
                    .iter()
                    .find(|s| s.like.eq_ignore_ascii_case(b.name) && s.tier == *tier)
            })
            .map(|s| s.name.clone());
        if let Some(spell) = spell {
            let how = ["cast", "finisher cast", "air cast"][place];
            return (format!("{spell} {how}"), "Magic casts");
        }
    }
    let named = match number {
        0 => Some(("Idle", "Movement")),
        1 => Some(("Walk", "Movement")),
        2 => Some(("Run", "Movement")),
        3 => Some(("Jump", "Movement")),
        4 => Some(("Fall", "Movement")),
        5 => Some(("Land", "Movement")),
        6 => Some(("Draw the Keyblade", "Movement")),
        // (These by how they look in the preview: the game has no names.)
        7 => Some(("Idle stretch", "Movement")),
        8 => Some(("Leap up", "Movement")),
        9 => Some(("Raise an arm", "Movement")),
        10 => Some(("Flinch 1", "Reactions")),
        11 => Some(("Flinch 2", "Reactions")),
        12 => Some(("Flinch 3", "Reactions")),
        13 => Some(("Flinch 4", "Reactions")),
        14 => Some(("Knocked down", "Reactions")),
        15 => Some(("Blown away", "Reactions")),
        16 => Some(("Blown back", "Reactions")),
        17 => Some(("Get up", "Reactions")),
        18 => Some(("Air flinch", "Reactions")),
        19 => Some(("Recover", "Reactions")),
        40 => Some(("Air flip", "Reactions")),
        52 => Some(("Stand still", "Movement")),
        137 => Some(("Arms out", "Abilities")),
        138 => Some(("Stand ready", "Abilities")),
        20 => Some(("Aerial Recovery", "Reactions")),
        41 => Some(("Bounce back", "Reactions")),
        42 => Some(("Guard recoil", "Reactions")),
        43 => Some(("Bounce back in the air", "Reactions")),
        54 => Some(("Defeated", "Reactions")),
        55 => Some(("Revive", "Reactions")),
        130 => Some(("Auto change", "Abilities")),
        131 => Some(("Hyper Healing", "Abilities")),
        201 => Some(("High Jump", "Movement")),
        202 => Some(("Aerial Dodge", "Movement")),
        203 => Some(("Quick Run", "Movement")),
        204 => Some(("Quick Run end", "Movement")),
        205 => Some(("Glide", "Movement")),
        206 => Some(("Glide right", "Movement")),
        207 => Some(("Glide left", "Movement")),
        208 => Some(("Glide stand", "Movement")),
        209 => Some(("Dodge Roll", "Movement")),
        _ => None,
    };
    if let Some((name, group)) = named {
        return (name.to_owned(), group);
    }
    let group = match number {
        0..=9 => "Movement",
        10..=55 => "Reactions",
        56..=99 => "Magic casts",
        100..=149 => "Abilities",
        150..=199 => "Attacks",
        200..=255 => "Movement",
        _ => "Other",
    };
    let name = if group == "Magic casts" {
        format!("Cast {number}")
    } else {
        format!("Animation {number}")
    };
    (name, group)
}

/// The groups of the library's tabs, in the order they are listed.
const GROUPS: &[&str] = &[
    "Attacks",
    "Finishers",
    "Air attacks",
    "Magic casts",
    "Movement",
    "Reactions",
    "Abilities",
    "Valor Form",
    "Wisdom Form",
    "Master Form",
    "Final Form",
    "Antiform",
    "Limit Form",
    "Swing and hit",
    "Battle",
    "Enemies",
    "UI",
    "Sora",
    "Keyblade",
    "Fire",
    "Ice",
    "Thunder",
    "Wind",
    "Light",
    "Dark",
    "Magic",
    "Sparks",
    "Smoke",
    "Trails",
    "Shapes",
    "Unseen",
    "Other effects",
    "Hitboxes",
    "Projectiles",
    "Move and dash",
    "States",
    "Camera",
    "Ready-made moves",
    "Ready-made air moves",
    "Ready-made pieces",
];

/// The group a library entry is listed under.
pub fn group(tab: u8, item: &Item) -> String {
    let file = item.value.get("file").and_then(Value::as_str).unwrap_or("");
    match (tab, item.track) {
        (1, _) => match item.value.get("bank").and_then(Value::as_u64) {
            Some(500) => "Swing and hit".into(),
            Some(999) => "Battle".into(),
            Some(n) if (200..500).contains(&n) => "Enemies".into(),
            _ if file.starts_with("se/se0") => "UI".into(),
            _ => "Other sounds".into(),
        },
        (2, _) => {
            let stem = stem(file).to_lowercase();
            if file.starts_with("obj/P_EX100") {
                "Sora".into()
            } else if file.starts_with("obj/W_") {
                "Keyblade".into()
            } else if stem.starts_with("fire") {
                "Fire".into()
            } else if stem.starts_with("blizzard") {
                "Ice".into()
            } else if stem.starts_with("thunder") {
                "Thunder".into()
            } else if stem.starts_with("cure") || stem.starts_with("reflect") {
                "Light".into()
            } else {
                "Magic effects".into()
            }
        }
        (_, Track::Hitbox) => {
            if item
                .value
                .get("shape")
                .and_then(|s| s.get("travel"))
                .is_some()
            {
                "Projectiles".into()
            } else {
                "Hitboxes".into()
            }
        }
        (_, Track::Movement) => "Move and dash".into(),
        (_, Track::Rule) => "States".into(),
        (_, Track::Camera) => "Camera".into(),
        _ => "Game moves".into(),
    }
}

/// A library tab as it is listed: its entries and the group each is under.
pub struct Lib {
    pub items: Vec<Item>,
    pub groups: Vec<String>,
}

impl Lib {
    pub fn get(&self, i: usize) -> Option<&Item> {
        self.items.get(i)
    }
}

/// What a listed tab was made from: the tab, the search, the kind of move,
/// and how much of the game's lists was in.
type LibKey = (u8, String, u8, usize, usize, usize);

/// The tab listed last (it is asked for several times a frame).
static LIB: Mutex<Option<(LibKey, std::sync::Arc<Lib>)>> = Mutex::new(None);

/// The effect files of the game: every object's own set and the spells'.
pub fn effect_files(k: &Kit) -> Vec<String> {
    let t = &k.game.tables;
    // The spells', Sora's and the Keyblade's first: each look lists them
    // ahead of the rest.
    let mut out: Vec<String> = Vec::new();
    for e in &t.effects {
        let file = if e.contains('/') {
            e.clone()
        } else {
            format!("magic/{e}")
        };
        if !out.contains(&file) {
            out.push(file);
        }
    }
    let objects = ["P_EX100", "W_EX010"]
        .into_iter()
        .chain(t.objects.iter().map(|o| o.2.as_str()));
    for model in objects {
        let file = format!("obj/{model}.a.us");
        if !model.is_empty() && !out.contains(&file) {
            out.push(file);
        }
    }
    out
}

/// Whose an effect file is, in words: its spell's, its object's name in
/// the game's own tables, else its file's.
fn effect_owner(k: &Kit, file: &str) -> String {
    let model = file
        .strip_prefix("obj/")
        .and_then(|f| f.strip_suffix(".a.us"));
    match model {
        Some("P_EX100") => "Sora".into(),
        Some(model) => k
            .game
            .tables
            .model_names
            .iter()
            .find(|(m, _)| m.eq_ignore_ascii_case(model))
            .map_or_else(|| model.to_owned(), |(_, name)| name.clone()),
        None => effect_name(k, file).trim_end_matches(" effect").to_owned(),
    }
}

/// A library tab's entries: grouped (the groups in their order), and only
/// those the search words are in.
pub fn items(k: &Kit, tab: u8) -> std::sync::Arc<Lib> {
    let make = match open(k).map(|o| o.1) {
        Some(Make::Ability) => 1,
        Some(_) => 2,
        None => 0,
    };
    let fx = super::fx_index::list();
    let key: LibKey = (
        tab,
        k.builder.search.trim().to_lowercase(),
        make,
        banks().len(),
        fx.len(),
        k.game.animations.len()
            + k.game.attacks.len()
            + k.game.spells.len()
            + k.game.borrowed.len(),
    );
    if let Ok(kept) = LIB.lock()
        && let Some((have, lib)) = kept.as_ref()
        && *have == key
    {
        return lib.clone();
    }
    let mut out: Vec<(Item, String)> = match tab {
        0 => {
            let mut out = Vec::new();
            if make == 1 {
                for a in &k.game.animations {
                    let (name, group) = animation_name(a.number, &k.game);
                    out.push((
                        Item {
                            track: Track::Animation,
                            name,
                            detail: format!("animation {}", a.number),
                            value: json!({ "animation": a.number }),
                            length: a.frames as f32,
                            placed: false,
                        },
                        group.to_owned(),
                    ));
                }
                // Sora's other bodies: the same skeleton, so their
                // animations play on him as they are.
                for b in &k.game.borrowed {
                    for (number, frames) in &b.motions {
                        out.push((
                            Item {
                                track: Track::Animation,
                                name: format!("{} {number}", b.owner),
                                detail: format!("animation {number}"),
                                value: json!({ "animation": { "set": b.set, "number": number } }),
                                length: *frames as f32,
                                placed: false,
                            },
                            b.owner.to_owned(),
                        ));
                    }
                }
            }
            out
        }
        // Every effect of the game by its look, once they are sorted (the
        // spells' and Sora's own files until then).
        2 if !fx.is_empty() => {
            let mut owners: std::collections::HashMap<&str, String> =
                std::collections::HashMap::new();
            fx.iter()
                .map(|e| {
                    let owner = owners
                        .entry(e.file.as_str())
                        .or_insert_with(|| effect_owner(k, &e.file));
                    let look = super::fx_index::LOOKS
                        .get(usize::from(e.look))
                        .copied()
                        .unwrap_or("Other effects");
                    (
                        Item {
                            track: Track::Effect,
                            name: format!("{owner} {}", e.part + 1),
                            detail: format!("{} · part {}", stem(&e.file), e.part),
                            value: json!({ "file": e.file, "element": e.part, "at": "hand" }),
                            length: 50.,
                            placed: true,
                        },
                        look.to_owned(),
                    )
                })
                .collect()
        }
        // Ready-made moves (laid over the open move) and pieces (a few
        // clips added together at the playhead).
        4 => {
            let mut out = Vec::new();
            if make == 1 {
                for (i, m) in super::presets::moves().into_iter().enumerate() {
                    out.push((
                        Item {
                            track: Track::Animation,
                            name: m.name.to_owned(),
                            detail: m.line.to_owned(),
                            value: json!({ "preset_move": i }),
                            length: 48.,
                            placed: false,
                        },
                        if m.air {
                            "Ready-made air moves"
                        } else {
                            "Ready-made moves"
                        }
                        .to_owned(),
                    ));
                }
            }
            for (i, p) in super::presets::pieces().into_iter().enumerate() {
                out.push((
                    Item {
                        track: p.track,
                        name: p.name.to_owned(),
                        detail: p.line.to_owned(),
                        value: json!({ "preset_piece": i }),
                        length: 40.,
                        placed: false,
                    },
                    "Ready-made pieces".to_owned(),
                ));
            }
            out
        }
        _ => {
            let list = match tab {
                1 => parts(k, 1),
                2 => parts(k, 0),
                _ => {
                    let mut out = parts(k, 2);
                    out.extend(parts(k, 3));
                    out
                }
            };
            list.into_iter()
                .map(|i| {
                    let g = group(tab, &i);
                    (i, g)
                })
                .collect()
        }
    };
    if !key.1.is_empty() {
        out.retain(|(i, g)| {
            i.name.to_lowercase().contains(&key.1)
                || i.detail.to_lowercase().contains(&key.1)
                || g.to_lowercase().contains(&key.1)
        });
    }
    out.sort_by_key(|(_, g)| {
        GROUPS
            .iter()
            .position(|x| *x == g.as_str())
            .unwrap_or(GROUPS.len())
    });
    let (items, groups) = out.into_iter().unzip();
    let lib = std::sync::Arc::new(Lib { items, groups });
    if let Ok(mut kept) = LIB.lock() {
        *kept = Some((key, lib.clone()));
    }
    lib
}

/// The entries of one kind: 0 effects, 1 sounds, 2 hits, 3 the rest of the
/// nodes.
fn parts(k: &Kit, kind: u8) -> Vec<Item> {
    let mut out = Vec::new();
    match kind {
        0 => {
            for (file, detail) in [
                ("obj/P_EX100.a.us", "Sora's own set: pick a part"),
                ("obj/W_EX010.a.us", "The Keyblade's set: pick a part"),
            ] {
                out.push(Item {
                    track: Track::Effect,
                    name: effect_name(k, file),
                    detail: detail.into(),
                    value: json!({ "file": file, "element": 0, "at": "hand" }),
                    length: 40.,
                    placed: true,
                });
            }
            for e in &k.game.tables.effects {
                let path = if e.contains('/') {
                    e.clone()
                } else {
                    format!("magic/{e}")
                };
                out.push(Item {
                    track: Track::Effect,
                    name: effect_name(k, &path),
                    detail: stem(&path),
                    value: json!({ "file": path, "at": "hand" }),
                    length: 50.,
                    placed: true,
                });
            }
        }
        1 => {
            let mut listed: Vec<u16> = Vec::new();
            for b in banks() {
                // (A bank kept in two places is one entry.)
                if listed.contains(&b.number) {
                    continue;
                }
                listed.push(b.number);
                out.push(Item {
                    track: Track::Sound,
                    name: bank_name(&b),
                    detail: format!(
                        "bank {} · {} sounds{}",
                        b.number,
                        b.sounds,
                        if resident(b.number) {
                            " · in the test room"
                        } else {
                            ""
                        }
                    ),
                    value: json!({ "file": b.file, "bank": b.number, "sound": 0 }),
                    length: 40.,
                    placed: false,
                });
            }
        }
        2 => {
            let hit = |name: &str, detail: &str, shape: Value| Item {
                track: Track::Hitbox,
                name: name.into(),
                detail: detail.into(),
                value: json!({ "like": "ground-5", "power": 120, "shape": shape }),
                length: 8.,
                placed: true,
            };
            out.push(Item {
                track: Track::Hitbox,
                name: "Keyblade swing".into(),
                detail: "The blade's own reach".into(),
                value: json!({ "like": "ground-5", "power": 120 }),
                length: 8.,
                placed: false,
            });
            out.push(hit(
                "Sphere at the tip",
                "Follows the blade's tip",
                json!({ "at": "tip", "offset": [0, 0, 0], "radius": 50, "height": 50 }),
            ));
            out.push(hit(
                "Sphere in front",
                "A punch's reach",
                json!({ "at": "caster", "offset": [0, 80, 90], "radius": 60, "height": 60 }),
            ));
            out.push(hit(
                "Ring around",
                "A spin that hits all round",
                json!({ "at": "caster", "offset": [0, 60, 0], "radius": 180, "height": 70 }),
            ));
            out.push(hit(
                "Tall pillar",
                "A rising strike",
                json!({ "at": "caster", "offset": [0, 120, 60], "radius": 60, "height": 150 }),
            ));
            let shot = |name: &str, detail: &str, travel: Value, length: f32| Item {
                track: Track::Hitbox,
                name: name.into(),
                detail: detail.into(),
                value: json!({ "like": "ground-5", "power": 120, "shape": {
                    "at": "hand", "offset": [0, 0, 0], "radius": 40, "height": 40, "travel": travel } }),
                length,
                placed: true,
            };
            out.push(shot(
                "Projectile",
                "Flies straight ahead from the hand",
                json!({ "speed": 14, "direction": [0, 0, 1], "homing": 0 }),
                40.,
            ));
            out.push(shot(
                "Homing shot",
                "Turns toward the locked target",
                json!({ "speed": 9, "direction": [0, 0.3, 1], "homing": 0.08 }),
                60.,
            ));
        }
        _ => {
            let push = |name: &str, detail: &str, by: [f32; 3], length: f32| Item {
                track: Track::Movement,
                name: name.into(),
                detail: detail.into(),
                value: json!({ "push": by }),
                length,
                placed: false,
            };
            out.push(push("Dash forward", "200 units ahead", [0., 0., 200.], 12.));
            out.push(push("Hop up", "120 units up", [0., 120., 0.], 10.));
            out.push(push("Step back", "120 units back", [0., 0., -120.], 10.));
            let rule = |name: &str, detail: &str, kind: &str, length: f32| Item {
                track: Track::Rule,
                name: name.into(),
                detail: detail.into(),
                value: json!({ "kind": kind }),
                length,
                placed: false,
            };
            out.push(rule("I-frames", "Can't be hurt", "invincible", 20.));
            out.push(rule(
                "Combo window",
                "When the next attack can start",
                "next_press",
                12.,
            ));
            out.push(rule(
                "Cancel window",
                "When a dodge, guard or jump can interrupt",
                "can_act",
                10.,
            ));
            for (name, detail, kind, length) in [
                (
                    "Look at target",
                    "The camera turns to the locked target",
                    "look",
                    30.,
                ),
                ("Camera shake", "A short shake, fading out", "shake", 16.),
            ] {
                out.push(Item {
                    track: Track::Camera,
                    name: name.into(),
                    detail: detail.into(),
                    value: if kind == "shake" {
                        json!({ "kind": kind, "strength": 12 })
                    } else {
                        json!({ "kind": kind })
                    },
                    length,
                    placed: false,
                });
            }
            // Game moves: an attack of Sora's (its animation and hits), or
            // a spell's own program at a frame.
            match open(k).map(|o| o.1) {
                Some(Make::Ability) => {
                    for a in k.game.attacks.iter().filter(|a| !a.hits.is_empty()) {
                        out.push(Item {
                            track: Track::Animation,
                            name: format!("Game: {}", a.name),
                            detail: format!(
                                "{}{} · its animation and {} hit{}",
                                if a.air { "air" } else { "ground" },
                                if a.finisher { " finisher" } else { "" },
                                a.hits.len(),
                                if a.hits.len() == 1 { "" } else { "s" }
                            ),
                            value: json!({ "attack": a.name }),
                            length: 48.,
                            placed: false,
                        });
                    }
                }
                Some(Make::Magic) => {
                    for s in &k.game.spells {
                        out.push(Item {
                            track: Track::GameMove,
                            name: format!("Game: {}", s.name),
                            detail: format!("{} tier {} · its own program", s.like, s.tier),
                            value: json!({ "like": s.like, "tier": s.tier }),
                            length: 60.,
                            placed: false,
                        });
                    }
                }
                _ => {}
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Where things are.

/// The builder's parts on the page.
#[derive(Clone, Copy, Debug)]
pub struct Lay {
    /// Along the top: back, the name, Play, Undo, Test in game.
    pub bar: Rect,
    pub palette: Rect,
    pub stage: Rect,
    pub timeline: Rect,
    pub inspector: Rect,
    /// An ability's variant tabs, above the timeline.
    pub tabs: Option<Rect>,
}

const T_HEAD: f32 = 40.;
const RULER: f32 = 22.;
const LANE: f32 = 26.;
const LABEL_W: f32 = 168.;
const CARD_H: f32 = 44.;

/// The top bar's height.
pub const BAR_H: f32 = 52.;

pub fn lay(k: &Kit) -> Option<Lay> {
    if !active(k) {
        return None;
    }
    let (w, h) = (theme::cw(), theme::ch());
    let narrow = w < 1180.;
    let lib_w = if narrow { 252. } else { 304. };
    let panel_w = if narrow { 276. } else { 328. };
    // The panel takes its room from the middle as it slides in.
    let shown = (panel_w * k.builder.panel).round();
    let top = super::TABS_H;
    let body_h = h - top - BAR_H;
    let mid_w = (w - lib_w - shown).max(240.);
    let timeline_h = if k.builder.nodes {
        (body_h * 0.46).round()
    } else {
        (body_h * 0.36).round().clamp(190., 340.)
    };
    Some(with_tabs(
        k,
        Lay {
            bar: [0., top, w, BAR_H],
            palette: [0., top + BAR_H, lib_w, body_h],
            inspector: [w - shown, top + BAR_H, panel_w, body_h],
            stage: [lib_w, top + BAR_H, mid_w, body_h - timeline_h],
            timeline: [lib_w, top + BAR_H + body_h - timeline_h, mid_w, timeline_h],
            tabs: None,
        },
    ))
}

/// The variant tabs' height and the gap under them.
const TABS_H: f32 = 28.;

/// An ability's layout takes a row of variant tabs from the stage's foot.
fn with_tabs(k: &Kit, mut l: Lay) -> Lay {
    if open(k).is_some_and(|(_, make)| make == Make::Ability) {
        let cut = TABS_H + 8.;
        l.stage[3] -= cut;
        l.tabs = Some([l.stage[0], l.stage[1] + l.stage[3] + 8., l.stage[2], TABS_H]);
    }
    l
}

/// An attack's variants: the recipe they are variants of first, then
/// each recipe of its folder that names it (`variant_of`), with their tab
/// names. [rewrite design: each variant is an attack recipe of its own,
/// a record of its own in the game]
pub fn variants(file: &Path) -> Vec<(PathBuf, String)> {
    let v = pages::load(file);
    let stem = |p: &Path| {
        p.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let root = v
        .get("variant_of")
        .and_then(Value::as_str)
        .map_or_else(|| stem(file), str::to_owned);
    let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let base = dir.join(format!("{root}.json"));
    let tab = |p: &Path, v: &Value| -> String {
        v.get("variant")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let air = v
                    .get("when")
                    .and_then(|w| w.get("air"))
                    .and_then(Value::as_bool)
                    == Some(true);
                if p.file_stem().is_some() && air {
                    "Air".into()
                } else {
                    "Ground".into()
                }
            })
    };
    let mut out = vec![(base.clone(), tab(&base, &pages::load(&base)))];
    let mut rest: Vec<(PathBuf, String)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json") && *p != base)
        .filter_map(|p| {
            let v = pages::load(&p);
            (v.get("variant_of").and_then(Value::as_str) == Some(root.as_str()))
                .then(|| (p.clone(), tab(&p, &v)))
        })
        .collect();
    rest.sort();
    out.extend(rest);
    out
}

/// A new variant of the open attack: a copy of the recipe the variants
/// share, as an air attack (Sora's plain air swing, air-2, its animation and place)
/// or as a named variant with the same conditions to change.
fn add_variant(k: &mut Kit, air: bool) {
    let Some((file, _)) = open(k) else { return };
    let list = variants(&file);
    let Some((base, _)) = list.first().cloned() else {
        return;
    };
    let stem = base
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut v = pages::load(&base);
    let dir = base.parent().map(Path::to_path_buf).unwrap_or_default();
    let named = list.len();
    let (suffix, tab) = if air {
        ("air".to_owned(), "Air".to_owned())
    } else {
        (format!("variant-{named}"), format!("Variant {named}"))
    };
    let mut path = dir.join(format!("{stem}-{suffix}.json"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem}-{suffix}-{n}.json"));
        n += 1;
    }
    if let Some(map) = v.as_object_mut() {
        map.insert("variant_of".into(), json!(stem));
        map.insert("variant".into(), json!(tab));
        let name = map
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Attack")
            .to_owned();
        map.insert("name".into(), json!(format!("{name} ({tab})")));
        if air {
            map.insert("animation".into(), json!("air-2"));
            map.insert("like".into(), json!("air-2"));
            let when = map.entry("when").or_insert_with(|| json!({}));
            if let Some(w) = when.as_object_mut() {
                w.insert("air".into(), json!(true));
                w.insert("finisher".into(), json!(false));
            }
            if let Some(Value::Array(hits)) = map.get_mut("hits") {
                for h in hits {
                    if let Some(h) = h.as_object_mut() {
                        h.insert("like".into(), json!("air-2"));
                    }
                }
            }
        }
    }
    let done = pages::save(&path, &v);
    super::say(k, done.map(|()| format!("Added the {tab} variant.")));
    open_variant(k, path);
}

/// A new ability shaped as its start question was answered: a ground
/// move, an air move, or the ground move with an Air variant, each a
/// combo's finisher or not. An air move starts from Sora's plain air
/// swing; a finisher goes ahead of the game's own finisher of its kind.
pub fn shape_new(k: &mut Kit, ask: super::NewAbility) {
    let Some((base, make)) = open(k) else { return };
    if make != Make::Ability {
        return;
    }
    let finisher_of = |air: bool| {
        k.game
            .attacks
            .iter()
            .find(|a| a.finisher && a.air == air && a.ability == 0)
            .map(|a| a.name.clone())
    };
    let finishers = [finisher_of(false), finisher_of(true)];
    let shape = |file: &Path, air: bool, make_air: bool| {
        let mut v = pages::load(file);
        if let Some(map) = v.as_object_mut() {
            if make_air {
                map.insert("animation".into(), json!("air-2"));
                map.insert("like".into(), json!("air-2"));
                if let Some(Value::Array(hits)) = map.get_mut("hits") {
                    for h in hits {
                        if let Some(h) = h.as_object_mut() {
                            h.insert("like".into(), json!("air-2"));
                        }
                    }
                }
            }
            if ask.finisher
                && let Some(name) = &finishers[usize::from(air)]
            {
                map.insert("like".into(), json!(name));
            }
            let when = map.entry("when").or_insert_with(|| json!({}));
            if let Some(w) = when.as_object_mut() {
                w.insert("air".into(), json!(air));
                w.insert("finisher".into(), json!(ask.finisher));
            }
        }
        let _ = pages::save(file, &v);
    };
    let air_only = ask.air && !ask.ground;
    shape(&base, air_only, air_only);
    if ask.ground && ask.air {
        add_variant(k, true);
        if let Some((variant, _)) = open(k).filter(|(file, _)| *file != base) {
            shape(&variant, true, false);
        }
        open_variant(k, base);
    }
    super::refresh(k);
}

/// Opens a variant in the builder (its recipe in the flow).
fn open_variant(k: &mut Kit, path: PathBuf) {
    let Some((make, step)) = k.flow.as_ref().map(|f| (f.make, f.step)) else {
        return;
    };
    k.builder.sel.clear();
    k.cursor = 0;
    k.scroll = 0;
    flow::open(k, make, path, step);
}

/// The variant tabs: Ground (the recipe the others are variants of), Air,
/// named ones; then the buttons that add them.
fn tabs(c: &mut Ctx, r: Rect, file: &Path) {
    let list = variants(file);
    let y = r[1] + 2.;
    let mut x = r[0];
    for (path, label) in &list {
        let w = c.chip_width(label) - 6.;
        if x + w > r[0] + r[2] {
            break;
        }
        c.chip(
            [x, y, w, 24.],
            label,
            path == file,
            Some(Ui::Build(Do::Variant(path.clone()))),
        );
        x += w + 6.;
    }
    let has_air = list.iter().any(|(_, l)| l == "Air");
    x += 8.;
    for (label, air) in [("+ Air", true), ("+ Variant", false)] {
        if air && has_air {
            continue;
        }
        let w = c.measure(Face::Body, 13., label) + 18.;
        if x + w > r[0] + r[2] {
            break;
        }
        c.button(
            [x, y - 2., w, 28.],
            label,
            None,
            Btn::Quiet,
            Some(Ui::Build(Do::AddVariant(air))),
        );
        x += w + 4.;
    }
}

/// The timeline's frame scale: the lanes' left and width, the first frame
/// shown and how many.
#[derive(Clone, Copy, Debug)]
struct Geo {
    lanes_x: f32,
    lanes_w: f32,
    ruler_y: f32,
    lane_y: f32,
    /// A row's height.
    lane_h: f32,
    first: f32,
    span: f32,
    /// How far the rows are scrolled, and where they end.
    scroll: f32,
    bottom: f32,
}

impl Geo {
    fn x(&self, frame: f32) -> f32 {
        self.lanes_x + (frame - self.first) / self.span * self.lanes_w
    }

    fn frame(&self, x: f32) -> f32 {
        self.first + (x - self.lanes_x) / self.lanes_w * self.span
    }

    /// The top of a row (each clip has its own, in the clips' order).
    fn row(&self, i: usize) -> f32 {
        self.lane_y + i as f32 * self.lane_h - self.scroll
    }

    /// The row is inside the rows' view.
    fn shows(&self, i: usize) -> bool {
        let y = self.row(i);
        y >= self.lane_y - 0.5 && y + self.lane_h <= self.bottom + 0.5
    }

    fn px_per_frame(&self) -> f32 {
        self.lanes_w / self.span.max(1.)
    }
}

fn total(k: &Kit, v: &Value, make: Make) -> f32 {
    clips(k, v, make)
        .iter()
        .map(|c| c.frames[1])
        .fold(0., f32::max)
        .max(30.)
        + 12.
}

fn geo(k: &Kit, r: Rect, v: &Value, make: Make) -> Geo {
    let [first, span] = k.builder.view.unwrap_or([0., total(k, v, make)]);
    Geo {
        lanes_x: r[0] + LABEL_W,
        lanes_w: (r[2] - LABEL_W - 12.).max(40.),
        ruler_y: r[1] + T_HEAD,
        lane_y: r[1] + T_HEAD + RULER,
        lane_h: LANE,
        first,
        span: span.max(4.),
        scroll: k.builder.row_scroll.max(0.),
        bottom: r[1] + r[3] - 6.,
    }
}

/// The stage's camera: where a point of the scene lands on the picture.
#[derive(Clone, Copy, Debug)]
struct Cam {
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    /// Picture pixels per unit at one unit's depth, and the picture's
    /// centre.
    scale: f32,
    centre: [f32; 2],
}

/// The vertical field of view the preview renders with.
const FOV: f32 = 30.;

/// The picture's place in the stage as drawn (fitted), and the camera.
fn picture(k: &Kit, stage: Rect) -> (Rect, Option<Cam>) {
    let size = k.preview.size;
    let (w, h) = (size[0] as f32, size[1] as f32);
    let r = grow(stage, -1.);
    let s = (r[2] / w).min(r[3] / h);
    let pic = [
        r[0] + (r[2] - w * s) / 2.,
        r[1] + (r[3] - h * s) / 2.,
        w * s,
        h * s,
    ];
    let cam = k.preview.cam.map(|(eye, at)| {
        let forward = (at - eye).normalize_or(Vec3::Z);
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(forward);
        Cam {
            eye,
            forward,
            right,
            up,
            scale: pic[3] / 2. / (FOV.to_radians() / 2.).tan(),
            centre: [pic[0] + pic[2] / 2., pic[1] + pic[3] / 2.],
        }
    });
    (pic, cam)
}

impl Cam {
    /// A scene point on the picture, and its depth.
    fn screen(&self, p: Vec3) -> Option<([f32; 2], f32)> {
        let d = p - self.eye;
        let z = d.dot(self.forward);
        if z < 1. {
            return None;
        }
        Some((
            [
                self.centre[0] + d.dot(self.right) / z * self.scale,
                self.centre[1] - d.dot(self.up) / z * self.scale,
            ],
            z,
        ))
    }

    /// A point `p` moved by a screen step, in the plane through it that
    /// faces the camera (1:1 with the mouse).
    fn slide(&self, p: Vec3, by: [f32; 2]) -> Vec3 {
        let z = (p - self.eye).dot(self.forward).max(1.);
        p + self.right * (by[0] * z / self.scale) - self.up * (by[1] * z / self.scale)
    }

    /// Where the line under a screen point meets the floor.
    fn floor(&self, s: [f32; 2]) -> Option<Vec3> {
        let dir = (self.forward
            + self.right * ((s[0] - self.centre[0]) / self.scale)
            + self.up * ((self.centre[1] - s[1]) / self.scale))
            .normalize();
        if dir.y > -0.02 {
            return None;
        }
        let t = -self.eye.y / dir.y;
        Some(self.eye + dir * t)
    }

    /// Units per picture pixel at the depth of `p`.
    fn units(&self, p: Vec3) -> f32 {
        (p - self.eye).dot(self.forward).max(1.) / self.scale
    }
}

/// An anchor's place on the stage now: the caster's feet, the Keyblade
/// hand, the blade's tip or a bone (model space, with the move's push).
fn anchor_at(k: &Kit, at: Option<&Value>) -> Vec3 {
    let v = &k.preview;
    let feet = Vec3::new(v.offset.x, 0., v.offset.z);
    match at {
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|n| v.bones.get(n as usize).copied())
            .unwrap_or(feet),
        Some(Value::String(s)) if s == "hand" => v
            .hand_bone
            .and_then(|b| v.bones.get(b).copied())
            .unwrap_or(feet),
        Some(Value::String(s)) if s == "tip" => v.tip.unwrap_or(feet),
        Some(Value::String(s)) if s.starts_with("hit ") => s[4..]
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|n| *n >= 1)
            .and_then(|n| {
                let (file, _) = open(k)?;
                let rec = pages::load(&file);
                let item = rec.get("hits")?.get(n - 1)?;
                shot(k, item, n - 1, v.tick).map(|s| s.0)
            })
            .unwrap_or(feet),
        _ => feet,
    }
}

/// A flying hit's travel as the recipe has it.
fn travel_of(item: &Value) -> Option<data::creations::Travel> {
    let t = item.get("shape")?.get("travel").filter(|t| t.is_object())?;
    let d = three(t.get("direction"));
    Some(data::creations::Travel {
        speed: t.get("speed").and_then(Value::as_f64).unwrap_or(12.) as f32,
        direction: d.try_normalize().unwrap_or(Vec3::Z).to_array(),
        homing: t.get("homing").and_then(Value::as_f64).unwrap_or(0.) as f32,
    })
}

/// A hit's anchor word, unless it names a hit (a hit does not ride
/// another hit).
fn own_anchor(s: &Value) -> Option<&Value> {
    s.get("at")
        .filter(|a| !a.as_str().is_some_and(|w| w.starts_with("hit ")))
}

/// A flying hit on the stage (model space): where it is at `tick` and its
/// whole path, a step a frame from where it started, turning toward the
/// dummy as the game's runner turns it toward the locked target.
fn shot(k: &Kit, item: &Value, index: usize, tick: f32) -> Option<(Vec3, Vec<Vec3>)> {
    let travel = travel_of(item)?;
    let s = item.get("shape")?;
    let f = frames_of(item)?;
    let start = k
        .builder
        .shot_start
        .iter()
        .find(|x| x.0 == index)
        .map(|x| x.1)
        .unwrap_or_else(|| anchor_at(k, own_anchor(s)) + three(s.get("offset")));
    let target = super::preview::DUMMY_AT + Vec3::Y * 60.;
    let (mut pos, mut dir) = (start.to_array(), travel.direction);
    let steps = (f[1] - f[0]).clamp(0., 600.) as usize;
    let mut path = Vec::with_capacity(steps + 1);
    path.push(start);
    for _ in 0..steps {
        travel.step(&mut pos, &mut dir, Some(target.to_array()));
        path.push(Vec3::from_array(pos));
    }
    let now = ((tick - f[0]).floor().max(0.) as usize).min(steps);
    Some((path[now], path))
}

/// A placed clip's centre on the stage: its anchor plus its offset.
fn placed_at(k: &Kit, item: &Value, track: Track) -> Option<Vec3> {
    if track == Track::Hitbox
        && travel_of(item).is_some()
        && let Some((file, _)) = open(k)
        && let Some(index) = pages::load(&file)
            .get("hits")
            .and_then(Value::as_array)
            .and_then(|h| h.iter().position(|x| x == item))
    {
        return shot(k, item, index, k.preview.tick).map(|s| s.0);
    }
    let block = match track {
        Track::Hitbox => item.get("shape").filter(|s| s.is_object())?,
        Track::Effect => item,
        _ => return None,
    };
    Some(anchor_at(k, block.get("at")) + three(block.get("offset")))
}

/// The nearest bone (or the blade's tip) to a screen point, within reach:
/// its recipe word and its place.
fn snap_bone(k: &Kit, cam: &Cam, s: [f32; 2], reach: f32) -> Option<(Value, Vec3)> {
    let v = &k.preview;
    let mut best: Option<(f32, Value, Vec3)> = None;
    let mut consider = |word: Value, p: Vec3| {
        if let Some((at, _)) = cam.screen(p) {
            let d = (at[0] - s[0]).hypot(at[1] - s[1]);
            if d <= reach && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, word, p));
            }
        }
    };
    if let Some(tip) = v.tip {
        consider(json!("tip"), tip);
    }
    for (i, p) in v.bones.iter().enumerate() {
        let word = if Some(i) == v.hand_bone {
            json!("hand")
        } else {
            json!(i)
        };
        consider(word, *p);
    }
    best.map(|(_, w, p)| (w, p))
}

// ---------------------------------------------------------------------------
// Each frame.

/// Keeps the preview in step with the builder: the stage, the placed
/// effects and the push at the playhead, the play speed; plays the
/// sounds the playhead passes.
pub fn sync(k: &mut Kit) {
    let on = active(k);
    if k.preview.stage != on {
        k.preview.stage = on;
        k.preview.dirty = true;
    }
    if !on {
        k.preview.camera = (0., [0.; 2]);
        k.preview.placed.clear();
        k.preview.offset = Vec3::ZERO;
        k.preview.rate = 1.;
        k.preview.hold_end = false;
        return;
    }
    let Some((file, make)) = open(k) else { return };
    if k.builder.file.as_ref() != Some(&file) {
        k.builder = State {
            file: Some(file.clone()),
            ..State::default()
        };
    }
    // The settings panel slides in and away (at once with less motion). It
    // waits while something is held: the timeline and the room keep their
    // size under a drag, so what is dragged stays under the mouse.
    let to = k.builder.panel_to();
    if k.builder.panel != to && k.builder.drag.is_none() {
        let step = 1. - (-k.dt / 0.055).exp();
        k.builder.panel += (to - k.builder.panel) * step;
        if super::reduced(k) || (to - k.builder.panel).abs() < 0.004 {
            k.builder.panel = to;
        }
        k.preview.dirty = true;
    }
    // The game's effects are sorted by look in the background, once.
    if super::fx_index::get().is_none() && !k.game.tables.objects.is_empty() {
        super::fx_index::ask(&k.state_dir, effect_files(k));
    }
    // The banks' names are read once the sounds are looked at.
    if k.builder.tab == 1 || k.builder.sel.iter().any(|c| c.track == Track::Sound) {
        ask_banks(k.game.tables.sounds.clone());
    }
    k.preview.rate = k.builder.rate;
    k.preview.hold_end = !k.builder.loop_on;
    let v = pages::load(&file);
    let mut placed = Vec::new();
    if let Some(items) = v.get("effects").and_then(Value::as_array) {
        for (i, e) in items.iter().enumerate() {
            if e.get("off").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let Some(file_name) = e.get("file").and_then(Value::as_str) else {
                continue;
            };
            let frames = frames_of(e).unwrap_or([0., 40.]);
            placed.push(super::preview::PlacedFx {
                key: (i as u64) << 32
                    | file_name
                        .bytes()
                        .fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)))
                        & 0xffff_ffff,
                file: file_name.to_owned(),
                element: e
                    .get("element")
                    .and_then(Value::as_u64)
                    .and_then(|n| u16::try_from(n).ok()),
                start: frames[0],
                end: frames[1],
                at: anchor_at(k, e.get("at")) + three(e.get("offset")),
                scale: e.get("scale").and_then(Value::as_f64).unwrap_or(1.) as f32,
                follow: e.get("stay") != Some(&Value::Bool(true)),
            });
        }
    }
    if placed != k.preview.placed {
        k.preview.placed = placed;
        k.preview.dirty = true;
    }
    // A flying hit starts where its anchor is as the playhead reaches its
    // first frame.
    if let Some(items) = v.get("hits").and_then(Value::as_array) {
        let tick = k.preview.tick;
        for (i, h) in items.iter().enumerate() {
            let (Some(_), Some(f), Some(s)) = (travel_of(h), frames_of(h), h.get("shape")) else {
                continue;
            };
            if tick <= f[0] + 0.5 || !k.builder.shot_start.iter().any(|x| x.0 == i) {
                let p = anchor_at(k, own_anchor(s)) + three(s.get("offset"));
                k.builder.shot_start.retain(|x| x.0 != i);
                k.builder.shot_start.push((i, p));
            }
        }
    }
    // The pushes up to the playhead (eased out, as the runner does).
    let tick = k.preview.tick;
    let mut offset = Vec3::ZERO;
    if let Some(items) = v.get("movement").and_then(Value::as_array) {
        for p in items
            .iter()
            .filter(|p| p.get("off").and_then(Value::as_bool) != Some(true))
        {
            let f = frames_of(p).unwrap_or([0., 10.]);
            let t = ((tick - f[0]) / (f[1] - f[0]).max(1.)).clamp(0., 1.);
            offset += three(p.get("push")) * (1. - (1. - t) * (1. - t));
        }
    }
    if offset != k.preview.offset {
        k.preview.offset = offset;
        k.preview.dirty = true;
    }
    // The camera windows at the playhead (as the runner does).
    let mut cam = (0f32, [0f32; 2]);
    if let Some(items) = v.get("camera").and_then(Value::as_array) {
        for c in items
            .iter()
            .filter(|c| c.get("off").and_then(Value::as_bool) != Some(true))
        {
            let f = frames_of(c).unwrap_or([0., 20.]);
            let w = data::creations::MoveCamera {
                frames: [f[0] as i16, f[1] as i16],
                shake: c.get("kind").and_then(Value::as_str) == Some("shake"),
                strength: c.get("strength").and_then(Value::as_f64).unwrap_or(10.) as f32,
            };
            let (look, shake) = w.at(tick);
            cam.0 = cam.0.max(look);
            cam.1 = [cam.1[0] + shake[0], cam.1[1] + shake[1]];
        }
    }
    if cam != k.preview.camera {
        k.preview.camera = cam;
        k.preview.dirty = true;
    }
    // Sounds the playing playhead passed.
    let last = k.builder.last_tick;
    k.builder.last_tick = tick;
    let scrubbing = k.store.scrub_sound
        && matches!(k.builder.drag, Some(Drag::Scrub))
        && tick > last
        && tick - last < 30.;
    if (k.preview.playing || scrubbing)
        && let Some(items) = v.get("sounds").and_then(Value::as_array)
    {
        for s in items
            .iter()
            .filter(|s| s.get("off").and_then(Value::as_bool) != Some(true))
        {
            let start = frames_of(s).map_or(0., |f| f[0]);
            let passed = if tick >= last {
                last < start && start <= tick
            } else {
                start <= tick || last < start
            };
            if passed {
                sound::play(s);
            }
        }
    }
    if make == Make::Magic {
        // (A spell's own look plays over and over as before.)
    }
}

/// The preview's sounds: decoded once from the install, mixed by the
/// rewrite's own mixer on a thread that holds the device only while
/// sounds play.
mod sound {
    use serde_json::Value;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};

    /// A sound to play: its bank file, its number, volume, seconds cut from
    /// its start, fade in and out (seconds) and how long it plays.
    type Job = (String, u16, f32, f32, f32, f32, Option<f32>);
    static TO: Mutex<Option<Sender<Job>>> = Mutex::new(None);

    /// Plays a sound clip of the recipe (`file`, `sound`, `volume`).
    pub fn play(clip: &Value) {
        let Some(file) = clip.get("file").and_then(Value::as_str) else {
            return;
        };
        let n = clip.get("sound").and_then(Value::as_u64).unwrap_or(0) as u16;
        let num = |k: &str, d: f64| clip.get(k).and_then(Value::as_f64).unwrap_or(d) as f32;
        let gain = num("volume", 1.);
        let start = num("start", 0.);
        let fade_in = num("fade_in", 0.) / 60.;
        let fade_out = num("fade_out", 0.) / 60.;
        let length = (clip.get("cut") == Some(&Value::Bool(true)))
            .then(|| super::frames_of(clip).map(|f| (f[1] - f[0]).max(1.) / 60.))
            .flatten();
        let Ok(mut to) = TO.lock() else { return };
        if to.is_none() {
            let (tx, rx) = channel::<Job>();
            let _ = std::thread::Builder::new()
                .name("kh2 mod studio sounds".into())
                .spawn(move || {
                    let game = creator::game::Game::find().ok();
                    let mut clips: HashMap<(String, u16), Option<audio::Clip>> = HashMap::new();
                    let mut out: Option<audio::Output> = None;
                    // Fade outs due: key, when, seconds.
                    let mut ends: Vec<(u32, std::time::Instant, f32)> = Vec::new();
                    let mut key = 0u32;
                    loop {
                        let now = std::time::Instant::now();
                        if let Some(o) = &out
                            && let Ok(mut m) = o.mixer.lock()
                        {
                            for e in ends.iter().filter(|e| e.1 <= now) {
                                m.fade(e.0, 0., e.2.max(0.02), audio::FadeEnd::Stop);
                            }
                        }
                        ends.retain(|e| e.1 > now);
                        let wait = ends
                            .iter()
                            .map(|e| e.1.saturating_duration_since(now))
                            .min()
                            .unwrap_or(std::time::Duration::from_secs(4));
                        // The device is let go after a few quiet seconds.
                        let job = match rx.recv_timeout(wait) {
                            Ok(job) => job,
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if !ends.is_empty() => {
                                continue;
                            }
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                let quiet = out.as_ref().is_none_or(|o| {
                                    o.mixer.lock().map_or(true, |m| m.voices() == 0)
                                });
                                if quiet {
                                    out = None;
                                }
                                continue;
                            }
                            Err(_) => return,
                        };
                        let (file, n, gain, start, fade_in, fade_out, length) = job;
                        let clip = clips
                            .entry((file.clone(), n))
                            .or_insert_with(|| decode(game.as_ref()?, &file, n))
                            .clone();
                        let Some(mut clip) = clip else { continue };
                        // Its start cut off.
                        let ch = usize::from(clip.channels.max(1));
                        let skip =
                            ((start * clip.rate as f32) as usize * ch).min(clip.samples.len());
                        if skip > 0 {
                            clip.samples = clip.samples[skip..].into();
                        }
                        let seconds =
                            clip.samples.len() as f32 / ch as f32 / clip.rate.max(1) as f32;
                        if out.is_none() {
                            out = audio::Output::open().ok();
                        }
                        key = key.wrapping_add(1);
                        if let Some(o) = &out
                            && let Ok(mut m) = o.mixer.lock()
                        {
                            m.play(clip, key, if fade_in > 0. { 0. } else { gain }, 1.);
                            if fade_in > 0. {
                                m.fade(key, gain, fade_in, audio::FadeEnd::Hold);
                            }
                        }
                        // It goes quiet by its stop (or its own end).
                        let stop = length.unwrap_or(seconds).min(seconds);
                        if length.is_some() || fade_out > 0. {
                            let at = std::time::Instant::now()
                                + std::time::Duration::from_secs_f32((stop - fade_out).max(0.));
                            ends.push((key, at, fade_out));
                        }
                    }
                });
            *to = Some(tx);
        }
        if let Some(tx) = to.as_ref() {
            let _ = tx.send((file.to_owned(), n, gain, start, fade_in, fade_out, length));
        }
    }

    /// Sound `n` of a bank: its first piece of audio.
    fn decode(game: &creator::game::Game, file: &str, n: u16) -> Option<audio::Clip> {
        let bytes = super::read_bank(game, file)?;
        let bank = data::scd::read(&bytes).ok()?;
        let sound = bank.sound(usize::from(n)).ok()??;
        let audio = sound
            .audio
            .first()
            .copied()
            .or_else(|| sound.items.iter().find_map(|i| i.audio))?;
        let pcm = bank.decode(usize::from(audio)).ok()??;
        Some(audio::Clip {
            channels: pcm.channels.max(1),
            rate: pcm.rate,
            samples: pcm.samples.into(),
            loop_frames: None,
        })
    }
}

// ---------------------------------------------------------------------------
// Changes.

/// The recipe with `edit` done to it, saved as one change in the history.
fn change(k: &mut Kit, edit: impl FnOnce(&mut Value)) {
    let Some((file, _)) = open(k) else { return };
    let mut v = pages::load(&file);
    edit(&mut v);
    let done = super::put(&Target::Whole(file), Some(v));
    super::say(k, done.map(|()| String::new()));
    super::refresh(k);
}

/// A place as a recipe's list, to a tenth of a unit.
fn tenths(v: Vec3) -> Value {
    let t = |x: f32| (f64::from(x) * 10.).round() / 10.;
    json!([t(v.x), t(v.y), t(v.z)])
}

/// A preset made into a clip at `frame`, placed at `at` on the stage when
/// given (an anchor word and an offset).
pub fn add(k: &mut Kit, item: &Item, frame: f32, at: Option<(Value, Vec3)>) {
    if let Some(i) = item.value.get("preset_move").and_then(Value::as_u64) {
        apply_move(k, i as usize);
        return;
    }
    if let Some(i) = item.value.get("preset_piece").and_then(Value::as_u64) {
        if let Some(piece) = super::presets::pieces().into_iter().nth(i as usize) {
            let name = piece.name;
            paste(
                k,
                piece
                    .clips
                    .into_iter()
                    .map(|(track, clip)| (track, clip, None))
                    .collect(),
            );
            super::actions::toast(
                k,
                format!("Added {name} at the playhead."),
                Some(super::Undo::Studio),
            );
        }
        return;
    }
    if item.track == Track::Animation
        && let Some(name) = item.value.get("attack").and_then(Value::as_str)
    {
        use_attack(k, name);
        return;
    }
    if item.track == Track::Animation
        && let Some(animation) = item.value.get("animation").cloned()
        && to_mix(k)
    {
        let Some((file, make)) = open(k) else { return };
        let v = pages::load(&file);
        let last_end = clips(k, &v, make)
            .iter()
            .filter(|s| s.clip.track == Track::Mix)
            .map(|s| s.frames[1])
            .fold(0f32, f32::max);
        // (A click: after the last one, overlapping it by its fade.)
        let start = if frame < 0. {
            (last_end - 6.).max(0.)
        } else {
            frame.max(0.).round()
        };
        let length = item.length.max(2.);
        let fade = if start > 0. { 6 } else { 0 };
        let mut entry = json!({ "animation": animation,
            "frames": [start as i64, (start + length).round() as i64] });
        if fade > 0 {
            entry["fade_in"] = json!(fade);
        }
        let mut index = 0;
        change(k, |v| {
            if let Some(map) = v.as_object_mut()
                && let Value::Array(items) = map.entry("animations").or_insert_with(|| json!([]))
            {
                items.push(entry);
                index = items.len() - 1;
            }
        });
        let clip = Clip {
            track: Track::Mix,
            index,
        };
        k.builder.sel = vec![clip];
        k.builder.details = false;
        super::refresh(k);
        k.builder.settle.push((clip, 0., k.now));
        super::actions::toast(
            k,
            format!(
                "Added {} at frame {start}. Drag its ends to cut it; its fades are on the right.",
                item.name
            ),
            Some(super::Undo::Studio),
        );
        return;
    }
    if item.track == Track::Animation
        && let Some(number) = item.value.get("animation").cloned()
    {
        change(k, |v| {
            if let Some(map) = v.as_object_mut() {
                map.insert("animation".into(), number);
                map.remove("imported_animation");
            }
        });
        k.preview.tick = 0.;
        super::actions::toast(
            k,
            format!("Animation: {}.", item.name),
            Some(super::Undo::Studio),
        );
        return;
    }
    let Some(list) = item.track.list() else {
        return;
    };
    let frame = frame.max(0.).round();
    let mut entry = item.value.clone();
    let frames = json!([frame as i64, (frame + item.length).round() as i64]);
    if let Some(map) = entry.as_object_mut() {
        map.insert("frames".into(), frames);
        if let Some((word, offset)) = at {
            let off = tenths(offset);
            match item.track {
                Track::Hitbox => {
                    if let Some(Value::Object(s)) = map.get_mut("shape") {
                        s.insert("at".into(), word);
                        s.insert("offset".into(), off);
                    }
                }
                Track::Effect => {
                    map.insert("at".into(), word);
                    map.insert("offset".into(), off);
                }
                _ => {}
            }
        }
    }
    let mut index = 0;
    change(k, |v| {
        if let Some(map) = v.as_object_mut()
            && let Value::Array(items) = map.entry(list).or_insert_with(|| json!([]))
        {
            items.push(entry);
            index = items.len() - 1;
        }
    });
    k.builder.sel = vec![Clip {
        track: item.track,
        index,
    }];
    super::refresh(k);
    k.builder.settle.push((
        Clip {
            track: item.track,
            index,
        },
        0.,
        k.now,
    ));
}

/// A ready-made move laid over the open one: its animation, hits and the
/// rest take the place of the move's own (its name, ability and
/// conditions stay). One change: Undo brings the old move back.
fn apply_move(k: &mut Kit, i: usize) {
    let Some(preset) = super::presets::moves().into_iter().nth(i) else {
        return;
    };
    let Some(map) = preset.value.as_object().cloned() else {
        return;
    };
    change(k, |v| {
        if let Some(own) = v.as_object_mut() {
            for key in [
                "hits",
                "effects",
                "sounds",
                "movement",
                "rules",
                "camera",
                "speed",
                "imported_animation",
            ] {
                own.remove(key);
            }
            for (key, value) in map {
                own.insert(key, value);
            }
        }
    });
    k.builder.sel.clear();
    k.builder.details = false;
    k.preview.tick = 0.;
    k.preview.playing = true;
    super::refresh(k);
    super::actions::toast(
        k,
        format!(
            "{} laid over this move. Change anything in it.",
            preset.name
        ),
        Some(super::Undo::Studio),
    );
}

/// A game attack dropped on the Animation track: the move plays its
/// animation (from the start: one motion per attack) and its Keyblade hits
/// become that attack's, each a copy of its row; hits with a shape of
/// their own stay.
fn use_attack(k: &mut Kit, name: &str) {
    let Some(a) = k.game.attacks.iter().find(|a| a.name == name).cloned() else {
        return;
    };
    change(k, |v| {
        let Some(map) = v.as_object_mut() else { return };
        map.insert("animation".into(), json!(a.name));
        map.remove("imported_animation");
        map.remove("speed");
        let mut hits: Vec<Value> = map
            .get("hits")
            .and_then(Value::as_array)
            .map(|h| {
                h.iter()
                    .filter(|h| h.get("shape").is_some())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for (i, h) in a.hits.iter().enumerate() {
            let like = if i == 0 {
                a.name.clone()
            } else {
                format!("{}#{}", a.name, i + 1)
            };
            let mut hit = json!({ "frames": [h.frames[0], h.frames[1]], "like": like });
            if let Some(p) = h.power {
                hit["power"] = json!(p);
            }
            hits.insert(i, hit);
        }
        map.insert("hits".into(), Value::Array(hits));
    });
    super::say(
        k,
        Ok(format!(
            "The move now plays {name}'s animation and hits (from its first frame)."
        )),
    );
}

fn delete(k: &mut Kit, chosen: &[Clip]) {
    let mut gone: Vec<Clip> = chosen
        .iter()
        .copied()
        .filter(|c| c.track != Track::Animation)
        .collect();
    if gone.is_empty() {
        return;
    }
    gone.sort_by_key(|c| std::cmp::Reverse(c.index));
    // An attack keeps one hit at least.
    let hits = open(k)
        .map(|(f, _)| pages::load(&f))
        .and_then(|v| v.get("hits").and_then(Value::as_array).map(Vec::len))
        .unwrap_or(0);
    let hit_gone = gone.iter().filter(|c| c.track == Track::Hitbox).count();
    if open(k).is_some_and(|(_, m)| m == Make::Ability) && hit_gone >= hits && hits > 0 {
        gone.retain(|c| c.track != Track::Hitbox || c.index != 0);
        super::say(k, Ok("An ability keeps one hit at least.".into()));
    }
    change(k, |v| {
        for c in &gone {
            if let Some(list) = c.track.list()
                && let Some(items) = v.get_mut(list).and_then(Value::as_array_mut)
                && c.index < items.len()
            {
                items.remove(c.index);
            }
        }
    });
    k.builder.sel.clear();
    super::refresh(k);
}

fn duplicate(k: &mut Kit) {
    let Some((file, _)) = open(k) else { return };
    let v = pages::load(&file);
    let copies: Vec<(Track, Value, f32)> = k
        .builder
        .sel
        .iter()
        .filter_map(|c| {
            let item = v.get(c.track.list()?)?.get(c.index)?;
            let f = frames_of(item)?;
            Some((c.track, item.clone(), f[1] - f[0] + 1.))
        })
        .collect();
    paste(
        k,
        copies
            .into_iter()
            .map(|(t, v, by)| (t, v, Some(by)))
            .collect(),
    );
}

/// Clips put back in: each after itself (`Some(by)`, a duplicate) or at
/// the playhead.
fn paste(k: &mut Kit, copies: Vec<(Track, Value, Option<f32>)>) {
    if copies.is_empty() {
        return;
    }
    let tick = k.preview.tick.round();
    let earliest = copies
        .iter()
        .filter_map(|c| frames_of(&c.1))
        .map(|f| f[0])
        .fold(f32::MAX, f32::min);
    let mut made = Vec::new();
    change(k, |v| {
        for (track, mut item, by) in copies {
            let Some(list) = track.list() else { continue };
            if let Some(f) = frames_of(&item) {
                let shift = by.unwrap_or(tick - earliest);
                item["frames"] =
                    json!([(f[0] + shift).max(0.) as i64, (f[1] + shift).max(0.) as i64]);
            }
            if let Some(map) = v.as_object_mut()
                && let Value::Array(items) = map.entry(list).or_insert_with(|| json!([]))
            {
                items.push(item);
                made.push(Clip {
                    track,
                    index: items.len() - 1,
                });
            }
        }
    });
    k.builder.sel = made;
    super::refresh(k);
}

/// The selected clips' frames moved or trimmed: written as one change.
fn commit_frames(k: &mut Kit, moved: &[(Clip, [f32; 2])]) {
    let Some((_, make)) = open(k) else { return };
    let anim_len = open(k)
        .map(|(f, m)| {
            let v = pages::load(&f);
            pages::animation_of(v.get("animation"), &k.game)
                .map(|a| a.frames as f32)
                .unwrap_or(animation_length(k, &v, m))
        })
        .unwrap_or(48.);
    change(k, |v| {
        for (c, f) in moved {
            match c.track.list() {
                Some(list) => {
                    if let Some(item) = v.get_mut(list).and_then(|l| l.get_mut(c.index)) {
                        let old = frames_of(item);
                        if c.track == Track::Mix
                            && let Some(old) = old
                            && (old[1] - f[1]).abs() < 0.5
                            && (old[0] - f[0]).abs() >= 0.5
                        {
                            let speed = item.get("speed").and_then(Value::as_f64).unwrap_or(1.);
                            let from = item.get("from").and_then(Value::as_f64).unwrap_or(0.);
                            let from = (from + f64::from(f[0] - old[0]) * speed).max(0.);
                            if from > 0.005 {
                                item["from"] = json!((from * 100.).round() / 100.);
                            } else if let Some(map) = item.as_object_mut() {
                                map.remove("from");
                            }
                        }
                        item["frames"] = json!([f[0].round() as i64, f[1].round() as i64]);
                    }
                }
                // The animation's end trimmed: its speed.
                None if make == Make::Ability => {
                    let speed = (anim_len / (f[1] - f[0]).max(1.)).clamp(0.25, 4.);
                    let speed = (speed * 100.).round() / 100.;
                    if let Some(map) = v.as_object_mut() {
                        if (speed - 1.).abs() < 0.005 {
                            map.remove("speed");
                        } else {
                            map.insert("speed".into(), json!(speed));
                        }
                    }
                }
                None => {}
            }
        }
    });
}

/// Runs a builder button or key.
pub fn run(k: &mut Kit, d: Do) {
    match d {
        Do::Play => {
            if !k.preview.playing && k.preview.tick >= k.preview.ticks - 0.5 {
                k.preview.tick = 0.;
            }
            k.preview.playing = !k.preview.playing;
        }
        Do::Loop => k.builder.loop_on = !k.builder.loop_on,
        Do::Rate => {
            k.builder.rate = match k.builder.rate {
                r if r > 0.75 => 0.5,
                r if r > 0.375 => 0.25,
                _ => 1.,
            }
        }
        Do::Nodes(on) => k.builder.nodes = on,
        Do::Fit => k.builder.view = None,
        Do::Tab(t) => {
            k.builder.tab = t;
            k.builder.palette_scroll = 0.;
        }
        Do::RateTo(step) => {
            k.builder.rate = match step {
                0 => 0.25,
                1 => 0.5,
                _ => 1.,
            }
        }
        Do::Details => {
            k.builder.details =
                k.builder.sel.is_empty() && !k.builder.details || !k.builder.sel.is_empty();
            k.builder.sel.clear();
            k.cursor = 0;
            k.builder.ins_scroll = 0;
            super::refresh(k);
        }
        Do::ClosePanel => {
            k.builder.details = false;
            k.builder.sel.clear();
            super::refresh(k);
        }
        Do::Save => {
            super::actions::toast(k, "Saved. Every change is kept as you make it.", None);
        }
        Do::Mute(c) => {
            if let Some(list) = c.track.list() {
                change(k, |v| {
                    if let Some(Value::Object(item)) =
                        v.get_mut(list).and_then(|l| l.get_mut(c.index))
                    {
                        if item.get("off").and_then(Value::as_bool) == Some(true) {
                            item.remove("off");
                        } else {
                            item.insert("off".into(), json!(true));
                        }
                    }
                });
                super::refresh(k);
            }
        }
        Do::Duplicate => duplicate(k),
        Do::StepFrame(by) => {
            k.preview.playing = false;
            k.preview.tick =
                (k.preview.tick.round() + by as f32).clamp(0., k.preview.ticks.max(1.));
            k.preview.dirty = true;
        }
        Do::Zoom(by) => {
            if let Some((file, make)) = open(k) {
                let v = pages::load(&file);
                let full = total(k, &v, make);
                let [first, span] = k.builder.view.unwrap_or([0., full]);
                let at = k.preview.tick;
                let span2 = (span * 0.75f32.powi(by)).clamp(8., full.max(60.) * 4.);
                let first2 = at - (at - first) * span2 / span.max(1.);
                k.builder.view = Some([first2.max(-2.), span2]);
            }
        }
        Do::Keys => {
            let key = |keys: &str, what: &str| {
                super::actions::choice(what, keys, Icon::Info, Ui::CloseOverlay)
            };
            let choices = vec![
                key("Space", "Play or pause"),
                key(
                    "Left / Right",
                    "The playhead a frame back or on (Shift: ten)",
                ),
                key(
                    "Alt + Left / Right",
                    "The chosen clips a frame earlier or later",
                ),
                key("Up / Down", "Choose the row above or below"),
                key("Home / End", "The playhead to the start or the end"),
                key("Delete", "Delete the chosen clips"),
                key("Ctrl+A", "Choose every clip"),
                key(
                    "Ctrl+click, Shift+click",
                    "Add to the choice, choose a run of rows",
                ),
                key("Ctrl+D", "Duplicate the chosen clips"),
                key("Ctrl+C / X / V", "Copy, cut and paste clips"),
                key("Ctrl+Z / Ctrl+Y", "Undo and redo"),
                key("M", "Switch the chosen clips off or on"),
                key("L, F, 1 2 3", "Loop, fit the timeline, play speed"),
                key("+ / -, Ctrl + wheel", "Zoom the timeline"),
                key("Shift + wheel", "Scroll the timeline's time"),
                key("Right-click a row", "A clip's own menu"),
                key("Alt while dragging", "No snapping"),
                key("Esc", "Close the settings panel"),
                key("F5", "Test in game"),
            ];
            super::actions::open_chooser(
                k,
                "Keys in the builder",
                choices,
                false,
                Some([theme::cw() - 420., super::TABS_H + BAR_H + 4.]),
            );
        }
        Do::ResetView => {
            k.preview.yaw = 1.05;
            k.preview.pitch = 0.2;
            k.preview.zoom = 1.;
            k.preview.pan = Vec3::ZERO;
            k.preview.dirty = true;
        }
        Do::Copy => {
            let chosen = chosen_clips(k);
            if !chosen.is_empty() {
                copy_clips(k, &chosen);
                let n = k.builder.clipboard.len();
                super::actions::toast(
                    k,
                    format!("Copied {n}. Ctrl+V pastes at the playhead."),
                    None,
                );
            }
        }
        Do::Cut => {
            let chosen = chosen_clips(k);
            if !chosen.is_empty() {
                copy_clips(k, &chosen);
                delete(k, &chosen);
            }
        }
        Do::Paste => {
            if k.builder.clipboard.is_empty() {
                let text = super::clipboard();
                if text.starts_with(creator::moves::PREFIX) {
                    paste_code(k, &text);
                }
            } else {
                let copies = k
                    .builder
                    .clipboard
                    .iter()
                    .map(|(t, v)| (*t, v.clone(), None))
                    .collect();
                paste(k, copies);
            }
        }
        Do::DeleteChosen => {
            let chosen = chosen_clips(k);
            if !chosen.is_empty() {
                delete(k, &chosen);
            }
        }
        Do::SelectAll => {
            if let Some((file, make)) = open(k) {
                let v = pages::load(&file);
                k.builder.sel = clips(k, &v, make)
                    .into_iter()
                    .map(|s| s.clip)
                    .filter(|c| c.track != Track::Animation)
                    .collect();
                k.builder.details = false;
                super::refresh(k);
            }
        }
        Do::Select(c) => {
            k.builder.details = false;
            k.builder.sel = c.into_iter().collect();
            k.cursor = 0;
            k.scroll = 0;
            super::refresh(k);
        }
        Do::Delete(c) => delete(k, &[c]),
        Do::PlaySound(i) => {
            if let Some((file, _)) = open(k)
                && let Some(s) = pages::load(&file)
                    .get("sounds")
                    .and_then(|l| l.get(i))
                    .cloned()
            {
                sound::play(&s);
            }
        }
        Do::CopyCode => {
            if let Some((file, _)) = open(k) {
                let line = creator::moves::code(&pages::load(&file));
                let copied = super::actions::copy_text(&line);
                k.builder.snapped = None;
                if copied {
                    super::actions::toast(k, "Move code copied: paste it anywhere.", None);
                } else {
                    super::say(k, Ok(line));
                }
            }
        }
        Do::PasteCode => {
            let text = super::clipboard();
            paste_code(k, &text);
        }
        Do::Variant(path) => open_variant(k, path),
        Do::AddVariant(air) => add_variant(k, air),
    }
}

/// A move code laid over the open move (its animation, hits and placed
/// parts; the ability it needs stays).
pub fn paste_code(k: &mut Kit, text: &str) {
    match creator::moves::read(text) {
        Ok(map) => {
            change(k, |v| {
                if let Some(own) = v.as_object_mut() {
                    for key in ["effects", "sounds", "movement", "rules"] {
                        own.remove(key);
                    }
                    for (key, value) in map {
                        if key != "name" {
                            own.insert(key, value);
                        }
                    }
                }
            });
            k.builder.sel.clear();
            super::output::say(
                k,
                super::output::Level::Info,
                super::output::From::Studio,
                "Move pasted from its code.",
            );
        }
        Err(why) => super::actions::fail(k, "That code could not be pasted.", why, None),
    }
}

// ---------------------------------------------------------------------------
// The inspector's rows.

#[allow(clippy::too_many_arguments)]
fn number_row(
    file: &Path,
    label: &str,
    v: &Value,
    path: Vec<Seg>,
    step: f64,
    range: [f64; 2],
    base: f64,
    whole: bool,
    parent: Option<(Vec<Seg>, Value)>,
    help: &str,
) -> Row {
    let value = pages::get(v, &path)
        .and_then(Value::as_f64)
        .map_or_else(|| pages::number(base), pages::number);
    flow::row(
        label,
        value,
        help,
        Kind::Number {
            target: flow::key(file, &path),
            step,
            range,
            whole,
            base,
            clear: false,
            parent,
        },
    )
}

fn pick_row(
    file: &Path,
    label: &str,
    value: String,
    path: Vec<Seg>,
    options: Vec<Opt>,
    help: &str,
) -> Row {
    flow::row(
        label,
        value,
        help,
        Kind::Pick {
            title: label.to_uppercase(),
            options,
            target: flow::key(file, &path),
        },
    )
}

/// An attack's conditions: what the game's record carries (air, finisher,
/// the attack it goes ahead of, distance, locked target), what the
/// rewrite's test room checks (Drive form, Drive bars, HP, MP) and what is
/// preview only (a held button).
fn condition_rows(file: &Path, v: &Value, game: &super::GameData) -> Vec<Row> {
    let mut out = vec![pages::head("WHEN IT IS USED")];
    if v.get("variant_of").is_some() {
        out.push(flow::row(
            "Variant name",
            v.get("variant")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            "Its tab's name. Each variant is an attack of its own; the first that fits is used.",
            Kind::Text(flow::key(file, &[Seg::Key("variant")]), 20, false),
        ));
    }
    let all = pages::attack(file, game);
    for mut r in flow::takes(&all, &["Behaves like", "In the air", "Combo finisher"]) {
        if r.label == "Behaves like" {
            r.label = "Goes ahead of".into();
            r.help = "In the game: the Sora attack it is tried just before. Where both fit it is used instead, so a ground combo hit (ground-5 is his first swing) or an air one (air-2, his first air swing) is replaced; the combo's length stays Sora's.".into();
        }
        out.push(r);
    }
    let when = |k: &'static str| vec![Seg::Key("when"), Seg::Key(k)];
    out.push(pages::tri(
        flow::key(file, &when("target")),
        pages::get(v, &when("target")),
        "Locked target",
        ["only with a locked target", "as copied"],
        "In the game: the record is tested against the locked target only (its kind 1).",
    ));
    out.extend(flow::takes(&all, &["Nearest target", "Farthest target"]));
    let mut form = pages::tri(
        flow::key(file, &when("drive_form")),
        pages::get(v, &when("drive_form")),
        "In a Drive form",
        ["only in a Drive form", "only outside one"],
        "In the rewrite's test room: the attack chooser skips it otherwise.",
    );
    if form.value == "as copied" {
        form.value = "any".into();
    }
    out.push(form);
    for (label, k, range, help) in [
        (
            "Drive bars at least",
            "drive_at_least",
            [0., 9.],
            "In the rewrite's test room: full Drive bars it needs (Delete: any).",
        ),
        (
            "HP below (%)",
            "hp_below",
            [1., 100.],
            "In the rewrite's test room: only while HP is below this share of the maximum (Delete: any).",
        ),
        (
            "MP at least",
            "mp_at_least",
            [0., 999.],
            "In the rewrite's test room: MP it needs (Delete: any). It does not spend it.",
        ),
    ] {
        let path = when(k);
        out.push(flow::row(
            label,
            pages::get(v, &path).map_or_else(|| "any".to_owned(), |n| pages::shown(Some(n))),
            help,
            Kind::Number {
                target: flow::key(file, &path),
                step: 1.,
                range,
                whole: true,
                base: range[0].max(1.),
                clear: true,
                parent: None,
            },
        ));
    }
    let mut held = pages::tri(
        flow::key(file, &when("held")),
        pages::get(v, &when("held")),
        "Button held",
        ["only while held", "only a tap"],
        "Preview only: the attack command starts on the press, so a held button has no carrier yet.",
    );
    if held.value == "as copied" {
        held.value = "any".into();
    }
    out.push(held);
    out
}

fn opt(label: &str, detail: &str, value: Value) -> Opt {
    Opt {
        label: label.into(),
        detail: detail.into(),
        value,
    }
}

fn anchor_options(current: Option<&Value>) -> Vec<Opt> {
    let mut out = vec![
        opt("Caster", "At Sora's feet, turned with him", json!("caster")),
        opt("Keyblade hand", "Follows the hand", json!("hand")),
        opt("Blade tip", "Follows the Keyblade's tip", json!("tip")),
    ];
    if let Some(Value::Number(n)) = current {
        out.push(opt(
            &format!("Bone {n}"),
            "The bone it was dropped on",
            json!(n),
        ));
    }
    out
}

fn frame_rows(file: &Path, v: &Value, at: &[Seg], out: &mut Vec<Row>) {
    for (i, label) in [(0, "First frame"), (1, "Last frame")] {
        let mut path = at.to_vec();
        path.extend([Seg::Key("frames"), Seg::At(i)]);
        // (Its time beside its name: 60 frames are a second.)
        let label = match pages::get(v, &path).and_then(Value::as_f64) {
            Some(frame) => format!("{label} · {:.2} s", frame / f64::from(FPS)),
            None => label.to_owned(),
        };
        out.push(number_row(
            file,
            &label,
            v,
            path,
            1.,
            [0., 30_000.],
            0.,
            true,
            None,
            "Sixtieths of a second from the start of the move.",
        ));
    }
}

fn offset_rows(file: &Path, v: &Value, at: &[Seg], out: &mut Vec<Row>) {
    let mut parent = at.to_vec();
    parent.push(Seg::Key("offset"));
    for (i, label) in [(2, "Forward"), (1, "Up"), (0, "Side")] {
        let mut path = parent.clone();
        path.push(Seg::At(i));
        out.push(number_row(
            file,
            label,
            v,
            path,
            5.,
            [-5000., 5000.],
            0.,
            false,
            Some((parent.clone(), json!([0, 0, 0]))),
            "Units from where it is attached, in Sora's facing. Or drag it on the stage.",
        ));
    }
}

fn delete_row(c: Clip) -> Row {
    flow::row(
        &format!("Delete this {}", c.track.one().to_lowercase()),
        "",
        "Takes it off the timeline (Delete does the same).",
        Kind::Do(Act::Move(Do::Delete(c))),
    )
}

/// The inspector's rows for the selected clip (the whole move's when none
/// or the animation is selected).
pub fn rows(k: &Kit) -> Vec<Row> {
    let Some((file, make)) = open(k) else {
        return Vec::new();
    };
    let v = pages::load(&file);
    let sel = k.builder.sel.first().copied();
    let whole = || -> Vec<Row> {
        match make {
            Make::Ability => {
                let (mut simple, more) = flow::step_rows(make, Step::Basics, &file, &k.game);
                simple.extend(more);
                for step in [Step::Stats, Step::Animation] {
                    let (rows, more) = flow::step_rows(make, step, &file, &k.game);
                    simple.extend(rows);
                    simple.extend(more);
                }
                simple.extend(condition_rows(&file, &v, &k.game));
                simple
            }
            _ => {
                let mut out = Vec::new();
                for step in [Step::Animation, Step::Effects, Step::Hitboxes] {
                    let (simple, more) = flow::step_rows(make, step, &file, &k.game);
                    out.extend(simple);
                    out.extend(
                        more.into_iter()
                            .filter(|r| !r.label.starts_with("Open the recipe")),
                    );
                }
                out
            }
        }
    };
    if sel.is_some_and(|c| c.track == Track::Animation) && make == Make::Ability {
        let (mut rows, more) = flow::step_rows(make, Step::Animation, &file, &k.game);
        rows.extend(more);
        return rows;
    }
    let Some(c) = sel.filter(|c| c.track != Track::Animation) else {
        return whole();
    };
    let Some(list) = c.track.list() else {
        return whole();
    };
    let at = vec![Seg::Key(list), Seg::At(c.index)];
    let Some(item) = pages::get(&v, &at).cloned() else {
        return whole();
    };
    let mut out = Vec::new();
    match c.track {
        Track::Mix => {
            let mut pick = at.clone();
            pick.push(Seg::Key("animation"));
            let mut options: Vec<Opt> = k
                .game
                .animations
                .iter()
                .map(|a| {
                    let (name, group) = animation_name(a.number, &k.game);
                    opt(&name, group, json!(a.number))
                })
                .collect();
            for b in &k.game.borrowed {
                for (number, _) in &b.motions {
                    options.push(opt(
                        &format!("{} {number}", b.owner),
                        b.owner,
                        json!({ "set": b.set, "number": number }),
                    ));
                }
            }
            out.push(pick_row(
                &file,
                "Animation",
                animation_word(k, item.get("animation")),
                pick,
                options,
                "Which animation this clip plays.",
            ));
            frame_rows(&file, &v, &at, &mut out);
            let mut row = |label: &str,
                           key: &'static str,
                           step: f64,
                           range: [f64; 2],
                           base: f64,
                           whole: bool,
                           help: &str| {
                let mut path = at.clone();
                path.push(Seg::Key(key));
                out.push(number_row(
                    &file, label, &v, path, step, range, base, whole, None, help,
                ));
            };
            row(
                "Starts at",
                "from",
                1.,
                [0., 30_000.],
                0.,
                false,
                "Where in the animation it begins (sixtieths of a second). Dragging its start edge moves this.",
            );
            row(
                "Speed",
                "speed",
                0.05,
                [0.1, 4.],
                1.,
                false,
                "How many times as fast as the game's.",
            );
            row(
                "Fade in",
                "fade_in",
                1.,
                [0., 600.],
                0.,
                true,
                "Frames it takes to blend in over what plays before or under it.",
            );
            row(
                "Fade out",
                "fade_out",
                1.,
                [0., 600.],
                0.,
                true,
                "Frames it takes to blend out at its end.",
            );
        }
        Track::Hitbox => {
            // (A spell's hits hit with its own copy of its program's first
            // attack row: their power is the spell's, set on its Stats.)
            if make != Make::Magic {
                let game_rows = pages::hit(&file, c.index, &k.game);
                out.extend(flow::takes(&game_rows, &["Power", "Copies the hit of"]));
            }
            frame_rows(&file, &v, &at, &mut out);
            let shape = item.get("shape").filter(|s| s.is_object());
            let (kind, r, h) = match shape {
                Some(s) => {
                    let r = s.get("radius").and_then(Value::as_f64).unwrap_or(40.);
                    let h = s.get("height").and_then(Value::as_f64).unwrap_or(r);
                    (
                        if (r - h).abs() < 0.5 {
                            "Sphere"
                        } else {
                            "Oval"
                        },
                        r,
                        h,
                    )
                }
                None => ("The Keyblade's own", 0., 0.),
            };
            let kind = if travel_of(&item).is_some() {
                "Projectile"
            } else {
                kind
            };
            let mut shape_path = at.clone();
            shape_path.push(Seg::Key("shape"));
            out.push(pick_row(
                &file,
                "Shape",
                kind.into(),
                shape_path.clone(),
                vec![
                    opt("The Keyblade's own", "The blade's reach, as the game swings it", Value::Null),
                    opt(
                        "Sphere",
                        "A ball of its own (tested by the rewrite's move runner)",
                        json!({ "at": "tip", "offset": [0, 0, 0], "radius": 50, "height": 50 }),
                    ),
                    opt(
                        "Oval",
                        "A ball stretched up (tested by the rewrite's move runner)",
                        json!({ "at": "caster", "offset": [0, 90, 70], "radius": 60, "height": 110 }),
                    ),
                    opt(
                        "Projectile",
                        "A ball that flies (the rewrite's move runner moves it)",
                        json!({ "at": "hand", "offset": [0, 0, 0], "radius": 40, "height": 40,
                            "travel": { "speed": 14, "direction": [0, 0, 1], "homing": 0 } }),
                    ),
                ],
                "The game's attack test takes spheres and spheres stretched up or down: no boxes.",
            ));
            if let Some(s) = shape {
                let mut a = shape_path.clone();
                a.push(Seg::Key("at"));
                out.push(pick_row(
                    &file,
                    "Attached to",
                    anchor_word(s.get("at")),
                    a,
                    anchor_options(s.get("at")),
                    "What it follows. Drop or drag it on a bone on the stage to attach it there.",
                ));
                let mut rp = shape_path.clone();
                rp.push(Seg::Key("radius"));
                out.push(number_row(
                    &file,
                    "Width (radius)",
                    &v,
                    rp,
                    5.,
                    [1., 2000.],
                    r,
                    false,
                    None,
                    "Half its width. Or drag its side handle on the stage.",
                ));
                let mut hp = shape_path.clone();
                hp.push(Seg::Key("height"));
                out.push(number_row(
                    &file,
                    "Height (half)",
                    &v,
                    hp,
                    5.,
                    [1., 2000.],
                    h,
                    false,
                    None,
                    "Half its height. Or drag its top handle on the stage.",
                ));
                offset_rows(&file, &v, &shape_path, &mut out);
                if travel_of(&item).is_some() {
                    let mut tp = shape_path.clone();
                    tp.push(Seg::Key("travel"));
                    let mut sp = tp.clone();
                    sp.push(Seg::Key("speed"));
                    out.push(number_row(
                        &file,
                        "Speed",
                        &v,
                        sp,
                        1.,
                        [0., 200.],
                        12.,
                        false,
                        None,
                        "Units a frame (60 a second). Its window on the timeline is how long it flies.",
                    ));
                    let mut dp = tp.clone();
                    dp.push(Seg::Key("direction"));
                    let d = three(
                        item.get("shape")
                            .and_then(|s| s.get("travel"))
                            .and_then(|t| t.get("direction")),
                    );
                    out.push(pick_row(
                        &file,
                        "Direction",
                        if d.z < 0. {
                            "behind".into()
                        } else if d.y > 0.1 {
                            "up and ahead".into()
                        } else if d.y < -0.1 {
                            "down and ahead".into()
                        } else {
                            "straight ahead".into()
                        },
                        dp,
                        vec![
                            opt(
                                "Straight ahead",
                                "Level, the way Sora faces",
                                json!([0, 0, 1]),
                            ),
                            opt("Up and ahead", "Rising as it goes", json!([0, 0.4, 1])),
                            opt("Down and ahead", "Falling as it goes", json!([0, -0.3, 1])),
                            opt("Behind", "Back the other way", json!([0, 0, -1])),
                        ],
                        "Which way it starts flying, in Sora's facing.",
                    ));
                    let mut hp = tp.clone();
                    hp.push(Seg::Key("homing"));
                    out.push(number_row(
                        &file,
                        "Homing",
                        &v,
                        hp,
                        0.02,
                        [0., 1.],
                        0.,
                        false,
                        None,
                        "How fast it turns toward the locked target (radians a frame; 0 flies straight).",
                    ));
                }
            }
        }
        Track::Effect => {
            let mut fp = at.clone();
            fp.push(Seg::Key("file"));
            let options: Vec<Opt> = parts(k, 0)
                .into_iter()
                .filter_map(|i| {
                    let f = i.value.get("file")?.clone();
                    Some(opt(&i.name, &i.detail, f))
                })
                .collect();
            let file_name = item.get("file").and_then(Value::as_str).unwrap_or("");
            out.push(pick_row(
                &file,
                "Effect",
                effect_name(k, file_name),
                fp,
                options,
                "The game's effect file it plays.",
            ));
            let mut ep = at.clone();
            ep.push(Seg::Key("element"));
            out.push(flow::row(
                "Part",
                item.get("element")
                    .and_then(Value::as_u64)
                    .map_or_else(|| "all of it".into(), |n| n.to_string()),
                "One part of the file by its number (Delete: all of it).",
                Kind::Number {
                    target: flow::key(&file, &ep),
                    step: 1.,
                    range: [0., 1023.],
                    whole: true,
                    base: 0.,
                    clear: true,
                    parent: None,
                },
            ));
            frame_rows(&file, &v, &at, &mut out);
            let mut a = at.clone();
            a.push(Seg::Key("at"));
            out.push(pick_row(
                &file,
                "Attached to",
                anchor_word(item.get("at")),
                a,
                {
                    let mut o = anchor_options(item.get("at"));
                    if let Some(hits) = v.get("hits").and_then(Value::as_array) {
                        for (n, h) in hits.iter().enumerate() {
                            if travel_of(h).is_some() {
                                o.push(opt(
                                    &format!("Hit {} (flying)", n + 1),
                                    "Rides the projectile",
                                    json!(format!("hit {}", n + 1)),
                                ));
                            }
                        }
                    }
                    o
                },
                "What it is attached to. Drop or drag it on a bone on the stage.",
            ));
            let mut sp = at.clone();
            sp.push(Seg::Key("stay"));
            out.push(pick_row(
                &file,
                "While it plays",
                if item.get("stay") == Some(&Value::Bool(true)) {
                    "stays where it started"
                } else {
                    "follows it"
                }
                .into(),
                sp,
                vec![
                    opt(
                        "Follows it",
                        "Moves with the hand, the tip or the bone all along",
                        Value::Null,
                    ),
                    opt(
                        "Stays where it started",
                        "Left where its anchor was at its first frame",
                        json!(true),
                    ),
                ],
                "Whether it moves with what it is attached to for its whole length.",
            ));
            offset_rows(&file, &v, &at, &mut out);
            let mut sp = at.clone();
            sp.push(Seg::Key("scale"));
            out.push(number_row(
                &file,
                "Size",
                &v,
                sp,
                0.1,
                [0.05, 20.],
                1.,
                false,
                None,
                "Times its own size.",
            ));
            let mut tp = at.clone();
            tp.push(Seg::Key("tint"));
            let mut op = tp.clone();
            op.push(Seg::At(3));
            out.push(number_row(
                &file,
                "Opacity",
                &v,
                op,
                0.1,
                [0., 4.],
                1.,
                false,
                Some((tp.clone(), json!([1, 1, 1, 1]))),
                "1 is as drawn. In the test room; the preview draws it as drawn.",
            ));
        }
        Track::Sound => {
            let options: Vec<Opt> = banks()
                .iter()
                .map(|b| {
                    opt(
                        &bank_name(b),
                        &format!("bank {} · {} sounds", b.number, b.sounds),
                        json!({ "file": b.file, "bank": b.number }),
                    )
                })
                .collect();
            let number = item.get("bank").and_then(Value::as_u64).unwrap_or(0) as u16;
            out.push(flow::row(
                "Bank",
                banks()
                    .iter()
                    .find(|b| b.number == number)
                    .map_or_else(|| format!("bank {number}"), bank_name),
                if resident(number) {
                    "Loaded in the test room."
                } else {
                    "Not loaded in the test room: it plays only where its world loads it."
                },
                Kind::Pick {
                    title: "BANK".into(),
                    options,
                    target: Target::MergeAt(file.clone(), at.clone()),
                },
            ));
            let most = banks()
                .iter()
                .find(|b| b.number == number)
                .map_or(999., |b| b.sounds.saturating_sub(1) as f64);
            let mut np = at.clone();
            np.push(Seg::Key("sound"));
            out.push(number_row(
                &file,
                "Sound",
                &v,
                np,
                1.,
                [0., most.clamp(0., 999.)],
                0.,
                true,
                None,
                "Its number in the bank. Play it below.",
            ));
            out.push(flow::row(
                "Play it",
                "",
                "Plays this sound now.",
                Kind::Do(Act::Move(Do::PlaySound(c.index))),
            ));
            frame_rows(&file, &v, &at, &mut out);
            let mut vp = at.clone();
            vp.push(Seg::Key("volume"));
            out.push(number_row(
                &file,
                "Volume",
                &v,
                vp,
                0.1,
                [0., 2.],
                1.,
                false,
                None,
                "Its loudness (1: as the bank has it). With a volume, trim or fade the rewrite's move runner plays it in the test room; the game's own sound trigger has none.",
            ));
            for (label, key, step, range, help) in [
                (
                    "Start from (s)",
                    "start",
                    0.05,
                    [0., 60.],
                    "Seconds cut from the sound's start.",
                ),
                (
                    "Fade in (frames)",
                    "fade_in",
                    1.,
                    [0., 600.],
                    "How long it takes to come up to its volume.",
                ),
                (
                    "Fade out (frames)",
                    "fade_out",
                    1.,
                    [0., 600.],
                    "How long it takes to go quiet before it stops.",
                ),
            ] {
                let mut kp = at.clone();
                kp.push(Seg::Key(key));
                out.push(number_row(
                    &file, label, &v, kp, step, range, 0., false, None, help,
                ));
            }
            let mut cp = at.clone();
            cp.push(Seg::Key("cut"));
            out.push(pick_row(
                &file,
                "Ends",
                if item.get("cut") == Some(&Value::Bool(true)) {
                    "at the clip's end".into()
                } else {
                    "when the sound ends".into()
                },
                cp,
                vec![
                    opt("When the sound ends", "Plays to its own end", Value::Null),
                    opt(
                        "At the clip's end",
                        "Stops (faded) at the clip's last frame",
                        json!(true),
                    ),
                ],
                "Trim its end: drag the clip's right edge on the timeline.",
            ));
        }
        Track::Movement => {
            let mut pp = at.clone();
            pp.push(Seg::Key("push"));
            for (i, label) in [(2, "Forward"), (1, "Up"), (0, "Side")] {
                let mut path = pp.clone();
                path.push(Seg::At(i));
                out.push(number_row(
                    &file,
                    label,
                    &v,
                    path,
                    10.,
                    [-3000., 3000.],
                    0.,
                    false,
                    Some((pp.clone(), json!([0, 0, 0]))),
                    "How far Sora is pushed over the clip, easing out, in his facing.",
                ));
            }
            frame_rows(&file, &v, &at, &mut out);
        }
        Track::Rule => {
            let mut kp = at.clone();
            kp.push(Seg::Key("kind"));
            out.push(pick_row(
                &file,
                "Rule",
                match item.get("kind").and_then(Value::as_str) {
                    Some("invincible") => "I-frames",
                    Some("next_press") => "Combo window",
                    Some("can_act") => "Cancel window",
                    _ => "not set",
                }
                .into(),
                kp,
                vec![
                    opt("I-frames", "Range trigger 27", json!("invincible")),
                    opt(
                        "Combo window",
                        "The combo's next press is taken (11)",
                        json!("next_press"),
                    ),
                    opt(
                        "Cancel window",
                        "Other moves may start (1)",
                        json!("can_act"),
                    ),
                ],
                "A window of the motion's own triggers.",
            ));
            frame_rows(&file, &v, &at, &mut out);
        }
        Track::Camera => {
            let mut kp = at.clone();
            kp.push(Seg::Key("kind"));
            let shake = item.get("kind").and_then(Value::as_str) == Some("shake");
            out.push(pick_row(
                &file,
                "Camera",
                if shake { "shake" } else { "look at target" }.into(),
                kp,
                vec![
                    opt(
                        "Look at target",
                        "Turns to the locked target, then back",
                        json!("look"),
                    ),
                    opt("Shake", "Shakes, fading over the window", json!("shake")),
                ],
                "What the camera does over the window.",
            ));
            if shake {
                let mut sp = at.clone();
                sp.push(Seg::Key("strength"));
                out.push(number_row(
                    &file,
                    "Strength",
                    &v,
                    sp,
                    1.,
                    [0., 200.],
                    10.,
                    false,
                    None,
                    "How far it shakes at first, in units.",
                ));
            }
            frame_rows(&file, &v, &at, &mut out);
        }
        Track::GameMove => {
            let mut lp = at.clone();
            lp.push(Seg::Key("like"));
            let options: Vec<Opt> = k
                .game
                .spells
                .iter()
                .filter(|s| s.tier == 1)
                .map(|s| opt(&s.name, s.like, json!(s.like)))
                .collect();
            out.push(pick_row(
                &file,
                "Spell",
                item.get("like")
                    .and_then(Value::as_str)
                    .unwrap_or("fire")
                    .to_owned(),
                lp,
                options,
                "The game's spell whose own program starts at this clip's first frame.",
            ));
            let mut tp = at.clone();
            tp.push(Seg::Key("tier"));
            out.push(number_row(
                &file,
                "Tier",
                &v,
                tp,
                1.,
                [1., 3.],
                1.,
                true,
                None,
                "Which tier of it (1 Fire, 2 Fira, 3 Firaga).",
            ));
            frame_rows(&file, &v, &at, &mut out);
        }
        Track::Animation => {}
    }
    out.extend(shared_rows(&file, &v, c));
    out.push(delete_row(c));
    out
}

/// The settings every clip has: its own name, a colour tag, switching it
/// off, and a copy of it.
fn shared_rows(file: &Path, v: &Value, c: Clip) -> Vec<Row> {
    let Some(list) = c.track.list() else {
        return Vec::new();
    };
    let item = clip_item(v, c);
    let at = |key: &'static str| vec![Seg::Key(list), Seg::At(c.index), Seg::Key(key)];
    let text = |key: &str| {
        item.and_then(|i| i.get(key))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let mut out = vec![flow::head("THIS CLIP")];
    out.push(flow::row(
        "Name",
        text("label"),
        "A name of your own for this clip, shown on its row.",
        Kind::Text(flow::key(file, &at("label")), 32, false),
    ));
    let mut tags = vec![opt("Its kind's colour", "", Value::Null)];
    tags.extend(TAGS.iter().map(|(name, _)| {
        let mut word = name.to_string();
        if let Some(first) = word.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        opt(&word, "", json!(name))
    }));
    let tag = text("colour");
    out.push(pick_row(
        file,
        "Colour tag",
        if tag.is_empty() {
            "Its kind's colour".into()
        } else {
            tag
        },
        at("colour"),
        tags,
        "A colour of your own for this clip on the timeline.",
    ));
    if can_mute(c.track) {
        let off = is_off(v, c);
        out.push(flow::row(
            if off { "Switch it on" } else { "Switch it off" },
            "",
            "A clip that is off stays on the timeline and does nothing, here and in the game.",
            Kind::Do(Act::Move(Do::Mute(c))),
        ));
    }
    out.push(flow::row(
        "Duplicate",
        "",
        "A copy of it right after it (Ctrl+D).",
        Kind::Do(Act::Move(Do::Duplicate)),
    ));
    out
}

// ---------------------------------------------------------------------------
// Drawing.

pub fn draw(k: &Kit, c: &mut Ctx) {
    let Some(l) = lay(k) else { return };
    let Some((file, make)) = open(k) else { return };
    let v = pages::load(&file);
    let shown = clips(k, &v, make);
    c.fill([0., 0., theme::cw(), theme::ch()], theme::BG, 1.);
    stage(k, c, l.stage, &v, make);
    if let Some(r) = l.tabs {
        tabs(c, r, &file);
    }
    if k.builder.nodes {
        nodes(k, c, l.timeline, &shown, make);
    } else {
        timeline(k, c, l.timeline, &v, make, &shown);
    }
    palette(k, c, l.palette);
    if k.builder.panel > 0.01 {
        inspector(k, c, l.inspector, make, &shown);
    }
    bar(k, c, l.bar, &file, &v, make);
    // The preset being carried, under the mouse.
    if let (Some(cr), Some(at)) = (&k.builder.carry, c.mouse)
        && cr.live
        && let Some(item) = items(k, cr.tab).get(cr.item)
    {
        let w = 190.;
        let r = [at[0] + 12., at[1] + 8., w, 40.];
        c.round(grow(r, 1.), 8., item.track.colour(), 0.9);
        c.round(r, 7., theme::RAISED, 0.96);
        c.round(
            [r[0] + 8., r[1] + 10., 4., 20.],
            2.,
            item.track.colour(),
            1.,
        );
        let name = c.fit(Face::Body, 13., &item.name, w - 28.);
        c.write(
            Face::Body,
            13.,
            [r[0] + 20., r[1] + 4.],
            0.,
            &name,
            theme::INK,
            1.,
        );
        let hint = if inside(l.stage, at) {
            if item.placed {
                "Drop on a bone or the floor"
            } else {
                "Drop to add at the playhead"
            }
        } else if inside(l.timeline, at) {
            "Drop on the timeline"
        } else {
            "Drag onto the stage or the timeline"
        };
        c.write(
            Face::Plain,
            11.,
            [r[0] + 20., r[1] + 22.],
            0.,
            hint,
            theme::SOFT,
            1.,
        );
    }
}

/// The top bar: back to the test room, the ability's name and kind, Play,
/// Loop and speed, Undo and Redo, Save, and Test in game.
fn bar(k: &Kit, c: &mut Ctx, r: Rect, file: &Path, v: &Value, make: Make) {
    c.fill(r, 0x1d1d1f, 1.);
    c.fill([r[0], r[1] + r[3] - 1., r[2], 1.], theme::LINE, 1.);
    let y = r[1] + 10.;
    c.button(
        [8., y, 78., 32.],
        "Back",
        Some(Icon::Undo),
        Btn::Quiet,
        Some(Ui::FlowList),
    );
    // The name (its settings open in the panel) and what kind of move it is.
    let name = pages::title(file);
    let when = |key: &str| {
        v.get("when")
            .and_then(|w| w.get(key))
            .and_then(Value::as_bool)
    };
    let kind = match make {
        Make::Ability => {
            let mut words = match when("air") {
                Some(true) => "Air attack",
                Some(false) => "Ground attack",
                None => "Ground or air attack",
            }
            .to_owned();
            if when("finisher") == Some(true) {
                words.push_str(" · Finisher");
            }
            words
        }
        _ => "Spell".to_owned(),
    };
    let room = (r[2] * 0.24).clamp(120., 300.);
    let name = c.fit(Face::Bold, 15.5, &name, room);
    let nw = c
        .measure(Face::Bold, 15.5, &name)
        .max(c.measure(Face::Plain, 11.5, &kind));
    let nr = [94., r[1] + 6., nw + 20., r[3] - 12.];
    let (hot, _) = c.hit(nr, Ui::Build(Do::Details), 6.);
    if hot || k.builder.details {
        c.round(
            nr,
            6.,
            if k.builder.details {
                theme::SELECT
            } else {
                theme::RAISED
            },
            1.,
        );
    }
    c.write(
        Face::Bold,
        15.5,
        [nr[0] + 10., r[1] + 9.],
        0.,
        &name,
        theme::INK,
        1.,
    );
    c.write(
        Face::Plain,
        11.5,
        [nr[0] + 10., r[1] + 30.],
        0.,
        &kind,
        theme::SOFT,
        1.,
    );
    c.cuts.push((nr, "The ability's own settings".into()));
    // Play, Loop and the speeds, in the middle.
    let p = &k.preview;
    let speeds = [("0.25x", 0u8, 0.25f32), ("0.5x", 1, 0.5), ("1x", 2, 1.)];
    let mid = (r[0] + r[2]) / 2.;
    let mut x = (mid - 150.).max(nr[0] + nr[2] + 16.);
    c.button(
        [x, y, 84., 32.],
        if p.playing { "Pause" } else { "Play" },
        Some(if p.playing { Icon::Stop } else { Icon::Play }),
        Btn::Plain,
        Some(Ui::Build(Do::Play)),
    );
    x += 92.;
    let lw = c.chip_width("Loop") - 6.;
    c.chip(
        [x, y + 4., lw, 24.],
        "Loop",
        k.builder.loop_on,
        Some(Ui::Build(Do::Loop)),
    );
    x += lw + 10.;
    for (word, step, rate) in speeds {
        let w = c.chip_width(word) - 8.;
        c.chip(
            [x, y + 4., w, 24.],
            word,
            (k.builder.rate - rate).abs() < 0.01,
            Some(Ui::Build(Do::RateTo(step))),
        );
        x += w + 4.;
    }
    x += 8.;
    for (word, by, tip) in [
        ("<", -1, "A frame back (Left)"),
        (">", 1, "A frame on (Right)"),
    ] {
        let sr = [x, y + 4., 26., 24.];
        c.chip(sr, word, false, Some(Ui::Build(Do::StepFrame(by))));
        c.cuts.push((sr, tip.into()));
        x += 30.;
    }
    let at = format!("frame {:.0} · {:.2} s", p.tick.floor(), p.tick / FPS);
    let at_w = c.measure(Face::Plain, 12., &at);
    // Undo, Redo, Save and Test in game, on the right.
    let mut rx = r[0] + r[2] - 10.;
    let running = k.run.is_some();
    let (word, act) = if running {
        ("Stop the game", Ui::StopGame)
    } else {
        ("Test in game", Ui::Play)
    };
    let w = c.measure(Face::Body, 14., word) + 52.;
    rx -= w;
    c.button(
        [rx, y, w, 32.],
        word,
        Some(if running { Icon::Stop } else { Icon::Play }),
        Btn::Primary,
        Some(act),
    );
    rx -= 8.;
    let saved = k.saved_at.is_some_and(|(at, _)| k.now - at < 1.2);
    let word = if saved { "Saved" } else { "Save" };
    let w = 76.;
    rx -= w;
    if x + 8. < rx {
        c.button(
            [rx, y, w, 32.],
            word,
            Some(Icon::Check),
            Btn::Quiet,
            Some(Ui::Build(Do::Save)),
        );
    }
    // Where the playhead is, when there is room for it.
    if x + at_w + 180. < rx {
        c.write(
            Face::Plain,
            12.,
            [x + 6., c.mid(y, 32., 12.)],
            0.,
            &at,
            theme::SOFT,
            1.,
        );
    }
    let history = super::HISTORY.lock().map(|h| h.len()).unwrap_or(0);
    rx -= 54.;
    if x + at_w + 20. < rx {
        c.button(
            [rx, y, 50., 32.],
            "Keys",
            None,
            Btn::Quiet,
            Some(Ui::Build(Do::Keys)),
        );
    }
    for (icon, word, act, on) in [
        (Icon::Redo, "Redo (Ctrl+Y)", Ui::Redo, !k.redo.is_empty()),
        (Icon::Undo, "Undo (Ctrl+Z)", Ui::Undo, history > 0),
    ] {
        rx -= 36.;
        if x + 8. < rx {
            c.icon_button([rx, y, 32., 32.], icon, word, false, on.then_some(act));
        }
    }
}

/// The library: Animations, Sounds, VFX and Nodes, a search, and each
/// tab's entries under their groups. An entry is dragged onto the room or
/// the timeline, or clicked to add it at the playhead.
fn palette(k: &Kit, c: &mut Ctx, r: Rect) {
    c.fill(r, theme::BG_LOW, 1.);
    c.fill([r[0] + r[2] - 1., r[1], 1., r[3]], theme::LINE, 1.);
    // The tabs: one segmented row across the panel.
    let y = r[1] + 10.;
    let bar = [r[0] + 8., y, r[2] - 17., 28.];
    c.round(bar, 7., theme::PANEL, 1.);
    let size = 11.5;
    let widths: Vec<f32> = TABS
        .iter()
        .map(|word| c.measure(Face::Body, size, word) + 12.)
        .collect();
    let spare = ((bar[2] - widths.iter().sum::<f32>()) / TABS.len() as f32).max(0.);
    let mut tx = bar[0];
    for (i, word) in TABS.iter().enumerate() {
        let w = widths[i] + spare;
        let tr = [tx + 2., y + 2., w - 4., 24.];
        tx += w;
        let on = k.builder.tab == i as u8;
        let (hot, _) = c.hit(tr, Ui::Build(Do::Tab(i as u8)), 6.);
        let tr = c.pressed(tr, hot, &format!("tab{i}"));
        if on {
            c.round(tr, 5., theme::SELECT, 1.);
        } else if hot {
            c.round(tr, 5., theme::RAISED, 1.);
        }
        let words = c.fit(Face::Body, size, word, tr[2] - 4.);
        c.write(
            Face::Body,
            size,
            [tr[0] + tr[2] / 2., c.mid(tr[1], tr[3], size)],
            0.5,
            &words,
            if on { theme::INK } else { theme::SOFT },
            1.,
        );
    }
    // The search.
    let typing = k
        .typing
        .as_ref()
        .filter(|t| matches!(t.purpose, super::Purpose::Ws(super::Field::BuilderSearch)))
        .map(|t| t.text.as_str());
    c.field(
        [r[0] + 8., y + 38., r[2] - 17., 30.],
        "",
        &k.builder.search,
        "Search",
        typing,
        Ui::Type(super::Field::BuilderSearch),
        false,
    );
    let cards_top = y + 78.;
    let bottom = r[1] + r[3] - 8.;
    let list = items(k, k.builder.tab);
    // The game's effects being sorted: how far it is.
    let cards_top = match super::fx_index::working().filter(|_| k.builder.tab == 2) {
        Some((done, all)) => {
            let words = format!("Sorting the game's effects by look: {done} of {all} files");
            c.para(
                Face::Plain,
                11.5,
                [r[0] + 14., cards_top],
                r[2] - 28.,
                &words,
                theme::SKY,
                2,
            ) + cards_top
                + 6.
        }
        None => cards_top,
    };
    if list.items.is_empty() {
        let words = match k.builder.tab {
            _ if !k.builder.search.trim().is_empty() => "Nothing has those words.",
            0 => "A spell plays its caster's own cast. Animations are for abilities.",
            1 => "Reading the game's sound banks...",
            _ => "Reading the game's files...",
        };
        c.para(
            Face::Plain,
            12.,
            [r[0] + 14., cards_top + 4.],
            r[2] - 28.,
            words,
            theme::FAINT,
            3,
        );
    }
    let first = k.builder.palette_scroll.max(0.);
    let mut drawn = Vec::new();
    let mut at = cards_top - first;
    let mut last_group = String::new();
    for (i, item) in list.items.iter().enumerate() {
        let g = &list.groups[i];
        if *g != last_group {
            if at >= cards_top - 2. && at + GROUP_H <= bottom {
                c.label([r[0] + 14., at + 8.], g);
            }
            at += GROUP_H;
            last_group = g.clone();
        }
        let cr = [r[0] + 8., at, r[2] - 17., CARD_H];
        at += CARD_H + 5.;
        if cr[1] < cards_top - 0.5 || cr[1] + cr[3] > bottom + 0.5 {
            continue;
        }
        drawn.push((cr, i));
        let hot = c.mouse.is_some_and(|m| inside(cr, m)) && k.builder.carry.is_none();
        let taken = k
            .builder
            .carry
            .as_ref()
            .is_some_and(|cr| cr.item == i && cr.live);
        let cr = c.pressed(cr, hot, &format!("card{}:{i}", k.builder.tab));
        c.round(
            cr,
            7.,
            if hot { 0x323236 } else { theme::PANEL },
            if taken { 0.5 } else { 1. },
        );
        c.round(
            [cr[0] + 7., cr[1] + 9., 4., cr[3] - 18.],
            2.,
            item.track.colour(),
            1.,
        );
        let name = c.fit(Face::Body, 13., &item.name, cr[2] - 30.);
        c.write(
            Face::Body,
            13.,
            [cr[0] + 19., cr[1] + 5.],
            0.,
            &name,
            theme::INK,
            1.,
        );
        let line = match (k.builder.tab, item.track) {
            (0, _) => format!("{:.2} s · {}", item.length / FPS, item.detail),
            _ => item.detail.clone(),
        };
        let detail = c.fit(Face::Plain, 11., &line, cr[2] - 30.);
        c.write(
            Face::Plain,
            11.,
            [cr[0] + 19., cr[1] + 24.],
            0.,
            &detail,
            theme::SOFT,
            1.,
        );
        if hot {
            c.icon(
                Icon::Handle,
                [cr[0] + cr[2] - 14., cr[1] + cr[3] / 2.],
                11.,
                theme::FAINT,
                1.,
            );
        }
    }
    if let Ok(mut cards) = CARDS.lock() {
        *cards = drawn;
    }
    let content = at + first - cards_top;
    let view = bottom - cards_top;
    if let Ok(mut span) = LIB_SPAN.lock() {
        *span = (content, view);
    }
    if content > view {
        let track = [r[0] + r[2] - 6., cards_top, 3., view];
        let thumb = (track[3] * track[3] / content).max(20.);
        let at =
            track[1] + (track[3] - thumb) * (first / (content - track[3]).max(1.)).clamp(0., 1.);
        c.round([track[0], at, 3., thumb], 1.5, theme::LINE, 1.);
    }
}

/// A group heading's height in the library.
const GROUP_H: f32 = 26.;
/// The library's list as last drawn: how tall it all is, and how much shows.
static LIB_SPAN: Mutex<(f32, f32)> = Mutex::new((0., 0.));

/// The palette's cards as last drawn: where each is and its place.
static CARDS: Mutex<Vec<(Rect, usize)>> = Mutex::new(Vec::new());

fn card_at(_k: &Kit, _r: Rect, at: [f32; 2]) -> Option<usize> {
    CARDS
        .lock()
        .ok()?
        .iter()
        .find(|(r, _)| inside(*r, at))
        .map(|(_, i)| *i)
}

/// The stage's drawing stays inside the stage: points are kept to it.
static CLIP: Mutex<Option<Rect>> = Mutex::new(None);

fn kept(p: [f32; 2]) -> [f32; 2] {
    match CLIP.lock().ok().and_then(|c| *c) {
        Some(r) => [p[0].clamp(r[0], r[0] + r[2]), p[1].clamp(r[1], r[1] + r[3])],
        None => p,
    }
}

fn shown_in_clip(p: [f32; 2]) -> bool {
    CLIP.lock()
        .ok()
        .and_then(|c| *c)
        .is_none_or(|r| inside(r, p))
}

/// An ellipse's outline (`rx` across, `ry` up and down).
fn ellipse(c: &mut Ctx, at: [f32; 2], rx: f32, ry: f32, width: f32, colour: u32, alpha: f32) {
    let n = 40;
    let pt = |i: usize| {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        [at[0] + rx * a.cos(), at[1] + ry * a.sin()]
    };
    for i in 0..n {
        let (a, b) = (pt(i), pt(i + 1));
        if shown_in_clip(a) && shown_in_clip(b) {
            c.line(a, b, width, rgba(colour, alpha));
        }
    }
}

fn disc(c: &mut Ctx, at: [f32; 2], rx: f32, ry: f32, colour: u32, alpha: f32) {
    let n = 40;
    let pt = |i: usize| {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        kept([at[0] + rx * a.cos(), at[1] + ry * a.sin()])
    };
    let centre = kept(at);
    for i in 0..n {
        c.tri([centre, pt(i), pt(i + 1)], rgba(colour, alpha));
    }
}

/// A hitbox's shape on the stage: centre and half sizes on the picture.
fn hit_shape(k: &Kit, cam: &Cam, item: &Value) -> Option<([f32; 2], f32, f32, Vec3)> {
    let s = item.get("shape").filter(|s| s.is_object())?;
    let centre = placed_at(k, item, Track::Hitbox)?;
    let (at, _) = cam.screen(centre)?;
    let r = s.get("radius").and_then(Value::as_f64).unwrap_or(40.) as f32;
    let h = s
        .get("height")
        .and_then(Value::as_f64)
        .unwrap_or(f64::from(r)) as f32;
    let u = cam.units(centre);
    Some((at, r / u, h / u, centre))
}

fn stage(k: &Kit, c: &mut Ctx, r: Rect, v: &Value, make: Make) {
    c.panel(r, theme::BG_LOW);
    let (pic, cam) = picture(k, r);
    let p = &k.preview;
    if let (Some(sheet), true) = (p.sheet, p.status.is_empty()) {
        c.picture(grow(r, -1.), sheet, p.size);
        super::preview::shown_at(grow(r, -1.), c.px);
    } else {
        let words = if p.status.is_empty() {
            "Setting the stage..."
        } else {
            p.status.as_str()
        };
        c.para(
            Face::Plain,
            13.,
            [r[0] + 16., r[1] + 16.],
            r[2] - 32.,
            words,
            theme::SOFT,
            3,
        );
    }
    let carrying = k.builder.carry.as_ref().filter(|cr| cr.live);
    let over = c.mouse.is_some_and(|m| inside(r, m));
    if let Some(cr) = carrying
        && let Some(item) = items(k, cr.tab).get(cr.item)
    {
        // The drop target lights up.
        let colour = item.track.colour();
        let a = if over { 0.9 } else { 0.35 };
        for edge in [
            [r[0], r[1], r[2], 2.],
            [r[0], r[1] + r[3] - 2., r[2], 2.],
            [r[0], r[1], 2., r[3]],
            [r[0] + r[2] - 2., r[1], 2., r[3]],
        ] {
            c.fill(edge, colour, a);
        }
    }
    let reset = [r[0] + r[2] - 104., r[1] + 30., 92., 22.];
    c.chip(reset, "Reset view", false, Some(Ui::Build(Do::ResetView)));
    let Some(cam) = cam else { return };
    if let Ok(mut clip) = CLIP.lock() {
        *clip = Some(grow(r, -2.));
    }
    stage_marks(k, c, r, pic, &cam, v, make);
    if let Ok(mut clip) = CLIP.lock() {
        *clip = None;
    }
}

fn stage_marks(k: &Kit, c: &mut Ctx, r: Rect, pic: Rect, cam: &Cam, v: &Value, make: Make) {
    let cam = *cam;
    let p = &k.preview;
    let carrying = k.builder.carry.as_ref().filter(|cr| cr.live);
    // The dummy's name under it.
    if let Some((at, _)) = cam.screen(super::preview::DUMMY_AT) {
        c.write(
            Face::Plain,
            11.5,
            [at[0], at[1] + 6.],
            0.5,
            "Target",
            theme::FAINT,
            1.,
        );
    }
    let tick = p.tick;
    let sel = &k.builder.sel;
    // Bones to drop on while a placed preset is carried or a placed clip
    // is dragged.
    let placing = carrying
        .is_some_and(|cr| items(k, cr.tab).get(cr.item).is_some_and(|i| i.placed))
        || matches!(k.builder.drag, Some(Drag::Stage(StageDrag::Move { .. })));
    if placing && let Some(m) = c.mouse.filter(|m| inside(pic, *m)) {
        let near = snap_bone(k, &cam, m, 18.);
        for (i, b) in p.bones.iter().enumerate() {
            if let Some((at, _)) = cam.screen(*b).filter(|(s, _)| shown_in_clip(*s)) {
                let hand = Some(i) == p.hand_bone;
                c.round(
                    [at[0] - 2., at[1] - 2., 4., 4.],
                    2.,
                    if hand { theme::SKY } else { theme::SOFT },
                    0.55,
                );
            }
        }
        if let Some(tip) = p.tip
            && let Some((at, _)) = cam.screen(tip)
        {
            c.round([at[0] - 3., at[1] - 3., 6., 6.], 3., theme::SKY, 0.8);
        }
        if let Some((word, b)) = near
            && let Some((at, _)) = cam.screen(b)
        {
            ellipse(c, at, 9., 9., 2., theme::INK, 0.95);
            let words = match &word {
                Value::String(s) if s == "hand" => "Keyblade hand".to_owned(),
                Value::String(s) if s == "tip" => "Blade tip".to_owned(),
                other => format!("Bone {other}"),
            };
            let w = c.measure(Face::Body, 12., &words) + 14.;
            let tag = [at[0] - w / 2., at[1] - 32., w, 20.];
            c.round(tag, 5., 0x111113, 0.92);
            c.write(
                Face::Body,
                12.,
                [at[0], tag[1] + 2.],
                0.5,
                &words,
                theme::INK,
                1.,
            );
        } else if let Some(fl) = cam.floor(m)
            && let Some((at, _)) = cam.screen(fl)
        {
            ellipse(c, at, 12., 4., 1.5, theme::SOFT, 0.8);
        }
    }
    // Hitboxes: their shapes, filled while they hit at the playhead.
    let live = |clip: Clip, item: &Value| -> Value {
        match &k.builder.live {
            Some((c, v)) if *c == clip => v.clone(),
            _ => item.clone(),
        }
    };
    if let Some(hits) = v.get("hits").and_then(Value::as_array) {
        for (i, item) in hits.iter().enumerate() {
            let clip = Clip {
                track: Track::Hitbox,
                index: i,
            };
            let item = &live(clip, item);
            let f = frames_of(item).unwrap_or([0., 0.]);
            let live = tick >= f[0] && tick <= f[1] + 1.;
            let chosen = sel.contains(&clip);
            let colour = Track::Hitbox.colour();
            // A flying hit's path: a line a step a frame, a dot every
            // tenth of a second, an arrow head at its end.
            if let Some((_, path)) = shot(k, item, i, tick) {
                let pts: Vec<[f32; 2]> = path
                    .iter()
                    .filter_map(|p| cam.screen(*p).map(|s| s.0))
                    .collect();
                let alpha = if chosen { 0.9 } else { 0.5 };
                for (j, w) in pts.windows(2).enumerate() {
                    if shown_in_clip(w[0]) && shown_in_clip(w[1]) {
                        c.line(w[0], w[1], 1.5, rgba(colour, alpha));
                    }
                    if j % 6 == 0 && shown_in_clip(w[0]) {
                        c.round([w[0][0] - 1.5, w[0][1] - 1.5, 3., 3.], 1.5, colour, alpha);
                    }
                }
                if let [.., a, b] = pts[..] {
                    let d = [b[0] - a[0], b[1] - a[1]];
                    let l = d[0].hypot(d[1]).max(1e-3);
                    let (ux, uy) = (d[0] / l * 8., d[1] / l * 8.);
                    for side in [-1., 1.] {
                        let tip = [b[0] - ux - uy * 0.6 * side, b[1] - uy + ux * 0.6 * side];
                        if shown_in_clip(b) && shown_in_clip(tip) {
                            c.line(b, tip, 1.5, rgba(colour, alpha));
                        }
                    }
                }
            }
            match hit_shape(k, &cam, item) {
                Some((at, rx, ry, _)) => {
                    if live {
                        disc(c, at, rx, ry, colour, 0.22);
                    }
                    ellipse(
                        c,
                        at,
                        rx,
                        ry,
                        if chosen { 2. } else { 1.4 },
                        colour,
                        if chosen || live { 0.95 } else { 0.5 },
                    );
                    // Its middle line, so it reads as a volume.
                    ellipse(
                        c,
                        at,
                        rx,
                        ry * 0.22,
                        1.,
                        colour,
                        if chosen { 0.6 } else { 0.25 },
                    );
                    if chosen {
                        for h in [[at[0] + rx, at[1]], [at[0], at[1] - ry]] {
                            if !shown_in_clip(h) {
                                continue;
                            }
                            let hr = [h[0] - 5., h[1] - 5., 10., 10.];
                            c.round(grow(hr, 1.), 3., 0x111113, 0.9);
                            c.round(hr, 2.5, theme::INK, 1.);
                        }
                        // The size while a handle is held.
                        if matches!(k.builder.drag, Some(Drag::Stage(StageDrag::Resize { .. })))
                            && let Some(s) = item.get("shape")
                        {
                            let words = format!(
                                "{:.0} wide · {:.0} tall",
                                s.get("radius").and_then(Value::as_f64).unwrap_or(0.) * 2.,
                                s.get("height").and_then(Value::as_f64).unwrap_or(0.) * 2.
                            );
                            let w = c.measure(Face::Body, 12., &words) + 14.;
                            let tag = kept([at[0] - w / 2., at[1] - ry - 30.]);
                            let tag = [tag[0], tag[1], w, 20.];
                            c.round(tag, 5., 0x111113, 0.92);
                            c.write(
                                Face::Body,
                                12.,
                                [tag[0] + w / 2., tag[1] + 2.],
                                0.5,
                                &words,
                                theme::INK,
                                1.,
                            );
                        }
                    }
                }
                None if live || chosen => {
                    // A Keyblade hit: the blade from hand to tip.
                    let hand = p.hand_bone.and_then(|b| p.bones.get(b).copied());
                    if let (Some(hand), Some(tip)) = (hand, p.tip)
                        && let (Some((a, _)), Some((b, _))) = (cam.screen(hand), cam.screen(tip))
                        && shown_in_clip(a)
                        && shown_in_clip(b)
                    {
                        c.line(
                            a,
                            b,
                            if live { 9. } else { 5. },
                            rgba(colour, if live { 0.45 } else { 0.25 }),
                        );
                    }
                }
                None => {}
            }
        }
    }
    // Effects: a mark where each starts; the chosen one is named.
    if let Some(fx) = v.get("effects").and_then(Value::as_array) {
        for (i, item) in fx.iter().enumerate() {
            let clip = Clip {
                track: Track::Effect,
                index: i,
            };
            let item = &live(clip, item);
            let Some(p3) = placed_at(k, item, Track::Effect) else {
                continue;
            };
            let Some((at, _)) = cam.screen(p3) else {
                continue;
            };
            let chosen = sel.contains(&clip);
            let colour = Track::Effect.colour();
            let s = if chosen { 7. } else { 5. };
            let pts = [
                [at[0], at[1] - s],
                [at[0] + s, at[1]],
                [at[0], at[1] + s],
                [at[0] - s, at[1]],
            ];
            c.tri(
                [pts[0], pts[1], pts[2]],
                rgba(colour, if chosen { 1. } else { 0.75 }),
            );
            c.tri(
                [pts[0], pts[2], pts[3]],
                rgba(colour, if chosen { 1. } else { 0.75 }),
            );
            if chosen {
                ellipse(c, at, s + 5., s + 5., 1.5, colour, 0.8);
                let words = effect_name(k, item.get("file").and_then(Value::as_str).unwrap_or(""));
                let w = c.measure(Face::Body, 12., &words) + 14.;
                let tag = [at[0] - w / 2., at[1] - s - 30., w, 20.];
                c.round(tag, 5., 0x111113, 0.9);
                c.write(
                    Face::Body,
                    12.,
                    [at[0], tag[1] + 2.],
                    0.5,
                    &words,
                    theme::INK,
                    1.,
                );
            }
        }
    }
    // What the stage takes.
    let (ok, _) = reach(make, Track::Effect);
    let help = if ok {
        "Drag to turn · wheel to zoom · drag a shape to move it"
    } else {
        "Drag to turn · wheel to zoom · effects, hits and sounds of a spell are preview only"
    };
    c.write(
        Face::Plain,
        11.5,
        [r[0] + r[2] - 12., r[1] + 10.],
        1.,
        help,
        theme::FAINT,
        1.,
    );
    let rate = match k.builder.rate {
        x if x > 0.75 => "",
        x if x > 0.375 => " · half speed",
        _ => " · quarter speed",
    };
    let words = format!("{:.0} / {:.0}{rate}", tick.floor(), p.ticks);
    c.write(
        Face::Plain,
        11.5,
        [r[0] + 12., r[1] + 10.],
        0.,
        &words,
        theme::SOFT,
        1.,
    );
}

fn timeline(k: &Kit, c: &mut Ctx, r: Rect, v: &Value, make: Make, shown: &[Shown]) {
    c.panel(r, theme::BG_LOW);
    header(k, c, r, make);
    let g = geo(k, r, v, make);
    let lanes_bottom = g.bottom;
    // The ruler: seconds, with marks every so many frames.
    let ppf = g.px_per_frame();
    let step = [1., 2., 5., 10., 15., 30., 60., 120., 300., 600.]
        .into_iter()
        .find(|s| s * ppf >= 54.)
        .unwrap_or(600.);
    let mut f = (g.first / step).floor() * step;
    while f <= g.first + g.span {
        let x = g.x(f);
        if x >= g.lanes_x - 0.5 {
            c.fill([x, g.ruler_y + 12., 1., RULER - 12.], theme::LINE, 1.);
            let words = if step >= 15. {
                format!("{:.2} s", f / FPS)
            } else {
                format!("{f:.0}")
            };
            c.write(
                Face::Plain,
                10.5,
                [x + 3., g.ruler_y + 2.],
                0.,
                &words,
                theme::FAINT,
                1.,
            );
            c.fill(
                [x, g.lane_y, 1., lanes_bottom - g.lane_y],
                theme::LINE,
                0.35,
            );
        }
        f += step;
    }
    // The rows: a clip each, its name on the left (a click chooses it), an
    // eye to switch it off.
    let carrying = k
        .builder
        .carry
        .as_ref()
        .filter(|cr| cr.live)
        .and_then(|cr| items(k, cr.tab).get(cr.item).map(|i| i.track));
    if let Some(track) = carrying {
        c.fill(
            [g.lanes_x, g.lane_y, g.lanes_w, lanes_bottom - g.lane_y],
            track.colour(),
            0.07,
        );
    }
    for (i, s) in shown.iter().enumerate() {
        if !g.shows(i) {
            continue;
        }
        let y = g.row(i);
        let track = s.clip.track;
        let (ok, why) = reach(make, track);
        let off = is_off(v, s.clip);
        let chosen = k.builder.sel.contains(&s.clip);
        c.fill([r[0] + 1., y, r[2] - 2., 1.], theme::LINE, 0.6);
        if chosen {
            c.fill(
                [r[0] + 1., y + 1., LABEL_W - 2., g.lane_h - 1.],
                theme::SELECT,
                0.7,
            );
        }
        c.round(
            [r[0] + 12., y + (g.lane_h - 10.) / 2., 10., 10.],
            3.,
            colour_of(v, s.clip),
            if ok && !off { 1. } else { 0.4 },
        );
        let words = if track == Track::Animation {
            "Animation".to_owned()
        } else {
            s.name.clone()
        };
        let room = LABEL_W - if can_mute(track) { 58. } else { 36. };
        let words = c.fit(Face::Body, 12.5, &words, room);
        c.write(
            Face::Body,
            12.5,
            [r[0] + 28., c.mid(y, g.lane_h, 12.5)],
            0.,
            &words,
            if off {
                theme::FAINT
            } else if chosen {
                theme::INK
            } else {
                theme::SOFT
            },
            1.,
        );
        if can_mute(track) {
            let eye = [r[0] + LABEL_W - 28., y + 3., 22., g.lane_h - 6.];
            let (hot, _) = c.hit(eye, Ui::Build(Do::Mute(s.clip)), 5.);
            if hot {
                c.round(eye, 5., theme::RAISED, 1.);
            }
            c.icon(
                Icon::Eye,
                [eye[0] + 11., eye[1] + eye[3] / 2.],
                11.,
                if off { theme::FAINT } else { theme::SOFT },
                if off { 0.45 } else { 1. },
            );
            c.cuts.push((
                eye,
                if off {
                    "Switched off: click to switch it on".into()
                } else {
                    "Switch it off (it stays here and does nothing)".into()
                },
            ));
        }
        c.cuts
            .push(([r[0] + 8., y, LABEL_W - 40., g.lane_h], why.into()));
    }
    if shown.len() <= 1 && g.bottom - g.row(1) > 40. {
        c.para(
            Face::Plain,
            12.5,
            [g.lanes_x + 12., g.row(1) + 12.],
            (g.lanes_w - 24.).min(560.),
            "Drag a hitbox, an effect or a sound from the library onto the timeline, or click one to add it at the playhead. The Presets tab has ready-made moves to start from.",
            theme::FAINT,
            3,
        );
    }
    // The clips.
    let now = k.now;
    let drag = match &k.builder.drag {
        Some(Drag::Clips(d)) => Some(d),
        _ => None,
    };
    let view_from_zero = g.first <= 0.5;
    let mark = open(k).and_then(|(file, _)| marked(k, &file));
    let mut mark_at: Option<Rect> = None;
    for (i, s) in shown.iter().enumerate() {
        if !g.shows(i) {
            continue;
        }
        let mut f = s.frames;
        if let Some(d) = drag
            && let Some((_, from)) = d.from.iter().find(|(c, _)| *c == s.clip)
        {
            f = dragged(d, *from, k);
        }
        if let Some((_, off, at)) = k.builder.settle.iter().find(|(c, ..)| *c == s.clip)
            && now - at < SETTLE
        {
            let t = theme::ease_out((now - at) / SETTLE);
            f = [f[0] + off * (1. - t), f[1] + off * (1. - t)];
        }
        let inner = g.lane_h - 7.;
        let y = g.row(i) + 4.;
        // A clip held past the start shows how far it is pulled (it
        // resists, and settles back at 0 when let go).
        let pulled = f[0] < 0. && view_from_zero;
        let (x0, x1) = (
            if pulled {
                g.x(f[0]).max(g.lanes_x - 14.)
            } else {
                g.x(f[0]).max(g.lanes_x)
            },
            g.x(f[1]).min(g.lanes_x + g.lanes_w),
        );
        if x1 < g.lanes_x || x0 > g.lanes_x + g.lanes_w {
            continue;
        }
        let cr = [x0, y, (x1 - x0).max(6.), inner];
        let chosen = k.builder.sel.contains(&s.clip);
        let colour = colour_of(v, s.clip);
        let off = is_off(v, s.clip);
        let hot = c.mouse.is_some_and(|m| inside(cr, m));
        let only = preview_only(v, make, s.clip);
        c.round(
            cr,
            5.,
            colour,
            if chosen {
                0.92
            } else if hot {
                0.62
            } else if off {
                0.16
            } else if only.is_some() {
                0.28
            } else {
                0.48
            },
        );
        if mark
            .as_ref()
            .is_some_and(|m| m.0 == s.clip.track && m.1 == Some(s.clip.index))
        {
            mark_at = Some(cr);
        }
        if let Some(why) = only {
            c.cuts.push((cr, why));
        }
        if chosen {
            c.round([cr[0], cr[1] + cr[3] - 2., cr[2], 2.], 1., theme::INK, 0.9);
        }
        if (hot || chosen)
            && cr[2] > 22.
            && (s.clip.track != Track::Animation || make == Make::Ability)
        {
            for x in [cr[0] + 2., cr[0] + cr[2] - 5.] {
                if s.clip.track == Track::Animation && x < cr[0] + 4. {
                    continue;
                }
                c.round([x, cr[1] + 4., 3., cr[3] - 8.], 1.5, 0x111113, 0.55);
            }
        }
        let ink = if chosen { 0x111113 } else { theme::INK };
        let words = if s.detail.is_empty() || cr[2] < 120. {
            s.name.clone()
        } else {
            format!("{} · {}", s.name, s.detail)
        };
        if cr[2] > 26. && cr[3] >= 9. {
            let size = if cr[3] < 15. { 10. } else { 11.5 };
            let words = c.fit(Face::Body, size, &words, cr[2] - 14.);
            c.write(
                Face::Body,
                size,
                [cr[0] + 8., c.mid(cr[1], cr[3], size)],
                0.,
                &words,
                ink,
                1.,
            );
        }
    }
    // The clip the check found a problem in: outlined, with what to change
    // beside it (all of it on hover and in the inspector).
    if let Some((track, _, words)) = &mark {
        let _ = track;
        let cr = mark_at.unwrap_or([g.lanes_x, g.lane_y + 4., 6., g.lane_h - 8.]);
        let edge = 1.5;
        for r in [
            [cr[0] - edge, cr[1] - edge, cr[2] + 2. * edge, edge],
            [cr[0] - edge, cr[1] + cr[3], cr[2] + 2. * edge, edge],
            [cr[0] - edge, cr[1], edge, cr[3]],
            [cr[0] + cr[2], cr[1], edge, cr[3]],
        ] {
            c.fill(r, theme::WARN, 1.);
        }
        let size = 11.5;
        let room = (g.lanes_x + g.lanes_w - cr[0] - 8.).max(160.);
        let text = c.fit(Face::Body, size, words, room.min(560.) - 30.);
        let w = c.measure(Face::Body, size, &text) + 30.;
        let x = cr[0].min(g.lanes_x + g.lanes_w - w).max(g.lanes_x);
        let below = cr[1] + cr[3] + 3.;
        let y = if below + 20. <= lanes_bottom {
            below
        } else {
            cr[1] - 23.
        };
        let tip = [x, y, w, 20.];
        c.round(grow(tip, 1.), 6., theme::WARN, 1.);
        c.round(tip, 5., theme::BG, 0.97);
        c.icon(Icon::Warn, [x + 11., y + 10.], 9., theme::WARN, 1.);
        c.write(
            Face::Body,
            size,
            [x + 22., c.mid(y, 20., size)],
            0.,
            &text,
            theme::INK,
            1.,
        );
        c.cuts.push((tip, words.clone()));
        c.cuts.push((cr, words.clone()));
    }
    // The box being drawn to choose with.
    if let (Some(Drag::Marquee { from, .. }), Some(at)) = (&k.builder.drag, c.mouse) {
        let x0 = from[0].min(at[0]).max(g.lanes_x);
        let x1 = from[0].max(at[0]).min(g.lanes_x + g.lanes_w);
        let y0 = from[1].min(at[1]).max(g.lane_y);
        let y1 = from[1].max(at[1]).min(lanes_bottom);
        if x1 > x0 && y1 > y0 {
            let bx = [x0, y0, x1 - x0, y1 - y0];
            c.fill(bx, theme::SKY, 0.12);
            for edge in [
                [x0, y0, bx[2], 1.],
                [x0, y1 - 1., bx[2], 1.],
                [x0, y0, 1., bx[3]],
                [x1 - 1., y0, 1., bx[3]],
            ] {
                c.fill(edge, theme::SKY, 0.8);
            }
        }
    }
    // A snap: a short guide on the frame it took.
    if let Some((f, at)) = k.builder.snapped
        && now - at < 0.2
    {
        let x = g.x(f);
        let a = 1. - (now - at) / 0.2;
        c.fill(
            [x - 0.5, g.lane_y, 1.5, lanes_bottom - g.lane_y],
            theme::INK,
            0.55 * a,
        );
    }
    // The playhead.
    let x = g.x(k.preview.tick);
    if x >= g.lanes_x - 1. && x <= g.lanes_x + g.lanes_w + 1. {
        c.fill(
            [x - 1., g.ruler_y + 4., 2., lanes_bottom - g.ruler_y - 4.],
            theme::SKY,
            1.,
        );
        c.tri(
            [
                [x - 6., g.ruler_y + 2.],
                [x + 6., g.ruler_y + 2.],
                [x, g.ruler_y + 10.],
            ],
            rgba(theme::SKY, 1.),
        );
    }
}

/// The frames a dragged clip shows: moved, or one end trimmed; past the
/// timeline's start it resists instead of stopping.
fn dragged(d: &ClipDrag, from: [f32; 2], _k: &Kit) -> [f32; 2] {
    let resist = |x: f32| if x >= 0. { x } else { -(-x * 6.) / (6. + -x) };
    match d.part {
        0 => [resist((from[0] + d.delta).min(from[1] - 1.)), from[1]],
        1 => [from[0], (from[1] + d.delta).max(from[0] + 1.)],
        _ => {
            let start = from[0] + d.delta;
            let shown = resist(start);
            [shown, shown + (from[1] - from[0])]
        }
    }
}

fn header(k: &Kit, c: &mut Ctx, r: Rect, make: Make) {
    let y = r[1] + 6.;
    let p = &k.preview;
    let x = r[0] + 12.;
    // The two views and the code, on the right.
    let mut rx = r[0] + r[2] - 8.;
    for (label, d) in [("Paste code", Do::PasteCode), ("Copy code", Do::CopyCode)] {
        let w = c.measure(Face::Body, 14., label) + 22.;
        rx -= w;
        c.button([rx, y, w, 28.], label, None, Btn::Quiet, Some(Ui::Build(d)));
        rx -= 4.;
    }
    rx -= 8.;
    for (label, on) in [("Nodes", true), ("Timeline", false)] {
        let w = c.chip_width(label) - 6.;
        rx -= w;
        c.chip(
            [rx, y + 2., w, 24.],
            label,
            k.builder.nodes == on,
            Some(Ui::Build(Do::Nodes(on))),
        );
        rx -= 4.;
    }
    if !k.builder.nodes {
        let w = c.chip_width("Fit") - 6.;
        rx -= w + 6.;
        c.chip(
            [rx, y + 2., w, 24.],
            "Fit",
            k.builder.view.is_none(),
            Some(Ui::Build(Do::Fit)),
        );
        for (word, by, tip) in [("+", 1, "Zoom in"), ("-", -1, "Zoom out")] {
            rx -= 30.;
            let zr = [rx, y + 2., 26., 24.];
            c.chip(zr, word, false, Some(Ui::Build(Do::Zoom(by))));
            c.cuts.push((zr, tip.into()));
        }
    }
    // Where the playhead is, when there is room between the two groups.
    let secs = format!("{:.2} s · frame {:.0}", p.tick / FPS, p.tick.floor());
    if x + c.measure(Face::Plain, 12., &secs) + 12. < rx {
        c.write(
            Face::Plain,
            12.,
            [x, c.mid(y, 28., 12.)],
            0.,
            &secs,
            theme::SOFT,
            1.,
        );
    }
    let _ = make;
}

/// The move as an ordered list of nodes: each clip by its start, with the
/// waits between them.
fn nodes(k: &Kit, c: &mut Ctx, r: Rect, shown: &[Shown], make: Make) {
    c.panel(r, theme::BG_LOW);
    header(k, c, r, make);
    let mut order: Vec<&Shown> = shown.iter().collect();
    order.sort_by(|a, b| {
        a.frames[0].total_cmp(&b.frames[0]).then(
            TRACKS
                .iter()
                .position(|t| *t == a.clip.track)
                .cmp(&TRACKS.iter().position(|t| *t == b.clip.track)),
        )
    });
    let left = r[0] + 14.;
    let right = r[0] + r[2] - 14.;
    let h = 76.;
    let w = 156.;
    let row_step = h + 14.;
    let mut top = r[1] + T_HEAD + 10. - k.builder.node_scroll;
    let mut x = left;
    let mut last = 0.;
    let shown_y = |y: f32| y >= r[1] + T_HEAD + 2. && y + h <= r[1] + r[3] - 4.;
    let count = order.len();
    for (n, s) in order.into_iter().enumerate() {
        let wait = s.frames[0] - last;
        if wait >= 1. {
            let words = format!("Wait {:.2} s", wait / FPS);
            let ww = c.measure(Face::Plain, 11.5, &words) + 18.;
            if x + ww > right {
                x = left;
                top += row_step;
            }
            let pr = [x, top + h / 2. - 12., ww, 24.];
            if shown_y(top) {
                c.round(pr, 12., theme::RAISED, 1.);
                c.write(
                    Face::Plain,
                    11.5,
                    [pr[0] + ww / 2., c.mid(pr[1], 24., 11.5)],
                    0.5,
                    &words,
                    theme::SOFT,
                    1.,
                );
                c.icon(
                    Icon::Right,
                    [pr[0] + ww + 9., top + h / 2.],
                    8.,
                    theme::FAINT,
                    1.,
                );
            }
            x += ww + 18.;
            last = s.frames[0];
        }
        if x + w > right {
            x = left;
            top += row_step;
        }
        let cr = [x, top, w, h];
        if shown_y(top) {
            let chosen = k.builder.sel.contains(&s.clip);
            let hot = c.mouse.is_some_and(|m| inside(cr, m));
            let cr = c.pressed(cr, hot, &format!("node{:?}{}", s.clip.track, s.clip.index));
            c.round(
                cr,
                8.,
                if chosen {
                    theme::SELECT
                } else if hot {
                    0x323236
                } else {
                    theme::PANEL
                },
                1.,
            );
            c.round([cr[0], cr[1], cr[2], 4.], 2., s.clip.track.colour(), 1.);
            c.icon(
                s.clip.track.icon(),
                [cr[0] + 18., cr[1] + 22.],
                12.,
                s.clip.track.colour(),
                1.,
            );
            c.write(
                Face::Bold,
                12.5,
                [cr[0] + 32., cr[1] + 13.],
                0.,
                s.clip.track.one(),
                theme::INK,
                1.,
            );
            let name = c.fit(Face::Plain, 12., &s.name, cr[2] - 22.);
            c.write(
                Face::Plain,
                12.,
                [cr[0] + 12., cr[1] + 36.],
                0.,
                &name,
                theme::SOFT,
                1.,
            );
            if cr[3] >= 76. {
                let line = if s.detail.is_empty() {
                    format!("frames {:.0}-{:.0}", s.frames[0], s.frames[1])
                } else {
                    format!("{} · {:.0}-{:.0}", s.detail, s.frames[0], s.frames[1])
                };
                let line = c.fit(Face::Plain, 11., &line, cr[2] - 22.);
                c.write(
                    Face::Plain,
                    11.,
                    [cr[0] + 12., cr[1] + 56.],
                    0.,
                    &line,
                    theme::FAINT,
                    1.,
                );
            }
            c.hit(cr, Ui::Build(Do::Select(Some(s.clip))), 8.);
        }
        x += w;
        if n + 1 < count && shown_y(top) {
            c.icon(Icon::Right, [x + 9., top + h / 2.], 8., theme::FAINT, 1.);
        }
        x += 18.;
    }
}

fn inspector(k: &Kit, c: &mut Ctx, r: Rect, make: Make, shown: &[Shown]) {
    c.panel(r, theme::BG_LOW);
    let sel = k.builder.sel.first().copied();
    let track = sel.map_or(Track::Animation, |s| s.track);
    let title = match sel.and_then(|s| shown.iter().find(|x| x.clip == s)) {
        Some(s) if s.clip.track != Track::Animation => s.name.clone(),
        Some(_) if make == Make::Ability => "Animation".into(),
        _ => match make {
            Make::Ability => "Ability settings".into(),
            _ => "Spell settings".into(),
        },
    };
    c.round(
        [r[0] + 1., r[1] + 1., r[2] - 2., 4.],
        2.,
        track.colour(),
        1.,
    );
    c.icon(
        track.icon(),
        [r[0] + 22., r[1] + 26.],
        13.,
        track.colour(),
        1.,
    );
    let close = [r[0] + r[2] - 34., r[1] + 12., 24., 24.];
    let (hot, _) = c.hit(close, Ui::Build(Do::ClosePanel), 6.);
    if hot {
        c.round(close, 6., theme::RAISED, 1.);
    }
    c.icon(
        Icon::Close,
        [close[0] + 12., close[1] + 12.],
        10.,
        theme::SOFT,
        1.,
    );
    let t = c.fit(Face::Bold, 15., &title, r[2] - 84.);
    c.write(
        Face::Bold,
        15.,
        [r[0] + 38., r[1] + 16.],
        0.,
        &t,
        theme::INK,
        1.,
    );
    let (ok, why) = reach(make, track);
    let (mut icon, mut colour) = if ok {
        (Icon::Check, theme::GOOD)
    } else {
        (Icon::Info, theme::WARN)
    };
    let mut why = why.to_owned();
    let v = open(k).map(|(file, _)| (pages::load(&file), file));
    let mark = v.as_ref().and_then(|(_, file)| marked(k, file));
    if let Some((_, _, words)) = mark.filter(|m| match sel {
        Some(s) => m.0 == s.track && m.1 == Some(s.index),
        None => m.1.is_none() || m.0 == Track::Animation,
    }) {
        (icon, colour, why) = (Icon::Warn, theme::WARN, words);
    } else if let Some(only) = sel
        .zip(v.as_ref())
        .and_then(|(s, (v, _))| preview_only(v, make, s))
    {
        (icon, colour, why) = (Icon::Info, theme::WARN, only);
    }
    c.icon(icon, [r[0] + 20., r[1] + 52.], 10., colour, 1.);
    let line_h = c.para(
        Face::Plain,
        11.5,
        [r[0] + 32., r[1] + 44.],
        r[2] - 44.,
        &why,
        colour,
        4,
    );
    let top = r[1] + 50. + line_h + 8.;
    let row_h = 34.;
    let bottom = r[1] + r[3] - 8.;
    let fits = ((bottom - top) / row_h).max(1.) as usize;
    let first = k.builder.ins_scroll.min(k.rows.len().saturating_sub(fits));
    let label_w = (r[2] * 0.44).round();
    for (line, i) in (first..k.rows.len()).take(fits).enumerate() {
        let row = &k.rows[i];
        let y = top + line as f32 * row_h;
        let rr = [r[0] + 8., y, r[2] - 16., row_h - 4.];
        if row.kind == Kind::Head {
            if !row.label.is_empty() {
                c.label([rr[0] + 6., y + 10.], &row.label);
            }
            continue;
        }
        let on = i == k.cursor;
        let (hot, _) = c.hit(rr, Ui::Row(i), 6.);
        let rr = c.pressed(rr, hot, &format!("ins{i}"));
        c.round(
            rr,
            6.,
            if on {
                theme::SELECT
            } else if hot {
                theme::RAISED
            } else {
                theme::PANEL
            },
            1.,
        );
        if !row.help.is_empty() {
            c.cuts.push((rr, row.help.clone()));
        }
        let action = matches!(row.kind, Kind::Do(_));
        let label = c.fit(
            Face::Plain,
            12.5,
            &row.label,
            if action { rr[2] - 20. } else { label_w - 14. },
        );
        let ty = c.mid(rr[1], rr[3], 12.5);
        c.write(
            Face::Plain,
            12.5,
            [rr[0] + 10., ty],
            0.,
            &label,
            if action { theme::SKY } else { theme::SOFT },
            1.,
        );
        let typing = k.typing.as_ref().filter(|t| {
            on && t.purpose.asks().is_none() && !matches!(t.purpose, super::Purpose::Ws(_))
        });
        let value = match typing {
            Some(t) => format!("{}|", t.text),
            None => row.value.clone(),
        };
        let numberish = matches!(row.kind, Kind::Number { .. });
        let room = rr[2] - label_w - if numberish { 62. } else { 26. };
        if !action {
            let value = c.fit(Face::Body, 12.5, &value, room.max(20.));
            c.write(
                Face::Body,
                12.5,
                [rr[0] + label_w, ty],
                0.,
                &value,
                if typing.is_some() {
                    theme::SKY
                } else {
                    theme::INK
                },
                1.,
            );
        }
        let end = rr[0] + rr[2];
        match row.kind {
            Kind::Number { .. } => {
                for (n, (word, by)) in [("-", -1), ("+", 1)].into_iter().enumerate() {
                    let b = [end - 56. + n as f32 * 27., rr[1] + 4., 24., rr[3] - 8.];
                    let (hot, _) = c.hit(b, Ui::RowStep(i, by), 4.);
                    let b = c.pressed(b, hot, &format!("ins{i}:{by}"));
                    c.round(b, 4., if hot { 0x46464c } else { theme::RAISED }, 1.);
                    c.write(
                        Face::Bold,
                        13.,
                        [b[0] + 12., c.mid(b[1], b[3], 13.)],
                        0.5,
                        word,
                        theme::INK,
                        1.,
                    );
                }
            }
            Kind::Pick { .. } => c.icon(
                Icon::Down,
                [end - 14., rr[1] + rr[3] / 2.],
                8.,
                theme::SOFT,
                1.,
            ),
            _ => {}
        }
    }
    if k.rows.len() > fits {
        let n = k.rows.len() as f32;
        let track = [r[0] + r[2] - 5., top, 3., fits as f32 * row_h];
        let thumb = (track[3] * fits as f32 / n).max(16.);
        let at = track[1] + (track[3] - thumb) * first as f32 / (n - fits as f32).max(1.);
        c.round([track[0], at, 3., thumb], 1.5, theme::LINE, 1.);
    }
}

// ---------------------------------------------------------------------------
// The mouse.

fn snap_candidates(k: &Kit, v: &Value, make: Make, moving: &[Clip]) -> Vec<f32> {
    let mut out = vec![0., k.preview.tick.round()];
    for s in clips(k, v, make) {
        if !moving.contains(&s.clip) {
            out.extend(s.frames);
        }
    }
    out
}

/// The mouse in the builder; true when it took it.
pub fn pointer(k: &mut Kit, m: Mouse) -> bool {
    let Some(l) = lay(k) else { return false };
    let Some(at) = m.at else { return false };
    let Some((file, make)) = open(k) else {
        return false;
    };
    // A preset carried from the palette.
    if let Some(mut cr) = k.builder.carry.take() {
        if !cr.live && (at[0] - cr.from[0]).hypot(at[1] - cr.from[1]) > 4. {
            cr.live = true;
        }
        if m.down && !m.released {
            k.builder.carry = Some(cr);
            return true;
        }
        let Some(item) = items(k, cr.tab).get(cr.item).cloned() else {
            return true;
        };
        if !cr.live {
            // A click: at the playhead, on the hand for placed presets (an
            // animation after the others).
            let tick = if item.track == Track::Animation {
                -1.
            } else {
                k.preview.tick
            };
            add(k, &item, tick, None);
            return true;
        }
        let v = pages::load(&file);
        if inside(l.stage, at) {
            let (_, cam) = picture(k, l.stage);
            let place = if item.placed && !m.alt {
                cam.and_then(|cam| {
                    snap_bone(k, &cam, at, 18.)
                        .map(|(w, _)| (w, Vec3::ZERO))
                        .or_else(|| {
                            cam.floor(at)
                                .map(|f| (json!("caster"), Vec3::new(f.x, 0., f.z)))
                        })
                })
            } else {
                None
            };
            let tick = k.preview.tick;
            add(k, &item, tick, place);
        } else if inside(l.timeline, at) && !k.builder.nodes {
            let g = geo(k, l.timeline, &v, make);
            let mut frame = g.frame(at[0]).max(0.).round();
            if !m.alt {
                for cand in snap_candidates(k, &v, make, &[]) {
                    if (g.x(cand) - at[0]).abs() < 6. {
                        frame = cand;
                    }
                }
            }
            add(k, &item, frame, None);
        }
        return true;
    }
    // A drag under way.
    if let Some(drag) = k.builder.drag.take() {
        let done = !m.down || m.released;
        match drag {
            Drag::Scrub => {
                let v = pages::load(&file);
                let g = geo(k, l.timeline, &v, make);
                k.preview.tick = g.frame(at[0]).clamp(0., k.preview.ticks.max(1.)).round();
                k.preview.playing = false;
                k.preview.dirty = true;
                if !done {
                    k.builder.drag = Some(Drag::Scrub);
                }
            }
            Drag::Marquee { from, add } => {
                if !done {
                    k.builder.drag = Some(Drag::Marquee { from, add });
                    return true;
                }
                let v = pages::load(&file);
                let g = geo(k, l.timeline, &v, make);
                let moved = (at[0] - from[0]).abs() + (at[1] - from[1]).abs() >= 4.;
                if !moved {
                    if !add {
                        k.builder.details = false;
                        k.builder.sel.clear();
                        super::refresh(k);
                    }
                    k.preview.playing = false;
                    k.preview.tick = g.frame(at[0]).clamp(0., k.preview.ticks.max(1.)).round();
                    k.preview.dirty = true;
                    return true;
                }
                let bx = [
                    from[0].min(at[0]),
                    from[1].min(at[1]),
                    (at[0] - from[0]).abs(),
                    (at[1] - from[1]).abs(),
                ];
                let all = clips(k, &v, make);
                let touched: Vec<Clip> = all
                    .iter()
                    .enumerate()
                    .filter(|(i, s)| {
                        let y = g.row(*i) + 4.;
                        let (x0, x1) = (g.x(s.frames[0]), g.x(s.frames[1]));
                        s.clip.track != Track::Animation
                            && x1 >= bx[0]
                            && x0 <= bx[0] + bx[2]
                            && y + g.lane_h - 7. >= bx[1]
                            && y <= bx[1] + bx[3]
                    })
                    .map(|(_, s)| s.clip)
                    .collect();
                if !add {
                    k.builder.sel.clear();
                }
                for c in touched {
                    if !k.builder.sel.contains(&c) {
                        k.builder.sel.push(c);
                    }
                }
                k.builder.details = false;
                super::refresh(k);
            }
            Drag::Clips(mut d) => {
                let v = pages::load(&file);
                let g = geo(k, l.timeline, &v, make);
                d.raw = if d.moved || (at[0] - d.took_x).abs() >= 3. {
                    g.frame(at[0]) - d.grab
                } else {
                    0.
                };
                let mut delta = d.raw.round();
                // Snapping: an edge near another clip's edge, the playhead or
                // the start (Alt: none).
                let moving: Vec<Clip> = d.from.iter().map(|x| x.0).collect();
                if !m.alt
                    && let Some((c0, f0)) = d.from.first()
                {
                    let _ = c0;
                    let edges: Vec<f32> = match d.part {
                        0 => vec![f0[0]],
                        1 => vec![f0[1]],
                        _ => vec![f0[0], f0[1]],
                    };
                    let mut best: Option<(f32, f32)> = None;
                    for cand in snap_candidates(k, &v, make, &moving) {
                        for e in &edges {
                            let px = (g.x(e + d.raw) - g.x(cand)).abs();
                            if px < 7. && best.is_none_or(|b| px < b.0) {
                                best = Some((px, cand - e));
                            }
                        }
                    }
                    if let Some((_, snapped)) = best {
                        let at_frame = edges[0] + snapped;
                        if k.builder
                            .snapped
                            .is_none_or(|s| s.0 != at_frame || (snapped - delta).abs() > 0.01)
                            && (snapped - d.delta).abs() > 0.01
                        {
                            k.builder.snapped = Some((at_frame, k.now));
                        }
                        delta = snapped;
                    }
                }
                d.moved |= delta != d.delta || d.raw.abs() > 0.5;
                d.delta = delta;
                if done {
                    if d.moved {
                        let new: Vec<(Clip, [f32; 2])> = d
                            .from
                            .iter()
                            .map(|(c, f)| {
                                let shown = dragged(&d, *f, k);
                                let start = shown[0].max(0.);
                                let fixed = [start, shown[1] + (start - shown[0])];
                                if shown[0] < 0. {
                                    k.builder.settle.push((*c, shown[0], k.now));
                                }
                                (*c, fixed)
                            })
                            .collect();
                        commit_frames(k, &new);
                    }
                } else {
                    k.builder.drag = Some(Drag::Clips(d));
                }
            }
            Drag::Stage(s) => stage_drag(k, s, at, m, done, &l, &file),
        }
        return true;
    }
    if m.wheel != 0. {
        if inside(l.timeline, at) && !k.builder.nodes {
            let v = pages::load(&file);
            let g = geo(k, l.timeline, &v, make);
            let [first, span] = [g.first, g.span];
            let full = total(k, &v, make);
            if m.ctrl {
                // Zoom about the mouse.
                let f = g.frame(at[0]);
                let span2 = (span * 0.82f32.powf(m.wheel)).clamp(8., full.max(60.) * 4.);
                let first2 = f - (f - first) * span2 / span;
                k.builder.view = Some([first2.max(-2.), span2]);
            } else {
                // The rows scroll when there are more than fit (Shift: time).
                let rows = clips(k, &v, make).len() as f32;
                let most = (rows * g.lane_h - (g.bottom - g.lane_y)).max(0.);
                if most > 0. && !m.shift {
                    k.builder.row_scroll =
                        (k.builder.row_scroll - m.wheel * g.lane_h * 2.).clamp(0., most);
                } else {
                    let first2 =
                        (first - m.wheel * span * 0.1).clamp(-2., (full - span * 0.5).max(0.));
                    k.builder.view = Some([first2, span]);
                }
            }
            return true;
        }
        if inside(l.timeline, at) && k.builder.nodes {
            k.builder.node_scroll = (k.builder.node_scroll - m.wheel * 60.).max(0.);
            return true;
        }
        if inside(l.palette, at) {
            let (content, view) = LIB_SPAN.lock().map(|s| *s).unwrap_or((0., 0.));
            let most = (content - view).max(0.);
            k.builder.palette_scroll = (k.builder.palette_scroll - m.wheel * 58.).clamp(0., most);
            return true;
        }
        if inside(l.stage, at) {
            k.preview.zoom =
                (k.preview.zoom * if m.wheel > 0. { 1.12 } else { 1. / 1.12 }).clamp(0.3, 6.);
            k.preview.dirty = true;
            return true;
        }
        if inside(l.inspector, at) {
            let by = if m.wheel > 0. { -2i32 } else { 2 };
            k.builder.ins_scroll =
                (k.builder.ins_scroll as i32 + by).clamp(0, k.rows.len() as i32) as usize;
            return true;
        }
        return false;
    }
    if m.right {
        // A clip's own menu (the right button does nothing else here).
        if inside(l.timeline, at) && !k.builder.nodes {
            let v = pages::load(&file);
            let g = geo(k, l.timeline, &v, make);
            let all = clips(k, &v, make);
            let row = ((at[1] - g.lane_y + g.scroll) / g.lane_h).floor();
            if row >= 0.
                && let Some(s) = all
                    .get(row as usize)
                    .filter(|s| s.clip.track != Track::Animation)
            {
                let c = s.clip;
                let name = s.name.clone();
                k.builder.details = false;
                k.builder.sel = vec![c];
                k.cursor = 0;
                super::refresh(k);
                let choice =
                    |a: &str, b: &str, icon: Icon, act: Ui| super::actions::choice(a, b, icon, act);
                let mut choices = vec![choice(
                    "Duplicate",
                    "Ctrl+D",
                    Icon::Copy,
                    Ui::Build(Do::Duplicate),
                )];
                if can_mute(c.track) {
                    let word = if is_off(&v, c) {
                        "Switch on"
                    } else {
                        "Switch off"
                    };
                    choices.push(choice(word, "", Icon::Eye, Ui::Build(Do::Mute(c))));
                }
                choices.push(choice(
                    "Delete",
                    "Del",
                    Icon::Cross,
                    Ui::Build(Do::Delete(c)),
                ));
                super::actions::open_chooser(
                    k,
                    &name,
                    choices,
                    false,
                    Some([at[0], (at[1] - 170.).max(super::TABS_H + BAR_H + 8.)]),
                );
            }
        }
        return true;
    }
    if !m.pressed {
        return false;
    }
    // Buttons and rows first.
    if k.regions.iter().any(|(r, _)| inside(*r, at)) {
        return false;
    }
    if inside(l.palette, at) {
        if let Some(i) = card_at(k, l.palette, at) {
            k.builder.carry = Some(Carry {
                tab: k.builder.tab,
                item: i,
                from: at,
                live: false,
            });
        }
        return true;
    }
    let v = pages::load(&file);
    if inside(l.timeline, at) && !k.builder.nodes {
        let g = geo(k, l.timeline, &v, make);
        if at[1] < g.lane_y {
            k.builder.drag = Some(Drag::Scrub);
            k.preview.playing = false;
            k.preview.tick = g.frame(at[0]).clamp(0., k.preview.ticks.max(1.)).round();
            return true;
        }
        let all = clips(k, &v, make);
        // A row's name: the clip is chosen.
        if at[0] < g.lanes_x {
            let row = ((at[1] - g.lane_y + g.scroll) / g.lane_h).floor();
            if row >= 0.
                && let Some(s) = all.get(row as usize)
            {
                let clip = s.clip;
                choose(k, clip, &all, m.ctrl, m.shift);
            }
            return true;
        }
        for (i, s) in all.iter().enumerate().rev() {
            if !g.shows(i) {
                continue;
            }
            let inner = g.lane_h - 7.;
            let y = g.row(i) + 4.;
            let (x0, x1) = (g.x(s.frames[0]), g.x(s.frames[1]));
            let cr = [x0 - 3., y, (x1 - x0).max(6.) + 6., inner];
            if !inside(cr, at) {
                continue;
            }
            if s.clip.track == Track::Animation
                && make == Make::Ability
                && !m.ctrl
                && !m.shift
                && to_mix(k)
            {
                return pointer(k, m);
            }
            let part = if s.clip.track == Track::Animation {
                if make == Make::Ability && at[0] > x1 - 7. {
                    1
                } else {
                    3
                }
            } else if at[0] < x0 + 6. && x1 - x0 > 16. {
                0
            } else if at[0] > x1 - 6. {
                1
            } else {
                2
            };
            if m.ctrl || m.shift {
                choose(k, s.clip, &all, m.ctrl, m.shift);
            } else if !k.builder.sel.contains(&s.clip) || part != 2 {
                choose(k, s.clip, &all, false, false);
            } else {
                k.builder.details = false;
            }
            if part == 3 {
                return true;
            }
            let all = clips(k, &v, make);
            let from: Vec<(Clip, [f32; 2])> = if part == 2 {
                k.builder
                    .sel
                    .iter()
                    .filter(|c| c.track != Track::Animation)
                    .filter_map(|c| all.iter().find(|x| x.clip == *c).map(|x| (*c, x.frames)))
                    .collect()
            } else {
                vec![(s.clip, s.frames)]
            };
            let grab = g.frame(at[0]);
            k.builder.drag = Some(Drag::Clips(ClipDrag {
                part,
                grab,
                took_x: at[0],
                from,
                raw: 0.,
                delta: 0.,
                moved: false,
            }));
            return true;
        }
        // An empty part of the rows: a box to choose with (a click without
        // a drag clears the choice and puts the playhead there).
        k.builder.drag = Some(Drag::Marquee {
            from: at,
            add: m.ctrl || m.shift,
        });
        return true;
    }
    if inside(l.stage, at) {
        let (_, cam) = picture(k, l.stage);
        if let Some(cam) = cam {
            // Handles of the chosen hitbox, then shapes and marks.
            if let Some(c) = k
                .builder
                .sel
                .first()
                .copied()
                .filter(|c| c.track == Track::Hitbox)
                && let Some(item) = v.get("hits").and_then(|h| h.get(c.index))
                && let Some((p, rx, ry, _)) = hit_shape(k, &cam, item)
            {
                for (axis, h) in [(0u8, [p[0] + rx, p[1]]), (1, [p[0], p[1] - ry])] {
                    if (h[0] - at[0]).hypot(h[1] - at[1]) < 9. {
                        k.builder.drag = Some(Drag::Stage(StageDrag::Resize {
                            clip: c,
                            axis,
                            moved: false,
                        }));
                        return true;
                    }
                }
            }
            let mut best: Option<(f32, Clip, Vec3)> = None;
            for track in [Track::Effect, Track::Hitbox] {
                let Some(list) = v.get(track.list().unwrap_or("")).and_then(Value::as_array) else {
                    continue;
                };
                for (i, item) in list.iter().enumerate() {
                    let Some(p3) = placed_at(k, item, track) else {
                        continue;
                    };
                    let Some((p, _)) = cam.screen(p3) else {
                        continue;
                    };
                    let reach = match (track, hit_shape(k, &cam, item)) {
                        (Track::Hitbox, Some((_, rx, ry, _))) => {
                            let dx = (at[0] - p[0]) / rx.max(6.);
                            let dy = (at[1] - p[1]) / ry.max(6.);
                            if dx * dx + dy * dy > 1. {
                                continue;
                            }
                            (dx * dx + dy * dy).sqrt() * 10. + 5.
                        }
                        _ => {
                            let d = (at[0] - p[0]).hypot(at[1] - p[1]);
                            if d > 12. {
                                continue;
                            }
                            d
                        }
                    };
                    if best.as_ref().is_none_or(|b| reach < b.0) {
                        best = Some((reach, Clip { track, index: i }, p3));
                    }
                }
            }
            if let Some((_, clip, start)) = best {
                k.builder.sel = vec![clip];
                k.cursor = 0;
                super::refresh(k);
                k.builder.drag = Some(Drag::Stage(StageDrag::Move {
                    clip,
                    start,
                    from: at,
                    moved: false,
                }));
                return true;
            }
        }
        k.builder.drag = Some(Drag::Stage(StageDrag::Orbit(at)));
        return true;
    }
    false
}

fn stage_drag(k: &mut Kit, s: StageDrag, at: [f32; 2], m: Mouse, done: bool, l: &Lay, file: &Path) {
    let (_, cam) = picture(k, l.stage);
    match s {
        StageDrag::Orbit(from) => {
            k.preview.yaw -= (at[0] - from[0]) * 0.012;
            k.preview.pitch = (k.preview.pitch + (at[1] - from[1]) * 0.01).clamp(-0.3, 1.3);
            k.preview.dirty = true;
            if !done {
                k.builder.drag = Some(Drag::Stage(StageDrag::Orbit(at)));
            }
        }
        StageDrag::Move {
            clip,
            start,
            from,
            moved,
        } => {
            let moved = moved || (at[0] - from[0]).hypot(at[1] - from[1]) > 2.;
            if !done {
                k.builder.drag = Some(Drag::Stage(StageDrag::Move {
                    clip,
                    start,
                    from,
                    moved,
                }));
                // Shown while held (1:1 with the mouse, or on the bone it
                // snaps to): written on release.
                if let Some(cam) = cam {
                    let world = cam.slide(start, [at[0] - from[0], at[1] - from[1]]);
                    let snap = if m.alt {
                        None
                    } else {
                        snap_bone(k, &cam, at, 14.)
                    };
                    let v = pages::load(file);
                    if let Some(item) = clip.track.list().and_then(|l| v.get(l)?.get(clip.index)) {
                        let mut live = item.clone();
                        let block = if clip.track == Track::Hitbox {
                            live.get_mut("shape")
                        } else {
                            Some(&mut live)
                        };
                        if let Some(Value::Object(b)) = block {
                            let (word, offset) = match snap {
                                Some((w, _)) => (w, Vec3::ZERO),
                                None => {
                                    let word = b.get("at").cloned().unwrap_or(json!("caster"));
                                    let off = world - anchor_at(k, Some(&word));
                                    (word, off)
                                }
                            };
                            b.insert("at".into(), word);
                            b.insert("offset".into(), json!([offset.x, offset.y, offset.z]));
                        }
                        k.builder.live = Some((clip, live));
                    }
                }
                return;
            }
            k.builder.live = None;
            let (Some(cam), true) = (cam, moved) else {
                return;
            };
            let world = cam.slide(start, [at[0] - from[0], at[1] - from[1]]);
            let snap = if m.alt {
                None
            } else {
                snap_bone(k, &cam, at, 14.)
            };
            let v = pages::load(file);
            let Some(list) = clip.track.list() else {
                return;
            };
            let Some(item) = v.get(list).and_then(|l| l.get(clip.index)) else {
                return;
            };
            let block = if clip.track == Track::Hitbox {
                item.get("shape").cloned().unwrap_or(json!({}))
            } else {
                item.clone()
            };
            let (word, offset) = match snap {
                Some((w, _)) => (w, Vec3::ZERO),
                None => {
                    let word = block.get("at").cloned().unwrap_or(json!("caster"));
                    (word.clone(), world - anchor_at(k, Some(&word)))
                }
            };
            let off = tenths(offset);
            change(k, |v| {
                let Some(item) = v.get_mut(list).and_then(|l| l.get_mut(clip.index)) else {
                    return;
                };
                let target = if clip.track == Track::Hitbox {
                    item.get_mut("shape")
                } else {
                    Some(item)
                };
                if let Some(Value::Object(b)) = target {
                    b.insert("at".into(), word);
                    b.insert("offset".into(), off);
                }
            });
        }
        StageDrag::Resize { clip, axis, moved } => {
            let Some(cam) = cam else { return };
            let v = pages::load(file);
            let Some(item) = v.get("hits").and_then(|h| h.get(clip.index)).cloned() else {
                return;
            };
            let Some((p, _, _, centre)) = hit_shape(k, &cam, &item) else {
                return;
            };
            let d = if axis == 0 {
                (at[0] - p[0]).abs()
            } else {
                (p[1] - at[1]).abs()
            };
            let size = ((d * cam.units(centre)).max(4.) * 1.).round();
            let key = if axis == 0 { "radius" } else { "height" };
            if !done {
                k.builder.drag = Some(Drag::Stage(StageDrag::Resize {
                    clip,
                    axis,
                    moved: true,
                }));
                // The size shows live: written through the file each step
                // only when let go; the shape follows the mouse meanwhile.
                let mut live = item.clone();
                if let Some(Value::Object(s)) = live.get_mut("shape") {
                    s.insert(key.into(), json!(size));
                }
                k.builder.live = Some((clip, live));
                return;
            }
            k.builder.live = None;
            if moved {
                change(k, |v| {
                    if let Some(Value::Object(s)) = v
                        .get_mut("hits")
                        .and_then(|h| h.get_mut(clip.index))
                        .and_then(|h| h.get_mut("shape"))
                    {
                        s.insert(key.into(), json!(size));
                    }
                });
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Keys.

/// The builder's keys; true when one was taken.
/// The chosen clips but the base animation.
fn chosen_clips(k: &Kit) -> Vec<Clip> {
    k.builder
        .sel
        .iter()
        .copied()
        .filter(|c| c.track != Track::Animation)
        .collect()
}

/// The clips onto the builder's clipboard.
fn copy_clips(k: &mut Kit, chosen: &[Clip]) {
    if let Some((file, _)) = open(k) {
        let v = pages::load(&file);
        k.builder.clipboard = chosen
            .iter()
            .filter_map(|c| Some((c.track, v.get(c.track.list()?)?.get(c.index)?.clone())))
            .collect();
    }
}

/// A click on a clip or its row chooses it: alone, with Ctrl added to or
/// taken from the choice, with Shift every row from the last chosen one
/// to it.
fn choose(k: &mut Kit, clip: Clip, all: &[Shown], ctrl: bool, shift: bool) {
    let place = |c: &Clip| all.iter().position(|s| s.clip == *c);
    if shift && let (Some(from), Some(to)) = (k.builder.sel.last().and_then(place), place(&clip)) {
        let (a, b) = (from.min(to), from.max(to));
        k.builder.sel = all[a..=b].iter().map(|s| s.clip).collect();
        // (The clicked one last: the panel shows it, the next range starts
        // from it.)
        k.builder.sel.retain(|c| *c != clip);
        k.builder.sel.push(clip);
    } else if ctrl {
        if let Some(p) = k.builder.sel.iter().position(|c| *c == clip) {
            k.builder.sel.remove(p);
        } else {
            k.builder.sel.push(clip);
        }
    } else {
        k.builder.sel = vec![clip];
    }
    k.builder.details = false;
    k.cursor = 0;
    k.builder.ins_scroll = 0;
    super::refresh(k);
}

/// The chosen clips a few frames earlier or later, as one change.
fn nudge(k: &mut Kit, chosen: &[Clip], by: f32) {
    let Some((file, make)) = open(k) else { return };
    let v = pages::load(&file);
    let all = clips(k, &v, make);
    let moved: Vec<(Clip, [f32; 2])> = chosen
        .iter()
        .filter_map(|c| all.iter().find(|s| s.clip == *c))
        .map(|s| {
            let by = by.max(-s.frames[0]);
            (s.clip, [s.frames[0] + by, s.frames[1] + by])
        })
        .collect();
    if !moved.is_empty() {
        commit_frames(k, &moved);
    }
}

/// The row above or below the chosen one is chosen (and scrolled into
/// view).
fn choose_row(k: &mut Kit, by: i32) {
    let Some((file, make)) = open(k) else { return };
    let v = pages::load(&file);
    let all = clips(k, &v, make);
    if all.is_empty() {
        return;
    }
    let now = k
        .builder
        .sel
        .last()
        .and_then(|c| all.iter().position(|s| s.clip == *c));
    let to = match now {
        Some(i) => (i as i32 + by).clamp(0, all.len() as i32 - 1) as usize,
        None if by > 0 => 0,
        None => all.len() - 1,
    };
    choose(k, all[to].clip, &all, false, false);
    if let Some(l) = lay(k) {
        let g = geo(k, l.timeline, &v, make);
        let view = g.bottom - g.lane_y;
        let top = to as f32 * g.lane_h;
        if top < k.builder.row_scroll {
            k.builder.row_scroll = top;
        } else if top + g.lane_h > k.builder.row_scroll + view {
            k.builder.row_scroll = (top + g.lane_h - view).max(0.);
        }
    }
}

/// The builder's keys. While it is open the arrows, Enter and Delete are
/// its own: the Studio's rows behind it never take them (Enter presses
/// the settings panel's row only while the panel is in).
pub fn keys(
    k: &mut Kit,
    keys: &bevy::input::ButtonInput<bevy::input::keyboard::KeyCode>,
    ctrl: bool,
    shift: bool,
) -> bool {
    use bevy::input::keyboard::KeyCode;
    if !active(k) || k.focus_visible {
        return false;
    }
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let just = |code: KeyCode| keys.just_pressed(code);
    if just(KeyCode::Escape) && k.builder.panel_to() > 0. {
        run(k, Do::ClosePanel);
        return true;
    }
    if just(KeyCode::Space) {
        run(k, Do::Play);
        return true;
    }
    let chosen: Vec<Clip> = k
        .builder
        .sel
        .iter()
        .copied()
        .filter(|c| c.track != Track::Animation)
        .collect();
    // W A S D move the room's camera (Q, E: down and up; Shift: faster).
    let held = |code: KeyCode| keys.pressed(code) as i32 as f32;
    let fly = [
        held(KeyCode::KeyD) - held(KeyCode::KeyA),
        held(KeyCode::KeyE) - held(KeyCode::KeyQ),
        held(KeyCode::KeyW) - held(KeyCode::KeyS),
    ];
    k.builder.flying = false;
    if !ctrl && !alt && fly != [0.; 3] {
        let yaw = k.preview.yaw;
        // The camera looks from (sin, cos) toward the centre.
        let ahead = Vec3::new(-yaw.sin(), 0., -yaw.cos());
        let side = Vec3::new(yaw.cos(), 0., -yaw.sin());
        let speed = 320. * if shift { 2.5 } else { 1. } * k.dt;
        k.preview.pan += (ahead * fly[2] + side * fly[0] + Vec3::Y * fly[1]) * speed;
        k.preview.pan = k.preview.pan.clamp(Vec3::splat(-3000.), Vec3::splat(3000.));
        k.preview.dirty = true;
        k.builder.flying = true;
    }
    // The arrows: Left and Right step the playhead (Shift: ten frames; Alt:
    // the chosen clips move instead), Up and Down choose the row above or
    // below. A held arrow repeats.
    let across = keys.pressed(KeyCode::ArrowRight) as i32 - keys.pressed(KeyCode::ArrowLeft) as i32;
    let down = keys.pressed(KeyCode::ArrowDown) as i32 - keys.pressed(KeyCode::ArrowUp) as i32;
    let arrow_held = [
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
    ]
    .into_iter()
    .any(|code| keys.pressed(code));
    if arrow_held && !ctrl {
        let fresh = [
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
        ]
        .into_iter()
        .any(just);
        let due = match k.builder.key_repeat {
            Some(at) if !fresh => {
                if k.now >= at {
                    k.builder.key_repeat = Some(k.now + 0.04);
                    true
                } else {
                    false
                }
            }
            _ => {
                k.builder.key_repeat = Some(k.now + 0.32);
                true
            }
        };
        if due {
            let frames = across as f32 * if shift { 10. } else { 1. };
            if across != 0 && alt && !chosen.is_empty() {
                nudge(k, &chosen, frames);
            } else if across != 0 {
                k.preview.playing = false;
                k.preview.tick =
                    (k.preview.tick.round() + frames).clamp(0., k.preview.ticks.max(1.));
                k.preview.dirty = true;
            }
            if down != 0 {
                choose_row(k, down);
            }
        }
        return true;
    }
    k.builder.key_repeat = None;
    if just(KeyCode::Home) {
        k.preview.playing = false;
        k.preview.tick = 0.;
        k.preview.dirty = true;
        return true;
    }
    if just(KeyCode::End) {
        k.preview.playing = false;
        k.preview.tick = k.preview.ticks.max(1.);
        k.preview.dirty = true;
        return true;
    }
    if just(KeyCode::Delete) || just(KeyCode::Backspace) {
        if !chosen.is_empty() {
            delete(k, &chosen);
        }
        return true;
    }
    // Enter presses the settings panel's row; with the panel away it does
    // nothing (the rows behind it are not on screen).
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) && k.builder.panel_to() == 0. {
        return true;
    }
    if ctrl {
        for (code, d) in [
            (KeyCode::KeyA, Do::SelectAll),
            (KeyCode::KeyD, Do::Duplicate),
            (KeyCode::KeyC, Do::Copy),
            (KeyCode::KeyX, Do::Cut),
            (KeyCode::KeyV, Do::Paste),
            (KeyCode::KeyS, Do::Save),
        ] {
            if just(code) {
                if d != Do::Duplicate || !chosen.is_empty() {
                    run(k, d);
                }
                return true;
            }
        }
        return false;
    }
    // Plain letters and digits.
    if just(KeyCode::KeyM) {
        for c in chosen.iter().filter(|c| can_mute(c.track)) {
            run(k, Do::Mute(*c));
        }
        return true;
    }
    if just(KeyCode::KeyL) {
        run(k, Do::Loop);
        return true;
    }
    if just(KeyCode::KeyF) {
        run(k, Do::Fit);
        return true;
    }
    for (code, rate) in [
        (KeyCode::Digit1, 0u8),
        (KeyCode::Digit2, 1),
        (KeyCode::Digit3, 2),
    ] {
        if just(code) {
            run(k, Do::RateTo(rate));
            return true;
        }
    }
    if just(KeyCode::Equal) || just(KeyCode::NumpadAdd) {
        run(k, Do::Zoom(1));
        return true;
    }
    if just(KeyCode::Minus) || just(KeyCode::NumpadSubtract) {
        run(k, Do::Zoom(-1));
        return true;
    }
    if just(KeyCode::Escape) && !k.builder.sel.is_empty() {
        k.builder.sel.clear();
        super::refresh(k);
        return true;
    }
    false
}

/// [Test] A script's builder step (`build:...`).
pub fn scripted(k: &mut Kit, what: &str) {
    let mut parts = what.split(':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("tab"), Some(n), _) => run(k, Do::Tab(n.parse().unwrap_or(0))),
        (Some("add"), Some(n), _) => {
            if let Some(item) = items(k, k.builder.tab).get(n.parse().unwrap_or(0)).cloned() {
                let tick = if item.track == Track::Animation {
                    -1.
                } else {
                    k.preview.tick
                };
                add(k, &item, tick, None);
            }
        }
        (Some("sel"), Some(track), Some(n)) => {
            let track = TRACKS
                .into_iter()
                .chain([Track::GameMove])
                .find(|t| t.word().to_lowercase().starts_with(&track.to_lowercase()))
                .unwrap_or(Track::Hitbox);
            run(
                k,
                Do::Select(Some(Clip {
                    track,
                    index: n.parse().unwrap_or(0),
                })),
            );
        }
        // [Test] `build:anim:<number>`: the move's animation.
        (Some("anim"), Some(n), _) => {
            if let Ok(number) = n.parse::<u16>() {
                change(k, |v| {
                    if let Some(map) = v.as_object_mut() {
                        map.insert("animation".into(), json!(number));
                    }
                });
            }
        }
        (Some("tick"), Some(n), _) => {
            k.preview.playing = false;
            k.preview.tick = n.parse().unwrap_or(0.);
            k.preview.dirty = true;
        }
        (Some("nodes"), on, _) => run(k, Do::Nodes(on != Some("off"))),
        (Some("zoom"), Some(a), Some(b)) => {
            k.builder.view = Some([a.parse().unwrap_or(0.), b.parse().unwrap_or(60.)]);
        }
        (Some("code"), _, _) => run(k, Do::CopyCode),
        (Some("pastecode"), _, _) => run(k, Do::PasteCode),
        // `variant:air`, `variant:new`, `variant:open:<n>`.
        (Some("variant"), Some("open"), Some(n)) => {
            if let Some((file, _)) = open(k)
                && let Some((path, _)) = variants(&file).get(n.parse().unwrap_or(0)).cloned()
            {
                run(k, Do::Variant(path));
            }
        }
        (Some("variant"), Some(which), _) => run(k, Do::AddVariant(which == "air")),
        // `when:<key>:<value>`: a condition set as its row sets it.
        (Some("when"), Some(key), Some(value)) => {
            let value: Value = serde_json::from_str(value).unwrap_or(Value::Null);
            let key = key.to_owned();
            change(k, |v| {
                if let Some(map) = v.as_object_mut() {
                    let when = map.entry("when").or_insert_with(|| json!({}));
                    if let Some(w) = when.as_object_mut() {
                        w.insert(key, value);
                    }
                }
            });
        }
        _ => {}
    }
}

/// [Test] Where a clip, a card or a shape is on screen, for scripted drags:
/// `card:<n>`, `clip:<track>:<n>` (its middle), `bone:hand|tip`, `floor`
/// (in front of the caster), `handle:<n>` (the chosen hitbox's side).
pub fn point(k: &Kit, what: &str) -> Option<[f32; 2]> {
    let l = lay(k)?;
    let (file, make) = open(k)?;
    let v = pages::load(&file);
    let mut parts = what.split(':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("card"), Some(n), _) => {
            let n: f32 = n.parse().ok()?;
            let probe = [l.palette[0] + 40., 0.];
            let top = (0..2000)
                .map(|y| [probe[0], l.palette[1] + y as f32])
                .find(|p| card_at(k, l.palette, *p) == Some(0))?[1];
            Some([probe[0], top + n * (CARD_H + 6.) + CARD_H / 2.])
        }
        (Some("clip"), Some(track), Some(n)) => {
            let g = geo(k, l.timeline, &v, make);
            let n: usize = n.parse().ok()?;
            let all = clips(k, &v, make);
            let (i, s) = all.iter().enumerate().find(|(_, s)| {
                s.clip
                    .track
                    .word()
                    .to_lowercase()
                    .starts_with(&track.to_lowercase())
                    && s.clip.index == n
            })?;
            Some([
                g.x((s.frames[0] + s.frames[1]) / 2.),
                g.row(i) + g.lane_h / 2.,
            ])
        }
        // [Test] A clip's start or end edge: `start:<track>:<n>`, `end:...`.
        (Some(side @ ("start" | "end")), Some(track), Some(n)) => {
            let g = geo(k, l.timeline, &v, make);
            let n: usize = n.parse().ok()?;
            let all = clips(k, &v, make);
            let (i, s) = all.iter().enumerate().find(|(_, s)| {
                s.clip
                    .track
                    .word()
                    .to_lowercase()
                    .starts_with(&track.to_lowercase())
                    && s.clip.index == n
            })?;
            let x = if side == "start" {
                g.x(s.frames[0]) + 2.
            } else {
                g.x(s.frames[1]) - 2.
            };
            Some([x, g.row(i) + g.lane_h / 2.])
        }
        (Some("ruler"), Some(frame), _) => {
            let g = geo(k, l.timeline, &v, make);
            Some([g.x(frame.parse().ok()?), g.ruler_y + 8.])
        }
        (Some("lane"), Some(track), Some(frame)) => {
            let g = geo(k, l.timeline, &v, make);
            // The row of the track's first clip (else the first row; a drop
            // anywhere on the rows adds at its frame).
            let all = clips(k, &v, make);
            let row = all
                .iter()
                .position(|s| {
                    s.clip
                        .track
                        .word()
                        .to_lowercase()
                        .starts_with(&track.to_lowercase())
                })
                .map_or(g.lane_y, |i| g.row(i));
            Some([g.x(frame.parse().ok()?), row + g.lane_h / 2.])
        }
        (Some("bone"), Some(which), _) => {
            let (_, cam) = picture(k, l.stage);
            let p = match which {
                "tip" => k.preview.tip?,
                "hand" => k.preview.bones.get(k.preview.hand_bone?).copied()?,
                n => k.preview.bones.get(n.parse::<usize>().ok()?).copied()?,
            };
            cam?.screen(p).map(|s| s.0)
        }
        (Some("floor"), _, _) => {
            let (_, cam) = picture(k, l.stage);
            cam?.screen(Vec3::new(30., 0., 110.)).map(|s| s.0)
        }
        (Some("handle"), Some(n), more) => {
            let (_, cam) = picture(k, l.stage);
            let item = v.get("hits")?.get(n.parse::<usize>().ok()?)?;
            let (p, rx, _, _) = hit_shape(k, &cam?, item)?;
            let more: f32 = more.and_then(|m| m.parse().ok()).unwrap_or(0.);
            Some([p[0] + rx + more, p[1]])
        }
        (Some("shape"), Some(n), more) => {
            let (_, cam) = picture(k, l.stage);
            let item = v.get("hits")?.get(n.parse::<usize>().ok()?)?;
            let (p, ..) = hit_shape(k, &cam?, item)?;
            let more: f32 = more.and_then(|m| m.parse().ok()).unwrap_or(0.);
            Some([p[0] + more, p[1] - more * 0.4])
        }
        _ => None,
    }
}
