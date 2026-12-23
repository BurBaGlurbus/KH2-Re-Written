//! New things a mod adds to the game with the Creator Kit
//! (Mythril Studio's docs/creator-kit.md): so far, attacks and the abilities that unlock
//! them. A creation names what it is modelled on and what differs; this
//! module picks free numbers for it in the installed game and writes the
//! rows and motion slots the game reads.
//! [rewrite design: the original has no such tool]
//!
//! What an attack is in the game's files, as the rewrite reads them:
//! - a `ptya` record in `00battle.bin` chooses it (0x44 bytes: its id, the
//!   flags and bands that say when, the motion's number);
//! - the motion is a group of four slots in the character's motion set
//!   (`motion::motion_set_index`), each a BAR holding the motion and its
//!   triggers;
//! - the same slots of the weapon's motion set carry the hit windows:
//!   range trigger 10, start frame, end frame, `[attack row, shape]`;
//! - an `atkp` row in `00battle.bin` holds the damage;
//! - the ability it needs, when it needs one, is a bit (record +0x40) that
//!   an ability row of the item table in `03system.bin` carries (item +4),
//!   with its name and help text in each language's `sys.bar` and its
//!   place in the member's starting abilities (`plrp`).
//!
//! A created attack copies an existing motion into a new motion number in
//! both sets, rewrites the weapon copy's hit windows to new `atkp` rows
//! (copies of existing ones with the recipe's changes), and inserts a
//! `ptya` record modelled on an existing one. Numbers are taken after the
//! installed game's highest, in the order the creations are listed, so the
//! same mods always get the same numbers.
use crate::bar::{self, BarData, BarItem};
use crate::motion_trigger::{self, RangeTrigger};
use crate::{item_table, message, message_write};
use std::collections::HashMap;
use std::io;
use std::sync::OnceLock;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// A `ptya` record's size, and an `atkp` row's.
const RECORD: usize = 0x44;
const ATTACK_ROW: usize = 48;
/// The range trigger that opens a hit window.
const HIT_TRIGGER: u8 = 10;
/// BAR entry type of a motion slot.
const ANB: u16 = 17;
/// `ptya` record flags.
/// The item table's kind for an ability.
pub const ABILITY_KIND: u8 = 0x13;
/// An ability row's type (item +6, low byte) for an action ability.
const ACTION_ABILITY: u8 = 2;
const ITEM_ROW: usize = item_table::RECORD_SIZE;
/// A battler's ability set has this many bits (`abilities.rs`).
const ABILITY_BITS: u16 = 256;
/// A member's starting abilities: a `plrp` record's size, where its list
/// starts and how many it holds.
const MEMBER_ROW: usize = 0x80;
const MEMBER_ABILITIES: usize = 0xc;
const MEMBER_SLOTS: usize = 32;
/// A `magc` record's size and a command row's.
const SPELL_ROW: usize = 0x38;
const COMMAND_ROW: usize = 0x30;
/// A new usable item's own command is its item number with this bit: past
/// every command of the game's (their highest is 796) and of the new spells,
/// so it changes only when the item's number does. [rewrite design]
const ITEM_COMMAND: u16 = 0x4000;
/// The item kind the battle's Items list and the shortcuts take
/// (FUN_1403c41c0).
const CONSUMABLE_KIND: u8 = 0;
/// What a command that uses an item runs (its `execute`).
const ITEM_EXECUTE: u16 = 3;
const FLAG_AIR: u32 = 1;
const FLAG_FINISHER: u32 = 4;

/// What a recipe points at in the game: by its number, or by the name of
/// one of the character's attacks (`attack_names`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pointer {
    Number(u16),
    Name(String),
}

/// One hit window of a created attack.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// First and last frame of the window.
    pub frames: [i16; 2],
    /// The existing attack row it is a copy of: the row's number, or an
    /// attack's name for that attack's first hit (`name#2` for its second).
    pub like: Pointer,
    pub power: Option<u16>,
    pub element: Option<u8>,
    /// A volume of its own in place of the Keyblade's (the move builder's
    /// sphere or oval); the hit is then not a weapon window but the
    /// rewrite's move runner's. [rewrite design]
    pub shape: Option<HitShape>,
    /// What it does to the enemy it hits, over the copied row's.
    pub on_hit: OnHit,
}

/// What a created hit does to the enemy it hits, where it differs from the
/// row it copies (none keeps the row's). The row's fields are written only
/// into the created hit's own copies of the row (`add_attack`), so the
/// game's attacks keep theirs. [rewrite design: Mythril Studio's hit
/// inspector]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OnHit {
    /// The reaction (`battle_tables::Attack::reaction`, +0x0a): 0 none, 1
    /// push back, 2 flinch, 3 flinch and push back, 4 knock away, 14 big
    /// stagger (`player::combat::reaction_class`).
    pub reaction: Option<u8>,
    /// KB1 (+0x0c): the knock slide's strength, or a blow's throw up.
    pub knockback: Option<i16>,
    /// KB2 (+0x0e): a blow's throw back.
    pub throw: Option<i16>,
    /// Interval (+0x26): ticks before it may hit the same enemy again (0
    /// once).
    pub interval: Option<u8>,
    /// Ticks the room holds still when it lands: no row has such a field;
    /// the rewrite's move runner holds the room (`move_runner::Runner`).
    pub hit_stop: Option<u8>,
    /// HpDrain (+0x2f): HP Sora gets back when it lands (FUN_1403d1730).
    pub hp_back: Option<u8>,
    /// DriveDrain (+0x29): Drive gauge Sora gains when it lands on an
    /// enemy (FUN_1403a8800: x0.75 on a small one, in full on a boss).
    pub drive: Option<u8>,
}

/// Where a placed part of a move sits: at the caster's feet, in the
/// Keyblade hand, at the blade's tip, on a bone of the caster's skeleton,
/// or on one of the move's own hits (by its place in the list: an effect
/// riding a projectile). [rewrite design]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MoveAnchor {
    #[default]
    Caster,
    /// The enemy Sora last hit (at its feet), while that hit was at most
    /// this many ticks ago; without one the part is not placed (a hit) or
    /// sits on Sora (an effect). [rewrite design: Mythril Studio's Last hit]
    LastHit(u16),
    Hand,
    Tip,
    /// Halfway along the Keyblade, between the hand and the tip.
    Shaft,
    Bone(u16),
    Hit(u16),
}

impl MoveAnchor {
    /// The recipe's word for it: `caster`, `hand`, `tip` or a bone number.
    pub fn parse(word: &serde_json::Value) -> Option<Self> {
        match word {
            serde_json::Value::Number(n) => n
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .map(Self::Bone),
            serde_json::Value::String(s) => match s.to_ascii_lowercase().as_str() {
                "caster" | "feet" | "root" => Some(Self::Caster),
                // (Its time is the block's `within`: the recipe reader.)
                "last hit" | "last_hit" => Some(Self::LastHit(120)),
                "hand" => Some(Self::Hand),
                "tip" | "blade" => Some(Self::Tip),
                "shaft" => Some(Self::Shaft),
                other => match other.strip_prefix("hit ") {
                    // "hit 1" is the first hit.
                    Some(n) => n
                        .trim()
                        .parse::<u16>()
                        .ok()
                        .filter(|n| *n >= 1)
                        .map(|n| Self::Hit(n - 1)),
                    None => other
                        .strip_prefix("bone ")
                        .and_then(|n| n.parse().ok())
                        .map(Self::Bone),
                },
            },
            serde_json::Value::Null => Some(Self::Caster),
            _ => None,
        }
    }

    /// Its word in a recipe.
    pub fn word(self) -> serde_json::Value {
        match self {
            Self::Caster => "caster".into(),
            Self::LastHit(_) => "last hit".into(),
            Self::Hand => "hand".into(),
            Self::Tip => "tip".into(),
            Self::Shaft => "shaft".into(),
            Self::Bone(n) => n.into(),
            Self::Hit(n) => format!("hit {}", n + 1).into(),
        }
    }
}

/// A hit's own volume: a sphere (`radius == height`) or an oval (a sphere
/// stretched up or down), the two kinds the game's attack test takes
/// (`player::combat::volume_hits_sphere`), at an offset from its anchor in
/// the caster's facing (x side, y up, z forward). [rewrite design]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitShape {
    pub anchor: MoveAnchor,
    pub offset: [f32; 3],
    pub radius: f32,
    pub height: f32,
    /// A hit that flies (a projectile): none for one that stays on its
    /// anchor.
    pub travel: Option<Travel>,
    /// A capsule: the volume runs from its anchor (with the offset) to
    /// this place on the caster (the blade's tip for one along the
    /// Keyblade), tested as a row of spheres of its radius, as the game
    /// tests the Keyblade's own. None: one sphere or oval. [rewrite design]
    pub to: Option<MoveAnchor>,
}

/// The centres of a capsule's spheres from `a` to `b` of `radius`: one
/// at each end and enough between that each overlaps the next by half
/// (at most 12).
pub fn capsule_centres(a: [f32; 3], b: [f32; 3], radius: f32) -> Vec<[f32; 3]> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let n = ((len / radius.max(1.)).ceil() as usize).clamp(1, 11);
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t]
        })
        .collect()
}

/// How a flying hit moves over its window: from where it starts, `speed`
/// units a frame along `direction` (the caster's facing: x side, y up,
/// z forward), turning toward the locked target by up to `homing` radians a
/// frame (0: straight). Its window is its life. [rewrite design: carried by
/// the rewrite's move runner]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Travel {
    pub speed: f32,
    pub direction: [f32; 3],
    pub homing: f32,
}

impl Travel {
    /// One frame of flight: turned toward `target` by up to `homing`
    /// radians, then moved `speed` along the direction (`dir` is kept a
    /// unit vector).
    pub fn step(&self, pos: &mut [f32; 3], dir: &mut [f32; 3], target: Option<[f32; 3]>) {
        let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let unit = |v: [f32; 3]| {
            let l = len(v);
            if l > 1e-6 {
                Some([v[0] / l, v[1] / l, v[2] / l])
            } else {
                None
            }
        };
        if self.homing > 0.
            && let Some(t) = target
            && let Some(want) = unit([t[0] - pos[0], t[1] - pos[1], t[2] - pos[2]])
        {
            let dot = (dir[0] * want[0] + dir[1] * want[1] + dir[2] * want[2]).clamp(-1., 1.);
            let angle = dot.acos();
            if angle <= self.homing {
                *dir = want;
            } else if let Some(perp) = unit([
                want[0] - dir[0] * dot,
                want[1] - dir[1] * dot,
                want[2] - dir[2] * dot,
            ])
            // Straight behind: it turns to its side.
            .or_else(|| unit([dir[2], 0., -dir[0]]))
            .or(Some([1., 0., 0.]))
            {
                let (s, c) = self.homing.sin_cos();
                *dir = [
                    dir[0] * c + perp[0] * s,
                    dir[1] * c + perp[1] * s,
                    dir[2] * c + perp[2] * s,
                ];
            }
        }
        for i in 0..3 {
            pos[i] += dir[i] * self.speed;
        }
    }
}

/// An effect file's elements started at a frame of a move, placed at an
/// anchor and offset, sized and tinted, and faded after `frames[1]`.
/// [rewrite design: the game's motions start their object's own elements
/// (frame trigger 1); a placed effect file is the rewrite's runner's]
#[derive(Debug, Clone, PartialEq)]
pub struct MoveEffect {
    /// The game's path of the file that holds the effect (a `.mag`, an
    /// object's `.a.us`).
    pub file: String,
    /// One element by its place in the file (none: every element).
    pub element: Option<u16>,
    pub frames: [i16; 2],
    pub anchor: MoveAnchor,
    pub offset: [f32; 3],
    pub scale: f32,
    pub tint: [f32; 4],
    /// It follows its anchor for its whole length (the recipe's
    /// `"stay": true` keeps it where it started).
    pub follow: bool,
}

/// A sound of a bank played at a frame: frame trigger 8 with the bank and
/// the sound's number (`id = bank * 1000 + sound`), as the game's motions
/// play theirs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveSound {
    pub bank: u16,
    pub sound: u16,
    pub frame: i16,
    /// Its volume, trim and fades (none: as the bank has it, the game's own
    /// trigger plays it). [rewrite design: frame trigger 8 has no volume;
    /// a shaped sound is played by the rewrite's move runner]
    pub shaped: Option<SoundShape>,
}

/// A sound's volume (1: as the bank has it), the seconds cut from its
/// start, its fade in and fade out in frames, and the frame it stops at
/// (none: its own end).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundShape {
    pub volume: f32,
    pub start: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub end: Option<i16>,
}

impl SoundShape {
    /// Ticks from its start to its stop frame, for a sound started at
    /// `frame` of a move played at `speed` (frames are the game's).
    pub fn end_after(&self, speed: f32) -> f32 {
        self.end
            .map_or(f32::INFINITY, |e| f32::from(e) / speed.max(0.01))
    }
}

/// A push of the caster over a window of frames, in its facing (x side, y
/// up, z forward), easing out. [rewrite design: carried by the rewrite's
/// move runner]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovePush {
    pub frames: [i16; 2],
    pub by: [f32; 3],
}

/// A window of the body's own range triggers: 27 cannot be hurt, 11 the
/// next combo press is taken, 1 can act again (`clip_poses`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveRule {
    pub frames: [i16; 2],
    pub trigger: u8,
}

/// A camera window of a move: the camera turns to look at the locked
/// target, or shakes by `strength` units (fading over the window).
/// [rewrite design: carried by the rewrite's test-room camera]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveCamera {
    pub frames: [i16; 2],
    pub shake: bool,
    pub strength: f32,
}

impl MoveCamera {
    /// At frame `f`: how far the camera has turned to the target (0..1,
    /// eased in and out over 8 frames) and the shake's offset (camera
    /// side, up).
    pub fn at(&self, f: f32) -> (f32, [f32; 2]) {
        let [a, b] = [f32::from(self.frames[0]), f32::from(self.frames[1])];
        if f < a || f > b {
            return (0., [0.; 2]);
        }
        if self.shake {
            let left = 1. - (f - a) / (b - a).max(1.);
            let amp = self.strength * left * left;
            (
                (0.),
                [(f * 1.9).sin() * amp, (f * 2.7 + 1.).sin() * amp * 0.7],
            )
        } else {
            let ramp = |x: f32| {
                let t = (x / 8.).clamp(0., 1.);
                t * t * (3. - 2. * t)
            };
            (ramp(f - a).min(ramp(b - f)), [0.; 2])
        }
    }
}

/// What a move adds beyond its animation and hit windows (the Studio's move
/// builder): its effects, sounds, pushes and rule windows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoveTimeline {
    pub effects: Vec<MoveEffect>,
    pub sounds: Vec<MoveSound>,
    pub pushes: Vec<MovePush>,
    pub rules: Vec<MoveRule>,
    pub camera: Vec<MoveCamera>,
    /// "Last hit" windows: what the move does to the enemy Sora last hit.
    pub last_hit: Vec<MoveLastHit>,
    /// What the move's hits start where they land (a hit's `on_hit`).
    pub landings: Vec<MoveLanding>,
}

impl MoveTimeline {
    pub fn is_empty(&self) -> bool {
        self.effects.is_empty()
            && self.sounds.is_empty()
            && self.pushes.is_empty()
            && self.rules.is_empty()
            && self.camera.is_empty()
            && self.last_hit.is_empty()
            && self.landings.is_empty()
    }
}

/// What one of the move's hits (`hit`, its place among the hits the move
/// keeps) starts each time it lands on an enemy, at the enemy: an effect
/// file's elements, a bank's sound, a white screen flash over `flash`
/// ticks and a camera shake (strength, ticks). [rewrite design: Mythril
/// Studio's On hit section, carried by the rewrite's move runner]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoveLanding {
    pub hit: u16,
    pub effect: Option<LandingEffect>,
    /// Bank, sound and volume.
    pub sound: Option<(u16, u16, f32)>,
    pub flash: u8,
    pub shake: Option<(f32, u16)>,
}

/// An effect started where a hit lands: its file, one element by its place
/// (none: every element) and its size.
#[derive(Debug, Clone, PartialEq)]
pub struct LandingEffect {
    pub file: String,
    pub element: Option<u16>,
    pub scale: f32,
}

/// A "Last hit" window: while it runs, if the enemy Sora last hit (with any
/// attack) was hit at most `within` ticks ago, the move acts on that enemy
/// for the rest of the window; with none, it does nothing. A pull stops
/// `near` its goal; Sora homing in moves at most `speed` units a tick and
/// stops `near` the enemy. Only created moves have one, so the game's own
/// attacks never act on the last-hit enemy. [rewrite design: Mythril
/// Studio's Last hit node]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveLastHit {
    pub frames: [i16; 2],
    pub within: u16,
    pub act: LastHitAct,
    pub speed: f32,
    pub near: f32,
    /// Which enemy it acts on.
    pub pick: LastHitPick,
    /// What a pulled or held enemy does when the window ends.
    pub release: Release,
    /// The condition is asked every tick, not once: the window stops acting
    /// while no hit is recent enough and acts again once one is.
    pub every: bool,
}

/// Which enemy a "Last hit" window acts on once Sora's last hit is recent
/// enough.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LastHitPick {
    /// The one that hit struck.
    #[default]
    LastHit,
    /// The locked target (none locked: the one last hit).
    Locked,
    /// The enemy nearest Sora.
    Nearest,
    /// Every enemy Sora hit within the window's time.
    AllHit,
}

/// What a pulled or held enemy does when its "Last hit" window ends.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Release {
    /// It is let go where it is (its own moves and gravity take over).
    #[default]
    LetGo,
    /// It is dropped to the floor under it at once.
    Drop,
    /// It is thrown along Sora's facing at this many units a tick.
    Fling(f32),
    /// It is knocked down (the game's knock away reaction).
    KnockDown,
}

/// What a "Last hit" window does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LastHitAct {
    /// The enemy is drawn to a place: `to` (Sora, his hand, the Keyblade's
    /// shaft or tip, a bone) plus `offset` (side, up, forward in Sora's
    /// facing), followed as it moves, or (`fixed`) left where it was when
    /// the pull began. It gets there over `ticks` (0 at once) and is held
    /// there until the window ends.
    Pull {
        to: MoveAnchor,
        offset: [f32; 3],
        fixed: bool,
        ticks: u16,
    },
    /// Sora moves toward the enemy, turned to face it.
    Home,
    /// Sora is put `near` the enemy at once (on his side of it), turned to
    /// face it, as the window first acts.
    Teleport,
    /// Sora turns to face the enemy for the rest of the window.
    Face,
    /// The enemy is held where it was as the window first acted.
    Hold,
}

/// The frame trigger that plays a sound (FUN_14040dd70 case 8).
pub const SOUND_TRIGGER: u8 = 8;
/// The body's range triggers a rule window writes.
pub const RULE_INVINCIBLE: u8 = 27;
pub const RULE_NEXT_PRESS: u8 = 11;
pub const RULE_CAN_ACT: u8 = 1;

/// A condition of a created attack that no `ptya` field carries: the
/// rewrite holds the record back while it does not hold. [rewrite design]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gate {
    /// In a Drive form (true) or not (false).
    DriveForm(bool),
    /// At least so many full Drive bars.
    DriveAtLeast(u8),
    /// HP below this percent of the maximum.
    HpBelow(f32),
    /// At least this much MP.
    MpAtLeast(f32),
}

impl Gate {
    /// Whether it holds: in a form, the Drive bars, HP and its maximum, MP.
    pub fn holds(self, form: bool, bars: u8, hp: f32, max_hp: f32, mp: f32) -> bool {
        match self {
            Gate::DriveForm(want) => form == want,
            Gate::DriveAtLeast(n) => bars >= n,
            Gate::HpBelow(percent) => max_hp > 0. && hp * 100. < percent * max_hp,
            Gate::MpAtLeast(n) => mp >= n,
        }
    }
}

/// A created attack's place in a combo, its recipe's Master Attack
/// Sequence (`sequence`): which attacks it may come right after or share a
/// combo with, whether it may start one, which finisher steps it plays at,
/// the items it needs worn and the abilities that turn it off. The rewrite
/// checks it as the attack chooser tests the attack's record
/// (`player::ptya::Sequence`). Attacks are named as `like` names them, or
/// by another created attack's name. [rewrite design]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sequence {
    /// Switched on: it takes over from the game's combo rules for this
    /// attack (off: it is kept and not used).
    pub on: bool,
    /// It may be a combo's first attack.
    pub opens: bool,
    /// Only right after one of these (empty: after any).
    pub after: Vec<Pointer>,
    /// Never right after one of these.
    pub not_after: Vec<Pointer>,
    /// Only in a combo that already holds one of these (empty: any).
    pub with: Vec<Pointer>,
    /// Never in a combo that already holds one of these.
    pub not_with: Vec<Pointer>,
    /// The finisher steps it plays at: 0 the combo's own finisher, 1 the
    /// one the first Finishing Plus allows, 2 the second's... (empty: any).
    pub finish: Vec<u8>,
    /// Items (Keyblades, armour, accessories) of which one must be worn,
    /// such as the Keyblade whose Finishing Plus it stands for (empty:
    /// none needed).
    pub items: Vec<u16>,
    /// Ability bits that hold it back while Sora has them.
    pub conflicts: Vec<u16>,
}

impl Default for Sequence {
    fn default() -> Self {
        Sequence {
            on: false,
            opens: true,
            after: Vec::new(),
            not_after: Vec::new(),
            with: Vec::new(),
            not_with: Vec::new(),
            finish: Vec::new(),
            items: Vec::new(),
            conflicts: Vec::new(),
        }
    }
}

impl Sequence {
    /// Nothing is asked: the attack plays wherever its record fits.
    pub fn is_empty(&self) -> bool {
        *self == Sequence::default()
    }
}

/// A sequence's attacks as the ids of their records in the set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SequenceIds {
    pub after: Vec<u8>,
    pub not_after: Vec<u8>,
    pub with: Vec<u8>,
    pub not_with: Vec<u8>,
}

/// The new ability a created attack needs: an ability the player finds
/// in the Abilities menu and turns on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unlock {
    /// The mod it belongs to; attacks of one mod that name the same
    /// ability share it.
    pub owner: String,
    /// The ability's name and its help text, in the game's message syntax.
    pub ability: String,
    pub help: String,
    /// What it costs to turn on.
    pub ap: u8,
    /// The game's path of the file with the item table (`03system.bin`).
    pub system_file: String,
    /// Every language's system message file.
    pub message_files: Vec<String>,
    /// The member (as `plrp` numbers them) whose starting abilities get it.
    pub member: u8,
}

/// One attack a mod adds.
#[derive(Debug, Clone, PartialEq)]
pub struct AttackCreation {
    /// For messages: the mod and the recipe.
    pub name: String,
    /// The game's path of the file with `ptya` and `atkp` (`00battle.bin`).
    pub battle_file: String,
    /// The character's motion set and the weapon's.
    pub body_set: String,
    pub weapon_set: String,
    /// The character's `ptya` set (the pointer slot).
    pub record_set: usize,
    /// The file with the item table and the English system messages, which
    /// give the attacks their names.
    pub system_file: String,
    pub names_file: String,
    /// The existing motion it plays a copy of: its number, or an attack's
    /// name for that attack's.
    pub animation: Pointer,
    /// The existing record (by id or by name) whose conditions it copies,
    /// and before which it is placed, so it is chosen first where both fit.
    pub like_record: Pointer,
    pub air: Option<bool>,
    pub finisher: Option<bool>,
    /// The band of distances to the target.
    pub distance: Option<[f32; 2]>,
    /// Only against the locked target (the record's kind 1).
    pub target: Option<bool>,
    /// Conditions no record field carries, which the rewrite checks before
    /// the attack chooser runs (`player::ptya::State::blocked`).
    /// [rewrite design]
    pub gates: Vec<Gate>,
    /// Its place in a combo (Master Attack Sequence): checked by the
    /// rewrite with the record's own conditions. [rewrite design]
    pub sequence: Sequence,
    /// Hit windows, in the frames of the animation as the game has it
    /// (before `speed`).
    pub hits: Vec<Hit>,
    /// The new ability it needs (none: always available).
    pub unlock: Option<Unlock>,
    /// How many times as fast as the game's the copied animation plays
    /// (none: as fast).
    pub speed: Option<f32>,
    /// An animation made in a 3D program the character plays in place of
    /// the copied one (`clip_import`); the weapon's copy keeps the hits.
    /// [rewrite design]
    pub clip: Option<crate::clip_import::Clip>,
    /// Another motion set whose skeleton is the character's own (one of
    /// Sora's Drive forms'): the copied motion is that set's `animation`,
    /// as it is, and the weapon is held in the hand for its length.
    /// [rewrite design]
    pub animation_set: Option<String>,
    /// The move's own mix of animations (`motion_mix`): when there is one,
    /// the body plays it as one raw motion in place of the copied one and
    /// the weapon is held in the hand for its length. [rewrite design]
    pub layers: Vec<crate::motion_mix::Layer>,
    /// The move builder's effects, sounds, pushes and rule windows.
    pub timeline: MoveTimeline,
}

// (Its numbers are plain values read from a recipe.)
impl Eq for AttackCreation {}

/// One spell a mod adds: a new entry of the Magic menu that runs the
/// program of one of the game's spells with its own name, cost, damage
/// rows and numbers. [rewrite design: the game's files hold six spells and
/// its code runs six programs; the rewrite reads the extra records and is
/// told which program each runs (`SpellNumbers`)]
#[derive(Debug, Clone, PartialEq)]
pub struct SpellCreation {
    /// For messages: the mod and the recipe.
    pub name: String,
    /// Its name in the Magic menu, in the game's message syntax.
    pub label: String,
    /// The files with `magc` and `atkp`, with the command table, and every
    /// language's system messages.
    pub battle_file: String,
    pub system_file: String,
    pub message_files: Vec<String>,
    /// The spell whose program it runs (its magic type), and the tier of
    /// it whose record, animations and effects it copies.
    pub base: u8,
    pub tier: u8,
    /// MP cost (none: the copied tier's).
    pub cost: Option<u8>,
    /// The attack rows the base program uses; each is copied for the spell.
    pub attacks: Vec<u16>,
    /// The copies' power in percent of the originals' (none: the same).
    pub power: Option<u16>,
    pub element: Option<u8>,
    /// Changes to the program's numbers: a field of the `magi` row and the
    /// value's bits.
    pub numbers: Vec<(usize, u32)>,
    /// The game's spell (magic type, tier) whose effect file it plays,
    /// whose cast animations it plays, and whose voice lines (none: the
    /// copied tier's own).
    pub look: Option<(u8, u8)>,
    pub moves: Option<(u8, u8)>,
    pub voice: Option<(u8, u8)>,
    /// Its tiers, each with its own cost and power: one record and command
    /// per tier of the base spell named (empty: the one tier `tier`).
    /// [rewrite design: the rewrite casts a created spell's tier by how far
    /// the spell it is like has grown]
    pub tiers: Vec<(u8, Option<u8>, Option<u16>)>,
    /// The move builder's timeline: hit volumes (each with the spell's own
    /// copy of its program's first attack row), effects, sounds, pushes and
    /// rule windows, counted from the cast's start. A spell with one runs
    /// it in place of the copied spell's program (the rewrite's move
    /// runner). [rewrite design]
    pub hits: Vec<Hit>,
    pub timeline: MoveTimeline,
    /// Game moves on its timeline: one of the game's spell programs (its
    /// magic type and tier) started at a frame. [rewrite design]
    pub programs: Vec<(i16, u8, u8)>,
}

// (Its numbers are plain values read from a recipe.)
impl Eq for SpellCreation {}

/// The magc record's effect file, cast animations and voice lines.
const SPELL_FILE: std::ops::Range<usize> = 0x04..0x24;
const SPELL_MOTIONS: std::ops::Range<usize> = 0x28..0x34;
const SPELL_VOICES: std::ops::Range<usize> = 0x34..0x37;

impl SpellCreation {
    /// It has a timeline of its own, which runs in place of the program.
    pub fn has_timeline(&self) -> bool {
        !self.hits.is_empty() || !self.timeline.is_empty() || !self.programs.is_empty()
    }

    /// The tiers it has, with each one's cost and power.
    pub fn tier_list(&self) -> Vec<(u8, Option<u8>, Option<u16>)> {
        if self.tiers.is_empty() {
            vec![(self.tier, self.cost, self.power)]
        } else {
            self.tiers.clone()
        }
    }
}

/// The numbers given to a new spell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellNumbers {
    pub magic_type: u8,
    pub command: u16,
    /// The command it is a copy of (the copied tier's).
    pub like_command: u16,
    /// Its name's message id.
    pub name: u16,
    /// Each attack row of the base program with this spell's copy.
    pub attacks: Vec<(u16, u16)>,
    /// Each tier: the tier, its own command, and the command it copies.
    pub tiers: Vec<(u8, u16, u16)>,
    /// Each of the timeline's hits with hit effects, a hit stop or an On
    /// hit of its own: its own copy of the spell's row it hits with, so its
    /// reaction, knockback, throw and hits again are its own and the move
    /// runner knows it by its row (0: it hits with the spell's row).
    /// [rewrite design]
    pub hit_rows: Vec<u16>,
}

impl SpellNumbers {
    /// The spell's own row a timeline hit copies: its copy of the program's
    /// row the hit names (`like`), else of the program's first.
    pub fn spell_row(&self, like: &Pointer) -> u16 {
        let first = self.attacks.first().map_or(0, |a| a.1);
        match like {
            Pointer::Number(r) => self
                .attacks
                .iter()
                .find(|a| a.0 == *r)
                .map_or(first, |a| a.1),
            Pointer::Name(_) => first,
        }
    }

    /// The row timeline hit `index` hits with: its own copy when it has
    /// one, else the spell's row.
    pub fn hit_row(&self, index: usize, like: &Pointer) -> u16 {
        match self.hit_rows.get(index).copied() {
            Some(own) if own != 0 => own,
            _ => self.spell_row(like),
        }
    }
}

impl OnHit {
    /// Whether it changes a field of the row it is written into (a hit
    /// stop is the move runner's, not the row's).
    pub fn changes_row(&self) -> bool {
        self.reaction.is_some()
            || self.knockback.is_some()
            || self.throw.is_some()
            || self.interval.is_some()
            || self.hp_back.is_some()
            || self.drive.is_some()
    }
}

/// The numbers given to a new ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbilityNumbers {
    /// Its item.
    pub item: u16,
    /// Its bit in a battler's ability set.
    pub bit: u16,
    /// Its name's and its help text's message ids.
    pub name: u16,
    pub help: u16,
}

/// The ability an item gives while equipped: one of the game's (its item
/// number) or one an attack recipe of the same mod makes (its name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GivenAbility {
    Game(u16),
    Made(String),
}

/// One item a mod adds (`new`), or the ability a mod gives one of the
/// game's items. A new item is a copy of the game's item `like` with its
/// own id, its own count in the save, its own numbers row, name and
/// description, and the recipe's changes to its row and numbers.
/// [rewrite design: the rewrite keeps the stock by item id and saves each
/// count at the place the item's row names (item +0x12); a new item takes
/// a place no row of the installed table names]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemCreation {
    /// For messages: the mod and the recipe.
    pub name: String,
    /// The mod it belongs to (a made ability is looked up in it).
    pub owner: String,
    /// The file with the item table, and every language's system messages.
    pub system_file: String,
    pub message_files: Vec<String>,
    /// The game's item it copies (new) or gives the ability to.
    pub like: u16,
    pub new: bool,
    /// A new item's name and description, in the game's message syntax.
    pub label: String,
    pub help: String,
    /// Changes to the item's row: offset, value, width in bytes (1 or 2).
    pub row: Vec<(usize, u16, u8)>,
    /// Changes to its numbers row (16 bytes): offset and value.
    pub stats: Vec<(usize, u8)>,
    pub ability: Option<GivenAbility>,
}

/// The numbers given to an item creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemNumbers {
    pub item: u16,
    /// Its count's place in the save.
    pub slot: u16,
    /// Its numbers row (equipment only).
    pub stat: Option<u16>,
    pub name: u16,
    pub help: u16,
    /// The item number of the ability it gives.
    pub ability: Option<u16>,
    /// A new consumable's own command, with its own name: the battle's Items
    /// list and the shortcuts name an item by its command, and a save keeps
    /// a shortcut as one.
    pub command: Option<u16>,
}

/// The save's item counts: this many places, one byte each
/// (`save::state::ITEM_COUNT_BYTES`).
pub const SAVE_COUNTS: u16 = 0x140;
/// An item's numbers row.
const STAT_ROW: usize = 0x10;

/// The numbers given to one creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbers {
    pub motion: u16,
    pub record: u8,
    /// One attack row id per hit.
    pub attacks: Vec<u16>,
    /// What the recipe pointed at, as numbers: the motion it copies, the
    /// record it is like, and the attack row each hit copies.
    pub animation: u16,
    pub like_record: u8,
    pub hit_rows: Vec<u16>,
    /// The ability it needs, when it has an `unlock`.
    pub ability: Option<AbilityNumbers>,
    /// Its sequence's attacks as record ids (none: it has no sequence).
    pub sequence: Option<SequenceIds>,
}

/// Every creation of the enabled mods, numbered together.
#[derive(Debug, Default)]
pub struct Set {
    pub attacks: Vec<AttackCreation>,
    pub spells: Vec<SpellCreation>,
    pub items: Vec<ItemCreation>,
    numbers: OnceLock<Result<Numbered, String>>,
}

/// Every creation's numbers: the attacks', the spells', the items'.
type Numbered = (Vec<Numbers>, Vec<SpellNumbers>, Vec<ItemNumbers>);

fn word(bytes: &[u8], at: usize) -> io::Result<u32> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| invalid("the table is cut short"))
}

/// The payload of the BAR entry named `name` in `archive`.
fn entry<'a>(archive: &'a bar::Bar, name: &[u8; 4]) -> io::Result<&'a [u8]> {
    archive
        .items
        .iter()
        .find_map(|item| match &item.data {
            BarData::Bytes(bytes) if item.name_bytes == *name => Some(bytes.as_slice()),
            _ => None,
        })
        .ok_or_else(|| {
            invalid(format!(
                "no \"{}\" table in the file",
                String::from_utf8_lossy(name).trim_end_matches('\0')
            ))
        })
}

/// Where set `set` of a `ptya` table starts, and its record count.
fn record_set(ptya: &[u8], set: usize) -> io::Result<(usize, usize)> {
    let count = word(ptya, 4)? as usize;
    if set >= count {
        return Err(invalid(format!("the game has no attack set {set}")));
    }
    let offset = word(ptya, 8 + set * 4)? as usize;
    let records = word(ptya, offset)? as usize;
    if records > 1024 || offset + 4 + records * RECORD > ptya.len() {
        return Err(invalid("an attack set runs past its table"));
    }
    Ok((offset, records))
}

/// The ids of the records of set `set`, in order.
fn record_ids(ptya: &[u8], set: usize) -> io::Result<Vec<u8>> {
    let (offset, records) = record_set(ptya, set)?;
    Ok((0..records)
        .map(|i| ptya[offset + 4 + i * RECORD])
        .collect())
}

/// `ptya` with `record` inserted in set `set` before the record at
/// `index`: the set's count grows and every set stored after it moves.
fn insert_record(
    ptya: &[u8],
    set: usize,
    index: usize,
    record: &[u8; RECORD],
) -> io::Result<Vec<u8>> {
    let (offset, records) = record_set(ptya, set)?;
    let at = offset + 4 + index.min(records) * RECORD;
    let mut out = Vec::with_capacity(ptya.len() + RECORD);
    out.extend(&ptya[..at]);
    out.extend(record);
    out.extend(&ptya[at..]);
    out[offset..offset + 4].copy_from_slice(&(records as u32 + 1).to_le_bytes());
    let pointers = word(ptya, 4)? as usize;
    for i in 0..pointers {
        let slot = 8 + i * 4;
        let pointer = word(ptya, slot)? as usize;
        if pointer > offset {
            out[slot..slot + 4].copy_from_slice(&((pointer + RECORD) as u32).to_le_bytes());
        }
    }
    Ok(out)
}

/// The rows of an `atkp` table: where they start, how many, and the
/// highest row id.
fn attack_rows(atkp: &[u8]) -> io::Result<(usize, u16)> {
    let count = word(atkp, 4)? as usize;
    if 8 + count * ATTACK_ROW > atkp.len() {
        return Err(invalid("the attack table's count runs past its end"));
    }
    let highest = (0..count)
        .map(|i| u16::from_le_bytes([atkp[8 + i * ATTACK_ROW + 2], atkp[8 + i * ATTACK_ROW + 3]]))
        .max()
        .unwrap_or(0);
    Ok((count, highest))
}

/// `atkp` with a copy of every row of attack `like` added under the id
/// `id`, with the hit's changes.
fn add_attack(atkp: &[u8], hit: &Hit, like: u16, id: u16) -> io::Result<Vec<u8>> {
    let mut out = copy_rows(
        atkp,
        like,
        id,
        &|_, old| hit.power.unwrap_or(old),
        hit.element,
    )?;
    // What it does to the enemy, in its own copies only (the new id's).
    let on = hit.on_hit;
    let (count, _) = attack_rows(&out)?;
    for row in out[8..8 + count * ATTACK_ROW]
        .as_chunks_mut::<ATTACK_ROW>()
        .0
    {
        if u16::from_le_bytes([row[2], row[3]]) != id {
            continue;
        }
        if let Some(r) = on.reaction {
            row[0x0a] = r;
        }
        if let Some(k) = on.knockback {
            row[0x0c..0x0e].copy_from_slice(&k.to_le_bytes());
        }
        if let Some(t) = on.throw {
            row[0x0e..0x10].copy_from_slice(&t.to_le_bytes());
        }
        if let Some(n) = on.interval {
            row[0x26] = n;
        }
        if let Some(n) = on.drive {
            row[0x29] = n;
        }
        if let Some(n) = on.hp_back {
            row[0x2f] = n;
        }
    }
    Ok(out)
}

/// `atkp` with a copy of every row of attack `like` added under the id
/// `id`, each with the power `power` makes of its own and, when given,
/// another element.
fn copy_rows(
    atkp: &[u8],
    like: u16,
    id: u16,
    power: &dyn Fn(u16, u16) -> u16,
    element: Option<u8>,
) -> io::Result<Vec<u8>> {
    let (count, _) = attack_rows(atkp)?;
    let end = 8 + count * ATTACK_ROW;
    let mut rows: Vec<u8> = Vec::new();
    for row in atkp[8..end].as_chunks::<ATTACK_ROW>().0 {
        if u16::from_le_bytes([row[2], row[3]]) != like {
            continue;
        }
        let mut new = row.to_vec();
        new[2..4].copy_from_slice(&id.to_le_bytes());
        let old = u16::from_le_bytes([row[6], row[7]]);
        let sub = u16::from_le_bytes([row[0], row[1]]);
        new[6..8].copy_from_slice(&power(sub, old).to_le_bytes());
        if let Some(element) = element {
            new[9] = element;
        }
        rows.extend(new);
    }
    if rows.is_empty() {
        return Err(invalid(format!("the game has no attack row {like}")));
    }
    let added = rows.len() / ATTACK_ROW;
    let mut out = Vec::with_capacity(atkp.len() + rows.len());
    out.extend(&atkp[..end]);
    out.extend(rows);
    // (The names OpenKH calls the table's end bytes stay after the rows.)
    out.extend(&atkp[end..]);
    out[4..8].copy_from_slice(&((count + added) as u32).to_le_bytes());
    Ok(out)
}

/// How many motion numbers a motion set holds (four slots each).
fn motion_count(set: &[u8]) -> io::Result<usize> {
    Ok(bar::read_bar(set)?.entries.len().div_ceil(4))
}

/// The motion set with motion `from`'s four slots copied to motion `to`,
/// each filled slot passed through `edit`.
fn copy_motion(
    set: &[u8],
    from: u16,
    to: u16,
    edit: &dyn Fn(&[u8]) -> io::Result<Vec<u8>>,
) -> io::Result<Vec<u8>> {
    copy_motion_from(set, None, from, to, edit)
}

/// The same, the motion taken from `other` (another set of the same
/// skeleton) when one is given.
fn copy_motion_from(
    set: &[u8],
    other: Option<&[u8]>,
    from: u16,
    to: u16,
    edit: &dyn Fn(&[u8]) -> io::Result<Vec<u8>>,
) -> io::Result<Vec<u8>> {
    let mut archive = bar::parse_bar(set)?;
    let (from, to) = (usize::from(from) * 4, usize::from(to) * 4);
    let source = match other {
        Some(other) => bar::parse_bar(other)?.items,
        None => archive.items.clone(),
    };
    if from + 4 > source.len().next_multiple_of(4) {
        return Err(invalid(format!(
            "the motion set has no motion {}",
            from / 4
        )));
    }
    let empty = || BarItem {
        entry_type: ANB,
        index: 1,
        name_bytes: *b"DUMM",
        data: BarData::Bytes(Vec::new()),
    };
    while archive.items.len() < to + 4 {
        archive.items.push(empty());
    }
    let mut filled = 0;
    for slot in 0..4 {
        let mut item = source.get(from + slot).cloned().unwrap_or_else(empty);
        if let BarData::Bytes(bytes) = &item.data
            && !bytes.is_empty()
        {
            item.data = BarData::Bytes(edit(bytes)?);
            filled += 1;
        }
        archive.items[to + slot] = item;
    }
    if filled == 0 {
        return Err(invalid(format!(
            "motion {} is empty in the motion set",
            from / 4
        )));
    }
    // New slots: the recorded layout no longer holds them.
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

/// A weapon motion slot whose motion holds the weapon still, as its own
/// motion has it at its first frame, for `frames` frames at 60 a second (a
/// raw motion): the weapon stays where the hand joint carries it.
/// An attack's mix of animations on its character's skeleton: each
/// frame's model-space matrices (none: it has no mix).
fn mixed(
    a: &AttackCreation,
    read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
) -> io::Result<Option<Vec<Vec<crate::clip_import::Matrix>>>> {
    if a.layers.is_empty() {
        return Ok(None);
    }
    let model = a.body_set.replace(".mset", ".mdlx");
    let skin = crate::clip_import::skinning_of_file(&read(&model)?)?;
    let mut sources = Vec::new();
    for l in &a.layers {
        let set = read(l.set.as_deref().unwrap_or(&a.body_set))?;
        sources.push(crate::motion_mix::Source::read(&set, l.number)?);
    }
    let layers: Vec<(crate::motion_mix::Layer, &crate::motion_mix::Source)> =
        a.layers.iter().cloned().zip(sources.iter()).collect();
    crate::motion_mix::mix(&skin, &layers).map(Some)
}

fn held_weapon(
    slot: &[u8],
    skin: &crate::model_pose::Skinning,
    frames: usize,
) -> io::Result<Vec<u8>> {
    let selected = crate::motion::read_anb(slot, 0).map_err(|e| invalid(e.to_string()))?;
    // Its first key (keys run at 60 a second, `motion_mix::Source::pose`).
    let (start, _, fps, _) = selected.motion.frame_window()?;
    let fps = if (1. ..=240.).contains(&fps) {
        fps
    } else {
        60.
    };
    let (matrices, _) = skin.evaluated_matrices(&selected.motion, start * 60. / fps)?;
    let held: Vec<crate::clip_import::Matrix> = matrices
        .iter()
        .map(|m| std::array::from_fn(|i| m[i / 4][i % 4]))
        .collect();
    let payload = crate::clip_import::raw_motion(&vec![held; frames.max(2)])?;
    crate::clip_import::with_motion(slot, &payload)
}

/// A body motion slot with a move's sounds (frame trigger 8, bank and
/// sound) and rule windows (range triggers 27, 11, 1) added to its trigger
/// table (made when it has none). Frames are the game's, before `speed`.
pub fn with_move_triggers(slot: &[u8], timeline: &MoveTimeline) -> io::Result<Vec<u8>> {
    if timeline.sounds.is_empty() && timeline.rules.is_empty() {
        return Ok(slot.to_vec());
    }
    let mut archive = bar::parse_bar(slot)?;
    let at = archive.items.iter().position(|item| {
        item.entry_type == TRIGGERS && matches!(&item.data, BarData::Bytes(b) if !b.is_empty())
    });
    let mut table = match at.map(|i| &archive.items[i].data) {
        Some(BarData::Bytes(b)) => motion_trigger::read(b)?,
        _ => motion_trigger::MotionTriggers {
            declared_frame_offset: 4,
            sequential_frame_offset: 4,
            ranges: Vec::new(),
            frames: Vec::new(),
            trailing_bytes: Vec::new(),
        },
    };
    for r in &timeline.rules {
        table.ranges.push(RangeTrigger {
            start_frame: r.frames[0],
            end_frame: r.frames[1],
            trigger: r.trigger,
            parameters: Vec::new(),
        });
    }
    // (A shaped sound is the move runner's.)
    for s in timeline.sounds.iter().filter(|s| s.shaped.is_none()) {
        table.frames.push(motion_trigger::FrameTrigger {
            frame: s.frame,
            trigger: SOUND_TRIGGER,
            parameters: vec![s.bank as i16, s.sound as i16],
        });
    }
    if table.ranges.len() > 255 || table.frames.len() > 255 {
        return Err(invalid("the move has more triggers than a motion holds"));
    }
    let bytes = BarData::Bytes(motion_trigger::write(&table));
    match at {
        Some(i) => archive.items[i].data = bytes,
        None => {
            let name = archive.items.first().map_or(*b"DUMM", |i| i.name_bytes);
            archive.items.push(BarItem {
                entry_type: TRIGGERS,
                index: 0,
                name_bytes: name,
                data: bytes,
            });
        }
    }
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

/// A weapon motion slot with its hit windows replaced by `hits` (each with
/// its attack row's id and the attack shape to use when the slot has no
/// window of its own); a window's second number, the attack shape, is the
/// first old window's. A slot with no trigger table gets one: a hit placed
/// on the builder's timeline has its own frames and never needs the copied
/// motion to carry hit timing. [rewrite design]
fn retime_hits(slot: &[u8], hits: &[(&Hit, u16, i16)]) -> io::Result<Vec<u8>> {
    let mut archive = bar::parse_bar(slot)?;
    let at = archive.items.iter().position(|item| {
        item.entry_type == TRIGGERS && matches!(&item.data, BarData::Bytes(b) if !b.is_empty())
    });
    if at.is_none() && hits.is_empty() {
        return Ok(slot.to_vec());
    }
    let mut table = match at.map(|i| &archive.items[i].data) {
        Some(BarData::Bytes(b)) => motion_trigger::read(b)?,
        _ => motion_trigger::MotionTriggers {
            declared_frame_offset: 4,
            sequential_frame_offset: 4,
            ranges: Vec::new(),
            frames: Vec::new(),
            trailing_bytes: Vec::new(),
        },
    };
    let old_shape = table
        .ranges
        .iter()
        .find(|r| r.trigger == HIT_TRIGGER)
        .and_then(|r| r.parameters.get(1).copied());
    table.ranges.retain(|r| r.trigger != HIT_TRIGGER);
    for (i, (hit, id, shape)) in hits.iter().enumerate() {
        table.ranges.insert(
            i,
            RangeTrigger {
                start_frame: hit.frames[0],
                end_frame: hit.frames[1],
                trigger: HIT_TRIGGER,
                parameters: vec![*id as i16, old_shape.unwrap_or(*shape)],
            },
        );
    }
    if table.ranges.len() > 255 {
        return Err(invalid("the move has more triggers than a motion holds"));
    }
    let bytes = BarData::Bytes(motion_trigger::write(&table));
    match at {
        Some(i) => archive.items[i].data = bytes,
        None => {
            let name = archive.items.first().map_or(*b"DUMM", |i| i.name_bytes);
            archive.items.push(BarItem {
                entry_type: TRIGGERS,
                index: 0,
                name_bytes: name,
                data: bytes,
            });
        }
    }
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

/// The first weapon slot of `set` with a hit window of attack row `row`:
/// its motion number and the window's attack shape. With no such window,
/// the set's first hit window of any row (a Keyblade swing's shape).
fn hit_source(set: &[u8], row: u16) -> Option<(u16, i16)> {
    let inventory = bar::read_bar(set).ok()?;
    let mut any = None;
    for (i, e) in inventory.entries.iter().enumerate() {
        if e.offset <= 0 || e.size == 0 {
            continue;
        }
        let Some(anb) = set.get(e.offset as usize..e.offset as usize + e.size as usize) else {
            continue;
        };
        for table in motion_trigger::inspect_anb(anb).unwrap_or_default() {
            for r in table
                .records
                .ranges
                .iter()
                .filter(|r| r.trigger == HIT_TRIGGER)
            {
                let found = ((i / 4) as u16, r.parameters.get(1).copied().unwrap_or(0));
                if r.parameters.first().copied() == Some(row as i16) {
                    return Some(found);
                }
                any = any.or(Some(found));
            }
        }
    }
    any
}

/// Whether motion `number` of a motion set has a filled slot.
fn has_motion(set: &[u8], number: u16) -> io::Result<bool> {
    let inventory = bar::read_bar(set)?;
    Ok((0..4)
        .filter_map(|v| inventory.entries.get(usize::from(number) * 4 + v))
        .any(|e| e.offset > 0 && e.size > 0))
}

/// A body motion's length in sixtieths of a second.
fn motion_frames(set: &[u8], number: u16) -> io::Result<usize> {
    let inventory = bar::read_bar(set)?;
    let slot = (0..4)
        .filter_map(|v| inventory.entries.get(usize::from(number) * 4 + v))
        .find(|e| e.offset > 0 && e.size > 0)
        .and_then(|e| set.get(e.offset as usize..e.offset as usize + e.size as usize))
        .ok_or_else(|| invalid(format!("the animation {number} is not in the game")))?;
    let [first, last, rate] = motion_window(slot)?;
    if rate.is_nan() || rate <= 0. || last <= first {
        return Err(invalid(format!("the animation {number} has no length")));
    }
    Ok(((last - first.max(0.)) * 60. / rate).round() as usize)
}

impl Set {
    pub fn new(attacks: Vec<AttackCreation>, spells: Vec<SpellCreation>) -> Self {
        Self::with_items(attacks, spells, Vec::new())
    }

    pub fn with_items(
        attacks: Vec<AttackCreation>,
        spells: Vec<SpellCreation>,
        items: Vec<ItemCreation>,
    ) -> Self {
        Self {
            attacks,
            spells,
            items,
            numbers: OnceLock::new(),
        }
    }

    /// The game files the creations change.
    pub fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for a in &self.attacks {
            let unlock = a
                .unlock
                .iter()
                .flat_map(|u| std::iter::once(&u.system_file).chain(&u.message_files));
            for path in [&a.battle_file, &a.body_set, &a.weapon_set]
                .into_iter()
                .chain(unlock)
            {
                if !files.contains(path) {
                    files.push(path.clone());
                }
            }
        }
        for s in &self.spells {
            for path in [&s.battle_file, &s.system_file]
                .into_iter()
                .chain(&s.message_files)
            {
                if !files.contains(path) {
                    files.push(path.clone());
                }
            }
        }
        for i in &self.items {
            let texts = i.message_files.iter().filter(|_| i.new);
            for path in std::iter::once(&i.system_file).chain(texts) {
                if !files.contains(path) {
                    files.push(path.clone());
                }
            }
        }
        files
    }

    /// Gives every creation its numbers from the installed game's files
    /// (`read`: a file by its path), once; later calls return the same.
    pub fn number(&self, read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> Result<&[Numbers], String> {
        self.all_numbers(read).map(|n| n.0.as_slice())
    }

    /// The same for the spells.
    pub fn number_spells(
        &self,
        read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
    ) -> Result<&[SpellNumbers], String> {
        self.all_numbers(read).map(|n| n.1.as_slice())
    }

    fn all_numbers(&self, read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> Result<&Numbered, String> {
        self.numbers
            .get_or_init(|| self.pick(read).map_err(|e| e.to_string()))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The numbers, when they have been given (a game file the creations
    /// change has been read).
    pub fn numbered(&self) -> Option<&[Numbers]> {
        Some(self.numbers.get()?.as_ref().ok()?.0.as_slice())
    }

    /// The spells' numbers, when they have been given.
    pub fn numbered_spells(&self) -> Option<&[SpellNumbers]> {
        Some(self.numbers.get()?.as_ref().ok()?.1.as_slice())
    }

    /// The items' numbers, when they have been given.
    pub fn numbered_items(&self) -> Option<&[ItemNumbers]> {
        Some(self.numbers.get()?.as_ref().ok()?.2.as_slice())
    }

    /// The game's item that item `id` works as: a new item's own base, once
    /// the items have their numbers; any other item is itself.
    /// [rewrite design]
    pub fn works_as(&self, id: u16) -> u16 {
        self.items
            .iter()
            .zip(self.numbered_items().unwrap_or_default())
            .find(|(c, n)| c.new && n.item == id)
            .map_or(id, |(c, _)| c.like)
    }

    /// The same, given now if they are not yet.
    pub fn number_items(
        &self,
        read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
    ) -> Result<&[ItemNumbers], String> {
        self.all_numbers(read).map(|n| n.2.as_slice())
    }

    /// The next free message id: above every language's highest message in
    /// the files the creations add text to, so one id is free in all.
    fn first_message(&self, read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<u16> {
        let unlocks = self.attacks.iter().filter_map(|a| a.unlock.as_ref());
        let named = unlocks
            .flat_map(|u| &u.message_files)
            .chain(self.spells.iter().flat_map(|s| &s.message_files))
            .chain(
                self.items
                    .iter()
                    .filter(|i| i.new)
                    .flat_map(|i| &i.message_files),
            );
        let mut next = 0u16;
        let mut files: Vec<&String> = Vec::new();
        for file in named {
            if files.contains(&file) {
                continue;
            }
            files.push(file);
            // A language the installed game does not have (no file, or one
            // that is not a message file) is passed over, as `apply` passes
            // over writing to it.
            let Ok(bytes) = read(file) else { continue };
            let Ok(highest) = highest_message(&bytes) else {
                continue;
            };
            next = next.max(highest + 1);
        }
        if next == 0 && !files.is_empty() {
            return Err(invalid("the game's message files could not be read"));
        }
        Ok(next)
    }

    /// The numbers of the new spells: magic types after the game's, command
    /// ids after its highest, an attack row id per copied row.
    fn pick_spells(
        &self,
        read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
        next_attack: &mut u16,
        next_message: &mut u16,
    ) -> io::Result<Vec<SpellNumbers>> {
        let Some(first) = self.spells.first() else {
            return Ok(Vec::new());
        };
        let battle = bar::parse_bar(&read(&first.battle_file)?)?;
        let magc = entry(&battle, b"magc")?;
        let spells = spell_rows(magc)?;
        *next_attack = (*next_attack).max(attack_rows(entry(&battle, b"atkp")?)?.1 + 1);
        let first_type = spells.iter().map(|r| r[0]).max().unwrap_or(0) as usize + 1;
        let system = bar::parse_bar(&read(&first.system_file)?)?;
        let mut next_command = command_rows(entry(&system, b"cmd\0")?)?
            .iter()
            .map(|r| u16::from_le_bytes([r[0], r[1]]))
            .max()
            .unwrap_or(0) as usize
            + 1;
        let mut out = Vec::with_capacity(self.spells.len());
        for (index, s) in self.spells.iter().enumerate() {
            let like = spells
                .iter()
                .find(|r| r[0] == s.base && r[1] == s.tier && r[2] == 0)
                .ok_or_else(|| {
                    invalid(format!(
                        "{}: the game has no tier {} of that spell",
                        s.name, s.tier
                    ))
                })?;
            let magic_type = u8::try_from(first_type + index)
                .map_err(|_| invalid(format!("{}: no spell number is left", s.name)))?;
            let mut tiers = Vec::new();
            for (tier, ..) in s.tier_list() {
                let row = spells
                    .iter()
                    .find(|r| r[0] == s.base && r[1] == tier && r[2] == 0)
                    .ok_or_else(|| {
                        invalid(format!(
                            "{}: the game has no tier {tier} of that spell",
                            s.name
                        ))
                    })?;
                let command = u16::try_from(next_command)
                    .ok()
                    .filter(|_| *next_message < 0x7fff)
                    .ok_or_else(|| {
                        invalid(format!("{}: no command or message id is left", s.name))
                    })?;
                next_command += 1;
                tiers.push((tier, command, u16::from_le_bytes([row[0x26], row[0x27]])));
            }
            let command = tiers[0].1;
            let mut attacks = Vec::with_capacity(s.attacks.len());
            for &row in &s.attacks {
                attacks.push((row, *next_attack));
                *next_attack = next_attack
                    .checked_add(1)
                    .ok_or_else(|| invalid("no attack row id is left"))?;
            }
            let mut hit_rows = Vec::with_capacity(s.hits.len());
            for (i, hit) in s.hits.iter().enumerate() {
                // (A hit stop or an On hit is found by the hit's row, so a
                // hit with one gets a row of its own too.)
                let own = hit.on_hit.changes_row()
                    || hit.on_hit.hit_stop.is_some()
                    || s.timeline.landings.iter().any(|l| usize::from(l.hit) == i);
                if own && !attacks.is_empty() {
                    hit_rows.push(*next_attack);
                    *next_attack = next_attack
                        .checked_add(1)
                        .ok_or_else(|| invalid("no attack row id is left"))?;
                } else {
                    hit_rows.push(0);
                }
            }
            out.push(SpellNumbers {
                magic_type,
                command,
                like_command: u16::from_le_bytes([like[0x26], like[0x27]]),
                name: *next_message,
                attacks,
                tiers,
                hit_rows,
            });
            *next_message += 1;
        }
        Ok(out)
    }

    /// The numbers of the new abilities, one per ability: attacks of one
    /// mod that name the same ability share its numbers.
    fn pick_abilities(
        &self,
        read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
        next_message: &mut u16,
        next_item_out: &mut u16,
    ) -> io::Result<Vec<Option<AbilityNumbers>>> {
        let unlocks: Vec<&Unlock> = self
            .attacks
            .iter()
            .filter_map(|a| a.unlock.as_ref())
            .collect();
        let Some(first) = unlocks.first() else {
            return Ok(vec![None; self.attacks.len()]);
        };
        let system = bar::parse_bar(&read(&first.system_file)?)?;
        let items = item_table::read(entry(&system, b"item")?)?;
        let mut next_item = items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        let mut next_bit = items
            .iter()
            .filter(|i| i.kind == ABILITY_KIND)
            .map(|i| i.amount)
            .max()
            .unwrap_or(0)
            + 1;
        let mut given: Vec<((&str, &str), AbilityNumbers)> = Vec::new();
        let mut out = Vec::with_capacity(self.attacks.len());
        for a in &self.attacks {
            let Some(u) = &a.unlock else {
                out.push(None);
                continue;
            };
            let key = (u.owner.as_str(), u.ability.as_str());
            if let Some((_, numbers)) = given.iter().find(|(k, _)| *k == key) {
                out.push(Some(*numbers));
                continue;
            }
            if next_bit >= ABILITY_BITS {
                return Err(invalid(format!(
                    "{}: the game has room for {} new abilities and the mods that are on ask for more",
                    a.name,
                    given.len()
                )));
            }
            if next_item >= 0x8000 || *next_message >= 0x7ffe {
                return Err(invalid(format!(
                    "{}: no item or message id is left",
                    a.name
                )));
            }
            let numbers = AbilityNumbers {
                item: next_item,
                bit: next_bit,
                name: *next_message,
                help: *next_message + 1,
            };
            next_item += 1;
            next_bit += 1;
            *next_message += 2;
            given.push((key, numbers));
            out.push(Some(numbers));
        }
        *next_item_out = (*next_item_out).max(next_item);
        Ok(out)
    }

    /// The numbers of the item creations: new items take ids after every
    /// other new item and ability, a count place no row of the installed
    /// table names (from the last down), a numbers row after the highest,
    /// and two messages; a made ability is found by its mod and name.
    fn pick_items(
        &self,
        read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
        next_message: &mut u16,
        mut next_item: u16,
        made: &[((String, String), u16)],
    ) -> io::Result<Vec<ItemNumbers>> {
        let Some(first) = self.items.first() else {
            return Ok(Vec::new());
        };
        let system = bar::parse_bar(&read(&first.system_file)?)?;
        let table = entry(&system, b"item")?;
        let items = item_table::read(table)?;
        let stats = item_table::read_stats(table)?;
        next_item = next_item.max(items.iter().map(|i| i.id).max().unwrap_or(0) + 1);
        let mut next_stat = stats.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        // The places the save keeps counts at that no row names (key items
        // keep a bit elsewhere; abilities keep none).
        let counted = |i: &&item_table::Item| i.flags & 1 == 0 && i.kind != ABILITY_KIND;
        let used: Vec<u16> = items.iter().filter(counted).map(|i| i.slot).collect();
        let mut free = (0..SAVE_COUNTS).rev().filter(|s| !used.contains(s));
        let mut out = Vec::with_capacity(self.items.len());
        for c in &self.items {
            let base = items
                .iter()
                .find(|i| i.id == c.like)
                .ok_or_else(|| invalid(format!("{}: the game has no item {}", c.name, c.like)))?;
            let ability = match &c.ability {
                None => None,
                Some(GivenAbility::Game(id)) => Some(*id),
                Some(GivenAbility::Made(name)) => Some(
                    made.iter()
                        .find(|((owner, n), _)| *owner == c.owner && n == name)
                        .map(|(_, item)| *item)
                        .ok_or_else(|| {
                            invalid(format!(
                                "{}: no attack of this mod makes the ability \"{name}\"",
                                c.name
                            ))
                        })?,
                ),
            };
            if !c.new {
                out.push(ItemNumbers {
                    item: base.id,
                    slot: base.slot,
                    stat: base.equipment_stats_id(),
                    name: 0,
                    help: 0,
                    ability,
                    command: None,
                });
                continue;
            }
            if next_item >= 0x8000 || *next_message >= 0x7ffe {
                return Err(invalid(format!(
                    "{}: no item or message id is left",
                    c.name
                )));
            }
            let slot = free.next().ok_or_else(|| {
                invalid(format!(
                    "{}: the save has no free place left for another new item's count",
                    c.name
                ))
            })?;
            let stat = base.equipment_stats_id().map(|_| {
                let id = next_stat;
                next_stat += 1;
                id
            });
            // (A recipe that names another command keeps that one.)
            let named = c.row.iter().rev().find(|(at, ..)| *at == 0x10);
            let own = base.kind == CONSUMABLE_KIND
                && base.command != 0
                && named.is_none_or(|&(_, v, _)| v == base.command);
            let command = (own && next_item < ITEM_COMMAND).then_some(next_item | ITEM_COMMAND);
            out.push(ItemNumbers {
                item: next_item,
                slot,
                stat,
                name: *next_message,
                help: *next_message + 1,
                ability,
                command,
            });
            next_item += 1;
            *next_message += 2;
        }
        Ok(out)
    }

    fn pick(&self, read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<Numbered> {
        let mut next_message = self.first_message(read)?;
        let mut next_item = 0;
        let picked = self.pick_abilities(read, &mut next_message, &mut next_item)?;
        let made: Vec<((String, String), u16)> = self
            .attacks
            .iter()
            .zip(&picked)
            .filter_map(|(a, n)| {
                let u = a.unlock.as_ref()?;
                Some(((u.owner.clone(), u.ability.clone()), n.as_ref()?.item))
            })
            .collect();
        let mut abilities = picked.into_iter();
        let mut next_motion = 0usize;
        let mut next_attack = 0u16;
        let mut seen: Vec<&str> = Vec::new();
        // (set, ids in use)
        let mut records: Vec<((String, usize), Vec<u8>)> = Vec::new();
        for a in &self.attacks {
            for set in [&a.body_set, &a.weapon_set] {
                if !seen.contains(&set.as_str()) {
                    seen.push(set);
                    next_motion = next_motion.max(motion_count(&read(set)?)?);
                }
            }
            if !seen.contains(&a.battle_file.as_str()) {
                seen.push(&a.battle_file);
                let battle = bar::parse_bar(&read(&a.battle_file)?)?;
                next_attack = next_attack.max(attack_rows(entry(&battle, b"atkp")?)?.1 + 1);
            }
            let key = (a.battle_file.clone(), a.record_set);
            if !records.iter().any(|(k, _)| *k == key) {
                let battle = bar::parse_bar(&read(&a.battle_file)?)?;
                records.push((key, record_ids(entry(&battle, b"ptya")?, a.record_set)?));
            }
        }
        let mut out = Vec::with_capacity(self.attacks.len());
        let mut named: Vec<(&AttackCreation, Vec<AttackRow>, Vec<String>)> = Vec::new();
        for a in &self.attacks {
            let (animation, like_record, hit_rows) = resolve(a, read, &mut named)?;
            let motion = u16::try_from(next_motion)
                .ok()
                .filter(|m| *m < 4000)
                .ok_or_else(|| invalid("no motion number is left"))?;
            next_motion += 1;
            let ids = &mut records
                .iter_mut()
                .find(|(k, _)| k.0 == a.battle_file && k.1 == a.record_set)
                .expect("listed above")
                .1;
            let record = (0..=u8::MAX)
                .rev()
                .take_while(|id| !ids.contains(id))
                .last()
                .ok_or_else(|| invalid(format!("{}: no attack id is left in the set", a.name)))?;
            ids.push(record);
            let mut attacks = Vec::with_capacity(a.hits.len());
            for _ in &a.hits {
                attacks.push(next_attack);
                next_attack = next_attack
                    .checked_add(1)
                    .ok_or_else(|| invalid("no attack row id is left"))?;
            }
            out.push(Numbers {
                motion,
                record,
                attacks,
                animation,
                like_record,
                hit_rows,
                ability: abilities.next().flatten(),
                sequence: None,
            });
        }
        // The sequences, once every created attack has its record: an
        // attack named there is another creation or one of the game's.
        for (i, a) in self.attacks.iter().enumerate() {
            // (A sequence switched off is not used, so not looked up.)
            if !a.sequence.on {
                continue;
            }
            let made: Vec<(&AttackCreation, u8)> = self
                .attacks
                .iter()
                .zip(&out)
                .filter(|(o, _)| o.battle_file == a.battle_file && o.record_set == a.record_set)
                .map(|(o, n)| (o, n.record))
                .collect();
            let ids = sequence_ids(a, &made, read, &mut named)?;
            out[i].sequence = Some(ids);
        }
        let spells = self.pick_spells(read, &mut next_attack, &mut next_message)?;
        let items = self.pick_items(read, &mut next_message, next_item, &made)?;
        Ok((out, spells, items))
    }

    /// The game file at `path` (`old`: its bytes as read, other mods'
    /// changes included) with every creation's part in it added.
    pub fn apply(
        &self,
        path: &str,
        old: &[u8],
        read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
    ) -> io::Result<Vec<u8>> {
        let numbers = self.number(read).map_err(invalid)?;
        let mut out = old.to_vec();
        // Each new ability once, though several attacks may need it.
        let mut made: Vec<u16> = Vec::new();
        for (a, n) in self.attacks.iter().zip(numbers) {
            let named = |e: io::Error| invalid(format!("{}: {e}", a.name));
            if let (Some(u), Some(ability)) = (&a.unlock, &n.ability)
                && !made.contains(&ability.item)
            {
                made.push(ability.item);
                if path == u.system_file {
                    out = system_with(&out, u, ability).map_err(named)?;
                }
                if u.message_files.iter().any(|file| file == path) {
                    let texts = [(ability.name, &u.ability), (ability.help, &u.help)];
                    out = messages_with(&out, &texts).map_err(named)?;
                }
                if path == a.battle_file {
                    out = member_with(&out, u, ability).map_err(named)?;
                }
            }
            if path == a.battle_file {
                out = battle_with(&out, a, n).map_err(named)?;
            }
            let speed = a.speed.unwrap_or(1.);
            // The move's own mix of animations, when it has one.
            let mix = if path == a.body_set || path == a.weapon_set {
                mixed(a, read).map_err(named)?
            } else {
                None
            };
            if path == a.body_set
                && let Some(frames) = &mix
            {
                let payload = crate::clip_import::raw_motion(frames).map_err(named)?;
                out = copy_motion(&out, n.animation, n.motion, &|slot| {
                    with_move_triggers(
                        &crate::clip_import::with_motion(slot, &payload)?,
                        &a.timeline,
                    )
                })
                .map_err(named)?;
            } else if path == a.body_set {
                match &a.clip {
                    Some(clip) => {
                        let model = a.body_set.replace(".mset", ".mdlx");
                        let (parents, rest) =
                            crate::clip_import::skeleton_of_file(&read(&model)?).map_err(named)?;
                        let frames = crate::clip_import::on_skeleton(clip, &parents, &rest)
                            .map_err(named)?;
                        let payload = crate::clip_import::raw_motion(&frames).map_err(named)?;
                        out = copy_motion(&out, n.animation, n.motion, &|slot| {
                            with_move_triggers(
                                &crate::clip_import::with_motion(slot, &payload)?,
                                &a.timeline,
                            )
                        })
                        .map_err(named)?;
                    }
                    None => {
                        // (Another set of the same skeleton: its motion.)
                        let other = match &a.animation_set {
                            Some(set) => Some(read(set).map_err(named)?),
                            None => None,
                        };
                        out = copy_motion_from(
                            &out,
                            other.as_deref(),
                            n.animation,
                            n.motion,
                            &|slot| respeed(&with_move_triggers(slot, &a.timeline)?, speed),
                        )
                        .map_err(named)?;
                    }
                }
            }
            if path == a.weapon_set {
                // A hit with a volume of its own is the move runner's, not
                // a weapon window.
                // Each window's shape where the copied slot has none: the
                // one the swing the hit is like uses.
                let hits: Vec<(&Hit, u16, i16)> = a
                    .hits
                    .iter()
                    .zip(n.attacks.iter().copied())
                    .zip(n.hit_rows.iter().copied())
                    .filter(|((h, _), _)| h.shape.is_none())
                    .map(|((h, id), row)| (h, id, hit_source(&out, row).map_or(0, |s| s.1)))
                    .collect();
                if mix.is_some()
                    || a.animation_set.is_some()
                    || !has_motion(&out, n.animation).map_err(named)?
                {
                    // The weapon has no motion of its own for this
                    // animation: it is held in the hand as the swing the
                    // first hit is like holds it at its start, for the
                    // body's length. [rewrite design]
                    let from = n
                        .hit_rows
                        .first()
                        .and_then(|row| hit_source(&out, *row))
                        .or_else(|| hit_source(&out, u16::MAX))
                        .map(|s| s.0)
                        .ok_or_else(|| named(invalid("the weapon has no motion to hold")))?;
                    let (frames, speed) = match (&a.clip, &mix) {
                        (_, Some(mix)) => (mix.len(), 1.),
                        (Some(clip), None) => (clip.frames.len(), 1.),
                        (None, None) => {
                            let set = a.animation_set.as_deref().unwrap_or(&a.body_set);
                            let body = read(set).map_err(named)?;
                            let frames = motion_frames(&body, n.animation).map_err(named)?;
                            (frames, speed.max(0.01))
                        }
                    };
                    let frames = (frames as f32 / speed).round() as usize;
                    let at = |f: i16| {
                        if f < 0 {
                            f
                        } else {
                            (f32::from(f) / speed).round().min(f32::from(i16::MAX)) as i16
                        }
                    };
                    let timed: Vec<Hit> = hits
                        .iter()
                        .map(|(h, ..)| Hit {
                            frames: h.frames.map(at),
                            ..(*h).clone()
                        })
                        .collect();
                    let hits: Vec<(&Hit, u16, i16)> = timed
                        .iter()
                        .zip(&hits)
                        .map(|(h, (_, id, shape))| (h, *id, *shape))
                        .collect();
                    let model = a.weapon_set.replace(".mset", ".mdlx");
                    let skin =
                        crate::clip_import::skinning_of_file(&read(&model)?).map_err(named)?;
                    out = copy_motion(&out, from, n.motion, &|slot| {
                        retime_hits(&held_weapon(slot, &skin, frames)?, &hits)
                    })
                    .map_err(named)?;
                    continue;
                }
                match &a.clip {
                    // The body plays an imported animation: the weapon is
                    // held in the hand joint as the copied motion holds it
                    // at its start, for the clip's length, rather than
                    // swinging the copied motion's way. [rewrite design]
                    Some(clip) => {
                        let model = a.weapon_set.replace(".mset", ".mdlx");
                        let skin =
                            crate::clip_import::skinning_of_file(&read(&model)?).map_err(named)?;
                        let frames = clip.frames.len();
                        out = copy_motion(&out, n.animation, n.motion, &|slot| {
                            retime_hits(&held_weapon(slot, &skin, frames)?, &hits)
                        })
                        .map_err(named)?;
                    }
                    None => {
                        out = copy_motion(&out, n.animation, n.motion, &|slot| {
                            respeed(&retime_hits(slot, &hits)?, speed)
                        })
                        .map_err(named)?;
                    }
                }
            }
        }
        let spells = self.number_spells(read).map_err(invalid)?;
        for (s, n) in self.spells.iter().zip(spells) {
            let named = |e: io::Error| invalid(format!("{}: {e}", s.name));
            if path == s.battle_file {
                out = spell_battle_with(&out, s, n).map_err(named)?;
            }
            if path == s.system_file {
                out = spell_system_with(&out, s, n).map_err(named)?;
            }
            if s.message_files.iter().any(|file| file == path) {
                out = messages_with(&out, &[(n.name, &s.label)]).map_err(named)?;
            }
        }
        let items = self.number_items(read).map_err(invalid)?;
        for (c, n) in self.items.iter().zip(items) {
            let named = |e: io::Error| invalid(format!("{}: {e}", c.name));
            if path == c.system_file {
                out = item_system_with(&out, c, n).map_err(named)?;
            }
            if c.new && c.message_files.iter().any(|file| file == path) {
                let texts = [(n.name, &c.label), (n.help, &c.help)];
                out = messages_with(&out, &texts).map_err(named)?;
            }
        }
        Ok(out)
    }
}

/// `03system.bin` with an item creation: a new item's row (a copy of the
/// item it is like, with its own numbers and changes, after the table's
/// last row) and its numbers row (after the last), or the ability given to
/// one of the game's items.
fn item_system_with(system: &[u8], c: &ItemCreation, n: &ItemNumbers) -> io::Result<Vec<u8>> {
    let archive = bar::parse_bar(system)?;
    let table = entry(&archive, b"item")?;
    let count = word(table, 4)? as usize;
    let items_end = 8 + count * ITEM_ROW;
    let stats_count = word(table, items_end + 4)? as usize;
    let stats_end = items_end + 8 + stats_count * STAT_ROW;
    if stats_end > table.len() {
        return Err(invalid("the item table is cut short"));
    }
    let rows = table[8..items_end].as_chunks::<ITEM_ROW>().0;
    let base = rows
        .iter()
        .find(|r| u16::from_le_bytes([r[0], r[1]]) == c.like)
        .ok_or_else(|| invalid(format!("the game has no item {}", c.like)))?;
    let base_stat = item_table::read(table)?
        .into_iter()
        .find(|i| i.id == c.like)
        .and_then(|i| i.equipment_stats_id());
    let stat_rows = table[items_end + 8..stats_end].as_chunks::<STAT_ROW>().0;
    let find_stat = |id: u16| {
        stat_rows
            .iter()
            .position(|r| u16::from_le_bytes([r[0], r[1]]) == id)
    };
    let mut out = table.to_vec();
    if !c.new {
        // The game's item keeps its row; its numbers row gives the ability.
        if let (Some(ability), Some(at)) = (n.ability, base_stat.and_then(find_stat)) {
            let at = items_end + 8 + at * STAT_ROW;
            out[at + 2..at + 4].copy_from_slice(&ability.to_le_bytes());
        }
        return Ok(with_entry(archive, Some(b"item"), out));
    }
    let mut row = *base;
    let stat_field = match row[2] {
        2..=13 => Some(6),
        14..=15 => Some(4),
        _ => None,
    };
    for &(at, value, width) in &c.row {
        if at < 2 || at + usize::from(width) > ITEM_ROW || Some(at) == stat_field {
            continue;
        }
        if width == 1 {
            row[at] = value as u8;
        } else {
            row[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
    }
    let like_command = u16::from_le_bytes([row[0x10], row[0x11]]);
    let message =
        |old: usize, new: u16| (u16::from_le_bytes([row[old], row[old + 1]]) & 0x8000) | new;
    let (name, help) = (message(8, n.name), message(0xa, n.help));
    row[0..2].copy_from_slice(&n.item.to_le_bytes());
    row[8..10].copy_from_slice(&name.to_le_bytes());
    row[0xa..0xc].copy_from_slice(&help.to_le_bytes());
    row[0x12..0x14].copy_from_slice(&n.slot.to_le_bytes());
    // Its command: the copied item's, with its own number and name. (A mod
    // may have pointed the copied item at one that is not there or uses no
    // item: then it keeps that number, as the copied item does.)
    let own_command = match n.command {
        Some(command) => command_rows(entry(&archive, b"cmd\0")?)?
            .iter()
            .find(|r| {
                u16::from_le_bytes([r[0], r[1]]) == like_command
                    && u16::from_le_bytes([r[2], r[3]]) == ITEM_EXECUTE
            })
            .map(|r| (command, *r)),
        None => None,
    };
    if let Some((command, _)) = own_command {
        row[0x10..0x12].copy_from_slice(&command.to_le_bytes());
    }
    if let (Some(field), Some(stat)) = (stat_field, n.stat) {
        row[field..field + 2].copy_from_slice(&stat.to_le_bytes());
    }
    let mut stat_row = None;
    if let Some(stat) = n.stat {
        let mut new = base_stat
            .and_then(find_stat)
            .map_or([0u8; STAT_ROW], |at| stat_rows[at]);
        new[0..2].copy_from_slice(&stat.to_le_bytes());
        for &(at, value) in &c.stats {
            if (4..STAT_ROW).contains(&at) {
                new[at] = value;
            }
        }
        if let Some(ability) = n.ability {
            new[2..4].copy_from_slice(&ability.to_le_bytes());
        }
        stat_row = Some(new);
    }
    let mut table_out = Vec::with_capacity(table.len() + ITEM_ROW + STAT_ROW);
    table_out.extend(&table[..items_end]);
    table_out.extend(row);
    table_out.extend(&table[items_end..stats_end]);
    if let Some(new) = stat_row {
        table_out.extend(new);
    }
    table_out.extend(&table[stats_end..]);
    table_out[4..8].copy_from_slice(&(count as u32 + 1).to_le_bytes());
    if stat_row.is_some() {
        let at = items_end + ITEM_ROW + 4;
        table_out[at..at + 4].copy_from_slice(&(stats_count as u32 + 1).to_le_bytes());
    }
    let commands = match own_command {
        Some((command, mut row)) => {
            let cmd = entry(&archive, b"cmd\0")?;
            row[0..2].copy_from_slice(&command.to_le_bytes());
            row[8..12].copy_from_slice(&u32::from(name).to_le_bytes());
            Some(with_row(cmd, COMMAND_ROW, &row)?)
        }
        None => None,
    };
    let out = with_entry(archive, Some(b"item"), table_out);
    Ok(match commands {
        Some(cmd) => with_entry(bar::parse_bar(&out)?, Some(b"cmd\0"), cmd),
        None => out,
    })
}

/// `00battle.bin` with the creation's attack rows and its record.
fn battle_with(battle: &[u8], a: &AttackCreation, n: &Numbers) -> io::Result<Vec<u8>> {
    let mut archive = bar::parse_bar(battle)?;
    let mut atkp = entry(&archive, b"atkp")?.to_vec();
    for ((hit, id), like) in a.hits.iter().zip(&n.attacks).zip(&n.hit_rows) {
        atkp = add_attack(&atkp, hit, *like, *id)?;
    }
    let ptya = entry(&archive, b"ptya")?.to_vec();
    let ids = record_ids(&ptya, a.record_set)?;
    let index = ids
        .iter()
        .position(|id| *id == n.like_record)
        .ok_or_else(|| invalid(format!("the set has no attack {}", n.like_record)))?;
    let (offset, _) = record_set(&ptya, a.record_set)?;
    let at = offset + 4 + index * RECORD;
    let mut record: [u8; RECORD] = ptya[at..at + RECORD].try_into().unwrap();
    record[0] = n.record;
    // No stand-in record, the new motion, and its own ability or none.
    record[2] = 0xff;
    record[8..10].copy_from_slice(&n.motion.to_le_bytes());
    let bit = n.ability.map_or(0, |ability| ability.bit);
    record[0x40..0x42].copy_from_slice(&bit.to_le_bytes());
    let mut flags = u32::from_le_bytes(record[4..8].try_into().unwrap());
    for (bit, wanted) in [(FLAG_AIR, a.air), (FLAG_FINISHER, a.finisher)] {
        match wanted {
            Some(true) => flags |= bit,
            Some(false) => flags &= !bit,
            None => {}
        }
    }
    record[4..8].copy_from_slice(&flags.to_le_bytes());
    if let Some([near, far]) = a.distance {
        record[0x20..0x24].copy_from_slice(&near.to_le_bytes());
        record[0x24..0x28].copy_from_slice(&far.to_le_bytes());
    }
    if a.target == Some(true) {
        // Kind 1: tested against the current target only.
        record[1] = 1;
    }
    let at = ahead_of(&ptya, offset, index, &record);
    let ptya = insert_record(&ptya, a.record_set, at, &record)?;
    for item in &mut archive.items {
        match &item.name_bytes {
            b"atkp" => item.data = BarData::Bytes(atkp.clone()),
            b"ptya" => item.data = BarData::Bytes(ptya.clone()),
            _ => {}
        }
    }
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

/// Where a created record goes in its set: before its `like` (`index`),
/// or before the first record ahead of that one which the game's chooser
/// could play in its place (record +1 is 1-3, the same ground or air and
/// finisher kind, no ability of its own). The game plays the first record
/// that fits in list order, so without this an earlier game attack of the
/// same kind (ground-finisher-1 before ground-finisher-2, any enemy in
/// reach) would always win and the created attack never play.
fn ahead_of(ptya: &[u8], offset: usize, index: usize, record: &[u8; RECORD]) -> usize {
    let kind =
        |r: &[u8]| u32::from_le_bytes(r[4..8].try_into().unwrap()) & (FLAG_AIR | FLAG_FINISHER);
    let wanted = kind(record);
    (0..index)
        .find(|&i| {
            let at = offset + 4 + i * RECORD;
            let r = &ptya[at..at + RECORD];
            (1..=3).contains(&r[1]) && kind(r) == wanted && r[0x40..0x42] == [0, 0]
        })
        .unwrap_or(index)
}

/// The message list in a system message file (its one filled entry).
fn messages_of(archive: &bar::Bar) -> io::Result<&[u8]> {
    archive
        .items
        .iter()
        .find_map(|item| match &item.data {
            BarData::Bytes(bytes) if bytes.len() >= 8 => Some(bytes.as_slice()),
            _ => None,
        })
        .ok_or_else(|| invalid("the message file holds no messages"))
}

/// `archive` written again with the entry named `name` (any: `None`, the
/// first filled one) replaced by `bytes`.
fn with_entry(mut archive: bar::Bar, name: Option<&[u8; 4]>, bytes: Vec<u8>) -> Vec<u8> {
    let found = archive.items.iter_mut().find(|item| match name {
        Some(name) => item.name_bytes == *name,
        None => matches!(&item.data, BarData::Bytes(b) if b.len() >= 8),
    });
    if let Some(item) = found {
        item.data = BarData::Bytes(bytes);
    }
    archive.layout = None;
    bar::write_bar(&archive)
}

/// `03system.bin` with the new ability's item row: a copy of the game's
/// first action ability with its own id, bit, cost, name and help text,
/// placed after the last action ability.
fn system_with(system: &[u8], u: &Unlock, n: &AbilityNumbers) -> io::Result<Vec<u8>> {
    let archive = bar::parse_bar(system)?;
    let table = entry(&archive, b"item")?;
    let items = item_table::read(table)?;
    let action =
        |i: &&item_table::Item| i.kind == ABILITY_KIND && i.weapon_stats as u8 == ACTION_ABILITY;
    let model = items
        .iter()
        .position(|i| action(&i))
        .ok_or_else(|| invalid("the game has no action ability to model the new one on"))?;
    let after = items.iter().rposition(|i| action(&i)).unwrap_or(model);
    let at = |index: usize| 8 + index * ITEM_ROW;
    let mut row = table[at(model)..at(model + 1)].to_vec();
    // (A name's top bit is kept: the game's ability names all carry it.)
    let message =
        |old: usize, new: u16| (u16::from_le_bytes([row[old], row[old + 1]]) & 0x8000) | new;
    let (name, help) = (message(8, n.name), message(0xa, n.help));
    row[0..2].copy_from_slice(&n.item.to_le_bytes());
    row[4..6].copy_from_slice(&n.bit.to_le_bytes());
    row[6] = ACTION_ABILITY;
    row[7] = u.ap;
    row[8..10].copy_from_slice(&name.to_le_bytes());
    row[0xa..0xc].copy_from_slice(&help.to_le_bytes());
    let mut out = Vec::with_capacity(table.len() + ITEM_ROW);
    out.extend(&table[..at(after + 1)]);
    out.extend(row);
    out.extend(&table[at(after + 1)..]);
    out[4..8].copy_from_slice(&(items.len() as u32 + 1).to_le_bytes());
    Ok(with_entry(archive, Some(b"item"), out))
}

/// The highest message id of a system message file.
fn highest_message(file: &[u8]) -> io::Result<u16> {
    let archive = bar::parse_bar(file)?;
    Ok(message::read_messages(messages_of(&archive)?)?
        .entries
        .iter()
        .map(|m| m.id as u16 & 0x7fff)
        .max()
        .unwrap_or(0))
}

/// A system message file with new messages: each an id and its text.
fn messages_with(file: &[u8], texts: &[(u16, &String)]) -> io::Result<Vec<u8>> {
    if file.is_empty() {
        return Err(invalid(
            "the installed game has no message file in this language; its text is left out",
        ));
    }
    let archive = bar::parse_bar(file)?;
    let mut changes = Vec::with_capacity(texts.len());
    for (id, text) in texts {
        changes.push((*id, message_write::encode_text(text)?));
    }
    let list = message_write::patch_messages(messages_of(&archive)?, &changes)?;
    Ok(with_entry(archive, None, list))
}

/// The records of a `magc` table.
fn spell_rows(magc: &[u8]) -> io::Result<&[[u8; SPELL_ROW]]> {
    let count = word(magc, 4)? as usize;
    magc.get(8..8 + count * SPELL_ROW)
        .map(|rows| rows.as_chunks::<SPELL_ROW>().0)
        .ok_or_else(|| invalid("the spell table is cut short"))
}

/// The rows of a command table.
fn command_rows(cmd: &[u8]) -> io::Result<&[[u8; COMMAND_ROW]]> {
    let count = word(cmd, 4)? as usize;
    cmd.get(8..8 + count * COMMAND_ROW)
        .map(|rows| rows.as_chunks::<COMMAND_ROW>().0)
        .ok_or_else(|| invalid("the command table is cut short"))
}

/// A table of a count at +4 and rows from +8 with `row` added after its
/// last row.
fn with_row(table: &[u8], size: usize, row: &[u8]) -> io::Result<Vec<u8>> {
    let count = word(table, 4)? as usize;
    let end = 8 + count * size;
    if end > table.len() {
        return Err(invalid("a table's count runs past its end"));
    }
    let mut out = Vec::with_capacity(table.len() + size);
    out.extend(&table[..end]);
    out.extend(row);
    out.extend(&table[end..]);
    out[4..8].copy_from_slice(&(count as u32 + 1).to_le_bytes());
    Ok(out)
}

/// `00battle.bin` with the new spell's record (the copied tier's with its
/// own magic type and command, owned without an element item) and its
/// copies of the base program's attack rows.
fn spell_battle_with(battle: &[u8], s: &SpellCreation, n: &SpellNumbers) -> io::Result<Vec<u8>> {
    let mut archive = bar::parse_bar(battle)?;
    let magc = entry(&archive, b"magc")?;
    let rows = spell_rows(magc)?;
    let find = |(base, tier): (u8, u8)| {
        rows.iter()
            .find(|r| r[0] == base && r[1] == tier && r[2] == 0)
            .ok_or_else(|| invalid(format!("the game has no tier {tier} of spell {base}")))
    };
    let mut magc = magc.to_vec();
    for &(tier, command, _) in &n.tiers {
        let mut record = *find((s.base, tier))?;
        record[0] = n.magic_type;
        record[0x24..0x26].copy_from_slice(&0u16.to_le_bytes());
        record[0x26..0x28].copy_from_slice(&command.to_le_bytes());
        for (from, range) in [
            (s.look, SPELL_FILE),
            (s.moves, SPELL_MOTIONS),
            (s.voice, SPELL_VOICES),
        ] {
            if let Some(other) = from {
                let other = find(other)?;
                record[range.clone()].copy_from_slice(&other[range]);
            }
        }
        magc = with_row(&magc, SPELL_ROW, &record)?;
    }
    let mut atkp = entry(&archive, b"atkp")?.to_vec();
    // A row's tier is its sub-number's place: 2 x tier - 2.
    let tiers = s.tier_list();
    let percent = |sub: u16| {
        let tier = (sub / 2 + 1) as u8;
        let own = tiers.iter().find(|t| t.0 == tier).and_then(|t| t.2);
        u32::from(own.or(s.power).unwrap_or(100))
    };
    for &(like, id) in &n.attacks {
        let power = |sub: u16, old: u16| {
            (u32::from(old) * percent(sub) / 100).min(u32::from(u16::MAX)) as u16
        };
        atkp = copy_rows(&atkp, like, id, &power, s.element)?;
    }
    // Timeline hits with hit effects of their own: a copy of the spell's
    // row each hits with, with its changes (its power and element stay
    // the spell's).
    for (i, hit) in s.hits.iter().enumerate() {
        let Some(own) = n.hit_rows.get(i).copied().filter(|r| *r != 0) else {
            continue;
        };
        let plain = Hit {
            power: None,
            element: None,
            ..hit.clone()
        };
        atkp = add_attack(&atkp, &plain, n.spell_row(&hit.like), own)?;
    }
    for item in &mut archive.items {
        match &item.name_bytes {
            b"atkp" => item.data = BarData::Bytes(atkp.clone()),
            b"magc" => item.data = BarData::Bytes(magc.clone()),
            _ => {}
        }
    }
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

/// `03system.bin` with the new spell's commands, one per tier: each the
/// copied tier's with its own id, magic type, name and cost.
fn spell_system_with(system: &[u8], s: &SpellCreation, n: &SpellNumbers) -> io::Result<Vec<u8>> {
    let archive = bar::parse_bar(system)?;
    let mut cmd = entry(&archive, b"cmd\0")?.to_vec();
    let tiers = s.tier_list();
    for &(tier, command, like_command) in &n.tiers {
        let mut row = *command_rows(&cmd)?
            .iter()
            .find(|r| u16::from_le_bytes([r[0], r[1]]) == like_command)
            .ok_or_else(|| invalid(format!("the game has no command {like_command}")))?;
        row[0..2].copy_from_slice(&command.to_le_bytes());
        row[4..6].copy_from_slice(&i16::from(n.magic_type).to_le_bytes());
        // (The name keeps the bits above the message's number.)
        let name =
            (u32::from_le_bytes([row[8], row[9], row[10], row[11]]) & !0x7fff) | u32::from(n.name);
        row[8..12].copy_from_slice(&name.to_le_bytes());
        let cost = tiers
            .iter()
            .find(|t| t.0 == tier)
            .and_then(|t| t.1)
            .or(s.cost);
        if let Some(cost) = cost {
            row[0x1c] = cost;
        }
        cmd = with_row(&cmd, COMMAND_ROW, &row)?;
    }
    Ok(with_entry(archive, Some(b"cmd\0"), cmd))
}

/// `00battle.bin` with the new ability in the first free place of each of
/// the member's starting ability lists.
fn member_with(battle: &[u8], u: &Unlock, n: &AbilityNumbers) -> io::Result<Vec<u8>> {
    let archive = bar::parse_bar(battle)?;
    let mut plrp = entry(&archive, b"plrp")?.to_vec();
    let count = word(&plrp, 4)? as usize;
    if 8 + count * MEMBER_ROW > plrp.len() {
        return Err(invalid("the starting ability table is cut short"));
    }
    let mut placed = 0;
    for row in plrp[8..8 + count * MEMBER_ROW]
        .as_chunks_mut::<MEMBER_ROW>()
        .0
    {
        if row[2] != u.member {
            continue;
        }
        let list = &mut row[MEMBER_ABILITIES..MEMBER_ABILITIES + MEMBER_SLOTS * 2];
        if let Some(slot) = list
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .find(|s| **s == [0, 0])
        {
            *slot = n.item.to_le_bytes();
            placed += 1;
        }
    }
    if placed == 0 {
        return Err(invalid("no starting ability list has a free place"));
    }
    Ok(with_entry(archive, Some(b"plrp"), plrp))
}

/// A motion slot's entry types: the motion and its triggers.
const MOTION: u16 = 9;
const TRIGGERS: u16 = 16;

/// Where a motion's frame window (first frame, last frame, frames a
/// second, the frame a loop returns to) starts in its bytes: after the
/// 0x90 reserved bytes and the four header words, at word 32 of an
/// interpolated motion's own header or word 16 of a stored one's
/// (`motion::InterpolatedMotion::frame_window`, `raw_motion`).
fn window_at(motion: &[u8]) -> io::Result<usize> {
    match word(motion, 0x90)? {
        0 => Ok(0x90 + 16 + 32 * 4),
        1 => Ok(0x90 + 16 + 16 * 4),
        kind => Err(invalid(format!("a motion of kind {kind} is not known"))),
    }
}

/// The frame window of the motion in a motion slot: its first and last
/// frame and its frames a second.
pub fn motion_window(slot: &[u8]) -> io::Result<[f32; 3]> {
    let archive = bar::parse_bar(slot)?;
    let motion = archive
        .items
        .iter()
        .find_map(|item| match &item.data {
            BarData::Bytes(bytes) if item.entry_type == MOTION && !bytes.is_empty() => Some(bytes),
            _ => None,
        })
        .ok_or_else(|| invalid("the slot holds no motion"))?;
    let at = window_at(motion)?;
    let number = |i: usize| word(motion, at + i * 4).map(f32::from_bits);
    Ok([number(0)?, number(1)?, number(2)?])
}

/// A motion's own bytes retimed to play `speed` times as fast. Its curves
/// keep their shape: every key time is divided by the speed and every
/// tangent, a slope per unit of key time (`motion_eval::sample_curve`), is
/// multiplied by it; the frame window's first, last and return frames are
/// divided. A motion stored frame by frame has no key times to move.
fn retime_motion(motion: &mut [u8], speed: f32) -> io::Result<()> {
    const BODY: usize = 0x90;
    if word(motion, BODY)? != 0 {
        return Err(invalid(
            "the animation is stored frame by frame, so its speed cannot be changed",
        ));
    }
    let header = |i: usize| word(motion, BODY + 16 + i * 4).map(|w| w as usize);
    let (times, count) = (BODY + header(13)?, header(4)?);
    let (tangents, tangents_end) = (BODY + header(15)?, BODY + header(16)?);
    let window = window_at(motion)?;
    if times + count * 4 > motion.len()
        || tangents > tangents_end
        || tangents_end > motion.len()
        || !(tangents_end - tangents).is_multiple_of(4)
    {
        return Err(invalid("the animation's key tables run past its end"));
    }
    let mut scale = |at: usize, by: f32| {
        let value = f32::from_le_bytes(motion[at..at + 4].try_into().unwrap()) * by;
        motion[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    for i in 0..count {
        scale(times + i * 4, 1. / speed);
    }
    for at in (tangents..tangents_end).step_by(4) {
        scale(at, speed);
    }
    for i in [0, 1, 3] {
        scale(window + i * 4, 1. / speed);
    }
    Ok(())
}

/// A motion slot played `speed` times as fast: the motion is retimed, and
/// every trigger's frame (the triggers count in sixtieths of a second) is
/// divided.
fn respeed(slot: &[u8], speed: f32) -> io::Result<Vec<u8>> {
    if speed == 1. {
        return Ok(slot.to_vec());
    }
    let mut archive = bar::parse_bar(slot)?;
    let moved = |frame: i16| {
        if frame < 0 {
            frame
        } else {
            (f32::from(frame) / speed).round().min(f32::from(i16::MAX)) as i16
        }
    };
    for item in &mut archive.items {
        let BarData::Bytes(bytes) = &mut item.data else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        if item.entry_type == MOTION {
            retime_motion(bytes, speed)?;
        } else if item.entry_type == TRIGGERS {
            let mut table = motion_trigger::read(bytes)?;
            for range in &mut table.ranges {
                range.start_frame = moved(range.start_frame);
                range.end_frame = moved(range.end_frame);
            }
            for frame in &mut table.frames {
                frame.frame = moved(frame.frame);
            }
            *bytes = motion_trigger::write(&table);
        }
    }
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

/// One of a character's attacks as the game's tables hold it.
#[derive(Debug, Clone, PartialEq)]
pub struct AttackRow {
    pub id: u8,
    /// How it is chosen (record +1): 1 against the current target, 2
    /// against any enemy in reach, 3 always, else only by the game's code.
    pub chosen: u8,
    pub air: bool,
    pub finisher: bool,
    /// Nearest and farthest distance to the target.
    pub distance: [f32; 2],
    pub animation: u16,
    /// The ability bit it needs (0: none).
    pub ability: u16,
    /// Its weapon's hit windows: first and last frame, and the attack row.
    pub hits: Vec<([i16; 2], u16)>,
}

/// The attacks of set `set` of `battle`'s `ptya`, in the order the game
/// tries them, each with the hit windows `weapon_set` gives its motion.
pub fn attack_table(battle: &[u8], weapon_set: &[u8], set: usize) -> io::Result<Vec<AttackRow>> {
    let archive = bar::parse_bar(battle)?;
    let ptya = entry(&archive, b"ptya")?;
    let (offset, records) = record_set(ptya, set)?;
    let slots = bar::read_bar(weapon_set)?;
    let mut out = Vec::with_capacity(records);
    for r in ptya[offset + 4..offset + 4 + records * RECORD]
        .as_chunks::<RECORD>()
        .0
    {
        let flags = u32::from_le_bytes(r[4..8].try_into().unwrap());
        let animation = u16::from_le_bytes([r[8], r[9]]);
        let float = |at: usize| f32::from_le_bytes(r[at..at + 4].try_into().unwrap());
        // The weapon's first filled slot of this motion.
        let mut hits = Vec::new();
        let slot = (0..4)
            .filter_map(|v| slots.entries.get(usize::from(animation) * 4 + v))
            .find(|e| e.offset > 0 && e.size > 0)
            .and_then(|e| weapon_set.get(e.offset as usize..e.offset as usize + e.size as usize));
        for table in slot
            .and_then(|anb| motion_trigger::inspect_anb(anb).ok())
            .unwrap_or_default()
        {
            for range in table
                .records
                .ranges
                .iter()
                .filter(|r| r.trigger == HIT_TRIGGER)
            {
                let row = range.parameters.first().copied().unwrap_or(0) as u16;
                hits.push(([range.start_frame, range.end_frame], row));
            }
        }
        out.push(AttackRow {
            id: r[0],
            chosen: r[1],
            air: flags & FLAG_AIR != 0,
            finisher: flags & FLAG_FINISHER != 0,
            distance: [float(0x20), float(0x24)],
            animation,
            ability: u16::from_le_bytes([r[0x40], r[0x41]]),
            hits,
        });
    }
    Ok(out)
}

/// The text of one of the game's messages, its commands left out.
pub fn plain_text(encoded: &[u8]) -> String {
    use crate::message_text::{InternationalContent as C, decode_international_system};
    let mut out = String::new();
    for segment in decode_international_system(encoded).unwrap_or_default() {
        match segment.content {
            C::Text(text) => out.push_str(&text),
            C::Complex(text) => out.push_str(text),
            _ => {}
        }
    }
    out.replace('\n', " ")
}

/// The texts of a system message file (`msg/<language>/sys.bar`), by id.
pub fn message_texts(file: &[u8]) -> io::Result<HashMap<u16, String>> {
    let archive = bar::parse_bar(file)?;
    let list = messages_of(&archive)?;
    Ok(message::read_messages(list)?
        .entries
        .iter()
        .filter_map(|m| {
            let start = m.source_offset as usize;
            let bytes = list.get(start..start + m.encoded_length as usize)?;
            Some((m.id as u16, plain_text(bytes)))
        })
        .collect())
}

/// The texts of a system message file by id, with their codes in OpenKH's
/// message syntax (`message_write::decode_text`): what a text change
/// starts from, so it keeps the game's own colours and icons.
pub fn message_codes(file: &[u8]) -> io::Result<HashMap<u16, String>> {
    let archive = bar::parse_bar(file)?;
    let list = messages_of(&archive)?;
    Ok(message::read_messages(list)?
        .entries
        .iter()
        .filter_map(|m| {
            let start = m.source_offset as usize;
            let bytes = list.get(start..start + m.encoded_length as usize)?;
            Some((m.id as u16, crate::message_write::decode_text(bytes)))
        })
        .collect())
}

/// The names of the game's abilities by their bit, from the item table of
/// `system` and the messages `texts`. (Of items sharing a bit, the last
/// with a name: the table's dummies come first.)
pub fn ability_names(
    system: &[u8],
    texts: &HashMap<u16, String>,
) -> io::Result<HashMap<u16, String>> {
    let archive = bar::parse_bar(system)?;
    let mut names = HashMap::new();
    for item in item_table::read(entry(&archive, b"item")?)? {
        if item.kind != ABILITY_KIND {
            continue;
        }
        if let Some(name) = texts.get(&(item.name & 0x7fff)).filter(|n| !n.is_empty()) {
            names.insert(item.amount, name.clone());
        }
    }
    Ok(names)
}

/// A name as a recipe writes it: lowercase letters, digits and dashes.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// A name for each attack of `table`, in its order. An attack that needs
/// an ability is named after it (`aerial-sweep`); the others by where they
/// are used and their place among those (`ground-1`, `air-finisher-2`). A
/// name used before gets `-2`, `-3` and so on. [rewrite design: the game
/// has no names for its attacks]
pub fn attack_names(table: &[AttackRow], abilities: &HashMap<u16, String>) -> Vec<String> {
    let mut names: Vec<String> = Vec::with_capacity(table.len());
    let mut plain = [0u32; 4];
    for row in table {
        let from_ability = abilities
            .get(&row.ability)
            .filter(|_| row.ability != 0)
            .map(|name| slug(name))
            .filter(|name| !name.is_empty());
        let base = from_ability.unwrap_or_else(|| {
            let group = usize::from(row.air) * 2 + usize::from(row.finisher);
            plain[group] += 1;
            format!(
                "{}{}-{}",
                if row.air { "air" } else { "ground" },
                if row.finisher { "-finisher" } else { "" },
                plain[group]
            )
        });
        let mut name = base.clone();
        let mut again = 1;
        while names.contains(&name) {
            again += 1;
            name = format!("{base}-{again}");
        }
        names.push(name);
    }
    names
}

/// A created attack's own name (its recipe's `name`, else its file's),
/// without the mod's.
pub fn created_name(a: &AttackCreation) -> &str {
    a.name.split_once(": ").map_or(a.name.as_str(), |(_, n)| n)
}

/// The record ids of the attacks a sequence names: the created attacks of
/// the same set with that name (an attack's variants share it; the name
/// as a recipe writes one too), else one of the game's (`attack_names`);
/// a number is a record id.
fn sequence_ids<'a>(
    a: &'a AttackCreation,
    made: &[(&AttackCreation, u8)],
    read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
    named: &mut Vec<(&'a AttackCreation, Vec<AttackRow>, Vec<String>)>,
) -> io::Result<SequenceIds> {
    let mut one = |p: &Pointer| -> io::Result<Vec<u8>> {
        let name = match p {
            Pointer::Number(n) => {
                return u8::try_from(*n)
                    .map(|id| vec![id])
                    .map_err(|_| invalid(format!("{}: the game has no attack {n}", a.name)));
            }
            Pointer::Name(name) => name.trim(),
        };
        let mine: Vec<u8> = made
            .iter()
            .filter(|(o, _)| {
                let own = created_name(o);
                own.eq_ignore_ascii_case(name) || slug(own) == slug(name)
            })
            .map(|(_, id)| *id)
            .collect();
        if !mine.is_empty() {
            return Ok(mine);
        }
        let known = named.iter().position(|(other, _, _)| {
            other.battle_file == a.battle_file
                && other.weapon_set == a.weapon_set
                && other.record_set == a.record_set
        });
        let at = match known {
            Some(at) => at,
            None => {
                let table =
                    attack_table(&read(&a.battle_file)?, &read(&a.weapon_set)?, a.record_set)?;
                let texts = message_texts(&read(&a.names_file)?)?;
                let names = attack_names(&table, &ability_names(&read(&a.system_file)?, &texts)?);
                named.push((a, table, names));
                named.len() - 1
            }
        };
        let (_, table, names) = &named[at];
        names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name))
            .map(|i| vec![table[i].id])
            .ok_or_else(|| {
                invalid(format!(
                    "{}: its sequence names \"{name}\", which is neither one of the game's attacks (see: kh2create list attacks) nor an attack of the mods",
                    a.name
                ))
            })
    };
    let q = &a.sequence;
    let mut list = |l: &[Pointer]| -> io::Result<Vec<u8>> {
        let mut ids = Vec::new();
        for p in l {
            ids.extend(one(p)?);
        }
        Ok(ids)
    };
    Ok(SequenceIds {
        after: list(&q.after)?,
        not_after: list(&q.not_after)?,
        with: list(&q.with)?,
        not_with: list(&q.not_with)?,
    })
}

/// What an attack creation points at, as numbers: the motion it copies,
/// the record it is like, and the attack row each hit copies. Names are
/// looked up among the character's attacks in the installed game (`read`),
/// read once for the creations of one character (`named`).
fn resolve<'a>(
    a: &'a AttackCreation,
    read: &dyn Fn(&str) -> io::Result<Vec<u8>>,
    named: &mut Vec<(&'a AttackCreation, Vec<AttackRow>, Vec<String>)>,
) -> io::Result<(u16, u8, Vec<u16>)> {
    let uses_names = [&a.animation, &a.like_record]
        .into_iter()
        .chain(a.hits.iter().map(|h| &h.like))
        .any(|p| matches!(p, Pointer::Name(_)));
    let known = named.iter().position(|(other, _, _)| {
        other.battle_file == a.battle_file
            && other.weapon_set == a.weapon_set
            && other.record_set == a.record_set
    });
    let at = match known {
        Some(at) => Some(at),
        None if !uses_names => None,
        None => {
            let table = attack_table(&read(&a.battle_file)?, &read(&a.weapon_set)?, a.record_set)?;
            let texts = message_texts(&read(&a.names_file)?)?;
            let names = attack_names(&table, &ability_names(&read(&a.system_file)?, &texts)?);
            named.push((a, table, names));
            Some(named.len() - 1)
        }
    };
    let attack = |name: &str| -> io::Result<&AttackRow> {
        let (_, table, names) = &named[at.expect("read above when a name is used")];
        names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name.trim()))
            .map(|i| &table[i])
            .ok_or_else(|| {
                invalid(format!(
                    "{}: the game has no attack named \"{name}\" (see: kh2create list attacks)",
                    a.name
                ))
            })
    };
    let animation = match &a.animation {
        Pointer::Number(n) => *n,
        Pointer::Name(name) => attack(name)?.animation,
    };
    let like_record = match &a.like_record {
        Pointer::Number(n) => u8::try_from(*n)
            .map_err(|_| invalid(format!("{}: the game has no attack {n}", a.name)))?,
        Pointer::Name(name) => attack(name)?.id,
    };
    let mut hit_rows = Vec::with_capacity(a.hits.len());
    for hit in &a.hits {
        hit_rows.push(match &hit.like {
            Pointer::Number(n) => *n,
            Pointer::Name(name) => {
                // `name#2`: the attack's second hit.
                let (name, which) = match name.rsplit_once('#') {
                    Some((name, which)) => (name, which.trim().parse::<usize>().ok()),
                    None => (name.as_str(), Some(1)),
                };
                let row = attack(name)?;
                which
                    .and_then(|k| row.hits.get(k.checked_sub(1)?))
                    .map(|hit| hit.1)
                    .ok_or_else(|| {
                        invalid(format!(
                            "{}: the attack \"{name}\" has {} hits of its own to copy",
                            a.name,
                            row.hits.len()
                        ))
                    })?
            }
        });
    }
    Ok((animation, like_record, hit_rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A look window eases in and out over 8 frames; a shake fades over
    /// its window and is still outside it.
    #[test]
    fn camera_windows_ease_and_fade() {
        let look = MoveCamera {
            frames: [0, 30],
            shake: false,
            strength: 0.,
        };
        assert_eq!(look.at(0.).0, 0.);
        assert_eq!(look.at(15.).0, 1.);
        assert!(look.at(4.).0 > 0.3 && look.at(4.).0 < 0.7);
        let shake = MoveCamera {
            frames: [10, 20],
            shake: true,
            strength: 12.,
        };
        assert_eq!(shake.at(5.).1, [0.; 2]);
        let early = shake.at(11.).1[0].abs().max(shake.at(11.).1[1].abs());
        let late = shake.at(19.).1[0].abs().max(shake.at(19.).1[1].abs());
        assert!(early <= 12. && late < 0.2, "{early} {late}");
    }

    /// A straight flying hit keeps its line; a homing one turns toward
    /// its target by at most its rate a frame and reaches it.
    #[test]
    fn a_flying_hit_flies_and_homes() {
        let straight = Travel {
            speed: 10.,
            direction: [0., 0., 1.],
            homing: 0.,
        };
        let (mut pos, mut dir) = ([0.; 3], [0., 0., 1.]);
        straight.step(&mut pos, &mut dir, Some([100., 0., 0.]));
        assert_eq!(pos, [0., 0., 10.]);
        let homing = Travel {
            homing: 0.2,
            ..straight
        };
        let (mut pos, mut dir) = ([0.; 3], [0., 0., 1.]);
        let target = [0., 0., -200.];
        homing.step(&mut pos, &mut dir, Some(target));
        let turned = dir[2].acos();
        assert!((turned - 0.2).abs() < 1e-4, "{turned}");
        let near = (0..80).any(|_| {
            homing.step(&mut pos, &mut dir, Some(target));
            let d: f32 = (0..3)
                .map(|i| (pos[i] - target[i]).powi(2))
                .sum::<f32>()
                .sqrt();
            d < 10.
        });
        assert!(near);
        assert_eq!(MoveAnchor::parse(&"hit 2".into()), Some(MoveAnchor::Hit(1)));
        assert_eq!(MoveAnchor::Hit(1).word(), serde_json::json!("hit 2"));
    }

    /// A move's sounds and rule windows land in a body slot's trigger
    /// table, after the windows it had, and read back as the game reads
    /// them; a slot with no table gets one.
    #[test]
    fn move_sounds_and_rules_become_body_triggers() {
        let old = motion_trigger::MotionTriggers {
            declared_frame_offset: 10,
            sequential_frame_offset: 10,
            ranges: vec![RangeTrigger {
                start_frame: 2,
                end_frame: 9,
                trigger: 11,
                parameters: vec![],
            }],
            frames: vec![],
            trailing_bytes: vec![],
        };
        let slot = |with: bool| {
            let mut items = vec![BarItem {
                entry_type: MOTION,
                index: 0,
                name_bytes: *b"A000",
                data: BarData::Bytes(vec![1, 2, 3, 4]),
            }];
            if with {
                items.push(BarItem {
                    entry_type: TRIGGERS,
                    index: 0,
                    name_bytes: *b"A000",
                    data: BarData::Bytes(motion_trigger::write(&old)),
                });
            }
            bar::write_bar(&bar::Bar {
                header_field_8: 0,
                header_field_12: 0,
                items,
                layout: None,
            })
        };
        let timeline = MoveTimeline {
            sounds: vec![MoveSound {
                bank: 500,
                sound: 3,
                frame: 12,
                shaped: None,
            }],
            rules: vec![MoveRule {
                frames: [4, 20],
                trigger: RULE_INVINCIBLE,
            }],
            ..MoveTimeline::default()
        };
        for with in [true, false] {
            let out = with_move_triggers(&slot(with), &timeline).unwrap();
            let read = motion_trigger::inspect_anb(&out).unwrap();
            assert_eq!(read.len(), 1);
            let t = &read[0].records;
            let last = t.ranges.last().unwrap();
            assert_eq!(
                (last.start_frame, last.end_frame, last.trigger),
                (4, 20, 27)
            );
            assert_eq!(t.ranges.len(), if with { 2 } else { 1 });
            assert_eq!(t.frames.len(), 1);
            assert_eq!(t.frames[0].trigger, SOUND_TRIGGER);
            assert_eq!(t.frames[0].frame, 12);
            assert_eq!(t.frames[0].parameters, vec![500, 3]);
        }
        // Nothing to add: the slot comes back as it was.
        assert_eq!(
            with_move_triggers(&slot(true), &MoveTimeline::default()).unwrap(),
            slot(true)
        );
    }

    /// A weapon motion whose slot carries no trigger table (as Sora's
    /// animation 67 has none) still takes a hit placed on the timeline: the
    /// copy gets a table with the hit's own window, its new row, and the
    /// shape of the swing the hit is like (found in another motion).
    #[test]
    fn a_weapon_slot_without_triggers_takes_the_timeline_hit() {
        let slot = |triggers: Option<motion_trigger::MotionTriggers>| {
            let mut items = vec![BarItem {
                entry_type: MOTION,
                index: 0,
                name_bytes: *b"W000",
                data: BarData::Bytes(vec![1, 2, 3, 4]),
            }];
            if let Some(t) = triggers {
                items.push(BarItem {
                    entry_type: TRIGGERS,
                    index: 0,
                    name_bytes: *b"W000",
                    data: BarData::Bytes(motion_trigger::write(&t)),
                });
            }
            bar::write_bar(&bar::Bar {
                header_field_8: 0,
                header_field_12: 0,
                items,
                layout: None,
            })
        };
        // Motion 0: a swing with a window of row 130 on shape 7. Motion 1:
        // a motion with no triggers at all.
        let swing = motion_trigger::MotionTriggers {
            declared_frame_offset: 4,
            sequential_frame_offset: 4,
            ranges: vec![RangeTrigger {
                start_frame: 10,
                end_frame: 18,
                trigger: HIT_TRIGGER,
                parameters: vec![130, 7],
            }],
            frames: Vec::new(),
            trailing_bytes: Vec::new(),
        };
        let item = |bytes: Vec<u8>| BarItem {
            entry_type: ANB,
            index: 1,
            name_bytes: *b"A000",
            data: BarData::Bytes(bytes),
        };
        let empty = || item(Vec::new());
        let set = bar::write_bar(&bar::Bar {
            header_field_8: 0,
            header_field_12: 0,
            items: vec![
                item(slot(Some(swing))),
                empty(),
                empty(),
                empty(),
                item(slot(None)),
                empty(),
                empty(),
                empty(),
            ],
            layout: None,
        });
        let hit = Hit {
            frames: [24, 40],
            like: Pointer::Number(130),
            power: Some(200),
            element: None,
            shape: None,
            on_hit: OnHit::default(),
        };
        let shape = hit_source(&set, 130).map_or(0, |s| s.1);
        assert_eq!(shape, 7);
        let hits = [(&hit, 2000u16, shape)];
        let out = copy_motion(&set, 1, 2, &|s| retime_hits(s, &hits)).unwrap();
        let inventory = bar::read_bar(&out).unwrap();
        let copied = &inventory.entries[8];
        let anb = &out[copied.offset as usize..(copied.offset + copied.size as i32) as usize];
        let tables = motion_trigger::inspect_anb(anb).unwrap();
        assert_eq!(tables.len(), 1);
        let windows: Vec<_> = tables[0]
            .records
            .ranges
            .iter()
            .map(|r| (r.start_frame, r.end_frame, r.trigger, r.parameters.clone()))
            .collect();
        assert_eq!(windows, vec![(24, 40, HIT_TRIGGER, vec![2000, 7])]);
        // A copied motion with no hits on the weapon stays as it was.
        assert_eq!(retime_hits(&slot(None), &[]).unwrap(), slot(None));
    }

    /// A synthetic item table of one Keyblade (id 41, count place 1, numbers
    /// row 7) and one key item: a new item copied from the Keyblade takes the
    /// next id, the last free count place, its own numbers row with the
    /// recipe's Strength and the ability, and keeps the rest.
    #[test]
    fn new_item_gets_its_own_row_count_place_and_numbers() {
        let mut items = vec![1, 0, 0, 0, 2, 0, 0, 0];
        let mut keyblade = [0u8; ITEM_ROW];
        keyblade[0] = 41;
        keyblade[2] = 2;
        keyblade[4] = 5; // weapon entry (model)
        keyblade[6] = 7; // numbers row
        keyblade[0x12] = 1;
        keyblade[0x14] = 3;
        let mut key_item = [0u8; ITEM_ROW];
        key_item[0] = 50;
        key_item[2] = 17;
        key_item[3] = 1;
        key_item[0x12] = (SAVE_COUNTS - 1) as u8; // a bit, not a count
        items.extend(keyblade);
        items.extend(key_item);
        items.extend([0, 0, 0, 0, 1, 0, 0, 0]);
        let mut stat = [0u8; STAT_ROW];
        stat[0] = 7;
        stat[4] = 3;
        stat[5] = 1;
        items.extend(stat);
        let system = bar::write_bar(&bar::Bar {
            header_field_8: 0,
            header_field_12: 0,
            items: vec![BarItem {
                entry_type: 2,
                index: 0,
                name_bytes: *b"item",
                data: BarData::Bytes(items),
            }],
            layout: None,
        });
        let creation = ItemCreation {
            name: "test".into(),
            owner: "mod".into(),
            system_file: "03system.bin".into(),
            message_files: Vec::new(),
            like: 41,
            new: true,
            label: "Sky Key".into(),
            help: String::new(),
            row: vec![(4, 9, 1)],
            stats: vec![(4, 42)],
            ability: Some(GivenAbility::Game(400)),
        };
        let set = Set::with_items(Vec::new(), Vec::new(), vec![creation]);
        let read = |_: &str| Ok(system.clone());
        let out = set.apply("03system.bin", &system, &read).unwrap();
        let table = bar::parse_bar(&out).unwrap();
        let BarData::Bytes(table) = &table.items[0].data else {
            panic!("no item table");
        };
        let rows = item_table::read(table).unwrap();
        let stats = item_table::read_stats(table).unwrap();
        assert_eq!(rows.len(), 3);
        let new = rows[2];
        assert_eq!(new.id, 51);
        assert_eq!(new.slot, SAVE_COUNTS - 1);
        assert_eq!(new.amount, 9);
        assert_eq!(new.picture, 3);
        assert_eq!(new.weapon_stats, 8);
        assert_eq!(stats.len(), 2);
        assert_eq!((stats[1].id, stats[1].strength, stats[1].magic), (8, 42, 1));
        assert_eq!(stats[1].ability, 400);
        assert_eq!(rows[0], item_table::read(table).unwrap()[0]);
    }

    /// New potions of two mods each work as the item they are based on, with
    /// their own amount and command; the game's items work as themselves.
    #[test]
    fn a_new_potion_works_as_its_base() {
        let mut items = vec![1, 0, 0, 0, 2, 0, 0, 0];
        for (id, amount, slot) in [(1u8, 40u8, 1u8), (3, 25, 2)] {
            let mut row = [0u8; ITEM_ROW];
            row[0] = id;
            row[4] = amount;
            row[8..10].copy_from_slice(&(0x8000 | u16::from(id)).to_le_bytes());
            row[0x10] = 20 + id;
            row[0x12] = slot;
            items.extend(row);
        }
        items.extend([0; 8]);
        let mut cmd = vec![2, 0, 0, 0, 2, 0, 0, 0];
        for id in [1u8, 3] {
            let mut row = [0u8; COMMAND_ROW];
            row[0] = 20 + id;
            row[2] = 3;
            row[4] = id;
            row[8] = id;
            row[9] = 0x80;
            cmd.extend(row);
        }
        let system = bar::write_bar(&bar::Bar {
            header_field_8: 0,
            header_field_12: 0,
            items: [(*b"item", items), (*b"cmd\0", cmd)]
                .map(|(name_bytes, bytes)| BarItem {
                    entry_type: 2,
                    index: 0,
                    name_bytes,
                    data: BarData::Bytes(bytes),
                })
                .into(),
            layout: None,
        });
        let creation = |owner: &str, like: u16, new: bool, amount: u16| ItemCreation {
            name: format!("{owner}: {like}"),
            owner: owner.into(),
            system_file: "03system.bin".into(),
            message_files: Vec::new(),
            like,
            new,
            label: "Potion".into(),
            help: String::new(),
            row: vec![(4, amount, 1)],
            stats: Vec::new(),
            ability: None,
        };
        let set = Set::with_items(
            Vec::new(),
            Vec::new(),
            vec![
                creation("one", 3, true, 7),
                creation("two", 1, true, 33),
                creation("two", 3, true, 90),
            ],
        );
        // Nothing is numbered before the game reads the table.
        assert_eq!(set.works_as(4), 4);
        let read = |_: &str| Ok(system.clone());
        let out = set.apply("03system.bin", &system, &read).unwrap();
        let out = bar::parse_bar(&out).unwrap();
        let BarData::Bytes(table) = &out.items[0].data else {
            panic!("no item table");
        };
        let rows: Vec<_> = item_table::read(table)
            .unwrap()
            .iter()
            .map(|r| (r.id, set.works_as(r.id), r.amount))
            .collect();
        assert_eq!(
            rows,
            [(1, 1, 40), (3, 3, 25), (4, 3, 7), (5, 1, 33), (6, 3, 90)]
        );
        // Each has a command of its own, a copy of its base's under its own
        // name; the game's items keep theirs.
        let BarData::Bytes(cmd) = &out.items[1].data else {
            panic!("no command table");
        };
        let commands = crate::command_table::read(cmd).unwrap();
        let own: Vec<_> = item_table::read(table)
            .unwrap()
            .iter()
            .map(|r| {
                let c = commands.iter().find(|c| c.id == r.command).unwrap();
                assert_eq!(c.name, u32::from(r.name));
                (r.command, c.execute, c.argument)
            })
            .collect();
        assert_eq!(
            own,
            [
                (21, 3, 1),
                (23, 3, 3),
                (0x4004, 3, 3),
                (0x4005, 3, 1),
                (0x4006, 3, 3)
            ]
        );
        assert_eq!(commands.len(), 5);
        // The copied item pointed by a mod at a command that is not there:
        // the new item keeps that number, and nothing else is lost.
        let mut bad = system.clone();
        let at = bad
            .windows(6)
            .position(|w| w == [1, 0, 0, 0, 40, 0])
            .unwrap();
        bad[at + 0x10] = 99;
        let out = set.apply("03system.bin", &bad, &read).unwrap();
        let out = bar::parse_bar(&out).unwrap();
        let BarData::Bytes(table) = &out.items[0].data else {
            panic!("no item table");
        };
        let own: Vec<_> = item_table::read(table)
            .unwrap()
            .iter()
            .map(|r| (r.id, r.command))
            .collect();
        assert_eq!(own, [(1, 99), (3, 23), (4, 0x4004), (5, 99), (6, 0x4006)]);
    }

    /// A hit's reaction, knockback, throw and interval are written into its
    /// own copies of the row it is like (each sub-row), and the game's own
    /// rows stay byte for byte as they were; a hit with none set copies the
    /// row as it is.
    #[test]
    fn hit_effects_change_only_the_created_rows() {
        let row = |sub: u8, id: u16| {
            let mut r = [0u8; ATTACK_ROW];
            r[0] = sub;
            r[2..4].copy_from_slice(&id.to_le_bytes());
            r[6..8].copy_from_slice(&100u16.to_le_bytes());
            r[0x0a] = 3;
            r[0x0c..0x0e].copy_from_slice(&20i16.to_le_bytes());
            r[0x26] = 0;
            r
        };
        let mut atkp = vec![0u8, 0, 0, 0, 3, 0, 0, 0];
        for r in [row(0, 130), row(1, 130), row(0, 131)] {
            atkp.extend(r);
        }
        atkp.extend([9, 9, 9, 9]);
        let mut hit = Hit {
            frames: [8, 20],
            like: Pointer::Number(130),
            power: None,
            element: None,
            shape: None,
            on_hit: OnHit {
                reaction: Some(4),
                knockback: Some(-12),
                throw: Some(6),
                interval: Some(5),
                hit_stop: Some(4),
                hp_back: Some(3),
                drive: Some(7),
            },
        };
        let out = add_attack(&atkp, &hit, 130, 2000).unwrap();
        assert_eq!(out[8..8 + 3 * ATTACK_ROW], atkp[8..8 + 3 * ATTACK_ROW]);
        assert_eq!(out[out.len() - 4..], [9, 9, 9, 9]);
        let rows = out[8..out.len() - 4].as_chunks::<ATTACK_ROW>().0;
        assert_eq!(rows.len(), 5);
        for (sub, new) in rows[3..].iter().enumerate() {
            assert_eq!(
                (new[0], u16::from_le_bytes([new[2], new[3]])),
                (sub as u8, 2000)
            );
            assert_eq!(new[0x0a], 4);
            assert_eq!(i16::from_le_bytes([new[0x0c], new[0x0d]]), -12);
            assert_eq!(i16::from_le_bytes([new[0x0e], new[0x0f]]), 6);
            assert_eq!(new[0x26], 5);
            assert_eq!((new[0x29], new[0x2f]), (7, 3));
            assert_eq!(new[6..8], 100u16.to_le_bytes());
        }
        hit.on_hit = OnHit::default();
        let plain = add_attack(&atkp, &hit, 130, 2000).unwrap();
        let rows = plain[8..plain.len() - 4].as_chunks::<ATTACK_ROW>().0;
        assert_eq!(rows[3][4..], row(0, 130)[4..]);
        assert_eq!(rows[4][4..], row(1, 130)[4..]);
    }

    /// Synthetic: a created ground finisher goes ahead of the first game
    /// record the chooser could play in its place (ground-finisher-1, any
    /// enemy), not just before its `like` (ground-finisher-2); an ability
    /// attack, an air one and one only the game's code plays are passed.
    #[test]
    fn a_created_attack_goes_ahead_of_its_rivals() {
        let rec = |id: u8, chosen: u8, flags: u32, ability: u16| {
            let mut r = [0u8; RECORD];
            r[0] = id;
            r[1] = chosen;
            r[4..8].copy_from_slice(&flags.to_le_bytes());
            r[0x40..0x42].copy_from_slice(&ability.to_le_bytes());
            r
        };
        let set = [
            rec(0, 1, 0, 0),
            rec(26, 2, FLAG_FINISHER, 94),
            rec(9, 2, FLAG_FINISHER | FLAG_AIR, 0),
            rec(37, 0, FLAG_FINISHER, 0),
            rec(2, 2, FLAG_FINISHER, 0),
            rec(3, 3, FLAG_FINISHER, 0),
        ];
        let mut ptya = (set.len() as u32).to_le_bytes().to_vec();
        for r in &set {
            ptya.extend(r);
        }
        let created = rec(200, 3, FLAG_FINISHER, 300);
        assert_eq!(ahead_of(&ptya, 0, 5, &created), 4);
        // Going ahead of ground-finisher-1 itself: nothing is ahead of it.
        assert_eq!(ahead_of(&ptya, 0, 4, &created), 4);
        // An air finisher goes ahead of the air one.
        let air = rec(201, 2, FLAG_FINISHER | FLAG_AIR, 300);
        assert_eq!(ahead_of(&ptya, 0, 5, &air), 2);
    }
}
