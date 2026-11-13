//! Playable source-bound test room: Sora walks/runs, jumps/lands and attacks
//! with motions read from the selected Steam installation.
//!
//! Every launch checks the selected source (executable and indexes rehashed,
//! each package byte read verified against the full-scan record), then decodes the
//! room, Sora's model/motion set and his PRTY/SSTM/PTYA records from it. The
//! controller (`player`) is a test-room profile: data-backed where a
//! public lead exists, explicit choices elsewhere. It is not a measured
//! reproduction of the installed game's movement or combat rules.
pub use crate::area::{self, AreaSource, LoadedArea, MapWorld};
pub use crate::load_timer::LoadTimer;
pub use bevy::{
    app::AppExit,
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::ImageSampler,
    input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    render::view::{
        NoIndirectDrawing,
        screenshot::{Screenshot, ScreenshotCaptured},
    },
};
pub use data::{
    bar, model_inspection, motion, object_collision, object_effect, objentry, original_payload,
    party_records, probe_source::ProbeSource, ptya, sklt, sprite_sequence,
};
pub use player::shadow::{self, ScriptRandom, Shadow};
pub use player::{
    Action, Clip, Clips, Input, Params, Player, TriangleWorld, World,
    follow_camera::{self, CameraInput, FollowCamera},
};
pub use player::{abilities, actor_physics, combat, magic};
pub use serde::Deserialize;
pub use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
pub use visual::area_fog::{AddFogged, FogMaterial, FogPlugin};
pub use visual::controller::{self, Pad};
pub use visual::enemy_gauge::EnemyGauge;
pub use visual::fade::{self, Fade};
pub use visual::field_command_menu::{self, CommandMenu, Decision, Item};
pub use visual::gauge::{Draw, FriendGauge, FriendStats, Gauge, GaugeStats, Texture};
pub use visual::hud::{self, Sheet, SystemFont};
pub use visual::input;
pub use visual::menu_screen::{self, Menu2ld};
pub use visual::overlay::{Ui2dFrame, Ui2dPlugin};
pub use visual::pause_menu::journal::{self, Curtain, Journal};
pub use visual::pause_menu::{self, Camp};
pub use visual::room::{CollisionTriangle, LoadedRoom, load_rooms, mesh, rgba_image};
pub use visual::sound::{self, Banks};

#[derive(Clone, Deserialize)]
pub struct Locator {
    pub index: String,
    pub ordinal: usize,
    pub name_hash: [u8; 16],
}
pub mod ability_inventory;
pub mod actor_push;
pub mod boss;
pub mod character_kit;
pub mod chest;
pub mod cleanup;
pub mod command_layout;
pub mod crowd;
pub mod current_event;
pub mod debug_menu;
pub mod field_tutorial;
pub mod light_cycle_race;
pub mod medal_scatter;
pub mod mickey;
pub mod mickey_deck;
pub mod mission_choice;
pub mod mission_readout;
pub mod nav_map;
pub mod piece;
pub mod pooh_room;
pub mod sora_capture;
pub mod spot_sounds;
pub mod struggle_orbs;
pub mod tutorial_pause;
pub use debug_menu::DebugMenu;
pub mod area_enemies;
pub mod deck_tour;
pub mod drive_fx;
pub mod drive_room;
pub mod drive_tour;
pub mod enemy_assets;
pub mod enemy_battle;
pub mod enemy_battle_hits;
pub mod enemy_battle_tour;
pub mod enemy_catalog;
pub mod enemy_combat;
pub mod enemy_gallery;
pub mod enemy_motion_fx;
pub mod enemy_prepare;
pub mod enemy_script;
pub mod enemy_target;
pub mod enemy_tour;
pub mod extension;
pub use extension::{RoomExtension, RoomHooks, RoomSet, hooks};
pub mod fighter;
pub use fighter::{Fighter, Vitals};
pub mod area_reset;
pub mod boss_fight;
mod bound_object;
pub mod carpet_room;
pub mod form_blade_sound;
pub mod game_over;
pub mod game_save;
pub mod gear;
pub mod gear_tour;
pub mod hud_compare;
pub mod item_drop_view;
pub mod item_room;
pub mod journal_model;
pub mod journal_tour;
pub mod level_growth;
pub mod limit_form_tour;
pub mod limit_tour;
pub mod magic_room;
pub mod magic_tour;
pub mod member_floor;
pub mod member_sound;
pub mod menu_friend;
pub mod minigame_room;
pub mod motion_sound;
pub mod npc_motion;
pub mod outfit;
pub mod party_anim_tour;
pub mod party_blade;
pub mod party_camp_tour;
pub mod party_hit_tour;
pub mod party_items_tour;
pub mod party_limit;
pub mod party_room;
pub mod perf_overlay;
pub mod prize_room;
pub mod reaction_command;
pub mod ride_tour;
pub mod rival;
pub mod room_planes;
pub mod second_deck;
pub mod sephiroth;
pub mod settings_room;
pub mod shop_room;
pub mod shortcut_menu;
pub mod skateboard_room;
pub mod soak_tour;
pub mod spell_fx;
pub mod status_forms;
pub mod story_events;
pub mod summon;
pub mod summon_tour;
pub mod victim_hit;
pub mod voice_partner;
pub mod voice_slot;
pub mod wall_hit;
pub mod weapon_trail;
pub mod world_map_camp;
pub mod world_menu_room;
pub mod world_player_tour;

pub fn player_object_default() -> String {
    "P_EX100".into()
}

#[derive(Deserialize)]
pub struct Config {
    pub schema_version: u32,
    pub source_content_identity: String,
    /// Paths relative to this configuration file.
    /// A game room (map) selection; omitted when `arena` is used.
    #[serde(default)]
    pub room_selection: Option<PathBuf>,
    /// A generated test arena instead of a game room.
    #[serde(default)]
    pub arena: Option<ArenaConfig>,
    /// A field area loaded by name the way the game loads it.
    #[serde(default)]
    pub area: Option<AreaConfig>,
    pub actor_selection: PathBuf,
    pub motion_set: Locator,
    pub battle_mode: bool,
    pub has_weapon: bool,
    pub battle: Locator,
    pub ptya_pointer: usize,
    /// Superseded: the attack is chosen from the whole PTYA set
    /// (player::ptya); kept only to read older configurations.
    #[serde(default)]
    pub ground_combo_ids: Vec<u8>,
    #[serde(default)]
    pub air_combo_ids: Vec<u8>,
    pub system: Locator,
    /// The player's own 00objentry model name; its +0x4e PRTY index selects
    /// the movement record (FUN_1403da940 → FUN_14040a480).
    #[serde(default = "player_object_default")]
    pub player_object_name: String,
    /// 00objentry locator and the object model name whose WeaponJoint byte
    /// names the actor joint carrying the weapon. Weapon-type entries carry
    /// a hand-like joint while player entries carry 1; that reading is a
    /// test-room inference from installed records, not observed routing.
    pub objentry: Locator,
    pub object_model_name: String,
    pub weapon_selection: PathBuf,
    /// The weapon's own motion set (W_EX010.mset); its clips share Sora's
    /// slot numbers and pose the weapon in the hand joint's space.
    #[serde(default)]
    pub weapon_motion_set: Option<Locator>,
    /// Character id (public dictionary: 1 = Sora) whose SKLT primary bone
    /// in the system archive carries the weapon. Without it the objentry
    /// byte above is used.
    #[serde(default)]
    pub sklt_character_id: Option<u32>,
    /// Field 2D sequence archive holding the 'gaug' HUD sequence
    /// (field2d/<lang>/<world>0field.2dd).
    #[serde(default)]
    pub hud: Option<Locator>,
    /// Character archive holding the 'face' sequence (obj/P_EX100.a.<lang>).
    #[serde(default)]
    pub face: Option<Locator>,
    /// Command menu sources.
    #[serde(default)]
    pub menu: Option<MenuSources>,
    /// Target enemy (test-room choice of placement).
    #[serde(default)]
    pub enemy: Option<EnemyConfig>,
    /// Optional spawn (x, probe height, z) in scene coordinates.
    #[serde(default)]
    pub spawn: Option<[f32; 3]>,
    /// Facing at that spawn (scene yaw); areas default to the entrance's.
    #[serde(default)]
    pub spawn_yaw: Option<f32>,
    /// Sound banks: `se/seNNN.win32.scd` entries, or object archives with
    /// the name of their `se/obj/seNNN` replacement asset.
    #[serde(default)]
    pub sounds: Vec<BankSource>,
    /// Effect sources: object archives holding the Keyblade's and the
    /// enemy's PAX, and `effect/texcommon.dpd` (the common atlas).
    #[serde(default)]
    pub effects: Option<EffectConfig>,
    /// A field NPC to talk to (needs `menu` for the reaction label and
    /// `system` for the text colour).
    #[serde(default)]
    pub npc: Option<NpcConfig>,
    /// The camp (pause) menu: menu/<lang>/camp.2ld (needs `menu`).
    #[serde(default)]
    pub camp: Option<Locator>,
    /// Jiminy's Journal (needs `camp`).
    #[serde(default)]
    pub journal: Option<JournalConfig>,
    /// The room's field and battle music (03system 'arif': tt08 set 0 =
    /// bgm/music118 and music119).
    #[serde(default)]
    pub music: Option<RoomMusic>,
}

/// The journal's files: menu/<lang>/jmemo.2ld (the book), jiminy.bar (the
/// tables), msg/<lang>/jm.bar (message slot 0x65), menu/jm_world.2ld (the
/// world icons), menu/jm_top_<code>.2ld by code and the menu-chain curtain
/// menu/<lang>/pause.2ld.
#[derive(Clone, Deserialize)]
pub struct JournalConfig {
    pub book: Locator,
    pub tables: Locator,
    pub messages: Locator,
    pub worlds: Locator,
    pub tops: std::collections::BTreeMap<String, Locator>,
    pub curtain: Locator,
    /// Story flags set in the save [test-room value]; 0x4837 is the exe's
    /// "show everything" flag.
    #[serde(default)]
    pub flags: Vec<u16>,
    /// Opened-chest bits (save+0x23ac) and owned map items [test-room
    /// values].
    #[serde(default)]
    pub opened_bits: Vec<u16>,
    #[serde(default)]
    pub owned_items: Vec<u16>,
}

/// The area to start in and the story point that fixes its programs.
#[derive(Deserialize)]
pub struct AreaConfig {
    /// World code (`tt`).
    pub world: String,
    pub area: u8,
    pub entrance: u8,
    /// Progress flag ranges set in ascending order before loading.
    pub story: Vec<[u32; 2]>,
    /// Unattended runs stand still instead of walking to an exit.
    #[serde(default)]
    pub stay: bool,
    /// Program overrides [map, btl, evt] for the first load (−1 = story).
    #[serde(default = "no_programs")]
    pub programs: [i16; 3],
    /// The arrival presentation of the jump that opened this area
    /// (FUN_1401561b0 by the jump's mode, DAT_140abad88): 1, a world change
    /// such as the world map's landing (FUN_1403946d0 → FUN_140152990 mode
    /// 1), fades in from black over n = 15 (FUN_140156c90). 0 starts at
    /// once.
    #[serde(default)]
    pub arrival: u8,
}

pub fn no_programs() -> [i16; 3] {
    [-1; 3]
}

#[derive(Clone, Deserialize)]
pub struct RoomMusic {
    pub field: Locator,
    pub battle: Locator,
}

/// Field-talk test NPC. In vanilla no field talk has Axel speaking, so
/// three values are composed (dialogue-01 §7B): the talk reaction (cmd 31
/// via the towns-person reaction sphere), the talk camera shape (the TARGET
/// shape of `target_model`) and the script (`script`, libretto op 1 per
/// message id).
#[derive(Deserialize)]
pub struct NpcConfig {
    /// Model selection (relative to this configuration): obj/B_EX110_RTN.mdlx.
    pub model_selection: PathBuf,
    /// Its motion set (direct slots; slot 0 is the idle 'R00A').
    pub motion_set: Locator,
    /// Archive whose object collision has the TARGET shape used for the
    /// camera (obj/B_EX110.mdlx shares the skeleton).
    pub target_model: Locator,
    /// Placement relative to Sora's spawn (scene units) and facing (rad).
    pub offset: [f32; 3],
    pub yaw: f32,
    /// Message archive with the script's lines (msg/us/hb.bar for Axel).
    pub messages: Locator,
    pub script: Vec<u32>,
    /// msg/<lang>/fontinfo.bar, fontimage.bar and the world message bar.
    pub font_info: Locator,
    pub font_image: Locator,
    pub world_messages: Locator,
    /// World index into the ftst colour table (tt = 2).
    pub world: usize,
    /// Composed talk-camera shape (the type-19 role) used instead of the
    /// TARGET fallback: the towns-person dimensions on the head bone.
    #[serde(default)]
    pub camera_shape: Option<ShapeConfig>,
}

#[derive(Deserialize)]
pub struct ShapeConfig {
    pub bone: usize,
    pub offset: [f32; 3],
    pub pos_h: f32,
    pub radius: f32,
    pub height: f32,
}

#[derive(Clone, Deserialize)]
pub struct EffectConfig {
    pub weapon: Locator,
    #[serde(default)]
    pub enemy: Option<Locator>,
    pub atlas: Locator,
    /// 00effect.bar (the system PAX: guard and clash sparks).
    #[serde(default)]
    pub system: Option<Locator>,
}

pub struct EffectSources {
    pub weapon: object_effect::Pax,
    pub enemy: Option<object_effect::Pax>,
    /// The other battle enemies' object effects by objentry id.
    pub enemy_paxes: Vec<(u32, object_effect::Pax)>,
    /// The sound bank number each enemy object carries (objentry id, 0 for
    /// the room's own enemy), read from the bank's header like the exe.
    pub enemy_banks: HashMap<u32, u16>,
    /// The voice bank number each battle enemy object carries (its
    /// `voice/...` asset), by objentry id.
    pub enemy_voices: HashMap<u32, u16>,
    pub system: Option<object_effect::Pax>,
    pub atlas: visual::effects::Atlas,
}

/// Effects raised by combat this tick.
pub enum EffectRequest {
    /// A guard meeting an attack: FUN_1403d10c0's spark on the attacker's own
    /// container (`object`, as in `EnemyHit`), else the system `element`
    /// (FUN_1403d0f00); `own` starts both, RefactSelf 2 marking no pair.
    /// `guard`: the guard attack's hit effect and whether its RefactSelf
    /// is 2, for FUN_1403d10c0's other direction on the guarding
    /// character's container: Sora's shown kit's, or `member`'s (a party
    /// member's own container and effect owner).
    ClashSpark {
        object: u32,
        effect: u8,
        own: bool,
        guard: Option<(u8, bool)>,
        member: Option<(Arc<object_effect::Pax>, u8)>,
        element: u16,
        at: Vec3,
    },
    /// Keyblade hit spark (FUN_1403d1b40): ATKP hit effect and random
    /// count, contact point and hit direction in scene coordinates, from
    /// the attack's container (ATTACK+0x28, see [`HitContainer`]).
    Hit {
        effect: u8,
        random: u8,
        contact: Vec3,
        direction: Vec3,
        container: HitContainer,
        /// The category's low bits (FUN_1403d1730): 1 for a hit that
        /// counts on a target that can be damaged, else 4.
        context: u64,
        /// The hit record's flag bit 2 (FUN_1403ce740: the target's resist
        /// to the element, or its general resist, is 0): 00effect element
        /// 0x12 replaces the container's spark.
        zero: bool,
    },
    /// The victim's own damage effect (FUN_1403d1b40's second half): ATKP
    /// DamageEffect (+0x24) on the victim's container (`object`, as in
    /// `EnemyHit`), category `(1 << (32 + effect - 1)) | 0x200`, one unit
    /// above the contact point, unrotated and outside the hit ring.
    Damage { object: u32, effect: u8, at: Vec3 },
    /// An enemy attack landing on Sora (FUN_1403d1b40 with the attacker's
    /// own container): `object` is the attacker's objentry id (0 = the
    /// room's enemy); the spark starts at the contact point.
    EnemyHit {
        object: u32,
        effect: u8,
        random: u8,
        contact: Vec3,
        direction: Vec3,
        /// Who was hit: FUN_1403d12c0 also binds the attacker's victim
        /// element to them (see [`VICTIM_OWNER`]).
        victim: HitVictim,
        /// FUN_1403d1730's context bits, as in `Hit`.
        context: u64,
    },
    /// A battle enemy's motion frame trigger 1: element `id` of its own
    /// container, bound to the actor.
    ActorElement { object: u32, actor: u64, id: u16 },
    /// The same element placed at a point by a script (`obj_effect_start_pos`).
    ActorElementAt { object: u32, id: u16, at: Vec3 },
    /// The enemy's `dead` act: effect_start_bind(obj, 2).
    EnemyDead,
    /// A system (00effect) element at a point, unrotated
    /// (FUN_1403d0f00 clash effects).
    System { id: u16, at: Vec3 },
    /// The victim's own hit sound (FUN_140410d60 -> FUN_1403dadf0): bank of
    /// the victim's effects x 1000 + an alternating bit + a class from the
    /// ATKP reaction. `key` tells victims apart for the alternation.
    VictimSound { object: u32, reaction: u8, key: u64 },
    /// A Keyblade swing that met the map (FUN_1403d1960): the weapon's hit
    /// element of the ATKP effect on this surface class at the contact,
    /// turned by the polygon normal's pitch and yaw (engine space). The
    /// container is the swinging Keyblade's (ATTACK+0x28): `second` for the
    /// form's second Keyblade. `container` names another one: a script
    /// attack's is its owner object's (FUN_1403cf830; Mickey's for Pearl).
    Wall {
        second: bool,
        container: Option<Arc<object_effect::Pax>>,
        effect: u8,
        material: u32,
        contact: Vec3,
        pitch: f32,
        yaw: f32,
    },
}

/// Whose effect container a hit spark comes from: ATTACK+0x28, which
/// FUN_1403cf830 sets to the attacking object's +0x80 (the object that plays
/// the motion with the window), the running limit's (ATKP flags bit 1,
/// FUN_1403d8a40) or the owner's partner's (bit 3, owner +0x2b0).
#[derive(Clone)]
pub enum HitContainer {
    /// The Keyblade object (a window of W_EX010.mset).
    Weapon,
    /// The form's second Keyblade.
    Second,
    /// Sora's shown kit (a window of his own motion set).
    Own,
    /// A container the hit names itself (a limit's file).
    Pax(Arc<object_effect::Pax>),
}

/// FUN_1403d1b40's pick of a hit effect among `random` neighbours: ATKP
/// hit effect − 1 plus a uniform draw from the shared 32-bit LCG
/// `DAT_140783ca0` (×0x10dcd per draw, 1 at load). [U] More than a hundred
/// routines advance the same state, so its value at a given hit is not the
/// original's; the draw itself is.
pub fn hit_pick(lcg: &mut u32, effect: u8, random: u8) -> u8 {
    let base = effect.wrapping_sub(1);
    if random == 0 {
        return base;
    }
    *lcg = lcg.wrapping_mul(0x10dcd);
    let n = u64::from(random);
    // ((n − 1) + 2^32) / n, i.e. ceil(2^32 / n).
    let step = (1u64 << 32).div_ceil(n);
    base.wrapping_add((u64::from(*lcg) / step) as u8)
}

/// The category bits of hit effect index `pick` (0-based): `0x100000000 <<
/// (pick & 0x3f)`, so an index past 31 leaves only the context bits.
pub fn hit_bits(pick: u8) -> u64 {
    (1u64 << 32) << (pick & 0x3f)
}

pub struct RunningEffect {
    pub instance: ::effect::Instance,
    pub label: &'static str,
    /// Element transform kept for effects bound to the enemy.
    pub bound: Option<object_effect::Element>,
    /// The serial it holds in the hit-effect ring (0 = none).
    pub spark: u64,
}

/// The executable's ring of the eight most recent hit effects
/// (`FUN_1403d9be0`, slots `DAT_142a24cd0`, index `DAT_142a24d10`): each
/// hit, clash and map spark registers in the next slot, and the effect
/// still sitting there is faded out over four event frames
/// (`FUN_1402be6a0(handle, 4.0)`). Instances are named by serial, so a slot
/// whose effect has ended fades nothing (the sweep `FUN_1403d9c40`).
#[derive(Default, Resource)]
pub struct SparkRing {
    pub slots: [u64; 8],
    pub next: usize,
    pub serial: u64,
    /// Serials to fade, for the legacy effect list and for `drive_fx`.
    pub fade_legacy: Vec<u64>,
    pub fade_fx: Vec<u64>,
}

impl SparkRing {
    /// FUN_1403d9be0: registers a new effect and returns its serial.
    pub fn register(&mut self) -> u64 {
        self.serial += 1;
        let old = std::mem::replace(&mut self.slots[self.next], self.serial);
        if old != 0 {
            self.fade_legacy.push(old);
            self.fade_fx.push(old);
        }
        self.next = (self.next + 1) & 7;
        self.serial
    }
}

/// Frames a displaced hit effect takes to fade out (`DAT_140623b90`).
pub const SPARK_FADE: f32 = 4.;

/// FUN_1403d12c0 -> FUN_1403d3dc0: a hit on Sora starts the attacker's row
/// of category `(1 << (32 + EffOnHit - 1)) | 0x400` (0x400 for a
/// player-character victim, 0x800 for any other) bound to him, held at his
/// +0xd34. The one before it fades out over `VICTIM_FADE` frames
/// (FUN_1402be6a0, `DAT_140623bb4`); a finished one is only let go
/// (FUN_1403d3730).
pub const VICTIM_OWNER: u8 = 0xf4;
pub const VICTIM_FADE: f32 = 10.;
/// The same for party member `i` (category 0x800, a victim that isn't the
/// player character), each holding its own.
pub const MEMBER_VICTIM_OWNER: u8 = 0xe8;

/// Who an enemy's hit landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitVictim {
    Sora,
    /// A party member by its index in `Game::party`.
    Member(usize),
}
/// The effect owner id of an enemy attack's hit spark.
pub const ENEMY_HIT_OWNER: u8 = 0xf9;
/// The effect owners of the crowd of lasers' four elements (this plus the
/// list: 0 the beams, 1 struck, 2 reflected, 3 gone).
pub const LASER_FX: u8 = 0xe0;
/// FUN_14053a3f0: the crowd's elements of its owner's container, in list
/// order (0xe on the beams, 0x46 on the struck marks, 0x45 on the reflected
/// ones, 0x46 on the gone ones).
const LASER_ELEMENTS: [u16; 4] = [0xe, 0x46, 0x45, 0x46];
/// Sora's key in the object sound banks (the PLAYER objentry id 0x236) and
/// in the victim hit counters.
pub const PLAYER_OBJECT: u32 = 0x236;
pub const PLAYER_VICTIM: u64 = u64::MAX;

/// Running effect instances and the quads they drew this tick.
#[derive(Resource)]
pub struct Effects {
    pub weapon: Option<Arc<object_effect::Pax>>,
    /// The room Keyblade's PAX as loaded (another Sora's trail until his
    /// own Keyblade's kit replaces it).
    pub room_weapon: Option<Arc<object_effect::Pax>>,
    pub enemy: Option<Arc<object_effect::Pax>>,
    pub enemy_paxes: HashMap<u32, Arc<object_effect::Pax>>,
    pub enemy_banks: HashMap<u32, u16>,
    pub system: Option<Arc<object_effect::Pax>>,
    pub running: Vec<RunningEffect>,
    pub rng: ::effect::Rng,
    pub quads: Vec<::effect::Quad>,
    /// The view matrix the quads were drawn with, and its inverse.
    pub view_inverse: Mat4,
    pub uv_scale: [f32; 2],
    pub reported: Vec<u32>,
    /// `DAT_140783ca0` as the hit routine draws from it ([`hit_pick`]).
    pub hit_lcg: u32,
}

#[derive(Component)]
pub struct EffectMesh {
    pub additive: bool,
}

#[derive(Deserialize)]
pub struct BankSource {
    #[serde(flatten)]
    pub locator: Locator,
    #[serde(default)]
    pub replacement: Option<String>,
}

#[derive(Deserialize)]
pub struct ArenaConfig {
    pub half_size: f32,
    pub wall_height: f32,
    pub tile: f32,
}

impl ArenaConfig {
    /// Development arena dimensions; these do not describe a KH2 room.
    /// Expand saved configurations too, without overwriting the user's file.
    pub fn expanded(&self) -> Result<Self, &'static str> {
        if !self.half_size.is_finite()
            || !self.wall_height.is_finite()
            || !self.tile.is_finite()
            || !(1. ..=12_000.).contains(&self.half_size)
            || !(1. ..=6_000.).contains(&self.wall_height)
            || !(16. ..=4_000.).contains(&self.tile)
        {
            return Err("arena dimensions outside bounded development profile");
        }
        Ok(Self {
            half_size: self.half_size.max(4500.),
            wall_height: self.wall_height.max(800.),
            tile: self.tile.max(300.),
        })
    }
}

pub fn standard_difficulty() -> u8 {
    1
}

#[derive(Deserialize)]
pub struct EnemyConfig {
    /// DAT_1409abd48: 0 Beginner, 1 Standard (default), 2 Proud, 3 Critical.
    #[serde(default = "standard_difficulty")]
    pub difficulty: u8,
    /// Model selection (relative to this configuration), e.g. M_EX020.mdlx.
    pub model_selection: PathBuf,
    /// The same mdlx as a locator, for its object-collision table.
    pub model: Locator,
    /// Its motion set (direct slot = motion id).
    pub motion_set: Locator,
    /// Weapon mdlx (W_EX010) for the Keyblade's attack spheres.
    pub weapon_model: Locator,
    /// Sora's mdlx (P_EX100) for his HIT spheres.
    pub actor_model: Locator,
    pub enmp_id: u16,
    /// World battle level used when the ENMP level is 0 (test-room choice).
    pub battle_level: u16,
    /// Placement relative to Sora's spawn, in scene units.
    pub offset: [f32; 3],
}

#[derive(Clone, Deserialize)]
pub struct MenuSources {
    /// field2d/<lang>/<world><n>command.2dd ('comw' sequence).
    pub command: Locator,
    /// msg/<lang>/fontimage.bar and msg/<lang>/fontinfo.bar.
    pub font_image: Locator,
    pub font_info: Locator,
    /// msg/<lang>/sys.bar (command labels).
    pub messages: Locator,
}

/// HUD sources loaded with the session.
pub struct HudSource {
    pub sheets: Vec<Sheet>,
    /// The sheet index of Donald's and Goofy's own face sequences.
    pub friend_faces: [Option<usize>; 2],
    /// The field 2D archive's 'fiel' sheet: the lock-on reticle.
    pub field: Sheet,
    /// The field 2D archive's 'mapj' area-change iris (areas only).
    pub iris: Option<Sheet>,
    pub stats: (i32, i32),
    pub menu: Option<(Sheet, SystemFont, SystemFont, Vec<Vec<u8>>)>,
}

/// Top-menu labels: Attack, Magic, Items, Drive (03system 'cmd' message ids).
pub const MENU_MESSAGES: [u32; 4] = [0x81e0, 0x81e1, 0x81e2, 0x81e3];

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

/// Sora's item slots in a fresh room [test-room values]: a Potion and an
/// Ether, taken out of the stock.
pub const ROOM_ITEM_SLOTS: [u16; 2] = [1, 3];
pub fn room_stock() -> std::collections::BTreeMap<u16, u8> {
    let mut s: std::collections::BTreeMap<u16, u8> = ROOM_STOCK.into_iter().collect();
    for id in ROOM_ITEM_SLOTS {
        if let Some(n) = s.get_mut(&id) {
            *n = n.saturating_sub(1);
        }
    }
    s
}

/// Guard (PTYA 0x0b), its success recoil (guard-01) and the recoil of a
/// swing that met the map (FUN_1403d4650).
pub const SORA_GUARD: [u16; 3] = [173, 42, player::WALL_RECOIL_GROUND];

/// Public MotionSet names for the locomotion IDs used here.
pub const LOCOMOTION: [(&str, u16); 6] = [
    ("IDLE", 0),
    ("WALK", 1),
    ("RUN", 2),
    ("JUMP", 3),
    ("FALL", 4),
    ("LAND", 5),
];
/// Test-room choices, recorded in the startup log.
pub const STEP_HEIGHT: f32 = 24.;
/// Run at stick magnitude 0.8 (DAT_140585c7c).
pub const WALK_THRESHOLD: f32 = actor_physics::RUN_MAGNITUDE;
pub const BODY_RADIUS: f32 = 30.;
pub const BODY_HEIGHT: f32 = 140.;
pub const FLOOR_MIN_NORMAL_Y: f32 = 0.5;
/// Test-room choice: put the weapon away after 6 s without attacking.
pub const PARTY_STAND: u32 = 1 << 0;
pub const PARTY_COLLIDE: u32 = 1 << 4;

/// What a joint-space blend of two shown poses needs: the actor's skinning
/// and parents, and the joint carrying the Keyblade.
pub struct Skin {
    pub skinning: data::model_pose::Skinning,
    pub parents: Vec<i32>,
    /// The helper joints (bone record +0xc bit 0) and each bone's length
    /// (+0x1c), for the motion switch's blend (FUN_1401c3a30).
    pub helpers: Vec<bool>,
    pub lengths: Vec<f32>,
    pub weapon_joint: usize,
    /// The bones a motion drives (`motion_eval::evaluate_shared`).
    pub shared_bones: usize,
}

/// A few bones' matrices at one frame, the bones shared across a clip.
#[derive(Clone)]
pub struct BoneMatrices {
    pub bones: Arc<[usize]>,
    pub matrices: Box<[Mat4]>,
}

impl BoneMatrices {
    pub fn get(&self, bone: &usize) -> Option<&Mat4> {
        let at = self.bones.iter().position(|b| b == bone)?;
        self.matrices.get(at)
    }
}

/// A weapon's own motion and the skinning that poses its vertices.
pub struct WeaponMotion {
    pub motion: Arc<data::motion::InterpolatedMotion>,
    pub skinning: Arc<data::model_pose::Skinning>,
}

/// One clip's per-frame results, and what its pose is evaluated from.
pub struct ClipPoses {
    /// Vertex positions per frame (root motion removed), kept only for
    /// motions without evaluated joints (raw matrices, basic FK); the others
    /// are evaluated and skinned when shown (`posed`), as the original
    /// does, which keeps hundreds of megabytes of poses out of memory.
    pub frames: Vec<Vec<Vec3>>,
    /// The same frames' bone matrices (root removed), for a body skinned on
    /// the GPU.
    pub frame_bones: Vec<Vec<Mat4>>,
    /// The motion, for the frames not kept.
    pub motion: Option<Arc<data::motion::InterpolatedMotion>>,
    /// The key of frame 0.
    pub key_start: u32,
    pub skin: Option<Arc<Skin>>,
    /// Model-space matrix of the objentry weapon joint for each frame.
    pub weapon: Vec<Mat4>,
    /// The same for weapon slot 1's joint (forms with two Keyblades).
    pub weapon2: Vec<Mat4>,
    /// Each weapon slot's own motion at the same slot and key time, evaluated
    /// when shown (None when it has none).
    pub weapon_motions: [Option<WeaponMotion>; 2],
    /// Root-position curve translation for each frame (model space).
    pub root: Vec<Vec3>,
    /// Keyblade bone 2 matrix in hand-joint space per frame (attack spheres).
    pub blade: Vec<Mat4>,
    pub blade2: Vec<Mat4>,
    /// Each slot's blade bone length (FUN_1401a7af0) and reach
    /// ([`character_kit::blade_reach`]).
    pub blade_length: [f32; 2],
    pub blade_reach: [f32; 2],
    /// Attack windows from the weapon motion's range trigger 10:
    /// (start, end, ATKP id, collision group), in clip ticks; then slot 1's.
    pub hits: Vec<(u32, u32, u16, u8)>,
    pub hits2: Vec<(u32, u32, u16, u8)>,
    /// Trail windows (the weapon motion's range trigger 12), in clip ticks;
    /// then slot 1's.
    pub trails: Vec<(u32, u32)>,
    pub trails2: Vec<(u32, u32)>,
    /// The actor motion's own range-10 windows (the drive motions' ATKP
    /// 124 / 125), on the object's attack shapes.
    pub actor_hits: Vec<(u32, u32, u16, u8)>,
    /// Sora's HIT-bone matrices per frame (model space, root removed).
    pub body: Vec<BoneMatrices>,
    /// Weapon motion frame trigger 8 ("play SE"): (clip tick, sound id).
    pub sounds: Vec<(u32, u32)>,
    /// The same for slot 1's Keyblade (a form's second), gated by its own
    /// bank (`form_blade_sound`).
    pub sounds2: Vec<(u32, u32)>,
}

impl ClipPoses {
    /// The clip's frame count.
    pub fn len(&self) -> usize {
        self.root.len()
    }

    /// Frame `f`'s vertex positions and joints, both with the root motion
    /// removed (clamped to the clip): the kept vertices, or one evaluation of
    /// the motion skinned as the session's first pose was (the same matrices,
    /// then the root taken off each position). The joints (None without an
    /// evaluation) are what a motion switch blends joint by joint.
    pub fn posed(&self, f: usize) -> (Vec<Vec3>, Option<Vec<data::motion_eval::World>>) {
        let (vertices, joints, _) = self.posed_with_chains(f);
        (vertices, joints)
    }

    /// [`Self::posed`] with the evaluation's IK chains, which a blend from
    /// these joints re-solves.
    #[allow(clippy::type_complexity)]
    pub fn posed_with_chains(
        &self,
        f: usize,
    ) -> (
        Vec<Vec3>,
        Option<Vec<data::motion_eval::World>>,
        Vec<data::motion_eval::ChainTop>,
    ) {
        if !self.frames.is_empty() {
            return (
                self.frames[f.min(self.frames.len() - 1)].clone(),
                None,
                Vec::new(),
            );
        }
        let (Some(skin), Some(motion)) = (&self.skin, &self.motion) else {
            return (Vec::new(), None, Vec::new());
        };
        let f = f.min(self.root.len().saturating_sub(1));
        let bones = &skin.skinning.bones;
        let key = (self.key_start as usize + f) as f32;
        let Ok(evaluated) =
            data::motion_eval::evaluate_shared(bones, motion, key, skin.shared_bones)
        else {
            return (Vec::new(), None, Vec::new());
        };
        let Some(joints) = evaluated.joints.get(..skin.parents.len()) else {
            return (Vec::new(), None, Vec::new());
        };
        let r = self.root[f].to_array();
        let vertices = skin
            .skinning
            .positions_from_worlds(joints)
            .map(|positions| {
                positions
                    .iter()
                    .map(|p| Vec3::from_array(std::array::from_fn(|i| p[i] - r[i])))
                    .collect()
            })
            .unwrap_or_default();
        let rootless = joints
            .iter()
            .map(|w| {
                let mut w = *w;
                for (t, r) in w.translation.iter_mut().zip(r) {
                    *t -= r;
                }
                w
            })
            .collect();
        (vertices, Some(rootless), evaluated.chains)
    }

    /// [`Self::posed_with_chains`] with the bone matrices (root removed) in
    /// place of the vertices, for a body skinned on the GPU.
    #[allow(clippy::type_complexity)]
    pub fn bones_with_chains(
        &self,
        f: usize,
    ) -> (
        Vec<Mat4>,
        Option<Vec<data::motion_eval::World>>,
        Vec<data::motion_eval::ChainTop>,
    ) {
        if !self.frame_bones.is_empty() {
            return (
                self.frame_bones[f.min(self.frame_bones.len() - 1)].clone(),
                None,
                Vec::new(),
            );
        }
        let (Some(skin), Some(motion)) = (&self.skin, &self.motion) else {
            return (Vec::new(), None, Vec::new());
        };
        let f = f.min(self.root.len().saturating_sub(1));
        let bones = &skin.skinning.bones;
        let key = (self.key_start as usize + f) as f32;
        let Ok(evaluated) =
            data::motion_eval::evaluate_shared(bones, motion, key, skin.shared_bones)
        else {
            return (Vec::new(), None, Vec::new());
        };
        let Some(joints) = evaluated.joints.get(..skin.parents.len()) else {
            return (Vec::new(), None, Vec::new());
        };
        let r = self.root[f].to_array();
        let rootless: Vec<data::motion_eval::World> = joints
            .iter()
            .map(|w| {
                let mut w = *w;
                for (t, r) in w.translation.iter_mut().zip(r) {
                    *t -= r;
                }
                w
            })
            .collect();
        (
            world_matrices(&rootless, bones.len()),
            Some(rootless),
            evaluated.chains,
        )
    }

    /// Frame `f`'s bone matrices (`bones_with_chains`).
    pub fn frame_bones(&self, f: usize) -> Vec<Mat4> {
        self.bones_with_chains(f).0
    }

    /// Frame `f`'s vertex positions (`posed`).
    pub fn frame(&self, f: usize) -> Vec<Vec3> {
        self.posed(f).0
    }

    /// Weapon `slot`'s vertices in hand-joint space at frame `f` (clamped
    /// to the clip; None when it has no motion here).
    pub fn weapon_frame(&self, slot: usize, f: usize) -> Option<Vec<Vec3>> {
        let own = self.weapon_motions[slot].as_ref()?;
        let f = f.min(self.root.len().saturating_sub(1));
        let (pose, _) = own
            .skinning
            .sample_evaluated(&own.motion, (self.key_start as usize + f) as f32)
            .ok()?;
        Some(
            pose.position_bits
                .iter()
                .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                .collect(),
        )
    }
}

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

/// The room collision the controller and the enemy read: the generated
/// arena's triangles, or a game map's COCT through the exe's routines.
// Only the Android build's layout crosses clippy's size line; one room
// world exists at a time, so boxing would buy nothing.
#[cfg_attr(target_os = "android", allow(clippy::large_enum_variant))]
pub enum RoomWorld {
    Triangles(TriangleWorld),
    Map(MapWorld),
}

impl RoomWorld {
    /// An attack volume's segment against the map's attack polygons (scene
    /// coordinates in and out); the room's own triangles have none.
    pub fn attack_hit(&self, from: Vec3, to: Vec3) -> Option<::collision::AttackHit> {
        match self {
            RoomWorld::Triangles(_) => None,
            RoomWorld::Map(w) => w.attack_hit(from.to_array(), to.to_array()),
        }
    }

    /// The first point where the map crosses the segment (scene
    /// coordinates; `bghit_check_line` for the scripts).
    pub fn line_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
        match self {
            RoomWorld::Triangles(w) => w.segment_hit(from, to),
            RoomWorld::Map(w) => w.line_hit(from, to),
        }
    }

    /// The collision triangles in scene coordinates (for the skateboard).
    pub fn skate_triangles(&self) -> Vec<[Vec3; 3]> {
        match self {
            RoomWorld::Triangles(w) => w.triangles().map(|t| t.map(Vec3::from_array)).collect(),
            RoomWorld::Map(w) => w.triangles(),
        }
    }
}

impl World for RoomWorld {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        match self {
            RoomWorld::Triangles(w) => w.floor(x, z, top),
            RoomWorld::Map(w) => w.floor(x, z, top),
        }
    }
    fn resolve_walls(&self, position: [f32; 2], radius: f32, low: f32, high: f32) -> [f32; 2] {
        match self {
            RoomWorld::Triangles(w) => w.resolve_walls(position, radius, low, high),
            RoomWorld::Map(w) => w.resolve_walls(position, radius, low, high),
        }
    }
    fn ledges(&self) -> Option<&dyn player::ledge_hang::Ledges> {
        match self {
            RoomWorld::Triangles(_) => None,
            RoomWorld::Map(w) => w.ledges(),
        }
    }
    fn collide(
        &self,
        start: player::Vec3,
        displacement: player::Vec3,
        airborne: bool,
        body: &player::Body,
    ) -> player::Collided {
        match self {
            RoomWorld::Triangles(w) => w.collide(start, displacement, airborne, body),
            RoomWorld::Map(w) => w.collide(start, displacement, airborne, body),
        }
    }
    fn collide_riding(
        &self,
        start: player::Vec3,
        displacement: player::Vec3,
        carry: player::Vec3,
        airborne: bool,
        refuse_edges: bool,
        body: &player::Body,
    ) -> player::Collided {
        let (s, d, c, a, e) = (start, displacement, carry, airborne, refuse_edges);
        match self {
            RoomWorld::Triangles(w) => w.collide_riding(s, d, c, a, e, body),
            RoomWorld::Map(w) => w.collide_riding(s, d, c, a, e, body),
        }
    }
    fn last_floor_on_object(&self) -> bool {
        match self {
            RoomWorld::Triangles(_) => false,
            RoomWorld::Map(w) => w.last_floor_on_object(),
        }
    }
    fn last_edge_refused(&self) -> bool {
        match self {
            RoomWorld::Triangles(_) => false,
            RoomWorld::Map(w) => w.last_edge_refused(),
        }
    }
}

/// Window art, font, text colour and the Talk label for field talks.
pub struct AreaTalk {
    pub sheet: Sheet,
    pub font: SystemFont,
    pub colour: u32,
    pub palette: visual::dialogue::Palette,
    pub label: Vec<u8>,
}

/// The current area and the files to load the next one.
#[derive(Resource)]
pub struct AreaRes {
    pub source: AreaSource,
    pub current: LoadedArea,
    /// The area before this one (unattended runs avoid going back).
    pub previous: Option<u8>,
    /// A jump requested by an exit: world, area, entrance.
    pub pending: Option<(u8, u8, u8)>,
    /// The area-change presentation in progress.
    pub transition: Option<Transition>,
    /// Unattended runs walk toward an exit (false = stand still).
    pub explore: bool,
    /// NPC slots that already have meshes.
    pub rendered: usize,
    /// Areas made current so far, a reload in place included.
    pub loads: u32,
    /// The live background group mask (ARD scripts plus zone switches).
    pub bg_mask: u64,
    /// Music to switch at the next tick (taken by `area_music`).
    pub music: Option<area::MusicChange>,
    /// The place name banner (text, frames left) shown on entering an
    /// area (BILLBOARD_PLACE_M: 120 frames).
    pub banner: Option<(Vec<u8>, u32)>,
    /// The exit's destination name while facing a guide zone.
    pub guide: Option<Vec<u8>>,
    /// Ticks left of a story-block disable reason.
    pub guide_hold: u32,
    /// Areas (world, area) Sora has stood in (their names show instead
    /// of "???").
    pub visited: std::collections::HashSet<(u8, u8)>,
    /// The townsperson the talk resource currently points at.
    pub talk_npc: Option<usize>,
    pub was_talking: bool,
    /// Group points (object indexes) whose zone Sora stood in this tick,
    /// for `area_enemies` to spawn (FUN_1403fe6f0).
    pub groups: Vec<usize>,
}

/// Same-world area change (FUN_140156520 mode 0 / FUN_1401561b0): the
/// 'mapj' iris closes (group 1, 71 frames), a 2-frame fade to black
/// (FUN_140156ce0(fade, 1)), the next area loads, then a fade in
/// (128, 128, 64, 0) while the iris opens (group 0) [exit-01 §4].
pub struct Transition {
    pub stage: Stage,
    pub iris: Option<sprite_sequence::Player>,
    pub fade: Fade,
    pub target: (u8, u8, u8),
    /// The next area, decoded on a worker thread while the iris closes
    /// (the screen holds black until it is done).
    pub job: Option<std::thread::JoinHandle<AreaJob>>,
    /// A jump's arrival mode (FUN_140152990 stores it in DAT_140abad88 and
    /// FUN_1401561b0 plays it): 1 fades in from black and 2 from white over
    /// 15; None (mode 0, a door's) opens the iris (FUN_14015f560).
    pub arrival: Option<u8>,
}

/// The decoded area, the fork that decoded it and the decode time (ms).
pub type AreaJob = Result<(LoadedRoom, LoadedArea, AreaSource, f64), String>;

/// Starts decoding an area on a worker thread with a fork of the source.
pub fn start_area_job(
    source: &AreaSource,
    place: (u8, u8, u8),
) -> Option<std::thread::JoinHandle<AreaJob>> {
    start_area_job_with(source, place, [-1; 3])
}

/// `start_area_job` with a jump by program id's overrides (FUN_14039fbc0).
pub fn start_area_job_with(
    source: &AreaSource,
    (world, area, entrance): (u8, u8, u8),
    programs: [i16; 3],
) -> Option<std::thread::JoinHandle<AreaJob>> {
    let mut fork = match source.fork() {
        Ok(fork) => fork,
        Err(e) => {
            eprintln!("Area {world}/{area}: background load unavailable ({e}); loading in place.");
            return None;
        }
    };
    std::thread::Builder::new()
        .name("area load".into())
        .spawn(move || {
            let started = Instant::now();
            let (room, loaded) = fork
                .load(world, area, entrance, programs)
                .map_err(|e| e.to_string())?;
            // Its enemies are read with it (`enemy_prepare`).
            enemy_prepare::area_loaded((loaded.world, loaded.area), &loaded.state);
            Ok((room, loaded, fork, started.elapsed().as_secs_f64() * 1e3))
        })
        .ok()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Closing,
    Black,
    Loading,
    Opening,
}

/// The scene root every room part hangs under.
#[derive(Resource)]
pub struct SceneRoot(pub Entity);

#[derive(Component)]
pub struct RoomPart;

/// The generated test arena's floor and walls (hidden while an arena is in
/// the Mirage Arena).
#[derive(Component)]
pub struct ArenaFloor;

/// A scrolling chunk's UV animation (UVSC record, draw-01 §7).
#[derive(Component)]
pub struct UvScroll {
    material: Handle<FogMaterial>,
    speed: [f32; 2],
    ratio: [f32; 2],
    scale: [f32; 2],
}

/// TEXA workers of the current area (draw-02 section 1): frame scripts
/// that swap sprites into an environment's texture.
#[derive(Resource)]
pub struct TexaWorkers {
    list: Vec<TexaWorker>,
    last_tick: u64,
}

pub struct TexaWorker {
    pub image: Handle<Image>,
    pub texa: visual::room::Texa,
    /// Crop origin of the environment's cropped copy.
    pub origin: [u32; 2],
    pub player: visual::room::TexaPlayer,
    pub shown: Option<usize>,
}

pub fn texa_tick(
    game: Res<Game>,
    workers: Option<ResMut<TexaWorkers>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut workers) = workers else { return };
    texa_advance(&mut workers, game.tick, &mut images);
}

/// Runs every TEXA worker up to `tick` (at most four 60 Hz ticks per call)
/// and uploads the sprites that changed.
pub fn texa_advance(workers: &mut TexaWorkers, tick: u64, images: &mut Assets<Image>) {
    let ticks = if workers.last_tick == u64::MAX {
        1
    } else {
        tick.saturating_sub(workers.last_tick).min(4)
    };
    workers.last_tick = tick;
    for w in &mut workers.list {
        let mut sprite = None;
        for _ in 0..ticks {
            sprite = w.player.tick(&w.texa);
        }
        if ticks == 0 || sprite.is_none() || sprite == w.shown {
            continue;
        }
        if let Some(mut image) = images.get_mut(&w.image) {
            let (width, height) = (image.width(), image.height());
            if let Some(data) = image.data.as_mut() {
                visual::room::texa_upload(
                    &w.texa,
                    sprite.unwrap_or(0),
                    w.origin,
                    width,
                    height,
                    data,
                );
            }
            w.shown = sprite;
        }
    }
}

/// UV scroll of the map's chunks: counts accumulate per tick as
/// `(int)speed`, the offset is `((ratio * acc) >> 16 & 0xfff) / 4096`.
pub fn uv_scroll_tick(
    game: Res<Game>,
    scrolls: Query<&UvScroll>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    uv_scroll_apply(game.tick as i64, scrolls.iter(), &mut materials);
}

/// Sets every scrolling chunk's UV offset for `tick`.
pub fn uv_scroll_apply<'a>(
    tick: i64,
    scrolls: impl Iterator<Item = &'a UvScroll>,
    materials: &mut Assets<FogMaterial>,
) {
    for s in scrolls {
        let off = |speed: f32, ratio: f32| -> f32 {
            let acc = tick * (speed as i32 as i64);
            ((((ratio * acc as f32) as i64) >> 16) & 0xfff) as f32 / 4096.
        };
        let (u, v) = (off(s.speed[0], s.ratio[0]), off(s.speed[1], s.ratio[1]));
        let transform =
            bevy::math::Affine2::from_translation(Vec2::new(u * s.scale[0], v * s.scale[1]));
        // Only a changed offset touches the material (a write re-prepares it).
        if materials
            .get(&s.material)
            .is_some_and(|m| m.base.uv_transform != transform)
            && let Some(mut m) = materials.get_mut(&s.material)
        {
            m.base.uv_transform = transform;
        }
    }
}

/// A map chunk's background group bit (`NO_GROUP` = always drawn).
#[derive(Component)]
pub struct BgChunk(pub u8);

#[derive(Resource)]
pub struct Game {
    pub params: Params,
    /// Builds the player's ability record from equipped slots.
    pub ability_source: AbilitySource,
    /// Current equipment feeding the battle ability rebuild, separate from decoded data.
    pub equipment: pause_menu::items::Equipment,
    /// What that equipment adds to Sora's Strength, Magic, Defense, AP and
    /// resists (FUN_1403c1d90); the level and record numbers excluded.
    pub gear: player::equipment_stats::Totals,
    /// The member's 80 ability slots persist even when no camp UI is loaded.
    pub ability_slots: Vec<u16>,
    pub ability_tour: Option<ability_inventory::Tour>,
    pub enemy_tour: bool,
    pub enemy_battle_tour: bool,
    /// An area's boss fight (`--boss-fight`, boss_fight.rs): the room's own
    /// Shadow is off.
    pub boss_fight: bool,
    /// The Sephiroth fight (`--sephiroth`): the room's own Shadow is off and
    /// the boss is summoned from the area's placement.
    pub sephiroth: bool,
    /// `--sephiroth-result <file>`: written with `won` after the boss dies, then
    /// the room closes (the chained run goes on to the outro).
    pub sephiroth_result: Option<PathBuf>,
    /// `--sephiroth-tour <dir>`: the fight played unattended (sephiroth.rs).
    pub sephiroth_tour: bool,
    /// `--magic-tour`: the scripted spell and combo run (magic_tour.rs).
    pub magic_tour: bool,
    /// `--soak`: the magic tour's first part again and again, with Drive
    /// forms (soak_tour.rs); `--room-survey`: Sora stands, the view turns.
    pub soak: bool,
    pub room_survey: bool,
    /// The Drive form the tour casts in (`--magic-form`, 0 = none) and the
    /// ticks its change takes before the first cast.
    pub magic_form: u8,
    pub magic_shift: u64,
    /// The unattended `--growth-tour` (level-up and bonus panels).
    pub growth_tour: bool,
    /// The unattended `--prize-tour` (prize sprites and the heal effect).
    pub prize_tour: bool,
    /// The unattended `--npc-tour` (Sora walks into a townsperson).
    pub npc_tour: bool,
    /// The unattended `--save-point-tour` (Sora stands on the area's save
    /// point with his MP spent).
    pub save_point_tour: bool,
    /// The unattended `--journal-tour` (the journal's Limits pages).
    pub journal_tour: bool,
    /// The unattended `--badge-tour` (an item pickup, then the camp's NEW! badges).
    pub badge_tour: bool,
    pub hero_hit_tick: Option<u64>,
    pub enemy_incoming_hits: u64,
    /// Hits Sora took this tick (amount, attack type), for the mission's
    /// OBJ_DAMAGE; and the hit counts of the fighters it has seen.
    pub sora_damages: Vec<(i32, u8)>,
    pub mission_damage_seen: HashMap<u32, u32>,
    pub enemy_outgoing_hits: u64,
    pub lock_queued: bool,
    pub cycle_queued: bool,
    pub selected_target: Option<[f32; 3]>,
    pub target_locked: bool,
    pub player_target_shape: Option<object_collision::Entry>,
    /// Sora's HEAD shape (kind 0x11), the shown kit's: camera mode 6's anchor.
    pub player_head_shape: Option<object_collision::Entry>,
    /// Sora's push shapes (object collision kind 4).
    pub player_push_shapes: Vec<object_collision::Entry>,
    /// Sora's body shapes (kind 1, the shown kit's): what battle objects
    /// push each other with (FUN_14040ad70).
    pub sora_obj_shapes: Vec<object_collision::Entry>,
    pub clips: Clips,
    pub world: RoomWorld,
    /// The room's own Sora.
    pub sora: fighter::Fighter,
    /// Other Soras in the room (none in the single-player game), in slot
    /// order, and the kit they move and are drawn with.
    pub rivals: Vec<rival::Rival>,
    pub rival_kit: Option<Arc<rival::RivalKit>>,
    /// An extension's own state (`extension.rs`).
    pub ext: extension::Extension,
    /// Where the room starts Sora (position, yaw); an arena may move it.
    pub room_start: ([f32; 3], f32),
    /// Another player shares the room: it never pauses, no exit or talk
    /// takes Sora away, and a knock-out is not the end.
    pub versus: bool,
    /// This player's slot among the room's Soras.
    pub local_slot: u8,
    /// Another instance simulates: this one sends its input and shows what
    /// it is sent.
    pub replica: bool,
    /// A screen asks the camp to open, with its entries and pages.
    pub camp_open_request: bool,
    pub camp_request: Option<extension::CampRequest>,
    /// START with no screen holding the camp while another player shares
    /// the room.
    pub start_pressed: bool,
    /// A screen outside the camp has the menu keys.
    pub menu_held: bool,
    /// Something else holds the music voices (the room's waits).
    pub music_held: bool,
    /// [Test] Menu keys an unattended screen presses in the camp.
    pub camp_press: u64,
    pub poses: HashMap<(Action, bool), usize>,
    pub clip_poses: Arc<Vec<ClipPoses>>,
    pub part_indices: Vec<Vec<u32>>,
    pub tick: u64,
    pub log: Option<File>,
    pub limit: Option<u64>,
    pub autoplay: Option<PathBuf>,
    pub captures_taken: usize,
    pub capture_pending: bool,
    /// The room's pad record (logical bits, pad mode 1 in the field) and
    /// this tick's PADDATA (stick bytes).
    pub pad: Pad,
    pub pad_data: controller::PadData,
    pub jump_queued: bool,
    pub attack_queued: bool,
    pub guard_queued: bool,
    /// Face buttons pressed (logical bits 24..27) for a list-mode deck.
    pub face_queued: u8,
    /// L1-held shortcut presses of this tick (bit k = slot k) and the
    /// shortcut command ids (camp Customize).
    pub shortcut_queued: u8,
    pub shortcuts: [u16; 4],
    /// The back button (Circle, logical bit 3) pressed this tick.
    pub back_queued: bool,
    /// Test-room aid (F4): a blow-reaction hit with no damage, to try the
    /// blow, Aerial Recovery and Retaliating Slash without a blowing enemy.
    pub debug_blow: bool,
    /// What the debug menu (F3) left switched on.
    pub cheats: debug_menu::Cheats,
    /// Sora's magic: owned spells, running casts and their volumes.
    pub magic: Option<magic_room::MagicRt>,
    /// The spell scripts' effect calls of this tick and the effects' state
    /// after the last effect update (`spell_fx`).
    pub fx_calls: Vec<spell_fx::Call>,
    /// The party's AI may cast (Donald's spells).
    pub party_spells: bool,
    /// The battle flag (`DAT_142a11404`) with its switching delay.
    pub party_battle: party_room::BattleMode,
    /// The second command deck (Summon, Party, Limit) and its lists.
    pub second_deck: Option<second_deck::SecondDeck>,
    /// The party limits' files, the limit running and the one the menu
    /// asked for.
    pub party_limits: Arc<party_limit::LimitSource>,
    /// What the members' kinds are rebuilt from (a weapon change).
    pub party_reload: Option<Arc<party_room::ReloadSource>>,
    pub party_limit: Option<party_limit::Running>,
    pub limit_request: Option<u16>,
    /// The summons' tables, the summon out, and what the menu asked for.
    pub summons: Option<summon::Source>,
    pub summon: Option<summon::Summoned>,
    pub summon_request: Option<u16>,
    pub summon_dismiss: bool,
    pub summon_serial: u64,
    /// FUN_1403f3fa0's direction counter (DAT_142ae5d78).
    pub summon_octant: u32,
    /// The save's config bits (+0x41a4) as the camp's Config last left
    /// them, and the summons whose `appear` event has played
    /// (DAT_142a24ed8).
    pub config_flags: u32,
    pub summons_seen: u32,
    /// DAT_1409acdd7: Genie's form number (1 Valor, 2 Wisdom, 4 Master,
    /// 5 Final), kept between summons.
    pub summon_form: u8,
    /// A Genie form command picked from the deck (trigger 11 on Genie).
    pub genie_command: Option<u16>,
    /// The stick's request the summon's script reads (`player_get_movement`).
    pub summon_stick: [f32; 3],
    /// The top deck's rows while a limit has the menu.
    pub deck_saved: Option<(Vec<Item>, Vec<Option<usize>>)>,
    /// Decide on a row a limit's command took this tick: its override
    /// record (0 the Attack row, 2 the Limit row).
    pub limit_decide: Option<usize>,
    /// The unattended `--command-deck-tour` (deck_tour.rs).
    pub deck_tour: bool,
    /// The unattended `--party-limit-tour` (limit_tour.rs).
    pub limit_tour: bool,
    /// The unattended `--limit-form-tour` (limit_form_tour.rs).
    pub limit_form_tour: bool,
    /// The unattended `--outfit-tour` (outfit.rs): its next step.
    pub outfit_tour: Option<usize>,
    /// That tour goes through the costume worlds (`--place-tour`).
    pub place_tour: bool,
    /// The unattended `--party-items-tour` (party_items_tour.rs).
    pub party_items_tour: bool,
    /// The unattended `--party-camp-tour` (party_camp_tour.rs).
    pub party_camp_tour: bool,
    /// The unattended `--summon-tour` (summon_tour.rs).
    pub summon_tour: bool,
    /// The deck swap (left, logical 0x10000) and open (right, 0x10000000)
    /// pressed since the last tick.
    pub deck_queued: bool,
    pub open_queued: bool,
    /// The party-hit tour (`--party-hit-tour`).
    pub party_hit_tour: bool,
    pub party_hit_state: party_hit_tour::State,
    /// The party-animation tour (`--party-anim-tour`).
    pub party_anim_tour: bool,
    pub party_anim_state: party_anim_tour::State,
    /// The Type 3 guard spheres of the enemies' attacks this tick (centre,
    /// radius): what a party member's Type 1 shot clashes with.
    pub enemy_guards: Vec<(Vec3, f32)>,
    /// The party's attack volumes of the last tick and the gallery enemies
    /// a member may aim at (party_room, enemy_battle_hits).
    pub party_volumes: Vec<party_room::OutVolume>,
    pub gallery_targets: Vec<party_room::GalleryTarget>,
    /// A target the party tour hangs in the air (an enemy that stays put).
    pub party_fixed_target: Option<party_room::GalleryTarget>,
    /// Items the party used that have not healed yet.
    pub party_items: Vec<party_room::PendingItem>,
    /// Volumes of a member's Bash that landed on a gallery enemy this tick:
    /// the member and the volume's key.
    pub party_struck: Vec<(usize, u64)>,
    pub fx_live: HashMap<u64, magic::FxLive>,
    /// The party slot the Magic menu's Cure target list picked (0 Sora)
    /// and the Magic row Cure was chosen from, while that list is open.
    pub cure_target: usize,
    pub cure_pick: Option<usize>,
    /// Donald and Goofy, following Sora.
    pub party: Vec<party_room::MemberRt>,
    /// The row's reserve (`row[3]`).
    pub reserve: Option<party_room::Reserve>,
    /// An event changed the party: the row before it, and sub-op 7's mode.
    pub party_notice: Option<([u8; 4], i16)>,
    /// The event before this room was skipped (`DAT_142a104a8`): arrivals
    /// pass through skippable entries (story_events.rs) until the field
    /// starts.
    pub event_skipped: bool,
    /// `--story-resume x,y,z,yaw`: an event with no jump ended and the field
    /// comes back in place (FUN_1403ac750 state 9 with kind 0): Sora where
    /// he stood, and FUN_1403ac000 raises 0x4c in place of the arrival's
    /// signal 0 (story_events.rs).
    pub story_resume: Option<([f32; 3], f32, bool)>,
    pub items: Option<item_room::ItemRt>,
    /// Drive forms (None when the form tables could not be read).
    pub drive: Option<drive_room::DriveRt>,
    /// Sora's battle voices: 00battle `vtbl`, the voice bank and the scan.
    pub voices: Option<drive_room::Voices>,
    /// Footsteps (frame trigger 2): the world's 12soundinfo, the current
    /// room's Sora bank, the step counter and the clip scan.
    pub step_info: Option<(u8, visual::footsteps::WorldInfo)>,
    pub step_bank: Option<i16>,
    /// The room's ambient bed request id (12soundinfo bank and number).
    pub ambient: Option<u32>,
    pub steps: visual::footsteps::Steps,
    pub step_scan: Option<(u64, Action, u32)>,
    /// The map's own effects, whose category elements are the ground dust.
    pub map_pax: Option<Arc<object_effect::Pax>>,
    pub dust_scan: Option<(u64, Action, u32)>,
    /// The scan of the actor's own frame-8 sounds.
    pub move_se_scan: Option<(u64, Action, u32)>,
    /// Each object's motion-sound slots (motion_sound), by owner.
    pub motion_sounds: HashMap<motion_sound::Owner, motion_sound::MotionSoundSlots>,
    /// Requests an object owns raised this tick (each with its own mixer
    /// key), the key counter, and owned keys to fade out over
    /// `motion_sound::SLOT_FADE` (FUN_1403c7300) or to stop at once.
    pub sound_owned: Vec<motion_sound::Request>,
    pub sound_keys: u32,
    pub sound_fades: Vec<u32>,
    pub sound_key_stops: Vec<u32>,
    /// Gallery actors whose object is stopped this tick (stop requests,
    /// obj+0x64c bit 0: FUN_1403baad0).
    pub actor_stopped: std::collections::HashSet<u64>,
    /// What an effect started with a gallery actor reads of it each tick
    /// (FUN_1402c5f70 / FUN_1402c58f0); gone once the actor is deleted.
    actor_held: HashMap<u64, bound_object::Held>,
    /// Placed requests muted this frame: their effect is not drawn or its
    /// object is stopped (FUN_1402c58f0 -> FUN_1401df020).
    pub sound_mute: Vec<u32>,
    /// Vibration: the waves, the running one, this tick's motor bytes (set
    /// once per simulation tick, sent to the pad by `rumble_output`) and the
    /// frame trigger 31 scan.
    pub vibration: Option<player::vibration::Library>,
    pub rumble: player::vibration::Playback,
    pub motors: [u8; 2],
    pub motors_fresh: bool,
    pub vibration_scan: Option<(u64, Action, u32)>,
    /// The shown kit's attack shapes by collision group.
    pub sora_attack: HashMap<u8, Vec<character_kit::AttackShape>>,
    /// The Keyblade swings' environment test (wall_hit.rs).
    pub wall: wall_hit::WallHit,
    /// Hits each victim has taken, for the alternating hit sound.
    pub victim_hits: HashMap<u64, u8>,
    pub menu_up_queued: bool,
    pub menu_down_queued: bool,
    pub enemy: Option<EnemyRuntime>,
    pub display: Vec<Vec3>,
    /// The clip frame the shown pose came from (research logging).
    pub display_frame: usize,
    /// Sora's body is skinned on the GPU (visual::skin): his root holds
    /// `display_bones` and `display` is kept only for unattended logs.
    pub sora_skinned: bool,
    /// The shown pose's bone matrices (root removed) and those of
    /// `blend_from`'s pose, when skinned on the GPU.
    pub display_bones: Vec<Mat4>,
    pub blend_from_bones: Vec<Mat4>,
    /// Pose, Keyblade transform and start tick of the active crossfade.
    pub blend_from: Option<(Vec<Vec3>, Transform, u64)>,
    /// The joints behind `display` and behind `blend_from`'s pose (empty
    /// when the shown clip has none), for joint-space blends.
    pub display_joints: Vec<data::motion_eval::World>,
    pub blend_from_joints: Vec<data::motion_eval::World>,
    /// The IK chains of those joints, which the blend re-solves (none for a
    /// blended pose: its snapshot holds no motion).
    pub display_chains: Vec<data::motion_eval::ChainTop>,
    pub blend_from_chains: Vec<data::motion_eval::ChainTop>,
    pub display_hand: Transform,
    pub weapon_indices: Vec<Vec<u32>>,
    /// The same for slot 1's Keyblade (the form's own).
    pub weapon2_indices: Vec<Vec<u32>>,
    /// The equipped Keyblade's own effects once a kit was built for it (None:
    /// the room's default), and whether the effect sources must take it.
    pub weapon_pax: Option<Arc<object_effect::Pax>>,
    pub weapon_pax_changed: bool,
    pub weapon_display: Vec<Vec3>,
    pub shown_action: Option<(Action, u64)>,
    pub action_started: u64,
    pub exit_code: Option<u8>,
    pub show_collision: bool,
    /// The debug menu's performance overlay (`perf_overlay`).
    pub perf_overlay: bool,
    pub rendered_frames: u64,
    pub autoplay_failed: bool,
    /// Sound requests raised this tick: (id, cause).
    pub sound_queue: Vec<(u32, &'static str)>,
    /// Texts for the information bar raised this tick (FUN_14017b710).
    pub info_texts: Vec<Vec<u8>>,
    /// Sound requests with a place (FUN_1401de150): (id, cause, scene
    /// position).
    pub sound_at: Vec<(u32, &'static str, [f32; 3])>,
    /// Where each placed request that follows its effect is this tick (id,
    /// scene position; FUN_1402c58f0 -> FUN_1401deee0).
    pub sound_follow: Vec<(u32, [f32; 3])>,
    /// The final Xemnas's crowd of lasers as its host left it this tick
    /// (actor, object, crowd), for its effects to draw.
    pub laser_show: Option<(u64, u32, enemy::traps::laser::Crowd)>,
    /// The looks the crowd's effects wrote back, for its host's next tick.
    pub laser_looks: Option<enemy_script::LaserLooks>,
    /// The actor whose crowd's four effects are started.
    pub laser_fx: Option<u64>,
    /// How far this room's sounds carry (12soundinfo's 3D rate,
    /// FUN_1401def80).
    pub sound_range: f32,
    /// The room reverb's wet return (presetWet × the 12soundinfo level).
    pub reverb_wet: f32,
    /// The room's spot sounds (`spot_sounds`).
    pub spots: Vec<spot_sounds::Spot>,
    /// Items whose name window is due (FUN_1401595d0): the boxes that arrived.
    pub treasure_items: Vec<u16>,
    /// This tick's defeated objects' keys (FUN_1403db680) and the reaction
    /// commands taken (FUN_1403a8b10), for the journal's counters.
    pub defeated_keys: Vec<u16>,
    pub command_presses: Vec<u16>,
    /// Items a chest gave, for its window (FUN_140159550).
    pub treasure_boxes: Vec<u16>,
    /// A big chest's item, for dk::TREASURE_EVENT_INFO (FUN_1401595b0).
    pub treasure_events: Vec<u16>,
    /// The field's decide press this tick.
    pub decide_now: bool,
    /// A chest's reaction was taken (reaction_command.rs).
    pub chest_wanted: Option<usize>,
    /// The unattended `--chest-tour`.
    pub chest_tour: bool,
    /// The unattended `--crowd-tour`.
    pub crowd_tour: bool,
    /// The unattended `--piece-tour`.
    pub piece_tour: bool,
    /// Pieces a script's `jigsaw_get` gave this tick: (puzzle, piece).
    pub jigsaw_got: Vec<(u8, u8)>,
    /// Texts due in the prize window as they are (FUN_1401595d0 with a
    /// message already made, as a taken puzzle piece's name).
    pub treasure_texts: Vec<Vec<u8>>,
    /// Action start tick and clip tick already scanned for sound triggers.
    pub sound_frame: Option<(u64, u32)>,
    pub effect_queue: Vec<EffectRequest>,
    /// Cleanups asked for (cleanup.rs).
    pub cleanups: Vec<cleanup::Scope>,
    /// Elements to start next tick at a place other than Sora's own.
    pub fx_queue: Vec<drive_fx::Placed>,
    /// Elements an extension starts, each with its style.
    pub fx_styled: Vec<(drive_fx::Placed, drive_fx::Style)>,
    /// Battle actors' scene position and yaw this tick, and the motion
    /// serial and frame their triggers were last scanned at.
    pub actor_poses: HashMap<u64, (Vec3, f32)>,
    /// The battle actors' bones of this tick (effects bound to them).
    pub actor_bones: HashMap<u64, enemy_combat::ActorBones>,
    /// Each battle actor's body-centre and heal-point offsets (bone codes
    /// 0x4001 / 0x4009, [`enemy_combat::centre_offsets`]).
    pub actor_centres: HashMap<u64, [Vec3; 2]>,
    pub actor_scan: HashMap<u64, (u64, f32)>,
    /// Weapon trail: whether its effect is alive (the exe's handle at
    /// `obj+0xc00`, FUN_1403effa0), and the calibrated bone length.
    /// Each weapon slot's trail: live, and the blade length it measured.
    pub trail_live: [bool; 2],
    pub trail_length: [Option<f32>; 2],
    /// Slot 1's Keyblade effects (its own `obj/<model>.a.us`).
    pub weapon2_pax: Option<Arc<object_effect::Pax>>,
    /// Effect owners whose running instances are to be released.
    pub fx_release: Vec<u8>,
    /// Effect owners whose running instances fade out over the frames.
    pub fx_fade: Vec<(u8, f32)>,
    /// Map effect groups to end (None = all of them).
    pub fx_clear_map: Vec<Option<u8>>,
    /// The area's map effects still to be started (a new area).
    pub map_fx_pending: bool,
    /// Looping sound requests to stop (a map effect that ended).
    pub sound_stops: Vec<u32>,
    /// Each battle actor's voice slot (enemy_battle::VoiceSlot).
    pub enemy_voice_slots: HashMap<u64, enemy_battle::VoiceSlot>,
    /// Sora's and each party member's own YS::VOICE (obj+0xbb4), by owner:
    /// their battle lines take turns by the vtbl row's priority
    /// (FUN_1403ce580; `voice_slot`).
    pub party_voices: HashMap<motion_sound::Owner, enemy_battle::VoiceSlot>,
    /// The sound bank of each of Sora's weapon objects (slot 0, slot 1),
    /// from the Keyblade's own archive (obj+0xbb0); None: the room's
    /// Kingdom Key, bank 500 ([`WEAPON_BANK`]). Banks read with a kit wait
    /// in `pending_banks` until `play_sounds` registers them.
    pub keyblade_banks: [Option<u16>; 2],
    pub pending_banks: Vec<Vec<u8>>,
    /// The vacuums' pull on each party member this tick (boss::requests).
    pub party_push: Vec<[f32; 3]>,
    /// Field talk: control locked, and this tick's reaction / advance
    /// presses (Triangle; decide, back or Triangle).
    pub talking: bool,
    pub rc_queued: bool,
    /// Triangle pressed since the last tick, for an extension's driver.
    pub flow_queued: bool,
    /// A save point's Save was chosen: the camp opens the file menu.
    pub save_menu_wanted: bool,
    /// A gate's reaction was taken: `LoadedArea::gates` index.
    pub gate_wanted: Option<usize>,
    /// A shop's signal was raised (FUN_1401518e0).
    pub shop_wanted: Option<i16>,
    /// A world screen's open signal (FUN_1402e4570), and the answer it
    /// raised on close (FUN_1402f5e50).
    pub world_menu_wanted: Option<i32>,
    pub answer_signal: Option<i32>,
    /// A Coliseum cup's Yes (FUN_14030a3b0): battle program, entrance.
    pub answer_jump: Option<(u16, u8)>,
    /// The other world a door is fading out to.
    pub door_out: Option<(u8, u8, u8)>,
    /// Files the save point's menu wrote this run, and the world and area
    /// of the save point last used.
    pub files_saved: u32,
    pub save_place: Option<(u8, u8)>,
    /// The save the room started from and what a new one is built on.
    pub save: game_save::SaveState,
    pub advance_queued: bool,
    /// The reaction-command search's records and the command manager's
    /// reaction state: the slot, the held command, this tick's press
    /// (reaction_command.rs).
    pub reaction_commands: Option<reaction_command::Commands>,
    pub reaction: reaction_command::State,
    /// Offers the search made so far (the tours alternate on it).
    pub offers_seen: u32,
    /// DAT_142a11400 bit 1: a mission's boss was beaten (commands locked,
    /// Sora cannot be hurt).
    pub battle_won: bool,
    /// Camera mode 3 (`camera_watch`) and the global screen fade dk::Fade
    /// scripts drive (boss.rs).
    pub camera_watch: Option<boss::Watch>,
    /// The object whose own `comd` art the command menu wears
    /// (`obj_hook_command_image`, FUN_1403daf00).
    pub menu_object_skin: Option<u32>,
    pub screen_fade: Fade,
    /// A running mission overlay's camera (scene transform, field of view)
    /// and its `SeqBlur` weight with the event frame it belongs to.
    pub overlay_camera: Option<boss::OverlayView>,
    /// A big chest's event camera.
    pub chest_camera: Option<boss::OverlayView>,
    pub overlay_blur: Option<(f32, i32)>,
    /// The voice bank of each battle enemy object (objentry id).
    pub enemy_voice_banks: HashMap<u32, u16>,
    /// Sora's objentry weight (vacuums).
    pub sora_weight: f32,
    /// The scripts' lights' scene tint (0x80 = 1.0, FUN_1403f7040).
    pub scene_tint: [u8; 3],
    /// The area's mission (boss.rs), whether its load was tried, the event
    /// signals posted for it, and whether its clear has finished.
    pub mission: Option<boss::Mission>,
    pub mission_tried: bool,
    /// King Mickey's turn after Sora's fall (mickey.rs).
    pub mickey: Option<mickey::MickeyTurn>,
    /// The engine generator (DAT_140783ca0) for Mickey's roll.
    pub mickey_rng: enemy::world::Lcg,
    /// Sora's stand-up after Mickey's revive (Mickey's motion slot 0xfd,
    /// FUN_140416100), by Mickey's object, waiting for Sora's own kit.
    pub mickey_stand_up: Option<u16>,
    /// The event of Mickey's archive FUN_1403db2f0 runs (his arrival's "00",
    /// the revive's "10"), the object its base follows, and its camera.
    pub mickey_event: Option<(boss::Overlay, mickey::EventBase)>,
    pub mickey_camera: Option<boss::OverlayView>,
    /// The current events held apart from their objects (current_event.rs).
    pub current_event: current_event::Holds,
    /// Sora's body lying in Mickey's motion slot 0xfc while Mickey plays.
    pub mickey_lying: Option<mickey::Lying>,
    /// The friends made anew after Mickey's revive, fading in (party index,
    /// their +0xa08 ramp).
    pub mickey_friends_fade: Vec<(usize, enemy::sysobj::Fade)>,
    /// `trap_mission_failed` ran: a boss fight's room ends (boss_fight.rs).
    pub mission_failed: bool,
    pub mission_signals: Vec<(i32, i32)>,
    /// The Light Cycle's turn prompt task and this frame's HUD plays
    /// (light_cycle_race.rs).
    pub cycle_prompt: player::light_cycle::Prompt,
    pub cycle_prompt_plays: Vec<player::light_cycle::PromptPlay>,
    /// The area's zone task (FUN_1403a4f90): Sora's zone tag (+0xcf4,
    /// `touch_zone`; `None` without an area) and each battle actor's, by
    /// actor id. Scripts read them the frame after.
    pub sora_zone: Option<u32>,
    pub actor_zones: Vec<(u64, u32)>,
    /// The same signals, after the mission's, for the area's event entries
    /// (story_events.rs; only with the switch on).
    pub story_signals: Vec<(i32, i32)>,
    pub mission_cleared: bool,
    /// The place has a `PRIZE_COLOSSEUM` (objentry 0x859, the Coliseum
    /// rounds' set `b_z0`): its singleton (DAT_142aea420) scores each kill
    /// (FUN_140414b50).
    pub colosseum_prize: bool,
    /// The place has a `PRIZE_TT` (a Struggle match) and its orbs out.
    pub struggle_prize: bool,
    pub struggle_orbs: Vec<struggle_orbs::StruggleOrb>,
    /// DAT_142a11400 bit 17 (`trap_status_no_gameover`, a Coliseum round's
    /// mission sets it): Sora's fall raises 0x5a instead of the game over
    /// (FUN_140403300); and whether it was raised for this fall.
    pub no_gameover: bool,
    /// DAT_142a11400 bit 20 (`status_close_pete_curtain`) as the mission's
    /// script left it: one of the terms that shut camera mode 6's follow gate.
    pub pete_curtain: bool,
    /// A mission's end asked for a mode-8 list (FUN_1403a3540): the
    /// definition and whether the mission was the Coliseum's (kind 0x1e).
    pub choice_wanted: Option<(u16, bool)>,
    pub no_gameover_raised: bool,
    /// The game speed (DAT_140717424) a running overlay set, the share of a
    /// field step it has accumulated, and whether the field steps now.
    pub game_speed: f32,
    pub speed_carry: f32,
    pub field_step: bool,
    /// DAT_142a11404: the battle style (2: a mission's boss style, forced
    /// for the whole mission by its record's flag bit 0, FUN_1403ab690).
    pub battle_style: u8,
    /// Unattended capture ticks and end for this room.
    pub captures: Vec<u64>,
    pub autoplay_end: u64,
}

/// Sound output and banks; requests resolve by id (bank·1000 + sound).
#[derive(Resource)]
pub struct Audio {
    pub output: Option<audio::Output>,
    pub banks: Banks,
    pub alarm: bool,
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

pub struct MenuState {
    pub menu: CommandMenu,
    pub sheet: Sheet,
    pub font: SystemFont,
    /// The font image's icon plane (0x09 icons: the list rows' buttons).
    pub icons: SystemFont,
    /// The layout file loaded for the current world (None: the configured
    /// one) and the language its world layouts are read in.
    pub layout: Option<String>,
    pub language: String,
}

/// Sora's field gauge: the translated GAUGE_PLAYER logic, drawn into the
/// HUD canvas (`visual::hud_canvas`) shown as a full-window overlay.
#[derive(Resource)]
pub struct Hud {
    /// Gauge sheet, then the face sheet when configured.
    pub sheets: Vec<Sheet>,
    /// The area-change iris layout.
    pub iris: Option<Sheet>,
    pub menu: Option<MenuState>,
    pub gauge: Gauge,
    /// Donald's and Goofy's gauges (GAUGE_FRIEND), made when the member
    /// exists, and the sheets of their faces.
    pub friends: [Option<FriendGauge>; 2],
    pub friend_faces: [Option<usize>; 2],
    /// The Scan target gauge (GAUGE_ENEMY, layer 6) and what it shows.
    pub enemy_gauge: EnemyGauge,
    pub scan: enemy_target::ScanTracker,
    /// The HUD slot-height table that popups register in (the Scan gauge stacks
    /// on it).
    pub slots: visual::hud_slots::HudSlots,
    /// The `fiel` sheet and the lock-on reticle drawn from it.
    pub field: Sheet,
    pub reticle: visual::lock_on::Reticle,
    pub reticle_draw: Option<Draw>,
    /// The reaction command's target marker (FUN_140408520 → FUN_14017c570).
    pub reaction_marker: visual::lock_on::Marker,
    /// Chicken Little's limit reticle (FUN_14017c570 with 3, or 0x19 on a
    /// target), bound to his aim point.
    pub limit_reticle: Option<visual::lock_on::LockOn>,
    pub stats: GaugeStats,
    /// The canvas image and its pixels per layout unit.
    pub image: Handle<Image>,
    pub scale: f32,
    pub updated: bool,
    /// The next draw sends every sheet again (one was replaced in place).
    pub forget: bool,
    /// `KH2RW_HUD_COMPARE`: the software canvas beside the GPU one.
    pub compare: Option<hud_compare::HudCompare>,
    /// The form level-up panels (sprite priority 9000, after the gauge).
    pub panels: visual::level_up::Panels,
    /// The windows that name an obtained item.
    pub treasure: visual::treasure_info::TreasureInfo,
    /// dk::Exp popups at kills (priority 3800, `fiel`).
    pub exp_popups: visual::exp_popup::ExpPopups,
    /// dk::NEXT_EXP (slot 14) and dk::GET_MUNNY (slot 17), `fiel`.
    pub next_exp: visual::field_counter::Counter,
    pub munny_window: visual::field_counter::Counter,
    /// dk::INFORMATION_WINDOW (slot 1, priority 8000, `gaug`).
    pub info_bar: visual::info_bar::InfoBar,
    /// dk::Radar (slot 18, priority 5000) with its picture's and frame's
    /// textures, the (world, area, op 0x0e picture) it was made for and
    /// the thread loading the next one.
    pub radar: Option<(
        visual::radar::Radar,
        visual::menu_screen::Texture,
        visual::menu_screen::Texture,
    )>,
    pub radar_key: Option<(u8, u8, u32)>,
    pub radar_loading: Option<std::thread::JoinHandle<Option<nav_map::Loaded>>>,
    /// A party limit's gauge and combo counter while it runs.
    pub limit_hud: Option<party_limit::LimitHud>,
    /// The running mission's gauges (boss::GaugeWidget), made once as it
    /// starts.
    pub mission_gauges: Option<Vec<MissionGaugeHud>>,
    /// And its counts' and combo counter's widgets (boss::CountWidget).
    pub mission_counts: Option<Vec<MissionCountHud>>,
    /// And its timer's and stopwatch's readouts (dk::TIMER, in the slot
    /// table; mission_readout.rs).
    pub mission_timer: Option<mission_readout::Readout>,
    pub mission_watch: Option<mission_readout::Readout>,
    /// And its start banner this frame.
    pub mission_banner: Option<(Arc<visual::hud::Sheet>, Vec<data::sprite_sequence::Quad>)>,
    /// The Light Cycle's `tr_cy.2ld` turn arrows (light_cycle_race.rs).
    pub cycle_prompt: Option<(Arc<Sheet>, visual::cycle_prompt::CyclePrompt)>,
    /// The limit whose `comd` sheet the command menu wears while its
    /// special deck is up (FUN_14015de90).
    pub menu_skin: Option<(Arc<party_limit::LimitSource>, usize)>,
    /// An object's own `comd` sheet the menu wears (`obj_hook_command_image`):
    /// the object and the sheet read from its `obj/<model>.a.us`.
    pub object_skin: Option<(u32, Arc<Sheet>)>,
}

/// The original's default follow camera, ticked with the simulation in the
/// game's own world space (Y down: scene (x, -y, -z)).
#[derive(Resource)]
pub struct CameraRig {
    pub camera: FollowCamera,
    pub previous_position: [f32; 3],
    /// Mouse motion (counts) not yet taken by a tick, and the stick's
    /// multiplier for it (input::mouse_look).
    pub mouse_counts: Vec2,
    pub mouse_gain: f32,
    pub recenter_queued: bool,
    /// First person last tick, and Sora's fade ramp (`actor+0xa10`: value and
    /// step, FUN_1403b7810) with its end.
    pub was_first_person: bool,
    pub fade: FadeRamp,
    /// Camera mode 9 (Chicken Little's limit) last tick.
    pub was_aiming: bool,
    /// The map's camera collision in game world space.
    pub collision: CameraCollision,
    pub collision_hits: u64,
    /// An extension's camera over the follow camera, this tick.
    pub extra_view: Option<boss::OverlayView>,
}

/// FUN_1403b7810's ramp: a value and its per-frame step toward `end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeRamp {
    pub value: f32,
    pub step: f32,
    pub end: f32,
}

impl FadeRamp {
    const SHOWN: FadeRamp = FadeRamp {
        value: 1.,
        step: 0.,
        end: 1.,
    };

    /// `FUN_1403b7810(ramp, start, end, 30)`.
    pub fn start(start: f32, end: f32) -> Self {
        FadeRamp {
            value: start,
            step: (end - start) / follow_camera::FIRST_PERSON_FADE_FRAMES,
            end,
        }
    }

    pub fn tick(&mut self) {
        self.value += self.step;
        if (self.step > 0. && self.value >= self.end) || (self.step < 0. && self.value <= self.end)
        {
            self.value = self.end;
            self.step = 0.;
        }
    }
}

/// The camera's collision: a map's COCT worlds queried like the executable's
/// camera ray (planes, surface nibbles), or plain triangles for the generated
/// arena.
pub struct CameraCollision {
    pub worlds: Vec<::collision::World>,
    pub triangles: Vec<[[f32; 3]; 3]>,
}

impl CameraCollision {
    pub fn new(room: &visual::room::LoadedRoom) -> Self {
        Self {
            // The COCT vertices already are game world coordinates.
            worlds: room
                .camera_collisions
                .iter()
                .filter_map(|c| ::collision::World::new(c, u64::MAX).ok())
                .collect(),
            triangles: room
                .camera_triangles
                .iter()
                .map(|t| t.map(|p| to_world(p.to_array())))
                .collect(),
        }
    }

    /// Plain triangles in game world coordinates (another game's map).
    pub fn from_triangles(triangles: Vec<[[f32; 3]; 3]>) -> Self {
        Self {
            worlds: Vec::new(),
            triangles,
        }
    }

    pub fn polygons(&self) -> usize {
        self.triangles.len()
    }

    pub fn cast(&self, from: [f32; 3], to: [f32; 3]) -> Option<follow_camera::RayHit> {
        if self.worlds.is_empty() {
            return follow_camera::triangle_hit(&self.triangles, from, to);
        }
        let squared = |p: [f32; 3]| (0..3).map(|i| (p[i] - from[i]).powi(2)).sum::<f32>();
        self.worlds
            .iter()
            .filter_map(|w| w.camera_ray(from, to))
            .min_by(|a, b| squared(a.point).total_cmp(&squared(b.point)))
            .map(|hit| follow_camera::RayHit {
                point: hit.point,
                normal: hit.normal,
                surface: hit.surface,
            })
    }
}

/// Scene (Y up) to game world (Y down) and back; the map is converted with
/// (x, -y, -z).
pub fn to_world(p: [f32; 3]) -> [f32; 3] {
    [p[0], -p[1], -p[2]]
}
pub fn from_world(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], -p[2])
}

/// Starts the map elements of every background group set in `mask`, in
/// bit order and then table order (FUN_1402c7010 per set bit).
pub fn start_map_effects(
    game: &mut Game,
    pax: &Arc<object_effect::Pax>,
    mask: u64,
    only: Option<u8>,
) {
    for bit in 0..64u8 {
        if mask >> bit & 1 == 0 || only.is_some_and(|o| o != bit) {
            continue;
        }
        for (index, element) in pax.elements.iter().enumerate() {
            if element.group == bit {
                game.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax: pax.clone(),
                        id: element.id,
                        owner: 0xfd,
                    },
                    anchor: drive_fx::Anchor::Map { index },
                });
            }
        }
    }
}

/// FUN_1403ba300: first person is possible in a physics mode with flag bit 7
/// (ground, air; not Quick Run's mode 0x10 or the glides' 0x11 / 0x12), with
/// `obj+0x194` bit 1 (range trigger 46) clear and `obj+0x18c` bit 14 clear.
/// Bit 14 is the riding state (`obj+0x2b0`, the ridden object, replaces the
/// actor in `FUN_14040d810` / `FUN_14040e4e0` when it is set); no rideable
/// object exists in the room, so it is always clear here.
pub fn first_person_allowed(player: &Player, clips: &Clips) -> bool {
    use player::growth::motion::{GLIDE, GLIDE_STAND, QUICK_RUN, QUICK_RUN_END};
    !player.dead()
        && !player.first_person_blocked(clips)
        && !matches!(player.action, Action::Growth(m)
            if (QUICK_RUN..=QUICK_RUN_END).contains(&m) || (GLIDE..=GLIDE_STAND).contains(&m))
}

/// Sora's current action where it matters to the camera's zoom lock
/// (FUN_1403babf0 reads obj+0xc): the carpet ride's, or merman Sora's
/// ACTION_LM (0x1d), ACTION_LM_SWIM (0x27) in its dash. `None` for the
/// room's other actions, none of which has the flag.
fn zoom_action(game: &Game) -> Option<u8> {
    use player::player_class::action;
    if let Some(a) = carpet_room::action() {
        return Some(a);
    }
    let p = &game.sora.player;
    p.merman_tuning.is_some().then_some(if p.swim.dash {
        action::MERMAN_SWIM
    } else {
        action::MERMAN
    })
}

/// `KH2RW_TOUR_ZOOM=<from>-<to>` [tour aid]: the ticks the right stick
/// zooms out.
fn tour_zoom(tick: u64) -> bool {
    static RANGE: std::sync::OnceLock<Option<(u64, u64)>> = std::sync::OnceLock::new();
    RANGE
        .get_or_init(|| {
            let v = std::env::var("KH2RW_TOUR_ZOOM").ok()?;
            let (a, b) = v.split_once('-')?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        })
        .is_some_and(|(a, b)| (a..=b).contains(&tick))
}

/// `KH2RW_TOUR_HANG` [tour aid]: where and when the ledge-hang tour drops
/// Sora, and when it pushes the stick up.
#[derive(Clone, Copy)]
struct TourHang {
    at: [f32; 3],
    yaw: f32,
    drop: u64,
    climb: u64,
}

fn tour_hang() -> Option<TourHang> {
    static HANG: std::sync::OnceLock<Option<TourHang>> = std::sync::OnceLock::new();
    *HANG.get_or_init(|| {
        let v = std::env::var("KH2RW_TOUR_HANG").ok()?;
        let n: Vec<f32> = v
            .split(',')
            .map(|s| s.trim().parse().ok())
            .collect::<Option<_>>()?;
        let [x, y, z, yaw, drop, climb] = n[..] else {
            return None;
        };
        Some(TourHang {
            at: [x, y, z],
            yaw,
            drop: drop as u64,
            climb: climb as u64,
        })
    })
}

/// `KH2RW_TOUR_RIDE=<tick>,<actor>[,<stick from>]` [tour aid]: when the
/// ride tour drops Sora onto an actor's meshes, which actor, and from when
/// the stick pushes forward.
pub(crate) fn tour_ride() -> Option<(u64, u64, Option<u64>)> {
    static RIDE: std::sync::OnceLock<Option<(u64, u64, Option<u64>)>> = std::sync::OnceLock::new();
    *RIDE.get_or_init(|| {
        let v = std::env::var("KH2RW_TOUR_RIDE").ok()?;
        let n: Vec<u64> = v
            .split(',')
            .map(|s| s.trim().parse().ok())
            .collect::<Option<_>>()?;
        match n[..] {
            [tick, actor] => Some((tick, actor, None)),
            [tick, actor, from] => Some((tick, actor, Some(from))),
            _ => None,
        }
    })
}

/// [Tour aid] A ride tour (`KH2RW_TOUR_RIDE`) has dropped Sora: from then on
/// the enemy-combat tour neither attacks, casts, guards nor places him.
pub(crate) fn ride_tour_holds(tick: u64) -> bool {
    tour_ride().is_some_and(|(at, _, _)| tick >= at)
}

/// FUN_1403b58c0 for Sora: the centre of the first live HEAD entry (kind
/// 0x11) of his collision list, else that of his TARGET entry
/// (FUN_1403bdde0), scene side. FUN_1403c9c00 places an entry on a
/// skeleton bone through the bone's matrix: the object's +0x9b8 bit 10,
/// which it needs, is set by the motion calculation (FUN_1403beec0 /
/// FUN_1403bfab0) for every posed object. An entry on the origin (bone code
/// 0x4000) is turned with Sora. Both are lifted by the entry's height
/// offset. Only asked for while Sora hangs.
fn hang_point(game: &Game) -> Option<Vec3> {
    if !game.sora.player.hang_camera() {
        return None;
    }
    let centre = |e: &object_collision::Entry| -> Option<Vec3> {
        let offset = Vec3::from_array(e.position.map(f32::from));
        let lift = Vec3::Y * f32::from(e.position_height);
        if e.bone as u16 & 0x4000 != 0 {
            let p = Vec3::from_array(game.sora.player.position);
            let turn = Quat::from_rotation_y(game.sora.player.yaw);
            Some(p + turn * enemy_combat::origin_offset(offset) + lift)
        } else {
            drive_fx::sora_bone_point(game, e.bone as usize, offset).map(|p| p + lift)
        }
    };
    game.player_head_shape
        .as_ref()
        .and_then(centre)
        .or_else(|| game.player_target_shape.as_ref().and_then(centre))
        .filter(|p| p.is_finite())
}

/// Camera mode 6 follows Sora's ledge hang (FUN_14040efa0 enters it,
/// FUN_14040ee70 / FUN_14040ef20 end it), with a `ledge_hang` log event at
/// each change.
fn follow_hang(game: &mut Game, camera: &mut follow_camera::FollowCamera) {
    let hanging = game.sora.player.hang_camera();
    let was = matches!(camera.special, follow_camera::Special::Hang { .. });
    if hanging == was {
        if was && game.tick.is_multiple_of(30) {
            let anchor = match camera.special {
                follow_camera::Special::Hang { anchor, .. } => Some(anchor),
                _ => None,
            };
            let record = serde_json::json!({"event":"camera_mode","tick":game.tick,
                "mode":camera.mode_number(),"eye":camera.eye,"look_at":camera.look_at,
                "radius":camera.radius,"yaw":camera.yaw,"anchor":anchor});
            game.event(record);
        }
        return;
    }
    if hanging {
        camera.enter_hang();
    } else {
        camera.leave_hang();
    }
    let point = hang_point(game).map(|v| v.to_array());
    let p = &game.sora.player;
    let record = serde_json::json!({"event":"ledge_hang","tick":game.tick,
        "hanging":hanging,"climbing":p.hang.is_some_and(|h| h.climbing),
        "polygon":p.hang.map(|h| h.polygon),"action":format!("{:?}", p.action),
        "position":p.position,"yaw":p.yaw,"camera_mode":camera.mode_number(),"point":point,"head_bone":game.player_head_shape.map(|e| e.bone)});
    game.event(record);
}

/// A `camera_zoom_lock` log event when the lock or the action changes, and
/// one every 30 ticks of a zoom tour, with the camera radius as the last
/// tick left it.
fn log_zoom_lock(game: &mut Game, action: Option<u8>, locked: bool, radius: f32) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    let key = u32::from(action.unwrap_or(0xff)) | u32::from(locked) << 8;
    let tick = game.tick;
    let changed = LAST.swap(key, Ordering::Relaxed) != key;
    if changed || tour_zoom(tick) && tick.is_multiple_of(30) {
        game.event(serde_json::json!({"event":"camera_zoom_lock","tick":tick,
            "action":action,"locked":locked,"radius":radius}));
    }
}

pub fn camera_input(player: &Player, previous: [f32; 3], speed: f32) -> CameraInput {
    let [s, c] = [player.yaw.sin(), player.yaw.cos()];
    CameraInput {
        player_position: to_world(player.position),
        player_forward: to_world([s, 0., c]),
        moved: player.position[0] != previous[0] || player.position[2] != previous[2],
        speed,
        ..Default::default()
    }
}

#[derive(Component)]
pub struct SoraRoot;
#[derive(Component)]
pub struct SoraPart(pub usize);
#[derive(Component)]
pub struct WeaponPart(pub usize);
#[derive(Component)]
pub struct WeaponRoot;
#[derive(Component)]
pub struct CollisionOverlay;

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
    let bank = game.keyblade_banks.get(slot).copied().flatten();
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
fn sound_owner_seen(game: &Game, owner: motion_sound::Owner) -> motion_sound::Seen {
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
        Owner::Actor(id) => match game.actor_poses.get(&id) {
            None => Seen::Gone,
            Some(p) => other(p.0.to_array(), game.actor_stopped.contains(&id)),
        },
        Owner::RoomEnemy => match game.enemy.as_ref() {
            Some(rt) if !rt.enemy.gone => other(rt.enemy.position, false),
            _ => Seen::Gone,
        },
    }
}

impl Game {
    /// The game-over tour's scripted knock-out tick.
    pub fn tour_defeat_due(&self) -> bool {
        self.tick == game_over::TOUR_DEFEAT
    }

    /// A request `owner` owns (`motion_sound`), placed at `at` and followed
    /// by `link`'s rule while it plays. Returns its mixer key.
    pub fn play_owned(
        &mut self,
        id: u32,
        cause: &'static str,
        owner: motion_sound::Owner,
        link: motion_sound::Link,
        at: [f32; 3],
    ) -> u32 {
        let key = motion_sound::next_key(&mut self.sound_keys);
        self.sound_owned.push(motion_sound::Request {
            key,
            id,
            cause,
            owner: Some(owner),
            link,
            at,
        });
        key
    }

    /// Frame trigger 8 of `owner` at `at` (FUN_1403c8280): skipped while the
    /// same id is live in its slots; with every slot busy it plays placed
    /// but not followed.
    pub fn play_slot_sound(
        &mut self,
        id: u32,
        cause: &'static str,
        owner: motion_sound::Owner,
        at: [f32; 3],
    ) {
        slot_sound(
            self.motion_sounds.entry(owner).or_default(),
            &mut self.sound_keys,
            &mut self.sound_owned,
            &mut self.sound_at,
            (id, cause, owner, at),
        );
    }

    /// [`Self::play_slot_sound`] of trigger id `slot_id` played as `id`
    /// (FUN_1403dadf0's weapon-bank swap).
    pub fn play_slot_sound_as(
        &mut self,
        slot_id: u32,
        id: u32,
        cause: &'static str,
        owner: motion_sound::Owner,
        at: [f32; 3],
    ) {
        slot_sound_as(
            self.motion_sounds.entry(owner).or_default(),
            &mut self.sound_keys,
            &mut self.sound_owned,
            &mut self.sound_at,
            (slot_id, id, cause, owner, at),
        );
    }

    /// FUN_1403c7300 on `owner`'s slots (a motion start, the object's
    /// removal): their sounds fade out and the slots clear.
    pub fn clear_slot_sounds(&mut self, owner: motion_sound::Owner) {
        if let Some(slots) = self.motion_sounds.get_mut(&owner) {
            let keys = slots.clear();
            self.sound_fades.extend(keys);
        }
    }

    /// A gallery actor was deleted: its slot sounds fade (FUN_1403dabe0)
    /// and its voice line stops (FUN_1403da540 -> FUN_1403cd8e0).
    pub fn forget_actor(&mut self, id: u64) {
        self.clear_slot_sounds(motion_sound::Owner::Actor(id));
        self.motion_sounds.remove(&motion_sound::Owner::Actor(id));
        if let Some(key) = self
            .enemy_voice_slots
            .remove(&id)
            .and_then(|s| s.playing_key())
        {
            self.sound_key_stops.push(key);
        }
        self.actor_stopped.remove(&id);
        self.actor_held.remove(&id);
    }

    pub fn event(&mut self, value: serde_json::Value) {
        if let Some(log) = &mut self.log {
            // The line goes to the file in one write (the file is not
            // buffered; written piecemeal, a line took dozens of calls).
            let mut line = serde_json::to_vec(&value).expect("test room log write");
            line.push(b'\n');
            log.write_all(&line).expect("test room log write");
            log.flush().expect("test room log flush");
        }
    }
}

pub fn read_limited(path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(1_048_577).read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err("selection exceeds 1 MiB".into());
    }
    Ok(bytes)
}

pub fn read_archive(
    source: &ProbeSource,
    locator: &Locator,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(&locator.index)?;
    let entry = checked
        .inventory
        .entries
        .get(locator.ordinal)
        .filter(|e| e.name_hash == locator.name_hash)
        .ok_or("archive source entry mismatch")?;
    let original = original_payload::read_original(&mut checked.reader, entry)?;
    checked.verify_unchanged()?;
    Ok(original.bytes)
}

/// A file of an index found by its path's name hash (None: not there).
pub fn read_named(
    source: &ProbeSource,
    index: &str,
    path: &str,
) -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
    let hash = data::name_hash::of_path(path);
    let mut checked = source.open_index(index)?;
    let Some(entry) = checked
        .inventory
        .entries
        .iter()
        .find(|e| e.name_hash == hash)
    else {
        return Ok(None);
    };
    let bytes = original_payload::read_original(&mut checked.reader, entry)?.bytes;
    checked.verify_unchanged()?;
    Ok(Some(bytes))
}

pub fn bar_entry<'a>(
    bytes: &'a [u8],
    name: &[u8; 4],
) -> Result<&'a [u8], Box<dyn std::error::Error>> {
    let table = bar::read_bar(bytes)?;
    let matches: Vec<_> = table
        .entries
        .iter()
        .filter(|e| &e.name_bytes == name && e.offset > 0 && e.size > 0)
        .collect();
    let [entry] = matches.as_slice() else {
        return Err(format!("expected one {} entry", String::from_utf8_lossy(name)).into());
    };
    bytes
        .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
        .ok_or_else(|| "BAR entry exceeds archive".into())
}

/// Clip timing and honoured range triggers from one decoded motion.
/// Clip timing relative to FrameStart, plus the key time of FrameStart.
/// Loads the ATKP rows of `id` in sub-table `sub` into the runtime (and the
/// id's base row and hit sound for the clash rules) on first use.
pub fn ensure_attack_rows(rt: &mut EnemyRuntime, id: u16, sub: u8) -> bool {
    if rt.steps.contains_key(&(id, sub)) {
        return true;
    }
    match data::battle_tables::attack_steps_sub(&rt.atkp, id, sub) {
        Ok(rows) => {
            let first = rows[0];
            rt.rows.entry(id).or_insert(first);
            rt.hit_sounds.entry(id).or_insert(first.hit_sound);
            rt.steps.insert((id, sub), rows);
            true
        }
        Err(_) => false,
    }
}

/// The damage routine's view of an ATKP row.
pub fn params_of(a: &data::battle_tables::Attack) -> combat::AttackParams {
    combat::AttackParams {
        power: a.power,
        stat: a.stat,
        element: a.element,
        reaction: a.reaction,
        knockback: a.knockback,
        attack_type: a.kind,
        combo_kind: a.combo_kind,
        flags: a.flags,
    }
}

/// A PTYA record for the attack chooser (the 0x44 bytes as read).
pub fn ptya_record(e: &ptya::PtyaEntry) -> player::ptya::Record {
    let f = |k: usize| f32::from_bits(e.float_bits[k]);
    player::ptya::Record {
        id: e.id,
        kind: e.kind,
        alternate: e.sub,
        combo_offset: e.combo_offset,
        flags: e.flag,
        motion: e.motion_id,
        blend_arg: e.next_motion_id,
        jump: f(0),
        jump_max: f(1),
        jump_min: f(2),
        speed_min: f(3),
        speed_max: f(4),
        near: f(5),
        far: f(6),
        high: f(7),
        low: f(8),
        cos_min: f(9),
        cos_max: f(10),
        blend: f(11),
        reach: f(12),
        ability: e.ability,
        w42: e.score,
    }
}

pub fn clip_for(
    selected: &motion::SelectedMotion,
) -> Result<(Clip, u32), Box<dyn std::error::Error>> {
    let (frame_start, frame_end, fps, frame_return) = selected.motion.frame_window()?;
    // Some limit motions start before their first key (-1) or name a return
    // frame past their end: sampled from 0, the return held to the window.
    let frame_start = frame_start.max(0.);
    let frame_return = frame_return.clamp(frame_start, frame_end.max(frame_start));
    // Final Form's motions run at 120 frames a second.
    if !(1. ..=120.).contains(&fps)
        || !(0. ..frame_end).contains(&frame_start)
        || !(frame_start..=frame_end).contains(&frame_return)
    {
        return Err("motion frame window outside test-room profile".into());
    }
    let scale = 60. / fps;
    let start = (frame_start * scale).round() as u32;
    let end = (frame_end * scale).round() as u32 - start;
    let mut clip = Clip {
        end,
        loop_start: (frame_return * scale).round() as u32 - start,
        ..Clip::default()
    };
    for record in selected.triggers.iter().flat_map(|t| &t.records.ranges) {
        let start = record.start_frame.max(0) as u32;
        let stop = if record.end_frame < 0 {
            end
        } else {
            record.end_frame as u32
        };
        match record.trigger {
            11 => clip.combo_windows.push((start, stop)),
            50 => clip.finisher_windows.push((start, stop)),
            2 => {
                clip.blend_to_idle = Some(clip.blend_to_idle.map_or(start, |b: u32| b.min(start)));
                clip.actionable.push((start, stop));
            }
            0 | 1 => clip.actionable.push((start, stop)),
            // Script windows (16..19), reaction offers (20), the partner's
            // command (25) and the state (26).
            16..=20 | 25 | 26 => {
                let p = record.parameters.first().copied().unwrap_or(0);
                clip.windows.push((start, stop, record.trigger, p));
            }
            3 | 24 | 30 => clip.no_gravity.push((start, stop)),
            // obj+0x194 bit 1 (FUN_14040d810 case 0x2e): no first person.
            46 => clip.no_first_person.push((start, stop)),
            27 => clip.invulnerable.push((start, stop)),
            41 => clip.stick_move.push((start, stop)),
            42 => clip.inertia.push((start, stop)),
            44 => clip.heavy.push((start, stop)),
            31 => clip.fixed.push((start, stop)),
            // obj+0x18c bit 23 (FUN_14040d810 case 0x1d): no stepping off
            // an edge (FUN_1403bab20).
            29 => clip.no_edge.push((start, stop)),
            // 28 turns toward the lock-on target, 22 toward the command
            // target; one enemy here, so they are the same.
            28 | 22 => {
                if let Some(&deg) = record.parameters.first() {
                    clip.turn_to_target.push((start, stop, deg as f32));
                }
            }
            _ => {}
        }
    }
    for record in selected.triggers.iter().flat_map(|t| &t.records.frames) {
        let frame = record.frame.max(0) as u32;
        match record.trigger {
            0 => clip.takeoff = Some(clip.takeoff.map_or(frame, |f: u32| f.min(frame))),
            21 => {
                if let Some(&deg) = record.parameters.first() {
                    clip.face_target.push((frame, deg as f32));
                }
            }
            // A vibration wave (FUN_14040dd70 case 0x1f): its id at +4.
            31 => {
                if let Some(&id) = record.parameters.first() {
                    clip.vibrations.push((frame, id as u8));
                }
            }
            // The command lockout (FUN_14040dd70 case 0x10): ticks at +4.
            16 => {
                if let Some(&ticks) = record.parameters.first() {
                    clip.command_lockout.push((frame, ticks as f32));
                }
            }
            1 => {
                if let Some(&n) = record.parameters.first() {
                    clip.effects.push((frame, n));
                }
            }
            // Ground dust (FUN_140424c60): p0 is the foot id.
            19 => {
                if let Some(&p0) = record.parameters.first() {
                    clip.dust.push((frame, p0));
                }
            }
            // A footstep (FUN_1403b4fc0): p0 picks the step within the
            // floor material's group of sixteen.
            2 => {
                if let Some(&p0) = record.parameters.first() {
                    clip.steps.push((frame, p0));
                }
            }
            // Play SE (FUN_14040dd70 case 8): id = p0 * 1000 + p1; with more
            // than three parameters and p3 set, only when p0 is the bank of
            // the object's own sound record (obj+0xbb0, which FUN_1403da940
            // takes from its archive's resource entry, FUN_14039da60). Sora's
            // archive registers none, so for him the gate never passes; none
            // of his body motion sets (base, the five forms, the KH1 outfit)
            // carries a gated trigger 8 (T634), so the WEAPON_BANK compare
            // here never decides one of his. [U] Other users' own banks are
            // not read here. The gate on obj+0x6c8 bit 0 is taken as passing:
            // the same FUN_1403da940 sets it on every standard object [I: no
            // clear of it was searched].
            8 => {
                if let &[p0, p1, ref rest @ ..] = record.parameters.as_slice()
                    && p0 >= 0
                    && p1 >= 0
                    && (rest.len() < 2 || rest[1] == 0 || p0 == WEAPON_BANK)
                {
                    clip.sounds.push((frame, p0 as u32 * 1000 + p1 as u32));
                }
            }
            // A script event (TR17) and a script mark.
            7 => clip.events.push((
                frame,
                record.parameters.first().copied().unwrap_or(0),
                record.parameters.get(1).copied().unwrap_or(0),
            )),
            9 => clip.marks.push(frame),
            14 => {
                if let Some(&n) = record.parameters.first() {
                    clip.voices.push((frame, n));
                }
            }
            // Item use (FUN_14040dd70 case 6 → FUN_1403f6790).
            6 => clip.item_use = Some(clip.item_use.map_or(frame, |f: u32| f.min(frame))),
            // Spell release (FUN_14040dd70 case 0x11), filtered by the
            // motion id when it has an argument.
            17 => clip
                .release
                .push((frame, record.parameters.first().map(|&m| m as u16))),
            _ => {}
        }
    }
    Ok((clip, start))
}

/// What builds the battle ability record (stats +0x1d0): the SSTM adders,
/// each ability item's bit (+4) and action/growth class (+6 non-zero), and the
/// equipment items' granted abilities.
pub struct AbilitySource {
    pub rates: abilities::Rates,
    pub items: HashMap<u16, (u16, bool)>,
    pub equipment_abilities: HashMap<u16, u16>,
    /// Each equipment item's stat row (FUN_1403e3ef0) by item id.
    pub rows: HashMap<u16, player::equipment_stats::Row>,
    /// The Keyblades, armor and accessories the development room owns.
    pub owned: Vec<u16>,
    pub inventory: ability_inventory::Inventory,
}

impl AbilitySource {
    /// FUN_1403c1d90's ability part: reset (FUN_1404016b0), the weapon's
    /// stat-row ability (FUN_1403c1190), then the equipped slots
    /// (FUN_1404014a0).
    pub fn build(
        &self,
        slots: &[u16],
        equipment: &pause_menu::items::Equipment,
    ) -> abilities::Abilities {
        self.build_with_form(slots, equipment, None)
    }

    /// The same with an active Drive form's record linked (stats+0x254):
    /// Sora's growth abilities give way to the form's slots.
    pub fn build_with_form(
        &self,
        slots: &[u16],
        equipment: &pause_menu::items::Equipment,
        form: Option<&player::forms::FormRecord>,
    ) -> abilities::Abilities {
        let mut a = abilities::Abilities::default();
        // FUN_1403c1d90: member weapons, linked form weapon, armor, accessories,
        // then the slot pass. Each occurrence adds independently, even duplicates.
        for item in std::iter::once(equipment.weapon)
            .chain(std::iter::once(equipment.secondary_weapon))
            .chain(form.map(|r| r.keyblade))
            .chain(equipment.armor.iter().copied())
            .chain(equipment.accessories.iter().copied())
        {
            if let Some(&ability) = self.equipment_abilities.get(&item)
                && let Some(&(bit, _)) = self.items.get(&ability)
            {
                a.add(ability, bit, &self.rates);
            }
        }
        a.equip(
            slots,
            form.map(|r| r.abilities.as_slice()),
            |id| self.items.get(&id).copied(),
            &abilities::GROWTH,
            &self.rates,
        );
        a
    }

    /// What the equipment adds to the status totals (FUN_1403c1d90 through
    /// FUN_1403c1190): the member weapons, the linked form weapon, armor and
    /// accessories, in that order.
    pub fn gear(
        &self,
        equipment: &pause_menu::items::Equipment,
        form_weapon: Option<u16>,
    ) -> player::equipment_stats::Totals {
        gear::totals(&self.rows, equipment, form_weapon)
    }
}

#[cfg(test)]
mod object_sound_tests {
    use super::*;

    #[test]
    fn weapon_bank_ids_play_at_the_weapon_with_its_bank() {
        let target = [1., 2., 3.];
        let staff = SoundWeapon {
            at: [9., 8., 7.],
            bank: Some(512),
        };
        // FUN_1403dadf0: a 500xxx id takes the weapon's thousand and place.
        assert_eq!(
            object_sound(500_009, target, Some(staff)),
            (512_009, staff.at)
        );
        // A Keyblade whose bank is 500 itself keeps the id.
        let blade = SoundWeapon {
            at: staff.at,
            bank: None,
        };
        assert_eq!(
            object_sound(500_000, target, Some(blade)),
            (500_000, staff.at)
        );
        // Any other id, or no weapon: as asked, at the target.
        assert_eq!(
            object_sound(123_004, target, Some(staff)),
            (123_004, target)
        );
        assert_eq!(object_sound(500_009, target, None), (500_009, target));
    }
}

#[cfg(test)]
mod ability_source_tests {
    use super::*;

    #[test]
    fn a_hit_effect_with_no_random_count_is_its_own_number() {
        let mut lcg = 1;
        assert_eq!(hit_pick(&mut lcg, 2, 0), 1);
        assert_eq!(lcg, 1, "no draw without a count");
    }

    #[test]
    fn a_random_count_draws_uniformly_from_the_shared_lcg() {
        // DAT_140783ca0 × 0x10dcd from 1; the pick is state / ceil(2^32 / n).
        let mut lcg = 1;
        let picks: Vec<u8> = (0..6).map(|_| hit_pick(&mut lcg, 1, 3)).collect();
        assert_eq!(picks, [0, 0, 1, 1, 2, 2]);
        assert_eq!(lcg, 4_238_970_681);
    }

    #[test]
    fn the_category_bit_is_the_shifted_high_word() {
        assert_eq!(hit_bits(0), 0x1_0000_0000);
        assert_eq!(hit_bits(1), 0x2_0000_0000);
        // 0x100000000 << 32 leaves nothing above the context bits.
        assert_eq!(hit_bits(32), 0);
        assert_eq!(hit_bits(0) | 4, 0x1_0000_0004);
    }

    #[test]
    fn the_hit_gate_picks_the_context_and_the_zero_spark() {
        use enemy_battle::HitGate;
        let open = HitGate::OPEN;
        assert_eq!(open.context(true), 1);
        assert_eq!(open.context(false), 4);
        let guarded = HitGate {
            invulnerable: true,
            ..HitGate::OPEN
        };
        assert_eq!(guarded.context(true), 4);
        let mut weakness = [100; 7];
        weakness[0] = 0;
        let immune = HitGate {
            weakness,
            ..HitGate::OPEN
        };
        assert!(immune.zero(0) && !immune.zero(1));
        weakness = [100; 7];
        weakness[6] = 0;
        let general = HitGate {
            weakness,
            ..HitGate::OPEN
        };
        assert!(general.zero(3));
    }

    #[test]
    fn the_ninth_hit_effect_fades_the_first_and_so_on_round_the_ring() {
        let mut ring = SparkRing::default();
        let serials: Vec<u64> = (0..8).map(|_| ring.register()).collect();
        assert_eq!(serials, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(ring.fade_legacy.is_empty() && ring.fade_fx.is_empty());
        // The ninth takes slot 0 and fades effect 1, the tenth effect 2.
        assert_eq!(ring.register(), 9);
        assert_eq!(ring.register(), 10);
        assert_eq!(ring.fade_legacy, [1, 2]);
        assert_eq!(ring.fade_fx, [1, 2]);
    }

    #[test]
    fn saved_arena_expands_without_accepting_unbounded_geometry() {
        let arena = ArenaConfig {
            half_size: 1500.,
            wall_height: 400.,
            tile: 150.,
        };
        let expanded = arena.expanded().unwrap();
        assert_eq!(
            (expanded.half_size, expanded.wall_height, expanded.tile),
            (4500., 800., 300.)
        );
        assert_eq!(arena.half_size, 1500.);
        assert!(
            ArenaConfig {
                half_size: f32::NAN,
                ..arena
            }
            .expanded()
            .is_err()
        );
        assert!(
            ArenaConfig {
                half_size: 1_000_000.,
                wall_height: 800.,
                tile: 300.
            }
            .expanded()
            .is_err()
        );
        assert!(
            ArenaConfig {
                half_size: 4500.,
                wall_height: 800.,
                tile: 0.
            }
            .expanded()
            .is_err()
        );
    }

    fn source() -> AbilitySource {
        AbilitySource {
            rates: abilities::Rates::read(&vec![0; 0x17c]).unwrap(),
            items: HashMap::from([
                (abilities::item::COMBO_PLUS, (60, false)),
                (abilities::item::FINISHING_PLUS, (61, false)),
                (0x303, (2, true)),
            ]),
            equipment_abilities: HashMap::from([
                (1001, abilities::item::COMBO_PLUS),
                (1002, abilities::item::FINISHING_PLUS),
            ]),
            rows: HashMap::new(),
            owned: Vec::new(),
            inventory: ability_inventory::Inventory {
                slots: vec![0; 80],
                ap: 0,
                growth: std::array::from_fn(|_| Vec::new()),
            },
        }
    }

    #[test]
    fn changing_equipment_rebuilds_without_the_previous_weapon_ability() {
        let source = source();
        let mut equipment = pause_menu::items::Equipment {
            weapon: 1001,
            ..Default::default()
        };
        let before = source.build(&[], &equipment);
        assert_eq!((before.ground_combo, before.finishers), (4, 1));
        equipment.weapon = 1002;
        let after = source.build(&[], &equipment);
        assert_eq!((after.ground_combo, after.finishers), (3, 2));
        assert!(!after.has(60) && after.has(61));
        equipment.weapon = 0;
        assert_eq!(
            source.build(&[], &equipment),
            abilities::Abilities::default()
        );
    }

    #[test]
    fn weapon_form_armor_accessory_and_slot_modifiers_all_stack() {
        let source = source();
        let equipment = pause_menu::items::Equipment {
            weapon: 1001,
            secondary_weapon: 1001,
            armor: vec![1001],
            accessories: vec![1001],
            ..Default::default()
        };
        let form = player::forms::FormRecord {
            keyblade: 1001,
            ..Default::default()
        };
        let slots = [0x8000 | abilities::item::COMBO_PLUS];
        assert_eq!(
            source
                .build_with_form(&slots, &equipment, Some(&form))
                .ground_combo,
            9
        );
        assert_eq!(source.build(&slots, &equipment).ground_combo, 8);
    }

    #[test]
    fn form_suppresses_normal_action_growth_slots_and_restores_them_on_revert() {
        let source = source();
        let equipment = pause_menu::items::Equipment::default();
        let slots = [0x8303, 0x8000 | abilities::item::COMBO_PLUS];
        let normal = source.build(&slots, &equipment);
        assert_eq!((normal.growth[0], normal.ground_combo), (1, 4));
        let mut form = player::forms::FormRecord::default();
        let driven = source.build_with_form(&slots, &equipment, Some(&form));
        assert_eq!((driven.growth[0], driven.ground_combo), (0, 4));
        form.abilities[0] = 0x8303;
        assert_eq!(
            source
                .build_with_form(&slots, &equipment, Some(&form))
                .growth[0],
            1
        );
        assert_eq!(source.build(&slots, &equipment), normal);
    }
}

pub struct Loaded {
    pub room: LoadedRoom,
    /// 03system `item`: what a save's stock is stored by.
    pub item_rows: Vec<data::item_table::Item>,
    /// Keyblade items' models (the skateboard), and the room's own weapon.
    pub keyblades: crate::keyblade_board::Keyblades,
    pub weapon_model: String,
    pub board_motion: Option<motion::SelectedMotion>,
    pub arena_mesh: Option<visual::room::ArenaMesh>,
    pub params: Params,
    /// SSTM battle parameters (blow, hit-back, fall max).
    pub sstm: actor_physics::Sstm,
    /// The 00battle ATKP table and the room Keyblade's attack spheres, for
    /// the swings' environment test (wall_hit.rs).
    pub atkp: Vec<u8>,
    pub wall_blade: character_kit::Blade,
    /// The vibration waves of the battle archive's `vbrt` block.
    pub vibration: Option<player::vibration::Library>,
    pub abilities: AbilitySource,
    pub magic: Option<magic_room::MagicSource>,
    /// The second command deck's tables and labels.
    pub second_deck: Option<second_deck::SecondDeck>,
    pub summons: Option<summon::Source>,
    /// The party limits' files.
    pub party_limits: party_limit::LimitSource,
    pub items: Option<item_room::ItemSource>,
    /// Base Sora's kit, and what builds the Drive forms' kits.
    pub kit: character_kit::Kit,
    pub forms: Option<drive_room::FormSources>,
    /// 03system `cmd` with the names of the commands offered in battle.
    pub reaction_commands: Option<reaction_command::Commands>,
    /// Sora's objentry weight (+0x50).
    pub sora_weight: f32,
    pub enemy_character: u16,
    /// The room enemy's objentry weight (+0x50, FUN_1403b5e00).
    pub enemy_weight: f32,
    pub fmab: player::growth::Fmab,
    pub voices: Option<drive_room::Voices>,
    /// The world's 12soundinfo rows (Sora's footstep bank by room).
    pub step_info: Option<(u8, visual::footsteps::WorldInfo)>,
    /// Donald and Goofy's models and motions (empty when not installed).
    pub party: Vec<std::sync::Arc<party_room::PartyKind>>,
    /// Each member's camp model (MENU_FRIEND_n), in `party` order.
    pub menu_friends: Vec<Option<menu_friend::MenuFriend>>,
    pub party_reload: Option<party_room::ReloadSource>,
    pub spawn: Vec3,
    /// Sora's facing at the spawn (scene yaw).
    pub yaw: f32,
    pub world: RoomWorld,
    /// The field area, when the room is a game area.
    pub area: Option<(AreaSource, LoadedArea)>,
    /// Message window art, font and labels for townspeople talk.
    pub area_talk: Option<AreaTalk>,
    pub stay: bool,
    /// The config's arrival mode (AreaConfig::arrival).
    pub arrival: u8,
    pub summary: serde_json::Value,
    pub hud: Option<HudSource>,
    pub enemy: Option<EnemySource>,
    pub banks: Banks,
    pub effects: Option<EffectSources>,
    pub npc: Option<NpcSource>,
    pub camp: Option<CampSource>,
    pub journal: Option<JournalSource>,
    /// The game-over sequence's files (absent when the install lacks any).
    pub game_over: Option<game_over::Source>,
    /// The menus' configured files, for a text language change.
    pub language: Option<settings_room::LanguageSources>,
    /// Field and battle music SCD bytes.
    pub music: Option<[Vec<u8>; 2]>,
}

/// The journal's art, tables and messages.
pub struct JournalSource {
    pub book: Menu2ld,
    pub curtain: Menu2ld,
    pub world_icons: Vec<menu_screen::Texture>,
    pub tops: Vec<(String, Vec<menu_screen::Texture>)>,
    pub worlds: Vec<data::journal_table::World>,
    pub stories: Vec<data::journal_table::Story>,
    pub texts: HashMap<u16, Vec<u8>>,
    pub flags: Vec<u16>,
    pub reports: Vec<data::journal_table::Report>,
    pub limits: Vec<data::journal_table::Limit>,
    pub quests: Vec<data::journal_table::Quest>,
    pub minigames: Vec<data::journal_table::Minigame>,
    pub moogle_names: Vec<Vec<u8>>,
    pub puzzles: Vec<data::journal_table::Puzzle>,
    pub pieces: Vec<data::journal_table::Piece>,
    pub ipic: Option<data::sprite_sequence::Sequence>,
    pub treasures: Vec<data::journal_table::Treasure>,
    pub item_names: HashMap<u16, journal::TreasureItem>,
    pub opened_bits: Vec<u16>,
    pub owned_items: Vec<u16>,
    pub chars: Vec<data::journal_table::Char>,
    /// Each `char` row's object key (objentry +0x4c), and each key's reaction
    /// commands (`rcct`): name and use counter.
    pub char_keys: Vec<u16>,
    pub key_commands: HashMap<u16, Vec<(Vec<u8>, u16)>>,
    /// objentry, for the model pages' objects.
    pub objects: std::sync::Arc<Vec<objentry::ObjectEntry>>,
    pub diag: Vec<data::journal_table::Diag>,
    pub albums: Vec<data::journal_table::Album>,
}

pub fn load_journal(
    source: &ProbeSource,
    j: &JournalConfig,
    sys: &Locator,
    system: &[u8],
) -> Result<JournalSource, Box<dyn std::error::Error>> {
    use data::journal_table;
    use visual::pause_menu::journal;
    let two_ld = |l: &Locator| menu_screen::load(source, &l.index, l.ordinal, l.name_hash);
    let images = |l: &Locator| menu_screen::load_images(source, &l.index, l.ordinal, l.name_hash);
    let book = two_ld(&j.book)?;
    let curtain = two_ld(&j.curtain)?;
    let world_icons = images(&j.worlds)?;
    let mut tops = Vec::new();
    for (code, l) in &j.tops {
        tops.push((code.clone(), images(l)?));
    }
    let tables = read_archive(source, &j.tables)?;
    let worlds = journal_table::read_worlds(bar_entry(&tables, b"worl")?)?;
    let stories = journal_table::read_stories(bar_entry(&tables, b"stor")?)?;
    let chars = journal_table::read_chars(bar_entry(&tables, b"char")?)?;
    let diag = journal_table::read_diag(bar_entry(&tables, b"diag")?)?;
    let albums = journal_table::read_albums(bar_entry(&tables, b"albu")?)?;
    let reports = journal_table::read_reports(bar_entry(&tables, b"anse")?)?;
    let limits = journal_table::read_limits(bar_entry(&tables, b"limi")?)?;
    let quests = journal_table::read_quests(bar_entry(&tables, b"ques")?)?;
    let minigames = journal_table::read_minigames(bar_entry(&tables, b"mini")?)?;
    let puzzles = journal_table::read_puzzles(bar_entry(&tables, b"puzz")?)?;
    // The piece table lies by name in the first archive (FUN_1403e7310).
    let pieces = journal_table::read_pieces(&menu_screen::load_file(
        source,
        "Image/dt/kh2_first.hed",
        "15jigsaw.bin",
    )?)?;
    let mut ids: Vec<u32> = journal::MESSAGES.iter().map(|&i| i as u32).collect();
    ids.extend(journal::PAGE_MESSAGES.map(u32::from));
    ids.extend(journal::PUZZLE_MESSAGES.map(u32::from));
    ids.extend(puzzles.iter().map(|p| p.name as u32));
    for c in &chars {
        ids.extend([c.name, c.description, c.origin].map(u32::from));
    }
    for a in &albums {
        ids.extend([a.title, a.caption].map(u32::from));
    }
    for r in &reports {
        ids.extend([r.title, r.text].map(u32::from));
    }
    for l in &limits {
        ids.extend([l.name, l.description].map(u32::from));
    }
    for q in &quests {
        ids.extend([q.heading, q.text].map(u32::from));
    }
    for m in &minigames {
        ids.extend([m.name, m.label].map(u32::from));
    }
    for w in &worlds {
        ids.extend([w.names[0], w.alt_names[0], w.names[1], w.alt_names[1]].map(u32::from));
    }
    for s in &stories {
        ids.extend([s.summary, s.objective, s.entry].map(u32::from));
    }
    ids.retain(|&i| i != 0);
    ids.sort_unstable();
    ids.dedup();
    let found = hud::load_messages_optional(
        source,
        &j.messages.index,
        j.messages.ordinal,
        j.messages.name_hash,
        &ids,
    )?;
    // The chests' items: names from the system table.
    let treasures = journal_table::read_treasures(bar_entry(system, b"trsr")?)?;
    let items = data::item_table::read(bar_entry(system, b"item")?)?;
    let wanted: Vec<u16> = {
        let mut v: Vec<u16> = treasures.iter().map(|t| t.item).collect();
        v.extend(puzzles.iter().map(|p| p.reward));
        v.sort_unstable();
        v.dedup();
        v
    };
    let rows: Vec<&data::item_table::Item> = wanted
        .iter()
        .filter_map(|id| items.iter().find(|r| r.id == *id))
        .collect();
    let name_ids: Vec<u32> = rows.iter().map(|r| r.name as u32).collect();
    let names =
        hud::load_messages_optional(source, &sys.index, sys.ordinal, sys.name_hash, &name_ids)?;
    let description_ids: Vec<u32> = rows.iter().map(|r| r.description as u32).collect();
    let descriptions = hud::load_messages_optional(
        source,
        &sys.index,
        sys.ordinal,
        sys.name_hash,
        &description_ids,
    )?;
    let item_names: HashMap<u16, journal::TreasureItem> = rows
        .iter()
        .zip(names.into_iter().zip(descriptions))
        .map(|(r, (n, d))| {
            (
                r.id,
                journal::TreasureItem {
                    name: n.unwrap_or_default(),
                    icon: r.icon,
                    map: r.kind == 22,
                    description: d.unwrap_or_default(),
                    picture: r.picture,
                },
            )
        })
        .collect();
    // The Character Files' counters: each row's object key, each key's
    // reaction commands (FUN_1403dfeb0, FUN_1403e6ff0, FUN_1403b68b0).
    let objects = data::path_lookup::Library::open(source)
        .ok()
        .and_then(|mut l| l.read("00objentry.bin").ok())
        .and_then(|b| objentry::read(&b).ok())
        .unwrap_or_default();
    let char_keys: Vec<u16> = chars
        .iter()
        .map(|c| {
            objects
                .iter()
                .find(|o| o.object_id == u32::from(c.object))
                .map_or(0, |o| o.character)
        })
        .collect();
    let commands = data::command_table::read(bar_entry(system, b"cmd\0")?)?;
    let mut key_commands: HashMap<u16, Vec<(Vec<u8>, u16)>> = HashMap::new();
    for (key, slots) in journal_table::read_rcct(bar_entry(system, b"rcct")?)? {
        let rows: Vec<&data::command_table::Command> = slots
            .iter()
            .filter(|&&id| id != 0)
            .filter_map(|&id| commands.iter().find(|c| c.id == id))
            .collect();
        let name_ids: Vec<u32> = rows.iter().map(|r| r.name & 0x7fff).collect();
        let names =
            hud::load_messages_optional(source, &sys.index, sys.ordinal, sys.name_hash, &name_ids)?;
        key_commands.insert(
            key,
            rows.iter()
                .zip(names)
                .map(|(r, n)| (n.unwrap_or_default(), r.reaction.counter))
                .collect(),
        );
    }
    let mut texts: HashMap<u16, Vec<u8>> = ids
        .iter()
        .zip(found)
        .filter_map(|(&id, m)| m.map(|m| (id as u16, m)))
        .collect();
    // The pieces' names are system messages under their biased ids.
    let piece_names: Vec<u32> = pieces.iter().map(|p| p.name as u32).collect();
    for (p, m) in pieces.iter().zip(hud::load_messages_optional(
        source,
        &sys.index,
        sys.ordinal,
        sys.name_hash,
        &piece_names,
    )?) {
        if let Some(m) = m {
            texts.insert(p.name, m);
        }
    }
    // 0x8adc is the system message 0xadc.
    let fake = hud::load_messages(
        source,
        &sys.index,
        sys.ordinal,
        sys.name_hash,
        &[journal::NO_STORY as u32],
    )?;
    texts.insert(
        journal::NO_STORY,
        fake.into_iter().next().unwrap_or_default(),
    );
    let moogle_names = hud::load_messages_optional(
        source,
        &sys.index,
        sys.ordinal,
        sys.name_hash,
        &journal::MOOGLE_NAMES,
    )?
    .into_iter()
    .map(Option::unwrap_or_default)
    .collect();
    Ok(JournalSource {
        book,
        curtain,
        world_icons,
        tops,
        worlds,
        stories,
        texts,
        flags: j.flags.clone(),
        reports,
        limits,
        quests,
        minigames,
        moogle_names,
        puzzles,
        pieces,
        ipic: bar_entry(system, b"ipic")
            .ok()
            .and_then(|b| data::sprite_sequence::read(b).ok()),
        treasures,
        char_keys,
        key_commands,
        objects: std::sync::Arc::new(objects),
        item_names,
        opened_bits: j.opened_bits.clone(),
        owned_items: j.owned_items.clone(),
        chars,
        diag,
        albums,
    })
}

/// Camp (pause) menu sources: camp.2ld, the entries' labels and help
/// lines (sys.bar), and the system font.
pub struct CampSource {
    pub menu: Menu2ld,
    /// msg/<lang>/sys.bar (the file menu's texts).
    pub sys: Locator,
    pub entries: Vec<pause_menu::Entry>,
    pub font: SystemFont,
    /// "LV", "HP", "MP" and Sora's name (0xb9fc..0xb9fe, 0x851f).
    pub labels: [Vec<u8>; 3],
    pub name: Vec<u8>,
    /// Sora's Status help line and the 0x18 banner.
    pub help: Vec<u8>,
    pub banner: Vec<u8>,
    /// Status stats: bit, label, help, style.
    pub stats: Vec<(usize, Vec<u8>, Vec<u8>, usize)>,
    pub config: Vec<pause_menu::ConfigRow>,
    pub numbers: SoraNumbers,
    /// The item table with its texts and the Items screens' messages.
    pub items: pause_menu::items::ItemsData,
    /// The Abilities screens' messages and the Kingdom Key's ability.
    pub abilities: pause_menu::abilities::AbilityTexts,
    pub weapon_ability: u16,
    pub party_help: [Vec<u8>; 3],
    /// 0x846d, 0x846e, 0x846f; 0xcc69; the lock messages by character.
    pub party_notice: [Vec<u8>; 3],
    pub party_notice_note: Vec<u8>,
    pub party_lock_notes: Vec<(u8, Vec<u8>)>,
    /// The Status rows of the forms and Summons.
    pub status_texts: status_forms::Texts,
    pub customize: pause_menu::customize::CustomizeTexts,
    pub equip_texts: pause_menu::equip::EquipTexts,
    pub equip_stats: Vec<pause_menu::equip::ItemStats>,
    pub shop: Option<shop_room::ShopSource>,
    /// Donald and Goofy: names, Status help and level-1 rows.
    pub party: Vec<PartyCampSource>,
    /// The font image's icon plane (0x09 icons).
    pub icons: SystemFont,
    /// 03system.bin `ipic`: the item pictures' sequence.
    pub picture_sequence: Option<data::sprite_sequence::Sequence>,
    /// The tutorial notices' headings, "PAGE " and callouts.
    pub notice_headings: [Vec<u8>; 4],
    pub notice_page: Vec<u8>,
    pub notice_callouts: Vec<(String, Vec<pause_menu::notice::Callout>)>,
}

/// A party member's camp texts and level row: character id, name (table
/// 0x1405c8f60: 0x8520 Donald, 0x8521 Goofy), the Status help 0xc5ae with
/// the name, and the level-1 `lvup` row (party-camp spec §2.4).
pub struct PartyCampSource {
    pub character: u8,
    pub name: Vec<u8>,
    pub help: Vec<u8>,
    pub level: data::battle_tables::PlayerLevel,
}

/// A party member as the camp opens: character id, HP, MP and its
/// character record.
#[derive(Clone)]
pub struct CampMember {
    pub character: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub save: player::party_members::Save,
}

/// The Status rows a party member shows (FUN_140352350 for bits 7..9:
/// mask 0x1fc3f).
pub const PARTY_STATS: u32 = 0x1fc3f;

/// Items screen messages (camp-05 §9).
pub const ITEM_MESSAGES: [u32; 19] = [
    0x8455, 0x845a, 0x8456, 0x8457, 0x8448, 0xb943, 0xb944, 0xbb86, 0xbb87, 0xb90c, 0xb90f, 0xb90d,
    0xb90e, 0xb910, 0xb94f, 0xbb90, 0x9fcf, 0x9fd0, 0x9fd1,
];

/// The room's stock and Sora's equipment [test-room values: a new save's
/// inventory is not decoded]: 3 Potions, a Hi-Potion, 2 Ethers; the
/// Kingdom Key with one empty armor, accessory and two item slots.
pub const ROOM_STOCK: [(u16, u8); 9] = [
    (1, 3),
    (2, 1),
    (3, 2),
    // The element items (type 0x12): Fire, Blizzard, Thunder, Cure, Magnet
    // and Reflect at their top level [test-room values: a new save has
    // none].
    (0x15, 3),
    (0x16, 3),
    (0x17, 3),
    (0x18, 3),
    (0x57, 3),
    (0x58, 3),
];

/// Armor and accessory slots of the development room [test-room values: the
/// slots a new save gains are not decoded; four of each lets armor and
/// accessories stack].
pub const ROOM_GEAR_SLOTS: usize = 4;

pub fn room_equipment() -> pause_menu::items::Equipment {
    pause_menu::items::Equipment {
        weapon: KINGDOM_KEY,
        armor: vec![0; ROOM_GEAR_SLOTS],
        accessories: vec![0; ROOM_GEAR_SLOTS],
        items: ROOM_ITEM_SLOTS.to_vec(),
        originals: ROOM_ITEM_SLOTS.to_vec(),
        ..Default::default()
    }
}

/// The element items by magic type (Fire, Blizzard, Thunder, Cure,
/// Magnet, Reflect).
pub const ELEMENT_ITEMS: [u16; 6] = [0x15, 0x16, 0x17, 0x18, 0x57, 0x58];
/// Shortcut slots of a fresh room [test-room values]: Fire, Blizzard,
/// Thunder and Cure by their level-1 command ids; Customize changes them.
pub const ROOM_SHORTCUTS: [u16; 4] = [0x31, 0x33, 0x32, 0x34];

/// Equip messages (camp-09 §10): sections, None, no items, unequip help,
/// the two boxes, the info labels.
pub const EQUIP_MESSAGES: [u32; 22] = [
    0x845b, 0x845d, 0x8463, 0x8465, 0x8467, 0x8449, 0x844a, 0xcb8d, 0xcb8e, 0x8469, 0x846a, 0xc22e,
    0xc648, 0xc649, 0xc64a, 0xc64b, 0xc651, 0xc652, 0xc653, 0xc654, 0xc64c, 0,
];

/// Customize messages (camp-07 §1.3 / §7): help, category labels,
/// shortcut headings, remove help, MP Charge and Auto-Reload choices and
/// help, the Auto-Reload warning, the battle styles and their help, the
/// ability and item frequencies and their help.
pub const CUSTOMIZE_MESSAGES: [u32; 43] = [
    0xbb89, 0xbb8a, 0x847d, 0x8481, 0x8482, 0x8483, 0x8484, 0x847d, 0x847e, 0x847f, 0x8480, 0x9df7,
    0x9df9, 0x9df8, 0x9dfb, 0x9dfa, 0x9dfd, 0x9dfc, 0x9dff, 0x9dfe, 0x846a, 0x8486, 0x8487, 0x8488,
    0x8489, 0x848a, 0x848b, 0x9e55, 0x9e56, 0x9e57, 0x9e58, 0x9e59, 0x9e5a, 0x9e4e, 0x9e4f, 0x9e50,
    0x9e5b, 0x9e5c, 0x9e5d, 0x9e51, 0x9e52, 0x9e5e, 0x9e5f,
];

/// Abilities screen messages (camp-06 §7).
pub const ABILITY_MESSAGES: [u32; 15] = [
    0xbb8b, 0xbb8c, 0xb2ee, 0xb2ef, 0xb2f0, 0xb2ed, 0xb372, 0xb629, 0xb627, 0xb62a, 0xb628, 0xb373,
    0xb619, 0xb61a, 0x8454,
];

/// [test-room value] AP added to Sora's level-1 AP so the room's abilities
/// fit (the Critical start record's 50 plus Aerial Recovery's 2).
pub const ROOM_EXTRA_AP: i32 = 50;
/// The Kingdom Key (its stat record gives the weapon ability).
pub const KINGDOM_KEY: u16 = 0x29;

pub fn load_camp_abilities(
    system: &[u8],
    msg: impl Fn(&[u32]) -> Result<Vec<Option<Vec<u8>>>, Box<dyn std::error::Error>>,
) -> Result<(pause_menu::abilities::AbilityTexts, u16), Box<dyn std::error::Error>> {
    let item = bar_entry(system, b"item")?;
    let table = data::item_table::read(item)?;
    let stats = data::item_table::read_stats(item)?;
    // FUN_1403e3ef0: weapons (types 2..13) use the stat entry at +6.
    let weapon_ability = table
        .iter()
        .find(|r| r.id == KINGDOM_KEY)
        .and_then(|r| stats.iter().find(|s| s.id == r.weapon_stats))
        .map_or(0, |s| s.ability);
    let mut t = msg(&ABILITY_MESSAGES)?
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect::<Vec<_>>()
        .into_iter();
    let mut take = || t.next().unwrap_or_default();
    let texts = pause_menu::abilities::AbilityTexts {
        help: [take(), take()],
        categories: [take(), take(), take(), take()],
        empty: take(),
        choices: [take(), take()],
        choice_help: [take(), take()],
        items_banner: take(),
        abilities_banner: take(),
        switch: take(),
        triangle: take(),
    };
    Ok((texts, weapon_ability))
}

/// 03system `item` with names and descriptions, and the screens' texts.
pub fn load_camp_items(
    system: &[u8],
    msg: impl Fn(&[u32]) -> Result<Vec<Option<Vec<u8>>>, Box<dyn std::error::Error>>,
) -> Result<pause_menu::items::ItemsData, Box<dyn std::error::Error>> {
    use pause_menu::items::{ItemInfo, ItemTexts, ItemsData};
    let table = data::item_table::read(bar_entry(system, b"item")?)?;
    // Consumables' commands (FUN_1403c41c0: type 0 → record +0x10) and the
    // commands' names (03system `cmd` +8).
    let commands = data::command_table::read(bar_entry(system, b"cmd\0")?)?;
    let command_name = |r: &data::item_table::Item| -> u32 {
        if r.kind != 0 {
            return 0;
        }
        commands
            .iter()
            .find(|c| c.id == r.command)
            .map_or(0, |c| c.name)
    };
    let ids: Vec<u32> = table
        .iter()
        .flat_map(|r| [r.name as u32, r.description as u32, command_name(r)])
        .collect();
    let texts = msg(&ids)?;
    let table = table
        .iter()
        .zip(texts.chunks(3))
        .map(|(r, t)| ItemInfo {
            command: if r.kind == 0 { r.command } else { 0 },
            command_name: t[2].clone().unwrap_or_default(),
            id: r.id,
            kind: r.kind,
            amount: r.amount,
            sell: r.sell,
            icon: r.icon,
            param: r.weapon_stats,
            picture: r.picture,
            name: t[0].clone().unwrap_or_default(),
            description: t[1].clone().unwrap_or_default(),
        })
        .collect();
    let fixed: Vec<u32> = ITEM_MESSAGES.to_vec();
    let mut f = msg(&fixed)?
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect::<Vec<_>>()
        .into_iter();
    let mut take = || f.next().unwrap_or_default();
    // Category glyph messages (0x1405ba790): 0xb9c7 + t for t ≤ 0x11,
    // 0xbe2b for type 0x14.
    let category_ids: Vec<u32> = (0..=0x14u32)
        .map(|t| match t {
            0..=0x11 => 0xb9c7 + t,
            0x14 => 0xbe2b,
            _ => 0,
        })
        .collect();
    let categories = msg(&category_ids)?
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect();
    let texts = ItemTexts {
        stock: take(),
        empty: take(),
        use_: take(),
        throw: take(),
        blank: take(),
        use_on: take(),
        all: take(),
        help: [take(), take()],
        tabs: [take(), take(), take(), take(), take()],
        throw_query: take(),
        no_effect: take(),
        ok: take(),
        yes: take(),
        no: take(),
        categories,
    };
    Ok(ItemsData {
        table,
        texts,
        ..ItemsData::default()
    })
}

/// Sora's Status numbers the room does not track elsewhere.
#[derive(Clone, Copy)]
pub struct SoraNumbers {
    pub level: u8,
    pub next_exp: u32,
    pub ap: i32,
    pub strength: i32,
    pub magic: i32,
    pub defense: i32,
}

/// Status stats Sora shows with nothing obtained (camp-04 §2.4): bit,
/// label id, help id, style.
pub const CAMP_STATS: [(usize, u32, u32, usize); 14] = [
    (0, 0xc559, 0xc56e, 0),
    (1, 0xc55a, 0xc56f, 0),
    (2, 0xc55b, 0xc570, 0),
    (3, 0xc55c, 0xc571, 1),
    (4, 0xc55d, 0xc572, 1),
    (5, 0xc55e, 0xc573, 1),
    (7, 0xc567, 0xc57c, 4),
    (10, 0xc560, 0xc575, 2),
    (11, 0xc561, 0xc576, 2),
    (12, 0xc562, 0xc577, 2),
    (13, 0xc563, 0xc578, 3),
    (14, 0xc564, 0xc579, 3),
    (15, 0xc565, 0xc57a, 3),
    (16, 0xc566, 0xc57b, 3),
];

/// Config rows (table 0x1405bc340): label, choice labels, help per choice.
pub const CAMP_CONFIG: [(u32, &[u32], &[u32]); 8] = [
    (0xb717, &[0xb71e, 0xb71f], &[0xb720, 0xb721]),
    (0xc2f5, &[0xc2f8, 0xc2f9], &[0xc2fa, 0xc2fb]),
    (0xc2f6, &[0xc2fc, 0xc2fd], &[0xc2fe, 0xc2ff]),
    (0xc2f7, &[0xc302, 0xc300, 0xc301], &[0xc305, 0xc303, 0xc304]),
    (0xb719, &[0xb726, 0xb727], &[0xb728, 0xb729]),
    (0xb71a, &[0xb72a, 0xb752], &[0xb72c, 0xb72d]),
    (0xb71c, &[0xb734, 0xb735], &[0xb736, 0xb737]),
    (
        0xb71d,
        &[0xb738, 0xb739, 0xb73a, 0xce30],
        &[0xb73b, 0xb73c, 0xb73d, 0xce31],
    ),
];

/// Camp entries (table 0x1405badb0): id, label and help ids. The test
/// room offers Items, Abilities, Customize, Party, Status, Jiminy's
/// Journal and Config [test-room choice: the menu flags come from a save].
pub const CAMP_ENTRIES: [(u8, u32, u32); 7] = [
    (0, 0x844b, 0xb70d),
    (1, 0x844d, 0xb70f),
    (2, 0x8451, 0xb713),
    (3, 0x844e, 0xb710),
    (4, 0x844f, 0xb711),
    (5, 0x8450, 0xb712),
    (7, 0xb617, 0xb715),
];

/// One enemy clip: skinned positions, HIT-bone matrices and root
/// translation per tick, plus its loop start.
pub struct EnemyClip {
    pub frames: Vec<Vec<Vec3>>,
    pub bones: Vec<HashMap<usize, Mat4>>,
    pub root: Vec<Vec3>,
    pub loop_start: u32,
    /// Attack windows (range trigger 10): start, end, ATKP id, group.
    pub windows: Vec<(u32, u32, u16, u8)>,
    /// Frame trigger 8 sounds: (tick, sound id).
    pub sounds: Vec<(u32, u32)>,
}

pub struct EnemyClips(pub HashMap<usize, EnemyClip>);
impl shadow::Clips for EnemyClips {
    fn length(&self, slot: usize) -> u32 {
        self.0.get(&slot).map_or(1, |c| c.frames.len() as u32)
    }
    fn loop_start(&self, slot: usize) -> u32 {
        self.0.get(&slot).map_or(0, |c| c.loop_start)
    }
    fn root(&self, slot: usize, tick: u32) -> [f32; 3] {
        self.0
            .get(&slot)
            .and_then(|c| c.root.get(tick as usize))
            .map_or([0.; 3], |r| r.to_array())
    }
}

pub struct RoomFloor<'a>(&'a RoomWorld);
impl shadow::Env for RoomFloor<'_> {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        self.0.floor(x, z, top)
    }
}

/// Live enemy state for the session.
pub struct EnemyRuntime {
    pub sora_target_radius: f32,
    pub enabled: bool,
    pub battle_level: u16,
    pub clips: EnemyClips,
    pub body: Vec<(usize, Vec3, f32, bool)>,
    pub targets: Vec<(usize, Vec3, f32, f32)>,
    /// Each hand's Keyblade attack spheres by collision group: offset,
    /// radius.
    pub blade: [character_kit::Blade; 2],
    /// Every ATKP step row by (id, sub-table); FUN_1403eb230 picks one per
    /// hit count. Spell rows are added when a spell first hits.
    pub steps: HashMap<(u16, u8), Vec<data::battle_tables::Attack>>,
    /// The ATKP table, for spell rows by sub-table.
    pub atkp: Vec<u8>,
    pub enemy: Shadow,
    pub rng: ScriptRandom,
    pub claws: HashMap<u8, Vec<(usize, Vec3, f32)>>,
    pub shadow_attacker: combat::AttackerStats,
    pub sora_body: Vec<(usize, Vec3, f32, bool)>,
    /// Summed TARGET radii for aerial hops (FUN_1403d7520).
    pub target_reach: f32,
    /// Attack ids and combo groups of live attack instances.
    pub ids: combat::AttackIds,
    pub instance_ids: HashMap<u64, (u8, i32)>,
    pub instance_seen: HashMap<u64, u64>,
    pub next_group: i32,
    pub difficulty: combat::Difficulty,
    pub claw_previous: HashMap<(u64, usize), Vec3>,
    /// The kill's EXP inputs, przt record and Sora's LVUP rows.
    pub exp_rule: (u16, u16),
    pub prize: data::battle_tables::Prize,
    pub sora_levels: Vec<data::battle_tables::PlayerLevel>,
    /// Sora's EXP, munny, the prizes in the world, and whether the enemy
    /// was dead last tick (his level is `Game::sora.vitals`).
    pub exp_total: u32,
    pub munny: u32,
    pub orbs: Vec<player::enemy_prizes::Orb>,
    /// Treasure boxes of dropped items waiting on the ground.
    pub drops: Vec<player::enemy_prizes::ItemDrop>,
    pub next_drop: u32,
    pub was_dead: bool,
    /// Ability items learned by level-ups, waiting for the camp.
    pub learned: Vec<u16>,
    /// Status numbers changed (level-up): the camp refreshes them.
    pub numbers_dirty: bool,
    /// Level-up and bonus panels waiting for the HUD, whether the level-up
    /// effect is due, and the bonus levels taken.
    pub panels: Vec<level_growth::Panel>,
    pub level_effect: bool,
    /// Ticks left of the heal effect on Sora (FUN_1403d7bd0: +0xd40).
    pub heal_ticks: f32,
    pub bonus_taken: Vec<u8>,
    /// Kills that open an EXP popup: (scene point, EXP, EXP Sora still
    /// needs), and the munny of each prize picked up, for the HUD.
    pub exp_popups: Vec<(Vec3, u32, u32)>,
    pub munny_pickups: Vec<u32>,
    /// Last frame's attack sphere centres by (window instance, sphere).
    pub previous: HashMap<(u64, usize), Vec3>,
    pub indices: Vec<Vec<u32>>,
    /// ATKP HitSound by id (Keyblade, then claws).
    pub hit_sounds: HashMap<u16, i32>,
    /// ATKP hit effect and its random count by id (Keyblade).
    pub hit_effects: HashMap<u16, (u8, u8)>,
    /// Full ATKP rows (Keyblade, guard and claws) for the clash rules.
    pub rows: HashMap<u16, data::battle_tables::Attack>,
    /// Motion serial and tick already scanned for sound triggers.
    pub sound_tick: Option<(u32, u32)>,
    /// The claw spheres of this tick, for the party members' hit tests
    /// (party_room): the Shadow's attack windows swept from last tick.
    pub claws_now: Vec<party_room::ClawSample>,
    /// The last player-side attacker of the Shadow (obj+0xd40,
    /// FUN_140411300): the revenge target.
    pub last_attacker: party_room::Attacker,
    /// Hits that landed on it (Sora's, the members', a limit scene's): a
    /// party limit's combo counter counts them.
    pub hits_landed: u32,
    /// Body shapes and objentry weight (+0x50): Sora and it push each
    /// other apart (FUN_14040ad70).
    pub obj_shapes: Vec<object_collision::Entry>,
    pub weight: f32,
}

/// A placeholder for a spell's hit volume: the spell effects (the `.mag`
/// PAX containers) are not drawn yet, so each live ATTACK_MAGIC volume shows
/// as a translucent shape tinted by its element.
#[derive(Component)]
pub struct SpellVolume(pub usize);

/// Tints by ATKP id: fire, blizzard, thunder, cure, magnet, reflect.
pub fn spell_tint(atkp: u16) -> [f32; 4] {
    match atkp {
        502 => [1., 0.45, 0.1, 0.35],
        248 => [0.5, 0.85, 1., 0.45],
        249..=251 => [1., 0.95, 0.3, 0.35],
        708 | 709 => [0.3, 1., 0.5, 0.35],
        658 | 976 | 1440 => [0.7, 0.4, 1., 0.3],
        573 | 1247 => [0.9, 0.9, 1., 0.3],
        574..=578 | 667..=669 => [0.9, 0.5, 1., 0.4],
        _ => [1., 1., 1., 0.3],
    }
}

#[derive(Component)]
pub struct EnemyRoot;
#[derive(Component)]
pub struct EnemyPart(pub usize);

pub struct EnemySource {
    pub sora_target_radius: f32,
    pub battle_level: u16,
    pub model: model_inspection::InspectionModel,
    pub clips: EnemyClips,
    /// HIT spheres: bone, offset, radius, high-flinch argument.
    pub body: Vec<(usize, Vec3, f32, bool)>,
    /// TARGET shapes (type 3, enabled): bone, offset, radius, height.
    pub targets: Vec<(usize, Vec3, f32, f32)>,
    /// Keyblade attack spheres by collision group: offset, radius.
    pub blade: HashMap<u8, Vec<(Vec3, f32)>>,
    pub steps: HashMap<(u16, u8), Vec<data::battle_tables::Attack>>,
    pub atkp: Vec<u8>,
    pub difficulty: combat::Difficulty,
    pub sora: combat::AttackerStats,
    pub stats: combat::TargetStats,
    pub offset: Vec3,
    pub claws: HashMap<u8, Vec<(usize, Vec3, f32)>>,
    pub shadow_attacker: combat::AttackerStats,
    pub sora_target: combat::TargetStats,
    pub sora_body: Vec<(usize, Vec3, f32, bool)>,
    /// Summed TARGET radii for aerial hops (FUN_1403d7520).
    pub target_reach: f32,
    pub hit_sounds: HashMap<u16, i32>,
    pub hit_effects: HashMap<u16, (u8, u8)>,
    pub rows: HashMap<u16, data::battle_tables::Attack>,
    /// The kill's EXP (enmp +0x56 x the level row's EXP) and the przt
    /// record its death scatters.
    pub exp: (u16, u16),
    pub prize: data::battle_tables::Prize,
    /// Sora's LVUP rows, levels 1..=99.
    pub sora_levels: Vec<data::battle_tables::PlayerLevel>,
    /// Body shapes (kind 1, groups on by default; FUN_14040ad70).
    pub obj_shapes: Vec<object_collision::Entry>,
}

/// Walkable collision levels (8-unit height bins) by XZ area, largest first,
/// each with the centroid of its largest triangle.
pub fn floor_levels(triangles: &[CollisionTriangle]) -> Vec<(f32, [f32; 3])> {
    let mut bins: HashMap<i32, (f32, f32, [f32; 3])> = HashMap::new();
    for [a, b, c] in triangles
        .iter()
        .filter(|t| t.surface_flags & PARTY_STAND != 0)
        .map(|t| &t.corners)
    {
        let normal = (*b - *a).cross(*c - *a);
        if normal.length() <= 1e-6 || normal.normalize().y.abs() < FLOOR_MIN_NORMAL_Y {
            continue;
        }
        let area = 0.5 * normal.y.abs();
        let centroid = (*a + *b + *c) / 3.;
        let bin = bins
            .entry((centroid.y / 8.).round() as i32)
            .or_insert((0., 0., [0.; 3]));
        bin.0 += area;
        if area > bin.1 {
            bin.1 = area;
            bin.2 = (centroid + Vec3::Y).to_array();
        }
    }
    let mut levels: Vec<_> = bins.into_values().map(|(a, _, p)| (a, p)).collect();
    levels.sort_by(|x, y| y.0.total_cmp(&x.0));
    levels
}

/// The camp menu's layout, texts and tables (menu/<lang>/camp.2ld and
/// msg/<lang>/sys.bar with the system font); again on a language change.
pub fn load_camp_source(
    source: &ProbeSource,
    l: &Locator,
    m: &MenuSources,
    battle: &[u8],
    system: &[u8],
) -> Result<CampSource, Box<dyn std::error::Error>> {
    let menu = menu_screen::load(source, &l.index, l.ordinal, l.name_hash)?;
    let ids: Vec<u32> = CAMP_ENTRIES
        .iter()
        .flat_map(|&(_, label, help)| [label, help])
        .collect();
    let texts = hud::load_messages(
        source,
        &m.messages.index,
        m.messages.ordinal,
        m.messages.name_hash,
        &ids,
    )?;
    let entries = CAMP_ENTRIES
        .iter()
        .zip(texts.chunks(2))
        .map(|(&(id, _, _), t)| pause_menu::Entry {
            id,
            label: t[0].clone(),
            help: t[1].clone(),
        })
        .collect();
    let font = hud::load_system_font(
        source,
        (
            &m.font_image.index,
            m.font_image.ordinal,
            m.font_image.name_hash,
        ),
        (
            &m.font_info.index,
            m.font_info.ordinal,
            m.font_info.name_hash,
        ),
    )?;
    let icons = hud::load_font(
        source,
        (
            &m.font_image.index,
            m.font_image.ordinal,
            m.font_image.name_hash,
        ),
        (
            &m.font_info.index,
            m.font_info.ordinal,
            m.font_info.name_hash,
        ),
        b"icon",
    )?;
    let msg = |ids: &[u32]| {
        hud::load_messages(
            source,
            &m.messages.index,
            m.messages.ordinal,
            m.messages.name_hash,
            ids,
        )
    };
    let mut status = msg(&[0xb9fc, 0xb9fd, 0xb9fe, 0x851f, 0xc5ae, 0xb61a])?;
    let banner = status.pop().unwrap_or_default();
    let status_help = status.pop().unwrap_or_default();
    let name = status.pop().unwrap_or_default();
    let labels = [status[0].clone(), status[1].clone(), status[2].clone()];
    // "<0d>´s Status.": code 0x0d takes the character's name.
    let mut help = Vec::new();
    for &b in &status_help {
        if b == 0x0d {
            help.extend_from_slice(&name);
        } else {
            help.push(b);
        }
    }
    let stat_ids: Vec<u32> = CAMP_STATS
        .iter()
        .flat_map(|&(_, label, help, _)| [label, help])
        .collect();
    let stat_texts = msg(&stat_ids)?;
    let stats = CAMP_STATS
        .iter()
        .zip(stat_texts.chunks(2))
        .map(|(&(bit, _, _, style), t)| (bit, t[0].clone(), t[1].clone(), style))
        .collect();
    let status_ids = status_forms::Texts::ids();
    let status_texts = status_forms::Texts::new(&status_ids, msg(&status_ids)?);
    let config_ids: Vec<u32> = CAMP_CONFIG
        .iter()
        .flat_map(|(label, choices, helps)| {
            std::iter::once(*label)
                .chain(choices.iter().copied())
                .chain(helps.iter().copied())
        })
        .collect();
    let mut config_texts = msg(&config_ids)?.into_iter();
    let config = CAMP_CONFIG
        .iter()
        .map(|(_, choices, helps)| {
            let mut take =
                |n: usize| -> Vec<Vec<u8>> { (0..n).filter_map(|_| config_texts.next()).collect() };
            let label = take(1).pop().unwrap_or_default();
            pause_menu::ConfigRow {
                label,
                choices: take(choices.len()),
                help: take(helps.len()),
            }
        })
        .collect();
    let lvup = bar_entry(battle, b"lvup")?;
    let plrp = bar_entry(battle, b"plrp")?;
    let lv = data::battle_tables::player_level(lvup, 1, 1)?;
    let byte = |at: usize| plrp.get(8 + at).copied().unwrap_or(0) as i32;
    // Sora at level 1 (LVUP row + PLRP id 0) [test-room values]; the
    // equipment's share is added from `Game::gear`.
    let numbers = SoraNumbers {
        level: 1,
        next_exp: lv.exp,
        ap: lv.ap as i32 + byte(5) + ROOM_EXTRA_AP,
        strength: lv.strength as i32 + byte(6),
        magic: lv.magic as i32 + byte(7),
        defense: lv.defense as i32 + byte(8),
    };
    let (abilities, weapon_ability) = load_camp_abilities(system, |ids| {
        hud::load_messages_optional(
            source,
            &m.messages.index,
            m.messages.ordinal,
            m.messages.name_hash,
            ids,
        )
    })?;
    // Customize texts (customize-spec §1.3 / §7).
    let mut cust = msg(&CUSTOMIZE_MESSAGES)?.into_iter();
    let mut take = || cust.next().unwrap_or_default();
    let customize = pause_menu::customize::CustomizeTexts {
        help: [take(), take()],
        labels: [take(), take(), take(), take(), take()],
        shortcut_headings: [take(), take(), take(), take()],
        remove_help: take(),
        mp_choices: [take(), take()],
        mp_help: [take(), take()],
        reload_choices: [take(), take()],
        reload_help: [take(), take()],
        reload_warning: take(),
        styles: std::array::from_fn(|_| take()),
        style_help: std::array::from_fn(|_| take()),
        ability_frequency: std::array::from_fn(|_| take()),
        ability_frequency_help: std::array::from_fn(|_| take()),
        item_frequency: std::array::from_fn(|_| take()),
        item_frequency_help: std::array::from_fn(|_| take()),
    };
    // Donald, Goofy and the guests (the name table at 0x1405c8f60; party-camp
    // spec §1.1, §2.4).
    const PARTY_NAMES: [(u8, u32); 12] = [
        (2, 0x8520),
        (3, 0x8521),
        (5, 0x8523),
        (6, 0x8525),
        (7, 0x8526),
        (8, 0x8527),
        (9, 0x8528),
        (10, 0x8529),
        (11, 0x852a),
        (12, 0x852b),
        (13, 0x852c),
        (15, 0x8524),
    ];
    let names = msg(&PARTY_NAMES.map(|n| n.1))?;
    let party_sources = PARTY_NAMES
        .into_iter()
        .map(|n| n.0)
        .zip(names)
        .map(|(character, name)| {
            let mut help = Vec::new();
            for &b in &status_help {
                if b == 0x0d {
                    help.extend_from_slice(&name);
                } else {
                    help.push(b);
                }
            }
            data::battle_tables::player_level(lvup, usize::from(character), 1).map(|level| {
                PartyCampSource {
                    character,
                    name,
                    help,
                    level,
                }
            })
        })
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut eq = msg(&EQUIP_MESSAGES[..21])?.into_iter();
    let mut take = || eq.next().unwrap_or_default();
    // 0x845f Master and 0x8461 Final label the other two form weapons.
    let mut form_labels = msg(&[0x845f, 0x8461])?.into_iter();
    let equip_texts = pause_menu::equip::EquipTexts {
        sections: [take(), take(), take(), take(), take()],
        form_labels: [
            Vec::new(),
            form_labels.next().unwrap_or_default(),
            form_labels.next().unwrap_or_default(),
        ],
        none: take(),
        no_items: take(),
        unequip_help: [take(), take(), take()],
        reload_box: take(),
        accessory_box: take(),
        stat_labels: [
            take(),
            take(),
            take(),
            take(),
            take(),
            take(),
            take(),
            take(),
            take(),
        ],
    };
    // The shops (FUN_1402fbdf0): their rows, names and the screen's texts.
    let shop = match bar_entry(system, b"shop").and_then(|b| Ok(data::shop_table::read(b)?)) {
        Ok(table) => {
            let names: Vec<u32> = table.rows.iter().map(|r| u32::from(r.name)).collect();
            let names = msg(&names)?;
            let names = table.rows.iter().map(|r| r.signal).zip(names).collect();
            let prices = data::item_table::read(bar_entry(system, b"item")?)?
                .iter()
                .map(|i| (i.id, i.buy))
                .collect();
            // `menu/<lang>/mixdata.bar` and its texts (FUN_14029f260).
            let mixdata = data::path_lookup::Library::open(source)
                .and_then(|mut l| l.read("menu/us/mixdata.bar"))
                .map_err(|e| e.to_string())
                .and_then(|b| data::mixdata::read(&b).map_err(|e| e.to_string()));
            let (mixdata, synthesis_texts) = match mixdata {
                Ok(mix) => {
                    // A message missing from sys.bar only blanks its line.
                    let ids: Vec<u16> = shop_room::synthesis_message_ids(&mix);
                    let wanted: Vec<u32> = ids.iter().map(|&i| u32::from(i)).collect();
                    let texts = hud::load_messages_optional(
                        source,
                        &m.messages.index,
                        m.messages.ordinal,
                        m.messages.name_hash,
                        &wanted,
                    )?;
                    let missing = texts.iter().filter(|t| t.is_none()).count();
                    if missing != 0 {
                        eprintln!("Synthesis: {missing} messages absent from sys.bar");
                    }
                    let texts = ids
                        .into_iter()
                        .zip(texts)
                        .filter_map(|(id, t)| Some((id, t?)))
                        .collect();
                    (Some(mix), texts)
                }
                Err(e) => {
                    eprintln!("Synthesis data rejected: {e}");
                    (None, Default::default())
                }
            };
            Some(shop_room::ShopSource {
                table,
                prices,
                texts: shop_room::ShopSource::texts(msg(&shop_room::ShopSource::MESSAGES)?),
                names,
                mixdata,
                synthesis_texts,
            })
        }
        Err(e) => {
            eprintln!("Shop table rejected: {e}");
            None
        }
    };
    let equip_stats = data::item_table::read_stats(bar_entry(system, b"item")?)?
        .into_iter()
        .map(|s| pause_menu::equip::ItemStats {
            id: s.id,
            ability: s.ability,
            strength: s.strength,
            magic: s.magic,
            defense: s.defense,
            ap: s.ap,
            resists: s.resists,
            other_resists: [s.resist[0], s.resist[5], s.resist[6]],
        })
        .collect();
    // Party help (party-spec §11).
    let mut party = msg(&[0xbb88, 0x846b, 0x846c])?.into_iter();
    let mut next = || party.next().unwrap_or_default();
    let party_help = [next(), next(), next()];
    // The notice of an event's change of party (party-spec §8, §11).
    let mut notice = msg(&[0x846d, 0x846e, 0x846f, 0xcc69])?.into_iter();
    let party_notice = [
        notice.next().unwrap_or_default(),
        notice.next().unwrap_or_default(),
        notice.next().unwrap_or_default(),
    ];
    let party_notice_note = notice.next().unwrap_or_default();
    const LOCK_NOTES: [(u8, u32); 10] = [
        (5, 0x8473),
        (6, 0x8474),
        (7, 0x8475),
        (8, 0x8476),
        (9, 0x8477),
        (10, 0x8478),
        (11, 0x8479),
        (12, 0x847a),
        (13, 0x847b),
        (15, 0x847c),
    ];
    let party_lock_notes = LOCK_NOTES
        .iter()
        .map(|n| n.0)
        .zip(msg(&LOCK_NOTES.map(|n| n.1))?)
        .collect();
    let items = load_camp_items(system, |ids| {
        hud::load_messages_optional(
            source,
            &m.messages.index,
            m.messages.ordinal,
            m.messages.name_hash,
            ids,
        )
    })?;
    Ok(CampSource {
        sys: m.messages.clone(),
        menu,
        entries,
        font,
        labels,
        name,
        help,
        banner,
        stats,
        config,
        numbers,
        items,
        icons,
        abilities,
        weapon_ability,
        party_help,
        party_notice,
        party_notice_note,
        party_lock_notes,
        status_texts,
        customize,
        equip_texts,
        equip_stats,
        shop,
        party: party_sources,
        picture_sequence: bar_entry(system, b"ipic")
            .ok()
            .map(data::sprite_sequence::read)
            .transpose()?,
        notice_headings: {
            let mut h = msg(&pause_menu::notice::HEADING_IDS)?.into_iter();
            std::array::from_fn(|_| h.next().unwrap_or_default())
        },
        notice_page: msg(&[pause_menu::notice::PAGE_ID])?
            .pop()
            .unwrap_or_default(),
        notice_callouts: {
            let texts = msg(&[0x561e, 0x561f, 0x5620])?;
            let file = read_named(source, "Image/dt/kh2_first.hed", "THelpText.bin")?;
            file.map_or_else(Vec::new, |b| {
                pause_menu::notice::parse_callouts(&b, |id| {
                    texts
                        .get(id.wrapping_sub(0x561e) as usize)
                        .cloned()
                        .unwrap_or_default()
                })
            })
        },
    })
}

/// The movement block (obj+0x128) of the object named `name`:
/// FUN_14040a440 defaults with SSTM FallMax, then FUN_14040a480 copies the
/// PRTY record named by its objentry +0x4e (FUN_1403e9590 lookup) when it
/// is nonzero. Returns the parameters, the PRTY index and its offset.
pub fn player_params(
    objects: &[objentry::ObjectEntry],
    name: &str,
    pref: &[u8],
    sstm: &actor_physics::Sstm,
) -> Result<(Params, i32, Option<u32>), Box<dyn std::error::Error>> {
    let mut obj_params = actor_physics::ObjParams::defaults(sstm.fall_max);
    let player_object = objects
        .iter()
        .find(|o| o.model_name == name.as_bytes())
        .ok_or("player object entry absent")?;
    let prty_index = player_object.neo_moveset as i16 as i32;
    let mut prty_offset = None;
    if prty_index != 0 {
        let prty = party_records::read_prty(bar_entry(pref, b"prty")?)?;
        let offset =
            actor_physics::prty_offset(&prty.offsets, prty_index).ok_or("PRTY record absent")?;
        let record = prty
            .records
            .iter()
            .find(|r| r.offset == offset && !r.overlaps_table)
            .ok_or("PRTY record absent or overlaps table")?;
        obj_params.apply_prty(&record.words);
        prty_offset = Some(offset);
    }
    let params = Params {
        walk_speed: obj_params.walk,
        run_speed: obj_params.run,
        jump_height: obj_params.jump,
        turn_speed: obj_params.turn,
        fall_max: obj_params.fall_max,
        land_inertia: obj_params.word10,
        land_drag: obj_params.word11,
        head_height: obj_params.head,
        hang: player::ledge_hang::Reach {
            height: obj_params.hang_height,
            margin: obj_params.hang_margin,
            above: sstm.hang_above,
            below: sstm.hang_below,
            side: sstm.hang_side,
        },
        step_height: STEP_HEIGHT,
        walk_threshold: WALK_THRESHOLD,
        radius: BODY_RADIUS,
        height: BODY_HEIGHT,
    };
    params.validate()?;
    Ok((params, prty_index, prty_offset))
}

/// The effect sources with their enemy bank maps still empty, and each enemy
/// object's sound and voice bank bytes (objentry id, 0 for the room's own
/// enemy) to register.
pub type ReadEffects = (EffectSources, Vec<(u32, Option<Vec<u8>>, Option<Vec<u8>>)>);

/// The configured effect containers (with their remaster pages) and the
/// battle enemies' object effects and sound banks.
pub fn read_effect_sources(
    source: &ProbeSource,
    e: &EffectConfig,
    player: &str,
) -> Result<ReadEffects, String> {
    use visual::effects::{load_atlas, load_pax};
    // Each enemy object's own sound bank (the `se/obj/seNNN` asset of its
    // archive): registered under its header number, which is the thousand
    // of the ids its hits play.
    let mut enemy_bank_bytes = Vec::new();
    let mut register = |key: u32, index: &str, ordinal: usize, hash: [u8; 16]| {
        let bank = sound::object_bank(source, index, ordinal, hash);
        if key == PLAYER_OBJECT && bank.is_none() {
            eprintln!("Sora's object archive carries no se/obj bank");
        }
        let voice = (key != 0 && key != PLAYER_OBJECT)
            .then(|| sound::object_voice_bank(source, index, ordinal, hash))
            .flatten();
        enemy_bank_bytes.push((key, bank, voice));
    };
    if let Some(l) = &e.enemy {
        register(0, &l.index, l.ordinal, l.name_hash);
    }
    if let Ok(library) = data::path_lookup::Library::open(source) {
        // Sora's own object archive: the bank his victim sound plays from.
        match library.find(&format!("obj/{player}.a.us")) {
            Some(f) => register(PLAYER_OBJECT, f.index, f.ordinal, f.name_hash),
            None => eprintln!("obj/{player}.a.us is not installed"),
        }
        for &(id, name) in &enemy_battle::SUPPORTED {
            if let Some(f) = library.find(&format!("obj/{name}.a.us")) {
                register(id, f.index, f.ordinal, f.name_hash);
            }
        }
    }
    let fail = |e: Box<dyn std::error::Error>| e.to_string();
    let pax = |l: &Locator| load_pax(source, &l.index, l.ordinal, l.name_hash);
    let sources = EffectSources {
        weapon: pax(&e.weapon).map_err(fail)?,
        enemy: e.enemy.as_ref().map(pax).transpose().map_err(fail)?,
        enemy_banks: HashMap::new(),
        enemy_voices: HashMap::new(),
        enemy_paxes: data::path_lookup::Library::open(source)
            .map(|mut library| {
                enemy_battle::SUPPORTED
                    .iter()
                    .filter_map(|&(id, name)| {
                        drive_room::object_pax(&mut library, name).map(|p| (id, p))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        system: e.system.as_ref().map(pax).transpose().map_err(fail)?,
        atlas: load_atlas(source, &e.atlas.index, e.atlas.ordinal, e.atlas.name_hash)
            .map_err(fail)?,
    };
    Ok((sources, enemy_bank_bytes))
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
    let code = ::area::progress::WORLDS.get(world as usize)?;
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let bytes = library.read("12soundinfo.bar").ok()?;
    let table = data::bar::read_bar(&bytes).ok()?;
    let entry = table
        .entries
        .iter()
        .find(|e| e.name_bytes[..2] == *code.as_bytes())?;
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

pub fn load(
    source: &Arc<ProbeSource>,
    config_path: &Path,
    basic_fk: bool,
    start: Option<&save::data::SaveData>,
) -> Result<Loaded, Box<dyn std::error::Error>> {
    let mut timer = LoadTimer::new();
    let mut config: Config = serde_json::from_slice(&read_limited(config_path)?)?;
    // A loaded save opens its own place (FUN_1403a05f0), with the room's
    // sources: the configured start and story give way, not a jump's
    // program overrides or its arrival.
    if let Some(image) = start {
        let (world, area, entrance) = (
            image.u8_at(save::slots::field::WORLD),
            image.u8_at(save::slots::field::AREA),
            image.u8_at(save::slots::field::ENTRANCE),
        );
        let code = ::area::progress::WORLDS
            .get(world as usize)
            .filter(|_| world != 0 && world != ::area::world_state::WORLD_MAP)
            .ok_or("this save's place is not a field area")?;
        config.arena = None;
        config.room_selection = None;
        config.spawn = None;
        config.spawn_yaw = None;
        config.npc = None;
        let jump = config.area.take();
        config.area = Some(AreaConfig {
            world: (*code).to_owned(),
            area,
            entrance,
            story: Vec::new(),
            // The config's tour choice holds for the loaded place too (T627:
            // without it an unattended run walked the loaded Sora to the
            // nearest exit, which read as an arrival walk).
            stay: jump.as_ref().is_some_and(|j| j.stay),
            // FUN_140152be0: a jump's own programs win; otherwise the
            // save's program table for the place (New Game writes 52 for
            // tt01, DAT_14074d238). An empty entry keeps the area's own.
            programs: jump.as_ref().map_or_else(
                || {
                    let at =
                        save::state::PROGRAMS + (usize::from(world) * 0x40 + usize::from(area)) * 6;
                    [0, 1, 2].map(|k| match image.u16_at(at + 2 * k) as i16 {
                        v if v > 0 => v,
                        _ => -1,
                    })
                },
                |j| j.programs,
            ),
            arrival: jump.as_ref().map_or(1, |j| j.arrival),
        });
    }
    if config.schema_version != 1 || config.source_content_identity != source.content_identity() {
        return Err("test room configuration identity/schema invalid".into());
    }
    let base = config_path.parent().ok_or("configuration directory")?;
    // The session check (executable and indexes rehashed, every package
    // byte read verified by chunk) admits this session.
    source.verify_session()?;
    timer.mark("source check");
    let mut actors =
        model_inspection::read_selected_models(source, &base.join(&config.actor_selection))?;
    if actors.len() != 1 {
        return Err("test room requires exactly one character model".into());
    }
    let mut actor = actors.remove(0);
    actor.merge_parts_by_texture();
    let mut weapons =
        model_inspection::read_selected_models(source, &base.join(&config.weapon_selection))?;
    if weapons.len() != 1 {
        return Err("test room requires exactly one weapon model".into());
    }
    let mut weapon = weapons.remove(0);
    weapon.merge_parts_by_texture();
    timer.mark("models");
    let objects = objentry::read(&read_archive(source, &config.objentry)?)?;
    visual::actor_shadow::register_objects(&objects);
    // Sora's weight (FUN_1403b5e00: his own objentry's +0x50, P_EX100's
    // 100), which vacuums scale with and bodies push by. Entry 0x236 is
    // only the scripts' alias for the player (FUN_1403b4110); its weight
    // field is 0.
    let sora_weight = objects
        .iter()
        .find(|o| o.model_name == config.player_object_name.as_bytes())
        .map_or(100., |o| o.weight());
    let object = objects
        .iter()
        .find(|o| o.model_name == config.object_model_name.as_bytes())
        .ok_or("weapon object entry absent")?;
    let objentry_joint = object.weapon_joint as usize;
    let object_candidates: Vec<_> = objects
        .iter()
        .filter(|o| o.model_name.starts_with(b"P_EX100") || o.model_name.starts_with(b"W_EX010"))
        .map(|o| serde_json::json!({"id":o.object_id,"type":o.object_type,"joint":o.weapon_joint,
            "model":String::from_utf8_lossy(&o.model_name),"motion":String::from_utf8_lossy(&o.animation_name)}))
        .collect();
    // PRTY walk/run/jump/turn and SSTM fall max (public labels).
    let system = read_archive(source, &config.system)?;
    let weapon_joint = match config.sklt_character_id {
        Some(id) => {
            let entries = sklt::read(bar_entry(&system, b"sklt")?)?;
            let entry = entries
                .iter()
                .find(|e| e.character_id == id)
                .ok_or("SKLT entry for the character absent")?;
            usize::try_from(entry.primary_bone).map_err(|_| "SKLT primary bone negative")?
        }
        None => objentry_joint,
    };
    if weapon_joint >= actor.skinning.bones.len() {
        return Err("weapon joint outside the actor skeleton".into());
    }
    let mut area_load: Option<(AreaSource, LoadedArea)> = None;
    // An area decodes on a worker thread while Sora's kit loads below, and
    // its world's footstep banks on another.
    let mut area_job = None;
    let mut footsteps_job = None;
    let (room, arena_mesh) = match (&config.arena, &config.room_selection) {
        (Some(a), _) => {
            let a = a.expanded()?;
            let (room, mesh) = visual::room::arena(a.half_size, a.wall_height, a.tile);
            (Some(room), Some(mesh))
        }
        (None, Some(path)) => (Some(load_rooms(source, &base.join(path))?), None),
        (None, None) => match &config.area {
            Some(a) => {
                let world = ::area::progress::world_index(&a.world).ok_or("unknown world code")?;
                let story: Vec<(u32, u32)> = a.story.iter().map(|r| (r[0], r[1])).collect();
                footsteps_job = Some({
                    let source = Arc::clone(source);
                    std::thread::spawn(move || read_footsteps(&source, world))
                });
                let source = Arc::clone(source);
                let (number, entrance, programs) = (a.area, a.entrance, a.programs);
                let image = start.cloned();
                area_job = Some(std::thread::Builder::new().name("area load".into()).spawn(
                    move || {
                        let mut src =
                            AreaSource::open(source, &story).map_err(|e| e.to_string())?;
                        if let Some(image) = &image {
                            game_save::apply_progress(src.progress_mut(), image);
                        }
                        let (room, loaded) = src
                            .load(world, number, entrance, programs)
                            .map_err(|e| e.to_string())?;
                        Ok::<_, String>((room, src, loaded))
                    },
                )?);
                (None, None)
            }
            None => {
                return Err("configuration needs a room selection, an area or an arena".into());
            }
        },
    };

    // Movement block (obj+0x128): FUN_14040a440 defaults with SSTM
    // FallMax, then FUN_14040a480 copies the PRTY record named by the
    // player's objentry +0x4e (FUN_1403e9590 lookup) when it is nonzero.
    let pref = bar_entry(&system, b"pref")?;
    let sstm_bytes = bar_entry(pref, b"sstm")?;
    let sstm_offset = u32::from_le_bytes(sstm_bytes.get(4..8).ok_or("SSTM pointer")?.try_into()?);
    let sstm = sstm_bytes
        .get(sstm_offset as usize..)
        .and_then(actor_physics::Sstm::read)
        .ok_or("SSTM record truncated")?;
    timer.mark("objects and room start");
    // The HUD's faces and the party below go by the place's party, which the
    // area's programs and the story settle.
    let early_area = match area_job.take() {
        Some(job) => {
            let loaded = job.join().map_err(|_| "area load thread panicked")??;
            let friends = loaded
                .2
                .members
                .friends
                .iter()
                .filter_map(|&o| loaded.1.model_name(u32::from(o)))
                .map(|n| &*Box::leak(n.into_boxed_str()))
                .take(2)
                .collect();
            let _ = FIELD_PARTY.set(friends);
            Some(loaded)
        }
        None => None,
    };
    let battle = read_archive(source, &config.battle)?;
    // The effect containers and the enemies' sound banks likewise.
    // The party limits' files (rooms with a fight), likewise: Sora's kit
    // waits for their motions.
    let limits_job = config.enemy.is_some().then(|| {
        let (source, battle) = (source.clone(), battle.clone());
        std::thread::spawn(move || {
            let mut library = data::path_lookup::Library::open(&source).ok()?;
            Some(party_limit::load(&source, &mut library, &battle, "us"))
        })
    });
    let effects_job = config.effects.clone().map(|e| {
        let (source, player) = (source.clone(), config.player_object_name.clone());
        std::thread::spawn(move || read_effect_sources(&source, &e, &player))
    });
    // The camp, journal and music decode on a thread of their own while the
    // rest loads: they need only the archives and their locators.
    let background = {
        let (source, battle, system) = (source.clone(), battle.clone(), system.clone());
        let (camp_l, journal_l) = (config.camp.clone(), config.journal.clone());
        let (menu, music_l) = (config.menu.clone(), config.music.clone());
        std::thread::spawn(move || -> Result<_, String> {
            let fail = |e: Box<dyn std::error::Error>| e.to_string();
            let camp = match (&camp_l, &menu) {
                (Some(l), Some(m)) => {
                    Some(load_camp_source(&source, l, m, &battle, &system).map_err(fail)?)
                }
                _ => None,
            };
            let journal = match (&journal_l, &menu, &camp) {
                (Some(j), Some(m), Some(_)) => {
                    Some(load_journal(&source, j, &m.messages, &system).map_err(fail)?)
                }
                _ => None,
            };
            let music = match &music_l {
                Some(m) => Some([
                    sound::load_bank(
                        &source,
                        &m.field.index,
                        m.field.ordinal,
                        m.field.name_hash,
                        None,
                    )
                    .map_err(fail)?,
                    sound::load_bank(
                        &source,
                        &m.battle.index,
                        m.battle.ordinal,
                        m.battle.name_hash,
                        None,
                    )
                    .map_err(fail)?,
                ]),
                None => None,
            };
            Ok((camp, journal, music))
        })
    };
    let ability_source = {
        let rates = sstm_bytes
            .get(sstm_offset as usize..)
            .and_then(abilities::Rates::read)
            .ok_or("SSTM record truncated")?;
        let item = bar_entry(&system, b"item")?;
        let table = data::item_table::read(item)?;
        let stats = data::item_table::read_stats(item)?;
        // Ability items (types 0x12..0x14): bit at +4, action/growth class at +6.
        let items = table
            .iter()
            .filter(|r| (0x12..=0x14).contains(&r.kind))
            .map(|r| (r.id, (r.amount, r.weapon_stats & 0xff != 0)))
            .collect();
        // FUN_1403e3ef0 selects weapons' +6 or armor/accessories' +4.
        let equipment_abilities = table
            .iter()
            .filter_map(|r| {
                let stat = r.equipment_stats_id()?;
                stats
                    .iter()
                    .find(|s| s.id == stat)
                    .map(|s| (r.id, s.ability))
            })
            .collect();
        AbilitySource {
            rates,
            items,
            equipment_abilities,
            rows: gear::rows(&table, &stats),
            owned: gear::owned(&table),
            inventory: ability_inventory::load(&table, &battle)?,
        }
    };
    let (params, prty_index, prty_offset) =
        player_params(&objects, &config.player_object_name, pref, &sstm)?;
    // The growth abilities' rows (pref `fmab`, FUN_1403e92d0).
    let fmab = bar_entry(pref, b"fmab")
        .ok()
        .and_then(player::growth::Fmab::read)
        .unwrap_or_default();

    // PTYA attack entries chosen by ID for the grounded and aerial combos.
    timer.mark("battle and abilities");
    let hud = match &config.hud {
        Some(l) => {
            let mut sheets = vec![hud::load(
                source,
                &l.index,
                l.ordinal,
                l.name_hash,
                b"gaug",
            )?];
            if let Some(f) = &config.face {
                sheets.push(hud::load(
                    source,
                    &f.index,
                    f.ordinal,
                    f.name_hash,
                    b"face",
                )?);
            }
            let menu = match &config.menu {
                Some(m) => Some((
                    hud::load(
                        source,
                        &m.command.index,
                        m.command.ordinal,
                        m.command.name_hash,
                        b"comw",
                    )?,
                    hud::load_system_font(
                        source,
                        (
                            &m.font_image.index,
                            m.font_image.ordinal,
                            m.font_image.name_hash,
                        ),
                        (
                            &m.font_info.index,
                            m.font_info.ordinal,
                            m.font_info.name_hash,
                        ),
                    )?,
                    hud::load_font(
                        source,
                        (
                            &m.font_image.index,
                            m.font_image.ordinal,
                            m.font_image.name_hash,
                        ),
                        (
                            &m.font_info.index,
                            m.font_info.ordinal,
                            m.font_info.name_hash,
                        ),
                        b"icon",
                    )?,
                    hud::load_messages(
                        source,
                        &m.messages.index,
                        m.messages.ordinal,
                        m.messages.name_hash,
                        &MENU_MESSAGES,
                    )?,
                )),
                None => None,
            };
            // The same field2d archive (<world>0field.2dd) holds 'mapj', the
            // area-change iris (FUN_140153e50 table entry 2) [exit-01 §4.2].
            let iris = match config.area {
                Some(_) => Some(hud::load(
                    source,
                    &l.index,
                    l.ordinal,
                    l.name_hash,
                    b"mapj",
                )?),
                None => None,
            };
            // The members' faces: the 'face' sequence of their own archives
            // (obj/<model>.a.<lang>), after Sora's.
            let mut friend_faces = [None; 2];
            if let Ok(library) = data::path_lookup::Library::open(source) {
                for (i, name) in party_names().into_iter().enumerate() {
                    if let Some(found) = library.find(&format!("obj/{name}.a.us"))
                        && let Ok(sheet) =
                            hud::load(source, found.index, found.ordinal, found.name_hash, b"face")
                    {
                        friend_faces[i] = Some(sheets.len());
                        sheets.push(sheet);
                    }
                }
            }
            Some(HudSource {
                field: hud::load(source, &l.index, l.ordinal, l.name_hash, b"fiel")?,
                friend_faces,
                sheets,
                iris,
                stats: hud::starting_stats(bar_entry(&battle, b"plrp")?)?,
                menu,
            })
        }
        None => None,
    };
    timer.mark("HUD");
    let ptya_bytes = bar_entry(&battle, b"ptya")?;
    // The six spells' tables and cast motions (magc, pref/magi, cmd).
    let mut magic_src = magic_room::load(&battle, pref, &system, 70.)
        .map_err(|e| format!("magic tables: {e}"))
        .ok();
    if let Some(m) = magic_src.as_mut() {
        magic_room::load_effects(source, m);
    }
    let spell_ids = magic_src
        .as_ref()
        .map(|m| magic_room::motion_ids(&m.records))
        .unwrap_or_default();
    let selection = motion::MotionSetSelection {
        index: config.motion_set.index.clone(),
        ordinal: config.motion_set.ordinal,
        name_hash: config.motion_set.name_hash,
        battle: config.battle_mode,
        has_weapon: config.has_weapon,
    };
    let weapon_set = config
        .weapon_motion_set
        .as_ref()
        .map(|set| motion::MotionSetSelection {
            index: set.index.clone(),
            ordinal: set.ordinal,
            name_hash: set.name_hash,
            battle: config.battle_mode,
            has_weapon: config.has_weapon,
        });
    // Sora's HIT spheres (object collision type 2), for enemy attacks.
    let collision_archive = match &config.enemy {
        Some(e) => Some(read_archive(source, &e.actor_model)?),
        None => None,
    };
    // Sora's object effects (obj/P_EX100.a.us), 00effect's and the
    // resident common effect textures.
    timer.mark("magic");
    let (base_pax, texcommon, prize_pax, prize_tt_pax, prize_po_pax) =
        match data::path_lookup::Library::open(source) {
            Ok(mut library) => (
                drive_room::object_pax(&mut library, &config.player_object_name),
                object_effect::read_dpd_file(&mut library, "effect/texcommon.dpd").ok(),
                drive_room::file_pax(&mut library, "obj/PRIZE.mdlx"),
                drive_room::file_pax(&mut library, "obj/PRIZE_TT.mdlx"),
                drive_room::file_pax(&mut library, "obj/PRIZE_PO.mdlx"),
            ),
            Err(_) => (None, None, None, None, None),
        };
    let system_pax = config
        .effects
        .as_ref()
        .and_then(|e| e.system.as_ref())
        .and_then(|l| visual::effects::load_pax(source, &l.index, l.ordinal, l.name_hash).ok());
    // The party limits' files: Sora's motions join his kit, the friends'
    // their motion tables.
    timer.mark("effects");
    let mut limit_source = limits_job
        .and_then(|job| job.join().expect("party limits thread"))
        .unwrap_or_default();
    timer.mark("limits");
    // Donald's and Goofy's limit motions, for their motion tables. The
    // party (rooms with a fight to join) loads on a thread of its own while
    // Sora's kit and the rest decode.
    let mut member_limit_motions: HashMap<u8, Vec<_>> =
        [2u8, 3].map(|c| (c, limit_source.motions(c))).into();
    let party_thread = config.enemy.as_ref().map(|_| {
        let jobs: Vec<_> = party_names()
            .into_iter()
            .filter_map(|name| {
                // The personality of the object's character id
                // (FUN_1401b06e0).
                let Some(member) = objects
                    .iter()
                    .find(|o| o.model_name == name.as_bytes())
                    .and_then(|o| player::party_roster::by_character(o.character as u8))
                else {
                    eprintln!("party member {name}: no friend personality");
                    return None;
                };
                let motions = member_limit_motions
                    .remove(&member.character)
                    .unwrap_or_default();
                Some((name, member, motions))
            })
            .collect();
        let source = source.clone();
        let (system, battle, objects) = (system.clone(), battle.clone(), objects.clone());
        // The camp's model of each party slot (MENU_FRIEND_n). [I] Only
        // Donald and Goofy in their own slots: what object a world guest's
        // slot resolves to (FUN_1403dfeb0) is not traced.
        let friend_slots: Vec<bool> = jobs
            .iter()
            .enumerate()
            .map(|(i, (name, ..))| ["P_EX020", "P_EX030"].get(i) == Some(name))
            .collect();
        std::thread::spawn(move || {
            // The members load on their own threads, each with its own
            // library; the results keep the roster order.
            let (source, system, objects) = (&source, &system, &objects);
            let lvup = bar_entry(&battle, b"lvup").unwrap_or(&[]);
            let plrp = bar_entry(&battle, b"plrp").unwrap_or(&[]);
            std::thread::scope(|s| {
                let friends: Vec<_> = friend_slots
                    .iter()
                    .enumerate()
                    .map(|(i, &wanted)| {
                        s.spawn(move || {
                            if !wanted {
                                return None;
                            }
                            let mut library = data::path_lookup::Library::open(source).ok()?;
                            menu_friend::load(source, &mut library, objects, i + 1)
                                .map_err(|e| eprintln!("camp model of party slot {}: {e}", i + 1))
                                .ok()
                        })
                    })
                    .collect();
                let threads: Vec<_> = jobs
                    .into_iter()
                    .map(|(name, member, motions)| {
                        s.spawn(move || {
                            let mut library = data::path_lookup::Library::open(source)
                                .map_err(|e| format!("party member {name}: {e}"))?;
                            party_room::load(
                                source,
                                &mut library,
                                system,
                                lvup,
                                plrp,
                                objects,
                                name,
                                member,
                                motions,
                                None,
                            )
                            .map(|k| (k, member))
                            .map_err(|e| format!("party member {name}: {e}"))
                        })
                    })
                    .collect();
                let members: Vec<Result<_, String>> = threads
                    .into_iter()
                    .map(|t| t.join().expect("party member thread"))
                    .collect();
                let friends: Vec<_> = friends
                    .into_iter()
                    .map(|t| t.join().expect("camp model thread"))
                    .collect();
                (members, friends)
            })
        })
    });
    // A fight's objects name the motions Sora is captured into, so the area's
    // spawns come before his kit.
    let base_external = {
        let mut m = limit_source.motions(1);
        m.extend(summon::capture_motions(source, &battle));
        m.extend(boss::capture_motions(
            source,
            early_area.iter().flat_map(|(_, _, a)| {
                let standing = a.spawns.iter().map(|s| s.entity.object);
                let groups = a.state.objects.iter();
                standing.chain(groups.flat_map(|o| o.point.entities.iter().map(|e| e.object)))
            }),
        ));
        m
    };
    let mut kit = character_kit::load_kit(
        source,
        character_kit::KitInputs {
            form: 0,
            actor,
            weapon,
            weapon2: None,
            blades: Default::default(),
            blade_reach: [character_kit::KINGDOM_KEY_REACH; 2],
            weapon_pax: None,
            weapon2_pax: None,
            weapon_bank: None,
            weapon2_bank: None,
            weapon_joint,
            second_joint: None,
            motion_set: selection.clone(),
            fallback: None,
            lenient: false,
            shared_bones: usize::MAX,
            weapon_motion_set: weapon_set.clone(),
            second_weapon_motion_set: None,
            ptya: ptya_bytes,
            ptya_pointer: config.ptya_pointer,
            spell_ids: spell_ids.clone(),
            hurt: config.enemy.is_some(),
            collision_archive,
            basic_fk,
            params,
            pax: base_pax,
            scripted: vec![
                player::WALL_RECOIL_AIR,
                summon::CALL_MOTION,
                summon::APPEAR_MOTION,
                player::ledge_hang::HANG_MOTION,
                player::ledge_hang::CLIMB_MOTION,
            ],
            external: base_external.clone(),
        },
    )?;
    // FUN_1403b58c0's HEAD entry in a room with no enemy, whose kit reads no
    // collision list: from Sora's own model.
    if kit.head_shape.is_none() && config.enemy.is_none() {
        kit.head_shape = data::path_lookup::Library::open(source)
            .ok()
            .and_then(|mut l| {
                l.read(&format!("obj/{}.mdlx", config.player_object_name))
                    .ok()
            })
            .and_then(|bytes| character_kit::head_shape(&bytes));
    }
    timer.mark("Sora's kit");
    let sora_body = kit.body.clone();
    let (sora_target_radius, sora_target_lift) = (kit.target_radius, kit.target_lift);
    let (sora_body_lift, sora_heal_lift) = (kit.body_lift, kit.heal_lift);
    let forms = drive_room::FormSources::new(
        &system,
        &battle,
        &objects,
        weapon_joint,
        &config.player_object_name,
        selection,
        spell_ids,
        config.enemy.is_some(),
        basic_fk,
        sstm,
    )
    .inspect_err(|e| eprintln!("Drive forms unavailable: {e}"))
    .ok()
    .map(|mut f| {
        f.base_external = base_external.into();
        f.system_pax = system_pax.map(Arc::new);
        f.texcommon = texcommon;
        f.prize_pax = prize_pax.map(Arc::new);
        f.prize_tt_pax = prize_tt_pax.map(Arc::new);
        f.prize_po_pax = prize_po_pax.map(Arc::new);
        if let Ok(library) = data::path_lookup::Library::open(source) {
            f.outfits = outfit::catalog(&objects, |path| library.find(path).is_some());
        }
        f
    });
    // The forms' and Revert's names for the command menu.
    let reaction_commands = config.menu.as_ref().and_then(|menu| {
        reaction_command::load(&system, |ids| {
            hud::load_messages_optional(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                ids,
            )
            .map_err(|e| e.to_string())
        })
        .inspect_err(|e| eprintln!("Reaction commands unavailable: {e}"))
        .ok()
    });
    let forms = match (forms, &config.menu) {
        (Some(mut f), Some(menu)) => {
            let mut wanted = f.named_commands();
            wanted.push((0, MENU_MESSAGES[0]));
            wanted.push((0, MENU_MESSAGES[1]));
            wanted.push((0, MENU_MESSAGES[3]));
            wanted.push((0, drive_room::REVERT_LABEL));
            let ids: Vec<u32> = wanted.iter().map(|w| w.1).collect();
            let texts = hud::load_messages_optional(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                &ids,
            )?;
            for ((cmd, id), text) in wanted.into_iter().zip(texts) {
                let text = text.unwrap_or_default();
                match id {
                    drive_room::REVERT_LABEL => f.revert_label = text,
                    i if i == MENU_MESSAGES[3] && cmd == 0 => f.drive_label = text,
                    i if i == MENU_MESSAGES[0] && cmd == 0 => f.attack_label = text,
                    i if i == MENU_MESSAGES[1] && cmd == 0 => f.magic_label = text,
                    _ => {
                        f.names.insert(cmd, text);
                    }
                }
            }
            // The level-up panels' names (item table +8) and sys texts.
            let table = data::item_table::read(bar_entry(&system, b"item")?)?;
            let mut items: Vec<u16> = drive_room::FORM_ITEMS.to_vec();
            items.extend(player::forms::GROWTH_ITEMS.iter().flatten());
            items.extend(f.fmlv.iter().map(|r| r.ability).filter(|&a| a != 0));
            // Sora's level rows and bonus levels teach abilities (types
            // 0x12..=0x14): their names are panel lines.
            items.extend(
                table
                    .iter()
                    .filter(|r| (0x12..=0x14).contains(&r.kind))
                    .map(|r| r.id),
            );
            items.sort_unstable();
            items.dedup();
            let rows: Vec<_> = items
                .iter()
                .filter_map(|id| table.iter().find(|r| r.id == *id))
                .collect();
            let mut ids: Vec<u32> = rows.iter().map(|r| r.name as u32).collect();
            ids.extend([0x43f2, 0x51f]);
            ids.extend(level_growth::STAT_MESSAGES);
            ids.extend(level_growth::BONUS_MESSAGES);
            ids.extend(level_growth::NAME_MESSAGES);
            let texts = hud::load_messages_optional(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                &ids,
            )?;
            for (r, text) in rows.iter().zip(&texts) {
                if let Some(t) = text {
                    f.item_names.insert(r.id, t.clone());
                }
            }
            let n = rows.len();
            f.gauge_up = texts.get(n).cloned().flatten().unwrap_or_default();
            f.sora_title = texts.get(n + 1).cloned().flatten().unwrap_or_default();
            let text = |k: usize| texts.get(k).cloned().flatten().unwrap_or_default();
            for (i, t) in f.growth.stat.iter_mut().enumerate() {
                *t = text(n + 2 + i);
            }
            for (i, t) in f.growth.bonus.iter_mut().enumerate() {
                *t = text(n + 6 + i);
            }
            for (i, t) in f.growth.names.iter_mut().enumerate() {
                *t = text(n + 12 + i);
            }
            Some(f)
        }
        (f, _) => f,
    };
    // The enemy's character id (objentry +0x4c) by its model's name hash:
    // Wisdom and Final Form EXP count defeated Heartless / Nobodies.
    timer.mark("forms and party");
    let enemy_object = config.enemy.as_ref().and_then(|e| {
        objects.iter().find(|o| {
            let name = format!("obj/{}.mdlx", String::from_utf8_lossy(&o.model_name));
            data::path_lookup::md5(name.as_bytes()) == e.model.name_hash
        })
    });
    let enemy_character = enemy_object.map_or(0, |o| o.character);
    let enemy_weight = enemy_object.map_or(100., |o| o.weight());

    let room = match (room, early_area, area_job) {
        (Some(room), ..) => room,
        (None, Some((room, src, loaded)), _) => {
            area_load = Some((src, loaded));
            room
        }
        (None, None, Some(job)) => {
            let (room, src, loaded) = job.join().map_err(|_| "area load thread panicked")??;
            area_load = Some((src, loaded));
            room
        }
        (None, None, None) => return Err("no room loaded".into()),
    };
    // Floors must carry partyStand and walls partyCollide (public labels).
    let triangles = TriangleWorld::new(
        room.collision_triangles
            .iter()
            .filter(|t| t.surface_flags & (PARTY_STAND | PARTY_COLLIDE) != 0)
            .map(|t| {
                (
                    t.corners.map(|v| v.to_array()),
                    t.surface_flags & PARTY_STAND != 0,
                    t.surface_flags & PARTY_COLLIDE != 0,
                )
            }),
        FLOOR_MIN_NORMAL_Y,
    );
    let (floors, walls) = triangles.counts();
    let world = match &mut area_load {
        Some((_, a)) => RoomWorld::Map(MapWorld::new(a.take_collision())),
        None => RoomWorld::Triangles(triangles),
    };
    let mut flag_counts: HashMap<u32, usize> = HashMap::new();
    for t in &room.collision_triangles {
        *flag_counts.entry(t.surface_flags).or_default() += 1;
    }
    let flag_counts: HashMap<String, usize> = flag_counts
        .into_iter()
        .map(|(f, n)| (format!("{f:#x}"), n))
        .collect();
    let low = room
        .frame_points
        .iter()
        .fold(Vec3::splat(f32::MAX), |a, &b| a.min(b));
    let high = room
        .frame_points
        .iter()
        .fold(Vec3::splat(f32::MIN), |a, &b| a.max(b));
    let levels = floor_levels(&room.collision_triangles);
    let weapon_points: Vec<Vec3> = kit.weapon.poses[0]
        .position_bits
        .iter()
        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
        .collect();
    let weapon_bounds = [
        weapon_points
            .iter()
            .fold(Vec3::splat(f32::MAX), |a, &b| a.min(b))
            .to_array(),
        weapon_points
            .iter()
            .fold(Vec3::splat(f32::MIN), |a, &b| a.max(b))
            .to_array(),
    ];
    let idle_clip = kit
        .actions
        .iter()
        .find(|(a, _)| *a == (Action::Idle, true))
        .map_or(0, |a| a.1);
    let idle_hand = kit.clip_poses[idle_clip].weapon[0].to_cols_array();
    let weapon_root = kit.weapon.poses[0].matrix_bits[0].map(f32::from_bits);
    let [sx, sy, sz] = match (config.spawn, &area_load) {
        (placed, Some((_, a))) => placed.unwrap_or(a.player.0.to_array()),
        (Some(spawn), None) => spawn,
        // Default: the walkable level with the most floor area.
        (None, None) => levels.first().map(|l| l.1).ok_or("no walkable floor")?,
    };
    // An area places Sora at the entrance's authored point without a
    // ground snap (FUN_1403b3200); the first physics frames settle him.
    let (spawn, yaw) = match &area_load {
        Some((_, a)) => (
            config.spawn.map_or(a.player.0, Vec3::from_array),
            config.spawn_yaw.unwrap_or(a.player.1),
        ),
        None => {
            let ground_height = world
                .floor(sx, sz, sy)
                .ok_or("no walkable collision floor below the spawn point")?;
            (Vec3::new(sx, ground_height, sz), 0.)
        }
    };
    let summary = serde_json::json!({"event":"admission","source_qualification":"quarantined_unqualified",
        "params":{"walk_speed":params.walk_speed,"run_speed":params.run_speed,"jump_height":params.jump_height,
            "turn_speed":params.turn_speed,"fall_max":params.fall_max,"gravity":actor_physics::G,"run_magnitude":WALK_THRESHOLD,
            "prty_index":prty_index,"prty_offset":prty_offset,"land_inertia":params.land_inertia,"land_drag":params.land_drag,"sstm":format!("{sstm:?}")},
        "test_room_choices":{"step_height":STEP_HEIGHT,
            "body_radius":BODY_RADIUS,"body_height":BODY_HEIGHT,"floor_min_normal_y":FLOOR_MIN_NORMAL_Y,
            "blend_ticks":"per action (player::blend_for, PTYA +0x38 after attacks)","clock":"fixed 60 Hz, one motion tick per update"},
        "ptya":{"records":kit.set.iter().map(|e| serde_json::json!({"id":e.id,"kind":e.kind,"alternate":e.sub,"combo_offset":e.combo_offset,"flag":e.flag,"motion_id":e.motion_id,"ability":e.ability,"floats":e.float_bits.map(f32::from_bits)})).collect::<Vec<_>>(),
            "legacy_combo_ids":[&config.ground_combo_ids,&config.air_combo_ids]},
        "motions":kit.summary["motions"],"collision":{"floors":floors,"walls":walls,"surface_flags":flag_counts,"bounds":[low.to_array(),high.to_array()],
            "largest_levels":levels.iter().take(8).map(|(area,p)| serde_json::json!({"area":area,"point":p})).collect::<Vec<_>>()},
        "spawn":spawn.to_array(),"pose_evaluator":if basic_fk {"basic public FK (T053)"} else {"motion_eval IK/constraints (T057)"},
        "evaluation_totals":kit.summary["evaluation_totals"],"weapon_joint":weapon_joint,"objentry_joint":objentry_joint,"weapon_bounds":weapon_bounds,"idle_hand_matrix":idle_hand,"weapon_root_matrix":weapon_root,"weapon_bones":kit.weapon.skinning.bones.len(),"object_candidates":object_candidates,
        "object_count":objects.len(),
        "missing":["scale channels","up-vector/path/camera constraint types","limiter damping","root rotation","weapon constraint motion","hit detection","enemies","measured installed timing"],
        "inferred_rules":["direction constraints aim local +X","two-joint IK bends the middle joint about local Z","expression list/condition semantics","Hermite tangents scaled by key span"],
        "gameplay_verified":false});
    timer.mark("room join and collision");
    let mut banks = Banks::default();
    for b in &config.sounds {
        let l = &b.locator;
        banks.insert(sound::load_bank(
            source,
            &l.index,
            l.ordinal,
            l.name_hash,
            b.replacement.as_deref(),
        )?)?;
    }
    // Sora's battle voices: `voice/us/battle/<world>0_sora.win32.scd` (the
    // arena counts as Twilight Town [I]) and 00battle `vtbl`.
    let voice_world = config
        .area
        .as_ref()
        .map_or("tt".to_owned(), |a| a.world.clone());
    timer.mark("sound banks");
    let voices = data::path_lookup::Library::open(source)
        .ok()
        .and_then(|mut library| {
            library
                .read(&format!("voice/us/battle/{voice_world}0_sora.win32.scd"))
                .ok()
        })
        .and_then(|bytes| banks.insert(bytes).ok())
        .and_then(|bank| drive_room::Voices::read(bar_entry(&battle, b"vtbl").ok()?, bank));
    // The second resident bank, `se/se999` (bank 999, loaded at boot with
    // se000; fieldsfx-01): the growth motions' sounds (Aerial Dodge's
    // 999019), the spells' and Drive forms' effect sounds.
    match data::path_lookup::Library::open(source)
        .map_err(|e| e.to_string())
        .and_then(|mut library| {
            library
                .read("se/se999.win32.scd")
                .map_err(|e| e.to_string())
        })
        .and_then(|bytes| banks.insert(bytes).map_err(|e| e.to_string()))
    {
        Ok(number) if number != 999 => eprintln!("se/se999 registered as bank {number}"),
        Ok(_) => {}
        Err(error) => eprintln!("se/se999 not registered: {error}"),
    }
    // Footsteps: the world's step banks, read on their own thread since
    // the start (`read_footsteps`), registered here.
    let step_info = footsteps_job
        .and_then(|job| job.join().ok().flatten())
        .filter(|_| area_load.is_some())
        .map(|(world, info, read)| {
            for (bank, bytes) in read {
                match bytes {
                    Ok(bank_bytes) => {
                        if let Err(error) = banks.insert(bank_bytes) {
                            eprintln!("Sound bank {bank} not registered: {error}");
                        }
                    }
                    Err(error) => eprintln!("Sound bank {bank} not read: {error}"),
                }
            }
            (world, info)
        });
    timer.mark("voices and footsteps");
    let npc = match &config.npc {
        Some(n) => Some(load_npc(source, base, &config, n)?),
        None => None,
    };
    timer.mark("NPC");
    // Read on their own thread since the start (`read_effect_sources`);
    // the enemies' banks register here, in the order they did before.
    let effects = match effects_job {
        Some(job) => {
            let (mut sources, enemy_bank_bytes) = job.join().expect("effect sources thread")?;
            for (key, bank, voice) in enemy_bank_bytes {
                if let Some(bytes) = bank
                    && let Ok(number) = banks.insert(bytes)
                {
                    if key == PLAYER_OBJECT {
                        eprintln!("Sora's object sound bank: {number}");
                    }
                    sources.enemy_banks.insert(key, number);
                }
                if let Some(bytes) = voice
                    && let Ok(number) = banks.insert(bytes)
                {
                    sources.enemy_voices.insert(key, number);
                }
            }
            Some(sources)
        }
        None => None,
    };
    timer.mark("effect sources");
    let (camp, journal, music) = background.join().expect("camp and music thread")?;
    timer.mark("camp, journal and music (on their own thread)");
    let magic_src = magic_src.map(|mut m| {
        m.target_lift = sora_target_lift;
        m.body_lift = sora_body_lift;
        m.heal_lift = sora_heal_lift;
        m
    });
    // The spells' names for the Magic submenu (cmd +8 message ids).
    let magic_src = match (magic_src, &config.menu) {
        (Some(mut m), Some(menu)) => {
            let mut wanted: Vec<(u16, u32)> = m
                .records
                .iter()
                .filter_map(|r| m.commands.get(&r.command).map(|c| (r.command, c.name)))
                .collect();
            // The party list's names (message 0x851e + the character id).
            wanted.extend((0..3).map(|i| (magic_room::MEMBER_NAMES + i, 0x51f + i as u32)));
            // The item commands (execute 3) for the Items submenu, and
            // command 0's name for an empty shortcut.
            wanted.extend(
                m.commands
                    .values()
                    .filter(|c| c.execute == 3 || c.id == 0)
                    .map(|c| (c.id, c.name)),
            );
            let ids: Vec<u32> = wanted.iter().map(|w| w.1).collect();
            let texts = hud::load_messages_optional(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                &ids,
            )?;
            for ((cmd, _), text) in wanted.into_iter().zip(texts) {
                if let Some(t) = text {
                    m.names.insert(cmd, t);
                }
            }
            Some(m)
        }
        (m, _) => m,
    };
    // The second deck's tables (00battle sumn / limt, 03system cmd and
    // item) and its labels.
    let second_deck = match &config.menu {
        Some(menu) => match second_deck::load(&battle, &system) {
            Ok(mut d) => {
                let wanted = d.wanted_names();
                let ids: Vec<u32> = wanted.iter().map(|w| w.1).collect();
                let texts = hud::load_messages_optional(
                    source,
                    &menu.messages.index,
                    menu.messages.ordinal,
                    menu.messages.name_hash,
                    &ids,
                )?;
                for ((cmd, _), text) in wanted.into_iter().zip(texts) {
                    if let Some(t) = text {
                        d.names.insert(cmd, t);
                    }
                }
                Some(d)
            }
            Err(e) => {
                eprintln!("second command deck tables: {e}");
                None
            }
        },
        None => None,
    };
    // The summons: the `sumn` rows and the SSTM record (03system pref).
    let summons = second_deck.as_ref().and_then(|d| {
        let pref = bar_entry(&system, b"pref").ok()?;
        let sstm = bar_entry(pref, b"sstm").ok()?;
        let at = u32::from_le_bytes(sstm.get(4..8)?.try_into().ok()?) as usize;
        summon::Source::new(d.summons.clone(), sstm.get(at..)?)
    });
    timer.mark("menu names and second deck");
    let enemy = match &config.enemy {
        Some(e) => Some(load_enemy(
            source,
            base,
            e,
            &battle,
            &kit.clip_poses,
            sora_body,
            sora_target_radius,
        )?),
        None => None,
    };
    timer.mark("enemy");
    let area_talk = match (&area_load, &config.menu) {
        (Some((src, area)), Some(menu)) => {
            let loc = |name: &str| src.locate(name).ok_or(format!("{name} is not installed"));
            let (fi, fm) = (loc("msg/us/fontinfo.bar")?, loc("msg/us/fontimage.bar")?);
            let code = ::area::progress::WORLDS[area.world as usize];
            let wm = loc(&format!("msg/us/{code}.bar"))?;
            let sheet = hud::load_window_sheet(
                source,
                (fi.0.as_str(), fi.1, fi.2),
                (wm.0.as_str(), wm.1, wm.2),
            )?;
            let font = hud::load_font(
                source,
                (fm.0.as_str(), fm.1, fm.2),
                (fi.0.as_str(), fi.1, fi.2),
                b"evt\0",
            )?;
            let system = read_archive(source, &config.system)?;
            let colour = hud::ftst_colour(
                &system,
                visual::dialogue::WINDOW_COLOUR_ID,
                area.world as usize,
            )?;
            let palette = hud::ftst_palette(&system, area.world as usize)?;
            let label = hud::load_messages(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                &[TALK_LABEL],
            )?
            .remove(0);
            Some(AreaTalk {
                sheet,
                font,
                colour,
                palette,
                label,
            })
        }
        _ => None,
    };
    timer.mark("area talk");
    let keyblades = bar_entry(&system, b"went")
        .and_then(|went| {
            crate::keyblade_board::Keyblades::read(
                went,
                bar_entry(&system, b"item")?,
                &objects,
                &config.player_object_name,
            )
        })
        .unwrap_or_else(|e| {
            eprintln!("Keyblade models not read: {e}");
            Default::default()
        });
    eprintln!(
        "Equipped Keyblade {KINGDOM_KEY:#x} model: {:?} (room weapon {}), motions {:?}",
        keyblades.model(KINGDOM_KEY),
        config.object_model_name,
        keyblades
            .model(KINGDOM_KEY)
            .and_then(|m| keyblades.animation(m)),
    );
    let board_motion = config.weapon_motion_set.as_ref().and_then(|set| {
        let selection = motion::MotionSetSelection {
            index: set.index.clone(),
            ordinal: set.ordinal,
            name_hash: set.name_hash,
            battle: true,
            has_weapon: true,
        };
        motion::read_motion_ids(source, &selection, &[0])
            .inspect_err(|e| eprintln!("Keyblade idle motion: {e}"))
            .ok()?
            .pop()
    });
    timer.mark("Keyblades and board");
    // The game-over sequence (obj/GAMEOVER.mset, pause.2ld, the death event).
    let game_over = {
        let joint = objects
            .iter()
            .find(|o| o.model_name == b"P_EX100")
            .map_or(1, |o| o.weapon_joint);
        match data::path_lookup::Library::open(source)
            .map_err(|e| e.to_string())
            .and_then(|mut library| {
                game_over::Source::load(source, &mut library, joint).map_err(|e| e.to_string())
            }) {
            Ok(g) => Some(g),
            Err(e) => {
                eprintln!("Game over assets unavailable: {e}");
                None
            }
        }
    };
    // The room Keyblade's attack spheres (obj/<model>.mdlx), for the map test.
    timer.mark("game over");
    let wall_blade = keyblades
        .model(KINGDOM_KEY)
        .and_then(|name| {
            let mut library = data::path_lookup::Library::open(source).ok()?;
            let found = library.find(&format!("obj/{name}.mdlx"))?;
            Some(character_kit::blade_spheres(
                &library.read_found(&found).ok()?,
            ))
        })
        .unwrap_or_default();
    timer.mark("music and the rest");
    let mut menu_friends = Vec::new();
    let party = match party_thread {
        Some(thread) => {
            let (loaded, friends) = thread.join().expect("party thread");
            let mut kinds = Vec::new();
            if let Ok(mut library) = data::path_lookup::Library::open(source) {
                for (result, friend) in loaded.into_iter().zip(friends) {
                    let (mut k, member) = match result {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("{e}");
                            continue;
                        }
                    };
                    // The weapon's own sound bank (FUN_1403dadf0's swap); one
                    // whose number is already held is not replaced.
                    if let Some(bytes) = k.weapon_bank_bytes.take()
                        && let Ok(number) = data::scd::read(&bytes).map(|b| b.number)
                    {
                        if !banks.numbers().contains(&number) {
                            let _ = banks.insert(bytes);
                        }
                        k.weapon_bank = Some(number);
                    }
                    // The body's own bank: its motions' trigger-8 sounds.
                    if let Some(bytes) = k.body_bank_bytes.take()
                        && let Ok(number) = data::scd::read(&bytes).map(|b| b.number)
                    {
                        if !banks.numbers().contains(&number) {
                            let _ = banks.insert(bytes);
                        }
                        k.body_bank = Some(number);
                    }
                    eprintln!(
                        "party member {} loaded (weapon sound bank {:?}, body sound bank {:?})",
                        k.name, k.weapon_bank, k.body_bank
                    );
                    // The member's battle voices: the same vtbl rows and
                    // `voice/us/battle/<world>0_<name>` (the exe's `%s%d_%s`,
                    // names by character id).
                    let who = member.voice;
                    k.voices = library
                        .read(&format!("voice/us/battle/{voice_world}0_{who}.win32.scd"))
                        .or_else(|_| {
                            library
                                .read(&format!("voice/us/battle/{}0_{who}.win32.scd", member.home))
                        })
                        .ok()
                        .and_then(|bytes| banks.insert(bytes).ok())
                        .and_then(|bank| {
                            drive_room::Voices::read(bar_entry(&battle, b"vtbl").ok()?, bank)
                        });
                    kinds.push(std::sync::Arc::new(k));
                    // The camp model goes with the member it was read for.
                    menu_friends.push(friend);
                }
            }
            kinds
        }
        None => Vec::new(),
    };
    timer.mark("party");
    Ok(Loaded {
        atkp: bar_entry(&battle, b"atkp")?.to_vec(),
        wall_blade,
        vibration: vibration_library(&battle),
        board_motion,
        keyblades,
        weapon_model: config.object_model_name.clone(),
        room,
        arena_mesh,
        area_talk,
        stay: config.area.as_ref().is_some_and(|a| a.stay),
        arrival: config.area.as_ref().map_or(0, |a| a.arrival),
        params,
        sstm,
        abilities: ability_source,
        magic: magic_src,
        second_deck,
        summons,
        party_limits: std::mem::take(&mut limit_source),
        items: item_room::load(&system).ok(),
        party,
        menu_friends,
        item_rows: data::item_table::read(bar_entry(&system, b"item").unwrap_or(&[]))
            .unwrap_or_default(),
        party_reload: config.enemy.as_ref().map(|_| party_room::ReloadSource {
            source: source.clone(),
            system: system.clone(),
            battle: battle.clone(),
            objects: objects.clone(),
            items: data::item_table::read(bar_entry(&system, b"item").unwrap_or(&[]))
                .unwrap_or_default(),
        }),
        forms,
        reaction_commands,
        sora_weight,
        enemy_character,
        enemy_weight,
        fmab,
        voices,
        step_info,
        kit,
        spawn,
        yaw,
        world,
        area: area_load,
        summary,
        hud,
        enemy,
        banks,
        effects,
        npc,
        camp,
        journal,
        game_over,
        language: match (&config.camp, &config.menu) {
            (Some(camp), Some(menu)) => Some(settings_room::LanguageSources {
                camp: camp.clone(),
                menu: menu.clone(),
                journal: config.journal.clone(),
                battle: config.battle.clone(),
                system: config.system.clone(),
            }),
            _ => None,
        },
        music,
    })
}

/// Shadow (or another enemy) for the test room: model, direct-slot clips,
/// HIT spheres, the Keyblade's attack spheres and the ATKP/ENMP/LVPM/LVUP
/// rows the damage routine reads.
pub fn load_enemy(
    source: &ProbeSource,
    base: &Path,
    config: &EnemyConfig,
    battle: &[u8],
    clip_poses: &[ClipPoses],
    sora_body: Vec<(usize, Vec3, f32, bool)>,
    sora_target_radius: f32,
) -> Result<EnemySource, Box<dyn std::error::Error>> {
    use data::battle_tables;
    let mut models =
        model_inspection::read_selected_models(source, &base.join(&config.model_selection))?;
    if models.len() != 1 {
        return Err("enemy selection requires exactly one model".into());
    }
    let mut model = models.remove(0);
    model.merge_parts_by_texture();
    let collision_archive = read_archive(source, &config.model)?;
    let collision_bytes = bar_entry_typed(&collision_archive, 23)?;
    let collision = object_collision::read(collision_bytes)?;
    let groups = object_collision::default_groups(collision_bytes)?;
    let obj_shapes: Vec<_> = collision
        .iter()
        .filter(|c| c.kind == 1 && groups >> (c.group & 31) & 1 != 0)
        .copied()
        .collect();
    // FUN_1403d7520: Sora's TARGET radius plus the target's own shape
    // radius (FUN_1403be0f0) [I: the enemy's TARGET entry].
    let target_reach = sora_target_radius
        + collision
            .iter()
            .find(|c| c.kind == object_collision::TARGET)
            .map_or(0., |c| c.radius as f32);
    let mut claws: HashMap<u8, Vec<(usize, Vec3, f32)>> = HashMap::new();
    for e in collision
        .iter()
        .filter(|e| e.kind == object_collision::ATTACK && e.bone >= 0)
    {
        claws.entry(e.group).or_default().push((
            e.bone as usize,
            Vec3::new(
                e.position[0] as f32,
                e.position[1] as f32,
                e.position[2] as f32,
            ),
            e.radius as f32,
        ));
    }
    let body: Vec<_> = collision
        .iter()
        .filter(|e| e.kind == object_collision::HIT && e.group == 0 && e.bone >= 0)
        .map(|e| {
            (
                e.bone as usize,
                Vec3::new(
                    e.position[0] as f32,
                    e.position[1] as f32,
                    e.position[2] as f32,
                ),
                e.radius as f32,
                matches!(e.argument, 0 | 2 | 3 | 4 | 5),
            )
        })
        .collect();
    // TARGET entries on bones: what the attack chooser and the automatic
    // target measure (FUN_1403bdac0 / FUN_1403be4b0).
    let targets: Vec<_> = collision
        .iter()
        .filter(|e| e.kind == object_collision::TARGET && e.bone >= 0)
        .map(|e| {
            (
                e.bone as usize,
                Vec3::new(
                    e.position[0] as f32,
                    e.position[1] as f32,
                    e.position[2] as f32,
                ),
                e.radius as f32,
                e.height as f32,
            )
        })
        .collect();
    let weapon_collision = object_collision::read(bar_entry_typed(
        &read_archive(source, &config.weapon_model)?,
        23,
    )?)?;
    let mut blade: HashMap<u8, Vec<(Vec3, f32)>> = HashMap::new();
    for e in weapon_collision
        .iter()
        .filter(|e| e.kind == object_collision::ATTACK && e.bone == 2)
    {
        blade.entry(e.group).or_default().push((
            Vec3::new(
                e.position[0] as f32,
                e.position[1] as f32,
                e.position[2] as f32,
            ),
            e.radius as f32,
        ));
    }
    let slots = shadow::motion::ALL;
    let selected = motion::read_slots(
        source,
        &config.motion_set.index,
        config.motion_set.ordinal,
        config.motion_set.name_hash,
        &slots,
    )?;
    let mut clips = HashMap::new();
    for sel in &selected {
        let (clip, key_start) = clip_for(sel)?;
        let mut frames = Vec::new();
        let mut bones = Vec::new();
        let mut root = Vec::new();
        let windows: Vec<(u32, u32, u16, u8)> = sel
            .triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .filter(|r| r.trigger == 10 && r.parameters.len() >= 2)
            .map(|r| {
                (
                    r.start_frame.max(0) as u32,
                    if r.end_frame < 0 {
                        clip.end
                    } else {
                        r.end_frame as u32
                    },
                    r.parameters[0] as u16,
                    r.parameters[1] as u8,
                )
            })
            .collect();
        // The bones of the HIT shapes, the claws and the TARGET shapes (the
        // lock-on and the party's spells read the last).
        let mut bone_list: Vec<usize> = body
            .iter()
            .map(|b| b.0)
            .chain(claws.values().flatten().map(|c| c.0))
            .chain(targets.iter().map(|t| t.0))
            .collect();
        bone_list.sort_unstable();
        bone_list.dedup();
        for offset in 0..=clip.end {
            let (pose, evaluated) = model
                .skinning
                .sample_evaluated(&sel.motion, (key_start + offset) as f32)?;
            let r = Vec3::from_array(evaluated.root_translation);
            root.push(r);
            frames.push(
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)) - r)
                    .collect(),
            );
            bones.push(
                bone_list
                    .iter()
                    .filter_map(|&b| {
                        let m = pose.matrix_bits.get(b)?;
                        let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
                        m.w_axis -= r.extend(0.);
                        Some((b, m))
                    })
                    .collect(),
            );
        }
        clips.insert(
            sel.slot,
            EnemyClip {
                frames,
                bones,
                root,
                loop_start: clip.loop_start,
                windows,
                sounds: sound_triggers(sel, -1),
            },
        );
    }
    let atkp = bar_entry(battle, b"atkp")?;
    let mut steps = HashMap::new();
    let mut hit_sounds = HashMap::new();
    let mut hit_effects = HashMap::new();
    let mut rows = HashMap::new();
    for (_, _, id, _) in clip_poses.iter().flat_map(|c| &c.hits) {
        let all = battle_tables::attack_steps(atkp, *id)?;
        let a = all[0];
        steps.insert((*id, 0), all);
        rows.insert(*id, a);
        hit_sounds.insert(*id, a.hit_sound);
        hit_effects.insert(*id, (a.hit_effect, a.hit_effect_random));
    }
    for (_, _, id, _) in clips.values().flat_map(|c: &EnemyClip| &c.windows) {
        let all = battle_tables::attack_steps(atkp, *id)?;
        let a = all[0];
        steps.insert((*id, 0), all);
        hit_sounds.insert(*id, a.hit_sound);
        rows.insert(*id, a);
    }
    let enemy = battle_tables::enemy(bar_entry(battle, b"enmp")?, config.enmp_id)?;
    let level = if enemy.level == 0 {
        config.battle_level
    } else {
        enemy.level
    };
    let row = battle_tables::enemy_level(bar_entry(battle, b"lvpm")?, level)?;
    let stats = combat::TargetStats::enemy(
        enemy.hp_percent,
        enemy.damage_cap,
        enemy.damage_min,
        enemy.weakness,
        row.hp,
        row.defense,
    );
    // Sora at level 1: LVUP row + PLRP (id 0, char 1, Str byte 6); the
    // equipment's stat rows are added by `Game::refresh_gear`.
    let lv = battle_tables::player_level(bar_entry(battle, b"lvup")?, 1, 1)?;
    let plrp = bar_entry(battle, b"plrp")?;
    let plrp_str = plrp.get(8 + 6).copied().unwrap_or(0) as i32;
    let plrp_mag = plrp.get(8 + 7).copied().unwrap_or(0) as i32;
    let sora = combat::AttackerStats {
        strength: lv.strength as i32 + plrp_str,
        magic: lv.magic as i32 + plrp_mag,
        max: 99999,
        min: 1,
        ..combat::AttackerStats::default()
    };
    // Enemy as attacker: LVPM Str with its max/min clamps; Sora as target:
    // LVUP + PLRP defence, player clamps 99999/1, weaknesses 100.
    let shadow_attacker = combat::AttackerStats {
        strength: row.strength as i32,
        magic: row.strength as i32,
        max: row.max_strength as i32,
        min: row.min_strength as i32,
        ..combat::AttackerStats::default()
    };
    let plrp_hp = plrp.get(8 + 3).copied().unwrap_or(20) as i32;
    let plrp_def = plrp.get(8 + 8).copied().unwrap_or(0) as i32;
    let sora_target = combat::TargetStats {
        max_hp: plrp_hp,
        defense: lv.defense as i32 + plrp_def,
        cap: 99999,
        min: 1,
        weakness: [100; 7],
    };
    // The Shadow's AI dead act scatters przt 2 (ai-01); enmp +0x58 is 0.
    let prize_id = if enemy.prize != 0 { enemy.prize } else { 2 };
    let prize = battle_tables::prize(bar_entry(battle, b"przt")?, prize_id)?;
    let lvup_all = bar_entry(battle, b"lvup")?;
    let sora_levels = (1..=99)
        .map(|l| battle_tables::player_level(lvup_all, 1, l))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(EnemySource {
        sora_target_radius,
        battle_level: config.battle_level,
        exp: (enemy.exp, row.exp),
        prize,
        sora_levels,
        model,
        clips: EnemyClips(clips),
        body,
        targets,
        blade,
        steps,
        atkp: atkp.to_vec(),
        difficulty: match config.difficulty {
            0 => combat::Difficulty::Beginner,
            2 => combat::Difficulty::Proud,
            3 => combat::Difficulty::Critical,
            _ => combat::Difficulty::Standard,
        },
        sora,
        stats,
        offset: Vec3::from_array(config.offset),
        claws,
        shadow_attacker,
        sora_target,
        sora_body,
        target_reach,
        hit_sounds,
        hit_effects,
        rows,
        obj_shapes,
    })
}

/// The single BAR entry of a type.
pub fn bar_entry_typed(bytes: &[u8], kind: u16) -> Result<&[u8], Box<dyn std::error::Error>> {
    let table = bar::read_bar(bytes)?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == kind && e.offset > 0 && e.size > 0)
        .ok_or("BAR entry type absent")?;
    bytes
        .get(e.offset as usize..e.offset as usize + e.size as usize)
        .ok_or_else(|| "BAR entry exceeds archive".into())
}

#[derive(Resource)]
pub struct Startup {
    pub room: Option<LoadedRoom>,
    pub arena_mesh: Option<visual::room::ArenaMesh>,
    pub actor: Option<model_inspection::InspectionModel>,
    pub weapon: Option<model_inspection::InspectionModel>,
    pub hud: Option<HudSource>,
    pub enemy_model: Option<model_inspection::InspectionModel>,
    pub effect_atlas: Option<visual::effects::Atlas>,
    pub npc_model: Option<model_inspection::InspectionModel>,
    pub menu_friends: Vec<Option<menu_friend::MenuFriend>>,
}

/// Each joint's matrix, the first `count`.
pub fn world_matrices(joints: &[data::motion_eval::World], count: usize) -> Vec<Mat4> {
    joints
        .iter()
        .take(count)
        .map(|w| Mat4::from_cols_array_2d(&w.matrix()))
        .collect()
}

/// Spawns Sora's body parts under `root` at `idle`'s first frame: skinned
/// on the GPU (visual::skin) when every vertex follows one bone and the
/// clip gives a matrix per bone, else posed at `pose`. Returns whether it is
/// skinned, and each part's vertex list.
#[allow(clippy::too_many_arguments)]
pub fn spawn_sora_body(
    commands: &mut Commands,
    actor: &model_inspection::InspectionModel,
    idle: &ClipPoses,
    pose: &[Vec3],
    root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> (bool, Vec<Vec<u32>>) {
    let rigid = actor.skinning.rigid().filter(|_| visual::skin::enabled());
    let bones = idle.frame_bones(0);
    let spawned = match rigid {
        Some(rigid) if bones.len() == actor.skinning.bones.len() => {
            commands
                .entity(root)
                .insert(visual::skin::SkinPose::new(bones));
            Some(spawn_skinned_model(
                commands, actor, &rigid, root, meshes, materials, images,
            ))
        }
        _ => None,
    };
    let skinned = spawned.is_some();
    let spawned = spawned.unwrap_or_else(|| {
        commands.entity(root).remove::<visual::skin::SkinPose>();
        spawn_model(commands, actor, pose, root, meshes, materials, images)
    });
    let mut part_indices = Vec::new();
    for (ordinal, entity) in spawned {
        part_indices.push(actor.parts[ordinal].indices.clone());
        if let Some(entity) = entity {
            commands.entity(entity).insert(SoraPart(ordinal));
        }
    }
    (skinned, part_indices)
}

/// Spawns one textured mesh per model part under `parent`, in part order.
/// Model textures uploaded once per (texture set, image) and shared by every
/// part and every spawn of the model. `Weak` keeps a dropped set's address
/// from being taken for a new set's.
pub type ModelTextureCache = Vec<(
    std::sync::Weak<data::model_inspection_textures::InspectionTextures>,
    usize,
    Handle<Image>,
)>;
pub static MODEL_TEXTURES: std::sync::Mutex<ModelTextureCache> = std::sync::Mutex::new(Vec::new());

/// The GPU texture of `set`'s image `image` (uploaded on first use).
pub fn model_texture(
    set: &Arc<data::model_inspection_textures::InspectionTextures>,
    image: usize,
    images: &mut Assets<Image>,
) -> Handle<Image> {
    let mut cache = MODEL_TEXTURES.lock().expect("model texture cache");
    cache.retain(|(set, ..)| set.strong_count() > 0);
    if let Some((.., handle)) = cache
        .iter()
        .find(|(s, i, _)| *i == image && s.upgrade().is_some_and(|s| Arc::ptr_eq(&s, set)))
    {
        return handle.clone();
    }
    let level = &set.images[image].levels[0];
    let handle = visual::room::static_rgba_image(
        level.width,
        level.height,
        level.pixels_rgba.clone(),
        images,
    );
    cache.push((Arc::downgrade(set), image, handle.clone()));
    handle
}

pub fn spawn_model(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    pose: &[Vec3],
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Vec<(usize, Option<Entity>)> {
    spawn_parts(
        commands,
        model,
        Parts::Posed(pose),
        parent,
        meshes,
        materials,
        images,
        None,
    )
}

/// `spawn_model` with each corner's own vertex colour (0x80 = 1.0, as the
/// map's chunks take theirs) and each part's blending from its mesh
/// group's header word 0 (`alpha`), the parts of one texture sharing a
/// material only when they blend alike.
#[allow(clippy::too_many_arguments)]
pub fn spawn_model_shaded(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    pose: &[Vec3],
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    alpha: &dyn Fn(u32) -> AlphaMode,
) -> Vec<(usize, Option<Entity>)> {
    let every = |w| Some(alpha(w));
    spawn_parts(
        commands,
        model,
        Parts::Posed(pose),
        parent,
        meshes,
        materials,
        images,
        Some(&every),
    )
}

/// A model skinned on the GPU (visual::skin): every vertex as (bone,
/// coordinates in its space), `Skinning::rigid`'s list. The caller puts a
/// `SkinPose` on `parent`.
pub fn spawn_skinned_model(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    rigid: &[(u16, [f32; 3])],
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Vec<(usize, Option<Entity>)> {
    // The field draws its shadow model under it (visual::actor_shadow).
    if let Some(shadow) = &model.skinning.shadow {
        commands
            .entity(parent)
            .insert(visual::actor_shadow::ShadowCaster::new(shadow.clone()));
    }
    spawn_parts(
        commands,
        model,
        Parts::Skinned(rigid),
        parent,
        meshes,
        materials,
        images,
        None,
    )
}

/// How a model's part meshes hold their vertices.
enum Parts<'a> {
    /// Posed in model space, rewritten as the pose changes.
    Posed(&'a [Vec3]),
    /// In their bones' space, skinned on the GPU.
    Skinned(&'a [(u16, [f32; 3])]),
}

/// A part material's texture and, when shaded, its blending.
type MaterialKey = (Option<AssetId<Image>>, Option<String>);

#[allow(clippy::too_many_arguments)]
fn spawn_parts(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    vertices: Parts,
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    shade: Option<&dyn Fn(u32) -> Option<AlphaMode>>,
) -> Vec<(usize, Option<Entity>)> {
    let mut spawned = Vec::new();
    // Parts with the same texture (and, shaded, the same blending) share a
    // material: writes to a model's materials (fades, tints) go to all its
    // parts alike.
    let mut shared: HashMap<MaterialKey, Handle<FogMaterial>> = HashMap::new();
    for (ordinal, part) in model.parts.iter().enumerate() {
        // A shade that answers None leaves the part out of this pass.
        let alpha = match shade {
            Some(f) => match f(part.attributes) {
                Some(a) => Some(a),
                None => {
                    spawned.push((ordinal, None));
                    continue;
                }
            },
            None => None,
        };
        if part.indices.is_empty() {
            spawned.push((ordinal, None));
            continue;
        }
        let mut uvs = vec![[0., 0.]; part.indices.len()];
        let mut texture = None;
        if let Some(set) = &model.textures {
            let route = &model.texture_routes[0].parts[ordinal];
            uvs = route
                .expanded_uv_bits
                .iter()
                .map(|uv| uv.map(f32::from_bits))
                .collect();
            let binding = set
                .bind_hd_or_original(route.environment_ordinal)
                .expect("admitted model binding");
            if let Some(image) = binding.image_index {
                let handle = model_texture(set, image, images);
                // A far level's tile repeats its image (GS REPEAT).
                if uvs.iter().flatten().any(|c| !(0. ..=1.).contains(c))
                    && let Some(mut image) = images.get_mut(&handle)
                {
                    image.sampler = visual::room::repeating_nearest();
                }
                texture = Some(handle);
            }
        }
        let material = shared
            .entry((
                texture.as_ref().map(Handle::id),
                alpha.map(|a| format!("{a:?}")),
            ))
            .or_insert_with(|| {
                materials.add_fogged(StandardMaterial {
                    base_color: Color::WHITE,
                    base_color_texture: texture,
                    unlit: true,
                    cull_mode: None,
                    alpha_mode: alpha.unwrap_or(AlphaMode::Opaque),
                    ..default()
                })
            })
            .clone();
        let colours = match shade {
            Some(_) if part.corner_colours.len() == part.indices.len() => part
                .corner_colours
                .iter()
                .map(|c| c.map(|v| f32::from(v) / 128.))
                .collect(),
            _ => vec![[1.; 4]; part.indices.len()],
        };
        let mesh = match &vertices {
            Parts::Posed(pose) => {
                let positions = part
                    .indices
                    .iter()
                    .map(|&i| pose[i as usize].to_array())
                    .collect();
                visual::room::part_mesh(&part.indices, positions, uvs, colours)
            }
            Parts::Skinned(rigid) => visual::skin::part_mesh(&part.indices, rigid, uvs, colours),
        };
        // FUN_1401bb350: a model's opaque triangles with a vertex alpha over
        // 0x80 write the glow stencil as the map's do (`visual::glow`).
        let mesh = if matches!(alpha, Some(AlphaMode::Opaque | AlphaMode::Mask(_))) {
            let classes: Option<Vec<[f32; 2]>> = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
                Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) => Some(
                    c.iter()
                        .map(|v| [if v[3] > 1. { 1. } else { 0. }, 0.])
                        .collect(),
                ),
                _ => None,
            };
            match classes {
                Some(c) if c.iter().any(|v| v[0] > 0.) => {
                    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, c)
                }
                _ => mesh,
            }
        } else {
            mesh
        };
        let mut entity = commands.spawn((
            ChildOf(parent),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material),
            Transform::default(),
        ));
        if let Parts::Skinned(_) = &vertices {
            entity.insert(visual::skin::SkinnedPart(parent));
        }
        spawned.push((ordinal, Some(entity.id())));
    }
    spawned
}

// Bevy systems take each resource as a parameter.
#[allow(clippy::too_many_arguments)]
/// The room's glow, read at each map load in the exe (FUN_140157bb0 →
/// FUN_140169180 → FUN_1403a5a80).
pub fn area_glow(area: Option<Res<AreaRes>>, mut cameras: Query<&mut visual::glow::Glow>) {
    let Some(area) = area else {
        return;
    };
    let on = area.source.glow(area.current.world, area.current.area);
    for mut glow in &mut cameras {
        if glow.on != on {
            glow.on = on;
        }
    }
}

/// Advances the area-change presentation one tick (FUN_14015f690 /
/// FUN_14015f5f0 with the fade task FUN_140156f10).
pub fn area_tick(area: Option<ResMut<AreaRes>>, hud: Option<ResMut<Hud>>) {
    let Some(mut area) = area else { return };
    // The place name banner lives 120 frames (BILLBOARD_PLACE_M).
    if area.transition.is_none()
        && let Some(b) = area.banner.as_mut()
    {
        b.1 = b.1.saturating_sub(1);
        if b.1 == 0 {
            area.banner = None;
        }
    }
    let AreaRes {
        transition,
        pending,
        ..
    } = &mut *area;
    let Some(t) = transition.as_mut() else { return };
    let seq = hud
        .as_ref()
        .and_then(|h| h.iris.as_ref())
        .map(|s| &s.sequence);
    match t.stage {
        Stage::Closing => match seq {
            Some(seq) => {
                let p = t
                    .iris
                    .get_or_insert_with(|| sprite_sequence::Player::new(seq, 1));
                p.update(seq, 1.0);
                if p.finished() {
                    t.fade.fade_out(1, false);
                    t.stage = Stage::Black;
                }
            }
            None => {
                t.fade.fade_out(1, false);
                t.stage = Stage::Black;
            }
        },
        Stage::Black => {
            t.fade.update(1.0);
            if t.fade.state == fade::State::Held {
                t.stage = Stage::Loading;
                *pending = Some(t.target);
            }
        }
        Stage::Loading => {}
        Stage::Opening => {
            t.fade.update(1.0);
            let iris_done = match (seq, t.iris.as_mut()) {
                (Some(seq), Some(p)) => {
                    p.update(seq, 1.0);
                    p.finished()
                }
                _ => true,
            };
            if iris_done && t.fade.state == fade::State::Idle {
                *transition = None;
            }
        }
    }
    if let Some(mut h) = hud {
        h.updated = true;
    }
}

/// While an area change loads and fades in, a slow frame advances the
/// simulation by at most two ticks instead of catching up in one jump
/// (the iris and fade would skip frames otherwise).
pub fn transition_time(area: Option<Res<AreaRes>>, mut time: ResMut<Time<Virtual>>) {
    let loading = area.is_some_and(|a| {
        a.transition
            .as_ref()
            .is_some_and(|t| matches!(t.stage, Stage::Loading | Stage::Opening))
    });
    let max = if loading {
        std::time::Duration::from_secs_f64(2. / 60.)
    } else {
        std::time::Duration::from_millis(250)
    };
    if time.max_delta() != max {
        time.set_max_delta(max);
    }
}

/// Frame pacing for the run log: one record per 600 frames (mean, worst
/// and frames over 20 ms) and one per frame slower than 50 ms.
#[derive(Resource)]
pub struct FrameStats {
    pub started: Instant,
    pub first_frame: bool,
    pub frames: u32,
    pub sum: f64,
    pub worst: f64,
    pub slow: u32,
    /// This window's frame times (ms), for its 1% low and 99th percentile.
    pub times: Vec<f64>,
}

pub fn frame_stats(
    time: Res<Time<Real>>,
    mut stats: ResMut<FrameStats>,
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
) {
    if !stats.first_frame {
        stats.first_frame = true;
        let ms = stats.started.elapsed().as_secs_f64() * 1e3;
        eprintln!("First frame {ms:.0} ms after start.");
        game.event(serde_json::json!({"event":"first_frame","ms":ms}));
        return;
    }
    let ms = time.delta_secs_f64() * 1e3;
    let tick = game.tick;
    if ms > 50. {
        let stage = area
            .as_ref()
            .and_then(|a| a.transition.as_ref())
            .map(|t| format!("{:?}", t.stage));
        game.event(serde_json::json!({"event":"hitch","tick":tick,"ms":ms,"transition":stage}));
    }
    stats.frames += 1;
    stats.sum += ms;
    stats.worst = stats.worst.max(ms);
    stats.slow += u32::from(ms > 20.);
    stats.times.push(ms);
    if stats.frames == 600 {
        let mean = stats.sum / 600.;
        // The 1% low (the slowest 1% of frames' mean, as FPS) and the 99th
        // percentile frame time.
        let mut sorted = std::mem::take(&mut stats.times);
        sorted.sort_by(f64::total_cmp);
        let slowest = &sorted[sorted.len() - sorted.len().div_ceil(100)..];
        let low = 1e3 / (slowest.iter().sum::<f64>() / slowest.len() as f64);
        let p99 = sorted[(sorted.len() - 1) * 99 / 100];
        game.event(
            serde_json::json!({"event":"frame_stats","tick":tick,"mean_ms":mean,
            "worst_ms":stats.worst,"over_20ms":stats.slow,"fps":1e3 / mean,
            "low_1pct_fps":low,"p99_ms":p99}),
        );
        stats.frames = 0;
        stats.sum = 0.;
        stats.worst = 0.;
        stats.slow = 0;
    }
}

/// The Keyblade's pose: its own motion while a limit has thrown it
/// (Strike Raid's motion 235), else its holder's clip's at `frame`.
pub fn keyblade_pose(game: &Game, clip: usize, frame: usize) -> Option<Vec<Vec3>> {
    if let Some((slot, tick)) = game.party_limit.as_ref().and_then(|r| r.thrown_motion())
        && slot == usize::from(character_kit::THROWN_MOTION)
        && let Some(t) = game
            .drive
            .as_ref()
            .and_then(|d| d.thrown.get(&player::forms::LIMIT))
    {
        return t.frame(tick);
    }
    game.clip_poses[clip].weapon_frame(0, frame)
}

/// The Keyblade's own pose at the end of this tick, which the next tick's
/// effects anchor at its top (`spell_fx::Frames`). It was kept by `present`,
/// so at frame rates under 60 a tick could read a pose two or more ticks
/// old; kept here, every tick reads its predecessor's, as at 60 FPS.
pub fn keep_weapon_pose(mut game: ResMut<Game>) {
    let Some(&clip) = game.poses.get(&game.sora.player.pose_key()) else {
        return;
    };
    let frame = game.sora.player.motion_frame(&game.clips) as usize;
    if let Some(pose) = keyblade_pose(&game, clip, frame)
        && pose != game.weapon_display
    {
        game.weapon_display = pose;
    }
}

/// Loads the area an exit asked for and swaps the room, the collision, the
/// camera collision and Sora's placement (FUN_140152a90 → FUN_140152be0 →
/// FUN_140152680; the iris presentation is not drawn yet).
#[allow(clippy::too_many_arguments)]
pub fn area_transition(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut game: ResMut<Game>,
    mut rig: ResMut<CameraRig>,
    area: Option<ResMut<AreaRes>>,
    root: Option<Res<SceneRoot>>,
    parts: Query<Entity, With<RoomPart>>,
    hud: Option<Res<Hud>>,
    mut trim: ResMut<visual::low_cost::WorkingSetTrim>,
) {
    let (Some(mut area), Some(root)) = (area, root) else {
        return;
    };
    let Some((world, number, entrance)) = area.pending else {
        return;
    };
    // A door to another world starts a new program instead.
    if game.door_out.is_some() {
        return;
    }
    // The screen stays black until the worker has decoded the area.
    let job = match area.transition.as_mut().map(|t| t.job.take()) {
        Some(Some(job)) if !job.is_finished() => {
            area.transition.as_mut().expect("transition").job = Some(job);
            // Held black: the loading heart's timer runs (loading_screen.rs).
            crate::loading_screen::hold(true);
            return;
        }
        Some(job) => job,
        None => None,
    };
    crate::loading_screen::hold(false);
    area.pending = None;
    let started = Instant::now();
    let mut worker_ms = None;
    let loaded = match job.map(|j| j.join()) {
        Some(Ok(Ok((room, next, fork, ms)))) => {
            area.source.adopt(fork);
            worker_ms = Some(ms);
            Ok((room, next))
        }
        Some(Ok(Err(e))) => Err(e.into()),
        Some(Err(_)) => Err("area load thread panicked".into()),
        None => area.source.load(world, number, entrance, [-1; 3]),
    };
    let (room, mut next) = match loaded {
        Ok(loaded) => loaded,
        Err(e) => {
            area.transition = None;
            eprintln!("Area {world}/{number} entrance {entrance} failed to load: {e}");
            game.event(
                serde_json::json!({"event":"area_error","world":world,"area":number,
                "entrance":entrance,"error":e.to_string()}),
            );
            return;
        }
    };
    let decoded = started.elapsed();
    for part in &parts {
        // (A part's parent may be going in the same pass.)
        commands.entity(part).try_despawn();
    }
    let show = game.show_collision;
    spawn_room(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &room,
        root.0,
        show,
        next.state.setup.bg_mask,
    );
    spawn_bobs(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &next,
        root.0,
        next.state.setup.bg_mask,
    );
    chest::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &next,
        root.0,
    );
    piece::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &next,
        root.0,
    );
    spawn_field_npcs(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &area.source,
        &next,
        root.0,
        0,
    );
    area.rendered = next.npcs.len();
    let collision = next.take_collision();
    // FUN_140172a30 at collision load: the flagged polygons' spot sounds.
    let spot = game
        .step_info
        .as_ref()
        .filter(|(w, _)| *w == next.world)
        .and_then(|(_, i)| i.spot(next.area));
    game.spots = spot_sounds::collect(&collision, spot);
    game.reverb_wet = audio::reverb::PRESET_WET
        * audio::reverb::level(
            game.step_info
                .as_ref()
                .filter(|(w, _)| *w == next.world)
                .map_or(-1, |(_, i)| i.reverb(next.area)),
        );
    game.world = RoomWorld::Map(MapWorld::new(collision));
    game.step_bank = step_room_bank(&game.step_info, next.world, next.area);
    game.ambient = room_ambient(&game.step_info, next.world, next.area);
    game.sound_range =
        audio::spatial::silence_range(room_rate(&game.step_info, next.world, next.area));
    let (position, yaw) = next.player;
    // A new object in the new room; what belongs to Sora stays his.
    let mut fresh = Player::new(position.to_array(), yaw);
    let old = &mut game.sora.player;
    fresh.abilities = std::mem::take(&mut old.abilities);
    fresh.fmab = std::mem::take(&mut old.fmab);
    fresh.mp = old.mp;
    fresh.drive = old.drive;
    fresh.shoot = old.shoot;
    fresh.ceiling_stop = old.ceiling_stop;
    game.sora.player = fresh;
    rig.collision = CameraCollision::new(&room);
    let row = follow_camera::area_row(
        next.state.setup.camera_mode,
        area.source.camera_row_flag(world, number),
    )
    .unwrap_or(rig.camera.mode);
    game.event(
        serde_json::json!({"event":"camera_row","world":world,"area":number,
        "kind":next.state.setup.camera_mode,"radius":row.radius,"fov":row.fov}),
    );
    rig.camera = FollowCamera::new(
        row,
        &camera_input(
            &game.sora.player,
            game.sora.player.position,
            game.params.run_speed,
        ),
    );
    rig.camera.enter_area_kind(next.state.setup.camera_mode);
    rig.previous_position = game.sora.player.position;
    game.event(
        serde_json::json!({"event":"area_load","world":world,"area":number,
        "worker_ms":worker_ms,"main_decode_ms":decoded.as_secs_f64() * 1e3,
        "main_total_ms":started.elapsed().as_secs_f64() * 1e3}),
    );
    game.event(serde_json::json!({"event":"area_enter","world":world,"area":number,
        "entrance":entrance,"programs":next.programs,"bg_mask":format!("{:#x}", next.state.setup.bg_mask),
        "spawn":position.to_array(),"yaw":yaw,
        "save_points":next.save_points.iter().map(|(p, _)| p.to_array()).collect::<Vec<_>>(),
        "bob_models":next.bobs.models.len(),
        "bobs_unread":next.bobs.models.iter().filter(|m| m.is_none()).count(),
        "bob_levels":next.bobs.models.iter().flatten().map(|b| b.far.len() + 1).collect::<Vec<_>>()}));
    area.previous = Some(area.current.area);
    area.visited.insert((next.world, next.area));
    area.music = Some(std::mem::take(&mut next.music));
    area.banner = area
        .source
        .place_name(next.world, next.area)
        .map(|t| (t.clone(), 120));
    area.bg_mask = next.state.setup.bg_mask;
    // FUN_1403ee1d0 at the end of the area loader.
    if let Some(rt) = game.enemy.as_mut() {
        rt.battle_level =
            area.source
                .progress()
                .battle_level(next.state.setup.battle_level, next.world) as u16;
    }
    if next.world_points.contains(&true) {
        let (world, number) = (next.world, next.area);
        area.source.progress_mut().enter_world_point(world, number);
    }
    let tick = game.tick;
    game.save.note_world(next.world, tick);
    // ARD op 0x0f (FUN_1403a24c0 → FUN_1403e31f0) works on the world's row, so
    // a Party swap survives it.
    if next.members.record.is_some()
        && let Some(to) = game.save.party_table.get_mut(next.world as usize)
    {
        *to = game_save::row_with_presets(*to, &next.members.presets);
    }
    party_room::follow_party_table(&mut game, next.world);
    // The Light Cycle's missions spawn its rider as the player (T463).
    let mut members = next.members.clone();
    members.player = player::light_cycle::place_player(
        members.player,
        next.state.setup.missions.iter().map(|m| m.0),
    );
    outfit::enter_place(&mut game, &members);
    enemy::world::set_place(enemy::world::Place {
        world: next.world,
        area: next.area,
        entrance: next.state.entrance,
        programs: next.programs,
    });
    game.colosseum_prize = boss::has_colosseum_prize(&next.state);
    game.struggle_prize = struggle_orbs::has_prize(&next.state);
    game.struggle_orbs.clear();
    game.no_gameover_raised = false;
    area.current = next;
    area.loads += 1;
    // The old place's mission goes with it (FUN_1403a3460); the new place
    // loads its own (FUN_1403a3fa0), as a cup's next round does.
    game.mission = None;
    game.mission_tried = false;
    game.mission_cleared = false;
    game.mission_failed = false;
    // The old area's effects end with it; the new area's start next tick.
    game.fx_clear_map.push(None);
    game.map_fx_pending = true;
    game.cleanups.push(cleanup::Scope::RoomChange);
    party_room::room_loaded(&mut game);
    // FUN_140405630 with spawn reason 0: an object an area load builds while
    // Sora is in a form plays the arrival motion 0x35 and its elements.
    if let Some(form) = game.drive.as_ref().filter(|d| d.active).map(|d| d.form)
        && (1..=6).contains(&form)
    {
        let g = &mut *game;
        g.sora.player.arrive(form, false, &g.clips);
        g.event(serde_json::json!({"event":"form_arrival","tick":tick,"form":form}));
    }
    trim.after_load();
    if let Some(t) = area.transition.as_mut() {
        t.stage = Stage::Opening;
        match t.arrival {
            // FUN_1401561b0: a jump's mode 1 or 2 fades in over 15 with no
            // iris, mode 0 opens at once.
            Some(mode) => {
                t.iris = None;
                // [I] Mode 3 (a task's fade) is played as mode 1.
                t.fade.fade_in(15, mode == 2);
            }
            None => {
                t.iris = hud
                    .as_ref()
                    .and_then(|h| h.iris.as_ref())
                    .map(|s| sprite_sequence::Player::new(&s.sequence, 0));
                t.fade.fade_in(1, false);
            }
        }
    }
}

/// A placed map object and its mesh parts.
#[derive(Component)]
pub struct BobRoot;
#[derive(Component)]
pub struct BobPart {
    pub placement: usize,
    pub ordinal: usize,
    /// The level of a container this part draws at (0 otherwise).
    pub level: u8,
}
/// On a level container's object: the level byte (+0x139).
#[derive(Component)]
pub struct BobLevel {
    pub placement: usize,
    pub level: u8,
}

/// Creates the meshes of an area's map objects (those whose group bit is
/// set draw; the others are hidden and switch with the mask).
pub fn spawn_bobs(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    area: &LoadedArea,
    parent: Entity,
    mask: u64,
) {
    // FUN_1401d0320 for a BOB (model word 1 != 0, object alpha 0x80): every
    // chunk draws in the opaque pass (phase 7) alpha-tested at AREF 0x10
    // (TEST 0x5010d) with no blend; a chunk with word 0 bit 0 draws again
    // in the alpha pass (phase 0xb), additive with bit 27 (ALPHA 0x48),
    // else standard (0x44). Bit 28 (subtractive) is unused by TT. Corners
    // keep their vertex colours (raw / 128).
    let opaque = |_| Some(AlphaMode::Mask(31.5 / 255.));
    let blended = |w: u32| {
        (w & 1 != 0).then_some(if w >> 27 & 1 != 0 {
            AlphaMode::Add
        } else {
            AlphaMode::Blend
        })
    };
    spawn_bobs_passes(
        commands,
        meshes,
        materials,
        images,
        area,
        parent,
        mask,
        &[Some(&opaque), Some(&blended)],
    );
}

/// `spawn_bobs`, with `shade` drawing the objects' parts as
/// [`spawn_model_shaded`] does.
#[allow(clippy::too_many_arguments)]
pub fn spawn_bobs_with(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    area: &LoadedArea,
    parent: Entity,
    mask: u64,
    shade: Option<&dyn Fn(u32) -> AlphaMode>,
) {
    let every = shade.map(|f| move |w| Some(f(w)));
    let pass = every
        .as_ref()
        .map(|f| f as &dyn Fn(u32) -> Option<AlphaMode>);
    spawn_bobs_passes(
        commands,
        meshes,
        materials,
        images,
        area,
        parent,
        mask,
        &[pass],
    );
}

/// The objects' parts, once per pass (`None` draws them plain).
#[allow(clippy::too_many_arguments)]
fn spawn_bobs_passes(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    area: &LoadedArea,
    parent: Entity,
    mask: u64,
    passes: &[Option<&dyn Fn(u32) -> Option<AlphaMode>>],
) {
    for (i, p) in area.bobs.placements.iter().enumerate() {
        let Some(Some(bob)) = area.bobs.models.get(p.model) else {
            continue;
        };
        let bit = p.group;
        let visible = visual::room::chunk_visible(bit, mask);
        let root = commands
            .spawn((
                RoomPart,
                BobRoot,
                BgChunk(bit),
                ChildOf(parent),
                p.transform(),
                if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ))
            .id();
        if !bob.far.is_empty() {
            commands.entity(root).insert(BobLevel {
                placement: i,
                level: 0,
            });
        }
        for level in 0..=bob.far.len() as u8 {
            let bob = bob.level(level);
            let pose: Vec<Vec3> = bob.model.poses[0]
                .position_bits
                .iter()
                .map(|v| Vec3::from_array(v.map(f32::from_bits)))
                .collect();
            let spawned: Vec<_> = passes
                .iter()
                .flat_map(|&shade| {
                    spawn_parts(
                        commands,
                        &bob.model,
                        Parts::Posed(&pose),
                        root,
                        meshes,
                        materials,
                        images,
                        shade,
                    )
                })
                .collect();
            for (ordinal, entity) in spawned {
                if let Some(entity) = entity {
                    commands.entity(entity).insert((
                        RoomPart,
                        BobPart {
                            placement: i,
                            ordinal,
                            level,
                        },
                    ));
                    if level != 0 {
                        commands.entity(entity).insert(Visibility::Hidden);
                    }
                }
            }
        }
    }
}

/// FUN_1401879a0: each level container's object measures the eye's distance
/// from its point every draw, paused too, and shows that level's parts. An
/// object with a motion measures from the motion's root (FUN_14016e790).
pub fn bob_levels(
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    cameras: Query<&GlobalTransform, CameraOnly>,
    mut roots: Query<(&mut BobLevel, &GlobalTransform)>,
    mut parts: Query<(&BobPart, &mut Visibility)>,
) {
    let Some(area) = area else { return };
    // (Before the first tick the camera stands at the origin.)
    let Some(eye) = cameras
        .iter()
        .next()
        .map(GlobalTransform::translation)
        .filter(|_| game.tick != 0)
    else {
        return;
    };
    for (mut root, at) in &mut roots {
        let p = &area.current.bobs.placements[root.placement];
        let Some(Some(bob)) = area.current.bobs.models.get(p.model) else {
            continue;
        };
        let point = (p.motion >= 0)
            .then(|| {
                let anim = bob.anims.get(p.motion as usize)?;
                let tick = (game.tick as f32 + p.start) as usize;
                anim.root(&bob.model, tick)
            })
            .flatten()
            .map_or(at.translation(), |r| at.transform_point(r));
        let d = eye.distance(point);
        let level = visual::scenery::next_level(d, p.levels, root.level);
        if level == root.level {
            continue;
        }
        root.level = level;
        // A level past the end draws the last.
        let shown = level.min(bob.far.len() as u8);
        for (part, mut v) in &mut parts {
            if part.placement == root.placement {
                let want = if part.level == shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *v != want {
                    *v = want;
                }
            }
        }
        let (placement, tick) = (root.placement, game.tick);
        game.event(
            serde_json::json!({"event":"bob_level","tick":tick,"placement":placement,
            "level":level,"d":d,"eye":eye.to_array(),"point":point.to_array()}),
        );
    }
}

/// Plays the map objects' looping motions (one tick per tick, start offset
/// from the record).
pub fn bob_present(
    game: Res<Game>,
    area: Option<Res<AreaRes>>,
    parts: Query<(&BobPart, &Mesh3d, &InheritedVisibility)>,
    added: Query<(), Added<BobPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shown: Local<Option<u64>>,
) {
    let Some(area) = area else { return };
    // The pose changes once per tick; extra frames would re-upload it.
    if *shown == Some(game.tick) && added.is_empty() {
        return;
    }
    *shown = Some(game.tick);
    let mut poses = visual::scenery::PoseCache::default();
    for (part, handle, seen) in &parts {
        let p = &area.current.bobs.placements[part.placement];
        // (Its background group hidden: nothing to upload; the pose reads
        // the motion by time when the group comes back. Off screen still
        // uploads: a moving object's bounds come from its pose.)
        if p.motion < 0 || !seen.get() {
            continue;
        }
        let Some(Some(bob)) = area.current.bobs.models.get(p.model) else {
            continue;
        };
        let level = bob.level(part.level);
        let Some(anim) = level.anims.get(p.motion as usize) else {
            continue;
        };
        if anim.is_empty() {
            continue;
        }
        let tick = (game.tick as f32 + p.start) as usize % anim.len();
        let frame = poses.positions(bob, p, tick, part.level);
        if frame.is_empty() {
            continue;
        }
        let positions = level.model.parts[part.ordinal]
            .indices
            .iter()
            .map(|&i| frame[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

/// Component marking a townsperson's root and its mesh parts.
#[derive(Component)]
pub struct FieldNpcRoot(pub usize);
#[derive(Component)]
pub struct FieldNpcPart {
    pub npc: usize,
    pub ordinal: usize,
}

/// Creates the meshes of an area's townspeople under `parent` (tagged
/// `RoomPart` so an area change removes them).
#[allow(clippy::too_many_arguments)]
pub fn spawn_field_npcs(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    source: &AreaSource,
    area: &LoadedArea,
    parent: Entity,
    from: usize,
) {
    for (i, npc) in area.npcs.iter().enumerate().skip(from) {
        let kind = &source.kinds[npc.kind];
        let root = commands
            .spawn((
                RoomPart,
                FieldNpcRoot(i),
                ChildOf(parent),
                Transform::from_translation(npc.position)
                    .with_rotation(Quat::from_rotation_y(npc.yaw)),
                Visibility::default(),
            ))
            .id();
        for (ordinal, entity) in spawn_model(
            commands,
            &kind.model,
            npc.frame_positions(&kind.anims),
            root,
            meshes,
            materials,
            images,
        ) {
            if let Some(entity) = entity {
                commands
                    .entity(entity)
                    .insert((RoomPart, FieldNpcPart { npc: i, ordinal }));
            }
        }
    }
}

/// The `--npc-tour`'s capture ticks and end.
pub const NPC_TOUR_CAPTURES: [u64; 3] = [25, 45, 90];
pub const NPC_TOUR_END: u64 = 420;

/// One tick of every townsperson, and the choice of whom Talk addresses:
/// the nearest with a script whose reaction sphere holds Sora
/// (FUN_140407de0). Talking NPCs stand still; after a talk they face Sora
/// and wait 60 ticks (rtn after_talk, npc-01 §2.4).
pub fn field_npc_tick(
    mut game: ResMut<Game>,
    area: Option<ResMut<AreaRes>>,
    talk: Option<ResMut<Talk>>,
    mut tour_poses: Local<HashMap<u16, Vec<Vec3>>>,
    mut sora_push: Local<Vec3>,
) {
    let (Some(mut area), Some(mut talk)) = (area, talk) else {
        return;
    };
    let AreaRes {
        source,
        current,
        talk_npc,
        was_talking,
        ..
    } = &mut *area;
    // The `--npc-tour`: at tick 30 Sora is put 30 units from the first
    // townsperson with a talk (else the first), so the push shows and the
    // autoplay's Talk finds someone.
    if game.npc_tour
        && game.tick == 30
        && let Some(n) = current
            .npcs
            .iter()
            .find(|n| n.alive && n.talk != 0 && n.reaction == 0x1f)
            .or_else(|| current.npcs.iter().find(|n| n.alive))
    {
        game.sora.player.position = [n.position.x + 30., n.position.y, n.position.z];
    }
    let sora = Vec3::from_array(game.sora.player.position);
    let talking = talk.active.is_some();
    if *was_talking
        && !talking
        && let Some(i) = *talk_npc
    {
        let anims = &source.kinds[current.npcs[i].kind].anims;
        current.npcs[i].after_talk(anims, sora);
    }
    *was_talking = talking;
    if !talking {
        let mut best: Option<(f32, usize)> = None;
        for (i, n) in current.npcs.iter().enumerate() {
            if !n.alive
                || n.talk == 0
                || n.reaction != 0x1f
                || !current.scripts.contains_key(&n.talk)
            {
                continue;
            }
            if source.kinds[n.kind].target.is_none() {
                continue;
            }
            let d = (n.position + Vec3::Y * REACTION_SPHERE[2]) - (sora + Vec3::Y * SORA_OBJ[2]);
            let (r, h) = (
                REACTION_SPHERE[0] + SORA_OBJ[0],
                REACTION_SPHERE[1] + SORA_OBJ[1],
            );
            if (d.x * d.x + d.z * d.z) / (r * r) + d.y * d.y / (h * h) < 1. {
                let dist = d.x.hypot(d.z);
                if best.is_none_or(|(b, _)| dist < b) {
                    best = Some((dist, i));
                }
            }
        }
        match best {
            Some((_, i)) => {
                let n = &current.npcs[i];
                let kind = &source.kinds[n.kind];
                let t = kind.target.as_ref().expect("candidate has a target shape");
                talk.position = n.position;
                talk.yaw = n.yaw;
                talk.home_yaw = n.yaw;
                if talk.reaction_shape != kind.reaction || talk.spawn_command != n.reaction {
                    let e = kind.reaction;
                    let tick = game.tick;
                    game.event(
                        serde_json::json!({"event":"talk_reaction_shape","tick":tick,
                        "argument":e.map(|e| e.argument),"group":e.map(|e| e.group),
                        "bone":e.map(|e| e.bone),"position":e.map(|e| e.position),
                        "pos_h":e.map(|e| e.position_height),"radius":e.map(|e| e.radius),
                        "height":e.map(|e| e.height),"spawn_command":n.reaction}),
                    );
                }
                talk.reaction_shape = kind.reaction;
                talk.spawn_command = n.reaction;
                talk.target = Shape {
                    bone: t.bone,
                    offset: t.offset,
                    pos_h: t.pos_h,
                    radius: t.radius,
                    height: t.height,
                };
                talk.bones = vec![
                    n.bone(&kind.anims)
                        .map(|m| (t.bone, m))
                        .into_iter()
                        .collect(),
                ];
                if *talk_npc != Some(i) {
                    talk.script = current.scripts[&n.talk].clone();
                    talk.lines = current.lines.clone();
                    *talk_npc = Some(i);
                }
            }
            None => {
                talk.position = Vec3::splat(1.0e9);
                *talk_npc = None;
            }
        }
    }
    // Zone pop-in / pop-out (FUN_1403ff000 / FUN_1403fe320 case 5 and
    // FUN_140416270): an spawn-type-2 NPC appears when Sora is inside a
    // kind-1 zone of its spawn point and leaves 5 ticks after he is not.
    let engine_sora = [sora.x, -sora.y, -sora.z];
    let mut random = crate::npcs::Lcg(0x9e37 ^ game.tick as u32);
    let mut events = Vec::new();
    for d in &mut current.deferred {
        let inside = current.state.objects[d.spawn.point].zones.iter().any(|z| {
            let raw = &current.state.objects[d.spawn.point].point.activators[z.activator].raw;
            u16::from_le_bytes([raw[0x2c], raw[0x2d]]) == 1 && z.contains(engine_sora)
        });
        if inside {
            d.away = 0;
            match d.npc {
                None => {
                    let mut n = crate::area::build_npc(
                        &current.state,
                        d.kind,
                        &d.spawn,
                        d.spawn.point,
                        source.kinds[d.kind].program,
                        &mut random,
                    );
                    n.pop_in();
                    events.push(serde_json::json!({"event":"npc_pop_in","serial":n.serial}));
                    current.npcs.push(n);
                    d.npc = Some(current.npcs.len() - 1);
                }
                Some(i) if !current.npcs[i].alive => {
                    current.npcs[i] = crate::area::build_npc(
                        &current.state,
                        d.kind,
                        &d.spawn,
                        d.spawn.point,
                        source.kinds[d.kind].program,
                        &mut random,
                    );
                    current.npcs[i].pop_in();
                    events.push(
                        serde_json::json!({"event":"npc_pop_in","serial":current.npcs[i].serial}),
                    );
                }
                _ => {}
            }
        } else if let Some(i) = d.npc {
            // FUN_140416270: the count runs only while no fade runs (a0c 0)
            // and no talk or event holds the field (FUN_1403abc80); else it
            // starts again.
            if current.npcs[i].fading() || talking {
                d.away = 0;
                continue;
            }
            d.away += 1;
            // The townsperson fades out over ten ticks and is released at
            // zero (`tick_fade`).
            if d.away > 4 && current.npcs[i].alive && current.npcs[i].pop_out() {
                events.push(
                    serde_json::json!({"event":"npc_pop_out","serial":current.npcs[i].serial}),
                );
            }
        }
    }
    if !talking {
        crate::npcs::update_meets(
            &mut current.npcs,
            |k| source.kinds[k].body,
            sora,
            &mut random,
        );
    }
    for (i, n) in current.npcs.iter_mut().enumerate() {
        if !n.alive {
            continue;
        }
        let is_target = talking && *talk_npc == Some(i);
        if is_target && !n.keeps_facing {
            n.yaw = talk.yaw;
        }
        let kind = &source.kinds[n.kind];
        n.tick(&kind.anims, sora, is_target, &mut random);
        n.update_look(kind, sora);
        // The tour's motion log: the clock wrapping shows the loop, and the
        // furthest a vertex moved since the last tick shows any pop.
        if game.npc_tour {
            let pose = n
                .look_positions
                .as_deref()
                .unwrap_or_else(|| n.frame_positions(&kind.anims));
            let jump = tour_poses.get(&n.serial).map_or(0., |last| {
                last.iter()
                    .zip(pose)
                    .map(|(a, b)| a.distance(*b))
                    .fold(0., f32::max)
            });
            events.push(serde_json::json!({"event":"npc_motion","tick":game.tick,
                "serial":n.serial,"motion":n.ctl.motion,"clock":n.ctl.clock,
                "blend":n.ctl.blend,"jump":jump,"act":n.act_name(),"look":n.look_weight(),
                "position":n.position.to_array()}));
            tour_poses.insert(n.serial, pose.to_vec());
        }
        if n.tick_fade() {
            events.push(serde_json::json!({"event":"npc_gone","serial":n.serial}));
        }
    }
    // FUN_1403b89a0 / FUN_1403b9090: each one's step and push through the
    // map solve, Sora's and the townspeople's push by FUN_14040ad70.
    events.extend(npc_motion::move_townspeople(
        &mut game,
        &mut current.npcs,
        &source.kinds,
        (*talk_npc).filter(|_| talking),
        &mut sora_push,
    ));
    for e in events {
        game.event(e);
    }
}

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

/// Shows and hides map chunks when the background group mask changes.
pub fn bg_visibility(
    area: Option<Res<AreaRes>>,
    mut last: Local<Option<u64>>,
    mut chunks: Query<(&BgChunk, &mut Visibility)>,
    added: Query<(), Added<BgChunk>>,
) {
    let Some(area) = area else { return };
    if *last == Some(area.bg_mask) && added.is_empty() {
        return;
    }
    *last = Some(area.bg_mask);
    for (chunk, mut v) in &mut chunks {
        *v = if visual::room::chunk_visible(chunk.0, area.bg_mask) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Creates meshes for townspeople that appeared since the last frame.
pub fn field_npc_spawn_new(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    area: Option<ResMut<AreaRes>>,
    root: Option<Res<SceneRoot>>,
) {
    let (Some(mut area), Some(root)) = (area, root) else {
        return;
    };
    if area.transition.is_some() || area.rendered >= area.current.npcs.len() {
        return;
    }
    spawn_field_npcs(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &area.source,
        &area.current,
        root.0,
        area.rendered,
    );
    area.rendered = area.current.npcs.len();
}

/// Places and poses the townspeople.
#[allow(clippy::too_many_arguments)]
pub fn field_npc_present(
    game: Res<Game>,
    area: Option<Res<AreaRes>>,
    mut roots: Query<(&FieldNpcRoot, &mut Transform, &mut Visibility)>,
    parts: Query<(&FieldNpcPart, &Mesh3d, &MeshMaterial3d<FogMaterial>)>,
    added: Query<(), Added<FieldNpcPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut shown: Local<Option<u64>>,
) {
    let Some(area) = area else { return };
    // Townspeople move and pose once per tick.
    if *shown == Some(game.tick) && added.is_empty() {
        return;
    }
    *shown = Some(game.tick);
    let (kinds, npcs) = (&area.source.kinds, &area.current.npcs);
    for (root, mut t, mut v) in &mut roots {
        if let Some(n) = npcs.get(root.0) {
            t.translation = n.position;
            t.rotation = Quat::from_rotation_y(n.yaw);
            *v = if n.alive {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
    for (part, handle, material) in &parts {
        let Some(n) = npcs.get(part.npc).filter(|n| n.alive) else {
            continue;
        };
        // The pop-in / pop-out alpha factor (sys+0xa08 → the colour alpha).
        if let Some(mut m) = materials.get_mut(&material.0)
            && (m.base.base_color.alpha() - n.fade).abs() > 1e-4
        {
            m.base.base_color = m.base.base_color.with_alpha(n.fade);
            m.base.alpha_mode = if n.fade < 1. {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            };
        }
        let kind = &kinds[n.kind];
        let frame = n
            .look_positions
            .as_deref()
            .unwrap_or_else(|| n.frame_positions(&kind.anims));
        let positions = kind.model.parts[part.ordinal]
            .indices
            .iter()
            .map(|&i| frame[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

/// Spawns a room's map models and its collision overlay under `parent`,
/// tagged so an area change can remove them.
#[allow(clippy::too_many_arguments)]
/// One mesh of a room: the map chunks merged into it, in chunk order.
type TriangleList = (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[f32; 4]>);

/// A triangle list's class 0 triangles, then its class 1 (a vertex alpha over
/// 0x80), each in its own order.
fn by_class(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, colors: Vec<[f32; 4]>) -> TriangleList {
    let class = |k: usize| colors[k * 3..k * 3 + 3].iter().any(|c| c[3] > 1.);
    let count = colors.len() / 3;
    let order: Vec<usize> = (0..count)
        .filter(|&k| !class(k))
        .chain((0..count).filter(|&k| class(k)))
        .flat_map(|k| k * 3..k * 3 + 3)
        .collect();
    (
        order.iter().map(|&i| positions[i]).collect(),
        order.iter().map(|&i| uvs[i]).collect(),
        order.iter().map(|&i| colors[i]).collect(),
    )
}

pub struct MergedChunk {
    /// Texture slot, blend, background group and UV scroll record (0: none).
    pub key: (Option<usize>, u8, u8, u32),
    /// An alpha chunk's place in the transparent sort.
    pub sort: Option<f32>,
    pub bit: u8,
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub material: Handle<FogMaterial>,
    pub scroll: Option<UvScroll>,
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_room(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    room: &LoadedRoom,
    parent: Entity,
    show_collision: bool,
    bg_mask: u64,
) {
    let mut texa_workers = Vec::new();
    // The map's opaque triangles take the characters' shadows.
    let mut shadow_receivers = visual::actor_shadow::ShadowReceivers::default();
    // The area's type-14 record: screen clear colour and fog (draw-01 §8.1).
    visual::area_fog::set_current(room.environment.map(|e| e.fog));
    if let Some(e) = &room.environment {
        commands.insert_resource(ClearColor(Color::srgb_u8(
            e.clear[0], e.clear[1], e.clear[2],
        )));
    }
    for (part_index, part) in room.rooms.iter().enumerate() {
        // Each environment's CLAMP region is baked into a cropped copy with
        // the exe's address modes and linear filter (draw-01 §4.6).
        let regions: Vec<visual::room::EnvRegion> = part
            .textures
            .iter()
            .map(|t| {
                part.regions.get(&t.environment_ordinal).copied().unwrap_or(
                    visual::room::EnvRegion::new(0, 0, [0; 4], [t.width, t.height]),
                )
            })
            .collect();
        // The HD remaster image of the region where the environment has one
        // (already cropped); an environment with a TEXA animation keeps the
        // original, whose texels the animation's sprites overwrite.
        let handles: Vec<_> = part
            .textures
            .iter()
            .zip(&regions)
            .enumerate()
            .map(|(i, (t, r))| {
                let animated = part.texa.iter().any(|x| x.env == t.environment_ordinal);
                let hd = part
                    .hd
                    .get(i)
                    .and_then(Option::as_ref)
                    .filter(|_| !animated);
                let (w, h, px) = match hd {
                    Some(hd) => (hd.width, hd.height, hd.pixels_rgba.clone()),
                    None => r.crop_rgba(t),
                };
                visual::room::region_image(w, h, px, r.wrap, animated, images)
            })
            .collect();
        for t in &part.texa {
            if let Some(i) = part
                .textures
                .iter()
                .position(|x| x.environment_ordinal == t.env)
            {
                texa_workers.push(TexaWorker {
                    image: handles[i].clone(),
                    texa: t.clone(),
                    origin: [regions[i].crop[0], regions[i].crop[1]],
                    player: visual::room::TexaPlayer::default(),
                    shown: None,
                });
            }
        }
        // The alpha pass in the exe's batch order (draw-01 §3.3), by a fixed
        // place in the transparent sort (`SortOrder`).
        let order = {
            let descriptors: Vec<_> = part
                .model
                .chunks
                .iter()
                .map(|c| {
                    let [_, w1, w2, w3] = c.header_words;
                    (
                        w1 as u16,
                        (w1 >> 16) as u16,
                        w2 as u16,
                        (w2 >> 16) as i16,
                        w3 as u16,
                    )
                })
                .collect();
            visual::room::draw_order(
                &descriptors,
                &part.chunk_bits,
                visual::room::isolated_textures(descriptors.len(), part.model.header_words),
            )
        };
        // The sky's phases come before the map's, and both before the objects'
        // alpha, which reach about 7e5 in distance.
        let sort_base = if part.name.starts_with(b"SK") {
            -8.0e6
        } else {
            -4.0e6
        };
        // Opaque chunks drawn with the same texture and UV scroll record share
        // one material, so the renderer can batch them and a scroll rewrites
        // one material a tick, not one per chunk.
        let mut shared: HashMap<(Option<usize>, u32), Handle<FogMaterial>> = HashMap::new();
        // Rooms hold thousands of small chunks, each a draw of its own (and
        // an entity to extract every frame). Chunks that also share a
        // background group become one mesh: opaque ones anywhere in the
        // list (depth decides), alpha ones only with their neighbour in the
        // batch order, so the blending order stands.
        let mut merged: Vec<MergedChunk> = Vec::new();
        let mut opaque: HashMap<(Option<usize>, u8, u32), usize> = HashMap::new();
        let mut last_alpha = None;
        let mut in_order: Vec<usize> = (0..part.model.chunks.len()).collect();
        in_order.sort_by_key(|&c| order[c]);
        for chunk_index in in_order {
            let chunk = &part.model.chunks[chunk_index];
            if chunk.indices.is_empty() {
                continue;
            }
            let bit = part
                .chunk_bits
                .get(chunk_index)
                .copied()
                .unwrap_or(visual::room::NO_GROUP);
            let vertex = |i: &u32| &chunk.vertices[*i as usize];
            let positions: Vec<[f32; 3]> = chunk
                .indices
                .iter()
                .map(|i| vertex(i).position_bits.map(f32::from_bits))
                .collect();
            let texture_slot = part
                .textures
                .iter()
                .position(|t| t.environment_ordinal as i16 == chunk.texture_index);
            let (scale, offset) = texture_slot.map_or(([1.; 2], [0.; 2]), |i| {
                (regions[i].scale, regions[i].offset)
            });
            let uvs: Vec<[f32; 2]> = chunk
                .indices
                .iter()
                .map(|i| {
                    let uv = vertex(i).uv_bits.map(f32::from_bits);
                    [uv[0] * scale[0] + offset[0], uv[1] * scale[1] + offset[1]]
                })
                .collect();
            let colors: Vec<[f32; 4]> = chunk
                .indices
                .iter()
                .map(|i| vertex(i).color_bits.map(f32::from_bits))
                .collect();
            let texture = texture_slot.map(|i| handles[i].clone());
            // UVSC: fc bits 1..5 hold the record index + 1; repeat modes only.
            let scroll_id = (chunk.header_words[3] >> 1) & 0x1f;
            let scroll = (scroll_id != 0)
                .then(|| part.uv_scroll.iter().find(|r| r.0 + 1 == scroll_id))
                .flatten()
                .zip(texture_slot);
            // Sky layer 0 is never fogged (draw-01 §4.5).
            let sky0 = part.name == *b"SK0";
            let blend = if chunk.transparency_flag == 0 {
                0
            } else if chunk.header_words[3] & 0x40 != 0 {
                1
            } else {
                2
            };
            let base = StandardMaterial {
                base_color: if texture.is_some() {
                    Color::WHITE
                } else {
                    Color::srgb(1., 0., 1.)
                },
                base_color_texture: texture,
                unlit: true,
                cull_mode: None,
                // GS TEST: opaque pass keeps alpha > 31.5/255
                // (AREF 0x10); the alpha pass blends, additive when
                // the descriptor's fc bit 6 is set (draw-01 §3-4).
                alpha_mode: match blend {
                    0 => AlphaMode::Mask(31.5 / 255.),
                    1 => AlphaMode::Add,
                    _ => AlphaMode::Blend,
                },
                ..default()
            };
            let mut add = |base| {
                if sky0 {
                    materials.add_plain(base)
                } else {
                    materials.add_fogged(base)
                }
            };
            let record_id = if scroll.is_some() { scroll_id } else { 0 };
            let key = (texture_slot, blend, bit, record_id);
            let into = if blend == 0 {
                opaque.get(&(texture_slot, bit, record_id)).copied()
            } else {
                last_alpha.filter(|&last: &usize| merged[last].key == key)
            };
            if let Some(i) = into {
                let m = &mut merged[i];
                m.positions.extend(positions);
                m.uvs.extend(uvs);
                m.colors.extend(colors);
                continue;
            }
            // (An alpha run's material holds its place in the order.)
            let material = if blend == 0 {
                shared
                    .entry((texture_slot, record_id))
                    .or_insert_with(|| add(base))
                    .clone()
            } else {
                add(base)
            };
            let scroll = scroll.map(|(record, slot)| {
                let r = &regions[slot];
                UvScroll {
                    material: material.clone(),
                    speed: [record.1, record.2],
                    ratio: [
                        if r.wrap[0] { r.scroll_ratio[0] } else { 0. },
                        if r.wrap[1] { r.scroll_ratio[1] } else { 0. },
                    ],
                    scale: r.scale,
                }
            });
            if blend == 0 {
                opaque.insert((texture_slot, bit, record_id), merged.len());
            } else {
                last_alpha = Some(merged.len());
            }
            merged.push(MergedChunk {
                key,
                sort: (blend != 0)
                    .then(|| sort_base + (part_index * 4096) as f32 + order[chunk_index] as f32),
                bit,
                positions,
                uvs,
                colors,
                material,
                scroll,
            });
        }
        for m in merged {
            let receives = (m.key.1 == 0 && part.name[..2] != *b"SK").then(|| m.positions.clone());
            let mut entity = commands.spawn((
                ChildOf(parent),
                RoomPart,
                BgChunk(m.bit),
                if visual::room::chunk_visible(m.bit, bg_mask) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                Mesh3d(meshes.add({
                    let classes = (m.key.1 == 0).then(|| {
                        let alphas: Vec<f32> = m.colors.iter().map(|c| c[3]).collect();
                        visual::glow::triangle_classes(&alphas)
                    });
                    // A batch draws its class 0 triangles before its class 1
                    // (FUN_1401b9b30).
                    let (positions, uvs, colors) = if m.key.1 != 0 {
                        by_class(m.positions, m.uvs, m.colors)
                    } else {
                        (m.positions, m.uvs, m.colors)
                    };
                    let drawn = visual::room::static_mesh(positions, uvs, colors);
                    // The opaque pass's glow stencil (FUN_1401ba2c0).
                    match classes {
                        Some(c) => drawn.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, c),
                        None => drawn,
                    }
                })),
                MeshMaterial3d(m.material),
                Transform::default(),
            ));
            if let Some(scroll) = m.scroll {
                entity.insert(scroll);
            }
            if let Some(place) = m.sort {
                entity.insert(visual::mesh_upload::SortOrder(place));
            }
            if part.name[..2] == *b"SK" {
                entity.insert(room_planes::SkyChunk);
            }
            if let Some(positions) = receives {
                shadow_receivers.add_chunk(entity.id(), &positions);
            }
        }
    }
    for triangle in &room.collision_triangles {
        if triangle.surface_flags & PARTY_STAND != 0 {
            shadow_receivers.add_floor(triangle.corners);
        }
    }
    commands.insert_resource(shadow_receivers);
    // Collision overlay (F1): walkable floors green, walls red.
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for triangle in &room.collision_triangles {
        let t = &triangle.corners;
        let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        let stand = triangle.surface_flags & PARTY_STAND != 0;
        let collide = triangle.surface_flags & PARTY_COLLIDE != 0;
        let color = if normal.y.abs() >= FLOOR_MIN_NORMAL_Y && stand {
            [0.1, 1., 0.2, 0.35]
        } else if collide {
            [1., 0.15, 0.1, 0.35]
        } else {
            // Not used by the player controller.
            [0.2, 0.4, 1., 0.15]
        };
        for v in t {
            positions.push((*v + Vec3::Y * 2.).to_array());
            colors.push(color);
        }
    }
    if !texa_workers.is_empty() {
        eprintln!("{} TEXA texture animation(s) running", texa_workers.len());
    }
    commands.insert_resource(TexaWorkers {
        list: texa_workers,
        last_tick: u64::MAX,
    });
    let corners = positions.len();
    commands.spawn((
        CollisionOverlay,
        RoomPart,
        ChildOf(parent),
        Mesh3d(meshes.add(visual::room::static_mesh(
            positions,
            vec![[0., 0.]; corners],
            colors,
        ))),
        MeshMaterial3d(materials.add_fogged(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        Transform::default(),
        if show_collision {
            Visibility::Visible
        } else {
            Visibility::Hidden
        },
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn setup(
    mut commands: Commands,
    mut startup: ResMut<Startup>,
    mut game: ResMut<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut plain_materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    talk: Option<ResMut<Talk>>,
    mut frame: ResMut<Ui2dFrame>,
    windows: Query<&Window>,
    area: Option<Res<AreaRes>>,
    mut layout_materials: ResMut<Assets<visual::overlay::LayoutMaterial>>,
) {
    let room = startup.room.take().expect("room retained for setup");
    let mut compose = Compose {
        scene: Handle::default(),
        scene_sheet: 0,
        snapshot_sheet: None,
        hud_sheet: None,
        iris_sheet: None,
        white_sheet: None,
        stable_frames: 0,
    };
    let enemy_model = startup.enemy_model.take();
    if let Some(HudSource {
        sheets,
        friend_faces,
        field,
        iris,
        stats: (hp, mp),
        menu,
    }) = startup.hud.take()
    {
        // Test-room choices for values the opening room does not define:
        // full HP/MP from PLRP, normal drive mode with three full bars.
        let stats = GaugeStats {
            hp,
            max_hp: hp,
            mp,
            max_mp: mp,
            drive_mode: 1,
            drive: 0,
            drive_level: 3,
            drive_max: 3,
            mp_charge: None,
            form_bars: 0,
            form_time: 0.,
            form_max_time: 0.,
        };
        let scale = sheets[0].texel_scale as f32;
        let [width, height] = visual::hud_canvas::canvas_size(scale);
        let mut image = Image::new(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; (width * height * 4) as usize],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        visual::hud_canvas::prepare_target(&mut image);
        let image = images.add(image);
        // The 16:9 HUD canvas over the whole window, composed in gamma space
        // after the scene.
        compose.hud_sheet = Some(frame.add_image(image.clone(), [width, height], true));
        if let Some(i) = &iris {
            compose.iris_sheet = Some(frame.add_sheet(
                &mut images,
                i.texture_rgba.clone(),
                i.texture_size,
                i.texel_scale as f32,
            ));
            compose.white_sheet = Some(frame.add_sheet(&mut images, vec![255; 16], [2, 2], 1.));
        }
        let mut slots = visual::hud_slots::HudSlots::default();
        commands.insert_resource(Hud {
            panels: Default::default(),
            treasure: Default::default(),
            exp_popups: Default::default(),
            next_exp: visual::field_counter::Counter::new(visual::field_counter::Kind::NextExp),
            munny_window: visual::field_counter::Counter::new(visual::field_counter::Kind::Munny),
            info_bar: Default::default(),
            radar: None,
            radar_key: None,
            radar_loading: None,
            limit_hud: None,
            mission_gauges: None,
            mission_counts: None,
            mission_timer: None,
            mission_watch: None,
            mission_banner: None,
            cycle_prompt: None,
            menu_skin: None,
            object_skin: None,
            gauge: Gauge::new(
                &sheets.iter().map(|s| &s.sequence).collect::<Vec<_>>(),
                &stats,
            ),
            friends: [None, None],
            friend_faces,
            enemy_gauge: EnemyGauge::new(&sheets[0].sequence, &mut slots),
            scan: Default::default(),
            slots,
            field,
            reticle: Default::default(),
            reticle_draw: None,
            reaction_marker: Default::default(),
            limit_reticle: None,
            sheets,
            iris,
            menu: menu.map(|(sheet, font, icons, labels)| {
                // Test-room choices for the opening state: Magic and Drive
                // have no entries yet (colour 5), Items is usable.
                let items = labels
                    .into_iter()
                    .zip([(1, 0), (2, 5), (3, 0), (4, 5)])
                    .map(|(label, (icon, colour))| Item {
                        label,
                        icon,
                        colour,
                    })
                    .collect();
                let mut menu = CommandMenu::new(&sheet.sequence, items);
                // The Magic row opens submenu 1 (command-01 section 0.6).
                menu.opens = vec![None, Some(1), Some(2), None];
                MenuState {
                    menu,
                    sheet,
                    font,
                    icons,
                    layout: None,
                    language: "us".into(),
                }
            }),
            stats,
            image,
            scale,
            updated: true,
            forget: false,
            compare: hud_compare::HudCompare::from_env(scale),
        });
    }
    // Scene data stays in source coordinates under one root. The exe maps
    // them to the screen without a mirror (model +X on screen right,
    // camp-03 §1.4), as the rotation from_world does.
    let world = commands
        .spawn((
            Transform::default(),
            Visibility::default(),
            visual::smoothing::SmoothRoot,
        ))
        .id();
    if let Some(arena) = startup.arena_mesh.take() {
        let (w, h, rgba) = arena.texture;
        let texture = rgba_image(w, h, rgba, &mut images);
        commands.spawn((
            ChildOf(world),
            ArenaFloor,
            Mesh3d(meshes.add(mesh(arena.positions, arena.uvs, arena.colors))),
            MeshMaterial3d(materials.add_fogged(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(texture),
                unlit: true,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
        ));
    }
    spawn_room(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &room,
        world,
        game.show_collision,
        area.as_ref().map_or(!0, |a| a.current.state.setup.bg_mask),
    );
    if let Some(a) = &area {
        spawn_bobs(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &a.current,
            world,
            a.current.state.setup.bg_mask,
        );
        chest::spawn(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &a.current,
            world,
        );
        piece::spawn(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &a.current,
            world,
        );
        spawn_field_npcs(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &a.source,
            &a.current,
            world,
            0,
        );
    }
    // A pool of spell-volume placeholders (the most volumes live at once).
    let unit = meshes.add(Sphere::new(1.).mesh().ico(3).unwrap());
    for i in 0..16 {
        commands.spawn((
            SpellVolume(i),
            ChildOf(world),
            Mesh3d(unit.clone()),
            MeshMaterial3d(plain_materials.add(StandardMaterial {
                base_color: Color::srgba(1., 1., 1., 0.3),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    commands.insert_resource(SceneRoot(world));
    let mut actor = startup.actor.take().expect("actor retained for setup");
    let weapon = startup.weapon.take().expect("weapon retained for setup");
    let pose = game.clip_poses[game.poses[&(Action::Idle, false)]].frame(0);
    let root = commands
        .spawn((
            SoraRoot,
            ChildOf(world),
            Transform::from_translation(Vec3::from_array(game.sora.player.position)),
            Visibility::default(),
        ))
        .id();
    let idle = &game.clip_poses[game.poses[&(Action::Idle, false)]];
    let (skinned, part_indices) = spawn_sora_body(
        &mut commands,
        &actor,
        idle,
        &pose,
        root,
        &mut meshes,
        &mut materials,
        &mut images,
    );
    game.sora_skinned = skinned;
    // Tz::MenuObj's member 0: Sora's walk (motion 0x8b = slot 6) rendered
    // off-screen on layer 3 and pasted into the camp (camp-03 spec). Menu
    // space: (mx, my, mz + 100) seen from (0, 50, 800) toward (0, 0, -55),
    // i.e. the game's view turned 180° about X (no mirror).
    let walk = game.poses[&(Action::Walk, false)];
    let walk_pose: Vec<Vec3> = {
        let c = &game.clip_poses[walk];
        c.frame(0).iter().map(|p| *p + c.root[0]).collect()
    };
    // Each slot renders alone into its own target (camp-03 §5.1: RT1 is
    // cleared and drawn per member): Sora on MENU_LAYER, the members on
    // the layers after it.
    let sheet = spawn_menu_slot(
        &mut commands,
        0,
        &actor,
        &walk_pose,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut frame,
    );
    let friends = std::mem::take(&mut startup.menu_friends)
        .into_iter()
        .enumerate()
        .map(|(i, friend)| {
            let f = friend?;
            let sheet = spawn_menu_slot(
                &mut commands,
                i + 1,
                &f.model,
                &f.frames[0],
                &mut meshes,
                &mut materials,
                &mut images,
                &mut frame,
            );
            Some(MenuFriendView {
                character: game.party.get(i).map_or(0, |m| m.kind.character),
                sheet,
                indices: f.model.parts.iter().map(|p| p.indices.clone()).collect(),
                frames: f.frames,
                length: f.length,
            })
        })
        .collect();
    commands.insert_resource(journal_model::JournalModelSlot::default());
    commands.insert_resource(shop_room::ShopPoints::default());
    commands.insert_resource(MenuModel {
        sheet,
        clip: walk,
        indices: actor.parts.iter().map(|p| p.indices.clone()).collect(),
        friends,
        last_time: None,
        steps: 0,
    });
    // Sora's skeleton for the skateboard's rider retarget.
    let skinning = std::mem::take(&mut actor.skinning);
    let rig = skinning
        .bind_pose(data::model_pose::PoseProfile::Legacy)
        .ok()
        .and_then(|bind| {
            let bind = bind
                .matrix_bits
                .iter()
                .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
                .collect();
            let parents = skinning.bones.iter().map(|b| b.header_i32[1]).collect();
            crate::skate_rig::Rig::new(bind, parents)
        });
    if rig.is_none() {
        eprintln!("Sora's skeleton is not the one the skateboard pose expects");
    }
    commands.insert_resource(SoraRig { skinning, rig });
    let hand = commands
        .spawn((
            WeaponRoot,
            ChildOf(root),
            Transform::from_matrix(game.clip_poses[game.poses[&(Action::Idle, false)]].weapon[0]),
            Visibility::default(),
        ))
        .id();
    // The weapon's bind pose places it by its own root joint; express it in
    // that joint's space so the actor's weapon joint replaces it.
    let weapon_root = Mat4::from_cols_array(&weapon.poses[0].matrix_bits[0].map(f32::from_bits));
    let weapon_pose: Vec<Vec3> = weapon.poses[0]
        .position_bits
        .iter()
        .map(|p| {
            weapon_root
                .inverse()
                .transform_point3(Vec3::from_array(p.map(f32::from_bits)))
        })
        .collect();
    // With the weapon's own motion, its posed vertices are already in the
    // hand joint's space; otherwise fall back to the bind pose above.
    let battle_idle = &game.clip_poses[game.poses[&(Action::Idle, true)]];
    let weapon_pose = battle_idle.weapon_frame(0, 0).unwrap_or(weapon_pose);
    let mut weapon_indices = Vec::new();
    for (ordinal, entity) in spawn_model(
        &mut commands,
        &weapon,
        &weapon_pose,
        hand,
        &mut meshes,
        &mut materials,
        &mut images,
    ) {
        weapon_indices.push(weapon.parts[ordinal].indices.clone());
        if let Some(entity) = entity {
            commands.entity(entity).insert(WeaponPart(ordinal));
        }
    }
    game.weapon_indices = weapon_indices;
    if let (Some(model), Some(rt)) = (&enemy_model, game.enemy.as_mut()) {
        let e = &rt.enemy;
        let pose = &rt.clips.0[&e.motion].frames[0];
        let root = commands
            .spawn((
                EnemyRoot,
                ChildOf(world),
                Transform::from_translation(Vec3::from_array(e.position))
                    .with_rotation(Quat::from_rotation_y(e.yaw)),
                Visibility::default(),
            ))
            .id();
        let mut indices = Vec::new();
        for (ordinal, entity) in spawn_model(
            &mut commands,
            model,
            pose,
            root,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            indices.push(model.parts[ordinal].indices.clone());
            if let Some(entity) = entity {
                commands.entity(entity).insert(EnemyPart(ordinal));
            }
        }
        rt.indices = indices;
    }
    // Donald and Goofy: one root per member with a mesh per model part.
    for (i, member) in game.party.iter().enumerate() {
        let kind = &member.kind;
        let Some(idle) = kind.motions.get(&0) else {
            continue;
        };
        let root = commands
            .spawn((
                party_room::PartyRoot(i),
                ChildOf(world),
                Transform::from_translation(Vec3::from_array(member.follower.position)),
                Visibility::default(),
            ))
            .id();
        party_room::spawn_body(
            &mut commands,
            kind,
            idle,
            root,
            i,
            &mut meshes,
            &mut materials,
            &mut images,
        );
        if let (Some(weapon), Some(pose)) =
            (&kind.weapon, idle.weapon_vertices(kind.weapon.as_ref(), 0))
        {
            for (ordinal, entity) in spawn_model(
                &mut commands,
                weapon,
                &pose,
                root,
                &mut meshes,
                &mut materials,
                &mut images,
            ) {
                if let Some(entity) = entity {
                    commands.entity(entity).insert(party_room::PartyPart {
                        member: i,
                        ordinal,
                        weapon: true,
                    });
                }
            }
        }
    }
    // Which bodies are skinned on the GPU (visual::skin), for the logs.
    let skinned: Vec<_> = game
        .party
        .iter()
        .map(|m| serde_json::json!([m.kind.name, party_room::skinned(&m.kind)]))
        .collect();
    let sora_skinned = game.sora_skinned;
    game.event(serde_json::json!({"event":"gpu_skin","sora":sora_skinned,"party":skinned}));
    if let (Some(model), Some(mut talk)) = (startup.npc_model.take(), talk) {
        let root = commands
            .spawn((
                NpcRoot,
                ChildOf(world),
                Transform::from_translation(talk.position)
                    .with_rotation(Quat::from_rotation_y(talk.yaw)),
                Visibility::default(),
            ))
            .id();
        let mut indices = Vec::new();
        for (ordinal, entity) in spawn_model(
            &mut commands,
            &model,
            &talk.frames[0],
            root,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            indices.push(model.parts[ordinal].indices.clone());
            if let Some(entity) = entity {
                commands.entity(entity).insert(NpcPart(ordinal));
            }
        }
        talk.indices = indices;
        // The cross-dissolve: a second camera renders the old view into an
        // image, drawn under the HUD while it fades.
        let snapshot = images.add(visual::room::render_target(
            1280,
            720,
            TextureFormat::Rgba8UnormSrgb,
        ));
        commands.spawn((
            Camera3d::default(),
            // (Unlit, like the main camera: no lights to cluster.)
            bevy::light::cluster::ClusterConfig::None,
            Camera {
                order: -1,
                is_active: false,
                ..default()
            },
            bevy::camera::RenderTarget::Image(snapshot.clone().into()),
            Transform::default(),
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
            NoIndirectDrawing,
            visual::effect_draw::scene_compositing(),
            SnapshotCamera,
        ));
        compose.snapshot_sheet = Some(frame.add_image(snapshot, [1280, 720], true));
    }
    game.weapon_display = weapon_pose;
    game.part_indices = part_indices;
    game.display = pose;
    // Base Sora's model and Keyblade, respawned on a revert.
    if let Some(d) = game.drive.as_mut() {
        d.models.insert(0, (Arc::new(actor), weapon, None));
    }
    // Effect quads: one mesh per blend (GS ALPHA 0x44 blend, 0x48 add).
    if let Some(atlas) = startup.effect_atlas.take() {
        let image = rgba_image(atlas.size[0], atlas.size[1], atlas.rgba, &mut images);
        if let Some(mut i) = images.get_mut(&image) {
            i.sampler = ImageSampler::linear();
        }
        for additive in [false, true] {
            commands.spawn((
                EffectMesh { additive },
                ChildOf(world),
                Mesh3d(meshes.add(mesh(vec![[0.; 3]; 3], vec![[0.; 2]; 3], vec![[0.; 4]; 3]))),
                MeshMaterial3d(materials.add_fogged(StandardMaterial {
                    base_color: Color::WHITE,
                    base_color_texture: Some(image.clone()),
                    unlit: true,
                    cull_mode: None,
                    alpha_mode: if additive {
                        AlphaMode::Add
                    } else {
                        AlphaMode::Blend
                    },
                    ..default()
                })),
                Transform::default(),
            ));
        }
    }
    // The 3D scene renders into an image the 2D pass composes first, so
    // every 2D layer blends in gamma space as the exe's framebuffer does.
    let size = windows
        .single()
        .map(|w| [w.physical_width().max(1), w.physical_height().max(1)])
        .unwrap_or([1280, 720]);
    compose.scene = images.add(visual::room::render_target(
        size[0],
        size[1],
        TextureFormat::Rgba8UnormSrgb,
    ));
    compose.scene_sheet = frame.add_image(compose.scene.clone(), size, true);
    commands.spawn((
        visual::smoothing::Smoothed,
        Camera {
            order: -2,
            ..default()
        },
        bevy::camera::RenderTarget::Image(compose.scene.clone().into()),
        Projection::Perspective(PerspectiveProjection {
            fov: FollowCamera::new(follow_camera::OUTDOOR, &CameraInput::default()).vertical_fov(),
            near: 5.,
            far: 200_000.,
            ..default()
        }),
        Transform::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        NoIndirectDrawing,
        // Blends in the PC's gamma space (the effects, T229).
        visual::effect_draw::scene_compositing(),
        visual::glow::camera(false, None),
    ));
    // The Drive change's afterimage (drivefx-02 §3): a feedback pass over
    // the scene, idle until a change turns it on.
    let blur = crate::cutscene::blur::Blur::spawn(
        &mut commands,
        &mut meshes,
        &mut layout_materials,
        &mut images,
        &mut frame,
        &compose.scene,
        size,
        Vec::new(),
        [1., 1.],
    );
    commands.insert_resource(Afterimage {
        blur,
        on: false,
        zoom: [1., 1.],
        step: None,
    });
    commands.insert_resource(compose);
}

/// The camp menu's member model (Tz::MenuObj) and its off-screen target.
pub const MENU_LAYER: usize = 3;
pub const MENU_TARGET: [u32; 2] = [1280, 720];

#[derive(Component)]
pub struct MenuModelRoot;
#[derive(Component)]
pub struct MenuModelPart {
    /// The camp member (0 = Sora).
    pub member: usize,
    pub ordinal: usize,
}
/// The camp member a menu camera renders.
#[derive(Component)]
pub struct MenuCamera(pub usize);

#[derive(Resource)]
pub struct MenuModel {
    pub sheet: usize,
    pub clip: usize,
    pub indices: Vec<Vec<u32>>,
    /// Members 1.. (`None`: not rendered).
    pub friends: Vec<Option<MenuFriendView>>,
    /// Sora's walk time when last presented, and the camp updates since
    /// the members were added (their walks have their own lengths).
    pub last_time: Option<f32>,
    pub steps: u32,
}

pub struct MenuFriendView {
    /// Whose model it shows.
    pub character: u8,
    pub sheet: usize,
    pub indices: Vec<Vec<u32>>,
    pub frames: Vec<Vec<Vec3>>,
    pub length: f32,
}

/// A member's model under its own root and layer.
pub fn spawn_menu_parts(
    commands: &mut Commands,
    member: usize,
    model: &model_inspection::InspectionModel,
    pose: &[Vec3],
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    let layer = RenderLayers::layer(MENU_LAYER + member);
    let menu_root = commands
        .spawn((
            MenuModelRoot,
            MenuSlot(member),
            Transform::from_xyz(0., 0., 100.),
            Visibility::Hidden,
            layer.clone(),
        ))
        .id();
    for (ordinal, entity) in
        spawn_model(commands, model, pose, menu_root, meshes, materials, images)
    {
        if let Some(entity) = entity {
            commands
                .entity(entity)
                .insert((MenuModelPart { member, ordinal }, layer.clone()));
        }
    }
}

/// Each slot renders alone into its own target (camp-03 §5.1: RT1 is cleared
/// and drawn per member): Sora on MENU_LAYER, the members on the layers after
/// it.
#[allow(clippy::too_many_arguments)]
pub fn spawn_menu_slot(
    commands: &mut Commands,
    member: usize,
    model: &model_inspection::InspectionModel,
    pose: &[Vec3],
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    frame: &mut Ui2dFrame,
) -> usize {
    spawn_menu_parts(commands, member, model, pose, meshes, materials, images);
    let layer = RenderLayers::layer(MENU_LAYER + member);
    let menu_target = images.add(visual::room::render_target(
        MENU_TARGET[0],
        MENU_TARGET[1],
        TextureFormat::Rgba8UnormSrgb,
    ));
    commands.spawn((
        Camera3d::default(),
        // (Unlit, like the main camera: no lights to cluster.)
        bevy::light::cluster::ClusterConfig::None,
        Camera {
            order: -3,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        bevy::camera::RenderTarget::Image(menu_target.clone().into()),
        // A 640x480-style camera with horizontal FOV 40° (focal 879.19):
        // vertical 2·atan(240 / 879.19); squeezed to the layout, the
        // target's 16:9 square pixels match it (camp-03 §1).
        Projection::Perspective(PerspectiveProjection {
            fov: 2. * (240f32 / 879.1928).atan(),
            near: 1.,
            far: 100_000.,
            ..default()
        }),
        Transform::from_xyz(0., 50., 800.).looking_at(Vec3::new(0., 0., -55.), Vec3::Y),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        NoIndirectDrawing,
        layer,
        MenuCamera(member),
    ));
    frame.add_image(menu_target, MENU_TARGET, true)
}

/// The ticks before an event's notice: the first area's row goes in and the
/// field starts following it.
const NOTICE_AFTER: u64 = 2;

/// Which member a menu root belongs to.
#[derive(Component)]
pub struct MenuSlot(pub usize);

/// While the camp shows its members, render Sora's walk at the menu time
/// (root motion kept, camp-03 §3).
#[allow(clippy::too_many_arguments)]
pub fn menu_model_present(
    camp: Option<Res<CampRes>>,
    model: Option<ResMut<MenuModel>>,
    game_over: Option<Res<game_over::GameOverRes>>,
    sora_rig: Option<Res<SoraRig>>,
    game: Res<Game>,
    mut cameras: Query<(&mut Camera, &MenuCamera)>,
    mut roots: Query<&mut Visibility, With<MenuModelRoot>>,
    parts: Query<(&MenuModelPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mut model) = model else { return };
    // The game-over list shows Sora on the GAMEOVER set's motion.
    let over = game_over.as_ref().and_then(|g| g.model_time());
    let camp_time = camp.and_then(|c| c.open.as_ref().and_then(|m| m.model_time));
    let time = camp_time.or(over);
    // The game-over list shows Sora alone.
    for (mut camera, slot) in &mut cameras {
        let active = if slot.0 == 0 {
            time.is_some()
        } else {
            camp_time.is_some()
        };
        // (Written only when it changes: a written camera is recomputed.)
        if camera.is_active != active {
            camera.is_active = active;
        }
    }
    // The members walk while the camp shows them (FUN_1403001b0 per slot).
    match camp_time {
        Some(t) => {
            let last = model.last_time;
            model.steps += menu_friend::steps_between(last, t);
            model.last_time = Some(t);
        }
        None => {
            model.last_time = None;
            model.steps = 0;
        }
    }
    for mut v in &mut roots {
        let want = if time.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
    let Some(t) = time else { return };
    if let (Some(t), Some(g), Some(rig)) = (over, game_over.as_ref(), sora_rig.as_ref()) {
        if let Some(positions) = game_over::pose(g, rig, t) {
            for (part, handle) in parts.iter().filter(|(p, _)| p.member == 0) {
                let positions = model.indices[part.ordinal]
                    .iter()
                    .map(|&i| positions[i as usize]);
                visual::room::set_positions(&mut meshes, &handle.0, positions);
            }
        }
        return;
    }
    for (part, handle) in parts.iter().filter(|(p, _)| p.member > 0) {
        let Some(Some(f)) = model.friends.get(part.member - 1) else {
            continue;
        };
        let k = menu_friend::time(model.steps, f.length).min(f.frames.len() - 1);
        let pose = &f.frames[k];
        let positions = f.indices[part.ordinal]
            .iter()
            .map(|&i| pose[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
    // The member model is base Sora's walk; in a Drive form the room's
    // clips are the form's, and while a body change is still loading they
    // are the old body's (Mickey's, just after he hands back).
    if game
        .drive
        .as_ref()
        .is_some_and(|d| d.shown != 0 || d.outfit.is_some() || d.outfit_pending)
    {
        return;
    }
    let c = &game.clip_poses[model.clip];
    let f = (t as usize).min(c.len() - 1);
    let root = c.root[f.min(c.root.len() - 1)];
    let pose = c.frame(f);
    for (part, handle) in parts.iter().filter(|(p, _)| p.member == 0) {
        let positions = model.indices[part.ordinal]
            .iter()
            .map(|&i| (pose[i as usize] + root).to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}
/// The 2D composition's sheets: the rendered scene, the dissolve snapshot
/// and the HUD canvas.
#[derive(Resource)]
pub struct Compose {
    pub scene: Handle<Image>,
    pub scene_sheet: usize,
    pub snapshot_sheet: Option<usize>,
    pub hud_sheet: Option<usize>,
    /// The area-change iris layout and a white sheet for the fade, drawn
    /// over the HUD by the 2D layer.
    pub iris_sheet: Option<usize>,
    pub white_sheet: Option<usize>,
    /// Frames since the scene image last changed size (unattended
    /// captures wait for a settled target).
    pub stable_frames: u64,
}

/// An attack window this frame: key, ATKP and its volumes (centre, radius,
/// height; a sphere when the two are equal).
pub type ActiveVolume = (u64, u16, Vec<(Vec3, f32, f32)>);

/// The afterimage's feedback cameras and whether they ran last frame.
#[derive(Resource)]
pub struct Afterimage {
    pub blur: crate::cutscene::blur::Blur,
    pub on: bool,
    /// The previous picture's zoom in use and the last overlay event frame
    /// fed.
    pub zoom: [f32; 2],
    pub step: Option<i32>,
}

/// FUN_14015f030 (priority 75000, after the 3D passes, before the 2D
/// sprites): while a Drive change holds the afterimage, the previous
/// picture is drawn over the scene at alpha/128 (0x70 → 0.875 [O]). The
/// first frame on has no history yet and shows the plain scene [I]; the
/// history lacks the HUD the exe's prevFrameTex holds [I].
pub fn afterimage(
    mut after: ResMut<Afterimage>,
    clock: Res<visual::smoothing::TickClock>,
    game: Res<Game>,
    game_over: Option<Res<game_over::GameOverRes>>,
    rig: Option<Res<CameraRig>>,
    mut cameras: Query<&mut Camera>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // The death event's SeqBlur (alpha 56/128) and a mission overlay's feed
    // the same pass. SeqBlur (FUN_14015f250) zooms the previous picture
    // (514/512, 418/416), the Drive change (516/512, 420/416); an overlay's
    // takes a new one once per event frame.
    let drive = game
        .drive
        .as_ref()
        .and_then(drive_room::DriveRt::afterimage);
    let overlay = game.overlay_blur.filter(|_| drive.is_none());
    let seq_blur = overlay.map(|o| o.0).or(game_over.and_then(|g| g.blur()));
    let alpha = drive.or(seq_blur);
    let zoom = if drive.is_some() {
        crate::cutscene::blur::DRIVE_ZOOM
    } else if seq_blur.is_some() {
        crate::cutscene::blur::ZOOM
    } else {
        [1., 1.]
    };
    if zoom != after.zoom {
        after.zoom = zoom;
        after.blur.set_zoom(zoom, &mut meshes);
    }
    let step = overlay.map(|o| o.1);
    // The pictures step once per tick (an overlay's once per event frame),
    // not once per drawn frame, so the trail fades at the same speed at
    // any frame rate.
    let mut advance = match step {
        None => clock.ticks_this_frame() > 0,
        Some(_) => step != after.step,
    };
    after.step = step;
    let mut weight = alpha.map(|a| if after.on { a } else { 0. });
    // Camera mode 5's Select (FUN_140163040, the event's 0x1B cross-fade):
    // the picture of the moment before the switch is held and drawn over the
    // new view, its alpha falling over 24 frames. The hub keeps the history
    // following the picture so there is one to hold.
    if alpha.is_none()
        && let Some(rig) = &rig
        && matches!(rig.camera.special, follow_camera::Special::Hub { .. })
    {
        let fade = rig.camera.hub_fade();
        weight = Some(fade);
        advance &= fade == 0.;
    }
    // While on, the composer shows the feedback picture (`compose_2d`).
    after.on = weight.is_some();
    after.blur.feed(weight, advance, &mut cameras, &mut meshes);
}

/// The scene image (and the afterimage's pictures) follow the window's size.
pub fn resize_scene(
    compose: Option<ResMut<Compose>>,
    after: Option<Res<Afterimage>>,
    windows: Query<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
    settings: Res<settings_room::SettingsRes>,
) {
    let (Some(mut c), Ok(w)) = (compose, windows.single()) else {
        return;
    };
    // The Resolution setting scales the scene against the window.
    let scale = settings.current.scale();
    c.stable_frames += 1;
    // A minimized window reports no size; keep the target for the restore.
    if w.physical_width() == 0 || w.physical_height() == 0 {
        return;
    }
    let size = [w.physical_width(), w.physical_height()]
        .map(|v| ((v as f32 * scale).round() as u32).clamp(1, 8192));
    if frame.sheets[c.scene_sheet].size == size {
        return;
    }
    c.stable_frames = 0;
    if let Some(mut image) = images.get_mut(&c.scene) {
        image.resize(Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        });
    }
    frame.sheets[c.scene_sheet].size = size;
    if let Some(after) = after {
        after.blur.resize(size, &mut images, &mut frame);
    }
    info!("scene target resized to {}x{}", size[0], size[1]);
}

/// The scene, then the dissolve snapshot fading out over it, then the HUD
/// (hidden while the camp is open [inferred]); the camp draws after.
#[allow(clippy::too_many_arguments)]
pub fn compose_2d(
    compose: Option<Res<Compose>>,
    talk: Option<Res<Talk>>,
    camp: Option<Res<CampRes>>,
    area: Option<Res<AreaRes>>,
    hud: Option<Res<Hud>>,
    mut frame: ResMut<Ui2dFrame>,
    settings: Res<settings_room::SettingsRes>,
    game: Res<Game>,
    after: Option<Res<Afterimage>>,
    game_over: Option<Res<game_over::GameOverRes>>,
) {
    let Some(c) = compose else { return };
    // Brightness tints the scene; the HUD setting hides the field HUD. (The
    // colour filters tint the map and the actors, not the effects:
    // `boss::map_tint`.)
    let b = settings.current.brightness_factor();
    let scene = after
        .as_ref()
        .filter(|a| a.on)
        .map_or(c.scene_sheet, |a| a.blur.sheet());
    frame.full_screen(scene, [b, b, b, 1.]);
    if let (Some(s), Some(t)) = (c.snapshot_sheet, &talk)
        && t.dissolve > 0
    {
        frame.full_screen(s, [1., 1., 1., t.dissolve as f32 / DISSOLVE_FRAMES as f32]);
    }
    let camp_open = camp.is_some_and(|c| c.menu_up()) || game_over.is_some_and(|g| g.hides_hud());
    if let Some(h) = c.hud_sheet
        && !camp_open
        && settings.current.show_hud
    {
        frame.full_screen(h, [1.; 4]);
    }
    // The area-change iris (task priority 120000) and the fade (330000)
    // draw over the HUD.
    if let Some(t) = area.as_ref().and_then(|a| a.transition.as_ref()) {
        if let (Some(slot), Some(sheet), Some(player)) = (
            c.iris_sheet,
            hud.as_ref().and_then(|h| h.iris.as_ref()),
            t.iris.as_ref(),
        ) {
            let quads =
                sheet
                    .sequence
                    .quads(player, [0., 0.], &sprite_sequence::Modifiers::default());
            frame.draws.push((slot, quads));
        }
        if t.fade.state != fade::State::Idle
            && let Some(white) = c.white_sheet
        {
            frame.fill(white, [0., 0., 0., t.fade.alpha as f32 / 128.]);
        }
    }
    // The global fade a script drives (white flashes), at priority 330000.
    if game.screen_fade.state != fade::State::Idle
        && let Some(white) = c.white_sheet
    {
        let ([r, g, b, a], _) = game.screen_fade.colour();
        frame.fill(white, [r.min(1.), g.min(1.), b.min(1.), a]);
    }
    // A mission clear's overlay fades, or King Mickey's event's.
    let overlay_fade = game.mission.as_ref().and_then(|m| m.fade()).or_else(|| {
        game.mickey_event
            .as_ref()
            .filter(|(o, _)| o.is_running())
            .and_then(|(o, _)| o.fade())
    });
    if let (Some(colour), Some(white)) = (overlay_fade, c.white_sheet) {
        frame.fill(white, colour);
    }
}

/// The exe's pad pipeline for the room (bgm-input-01 Part B): PADDATA,
/// raw word, logical bits through pad mode 1 (field) or 7 (a menu). New
/// presses queue the field actions: jump 0x100 (back button), decide 0x4,
/// guard 0x200 (Square), reaction 0x400 (Triangle), talk advance 0x40c and
/// the command menu's up/down 0x4000/0x8000.
#[allow(clippy::too_many_arguments)]
pub fn read_pad(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    camp: Option<Res<CampRes>>,
    debug: Res<debug_menu::DebugMenu>,
    game_over: Option<Res<game_over::GameOverRes>>,
    controls: Res<input::Controls>,
    mut game: ResMut<Game>,
    mut targeting: ResMut<enemy_target::Targeting>,
) {
    if game.autoplay.is_some() {
        return;
    }
    let (data, _, _) = input::read_devices(&keys, &mouse, 0., &pads, &controls);
    let menu = camp.is_some_and(|c| c.menu_up())
        || game_over.is_some_and(|g| g.menu_up())
        || game.menu_held;
    let mode = if menu {
        controller::MODE_TITLE
    } else {
        controller::MODE_FIELD
    };
    game.pad_data = data;
    game.pad.update_raw(controller::raw(&data), mode, 1.);
    if menu || debug.open {
        return;
    }
    let p = game.pad.pressed;
    // L1 held (logical bit 23) shows the shortcut menu: the face buttons
    // (logical bits 24-27) then pick its four slots instead of acting
    // (FUN_1403b11e0). The first slot asked for decides, and an empty one
    // leaves the press to jump (bit 8) and guard (bit 9).
    if game.pad.held & 0x80_0000 != 0 {
        match (0..4).find(|k| p & (1 << (24 + k)) != 0) {
            Some(k) if game.shortcuts[k] != 0 => game.shortcut_queued |= 1 << k,
            _ => {
                game.jump_queued |= p & 0x100 != 0;
                game.guard_queued |= p & 0x200 != 0;
            }
        }
        return;
    }
    game.back_queued |= p & 0x8 != 0;
    game.jump_queued |= p & 0x100 != 0;
    game.attack_queued |= p & 0x4 != 0;
    game.guard_queued |= p & 0x200 != 0;
    game.face_queued |= (p >> 24 & 0xf) as u8;
    game.rc_queued |= p & 0x400 != 0;
    game.flow_queued |= p & 0x400 != 0;
    game.advance_queued |= p & 0x40c != 0;
    game.menu_up_queued |= p & 0x4000 != 0;
    game.menu_down_queued |= p & 0x8000 != 0;
    // Left swaps the command decks, right opens the row's submenu
    // (FUN_1403f2470, FUN_1403b11e0; MODE_FIELD: the D-pad, or the right
    // stick in its menu role).
    game.deck_queued |= p & 0x1_0000 != 0;
    game.open_queued |= p & 0x1000_0000 != 0;
    game.lock_queued |= p & 0x800 != 0;
    game.cycle_queued |= p & 0x30_0000_0000 != 0;
    targeting.queue_cycle(p);
}
/// The party's members by model name: `KH2RW_PARTY` (a comma list of
/// objentry models, e.g. `P_HE000,P_EX020`), Donald and Goofy by default.
pub fn party_names() -> Vec<&'static str> {
    // A field room's party is the place's (`AreaSource::members`).
    if std::env::var_os("KH2RW_PARTY").is_none()
        && let Some(names) = FIELD_PARTY.get()
    {
        return names.clone();
    }
    match std::env::var("KH2RW_PARTY") {
        Ok(list) => list
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .take(2)
            .map(|n| &*Box::leak(n.to_string().into_boxed_str()))
            .collect(),
        Err(_) => vec!["P_EX020", "P_EX030"],
    }
}

static FIELD_PARTY: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();

/// Scripted input for unattended verification runs.
pub fn autoplay_input(tick: u64) -> (Vec2, bool, bool) {
    let stick = match tick {
        60..150 => Vec2::new(0., 1.),
        150..240 => Vec2::new(0., 0.35),
        240..270 => Vec2::new(1., 0.),
        _ => Vec2::ZERO,
    };
    // (1520: Aerial Recovery out of the blow struck at 1500.)
    let jump = matches!(tick, 300 | 560 | 1520);
    // (spell slots are scripted in `simulate`)
    let attack = matches!(tick, 400 | 410 | 440 | 470 | 500 | 575 | 590 | 610 | 630);
    (stick, jump, attack)
}
pub const AUTOPLAY_CAPTURES: &[u64] = &[
    90, 110, 200, 255, 312, 330, 352, 405, 450, 495, 585, 615, 760, 1010, 1100, 1198, 1300, 1500,
    1512, 1530, 1700, 1712, 1730, 1830, 1900, 1930, 1990, 2030, 2050, 2070, 2110, 2230, 2310, 2330,
    2390, 2420, 2450, 2520, 2690, 2715, 2760, 2780, 2840, 2880, 2915, 2920, 2950, 2970, 3000, 3080,
    3110, 3200, 3220, 3230, 3250, 3270, 3300, 3330, 3560, 3590, 3660, 3690, 3720, 3730, 3760, 3800,
    3830, 3860, 3900, 3930, 4060, 4090, 4150, 4180, 4420, 4450, 4480, 4800, 4830, 4880, 4910, 5000,
    5030, 5100, 5130, 5500, 5560, 5590, 5650, 5690, 5740, 5780, 5800, 5840, 5890, 5930, 5940, 6000,
    6030, 6090, 6210, 6270, 6300, 6330, 6390, 6430, 6460, 6475, 6530, 6560, 6600, 6670, 6705, 6725,
    6760, 6790, 6900, 7000, 7160, 7200, 7240, 7330, 7600, 7680, 7710, 7740, 7770, 7800, 7840, 7905,
    7930, 7960, 8000, 8040, 8105, 8150, 8180, 8200, 8230, 8265, 8300, 8330, 8360, 8390, 8650, 8900,
    9100, 9170,
];
/// The talk room: Talk at tick 60, one advance once the text is up, and
/// captures through the prompt, dissolve, window, close and return.
pub const AUTOPLAY_TALK: [u64; 1] = [60];
pub const AUTOPLAY_ADVANCE: [u64; 1] = [150];
pub const AUTOPLAY_TALK_CAPTURES: [u64; 10] = [40, 61, 68, 84, 100, 140, 156, 164, 172, 200];
pub const AUTOPLAY_TALK_END: u64 = 260;
/// Debug blow hits of the unattended run (see `Game::debug_blow`).
pub const AUTOPLAY_BLOWS: [u64; 2] = [1500, 1700];
/// Guard presses ahead of the Shadow's claws seen at ticks 1194 and 1361
/// in earlier unattended runs, and Square for Retaliating Slash out of the
/// blow struck at 1700.
pub const AUTOPLAY_GUARDS: [u64; 3] = [1170, 1340, 1720];
/// The last stretch leaves Sora standing so an enemy can attack him.
/// The index that holds the item pictures.
pub const PICTURE_INDEX: &str = "Image/dt/kh2_fifth.hed";
pub const AUTOPLAY_END: u64 = 9400;
/// A shown-pose change above this many units in one frame is logged.
pub const POSE_JUMP_LOG: f32 = 6.;
pub const AUTOPLAY_WARMUP_FRAMES: u64 = 30;

#[allow(clippy::too_many_arguments)]
pub fn simulate(
    mut rig: ResMut<CameraRig>,
    mut game: ResMut<Game>,
    hud: Option<ResMut<Hud>>,
    mut area: Option<ResMut<AreaRes>>,
    skate: Res<crate::skate::Skate>,
    mut camp: Option<ResMut<CampRes>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    mut targeting: ResMut<enemy_target::Targeting>,
    tutorial: Option<Res<field_tutorial::FieldTutorial>>,
) {
    let tick = game.tick;
    // Preloading: every Drive form's kit is built ahead, one at a time, so
    // a form change never waits on its load (`crate::preload`).
    if crate::preload::wanted()
        && let Some(d) = game.drive.as_mut()
    {
        d.preload();
    }
    // `KH2RW_TOUR_DRIVE`: the Drive tour works the deck while it opens a
    // form, takes a limit or reverts.
    let drive_buttons = drive_tour::press(
        &mut game,
        hud.as_ref().and_then(|h| h.menu.as_ref()).map(|m| &m.menu),
    );
    let deck_buttons = if let Some(b) = drive_buttons {
        b
    } else if game.deck_tour {
        deck_tour::press(tick)
    } else if game.summon_tour {
        summon_tour::press(tick)
    } else if game.limit_tour {
        // While a limit offers a row and no reaction command, the tour walks
        // the cursor onto it.
        // While reaction commands keep coming the tour only presses Triangle;
        // the rows' commands are taken once none has been offered for a while.
        let running = game.party_limit.as_ref().is_some_and(|r| {
            r.special_deck().is_some() || tick > r.last_reaction + limit_tour::REACTION_QUIET
        });
        if limit_tour::lock(tick) {
            game.lock_queued = true;
        }
        let seek = game
            .party_limit
            .as_ref()
            .is_some_and(|r| tick > r.last_reaction + limit_tour::REACTION_QUIET)
            && hud.as_ref().and_then(|h| h.menu.as_ref()).is_some_and(|m| {
                let o = m.menu.overridden;
                o.iter().any(|&b| b) && !o.get(m.menu.cursor).copied().unwrap_or(false)
            });
        limit_tour::press(tick, running, seek)
    } else {
        field_command_menu::Buttons::default()
    };
    let scripted_menu =
        game.deck_tour || game.limit_tour || game.summon_tour || drive_buttons.is_some();
    let (up, down) = if scripted_menu {
        (deck_buttons.up, deck_buttons.down)
    } else if game.ability_tour.is_some()
        || game.enemy_tour
        || game.enemy_battle_tour
        || game.sephiroth_tour
        || game.magic_tour
    {
        (false, false)
    } else if game.autoplay.is_some() {
        // (7690: back to Attack for the Drive forms' combos.)
        (tick == 7690, tick == 980)
    } else {
        let queued = (game.menu_up_queued, game.menu_down_queued);
        game.menu_up_queued = false;
        game.menu_down_queued = false;
        queued
    };
    let (stick, jump, decide) = if scripted_menu {
        (Vec2::ZERO, false, deck_buttons.decide)
    } else if game.sephiroth_tour {
        sephiroth::tour_input(&game, tick)
    } else if game.enemy_battle_tour {
        // A ride tour stops the tour's attacks once it drops Sora, so only its
        // stick moves him.
        let attack = enemy_battle_tour::attack_pressed(tick) && !ride_tour_holds(tick);
        (Vec2::ZERO, false, attack)
    } else if game.enemy_tour {
        (Vec2::ZERO, false, false)
    } else if game.party_anim_tour {
        (party_anim_tour::stick(tick), false, false)
    } else if game.place_tour {
        (Vec2::ZERO, false, false)
    } else if game.outfit_tour.is_some() {
        (outfit::tour_stick(tick), false, false)
    } else if game.magic_tour {
        (
            Vec2::from_array(magic_tour::stick(tick, game.magic_shift)),
            magic_tour::jump(tick, game.magic_shift),
            magic_tour::attack(tick, game.magic_shift)
                || game.limit_form_tour
                    && limit_form_tour::attack(
                        tick,
                        game.sora.player.action == Action::GuardRecoil,
                    ),
        )
    } else if let Some(tour) = &game.ability_tour {
        (
            Vec2::ZERO,
            tick == tour.close + 60,
            tour.attacks.contains(&tick),
        )
    } else if game.autoplay.is_some() {
        if game.autoplay_end == AUTOPLAY_TALK_END || game.npc_tour {
            // The talk room's and the townspeople's unattended runs stand still.
            (Vec2::ZERO, false, false)
        } else {
            autoplay_input(tick)
        }
    } else {
        // The left-stick vector past the game's 60-unit dead zone (up is
        // negative in PADDATA), magnitude capped at 1.
        let [x, y, magnitude] = controller::analog(game.pad_data.left);
        let stick = Vec2::new(x, -y).normalize_or_zero() * magnitude;
        let queued = (game.jump_queued, game.attack_queued);
        game.jump_queued = false;
        game.attack_queued = false;
        (stick, queued.0, queued.1)
    };
    game.decide_now = decide;
    // Field talk locks control (player+0xdc8 → +0x40 bit 0); an area
    // change zeroes the pad while DAT_142a10500 is set (FUN_1403b2340).
    // Riding the skateboard hands the pad to the Skate 3 skater.
    // FUN_1403de460 holds Sora (player +0x120 |= 0x104) until the summon is
    // out (FUN_1403de610 clears it).
    let talking = game.talking
        || area.as_deref().is_some_and(|a| a.transition.is_some())
        || skate.riding()
        || skateboard_room::riding()
        || carpet_room::riding()
        || minigame_room::holds_sora()
        || game.summon.as_ref().is_some_and(|s| s.holds_sora);
    let (stick, jump, decide) = if talking {
        (Vec2::ZERO, false, false)
    } else {
        (stick, jump, decide)
    };
    // A won mission locks the commands (DAT_142a11400 bit 1 dims every row
    // without flag bit 5, FUN_1403b6cf0).
    let decide = decide && !game.battle_won;
    let (up, down) = if talking { (false, false) } else { (up, down) };
    // First person: the "is moving" predicates the idle and run states test
    // (FUN_1403a7830, FUN_1403a8f00) are false, so the left stick starts no
    // walk or run [I: read from those two predicates, not from a capture].
    let stick = if rig.camera.first_person {
        Vec2::ZERO
    } else {
        stick
    };
    // [Tour aid] `KH2RW_TOUR_HANG=x,y,z,yaw,drop,climb`: Sora is dropped at
    // (x, y, z) facing `yaw` on tick `drop` and the stick points up for ten
    // ticks from `climb`.
    let tour_hang = tour_hang();
    if let Some(t) = tour_hang
        && tick == t.drop
    {
        game.sora.player.tour_drop(t.at, t.yaw);
    }
    // [Tour aid] `KH2RW_TOUR_RIDE=<tick>,<actor>[,<stick from>]`: on `tick`
    // Sora is dropped 60 above the middle of the actor's largest floor
    // polygon, to ride its meshes; from `stick from` the stick pushes
    // forward, toward an edge.
    let tour_ride = tour_ride();
    if let Some((at, actor, _)) = tour_ride
        && tick == at
        && let RoomWorld::Map(map) = &game.world
    {
        let point = map.collider_floor_point(actor);
        if let Some([x, y, z]) = point {
            let yaw = game.sora.player.yaw;
            game.sora.player.tour_drop([x, y + 60., z], yaw);
        }
        let record =
            serde_json::json!({"event":"tour_ride_drop","tick":tick,"actor":actor,"at":point});
        game.event(record);
    }
    let stick = match tour_ride {
        // `KH2RW_TOUR_RIDE_STICK=<x>,<y>`: another stick than straight up.
        Some((_, _, Some(from))) if tick >= from => std::env::var("KH2RW_TOUR_RIDE_STICK")
            .ok()
            .and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
            })
            .unwrap_or(Vec2::Y),
        _ => stick,
    };
    let stick = match tour_hang {
        Some(t) if (t.climb..t.climb + 10).contains(&tick) => Vec2::Y,
        _ => stick,
    };
    // The raw stick pointing up (pad +0xb54 < 0 with a magnitude): the
    // ledge hang's climb request (FUN_1403a8fa0, action 2).
    let stick_up = stick.y > 0. && stick.length() > 0.;
    // Camera-relative stick: forward is the view direction on the ground,
    // right is screen right.
    let eye = from_world(rig.camera.eye);
    let look_at = from_world(rig.camera.look_at);
    let forward = (look_at - eye).xz().normalize_or(Vec2::NEG_Y);
    let right = Vec2::new(-forward.y, forward.x);
    let direction = forward * stick.y + right * stick.x;
    // Unattended area runs head for an exit that does not lead back to the
    // previous area, so each run walks a chain of areas.
    let (direction, stick) = match area
        .as_deref()
        .filter(|a| a.explore && game.autoplay.is_some())
    {
        Some(a) if a.pending.is_none() && a.transition.is_none() => {
            let p = game.sora.player.position;
            match area::exit_target(&a.current.state, a.previous, [p[0], p[2]]) {
                Some(d) => (Vec2::from_array(d), Vec2::Y),
                None => (direction, stick),
            }
        }
        _ => (direction, stick),
    };
    // The decide button executes the command under the cursor; Attack
    // (icon 1) is the only command this room implements.
    let mut cursor_moved = false;
    let back = (std::mem::take(&mut game.back_queued) || deck_buttons.back) && !talking;
    let left = (std::mem::take(&mut game.deck_queued) || deck_buttons.left) && !talking;
    let right = (std::mem::take(&mut game.open_queued) || deck_buttons.right) && !talking;
    let face = if talking {
        0
    } else {
        std::mem::take(&mut game.face_queued) | deck_buttons.face
    };
    // Mickey's deck (mode 1, DAT_1405cc458): Square takes Pearl.
    let face = if game.mickey.as_ref().is_some_and(|m| !m.fell)
        && face & player::mickey::PEARL_FACE_BIT != 0
    {
        mickey::press(&mut game, player::mickey::command::PEARL);
        face & !player::mickey::PEARL_FACE_BIT
    } else {
        face
    };
    // The limit tour: full MP before each limit, and Trinity Limit.
    if game.limit_tour {
        if limit_tour::refill(tick) {
            game.sora.player.mp.cur = game.sora.player.mp.max;
            game.sora.player.mp.remaining = 0.;
            game.sora.player.mp.total = 0.;
            game.sora.player.mp_charging = false;
            // [Tour setup] Sora stands STAND_OFF units in front of the
            // Shadow, facing it, as a player would walk up before a limit.
            if let Some(rt) = game.enemy.as_ref() {
                let e = rt.enemy.position;
                game.sora.player.position = [e[0], e[1], e[2] + limit_tour::STAND_OFF];
                game.sora.player.yaw = std::f32::consts::PI;
            }
        }
        if tick == 1
            && let Some(&bit) = game
                .second_deck
                .as_ref()
                .and_then(|d| d.ability_bits.get(&limit_tour::TRINITY_ABILITY))
        {
            game.sora.player.abilities.set(bit);
        }
    }
    // The deck and summon tours own the summon charms.
    if (game.deck_tour || game.summon_tour)
        && tick == 1
        && let Some(it) = game.items.as_mut()
    {
        for c in deck_tour::CHARMS {
            it.stock.insert(c, 1);
        }
    }
    let world_index = area.as_deref().map(|a| a.current.world);
    let mut attack = decide;
    let mut sub_was_open = false;
    let mut menu_cast = None;
    let mut menu_item = None;
    let mut denied = false;
    if let Some(mut h) = hud
        && let Some(m) = h.menu.as_mut()
    {
        // Magic row colour (command-01 section 0.6: 5 without spells, 1
        // when every entry is unusable) and the open submenu's rows.
        if let Some(mg) = game.magic.as_ref() {
            let list = mg.menu_list(&game.sora.player.mp);
            if let Some(row) = m.menu.items.get_mut(1) {
                row.colour = if list.is_empty() {
                    5
                } else if list.iter().all(|c| c.1 >= 4) {
                    1
                } else {
                    0
                };
            }
            if let Some(sub) = m.menu.sub.as_mut()
                && sub.kind == 1
            {
                for (item, (_, c)) in sub.items.iter_mut().zip(&list) {
                    item.colour = *c;
                }
            }
        }
        // Items row: 5 without items, 1 when every row is unusable.
        if let Some(it) = game.items.as_ref() {
            let list = it.menu_list(game.sora.player.in_air());
            if let Some(row) = m.menu.items.get_mut(2) {
                row.colour = if list.is_empty() {
                    5
                } else if list.iter().all(|c| c.1 >= 4) {
                    1
                } else {
                    0
                };
            }
        }
        // The command manager's reaction slot (reaction_command.rs) and the
        // prompt's pen for this layout (FUN_140153850).
        m.menu.reaction = reaction_command::menu_reaction(&game);
        m.menu.reaction_pen = field_command_menu::reaction_pen(
            m.layout.as_deref().unwrap_or_default(),
            m.menu.list_mode,
            m.menu.list.is_some() && !m.menu.shortcut_up(),
        );
        // A Drive form greys the commands its mask disables (FUN_1403b6cb0:
        // Magic in Valor, Limit and Antiform, Items in Antiform), and
        // Wisdom's Attack row is "Shoot" (0x16d).
        if let Some(d) = game.drive.as_ref() {
            for (row, cmd) in [(1usize, 2u16), (2, 3)] {
                if d.masked(cmd)
                    && let Some(r) = m.menu.items.get_mut(row)
                {
                    r.colour = 5;
                }
            }
            if let (Some(r), Some(label)) = (m.menu.items.get_mut(0), d.attack_label()) {
                r.label = label;
            }
            // Limit Form's Magic slot is "Limit" (FUN_1403f36c0).
            if let Some(r) = m.menu.items.get_mut(1) {
                if d.limit_form() {
                    r.label = d.src.names.get(&0x2c3).cloned().unwrap_or_default();
                    r.colour = if d.limit_running { 5 } else { 0 };
                } else if !d.src.magic_label.is_empty() {
                    r.label = d.src.magic_label.clone();
                }
            }
        }
        // The Drive row: "Drive" opening the forms (submenu 3), or "Revert"
        // in a form (FUN_1403f36c0), and the open submenu's colours.
        if let Some((label, colour, opens)) = drive_room::menu_row(&game) {
            if let Some(row) = m.menu.items.get_mut(3) {
                row.label = label;
                row.colour = colour;
            }
            if let Some(o) = m.menu.opens.get_mut(3) {
                *o = opens.then_some(3);
            }
            if let (Some(sub), Some(d)) = (m.menu.sub.as_mut(), game.drive.as_ref())
                && sub.kind == 3
            {
                for (item, (_, _, c)) in sub.items.iter_mut().zip(d.menu(&game.sora.player.drive)) {
                    item.colour = c;
                }
            }
        }
        // Riding a board (FUN_1404064d0): the menu's rows are the mode's
        // three commands, the fourth stays empty.
        if let Some(rows) = skateboard_room::menu().or_else(minigame_room::vehicle_menu) {
            let names = game.reaction_commands.as_ref().map(|r| &r.names);
            for (i, row) in m.menu.items.iter_mut().enumerate() {
                match rows.get(i) {
                    Some(cmd) => {
                        row.label = names.and_then(|n| n.get(cmd)).cloned().unwrap_or_default();
                        row.colour = 0;
                    }
                    None => {
                        row.label.clear();
                        row.colour = 5;
                    }
                }
            }
            for o in m.menu.opens.iter_mut() {
                *o = None;
            }
        }
        // The second deck's rows and open list, and the art set: battle
        // style 1 while the battle flag is on (DAT_142a11404).
        let deck_room = second_deck::room(&game, world_index);
        second_deck::refresh(&game, &mut m.menu, &deck_room);
        if game.second_deck.is_none() {
            m.menu.hold_first_deck();
        } else {
            m.menu.locked = false;
        }
        m.menu.style = usize::from(second_deck::battle(&game));
        // A party limit's commands (FUN_1403b0f20 with FUN_1403b2660): record
        // 0 takes the row of the Attack kind (icon 1), record 2 the Limit
        // row (command 0x51), with the override art; record 1 is the
        // reaction command. The cursor keeps its row (FUN_1403b11e0).
        let limit_running = game.party_limit.is_some();
        // An enemy's script holding the decks (`command_override_top`,
        // records 3..6; reaction_command::enemy_deck), unless a limit's or a
        // summon's commands hold the menu.
        let enemy_deck = (!limit_running && summon::offers(&game).is_none())
            .then(|| reaction_command::enemy_deck(&gallery.actors))
            .flatten();
        // The top deck's rows as they were when the limit took the menu; they
        // come back when it ends.
        if limit_running || enemy_deck.is_some() || mickey_deck::on(&game) {
            if game.deck_saved.is_none() {
                game.deck_saved = Some((m.menu.items.clone(), m.menu.opens.clone()));
            }
        } else if let Some((items, opens)) = game.deck_saved.take() {
            m.menu.items = items;
            m.menu.opens = opens;
        }
        // [Tour setup] Each limit of the tour starts from the deck's top row
        // with no list open.
        if game.limit_tour && limit_tour::refill(tick) {
            m.menu.cursor = 0;
            m.menu.close_sub();
        }
        m.menu.overridden = [false; 8];
        let was_shortcut = m.menu.shortcut_up();
        m.menu.list = None;
        let mut records = [None; 8];
        // A party limit's offers, or else the summon's script's
        // (`command_override` on records 0, 1, 2).
        let offers = game
            .party_limit
            .as_ref()
            .map(|run| run.offers)
            .or_else(|| summon::offers(&game));
        // An enemy's script on record 0 or 2 (Xaldin's Jump in the Attack
        // row): the same rows take its commands.
        let enemy_rows = if offers.is_none() && enemy_deck.is_none() {
            let mut o = [None; 8];
            for r in [0, 2] {
                o[r] = reaction_command::enemy_record(&gallery.actors, r).map(|x| x.1);
            }
            o.iter().any(Option::is_some).then_some(o)
        } else {
            None
        };
        if let Some(offers) = offers.or(enemy_rows) {
            let deck = game.second_deck.as_ref();
            let name = |cmd: u16| {
                deck.and_then(|d| d.names.get(&cmd).cloned())
                    .or_else(|| {
                        game.reaction_commands
                            .as_ref()
                            .and_then(|c| c.names.get(&cmd).cloned())
                    })
                    .unwrap_or_default()
            };
            let second = m.menu.kind == field_command_menu::SECOND_DECK;
            for (row, record) in [(0, 0), (second_deck::LIMIT_ROW, 2)] {
                let Some(cmd) = offers[record] else {
                    continue;
                };
                // The Limit row is the second deck's.
                if record == 2 && !second {
                    continue;
                }
                let item = Item {
                    label: name(cmd),
                    icon: deck
                        .and_then(|d| d.commands.get(&cmd))
                        .map_or(1, |c| c.icon),
                    colour: 0,
                };
                let rows = if second {
                    &mut m.menu.second
                } else {
                    &mut m.menu.items
                };
                if let Some(r) = rows.get_mut(row) {
                    *r = item;
                    m.menu.overridden[row] = true;
                    records[row] = Some(if enemy_rows.is_some() {
                        reaction_command::ENEMY_DECK + reaction_command::ENEMY_RECORD + record
                    } else {
                        record
                    });
                }
                // The command in its place opens no list.
                let opens = if second {
                    &mut m.menu.second_opens
                } else {
                    &mut m.menu.opens
                };
                if let Some(o) = opens.get_mut(row) {
                    *o = None;
                }
            }
        }
        // FUN_1403f36c0 / FUN_1403f3860: both decks are the four records
        // (FUN_1403b0f20 for each), and FUN_1403b2910 closed any list.
        if let Some((_, rows)) = enemy_deck {
            let names = game.reaction_commands.as_ref().map(|c| &c.names);
            let deck = game.second_deck.as_ref();
            let items: Vec<Item> = rows
                .iter()
                .map(|cmd| Item {
                    label: names.and_then(|n| n.get(cmd).cloned()).unwrap_or_default(),
                    icon: deck.and_then(|d| d.commands.get(cmd)).map_or(1, |c| c.icon),
                    colour: 0,
                })
                .collect();
            m.menu.close_sub();
            // [Tour setup] An unattended enemy run puts the cursor on the
            // row that does something (dispatcher case not 0).
            if game.enemy_battle_tour
                && enemy_battle_tour::mashes()
                && let Some(k) = rows.iter().position(|cmd| {
                    game.reaction_commands
                        .as_ref()
                        .and_then(|c| c.rows.get(cmd))
                        .is_some_and(|r| r.exec != 0)
                })
            {
                m.menu.cursor = k;
            }
            m.menu.items = items.clone();
            m.menu.opens = vec![None; rows.len()];
            m.menu.second = items;
            m.menu.second_opens = vec![None; rows.len()];
            m.menu.overridden = [true, true, true, true, false, false, false, false];
            for (k, r) in records.iter_mut().take(rows.len()).enumerate() {
                *r = Some(reaction_command::ENEMY_DECK + k);
            }
        }
        // Trinity Limit's special deck (mode 3: FUN_1403b19b0 over
        // DAT_142ae9ab0), or Chicken Little's (mode 5), takes the shown
        // deck's rows.
        let special = game
            .party_limit
            .as_ref()
            .and_then(|r| r.special_deck())
            .or_else(|| summon::special_deck(&game))
            .or_else(|| mickey_deck::rows(&game));
        if let Some(rows) = special {
            let deck = game.second_deck.as_ref();
            let items: Vec<Item> = rows
                .iter()
                .map(|&(cmd, _)| Item {
                    label: deck
                        .and_then(|d| d.names.get(&cmd).cloned())
                        .or_else(|| mickey_deck::name(&game, cmd))
                        .unwrap_or_default(),
                    icon: deck
                        .and_then(|d| d.commands.get(&cmd))
                        .map_or(1, |c| c.icon),
                    colour: 0,
                })
                .collect();
            let n = rows.len();
            if m.menu.kind == field_command_menu::SECOND_DECK {
                m.menu.second = items;
                m.menu.second_opens = vec![None; n];
            } else {
                m.menu.items = items;
                m.menu.opens = vec![None; n];
            }
            m.menu.overridden = [false; 8];
            records = [None; 8];
            let base = mickey_deck::record_base(&game);
            for (k, r) in records.iter_mut().take(n).enumerate() {
                *r = Some(base + k);
            }
            // FUN_1403b19b0's overrides on his rows (mickey_deck.rs): an
            // Attack-kind row takes record 0's command, Limit record 2's.
            if base == mickey_deck::RECORD {
                let icon = |cmd: u16| deck.and_then(|d| d.commands.get(&cmd)).map(|c| c.icon);
                for (k, record, cmd) in mickey_deck::overrides(&rows, icon, offers.or(enemy_rows)) {
                    let label = deck
                        .and_then(|d| d.names.get(&cmd).cloned())
                        .or_else(|| mickey_deck::name(&game, cmd))
                        .unwrap_or_default();
                    let item = Item {
                        label,
                        icon: icon(cmd).unwrap_or(1),
                        colour: 0,
                    };
                    let list = if m.menu.kind == field_command_menu::SECOND_DECK {
                        &mut m.menu.second
                    } else {
                        &mut m.menu.items
                    };
                    if let Some(row) = list.get_mut(k) {
                        *row = item;
                        m.menu.overridden[k] = true;
                        records[k] = Some(if enemy_rows.is_some() {
                            reaction_command::ENEMY_DECK + reaction_command::ENEMY_RECORD + record
                        } else {
                            record
                        });
                    }
                }
            }
            // Deck mode 0xE (FUN_1403b1780) with the limit file's `comd`
            // art: the list path, rows taken by their selector's button.
            let limit = game
                .party_limit
                .as_ref()
                .map(|r| r.hud_values().0)
                .or_else(|| summon::hud_values(&game).map(|h| h.0));
            if limit.is_some_and(|l| game.party_limits.limits[l].menu_sheet.is_some()) {
                m.menu.list = Some(rows.iter().map(|r| r.1 as u8).collect());
                m.menu.list_mode = if game.party_limit.is_some() {
                    3
                } else {
                    summon::special_mode(&game).unwrap_or(5)
                };
            } else if base == mickey_deck::RECORD {
                // King Mickey's deck (mode 1) on his own `comd`.
                m.menu.list = Some(rows.iter().map(|r| r.1 as u8).collect());
                m.menu.list_mode = mickey_deck::MODE;
            }
        }
        // L1 over any deck but a limit's or summon's (FUN_1403f2470).
        let free_deck = offers.is_none() && m.menu.list.is_none() && enemy_deck.is_none();
        shortcut_menu::update(&mut game, &mut m.menu, was_shortcut, free_deck && !talking);
        // [Test-room choice] While a limit runs only its rows are taken:
        // the checks other commands make during a limit are not traced.
        // [Tour setup] The tour's decide presses the top row's button in a
        // list-mode deck.
        let face = match m.menu.list.as_ref().and_then(|l| l.first()) {
            Some(&s) if scripted_menu && decide && (1..=4).contains(&s) => face | 1 << (s - 1),
            _ => face,
        };
        // The shortcut's own presses are taken below, by their slot.
        let face = if m.menu.shortcut_up() { 0 } else { face };
        let on_offer = records.get(m.menu.cursor).copied().flatten().is_some();
        let (decide, right) = if limit_running && m.menu.sub.is_none() && !on_offer {
            (false, false)
        } else {
            (decide, right)
        };
        sub_was_open = m.menu.sub.is_some();
        let before = (
            m.menu.kind,
            m.menu.cursor,
            m.menu.sub.as_ref().map(|s| s.cursor),
        );
        let decision = m.menu.press(field_command_menu::Buttons {
            up,
            down,
            decide,
            back,
            left,
            right,
            face,
        });
        cursor_moved = (
            m.menu.kind,
            m.menu.cursor,
            m.menu.sub.as_ref().map(|s| s.cursor),
        ) != before;
        attack = decision == Decision::Execute(0)
            && !limit_running
            && enemy_deck.is_none()
            && enemy_rows.is_none()
            && m.menu.rows().first().is_some_and(|i| i.icon == 1);
        // A row a limit's command took runs that command, not the row's own.
        let mut took_offer = false;
        if let Decision::Execute(row) = decision
            && let Some(record) = records.get(row).copied().flatten()
        {
            match record.checked_sub(reaction_command::ENEMY_DECK) {
                Some(k) => game.reaction.deck_pick = Some(k),
                None if mickey_deck::is_record(record) => {
                    attack |= mickey_deck::take(&mut game, record);
                }
                None => game.limit_decide = Some(record),
            }
            took_offer = true;
        }
        // The command menu's own sounds (magicsfx-01 §5): a sub-menu push
        // plays se000 #3 (FUN_1403b2800 with its play flag), and backing out
        // of a sub-menu plays #4 (FUN_1403b20f0 with its play flag). Running
        // a command plays no menu sound (#2 is the dialogue choice's decide).
        // Opening and executing reset the cursor, which is not a move.
        match decision {
            Decision::Open(_) => {
                cursor_moved = false;
                game.sound_queue.push((SE_OPEN, "menu_open"));
            }
            Decision::Execute(_) | Decision::ExecuteSub { .. } => cursor_moved = false,
            Decision::Closed => {
                cursor_moved = false;
                game.sound_queue.push((SE_CLOSE, "menu_close"));
            }
            // The deck swap plays se000 #20 (FUN_1401dd170(0x14)); a cursor
            // move in the same frame plays its own sound.
            Decision::Toggled => {
                cursor_moved = m.menu.cursor != before.1;
                game.sound_queue.push((SE_DECK, "menu_deck"));
                game.event(serde_json::json!({"event":"command_deck","tick":tick,
                    "kind":m.menu.kind,"cursor":m.menu.cursor}));
            }
            _ => {}
        }
        // The second deck opens its own lists; what is left (Attack, an
        // unusable row) goes on like the top deck's.
        let decision = if took_offer {
            Decision::None
        } else if m.menu.kind == field_command_menu::SECOND_DECK {
            second_deck::decide(&mut game, &mut m.menu, decision, &deck_room)
        } else {
            decision
        };
        // The final ride's deck row goes to the vehicle (minigame_room.rs).
        let decision = match (decision, minigame_room::vehicle_menu()) {
            (Decision::Execute(row) | Decision::Open(row), Some(rows)) => {
                if let Some(&cmd) = rows.get(row) {
                    minigame_room::vehicle_choose(cmd);
                }
                Decision::None
            }
            (d, _) => d,
        };
        // A riding menu row goes to the board's script (skateboard_room.rs).
        let decision = match (decision, skateboard_room::menu()) {
            (Decision::Execute(row) | Decision::Open(row), Some(rows)) => {
                if let Some(&cmd) = rows.get(row) {
                    skateboard_room::choose(cmd);
                }
                Decision::None
            }
            (d, _) => d,
        };
        match decision {
            // Limit Form: the Magic slot is "Limit" (0x2c3, submenu 12).
            Decision::Open(1) if game.drive.as_ref().is_some_and(|d| d.limit_form()) => {
                let time = game.sora.player.drive.time;
                if let Some(d) = game.drive.as_ref() {
                    let items = d
                        .limit_rows(time)
                        .into_iter()
                        .map(|(cmd, colour)| Item {
                            label: d.src.names.get(&cmd).cloned().unwrap_or_default(),
                            icon: d.src.commands.get(&cmd).map_or(7, |c| c.icon),
                            colour,
                        })
                        .collect();
                    m.menu.open_sub(12, items);
                }
            }
            Decision::ExecuteSub { row: 1, index }
                if game.drive.as_ref().is_some_and(|d| d.limit_form()) =>
            {
                if let Some(d) = game.drive.as_mut() {
                    d.limit_request = player::limit_form::LIMITS.get(index).copied();
                }
            }
            Decision::Open(1) => {
                let mp = game.sora.player.mp;
                if let Some(mg) = game.magic.as_mut() {
                    let list = mg.menu_list(&mp);
                    let items = list
                        .iter()
                        .map(|&(t, colour)| {
                            let cmd = mg.current(t).map(|r| r.command).unwrap_or(0);
                            Item {
                                label: mg.src.names.get(&cmd).cloned().unwrap_or_default(),
                                icon: mg.src.commands.get(&cmd).map_or(0, |c| c.icon),
                                colour,
                            }
                        })
                        .collect();
                    mg.menu_types = list.iter().map(|l| l.0).collect();
                    m.menu.open_sub(1, items);
                }
            }
            Decision::Open(2) => {
                let air = game.sora.player.in_air();
                let g = &mut *game;
                let (items, magic) = (&mut g.items, &g.magic);
                if let (Some(it), Some(mg)) = (items.as_mut(), magic.as_ref()) {
                    let list = it.menu_list(air);
                    let items = list
                        .iter()
                        .map(|&(slot, colour)| {
                            let cmd = it.command_of(slot).unwrap_or(0);
                            Item {
                                label: mg.src.names.get(&cmd).cloned().unwrap_or_default(),
                                icon: mg.src.commands.get(&cmd).map_or(0, |c| c.icon),
                                colour,
                            }
                        })
                        .collect();
                    it.menu_slots = list.iter().map(|l| l.0).collect();
                    m.menu.open_sub(2, items);
                }
            }
            Decision::ExecuteSub { row: 2, index } => {
                menu_item = game
                    .items
                    .as_ref()
                    .and_then(|it| it.menu_slots.get(index).copied());
            }
            Decision::ExecuteSub { row: 1, index } => {
                // A spell whose command opens a submenu (Cure, submenu 4)
                // first asks for the party member (FUN_1403f22e0).
                let picked = game.magic.as_ref().and_then(|mg| {
                    let t = *mg.menu_types.get(index)?;
                    let cmd = mg.src.commands.get(&mg.current(t)?.command)?;
                    Some((t, cmd.submenu))
                });
                match picked {
                    Some((_, 4)) if !game.party.is_empty() => {
                        let mg = game.magic.as_ref().expect("magic");
                        let name = |id: u16| mg.src.names.get(&id).cloned().unwrap_or_default();
                        let mut items = vec![Item {
                            label: name(magic_room::MEMBER_NAMES),
                            icon: 0,
                            colour: 0,
                        }];
                        for (i, member) in game.party.iter().enumerate() {
                            items.push(Item {
                                label: name(magic_room::MEMBER_NAMES + 1 + i as u16),
                                icon: 0,
                                colour: if member.stored || member.hp <= 0 {
                                    5
                                } else {
                                    0
                                },
                            });
                        }
                        game.cure_pick = Some(index);
                        m.menu.open_sub(4, items);
                    }
                    _ => {
                        menu_cast = game
                            .magic
                            .as_ref()
                            .and_then(|mg| mg.menu_types.get(index).copied());
                    }
                }
            }
            // The party list: the picked member is the Cure's target.
            Decision::ExecuteSub { row: 0, index } if game.cure_pick.is_some() => {
                let pick = game.cure_pick.take();
                menu_cast = game
                    .magic
                    .as_ref()
                    .and_then(|mg| mg.menu_types.get(pick?).copied());
                game.cure_target = index;
            }
            // Backing out of the list returns to the Magic list.
            Decision::Closed if game.cure_pick.take().is_some() => {
                let mp = game.sora.player.mp;
                if let Some(mg) = game.magic.as_mut() {
                    let list = mg.menu_list(&mp);
                    let items = list
                        .iter()
                        .map(|&(t, colour)| {
                            let cmd = mg.current(t).map(|r| r.command).unwrap_or(0);
                            Item {
                                label: mg.src.names.get(&cmd).cloned().unwrap_or_default(),
                                icon: mg.src.commands.get(&cmd).map_or(0, |c| c.icon),
                                colour,
                            }
                        })
                        .collect();
                    mg.menu_types = list.iter().map(|l| l.0).collect();
                    m.menu.open_sub(1, items);
                }
            }
            Decision::Open(3) => {
                let gauge = game.sora.player.drive;
                if let Some(d) = game.drive.as_mut() {
                    let list = d.menu(&gauge);
                    let items = list
                        .iter()
                        .map(|&(_, cmd, colour)| Item {
                            label: d.src.names.get(&cmd).cloned().unwrap_or_default(),
                            icon: d.src.commands.get(&cmd).map_or(4, |c| c.icon),
                            colour,
                        })
                        .collect();
                    d.menu_forms = list.iter().map(|l| l.0).collect();
                    m.menu.open_sub(3, items);
                }
            }
            Decision::ExecuteSub { row: 3, index } => {
                if let Some(d) = game.drive.as_mut() {
                    d.request = d.menu_forms.get(index).copied();
                }
            }
            // Revert (Execute 5, FUN_140405440).
            Decision::Execute(3) => {
                if let Some(d) = game.drive.as_mut() {
                    d.request = Some(0);
                }
            }
            Decision::Invalid => denied = true,
            _ => {}
        }
    }
    // Circle backs out of a submenu instead of jumping.
    let jump = jump && !sub_was_open;
    // Cursor moves play system sound 1 (FUN_1403bc640/FUN_1403b11e0).
    if cursor_moved {
        game.sound_queue.push((SE_CURSOR, "menu_cursor"));
    }
    if denied {
        game.sound_queue.push((5, "menu_denied"));
    }
    // Guard (Square): F or the pad's west button; unattended runs guard
    // just before two of the Shadow's claws.
    let guard = if game.autoplay.is_some() {
        let claw = game.enemy.as_ref().is_some_and(|rt| {
            matches!(
                rt.enemy.current_act(),
                Some(shadow::ActKind::ClawL | shadow::ActKind::ClawR | shadow::ActKind::ClawF)
            )
        });
        let guarding = matches!(game.sora.player.action, Action::Guard | Action::GuardRecoil);
        !game.magic_tour && !game.sephiroth_tour && AUTOPLAY_GUARDS.contains(&tick)
            || game.limit_form_tour && limit_form_tour::guard(tick, claw, guarding)
            || game.magic_tour && magic_tour::guard(tick, game.magic_shift).0
            || game.enemy_battle_tour
                && enemy_battle_tour::guard_pressed(tick)
                && !ride_tour_holds(tick)
    } else {
        std::mem::take(&mut game.guard_queued)
    } && !talking;
    // The Jump button up this tick (logical 0x100 not held): cuts a rising
    // jump. Unattended runs hold it.
    let jump_up = game.autoplay.is_none() && game.pad.held & 0x100 == 0;
    let toggle = std::mem::take(&mut game.lock_queued);
    if toggle {
        game.camera_watch = None;
    }
    let cycle = std::mem::take(&mut game.cycle_queued);
    let before = targeting.holder.target;
    let mut selected = enemy_target::select(&game, &gallery, &mut targeting, toggle, cycle, 1.);
    if attack {
        selected = enemy_target::acquire(&game, &gallery, &mut targeting);
    }
    if before != selected.id || toggle || cycle {
        game.event(serde_json::json!({"event":"target_changed","tick":tick,"target":format!("{:?}",selected.id),"locked":selected.locked}));
    }
    game.selected_target = selected.target.map(|t| t.centre);
    // The lock plays se000 #7 as it engages (also when the lock moves to
    // another actor) and #8 when the toggle or an untargetable target releases it.
    let other_actor = match (before, selected.id) {
        (
            Some(enemy_target::TargetId::Gallery(a, _)),
            Some(enemy_target::TargetId::Gallery(b, _)),
        ) => a != b,
        (Some(old), Some(new)) => std::mem::discriminant(&old) != std::mem::discriminant(&new),
        _ => false,
    };
    if selected.locked && (!game.target_locked || other_actor) {
        game.sound_queue.push((SE_LOCK, "lock_on"));
    } else if !selected.locked
        && game.target_locked
        && (toggle
            || before.is_some_and(|id| enemy_target::untargetable_but_present(&game, &gallery, id)))
    {
        game.sound_queue.push((SE_UNLOCK, "lock_off"));
    }
    game.target_locked = selected.locked;
    // FUN_1403d7520: the hop's vector is the target's TARGET point minus
    // Sora's own (his TARGET shape's point, not his feet).
    let hop_vector = selected.target.map(|s| {
        let p = enemy_target::player_targetcentre(&game).unwrap_or(game.sora.player.position);
        [s.centre[0] - p[0], s.centre[1] - p[1], s.centre[2] - p[2]]
    });
    let target = selected.target.map(|s| {
        let p = game.sora.player.position;
        [
            s.centre[0] - p[0],
            s.centre[1] - p[1],
            s.centre[2] - p[2],
            game.enemy
                .as_ref()
                .map_or(s.radius, |rt| match selected.id {
                    Some(enemy_target::TargetId::Legacy(_)) => rt.target_reach,
                    _ => s.radius + rt.sora_target_radius,
                }),
        ]
    });
    let shapes = selected.shapes;
    let mut nearby = [None; 4];
    for (slot, t) in nearby.iter_mut().zip(&shapes) {
        *slot = Some(*t);
    }
    // An outside driver: a hold, a bench, a script, two more buttons.
    let room_hooks = hooks();
    let frozen = (room_hooks.frozen)(&game);
    let drive = (room_hooks.drive)(&mut game, tick);
    let bench = drive.bench;
    let (direction, attack, jump, guard) = match bench {
        Some(p) => (Vec2::from_array(p.direction), p.attack, false, false),
        None => (direction, attack, jump, guard),
    };
    let script = drive.script;
    let (direction, attack, jump, guard, jump_up) = match script {
        Some(p) => (
            Vec2::from_array(p.direction),
            p.attack,
            p.jump,
            p.guard,
            !p.jump_held,
        ),
        None => (direction, attack, jump, guard, jump_up),
    };
    let buttons = extension::ExtraButtons {
        shotlock: drive.buttons.shotlock && !frozen,
        flow: drive.buttons.flow && !frozen,
    };
    let input = Input {
        direction: if frozen {
            [0.; 2]
        } else {
            direction.to_array()
        },
        jump: jump && !frozen,
        jump_up: jump_up && !frozen,
        attack: attack && !frozen,
        guard: guard && !frozen,
        // Square held (logical 0x200).
        guard_held: !frozen
            && (game.autoplay.is_none() && game.pad.held & 0x200 != 0
                || script.is_some_and(|p| p.guard_held)
                || game.magic_tour && magic_tour::guard(tick, game.magic_shift).1),
        target: target.map(|t| [t[0], t[2]]),
        hop_vector,
        target_reach: target.map_or(0., |t| t[3]),
        target_shape: shapes.first().copied(),
        nearby,
        probe_blocked: false,
        stick_up: !frozen && stick_up,
    };
    // L1 + face button: the shortcut's command (a spell's level-1 command id
    // stands for the spell of its magic type, FUN_1403b68b0). Unattended
    // runs cast Fire, Thunder, Blizzard and Cure on fixed ticks.
    let slot = std::mem::take(&mut game.shortcut_queued);
    let mut cast = None;
    // FUN_1403b21d0: a row that cannot be used only plays the error sound.
    let shortcut_colour = (slot != 0).then(|| {
        shortcut_menu::rows(&game)
            .get(slot.trailing_zeros() as usize)
            .map_or(0, |r| r.colour)
    });
    if shortcut_colour.is_some_and(|c| matches!(c, 5 | 6)) {
        game.sound_queue.push((5, "menu_denied"));
    }
    if slot != 0 && !talking && shortcut_colour.is_some_and(|c| c < 4) {
        let k = slot.trailing_zeros() as usize;
        let cmd = game.shortcuts[k];
        // FUN_1403f22e0: a shortcut's Cure heals Sora, with no party list.
        game.cure_target = 0;
        // FUN_1403f29e0: in Limit Form every non-item slot is a limit.
        let item = game
            .magic
            .as_ref()
            .and_then(|m| m.src.commands.get(&cmd))
            .is_some_and(|c| c.execute == 3);
        if !item
            && let Some(d) = game.drive.as_mut()
            && d.limit_form()
        {
            d.limit_request = player::limit_form::LIMITS.get(k).copied();
        }
        let cmd = if game.drive.as_ref().is_some_and(|d| d.limit_form()) && !item {
            0
        } else {
            cmd
        };
        cast = game
            .magic
            .as_ref()
            .and_then(|m| m.src.commands.get(&cmd))
            .filter(|c| c.execute == 2)
            .map(|c| c.argument as u8);
        // An item shortcut uses the slot holding that item's command.
        if cast.is_none() {
            menu_item =
                menu_item.or_else(|| game.items.as_ref().and_then(|it| it.slot_for_command(cmd)));
        }
    }
    if game.magic_tour {
        // The Magic Lock-On probes switch the ability the tick before.
        match magic_tour::lock_on(tick, game.magic_shift) {
            Some(true) => game
                .sora
                .player
                .abilities
                .set(abilities::bit::MAGIC_LOCK_ON),
            Some(false) => game
                .sora
                .player
                .abilities
                .clear(abilities::bit::MAGIC_LOCK_ON),
            None => {}
        }
        cast = magic_tour::cast(tick, game.magic_shift);
        if magic_tour::chain(tick, game.magic_shift) {
            game.sora.player.abilities.set(abilities::bit::COMBO_MASTER);
        }
        game.cure_target = magic_tour::cure_target(tick, game.magic_shift);
    }
    if game.enemy_battle_tour {
        cast = cast.or_else(|| enemy_battle_tour::cast(tick).filter(|_| !ride_tour_holds(tick)));
    }
    if game.autoplay.is_some()
        && !game.enemy_battle_tour
        && !game.sephiroth_tour
        && !game.magic_tour
        && game.ability_tour.is_none()
        && game.autoplay_end != AUTOPLAY_TALK_END
        && !(room_hooks.layer_on)(&game)
    {
        cast = match tick {
            700 => Some(magic::FIRE),
            800 => Some(magic::BLIZZARD),
            900 => Some(magic::THUNDER),
            1000 => Some(magic::MAGNET),
            1100 => Some(magic::REFLECT),
            1250 => Some(magic::CURE),
            _ => None,
        };
    }
    if game.autoplay.is_some()
        && !game.enemy_battle_tour
        && !game.sephiroth_tour
        && !game.magic_tour
        && game.ability_tour.is_none()
        && game.autoplay_end != AUTOPLAY_TALK_END
        && !(room_hooks.layer_on)(&game)
    {
        // The unattended run uses the Potion and the Ether.
        menu_item = match tick {
            1400 => Some(0),
            1460 => Some(1),
            _ => menu_item,
        };
    }
    if game.party_items_tour {
        // [Tour setup] Sora's slots hold the three items before each use.
        if party_items_tour::use_slot(tick + 1).is_some()
            && let Some(rt) = game.items.as_mut()
        {
            rt.slots = party_items_tour::SLOTS.to_vec();
        }
        if let Some(k) = party_items_tour::wear(tick) {
            for (i, m) in game.party.iter_mut().enumerate() {
                m.hp = m.max_hp / 3;
                m.mp.cur = 0;
                if k == 2 && i == 1 {
                    m.hp = 0;
                    m.follower.ko(m.kind.ko_time);
                }
            }
        }
        menu_item = party_items_tour::use_slot(tick).or(menu_item);
    }
    // The bench's spells, item and Drive, and no others (the unattended
    // script's would take their turns).
    let (cast, menu_item) = if drive.commands_only {
        match bench.map(|p| p.command) {
            Some(rival::Command::Cast(t)) => (Some(t), None),
            Some(rival::Command::Item(slot)) => (None, Some(slot as usize)),
            Some(rival::Command::Drive(form)) => {
                if let Some(d) = game.drive.as_mut().filter(|_| !frozen) {
                    d.request = Some(form);
                }
                (None, None)
            }
            _ => (None, None),
        }
    } else {
        (cast.or(menu_cast), menu_item)
    };
    let cast = cast.filter(|_| !frozen);
    let menu_item = menu_item.filter(|_| !frozen);
    // Spells and items a form disables are refused (FUN_1403b6cb0).
    let (cast, menu_item) = match game.drive.as_ref() {
        Some(d) => (
            cast.filter(|_| !d.masked(2)),
            menu_item.filter(|_| !d.masked(3)),
        ),
        None => (cast, menu_item),
    };
    // Magic Lock-On (FUN_1403aa560 from FUN_1403c5170): Fire, Blizzard,
    // Thunder and Magnet without a target choose one as an attack does and
    // lock it.
    if let Some(t) = cast
        && !talking
        && matches!(
            t,
            magic::FIRE | magic::BLIZZARD | magic::THUNDER | magic::MAGNET
        )
        && game
            .sora
            .player
            .abilities
            .has(abilities::bit::MAGIC_LOCK_ON)
        && game.selected_target.is_none()
    {
        let chosen = enemy_target::acquire(&game, &gallery, &mut targeting);
        game.selected_target = chosen.target.map(|s| s.centre);
        game.target_locked = chosen.locked;
        let count = enemy_target::candidates(&game, &gallery).len();
        let enemy_state = game.enemy.as_ref().map(|r| {
            (
                r.enabled,
                r.enemy.targetable(),
                r.enemy.hp,
                r.enemy.motion,
                r.targets.len(),
                r.clips.0.contains_key(&r.enemy.motion),
            )
        });
        game.event(serde_json::json!({"event":"magic_lock_on","tick":tick,
            "target":format!("{:?}", chosen.id),"locked":chosen.locked,
            "candidates":count,
            "params":gallery.target_params.is_some(),
            "enemy":enemy_state}));
    }
    // A driver's script's spells.
    let cast = cast.or(match script {
        Some(p) if !frozen => match p.command {
            rival::Command::Cast(t) => Some(t),
            _ => None,
        },
        _ => None,
    });
    // A replica's commands go with its input.
    let mut replica_command = rival::Command::None;
    if game.replica {
        if let Some(t) = cast.filter(|_| !talking) {
            replica_command = rival::Command::Cast(t);
        } else if let Some(slot) = menu_item.filter(|_| !talking) {
            replica_command = rival::Command::Item(slot as u8);
        } else if let Some(form) = game.drive.as_mut().and_then(|d| d.request.take()) {
            replica_command = rival::Command::Drive(form);
        }
    } else {
        if let Some(t) = cast
            && !talking
        {
            (room_hooks.cast)(&mut game, t, tick);
        }
        if let Some(slot) = menu_item
            && !talking
        {
            item_room::request(&mut game, slot, tick);
        }
    }
    // A party limit asked for from the second deck starts here
    // (FUN_1403d8b40); while it runs its scene moves Sora.
    if let Some(cmd) = game.limit_request.take()
        && game.party_limit.is_none()
        && let Err(e) = party_limit::start(&mut game, cmd, tick)
    {
        game.event(
            serde_json::json!({"event":"party_limit_refused","tick":tick,
            "command":cmd,"error":e}),
        );
    }
    let step = if game.party_limit.is_some() {
        // The manager's record 1 taken with Triangle (reaction_command.rs).
        let rc = game
            .reaction
            .pressed(player::reaction_command::Source::Offered)
            .is_some();
        let decide = std::mem::take(&mut game.limit_decide);
        let stick = [direction.x, 0., direction.y];
        party_limit::tick(&mut game, tick, rc, decide, stick)
    } else {
        // The summon's offers: a decided row, or the reaction button on its
        // record 1, starts or carries on its limit.
        let offered = summon::offers(&game).is_some_and(|o| o[0].is_some());
        // [Tour setup] The special deck's Cross row (Chicken Little's shot);
        // Stitch's two rows and the reaction command in turn.
        let rotate = game.summon_tour && summon::special_mode(&game) == Some(4);
        let turn = summon_tour::rotation(tick);
        let special = if rotate {
            turn
        } else {
            summon::special_deck(&game).and_then(|r| r.iter().position(|x| x.1 == 4))
        };
        let decide = std::mem::take(&mut game.limit_decide).or_else(|| {
            game.summon_tour
                .then(|| summon_tour::follow_up(tick, offered, special))
                .flatten()
        });
        game.summon_stick = [direction.x, 0., direction.y];
        // The battle flag, and a Drive form, which holds the stance
        // (FUN_1403ba460).
        game.sora.player.battle_flag =
            second_deck::battle(&game) || game.drive.as_ref().is_some_and(|d| d.active);
        let rc = game
            .reaction
            .pressed(player::reaction_command::Source::Offered)
            .is_some_and(|c| summon::offers(&game).is_some_and(|o| o[1] == Some(c)));
        summon::decide(&mut game, tick, if rc { Some(1) } else { decide });
        if summon::sora_in_limit(&mut game) {
            player::Step::default()
        } else if game.replica {
            // Another instance moves this Sora; it gets the input.
            (room_hooks.replica_input)(&mut game, &input, replica_command, buttons, frozen, tick);
            player::Step::default()
        } else if let Some(step) = (room_hooks.sora_step)(&mut game, &input, buttons, tick) {
            step
        } else {
            let mut rode = None;
            let Game {
                sora,
                params,
                clips,
                world,
                ..
            } = &mut *game;
            // FUN_1403b89a0 -> FUN_14040a0a0: standing on an object's mesh,
            // its last move carries Sora along and turns him with it. The
            // carry is FUN_1403b9090's own argument, not part of the push.
            sora.player.ride_carry = [0.; 3];
            if let RoomWorld::Map(map) = world
                && let Ok(mut s) = map.ride_log.solve.lock()
            {
                *s = None;
                map.ride_log
                    .edge_refused
                    .store(false, std::sync::atomic::Ordering::Relaxed);
            }
            if let RoomWorld::Map(map) = world
                && let Some((carry, turn)) = map.ride(Vec3::from_array(sora.player.position))
            {
                sora.player.ride_carry = carry.to_array();
                sora.player.yaw += turn;
                rode = Some((carry, turn));
            }
            let step = sora.player.tick(&input, params, clips, world);
            // [Log] FUN_1403bab20 held Sora at an edge this tick off a ride
            // (a range 0x1d, a knock-slide); a ride's own refusals are in
            // `sora_rides`.
            if rode.is_none() && player::World::last_edge_refused(&game.world) {
                let p = &game.sora.player;
                let record = serde_json::json!({"event":"sora_edge_held","tick":tick,
                    "position":p.position,"knock":p.knock.is_some()});
                game.event(record);
            }
            if let Some((carry, turn)) = rode {
                let (on, solve) = match &game.world {
                    RoomWorld::Map(map) => {
                        let solve = map.ride_log.solve.lock().ok().and_then(|s| *s);
                        (map.riding(), solve)
                    }
                    RoomWorld::Triangles(_) => (None, None),
                };
                let record = serde_json::json!({"event":"sora_rides","tick":tick,
                    "carry":carry.to_array(),"turn":turn,"on":on,"solve":solve,
                    "position":game.sora.player.position,"air":game.sora.player.in_air()});
                game.event(record);
            }
            step
        }
    };
    // A captor's land motion on touching down (sora_capture.rs).
    sora_capture::after_tick(&mut game, step.landed);
    current_event::tick(&mut game);
    keyblade_tick(&mut game, tick);
    if game.magic_tour && magic_tour::probing(tick, game.magic_shift) {
        let p = &game.sora.player;
        let record = serde_json::json!({"event":"move_probe","tick":tick,
            "action":format!("{:?}", p.action),"motion":p.motion_id(&game.clips),
            "frame":p.motion_frame(&game.clips),"position":p.position,"yaw":p.yaw,
            "combo":[p.combo.step,p.combo.finish],"invulnerable":p.range_invulnerable(&game.clips),
            "enemy":game.enemy.as_ref().map(|rt| rt.enemy.position)});
        game.event(record);
    }
    if game.map_fx_pending
        && let Some(a) = area.as_deref()
    {
        game.map_fx_pending = false;
        game.map_pax = a.current.pax.clone();
        if let Some(pax) = a.current.pax.clone() {
            start_map_effects(&mut game, &pax, a.bg_mask, None);
        }
    }
    // The joiner simulates nothing: the host's snapshots carry it all.
    if !game.replica {
        magic_room::tick(&mut game, tick);
        (room_hooks.after_magic)(&mut game);
        // Wisdom's shots join the spell volumes before the hits are tested.
        drive_room::shots(&mut game);
        // Mickey's Pearl orbs likewise.
        mickey::pearl_tick(&mut game);
        item_room::tick(&mut game, tick);
        // The area's zone task (FUN_1403a4f90, priority 12000) runs after the
        // objects: exits are tested against Sora's new position.
        if let Some(a) = area.as_deref_mut()
            && a.pending.is_none()
            && a.transition.is_none()
        {
            let moving = (direction.length() > 0.).then(|| direction.normalize().to_array());
            let running = stick.length() >= WALK_THRESHOLD;
            let probe = area::probe(
                Vec3::from_array(game.sora.player.position),
                game.sora.player.yaw,
                moving,
                running,
            );
            // A disable reason stays for 6 s (FUN_140167ef0 param 6.0).
            if a.guide_hold > 0 {
                a.guide_hold -= 1;
            } else {
                a.guide = None;
            }
            // The zone-tag points (FUN_1403ff000 type 4) tag Sora and the
            // battle actors; a tag newly taken posts the point's signal.
            // [U] The party members and the objects scripts made are not
            // tagged; Sora's spawn serial is taken as 0.
            let zones = &a.current.state;
            if game.sora_zone.is_none() {
                let points: Vec<_> = zones
                    .objects
                    .iter()
                    .filter(|o| o.point.kind == 4)
                    .map(|o| {
                        serde_json::json!({"id":o.point.id,"signal":o.point.header_word(),
                            "flags":o.flags,"zones":o.zones.iter().map(|z| (z.center, z.half)).collect::<Vec<_>>()})
                    })
                    .collect();
                game.event(
                    serde_json::json!({"event":"zone_tag_points","tick":tick,"points":points}),
                );
            }
            let (tag, signals) =
                zones.zone_tag(probe.position, game.sora_zone.unwrap_or(::area::NO_ZONE));
            if game.sora_zone != Some(tag) {
                game.event(serde_json::json!({"event":"zone_tag","tick":tick,"object":"sora","tag":tag as i32}));
            }
            game.sora_zone = Some(tag);
            let mut posted: Vec<(i32, i32)> = signals.iter().map(|&c| (c as i32, 0)).collect();
            let mut tags = Vec::new();
            for actor in &gallery.actors {
                let Some(enemy_battle::Brain::Script(brain)) =
                    actor.battle.as_ref().map(|b| &b.brain)
                else {
                    continue;
                };
                let p = brain.position();
                let previous = game
                    .actor_zones
                    .iter()
                    .find(|(id, _)| *id == actor.id)
                    .map_or(::area::NO_ZONE, |&(_, t)| t);
                let (tag, signals) = zones.zone_tag([p[0], -p[1], -p[2]], previous);
                if tag != previous {
                    game.event(serde_json::json!({"event":"zone_tag","tick":tick,"object":actor.id,"tag":tag as i32}));
                }
                let serial = i32::from(brain.spawn_serial());
                posted.extend(signals.iter().map(|&c| (c as i32, serial)));
                tags.push((actor.id, tag));
            }
            game.actor_zones = tags;
            game.mission_signals.extend(posted);
            let blocked = a.source.blocked_destinations();
            let is_blocked = |w: u8, d: u8| blocked.contains(&(w, d));
            for request in area::requests(&mut a.current.state, &probe, is_blocked) {
                if let ::area::Request::Blocked { world, area: dest } = &request {
                    a.guide = a.source.blocked_text(*world, *dest);
                    a.guide_hold = 360;
                }
                if let ::area::Request::Guide {
                    world, area: dest, ..
                } = &request
                {
                    let known = a.visited.contains(&(*world, *dest));
                    a.guide = if known {
                        a.source.place_name(*world, *dest).cloned()
                    } else {
                        Some(a.source.unknown_place.clone())
                    };
                }
                if let ::area::Request::Jump {
                    world,
                    area,
                    entrance,
                    point,
                    ..
                } = request
                {
                    game.event(serde_json::json!({"event":"exit","tick":tick,"world":world,
                    "area":area,"entrance":entrance,"point":point}));
                    // Another player's room stays where it is. The door's
                    // signal 1 may take the jump over (story_events.rs).
                    if a.transition.is_none()
                        && !game.versus
                        && !story_events::door(
                            &mut game,
                            camp.as_deref(),
                            a,
                            point,
                            (world, area, entrance),
                        )
                    {
                        a.transition = Some(Transition {
                            stage: Stage::Closing,
                            iris: None,
                            fade: Fade::default(),
                            target: (world, area, entrance),
                            arrival: None,
                            job: start_area_job(&a.source, (world, area, entrance)),
                        });
                    }
                } else if let ::area::Request::Rail { id } = request {
                    skateboard_room::rail_zone(id);
                } else if let ::area::Request::Group { object } = request {
                    a.groups.push(object);
                } else if let ::area::Request::CyclePrompt { mask, show } = request {
                    game.cycle_prompt.ask(mask, show);
                } else if let ::area::Request::Signal { signal, id } = request {
                    // FUN_1403fe320 type 3: FUN_1403aabe0(hdr+0x1c, id), once.
                    game.mission_signals.push((signal as i32, i32::from(id)));
                } else if let ::area::Request::BgGroups { on, off } = request {
                    for (bit, state) in [(on, true), (off, false)] {
                        if let Some(bit) = bit {
                            if state {
                                a.bg_mask |= 1 << bit;
                            } else {
                                a.bg_mask &= !(1u64 << bit);
                            }
                            if let RoomWorld::Map(w) = &mut game.world {
                                w.set_group(bit, state);
                            }
                            // FUN_140162a00 spawns the group's elements,
                            // FUN_1401629b0 destroys them.
                            if state {
                                if let Some(pax) = a.current.pax.clone() {
                                    start_map_effects(&mut game, &pax, 1 << bit, Some(bit));
                                }
                            } else {
                                game.fx_clear_map.push(Some(bit));
                            }
                        }
                    }
                }
            }
        }
        // The Light Cycle's prompt task (FUN_14040c640) after the zones asked.
        light_cycle_race::prompt_tick(&mut game);
        // [Tour aid] `KH2RW_TOUR_FIELD_JUMP` (game_save.rs).
        if game.autoplay.is_some()
            && let (Some(a), Some(c)) = (area.as_deref(), camp.as_deref())
            && let Some(place) = game_save::tour_field_jump(tick)
        {
            game_save::jump_to_field(&mut game, c, Some(a), place);
        }
        // A door's fade to black is done: the next world opens (game_save.rs).
        if let (Some(a), Some(c)) = (area.as_deref_mut(), camp.as_deref())
            && a.pending.is_some()
            && let Some(place) = game.door_out
        {
            game_save::jump_to_field(&mut game, c, Some(&*a), place);
        }
        // A gate's reaction was taken (reaction_command.rs), a world
        // screen's answer was raised (FUN_1402f5e50 → FUN_1403aabe0), or a
        // cup's Yes jumps to its battle program (FUN_14030a3b0).
        let program = game.answer_jump.take();
        let raised = program
            .map(|_| (-1, 0, true))
            .or_else(|| game.answer_signal.take().map(|s| (s, 0, true)))
            .or_else(|| {
                let k = game.gate_wanted.take()?;
                let gate = area.as_deref()?.current.gates.get(k).copied()?;
                Some((gate.signal, gate.command, false))
            });
        if let (Some(a), Some((signal, command, answer))) = (area.as_deref_mut(), raised)
            && a.transition.is_none()
            && !game.versus
        {
            // FUN_1402e4570: the signal opens its world screen instead.
            let menu = !answer && visual::world_menu::for_signal(signal).is_some();
            let jump = if let Some((p, entrance)) = program {
                a.source.program_jump(a.current.world, p, entrance)
            } else if menu {
                game.world_menu_wanted = Some(signal);
                None
            } else {
                a.source.signal_jump(&a.current.state.setup.events, signal)
            };
            game.event(serde_json::json!({"event":"gate_taken","tick":tick,
                "command":command,"signal":signal,"answer":answer,"menu":menu,
                "jump":format!("{jump:?}")}));
            match jump {
                // FUN_1403a46e0 → FUN_140152990(target, 1): mode 1 fades to
                // black over n = 15 (FUN_140156520 → FUN_140156ce0).
                Some(crate::area::SignalJump::Field {
                    world,
                    area: place,
                    entrance,
                    programs,
                }) => {
                    let mut fade = Fade::default();
                    fade.fade_out(15, false);
                    // A room's party is settled at its start, so another
                    // world starts as a landing does (T324).
                    let new_world =
                        world != a.current.world && programs == [-1; 3] && camp.is_some();
                    if new_world {
                        game.door_out = Some((world, place, entrance));
                    }
                    a.transition = Some(Transition {
                        stage: Stage::Black,
                        iris: None,
                        fade,
                        target: (world, place, entrance),
                        arrival: None,
                        job: (!new_world)
                            .then(|| {
                                start_area_job_with(&a.source, (world, place, entrance), programs)
                            })
                            .flatten(),
                    });
                }
                Some(crate::area::SignalJump::WorldMap(_)) => {
                    if let Some(c) = camp.as_deref() {
                        game_save::jump_to_world_map(&mut game, c, Some(&*a));
                    }
                }
                None => {}
            }
        }
        wall_hit::tick(&mut game, tick);
        combat_tick(&mut game, tick);
        prize_room::tick(&mut game, tick);
        if game.magic_tour
            && let Some((member, spell, heal)) = magic_tour::party_cast(tick, game.magic_shift)
        {
            let ordered = party_room::order_cast(&mut game, member, spell, heal);
            game.event(
                serde_json::json!({"event":"party_cast_order","tick":tick,"member":member,
            "spell":format!("{spell:?}"),"heal":heal,"ordered":ordered}),
            );
        }
        if game.party_hit_tour {
            party_hit_tour::drive(&mut game, tick);
        }
        if game.party_anim_tour {
            party_anim_tour::drive(&mut game, tick);
        }
        // The members move through the same map solver: what Sora rides
        // stays his.
        let riding = match &game.world {
            RoomWorld::Map(map) => map.riding(),
            RoomWorld::Triangles(_) => None,
        };
        party_room::tick(&mut game, tick);
        party_room::push_party(&mut game, tick);
        if let RoomWorld::Map(map) = &game.world {
            map.set_riding(riding);
        }
        party_limit::hand_over(&mut game);
        // Drive: requests, the form change, the form gauge (after the player
        // tick, like FUN_1403a92c0 / FUN_140404a40).
        {
            let mut slots = camp.as_deref_mut().map(|c| &mut c.ability_slots);
            let exp = game
                .drive
                .as_mut()
                .map_or(0, |d| std::mem::take(&mut d.pending_exp));
            drive_room::add_form_exp(&mut game, exp, slots.as_deref_mut());
            let battle = game.battle_style == 2 || battle_target(&game, &gallery);
            drive_room::tick(&mut game, slots.as_deref().map(|s| s.as_slice()), battle);
            drive_room::limit_tick(&mut game);
            drive_room::motion_effects(&mut game);
        }
    }
    // Camera inputs: Q/E or J/L and the right stick turn, -/= zoom, C
    // recenters (test-room bindings for the original's camera buttons).
    let mut turn = 0f32;
    let mut zoom = 0f32;
    let mut right_stick = 0f32;
    let mut mouse_pitch = 0f32;
    if game.autoplay.is_some() {
        // Unattended runs orbit 180 degrees to check Sora from the front.
        if (660..720).contains(&tick) && !game.sephiroth_tour {
            turn = 1.;
        }
        // The survey looks all around each room.
        if game.room_survey {
            turn = 1.;
        }
    } else {
        // Camera bits (mode "A", right stick): yaw right 21 / left 20 and
        // height down 19 / up 18 scaled by the right stick's magnitude;
        // R3 (bit 17) recentres. Height drives the follow camera's radius
        // here [test-room mapping of the original height adjust].
        let held = game.pad.held;
        let [_, _, magnitude] = controller::analog(game.pad_data.right);
        right_stick = magnitude;
        let axis = |pos: u64, neg: u64| {
            ((held & pos != 0) as i32 - (held & neg != 0) as i32) as f32 * magnitude
        };
        turn = axis(0x20_0000, 0x10_0000);
        zoom = axis(0x8_0000, 0x4_0000);
        if game.pad.pressed & 0x2_0000 != 0 {
            rig.recenter_queued = true;
        }
        // Mouse-look takes the right stick for a frame it moves in
        // (FUN_14039c180, FUN_140166100).
        if let Some(m) = input::mouse_look(std::mem::take(&mut rig.mouse_counts), rig.mouse_gain) {
            turn = m.turn;
            zoom = m.height;
            right_stick = m.turn.abs().max(m.height.abs()).min(1.);
            mouse_pitch = m.height;
        }
    }
    let mut camera = camera_input(
        &game.sora.player,
        rig.previous_position,
        game.params.run_speed,
    );
    // First person (camera mode 1, Select): FUN_140165110 enters on the press,
    // FUN_140165e30 reads the right stick's up/down bits (0xc0000) for the
    // pitch and R3 to level it, and the idle states (FUN_1403a70a0,
    // FUN_1403a9250) turn Sora in place by 3 degrees a frame while its left /
    // right bits (20, 21) are held and a command is possible.
    // [Tour aid] `KH2RW_TOUR_SELECT=<tick>,...`: Select is pressed then.
    let tour_select = std::env::var("KH2RW_TOUR_SELECT").is_ok_and(|v| {
        v.split(',')
            .any(|t| t.trim().parse::<u64>() == Ok(game.tick))
    });
    camera.select = game.pad.pressed & 0x40_0000 != 0 || tour_select;
    camera.reset_pitch = game.pad.pressed & 0x2_0000 != 0;
    camera.head_lift = game.params.head_height;
    camera.first_person_ok = first_person_allowed(&game.sora.player, &game.clips);
    if game.autoplay.is_none() && game.pad.held & 0xc_0000 != 0 {
        let [_, y, magnitude] = controller::analog(game.pad_data.right);
        camera.look = y * magnitude;
    }
    if mouse_pitch != 0. {
        camera.look = mouse_pitch;
    }
    if rig.camera.first_person
        && !game.sora.player.dead()
        && game.sora.player.can_command(&game.clips)
    {
        let held = game.pad.held;
        let mut amount =
            (held & 0x20_0000 != 0) as i32 as f32 - (held & 0x10_0000 != 0) as i32 as f32;
        if amount == 0. {
            amount = turn.clamp(-1., 1.);
        }
        // A turn to the right lowers the scene yaw.
        game.sora.player.yaw -= amount * follow_camera::MANUAL_TURN;
        camera.player_forward =
            to_world([game.sora.player.yaw.sin(), 0., game.sora.player.yaw.cos()]);
    }
    camera.stick = [stick.x, -stick.y];
    camera.magnitude = stick.length().min(1.);
    camera.turn = turn.clamp(-1., 1.);
    camera.zoom = zoom.clamp(-1., 1.);
    camera.right_stick = right_stick;
    camera.recenter = std::mem::take(&mut rig.recenter_queued);
    // [Tour aid] `KH2RW_TOUR_ZOOM=<from>-<to>`: the right stick zooms out
    // over those ticks.
    if tour_zoom(game.tick) {
        camera.zoom = 1.;
        camera.right_stick = 1.;
    }
    // FUN_1403babf0: the zoom lock is flag 0x8 of Sora's current action
    // (the carpet ride, the merman's float); pad bit 32 (R2) keeps manual
    // zoom allowed through it.
    let action = zoom_action(&game);
    camera.zoom_locked = action.is_some_and(player::player_class::action::zoom_locked);
    camera.zoom_override = game.pad.held & (1 << 32) != 0;
    log_zoom_lock(&mut game, action, camera.zoom_locked, rig.camera.radius);
    // Mode 3 ends with its object, or when the lock button changes mode.
    if game.camera_watch.is_some() && boss::watch_anchor(&game, &gallery).is_none() {
        game.camera_watch = None;
    }
    camera.watch_target = boss::watch_anchor(&game, &gallery).map(to_world);
    camera.lock_target = if game.target_locked {
        targeting
            .holder
            .target
            .and_then(|id| enemy_target::camera_anchor(&game, &gallery, id))
            .map(to_world)
    } else {
        None
    };
    // Chicken Little's limit: camera mode 9 on his aim point
    // (FUN_140178760), turned to a target as it is locked.
    if let Some((aim, _, recenter)) = summon::aim_view(&game) {
        camera.aim = Some(to_world(aim));
        camera.aim_recenter = recenter;
    }
    // FUN_1403b58c0: mode 6 casts its first frame's anchor ray to Sora's
    // HEAD shape, else his TARGET point.
    camera.hang_point = hang_point(&game).map(|p| to_world(p.to_array()));
    // FUN_1403a8e90, Sora's follow gate for mode 6: shut while an area change
    // runs (FUN_140152940: DAT_1409ba928, the change task FUN_140152990 /
    // FUN_140152a90), while the system tutorial window is up (FUN_1403bbea0:
    // DAT_142a16328, YS::WINDOW_SYSTEM_TUTORIAL) or while the scripts' status
    // bit 20 holds. [U] The mission record's flag bit 4 (FUN_1403a3a70), the
    // per-type control-off bit and +0x124 bit 21 (FUN_1403bfa40) are not
    // modelled; Sora's +0x9b8 bit 7 is taken as set.
    camera.follow_closed = area
        .as_deref()
        .is_some_and(|a| a.pending.is_some() || a.transition.is_some())
        || tutorial.as_deref().is_some_and(|t| t.open())
        || game.pete_curtain;
    follow_hang(&mut game, &mut rig.camera);
    let CameraRig {
        camera: follow,
        collision,
        collision_hits,
        ..
    } = &mut *rig;
    let hits = std::cell::Cell::new(0);
    let spheres = enemy_target::camera_spheres(&gallery, to_world);
    follow.tick_with(
        &camera,
        &|a, b| {
            let hit = collision.cast(a, b);
            hits.set(hits.get() + hit.is_some() as u64);
            hit
        },
        &spheres,
    );
    *collision_hits += hits.get();
    // An extension's camera over the follow camera.
    rig.extra_view = (room_hooks.camera_tick)(
        &mut game,
        &extension::CameraFrame {
            turn,
            height: zoom,
            eye: from_world(rig.camera.eye),
            look: from_world(rig.camera.look_at),
            fov: rig.camera.vertical_fov(),
        },
    );
    // Sora fades out as first person starts and back in as it ends (the ramp
    // restarts from its far end each time, as FUN_1403b7810 does).
    if rig.camera.first_person != rig.was_first_person {
        rig.fade = if rig.camera.first_person {
            FadeRamp::start(1., 0.)
        } else {
            FadeRamp::start(0., 1.)
        };
        rig.was_first_person = rig.camera.first_person;
    }
    // FUN_1401cb6c0 / FUN_1401cb180: the limit view hides Sora at once and
    // shows him at once after it (FUN_1403b7810 over 0 frames).
    if rig.camera.aiming != rig.was_aiming {
        rig.fade = if rig.camera.aiming {
            FadeRamp {
                value: 0.,
                step: 0.,
                end: 0.,
            }
        } else {
            FadeRamp::SHOWN
        };
        rig.was_aiming = rig.camera.aiming;
    }
    rig.fade.tick();
    rig.previous_position = game.sora.player.position;
    game.tick += 1;
    if let Some(action) = step.started {
        let position = game.sora.player.position;
        let armed = game.sora.player.armed;
        game.action_started = game.tick;
        // A command Sora asked for (the manager's request): it ends a held
        // reaction command (FUN_1403a89a0).
        if !matches!(
            action,
            Action::Idle
                | Action::Walk
                | Action::Run
                | Action::Fall
                | Action::Land
                | Action::StanceSwitch
                | Action::Hurt(_)
        ) {
            game.reaction.request_made = true;
        }
        let motion = game.sora.player.motion_id(&game.clips);
        let ptya_id = match action {
            Action::Attack(i) | Action::AirAttack(i) => Some(game.clips.records[i].id),
            _ => None,
        };
        let combo = [game.sora.player.combo.step, game.sora.player.combo.finish];
        game.event(
            serde_json::json!({"event":"action","tick":tick,"action":format!("{action:?}"),"armed":armed,
            "position":position,"landed":step.landed,"motion":motion,"ptya":ptya_id,"combo":combo}),
        );
    }
    // The joiner's Sora sounds and raises dust on the host, which sends both.
    if !game.replica {
        sora_sounds(&mut game);
        sora_dust(&mut game);
    }
    sora_vibration(&mut game);
    if tick.is_multiple_of(60) {
        let (position, yaw, action) = (
            game.sora.player.position,
            game.sora.player.yaw,
            game.sora.player.action,
        );
        let enemy = game.enemy.as_ref().map(|e| {
            serde_json::json!({"position":e.enemy.position,"yaw":e.enemy.yaw,
                "hp":e.enemy.hp,"act":format!("{:?}", e.enemy.current_act()),"motion":e.enemy.motion})
        });
        game.event(
            serde_json::json!({"event":"state","tick":tick,"position":position,"yaw":yaw,
            "action":format!("{action:?}"),"camera_eye":rig.camera.eye,"camera_yaw":rig.camera.yaw,
            "camera_collision_triangles":rig.collision.polygons(),"camera_collision_hits":rig.collision_hits,"camera_sphere_cuts":follow_camera::SPHERE_CUTS.load(std::sync::atomic::Ordering::Relaxed),"camera_spheres":enemy_target::camera_spheres(&gallery, to_world).len(),
            "enemy":enemy,
            "npcs":area.as_deref().map(|a| a.current.npcs.iter().map(|n| serde_json::json!({
                "kind":a.source.kinds[n.kind].name,"position":n.position.to_array(),"yaw":n.yaw,
                "motion":n.ctl.motion,"talk":n.talk,"reaction":n.reaction,"alive":n.alive,"fade":n.fade,
                "serial":n.serial,"point":n.entity,"act":n.act_name(),
                "script":a.current.scripts.contains_key(&n.talk),
                "target":a.source.kinds[n.kind].target.is_some()})).collect::<Vec<_>>())}),
        );
    }
}

/// The camera's view matrix in game world space (Y down), in the effect
/// VM's convention: view x right, y down, z forward.
pub fn game_view(eye: [f32; 3], look_at: [f32; 3]) -> ::effect::math::Mat {
    let e = Vec3::from_array(eye);
    let f = (Vec3::from_array(look_at) - e).normalize_or(Vec3::Z);
    let down = (Vec3::Y - f * Vec3::Y.dot(f)).normalize_or(Vec3::Y);
    let right = down.cross(f);
    [
        [right.x, down.x, f.x, 0.],
        [right.y, down.y, f.y, 0.],
        [right.z, down.z, f.z, 0.],
        [-right.dot(e), -down.dot(e), -f.dot(e), 1.],
    ]
}

/// The enemy's object matrix in game world space (scene yaw θ is a game
/// rotation of −θ about Y) composed with a bound element's transform.
pub fn bound_world(
    position: [f32; 3],
    yaw: f32,
    element: &object_effect::Element,
) -> ::effect::math::Mat {
    let object = ::effect::instance_matrix(to_world(position), [0., -yaw, 0.], [1.; 3]);
    let local = ::effect::instance_matrix(element.translation, element.rotation, element.scale);
    ::effect::math::mul(&object, &local)
}

/// Starts requested effects, steps every running instance one game frame
/// and keeps the quads they drew.
pub fn effects_tick(
    mut game: ResMut<Game>,
    rig: Res<CameraRig>,
    mut fx: ResMut<Effects>,
    mut sparks: ResMut<SparkRing>,
) {
    let tick = game.tick;
    if std::mem::take(&mut game.weapon_pax_changed)
        && let Some(pax) = game.weapon_pax.clone()
    {
        fx.weapon = Some(pax);
    }
    weapon_trail::tick(&mut game, fx.weapon.as_ref(), 0, None);
    let second = game.weapon2_pax.clone();
    weapon_trail::tick(&mut game, second.as_ref(), 1, None);
    // Another Sora swings his own trails (his state swapped in).
    let mut rivals = std::mem::take(&mut game.rivals);
    for r in &mut rivals {
        rival::swap(&mut game, r);
        let first = game.weapon_pax.clone().or_else(|| fx.room_weapon.clone());
        let second = game.weapon2_pax.clone();
        weapon_trail::tick(&mut game, first.as_ref(), 0, Some(r.slot));
        weapon_trail::tick(&mut game, second.as_ref(), 1, Some(r.slot));
        rival::swap(&mut game, r);
    }
    game.rivals = rivals;
    // The crowd of lasers' elements (FUN_14053a3f0 starts them as the crowd
    // is built, FUN_1403b6630 on its owner); they end with the crowd [I].
    let crowd = game.laser_show.as_ref().map(|s| (s.0, s.1));
    if crowd.map(|c| c.0) != game.laser_fx {
        if game.laser_fx.take().is_some() {
            game.fx_release.extend((0..4).map(|k| LASER_FX + k));
        }
        if let Some((actor, object)) = crowd
            && let Some(pax) = fx.enemy_paxes.get(&object).cloned()
        {
            game.laser_fx = Some(actor);
            for (k, id) in LASER_ELEMENTS.into_iter().enumerate() {
                game.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax: pax.clone(),
                        id,
                        owner: LASER_FX + k as u8,
                    },
                    anchor: drive_fx::Anchor::World {
                        at: Vec3::ZERO,
                        pitch: 0.,
                        yaw: 0.,
                    },
                });
            }
            game.event(serde_json::json!({"event":"laser_effects","tick":tick,"actor":actor,"object":object}));
        }
    }
    let view = game_view(rig.camera.eye, rig.camera.look_at);
    for request in std::mem::take(&mut game.effect_queue) {
        let (pax, element, world, label, bound) = match request {
            EffectRequest::Hit {
                effect,
                random,
                contact,
                direction,
                container,
                context,
                zero,
            } => {
                // FUN_1403b7710: the hit direction's pitch and yaw replace
                // the element's rotation; the contact its translation.
                let d = to_world(direction.to_array());
                let pitch = (-d[1]).atan2((d[0] * d[0] + d[2] * d[2]).sqrt());
                let yaw = d[0].atan2(d[2]);
                let (pax, element) = if zero {
                    // A zero-damage hit: 00effect element 0x12
                    // (FUN_1402c6b30(DAT_142ae7508, 0x12, 1, 1, 10000, 0)).
                    let Some(pax) = fx.system.clone() else {
                        continue;
                    };
                    let Some(element) = pax.by_id(0x12).cloned() else {
                        continue;
                    };
                    (pax, element)
                } else {
                    // The attack's owner holds the container (ATTACK+0x28):
                    // the weapon object for a Keyblade window, Sora's shown
                    // kit for his own (a form with no matching element
                    // shows nothing), a limit's file for its attacks.
                    let pax = match container {
                        HitContainer::Own => game
                            .drive
                            .as_ref()
                            .and_then(|d| d.paxes.get(&d.shown).cloned()),
                        HitContainer::Second => {
                            game.weapon2_pax.clone().or_else(|| fx.weapon.clone())
                        }
                        HitContainer::Weapon => fx.weapon.clone(),
                        HitContainer::Pax(p) => Some(p),
                    };
                    let Some(pax) = pax else {
                        continue;
                    };
                    // mask = (0x100000000 << pick) | context, the first
                    // element holding every bit (FUN_1402c6730).
                    let pick = hit_pick(&mut fx.hit_lcg, effect, random);
                    let mask = hit_bits(pick) | context;
                    let Some(element) = pax.by_category(mask).cloned() else {
                        game.event(serde_json::json!({"event":"effect_missing","tick":tick,"mask":format!("{mask:#x}")}));
                        continue;
                    };
                    (pax, element)
                };
                let world = ::effect::instance_matrix(
                    to_world(contact.to_array()),
                    [pitch, yaw, 0.],
                    element.scale,
                );
                (pax, element, world, "hit", None)
            }
            EffectRequest::Damage { object, effect, at } => {
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let Some(pax) = pax else { continue };
                let mask = hit_bits(effect.wrapping_sub(1)) | 0x200;
                let Some(element) = pax.by_category(mask).cloned() else {
                    continue;
                };
                // FUN_1403f6410 at the contact + (0, DAT_140623c48 = -1, 0)
                // in the engine's y-down space; the element keeps its own
                // rotation and scale.
                let mut p = to_world(at.to_array());
                p[1] -= 1.;
                let world = ::effect::instance_matrix(p, element.rotation, element.scale);
                game.event(serde_json::json!({"event":"damage_effect","tick":tick,
                    "object":object,"element":element.id}));
                (pax, element, world, "damage", None)
            }
            EffectRequest::VictimSound {
                object,
                reaction,
                key,
            } => {
                // FUN_140410d60 is reached only from enemy-type classes'
                // vt+0xc0: Sora, party members and Mickey have no victim
                // sound. It plays at the victim's origin.
                if object != PLAYER_OBJECT
                    && let Some(&bank) = fx.enemy_banks.get(&object)
                    && let Some(id) = victim_hit::sound(bank, reaction, &mut game.victim_hits, key)
                {
                    let at = game
                        .actor_poses
                        .get(&key)
                        .map(|p| p.0.to_array())
                        .or(game.enemy.as_ref().map(|rt| rt.enemy.position));
                    match at {
                        Some(at) => game.sound_at.push((id, "victim_hit", at)),
                        None => game.sound_queue.push((id, "victim_hit")),
                    }
                }
                continue;
            }
            EffectRequest::Wall {
                second,
                container,
                effect,
                material,
                contact,
                pitch,
                yaw,
            } => {
                let pax = if container.is_some() {
                    container
                } else if second {
                    game.weapon2_pax.clone().or_else(|| fx.weapon.clone())
                } else {
                    fx.weapon.clone()
                };
                let Some(pax) = pax else {
                    continue;
                };
                let mask = wall_hit::category(effect, material);
                let Some(element) = pax.by_category(mask).cloned() else {
                    game.event(serde_json::json!({"event":"effect_missing","tick":tick,"mask":format!("{mask:#x}")}));
                    continue;
                };
                let world = ::effect::instance_matrix(
                    to_world(contact.to_array()),
                    [pitch, yaw, 0.],
                    element.scale,
                );
                (pax, element, world, "hit", None)
            }
            EffectRequest::EnemyHit {
                object,
                effect,
                random,
                contact,
                direction,
                victim,
                context,
            } => {
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let Some(pax) = pax else { continue };
                // FUN_1403d12c0: the victim element, bound to whoever was hit
                // (0x400 the player character, 0x800 anyone else).
                let (class, owner, anchor) = match victim {
                    HitVictim::Sora => (0x400, VICTIM_OWNER, drive_fx::Anchor::Sora),
                    HitVictim::Member(i) => (
                        0x800,
                        MEMBER_VICTIM_OWNER.wrapping_add(i as u8),
                        drive_fx::Anchor::Member(i),
                    ),
                };
                if effect != 0
                    && let Some(row) = pax.by_category((1u64 << (32 + effect as u64 - 1)) | class)
                {
                    game.fx_fade.push((owner, VICTIM_FADE));
                    game.fx_queue.push(drive_fx::Placed {
                        req: drive_fx::FxRequest {
                            pax: pax.clone(),
                            id: row.id,
                            owner,
                        },
                        anchor,
                    });
                    game.event(serde_json::json!({"event":"victim_effect","tick":tick,
                        "object":object,"element":row.id,"victim":format!("{victim:?}")}));
                }
                // mask = (0x100000000 << pick) | context on the attacker's
                // own container; a hit with no such element starts nothing.
                let pick = hit_pick(&mut fx.hit_lcg, effect, random);
                let mask = hit_bits(pick) | context;
                let Some(element) = pax.by_category(mask) else {
                    game.event(serde_json::json!({"event":"effect_missing","tick":tick,"object":object,"mask":format!("{mask:#x}")}));
                    continue;
                };
                let d = to_world(direction.to_array());
                game.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax: pax.clone(),
                        id: element.id,
                        owner: ENEMY_HIT_OWNER,
                    },
                    anchor: drive_fx::Anchor::World {
                        at: contact,
                        pitch: (-d[1]).atan2((d[0] * d[0] + d[2] * d[2]).sqrt()),
                        yaw: d[0].atan2(d[2]),
                    },
                });
                continue;
            }
            EffectRequest::ActorElement { object, actor, id } => {
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let Some(pax) = pax else { continue };
                game.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax,
                        id,
                        owner: 0xfa,
                    },
                    anchor: drive_fx::Anchor::Actor(actor),
                });
                continue;
            }
            EffectRequest::ActorElementAt { object, id, at } => {
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let Some(pax) = pax else { continue };
                game.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax,
                        id,
                        owner: 0xfa,
                    },
                    anchor: drive_fx::Anchor::World {
                        at,
                        pitch: 0.,
                        yaw: 0.,
                    },
                });
                continue;
            }
            EffectRequest::EnemyDead => {
                // effect_start_bind(obj, 2): the enemy's own element 2,
                // bound to its object, with its own sound.
                let Some(pax) = fx.enemy.clone() else {
                    continue;
                };
                game.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax,
                        id: 2,
                        owner: 0xfe,
                    },
                    anchor: drive_fx::Anchor::Enemy,
                });
                continue;
            }
            EffectRequest::ClashSpark {
                object,
                effect,
                own,
                guard,
                member,
                element: id,
                at,
            } => {
                // FUN_1403d10c0, both ways: each attack's own guard spark on
                // its owner's container. A spark marks the pair unless that
                // attack's RefactSelf is 2, and FUN_1403d0f00 starts the
                // system element only for an unmarked pair.
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let row = pax.filter(|_| effect != 0).and_then(|pax| {
                    let mask = (1u64 << (32 + effect as u64 - 1)) | 0x10;
                    let row = pax.by_category(mask)?.id;
                    Some((pax, row))
                });
                let sparked = row.is_some();
                if let Some((pax, id)) = row {
                    game.fx_queue.push(drive_fx::Placed {
                        req: drive_fx::FxRequest {
                            pax,
                            id,
                            owner: ENEMY_HIT_OWNER,
                        },
                        anchor: drive_fx::Anchor::World {
                            at,
                            pitch: 0.,
                            yaw: 0.,
                        },
                    });
                }
                let mut marked = sparked && !own;
                let guard_row = guard.filter(|g| g.0 != 0).and_then(|(effect, guard_own)| {
                    let (pax, owner) = match member {
                        Some(m) => m,
                        None => {
                            let d = game.drive.as_ref()?;
                            (d.paxes.get(&d.shown).cloned()?, d.shown)
                        }
                    };
                    let mask = (1u64 << (32 + effect as u64 - 1)) | 0x10;
                    let row = pax.by_category(mask)?.id;
                    Some((pax, row, owner, guard_own))
                });
                if let Some((pax, row, owner, guard_own)) = guard_row {
                    game.fx_queue.push(drive_fx::Placed {
                        req: drive_fx::FxRequest {
                            pax,
                            id: row,
                            owner,
                        },
                        anchor: drive_fx::Anchor::World {
                            at,
                            pitch: 0.,
                            yaw: 0.,
                        },
                    });
                    marked |= !guard_own;
                }
                if marked {
                    continue;
                }
                let Some(pax) = fx.system.clone() else {
                    continue;
                };
                let Some(element) = pax.by_id(id).cloned() else {
                    continue;
                };
                let world = ::effect::instance_matrix(
                    to_world(at.to_array()),
                    element.rotation,
                    element.scale,
                );
                (pax, element, world, "system", None)
            }
            EffectRequest::System { id, at } => {
                let Some(pax) = fx.system.clone() else {
                    continue;
                };
                let Some(element) = pax.by_id(id).cloned() else {
                    continue;
                };
                let world = ::effect::instance_matrix(
                    to_world(at.to_array()),
                    element.rotation,
                    element.scale,
                );
                (pax, element, world, "system", None)
            }
        };
        // The element's own sound: FUN_1402c58f0 requests it through
        // FUN_1401de150 at the instance's place (FUN_1402be970). Only a
        // positive id plays; 0 is "no sound". These sparks start with no
        // wait and stay where they start.
        if element.sound > 0 {
            game.sound_at.push((
                element.sound as u32,
                "effect_se",
                [world[3][0], world[3][1], world[3][2]],
            ));
        }
        let Some(dpx) = pax.effect(element.effect_number) else {
            continue;
        };
        let Some(instance) = ::effect::Instance::new(
            pax.dpds[dpx.dpd].clone(),
            dpx.pdata,
            world,
            element.start_wait,
        ) else {
            continue;
        };
        // The eight most recent hit effects stay (FUN_1403d9be0).
        let spark = if matches!(label, "hit" | "system") {
            sparks.register()
        } else {
            0
        };
        game.event(serde_json::json!({"event":"effect","tick":tick,"kind":label,
            "element":element.id,"effect_number":element.effect_number,"dpd":dpx.dpd,"pdata":dpx.pdata,
            "position":[world[3][0],world[3][1],world[3][2]]}));
        fx.running.push(RunningEffect {
            instance,
            label,
            bound,
            spark,
        });
    }
    // Effects displaced from the ring fade out.
    for serial in std::mem::take(&mut sparks.fade_legacy) {
        for r in fx.running.iter_mut().filter(|r| r.spark == serial) {
            r.instance.fade_out(SPARK_FADE);
            game.event(serde_json::json!({"event":"spark_fade","tick":tick,"kind":r.label,"serial":serial}));
        }
    }
    let enemy = game
        .enemy
        .as_ref()
        .map(|rt| (rt.enemy.position, rt.enemy.yaw));
    let Effects {
        running,
        rng,
        quads,
        view_inverse,
        reported,
        ..
    } = &mut *fx;
    let mut spread: Vec<(&'static str, f32)> = Vec::new();
    quads.clear();
    for r in running.iter_mut() {
        if let (Some(element), Some((position, yaw))) = (&r.bound, enemy) {
            r.instance.world = bound_world(position, yaw, element);
        }
        let drawn = r.instance.frame(&view, rng);
        // Farthest quad centre from the instance origin (view space).
        let o = ::effect::math::apply(&view, r.instance.world[3]);
        let far = drawn
            .iter()
            .map(|q| {
                let c: [f32; 3] =
                    std::array::from_fn(|i| q.corners.iter().map(|p| p[i]).sum::<f32>() / 4.);
                ((c[0] - o[0]).powi(2) + (c[1] - o[1]).powi(2) + (c[2] - o[2]).powi(2)).sqrt()
            })
            .fold(0f32, f32::max);
        spread.push((r.label, far));
        quads.extend(drawn);
        for &kind in &r.instance.unsupported {
            if !reported.contains(&kind) {
                reported.push(kind);
                game.event(serde_json::json!({"event":"effect_unsupported","tick":tick,"program":kind,"effect":r.label}));
            }
        }
    }
    visual::refraction::publish(
        visual::refraction::Host::Effects,
        visual::refraction::room_scene(&view),
        running.iter().map(|r| &r.instance),
    );
    running.retain(|r| !r.instance.finished());
    *view_inverse = Mat4::from_cols_array_2d(&view).inverse();
    if tick.is_multiple_of(10) && !running.is_empty() {
        game.event(serde_json::json!({"event":"effects_state","tick":tick,"running":running.len(),
            "parts":running.iter().map(|r| r.instance.live_parts()).sum::<usize>(),"quads":quads.len(),
            "spread":spread}));
    }
}

/// Rebuilds the effect meshes from the last tick's quads: view space back
/// to game world through the inverse view, then to scene coordinates.
/// Colours are PS2 gamma-space multipliers, converted to linear.
pub fn present_effects(
    fx: Res<Effects>,
    targets: Query<(&EffectMesh, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (target, handle) in &targets {
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let mut colors = Vec::new();
        for q in fx
            .quads
            .iter()
            .filter(|q| q.tbp == visual::effects::ATLAS_TBP)
            .filter(|q| (q.blend == 0x48) == target.additive)
        {
            let corner = |i: usize| {
                let p = fx
                    .view_inverse
                    .transform_point3(Vec3::from_array(q.corners[i]));
                from_world(p.to_array()).to_array()
            };
            let colour = [
                q.colour[0].max(0.).powf(2.2),
                q.colour[1].max(0.).powf(2.2),
                q.colour[2].max(0.).powf(2.2),
                q.colour[3].clamp(0., 1.),
            ];
            for i in [0, 1, 2, 0, 2, 3] {
                positions.push(corner(i));
                uvs.push([q.uv[i][0] * fx.uv_scale[0], q.uv[i][1] * fx.uv_scale[1]]);
                colors.push(colour);
            }
        }
        if positions.is_empty() {
            positions = vec![[0.; 3]; 3];
            uvs = vec![[0.; 2]; 3];
            colors = vec![[0.; 4]; 3];
        }
        visual::room::set_triangles(&mut meshes, &handle.0, positions, uvs, colors);
    }
}

/// A collision shape for the talk camera: bone, offset, height offset,
/// radius and height (model space, Y up).
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub bone: usize,
    pub offset: Vec3,
    pub pos_h: f32,
    pub radius: f32,
    pub height: f32,
}

pub struct NpcSource {
    pub model: model_inspection::InspectionModel,
    pub frames: Vec<Vec<Vec3>>,
    pub bones: Vec<HashMap<usize, Mat4>>,
    pub loop_start: u32,
    pub target: Shape,
    pub sheet: Sheet,
    pub font: SystemFont,
    pub lines: HashMap<u32, Vec<u8>>,
    pub colour: u32,
    pub palette: visual::dialogue::Palette,
    pub label: Vec<u8>,
    pub offset: Vec3,
    pub yaw: f32,
    pub script: Vec<visual::dialogue::Op>,
}

/// Sora's OBJ ellipsoid (P_EX100 type 23 entry 1): radius, height and its
/// centre above the root; the towns-person reaction sphere (composed for
/// Axel): centre 200 up, radius 200, height 200 (dialogue-01 §2.2).
pub const SORA_OBJ: [f32; 3] = [35., 55., 85.];
pub const REACTION_SPHERE: [f32; 3] = [200., 200., 200.];
/// cmd 31 "Talk": message 0x81ea.
pub const TALK_LABEL: u32 = 0x81ea;
/// Screen cross-dissolve length (FUN_140163040(8.0, 1): 2 × 8 frames) and
/// the talk camera's field of view (0x14071a290, 60°).
pub const DISSOLVE_FRAMES: u32 = 16;
pub const TALK_FOV: f32 = std::f32::consts::FRAC_PI_3;

/// The field-talk state: the NPC, the window art and font, the running
/// script and the talk camera (FUN_140401410 / FUN_140400f90).
#[derive(Resource)]
pub struct Talk {
    /// The NPC's REACTION entry and its spawn record's command (+0x2c).
    pub reaction_shape: Option<data::object_collision::Entry>,
    pub spawn_command: u16,
    pub position: Vec3,
    pub yaw: f32,
    pub home_yaw: f32,
    pub tick: u32,
    pub frames: Vec<Vec<Vec3>>,
    pub bones: Vec<HashMap<usize, Mat4>>,
    pub loop_start: u32,
    pub target: Shape,
    pub indices: Vec<Vec<u32>>,
    pub sheet: Sheet,
    pub font: SystemFont,
    pub lines: HashMap<u32, Vec<u8>>,
    pub colour: u32,
    pub palette: visual::dialogue::Palette,
    /// The Talk label (message 0x81ea), for the slot when the command
    /// table's names lack it.
    pub label: Vec<u8>,
    pub script: Vec<visual::dialogue::Op>,
    /// Script position while talking.
    pub active: Option<usize>,
    pub current: Option<visual::dialogue::TalkWindow>,
    pub closing: Vec<visual::dialogue::TalkWindow>,
    pub wait: f32,
    /// Talk camera eye and target (scene coordinates).
    pub camera: Option<(Vec3, Vec3)>,
    /// Remaining cross-dissolve frames, and a snapshot to take this frame.
    pub dissolve: u32,
    pub snapshot: bool,
}

#[derive(Component)]
pub struct NpcRoot;
#[derive(Component)]
pub struct NpcPart(pub usize);
#[derive(Component)]
pub struct SnapshotCamera;

pub fn load_npc(
    source: &ProbeSource,
    base: &Path,
    config: &Config,
    npc: &NpcConfig,
) -> Result<NpcSource, Box<dyn std::error::Error>> {
    let menu = config
        .menu
        .as_ref()
        .ok_or("an NPC needs the menu sources")?;
    let mut models =
        model_inspection::read_selected_models(source, &base.join(&npc.model_selection))?;
    if models.len() != 1 {
        return Err("NPC selection requires exactly one model".into());
    }
    let mut model = models.remove(0);
    model.merge_parts_by_texture();
    let collision = object_collision::read(bar_entry_typed(
        &read_archive(source, &npc.target_model)?,
        23,
    )?)?;
    let t = collision
        .iter()
        .find(|e| e.kind == object_collision::TARGET && e.bone >= 0)
        .ok_or("no TARGET shape for the talk camera")?;
    let target = match &npc.camera_shape {
        Some(c) => Shape {
            bone: c.bone,
            offset: Vec3::from_array(c.offset),
            pos_h: c.pos_h,
            radius: c.radius,
            height: c.height,
        },
        None => Shape {
            bone: t.bone as usize,
            offset: Vec3::new(
                t.position[0] as f32,
                t.position[1] as f32,
                t.position[2] as f32,
            ),
            pos_h: t.position_height as f32,
            radius: t.radius as f32,
            height: t.height as f32,
        },
    };
    let selected = motion::read_slots(
        source,
        &npc.motion_set.index,
        npc.motion_set.ordinal,
        npc.motion_set.name_hash,
        &[0],
    )?;
    let sel = selected.first().ok_or("NPC idle motion absent")?;
    let (clip, key_start) = clip_for(sel)?;
    let (mut frames, mut bones) = (Vec::new(), Vec::new());
    for offset in 0..=clip.end {
        let (pose, evaluated) = model
            .skinning
            .sample_evaluated(&sel.motion, (key_start + offset) as f32)?;
        let r = Vec3::from_array(evaluated.root_translation);
        frames.push(
            pose.position_bits
                .iter()
                .map(|p| Vec3::from_array(p.map(f32::from_bits)) - r)
                .collect(),
        );
        let mut b = HashMap::new();
        if let Some(m) = pose.matrix_bits.get(target.bone) {
            let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
            m.w_axis -= r.extend(0.);
            b.insert(target.bone, m);
        }
        bones.push(b);
    }
    fn loc(l: &Locator) -> (&str, usize, [u8; 16]) {
        (l.index.as_str(), l.ordinal, l.name_hash)
    }
    let sheet = hud::load_window_sheet(source, loc(&npc.font_info), loc(&npc.world_messages))?;
    let font = hud::load_font(source, loc(&npc.font_image), loc(&npc.font_info), b"evt\0")?;
    let texts = hud::load_messages(
        source,
        &npc.messages.index,
        npc.messages.ordinal,
        npc.messages.name_hash,
        &npc.script,
    )?;
    let lines = npc.script.iter().copied().zip(texts).collect();
    let system = read_archive(source, &config.system)?;
    let colour = hud::ftst_colour(&system, visual::dialogue::WINDOW_COLOUR_ID, npc.world)?;
    let palette = hud::ftst_palette(&system, npc.world)?;
    let label = hud::load_messages(
        source,
        &menu.messages.index,
        menu.messages.ordinal,
        menu.messages.name_hash,
        &[TALK_LABEL],
    )?
    .remove(0);
    Ok(NpcSource {
        model,
        frames,
        bones,
        loop_start: clip.loop_start,
        target,
        sheet,
        font,
        lines,
        colour,
        palette,
        label,
        offset: Vec3::from_array(npc.offset),
        yaw: npc.yaw,
        // Composed libretto script: op 1 per message id.
        script: npc
            .script
            .iter()
            .map(|&id| visual::dialogue::Op::Message(id))
            .collect(),
    })
}

/// FUN_140175e50 (flag 1): the target is the shape centre; the eye sits
/// `radius` from it toward the player, raised by `height`.
pub fn talk_camera(talk: &Talk, player: Vec3) -> (Vec3, Vec3) {
    let s = talk.target;
    let m = talk.bones[(talk.tick as usize).min(talk.bones.len() - 1)]
        .get(&s.bone)
        .copied()
        .unwrap_or(Mat4::IDENTITY);
    let turn = Quat::from_rotation_y(talk.yaw);
    let centre = talk.position + turn * (m.transform_point3(s.offset) + Vec3::Y * s.pos_h);
    let toward = ((player - centre) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::Z);
    (centre + toward * s.radius + Vec3::Y * s.height, centre)
}

/// One frame of field talk: the NPC's idle, the reaction-command test
/// (FUN_140407de0 / FUN_1404088f0), and while talking the script
/// (FUN_1403ecb60), its windows and Sora turning toward the NPC.
pub fn talk_tick(mut game: ResMut<Game>, talk: Option<ResMut<Talk>>) {
    use visual::dialogue::{Op, TalkWindow};
    let Some(mut talk) = talk else { return };
    let tick = game.tick;
    let autoplay = game.autoplay.is_some();
    // Talk taken from the reaction slot this tick (reaction_command.rs: the
    // NPC's sphere, cmd 31, through the command manager's search).
    let rc = game.reaction.pressed_on(reaction_command::TALK).is_some();
    // The townspeople's tour pages on through longer talks.
    let advance = std::mem::take(&mut game.advance_queued)
        || (autoplay && AUTOPLAY_ADVANCE.contains(&tick))
        || (game.npc_tour && tick > AUTOPLAY_ADVANCE[0] && tick.is_multiple_of(60));
    // The talk motion (0x32) is absent from Axel's set, so he keeps idling.
    talk.tick += 1;
    // FUN_1403c6740: the clock wraps on reaching the motion's length.
    if talk.tick as usize + 1 >= talk.frames.len() {
        talk.tick = talk.loop_start;
    }
    talk.dissolve = talk.dissolve.saturating_sub(1);
    let sora = Vec3::from_array(game.sora.player.position);
    if talk.active.is_none() && rc && !game.versus {
        // FUN_140401410 → FUN_140400f90: lock Sora, snap the NPC to face
        // him, cross-dissolve to the talk camera.
        talk.active = Some(0);
        game.talking = true;
        let to_sora = sora - talk.position;
        talk.yaw = to_sora.x.atan2(to_sora.z);
        talk.snapshot = true;
        talk.dissolve = DISSOLVE_FRAMES;
        let cam = talk_camera(&talk, sora);
        talk.camera = Some(cam);
        game.event(serde_json::json!({"event":"talk_start","tick":tick,
            "camera_eye":cam.0.to_array(),"camera_target":cam.1.to_array()}));
    }
    if let Some(mut i) = talk.active {
        // Sora turns toward the NPC at his turn rate (FUN_1403b65c0).
        let v = talk.position - sora;
        let want = v.x.atan2(v.z);
        let step = game.params.turn_speed;
        let delta = (want - game.sora.player.yaw + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        game.sora.player.yaw += delta.clamp(-step, step);
        loop {
            let Some(op) = talk.script.get(i).cloned() else {
                // End: restore facing, camera (with a dissolve) and control.
                talk.active = None;
                talk.yaw = talk.home_yaw;
                talk.camera = None;
                talk.snapshot = true;
                talk.dissolve = DISSOLVE_FRAMES;
                game.talking = false;
                game.event(serde_json::json!({"event":"talk_end","tick":tick}));
                break;
            };
            match op {
                Op::Message(id) => match talk.current.as_ref().map(|w| w.state) {
                    None => {
                        let text = talk.lines.get(&id).cloned().unwrap_or_default();
                        let window = TalkWindow::new(
                            &talk.sheet.sequence,
                            text,
                            talk.colour,
                            &talk.font.widths,
                        )
                        .with_palette(talk.palette.clone());
                        game.event(serde_json::json!({"event":"talk_window","tick":tick,
                            "message":id,"size":window.size()}));
                        talk.current = Some(window);
                        break;
                    }
                    Some(3) => {
                        let mut w = talk.current.take().unwrap();
                        w.close();
                        talk.closing.push(w);
                        i += 1;
                    }
                    Some(_) => break,
                },
                Op::Wait(frames) => {
                    if talk.wait <= 0. {
                        talk.wait = frames;
                    }
                    talk.wait -= 1.;
                    if talk.wait > 0. {
                        break;
                    }
                    i += 1;
                }
                Op::Stop => i = usize::MAX,
                // FUN_140400cd0's op 3 → FUN_1403aabe0: a world screen's
                // signal opens it (the Land of Dragons soldier, Port Royal's
                // helmsman).
                Op::Signal(n) => {
                    if visual::world_menu::for_signal(n as i32).is_some() {
                        game.world_menu_wanted = Some(n as i32);
                    }
                    i += 1;
                }
                Op::Other(..) => i += 1,
            }
            if talk.active.is_some() {
                talk.active = Some(i);
            }
        }
    }
    let mut sounds = Vec::new();
    if let Some(w) = talk.current.as_mut() {
        sounds.extend(w.step(advance));
    }
    for w in &mut talk.closing {
        sounds.extend(w.step(false));
    }
    talk.closing.retain(|w| !w.deleted());
    for s in sounds {
        game.sound_queue.push((s, "talk"));
    }
}

pub fn present_npc(
    talk: Option<Res<Talk>>,
    mut roots: Query<&mut Transform, With<NpcRoot>>,
    parts: Query<(&NpcPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(talk) = talk else { return };
    if let Ok(mut t) = roots.single_mut() {
        t.translation = talk.position;
        t.rotation = Quat::from_rotation_y(talk.yaw);
    }
    let frame = &talk.frames[(talk.tick as usize).min(talk.frames.len() - 1)];
    for (part, handle) in &parts {
        let positions = talk.indices[part.0]
            .iter()
            .map(|&i| frame[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

/// FUN_140163040 / FUN_1401635a0: on a camera cut the old frame is
/// snapshotted and drawn over the new view at alpha falling 1 → 0 over 16
/// frames. The snapshot renders the old view with a second camera before
/// `camera_control` moves the main one.
#[allow(clippy::type_complexity)]
pub fn dissolve_present(
    talk: Option<ResMut<Talk>>,
    main: Query<(&Transform, &Projection), CameraOnly>,
    mut snapshot: Query<
        (&mut Camera, &mut Transform, &mut Projection),
        (With<SnapshotCamera>, Without<SoraRoot>, Without<WeaponRoot>),
    >,
) {
    let Some(mut talk) = talk else { return };
    let Ok((mut camera, mut transform, mut projection)) = snapshot.single_mut() else {
        return;
    };
    let mut active = false;
    if std::mem::take(&mut talk.snapshot)
        && let Ok((t, p)) = main.single()
    {
        *transform = *t;
        *projection = p.clone();
        active = true;
    }
    // (Written only when it changes: a written camera is recomputed.)
    if camera.is_active != active {
        camera.is_active = active;
    }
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
    let key = (game.action_started, game.sora.player.action);
    let frame = game.sora.player.motion_frame(&game.clips);
    let from = match game.vibration_scan {
        Some((s, a, f)) if (s, a) == key && f <= frame => Some(f),
        _ => None,
    };
    game.vibration_scan = Some((key.0, key.1, frame));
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
        if let Some(wave) = game.vibration.as_ref().and_then(|l| l.find(id)) {
            game.rumble.start(wave);
            let tick = game.tick;
            game.event(serde_json::json!({"event":"vibration_start","tick":tick,"id":id}));
        }
    }
    game.motors = game.rumble.tick();
    game.motors_fresh = true;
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
    if !std::mem::take(&mut game.motors_fresh) {
        return;
    }
    let (strong_motor, weak_motor) = player::vibration::motors(game.motors);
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
    let started = game.action_started;
    // A motion start (FUN_1403c8a40 -> FUN_1403c7300) fades the sounds of
    // Sora's slots and of his Keyblade's, before the new motion's triggers:
    // FUN_1403c8cd0 starts the same motion on the weapon's controller, which
    // FUN_1403c8e90 linked to his. [I] A new (start, action) here is such a
    // start.
    let key = (started, game.sora.player.action);
    if game.move_se_scan.is_some_and(|(s, a, _)| (s, a) != key) {
        game.clear_slot_sounds(Owner::Sora);
        game.clear_slot_sounds(Owner::Keyblade(0));
        game.clear_slot_sounds(Owner::Keyblade(1));
    }
    let from = match game.sound_frame {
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
        bank: game.keyblade_banks[0],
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
    game.sound_frame = Some((started, frame));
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
    let from = match game.move_se_scan {
        Some((s, a, f)) if (s, a) == key && f <= looped => Some(f),
        _ => None,
    };
    game.move_se_scan = Some((key.0, key.1, looped));
    let moves: Vec<u32> = clip
        .sounds
        .iter()
        .filter(|&&(at, _)| from.is_none_or(|f| at > f) && at <= looped)
        .map(|&(_, id)| id)
        .collect();
    // Frame trigger 2: footsteps on the floor polygon's material. Only map
    // collision has materials; the arena's triangles do not.
    let from = match game.step_scan {
        Some((s, a, f)) if (s, a) == key && f <= looped => Some(f),
        _ => None,
    };
    game.step_scan = Some((key.0, key.1, looped));
    if let RoomWorld::Map(map) = &game.world {
        let material = map.floor_ground();
        for &(at, p0) in &clip.steps {
            if from.is_none_or(|f| at > f)
                && at <= looped
                && let Some(id) = game.steps.id(game.step_bank, p0, material)
            {
                game.sound_at.push((id, "footstep", origin));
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

/// The map-effect category bit of a ground attribute (the table at
/// 0x1405d4ff0, 0 = no dust).
pub fn dust_ground_bit(ground: u8) -> u8 {
    const TABLE: [u8; 28] = [
        0, 1, 0, 2, 3, 4, 5, 0, 0, 0, 6, 7, 8, 9, 10, 11, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 13,
    ];
    TABLE.get(ground as usize).copied().unwrap_or(0)
}

/// Frame trigger 19 (FUN_140424c60): the map's category element for this
/// ground and foot starts at the foot, turned along Sora's heading.
pub fn sora_dust(game: &mut Game) {
    let key = (game.action_started, game.sora.player.action);
    let looped = game.sora.player.motion_frame(&game.clips);
    let from = match game.dust_scan {
        Some((s, a, f)) if (s, a) == key && f <= looped => Some(f),
        _ => None,
    };
    game.dust_scan = Some((key.0, key.1, looped));
    let (Some(pax), RoomWorld::Map(map)) = (game.map_pax.clone(), &game.world) else {
        return;
    };
    let bit = dust_ground_bit(map.floor_ground());
    if bit == 0 {
        return;
    }
    let clip = game.sora.player.clip(&game.clips);
    for &(at, p0) in &clip.dust {
        if !(0..32).contains(&p0) || !from.is_none_or(|f| at > f) || at > looped {
            continue;
        }
        let mask = (1u64 << bit) | (1u64 << (32 + p0 as u64));
        let Some(element) = pax.by_category(mask) else {
            continue;
        };
        let heading = to_world([game.sora.player.yaw.sin(), 0., game.sora.player.yaw.cos()]);
        game.fx_queue.push(drive_fx::Placed {
            req: drive_fx::FxRequest {
                pax: pax.clone(),
                id: element.id,
                owner: 0xfb,
            },
            anchor: drive_fx::Anchor::World {
                at: Vec3::from_array(game.sora.player.position),
                pitch: 0.,
                yaw: heading[0].atan2(heading[2]),
            },
        });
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
    for bytes in std::mem::take(&mut game.pending_banks) {
        if let Ok(number) = data::scd::read(&bytes).map(|b| b.number)
            && !audio.banks.numbers().contains(&number)
            && let Err(error) = audio.banks.insert(bytes)
        {
            eprintln!("Sound bank {number} not registered: {error}");
        }
    }
    // The blows a party member takes play at it (FUN_1403dadf0 at the
    // struck target); its battle lines go to its voice player.
    let mut lines = Vec::new();
    {
        let g = &mut *game;
        for (i, m) in g.party.iter_mut().enumerate() {
            let at = m.follower.position;
            for (id, cause) in m.sounds_out.drain(..) {
                g.sound_at.push((id, cause, at));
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
        for key in std::mem::take(&mut game.sound_fades) {
            if mixer.playing(key) {
                mixer.fade(key, 0., motion_sound::SLOT_FADE, audio::FadeEnd::Stop);
                faded.push(key);
            }
        }
        if !faded.is_empty() {
            game.event(serde_json::json!({"event":"slot_sound_fade","tick":tick,"keys":faded}));
        }
        for key in std::mem::take(&mut game.sound_key_stops) {
            mixer.stop(key);
        }
    } else {
        game.sound_fades.clear();
        game.sound_key_stops.clear();
    }
    let mut requests = std::mem::take(&mut game.sound_queue);
    // A map effect that ended fades its sound over half a second
    // (FUN_1401de500 with 0x78 units).
    for id in std::mem::take(&mut game.sound_stops) {
        if let Some(output) = &audio.output
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.fade(id, 0., 0.5, audio::FadeEnd::Stop);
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
    if game.ambient != audio.ambient {
        if let Some(old) = audio.ambient
            && let Some(output) = &audio.output
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.fade(AMBIENT_KEY | old, 0., 2., audio::FadeEnd::Stop);
            game.event(serde_json::json!({"event":"sound_fade","tick":tick,"id":old}));
        }
        audio.ambient = game.ambient;
        if let Some(id) = game.ambient {
            requests.push((id | AMBIENT_KEY, "ambient"));
        }
    }
    // The battle actors' voice slots (FUN_1403ce260): a gallery actor's
    // line plays at it and moves with it; the others' play centred.
    let mut slots = std::mem::take(&mut game.enemy_voice_slots);
    for (&speaker, slot) in slots.iter_mut() {
        let mixer = audio.output.as_ref().and_then(|o| o.mixer.lock().ok());
        let counter = &mut game.sound_keys;
        let (stop, play) = slot.update(
            |key| mixer.as_ref().is_some_and(|m| m.playing(key)),
            || motion_sound::next_key(counter),
        );
        if let (Some(key), Some(mut m)) = (stop, mixer) {
            m.stop(key);
        }
        if let Some((line, key)) = play {
            let pose = game.actor_poses.get(&speaker).map(|p| p.0.to_array());
            game.sound_owned.push(motion_sound::Request {
                key,
                id: line,
                cause: "enemy_voice",
                owner: pose.map(|_| motion_sound::Owner::Actor(speaker)),
                link: motion_sound::Link::Voice,
                at: pose.unwrap_or_default(),
            });
        }
    }
    game.enemy_voice_slots = slots;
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
    let range = game.sound_range;
    for (id, cause, at) in std::mem::take(&mut game.sound_at) {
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
            let follows = game.sound_follow.iter().any(|f| f.0 == id);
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
    // Requests an object owns, each under its own key: placed at the owner
    // (or centred without one) and followed below while they play.
    for r in std::mem::take(&mut game.sound_owned) {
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
        mixer.set_reverb(game.reverb_wet);
    }
    if let Some(l) = listener.as_ref()
        && !game.spots.is_empty()
    {
        let (start, stop) = spot_sounds::step(&mut game.spots, l);
        let Audio { output, banks, .. } = &mut *audio;
        for (i, at) in start {
            let id = game.spots[i].sound;
            let key = spot_sounds::SPOT_KEY | i as u32;
            let Ok(Some(r)) = banks.request(id) else {
                continue;
            };
            let (gain, pan) = r.placed(l.place(at, range));
            game.spots[i].follow = Some((r.raw, r.music));
            let polygon = game.spots[i].polygon;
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
                let polygon = game.spots[i].polygon;
                game.event(serde_json::json!({"event":"spot_sound_stop","tick":tick,
                    "polygon":polygon}));
            }
            // A playing spot is heard from its fixed place as the camera
            // moves (the LayoutManager's per-VSYNC distance and pan).
            for (i, s) in game.spots.iter().enumerate() {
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
    let follow = std::mem::take(&mut game.sound_follow);
    let mute = std::mem::take(&mut game.sound_mute);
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
        for slots in game.motion_sounds.values_mut() {
            slots.refresh(|key| mixer.playing(key));
        }
        // The owned requests still playing follow their owner, or are
        // muted, let go, faded or stopped (`motion_sound::step`).
        owned.retain(|key, _| mixer.playing(*key));
        let mut log = Vec::new();
        owned.retain(|&key, o| {
            let seen = sound_owner_seen(&game, o.owner);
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
        for slots in game.motion_sounds.values_mut() {
            slots.refresh(|_| false);
        }
        owned.clear();
    }
}

/// HUD frame: test-room debug keys (F4 blow hit, F5/F6 HP -/+2, F7/F8 MP -/+10, F9 drive +10)
/// or the unattended script change stats, then the gauge logic runs.
#[allow(clippy::too_many_arguments)]
pub fn hud_tick(
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    hud: Option<ResMut<Hud>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    targeting: Res<enemy_target::Targeting>,
    rig: Option<Res<CameraRig>>,
    camp: Option<Res<CampRes>>,
    area: Option<Res<AreaRes>>,
) {
    if keys.just_pressed(KeyCode::F4) && game.autoplay.is_none() {
        game.debug_blow = true;
    }
    // Test-room aids for Drive forms: F11 refills the gauge
    // (FUN_1403c2020), F12 lets the missing party count as present.
    if game.autoplay.is_none() && game.drive.is_some() {
        if keys.just_pressed(KeyCode::F11) {
            game.sora.player.drive.refill();
        }
        if keys.just_pressed(KeyCode::F12)
            && let Some(d) = game.drive.as_mut()
        {
            d.party = !d.party;
            eprintln!(
                "Drive: stand-in party {}",
                if d.party { "on" } else { "off" }
            );
        }
    }
    let Some(mut hud) = hud else { return };
    let mut s = hud.stats;
    if game.enemy.is_some() {
        // Combat drives HP; F6 refills it.
        let v = &mut game.sora.vitals;
        if keys.just_pressed(KeyCode::F6) {
            v.hp = v.target.max_hp;
        }
        s.hp = v.hp;
        s.max_hp = v.target.max_hp;
    } else if game.autoplay.is_some() {
        match game.tick {
            420 => s.hp = s.max_hp * 7 / 10,
            640 => s.hp = s.max_hp / 5,
            900 => s.hp = s.max_hp,
            _ => {}
        }
    } else {
        if keys.just_pressed(KeyCode::F5) {
            s.hp = (s.hp - 2).max(0);
        }
        if keys.just_pressed(KeyCode::F6) {
            s.hp = (s.hp + 2).min(s.max_hp);
        }
        if keys.just_pressed(KeyCode::F7) {
            game.sora.player.mp.add(-10);
        }
        if keys.just_pressed(KeyCode::F8) {
            game.sora.player.mp.add(10);
        }
        if keys.just_pressed(KeyCode::F9) {
            game.sora.player.drive.add(10);
        }
    }
    // MP is Sora's (casts spend it, MP Charge refills it).
    s.mp = game.sora.player.mp.cur;
    s.max_mp = game.sora.player.mp.max;
    let mp = game.sora.player.mp;
    s.mp_charge = mp.charging().then_some((mp.remaining, mp.total));
    // The Drive gauge is Sora's (hits, damage and orbs fill it).
    let drive = game.sora.player.drive;
    (s.drive, s.drive_level, s.drive_max) = (drive.partial, drive.level, drive.max);
    s.drive_mode = drive.mode;
    (s.form_bars, s.form_time, s.form_max_time) = (drive.bars, drive.time, drive.max_time);
    hud.stats = s;
    // Trinity Limit's special deck: FUN_1403b2a90 -> FUN_14015de90 gives the
    // command menu the limit file's `comd` sequence and art (FUN_1401909e0,
    // +0x3a0) until the deck closes.
    // It goes with the list-mode deck the menu input set this frame.
    let listed = hud.menu.as_ref().is_some_and(|m| m.menu.list.is_some());
    let skin = game
        .party_limit
        .as_ref()
        .map(|r| r.hud_values().0)
        .or_else(|| summon::hud_values(&game).map(|h| h.0))
        .filter(|_| listed)
        .filter(|&l| game.party_limits.limits[l].menu_sheet.is_some())
        .map(|l| (game.party_limits.clone(), l));
    let Hud {
        sheets,
        gauge,
        menu,
        enemy_gauge,
        scan,
        slots,
        friends,
        friend_faces,
        menu_skin,
        object_skin,
        ..
    } = &mut *hud;
    let mut reskin = menu_skin.as_ref().map(|s| s.1) != skin.as_ref().map(|s| s.1);
    *menu_skin = skin;
    // An object's `comd` art, read once when its script hooks the menu, or
    // King Mickey's with his list deck (mickey_deck.rs).
    let mickey_skin = mickey_deck::skin(&game, listed).filter(|_| game.menu_object_skin.is_none());
    let wanted_object = game.menu_object_skin.or(mickey_skin.as_ref().map(|s| s.0));
    if object_skin.as_ref().map(|s| s.0) != wanted_object {
        *object_skin = wanted_object.and_then(|object| {
            if let Some(s) = mickey_skin.filter(|s| s.0 == object) {
                return Some(s);
            }
            let entry = gallery
                .catalog
                .entries
                .iter()
                .find(|e| e.object_id == object)?;
            let library = data::path_lookup::Library::open(&gallery.source).ok()?;
            let found = library.find(&format!("obj/{}.a.us", entry.model_name))?;
            let sheet = visual::hud::load(
                &gallery.source,
                found.index,
                found.ordinal,
                found.name_hash,
                b"comd",
            )
            .inspect_err(|e| eprintln!("comd art of object {object}: {e}"))
            .ok()?;
            Some((object, Arc::new(sheet)))
        });
        reskin = true;
        let tick = game.tick;
        let worn = object_skin.as_ref().map(|s| s.0);
        let wanted = wanted_object;
        game.event(serde_json::json!({"event":"menu_object_skin","tick":tick,
            "object":wanted,"worn":worn}));
    }
    if let Some(m) = menu {
        let seq = menu_sheet(&m.sheet, menu_skin, object_skin);
        if reskin {
            m.menu.reload(&seq.sequence);
        }
        m.menu.update(&seq.sequence);
    }
    let seqs: Vec<_> = sheets.iter().map(|s| &s.sequence).collect();
    gauge.update(&seqs, &s);
    // Donald's and Goofy's gauges follow their members (hidden while a Drive
    // form holds them). FUN_140182400: party slot 1 set or cleared tells the
    // second gauge, which slides into the first one's place while it is empty.
    let slot1 = game.party.first().is_some_and(|m| !m.stored);
    if slot1 != friends[0].is_some()
        && let Some(g) = friends[1].as_mut()
    {
        g.partner_changed(slot1);
    }
    for (i, slot) in friends.iter_mut().enumerate() {
        let stats = game
            .party
            .get_mut(i)
            .filter(|m| !m.stored)
            .map(|m| FriendStats {
                hp: m.hp,
                max_hp: m.max_hp,
                mp: m.mp.cur,
                max_mp: m.mp.max,
                event: std::mem::take(&mut m.event),
            });
        match (stats, slot.as_mut()) {
            (Some(st), Some(g)) => g.update(&seqs, &st),
            (Some(st), None) => *slot = Some(FriendGauge::new(&seqs, friend_faces[i], i, &st)),
            (None, _) => *slot = None,
        }
    }
    // The Scan gauge follows the lock manager's target (priority 7000, after
    // the player's gauge).
    let view = enemy_target::scan_view(&game, &gallery, &targeting);
    // Unattended runs log each target the gauge starts showing, with the
    // pool its shape names.
    let logged = view
        .as_ref()
        .filter(|v| game.autoplay.is_some() && scan.shown_id() != Some(v.id))
        .map(|v| {
            serde_json::json!({"event":"scan_gauge","tick":game.tick,"target":format!("{:?}", v.id),
                "pool":v.pool,"hp":v.hp,"max_hp":v.max_hp})
        });
    scan.step(enemy_gauge, &sheets[0].sequence, slots, view);
    if let Some(record) = logged {
        game.event(record);
    }
    // The reticle (priority 4000) follows the held target's TARGET shape,
    // projected through the camera as last applied.
    let camera = rig.as_ref().map(|rig| rig.camera);
    let held = camera.and_then(|_| enemy_target::reticle_view(&game, &gallery, &targeting));
    let Hud {
        reticle,
        field,
        reticle_draw,
        limit_reticle,
        reaction_marker,
        ..
    } = &mut *hud;
    let project = |at| camera.map_or([0.; 3], |camera| camera.project(at));
    *reticle_draw = reticle.step(&field.sequence, held, &project, 0);
    // The reaction command's marker over its target, drawn with the
    // reticle (both dk::LockOn sprites of the `fiel` sheet).
    // (The search runs in scene space; the camera projects game-world
    // points, Y down.)
    let marker =
        reaction_command::marker(&game).map(|(serial, group, at)| (serial, group, to_world(at)));
    if let Some((serial, group, at)) = marker
        && game.reaction.marker_logged != serial
    {
        game.reaction.marker_logged = serial;
        let groups = field.sequence.groups.len();
        let tick = game.tick;
        game.event(serde_json::json!({"event":"reaction_marker","tick":tick,
            "group":group,"fiel_groups":groups,"at":at,"screen":project(at),
            "reticle_at":held.map(|h| h.1),"reticle_screen":held.map(|h| project(h.1))}));
    }
    if let Some(Draw::Quads { quads, .. }) =
        reaction_marker.step(&field.sequence, marker, &project, 0)
    {
        match reticle_draw.as_mut() {
            Some(Draw::Quads { quads: q, .. }) => q.extend(quads),
            _ => {
                *reticle_draw = Some(Draw::Quads {
                    quads,
                    z: 0,
                    sheet: 0,
                })
            }
        }
    }
    // Chicken Little's limit (FUN_1401cb830): his reticle at the aim point,
    // group 0x19 on a locked target, else 3, in place of the lock's.
    match summon::aim_view(&game) {
        Some((aim, locked, _)) => {
            let group = if locked { 0x19 } else { 3 };
            let r = match limit_reticle {
                Some(r) if r.group() == group => r,
                _ => limit_reticle.insert(visual::lock_on::LockOn::new(&field.sequence, group)),
            };
            let at = to_world(aim);
            r.update(
                &field.sequence,
                camera.map_or([0.; 3], |camera| camera.project(at)),
            );
            *reticle_draw = r.draw(&field.sequence, 0);
        }
        None => *limit_reticle = None,
    }
    // Form levels gained this frame queue their panels (FUN_1403edb90).
    if let Some(d) = game.drive.as_mut() {
        for up in std::mem::take(&mut d.level_ups) {
            for e in drive_room::level_panels(&d.src, &up) {
                hud.panels.push(e);
            }
        }
    }
    if game.growth_tour {
        level_growth::tour(&mut game);
    }
    if game.prize_tour || game.badge_tour {
        prize_room::tour(&mut game);
    }
    // Level-ups and bonus levels queue theirs (FUN_1403eda60 / FUN_1403edb20)
    // and the first level of a kill starts the level-up effect
    // (FUN_1403ecf30: system element 15 on Sora).
    if let Some(rt) = game.enemy.as_mut() {
        let waiting = std::mem::take(&mut rt.panels);
        let effect = std::mem::take(&mut rt.level_effect);
        if let Some(d) = game.drive.as_mut() {
            if effect && let Some(p) = d.src.system_pax.clone() {
                d.fx_requests.push(drive_fx::FxRequest {
                    pax: p,
                    id: 15,
                    owner: 0xff,
                });
            }
            for e in level_growth::entries(&d.src, &waiting) {
                hud.panels.push(e);
            }
        }
    }
    let Hud { sheets, panels, .. } = &mut *hud;
    panels.update(&sheets[0].sequence);
    // FUN_1403c4330: `09 icon name`.
    for t in std::mem::take(&mut game.treasure_texts) {
        hud.treasure.push_prize(t);
    }
    for id in std::mem::take(&mut game.treasure_items) {
        let text = camp.as_ref().and_then(|c| {
            let r = c.source.items.table.iter().find(|r| r.id == id)?;
            let mut t = vec![0x09, r.icon];
            t.extend_from_slice(&r.name);
            Some(t)
        });
        if let Some(t) = text {
            hud.treasure.push_prize(t);
        }
    }
    // FUN_140159550: the item's name alone, and its picture.
    for id in std::mem::take(&mut game.treasure_boxes) {
        let Some(c) = camp.as_ref() else { continue };
        let Some(r) = c.source.items.table.iter().find(|r| r.id == id) else {
            continue;
        };
        let picture = c.picture_source.as_ref().and_then(|s| {
            let path = format!("itempic/item-{:03}.imd", r.picture);
            visual::menu_screen::load_imgd(s, PICTURE_INDEX, &path)
                .ok()
                .flatten()
        });
        let ipic = c.source.picture_sequence.clone();
        hud.treasure.push_box(r.name.clone(), picture, ipic);
    }
    // FUN_140158ee0: the name, the description and the picture.
    for id in std::mem::take(&mut game.treasure_events) {
        let Some(c) = camp.as_ref() else { continue };
        let Some(r) = c.source.items.table.iter().find(|r| r.id == id) else {
            continue;
        };
        let picture = c.picture_source.as_ref().and_then(|s| {
            let path = format!("itempic/item-{:03}.imd", r.picture);
            visual::menu_screen::load_imgd(s, PICTURE_INDEX, &path)
                .ok()
                .flatten()
        });
        hud.treasure.push_event(
            r.name.clone(),
            r.description.clone(),
            picture,
            c.source.picture_sequence.clone(),
        );
    }
    let confirm = game.decide_now || (game.autoplay.is_some() && game.tick.is_multiple_of(300));
    let Hud {
        sheets, treasure, ..
    } = &mut *hud;
    // FUN_140159ed0, FUN_140159970: se000 #10 as a window starts.
    if treasure.update(&sheets[0].sequence) {
        game.sound_queue.push((SE_TREASURE, "treasure_window"));
    }
    // FUN_140158ee0 and FUN_140159ae0: #10, and #24 at the confirm.
    for id in treasure.update_event(&sheets[0].sequence, confirm) {
        game.sound_queue.push((id, "treasure_event"));
    }
    // A kill's EXP popup opens NEXT_EXP with it (FUN_14017ca70 →
    // FUN_14017b890); each munny pickup adds to GET_MUNNY (FUN_14017b650).
    let (kills, munny) = game.enemy.as_mut().map_or_else(Default::default, |rt| {
        (
            std::mem::take(&mut rt.exp_popups),
            std::mem::take(&mut rt.munny_pickups),
        )
    });
    let infos = std::mem::take(&mut game.info_texts);
    let Hud {
        sheets,
        field,
        slots,
        exp_popups,
        next_exp,
        munny_window,
        info_bar,
        menu,
        ..
    } = &mut *hud;
    for (at, exp, to_next) in kills {
        exp_popups.push(&field.sequence, to_world(at.to_array()), exp);
        next_exp.show(&field.sequence, slots, to_next);
    }
    for amount in munny {
        munny_window.show(&field.sequence, slots, amount);
    }
    exp_popups.update(&field.sequence, |at| {
        camera.map_or([0.; 3], |camera| camera.project(at))
    });
    next_exp.update(&field.sequence, slots);
    munny_window.update(&field.sequence, slots);
    if let Some(m) = menu.as_ref() {
        let font = field_command_menu::Font {
            widths: &m.font.widths,
            pad: 1,
        };
        for text in infos {
            if let Some(se) = info_bar.show(&sheets[0].sequence, slots, &font, text) {
                game.sound_queue.push((se, "info_bar"));
            }
        }
    }
    info_bar.update(&sheets[0].sequence, slots);
    // dk::Radar (FUN_14017a470): made for the area and the picture its
    // script's op 0x0e names; the files load on a thread of their own.
    if let Some(a) = area.as_ref() {
        let key = (a.current.world, a.current.area, a.current.state.setup.radar);
        if hud.radar_key != Some(key) {
            hud.radar_key = Some(key);
            hud.radar = None;
            let source = gallery.source.clone();
            hud.radar_loading = crate::area::world_code(key.0)
                .map(|code| std::thread::spawn(move || nav_map::load(&source, code, key.1, key.2)));
        }
    }
    if hud.radar_loading.as_ref().is_some_and(|h| h.is_finished()) {
        let loaded = hud
            .radar_loading
            .take()
            .and_then(|h| h.join().ok())
            .flatten();
        let Hud { radar, slots, .. } = &mut *hud;
        *radar = loaded.map(|l| {
            let r = visual::radar::Radar::new(l.picture, visual::radar::WIDE_ORIGIN, slots);
            (r, l.texture, l.frame)
        });
    }
    // FUN_140179fe0 draws while the save's config bit 3 (Navigation Map)
    // is set and no forced battle runs (FUN_1402e53b0, FUN_1403abd00); the
    // cursor turns by atan2(f.x, f.z) of the player's heading.
    let player = (game.config_flags & 8 != 0 && game.battle_style != 2).then(|| {
        let p = &game.sora.player;
        (to_world(p.position), p.yaw.sin().atan2(-p.yaw.cos()))
    });
    let Hud { radar, slots, .. } = &mut *hud;
    if let Some((r, _, _)) = radar.as_mut() {
        r.update(slots, player);
    }
    // A party limit's gauge and combo counter (FUN_1403d96d0 shows them,
    // FUN_1403d8f40 hides them).
    let values = game
        .party_limit
        .as_ref()
        .map(|r| r.hud_values())
        .or_else(|| summon::hud_values(&game));
    let Hud {
        limit_hud, slots, ..
    } = &mut *hud;
    match values {
        Some((limit, command, time, hits)) => {
            let h = limit_hud.get_or_insert_with(|| {
                party_limit::LimitHud::start(game.party_limits.clone(), limit, command, time, slots)
            });
            h.update(time, hits, slots);
        }
        None => {
            if let Some(h) = limit_hud.take() {
                h.end(slots);
            }
        }
    }
    mission_readout::register(&game, &mut hud);
    mission_gauges(&game, &mut hud);
    mission_counts(&game, &mut hud);
    mission_readout::update(&mut game, &mut hud);
    light_cycle_race::hud_update(&mut game, &mut hud);
    hud.updated = true;
}

/// A mission gauge on the HUD: dk::MISSION_GAUGE drawn from the mission's
/// own sheet, following its gauge in the mission's shared store.
pub struct MissionGaugeHud {
    index: u8,
    sheet: Arc<visual::hud::Sheet>,
    gauge: visual::limit_hud::LimitGauge,
    warned: bool,
}

pub struct MissionCountHud {
    combo: bool,
    index: u8,
    sheet: Arc<visual::hud::Sheet>,
    counter: visual::limit_hud::ComboCounter,
}

/// The mission's counts and combo counter: shown as the mission starts
/// (FUN_1403fc080 -> FUN_1403f9da0: dk::COUNTER with the count's digits,
/// FUN_1403b6f90 of its maximum, mode 1 when the maximum had bit 30, its
/// second row the maximum; FUN_1403fa730 for the combo, its hits and best), each
/// following its value; a disabled count is taken down (FUN_1403fa070).
fn mission_counts(game: &Game, hud: &mut Hud) {
    let Hud {
        mission_counts,
        mission_banner,
        slots,
        ..
    } = hud;
    *mission_banner = game.mission.as_ref().and_then(|m| m.banner_quads());
    let Some(mission) = game.mission.as_ref() else {
        for c in mission_counts.take().into_iter().flatten() {
            c.counter.release(slots);
        }
        return;
    };
    let (counts, combo) = enemy_script::fighters_teamwork()
        .lock()
        .map(|t| (t.counts, t.combo))
        .unwrap_or_default();
    let shown = mission_counts.get_or_insert_with(|| {
        mission
            .count_widgets
            .iter()
            .filter(|w| !w.timer && !w.watch)
            .filter_map(|w| {
                // The combo counter is always two rows (FUN_1403fa730): the
                // hits and the best.
                let (max, two_rows) = if w.combo {
                    (combo.max, true)
                } else {
                    let raw = mission
                        .counts
                        .iter()
                        .find(|c| c.0 == w.index)
                        .map_or(0, |c| c.2);
                    ((raw & 0xbfff_ffff) as i32, raw >> 30 & 1 != 0)
                };
                let side = match w.side {
                    0 => visual::limit_hud::Side::Left,
                    1 => visual::limit_hud::Side::Right,
                    _ => visual::limit_hud::Side::Centre,
                };
                let counter = visual::limit_hud::ComboCounter::with_mode(
                    &w.sheet.sequence,
                    side,
                    w.slot,
                    visual::limit_hud::digits_of(max),
                    two_rows,
                    slots,
                )?;
                Some(MissionCountHud {
                    combo: w.combo,
                    index: w.index,
                    sheet: w.sheet.clone(),
                    counter,
                })
            })
            .collect()
    });
    shown.retain(|c| {
        let gone = !c.combo && counts.get(usize::from(c.index)).is_some_and(|k| k.disabled);
        if gone {
            c.counter.release(slots);
        }
        !gone
    });
    for c in shown.iter_mut() {
        if c.combo {
            c.counter.set_value(combo.value);
            c.counter.set_second(combo.best);
        } else if let Some(k) = counts.get(usize::from(c.index)) {
            c.counter.set_value(k.value);
            c.counter.set_second(k.max);
        }
        c.counter.update(&c.sheet.sequence, slots);
    }
}

/// The mission's gauges: shown as the mission starts (FUN_1403fc080), each
/// following its value and warning (FUN_1403fa310), and gone with the
/// mission (their slots emptied).
fn mission_gauges(game: &Game, hud: &mut Hud) {
    let Hud {
        mission_gauges,
        slots,
        ..
    } = hud;
    let Some(mission) = game.mission.as_ref() else {
        for g in mission_gauges.take().into_iter().flatten() {
            g.gauge.release(slots);
        }
        return;
    };
    let gauges: Vec<enemy::world::Gauge> = enemy_script::fighters_teamwork()
        .lock()
        .map(|t| t.gauges.clone())
        .unwrap_or_default();
    let shown = mission_gauges.get_or_insert_with(|| {
        mission
            .widgets
            .iter()
            .filter_map(|w| {
                let g = gauges.iter().find(|g| g.index == w.index)?;
                let side = match w.side {
                    0 => visual::limit_hud::Side::Left,
                    1 => visual::limit_hud::Side::Right,
                    _ => visual::limit_hud::Side::Centre,
                };
                let gauge = visual::limit_hud::LimitGauge::new(
                    &w.sheet.sequence,
                    side,
                    w.slot,
                    g.max as f32,
                    g.value,
                    slots,
                )?;
                Some(MissionGaugeHud {
                    index: w.index,
                    sheet: w.sheet.clone(),
                    gauge,
                    warned: false,
                })
            })
            .collect()
    });
    for h in shown.iter_mut() {
        if let Some(g) = gauges.iter().find(|g| g.index == h.index) {
            h.gauge.set(g.value);
            if g.warned != h.warned {
                h.warned = g.warned;
                h.gauge.warn(&h.sheet.sequence, g.warned);
            }
        }
        h.gauge.update(&h.sheet.sequence, slots);
    }
}

/// The command menu's sheet: a limit's `comd` while it wears one.
pub fn menu_sheet<'a>(
    own: &'a Sheet,
    skin: &'a Option<(Arc<party_limit::LimitSource>, usize)>,
    object: &'a Option<(u32, Arc<Sheet>)>,
) -> &'a Sheet {
    skin.as_ref()
        .and_then(|(src, l)| src.limits[*l].menu_sheet.as_ref())
        .or_else(|| object.as_ref().map(|(_, s)| &**s))
        .unwrap_or(own)
}

#[allow(clippy::too_many_arguments)]
pub fn hud_present(
    hud: Option<ResMut<Hud>>,
    talk: Option<Res<Talk>>,
    area: Option<Res<AreaRes>>,
    skate: Res<crate::skate::Skate>,
    debug: Res<debug_menu::DebugMenu>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    tutorial: Option<Res<field_tutorial::FieldTutorial>>,
    mut canvas: ResMut<visual::hud_canvas::HudCanvas>,
    mut commands: Commands,
) {
    let Some(mut hud) = hud else { return };
    if !hud.updated {
        return;
    }
    hud.updated = false;
    if std::mem::take(&mut hud.forget) {
        canvas.forget();
    }
    let Hud {
        sheets,
        gauge,
        friends,
        enemy_gauge,
        field,
        reticle_draw,
        image,
        scale,
        compare,
        menu,
        panels,
        limit_hud,
        menu_skin,
        object_skin,
        treasure,
        mission_gauges,
        mission_counts,
        mission_timer,
        mission_watch,
        mission_banner,
        cycle_prompt,
        exp_popups,
        next_exp,
        munny_window,
        info_bar,
        radar,
        ..
    } = &mut *hud;
    // The limit file whose sheets the texture list borrows while a limit's
    // HUD is up.
    let limit_sheets = limit_hud.as_ref().map(|h| h.sheets());
    let mut textures: Vec<Texture> = sheets
        .iter()
        .map(|s| Texture {
            rgba: &s.texture_rgba,
            size: s.texture_size.map(|v| v as usize),
            texel_scale: s.texel_scale as f32,
        })
        .collect();
    let field_sheet = textures.len();
    textures.push(Texture {
        rgba: &field.texture_rgba,
        size: field.texture_size.map(|v| v as usize),
        texel_scale: field.texel_scale as f32,
    });
    // The radar's frame (radar.tm2) and picture.
    let radar_sheets = radar.as_ref().map(|(_, picture, frame)| {
        let at = textures.len();
        for t in [frame, picture] {
            textures.push(Texture {
                rgba: &t.rgba,
                size: t.size.map(|v| v as usize),
                texel_scale: t.texel_scale,
            });
        }
        at
    });
    let mut lock_on = reticle_draw.take();
    if let Some(Draw::Quads { sheet, .. }) = lock_on.as_mut() {
        *sheet = field_sheet;
    }
    // The command menu (priorities 0x14b5..0x14b7) draws before the gauge
    // (7000).
    let mut draws: Vec<Draw> = Vec::new();
    let mut menu_font = None;
    if let Some(m) = menu {
        let first = textures.len();
        menu_font = Some((first + 1, m.font.widths.clone()));
        let sheet = menu_sheet(&m.sheet, menu_skin, object_skin);
        textures.push(Texture {
            rgba: &sheet.texture_rgba,
            size: sheet.texture_size.map(|v| v as usize),
            texel_scale: sheet.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &m.font.rgba,
            size: m.font.size.map(|v| v as usize),
            texel_scale: m.font.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &m.icons.rgba,
            size: m.icons.size.map(|v| v as usize),
            texel_scale: m.icons.texel_scale as f32,
        });
        // While riding, Skate 3's score HUD replaces the command menu and
        // the gauge.
        draws = if skate.replaces_hud() {
            Vec::new()
        } else {
            m.menu.draw(
                &sheet.sequence,
                &field_command_menu::Font {
                    widths: &m.font.widths,
                    pad: 1,
                },
                first,
                first + 1,
                first + 2,
            )
        };
    }
    if !skate.replaces_hud() {
        // The EXP popups (3800), the reticle (4000), NEXT_EXP (4500) and
        // GET_MUNNY (4600) draw before the command menu.
        let mut early = exp_popups.draw(&field.sequence, field_sheet);
        early.extend(lock_on);
        early.extend(next_exp.draw(&field.sequence, field_sheet));
        early.extend(munny_window.draw(&field.sequence, field_sheet));
        // The radar (5000).
        if let (Some((r, _, _)), Some(at)) = (radar.as_ref(), radar_sheets) {
            early.extend(r.draw(at, at + 1));
        }
        draws.splice(0..0, early);
        let seqs: Vec<_> = sheets.iter().map(|s| &s.sequence).collect();
        for friend in friends.iter_mut().flatten() {
            draws.extend(friend.draw(&seqs));
        }
        draws.extend(gauge.draw(&seqs));
        draws.extend(enemy_gauge.draw(&sheets[0].sequence, 0));
        // A party limit's gauge and combo counter (MISSION_GAUGE, COUNTER).
        if let (Some(h), Some((src, limit))) = (limit_hud.as_mut(), limit_sheets.as_ref()) {
            let l = &src.limits[*limit];
            let mut at = [usize::MAX; 2];
            for (k, sheet) in [&l.gauge_sheet, &l.counter_sheet].into_iter().enumerate() {
                if let Some(s) = sheet {
                    at[k] = textures.len();
                    textures.push(Texture {
                        rgba: &s.texture_rgba,
                        size: s.texture_size.map(|v| v as usize),
                        texel_scale: s.texel_scale as f32,
                    });
                }
            }
            draws.extend(h.draw(at[0], at[1]));
        }
        // The mission's gauges (dk::MISSION_GAUGE), each from its sheet.
        for g in mission_gauges.iter_mut().flatten() {
            let at = textures.len();
            textures.push(Texture {
                rgba: &g.sheet.texture_rgba,
                size: g.sheet.texture_size.map(|v| v as usize),
                texel_scale: g.sheet.texel_scale as f32,
            });
            draws.extend(g.gauge.draw(&g.sheet.sequence, at));
        }
        // The mission's counts and combo counter (dk::COUNTER).
        for c in mission_counts.iter_mut().flatten() {
            let at = textures.len();
            textures.push(Texture {
                rgba: &c.sheet.texture_rgba,
                size: c.sheet.texture_size.map(|v| v as usize),
                texel_scale: c.sheet.texel_scale as f32,
            });
            draws.extend(c.counter.draw(&c.sheet.sequence, at));
        }
        // The mission's start banner (sa::COUNTDOWN, sa::ROUND_NUMBER).
        if let Some((sheet, quads)) = mission_banner.as_ref() {
            let at = textures.len();
            textures.push(Texture {
                rgba: &sheet.texture_rgba,
                size: sheet.texture_size.map(|v| v as usize),
                texel_scale: sheet.texel_scale as f32,
            });
            draws.push(visual::gauge::Draw::Quads {
                quads: quads.clone(),
                z: 0,
                sheet: at,
            });
        }
        // The mission's timer and stopwatch (dk::TIMER, FUN_14018d830).
        let frames = enemy_script::fighters_teamwork()
            .lock()
            .map_or(0, |t| t.timer.shown_frames);
        for r in [mission_timer.as_ref(), mission_watch.as_ref()]
            .into_iter()
            .flatten()
        {
            let at = textures.len();
            textures.push(Texture {
                rgba: &r.sheet.texture_rgba,
                size: r.sheet.texture_size.map(|v| v as usize),
                texel_scale: r.sheet.texel_scale as f32,
            });
            draws.push(visual::gauge::Draw::Quads {
                quads: r.quads(frames),
                z: 0,
                sheet: at,
            });
        }
        // The Light Cycle's turn arrows (tr_cy.2ld).
        if let Some((sheet, prompt)) = cycle_prompt.as_ref() {
            let at = textures.len();
            textures.push(Texture {
                rgba: &sheet.texture_rgba,
                size: sheet.texture_size.map(|v| v as usize),
                texel_scale: sheet.texel_scale as f32,
            });
            draws.extend(prompt.draw(&sheet.sequence, at));
        }
        if let Some((font_sheet, widths)) = menu_font.as_ref() {
            let font = field_command_menu::Font { widths, pad: 1 };
            // The information bar (8000) before the level-up panels (9000).
            draws.extend(info_bar.draw(&sheets[0].sequence, &font, 0, *font_sheet));
            draws.extend(panels.draw(&sheets[0].sequence, &font, 0, *font_sheet));
            let picture = treasure.picture().map(|t| {
                textures.push(Texture {
                    rgba: &t.rgba,
                    size: t.size.map(|v| v as usize),
                    texel_scale: t.texel_scale,
                });
                textures.len() - 1
            });
            draws.extend(treasure.draw(&sheets[0].sequence, &font, 0, *font_sheet, picture));
        }
    }
    // A field tutorial's window (WINDOW_OBJ2D, priority 25000).
    if let Some((w, art)) = tutorial.as_ref().and_then(|t| t.window()) {
        let first = textures.len();
        textures.push(Texture {
            rgba: &art.sheet.texture_rgba,
            size: art.sheet.texture_size.map(|v| v as usize),
            texel_scale: art.sheet.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &art.font.rgba,
            size: art.font.size.map(|v| v as usize),
            texel_scale: art.font.texel_scale as f32,
        });
        let icons = art.icons.as_ref().map(|i| {
            textures.push(Texture {
                rgba: &i.rgba,
                size: i.size.map(|v| v as usize),
                texel_scale: i.texel_scale as f32,
            });
            first + 2
        });
        draws.extend(w.draw_with_icons(first, first + 1, icons));
    }
    // Message windows (task priority 25000) draw above the HUD.
    if let Some(t) = &talk {
        let first = textures.len();
        textures.push(Texture {
            rgba: &t.sheet.texture_rgba,
            size: t.sheet.texture_size.map(|v| v as usize),
            texel_scale: t.sheet.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &t.font.rgba,
            size: t.font.size.map(|v| v as usize),
            texel_scale: t.font.texel_scale as f32,
        });
        for w in t.closing.iter().chain(&t.current) {
            draws.extend(w.draw(first, first + 1));
        }
    }
    // Place name banner and the exit guide (system font, white).
    if let (Some(a), Some((sheet, widths))) = (area.as_ref(), menu_font.as_ref())
        && a.transition.is_none()
    {
        let sheet = *sheet;
        let font = field_command_menu::Font { widths, pad: 1 };
        for (text, y) in [a.banner.as_ref().map(|b| &b.0), a.guide.as_ref()]
            .into_iter()
            .zip([192., 384.])
            .filter_map(|(t, y)| t.map(|t| (t, y)))
        {
            let size = 20.;
            let width = field_command_menu::text_width(text, &font, size);
            let origin = [256. - width / 2., y - 24. * size / 18.];
            draws.push(Draw::Quads {
                quads: field_command_menu::text_quads_sized(text, origin, [1.; 4], &font, size),
                z: 0,
                sheet,
            });
        }
    }
    // The skateboard key's notice (system font, white, upper centre).
    if let (Some((text, _)), Some((sheet, widths))) = (skate.notice.as_ref(), menu_font.as_ref()) {
        let font = field_command_menu::Font { widths, pad: 1 };
        let size = 14.;
        let width = field_command_menu::text_width(text, &font, size);
        let origin = [256. - width / 2., 112. - 24. * size / 18.];
        draws.push(Draw::Quads {
            quads: field_command_menu::text_quads_sized(text, origin, [1.; 4], &font, size),
            z: 0,
            sheet: *sheet,
        });
    }
    if !debug.visible()
        && let Some((sheet, widths)) = menu_font.as_ref()
    {
        let font = field_command_menu::Font { widths, pad: 1 };
        let status = format!(
            "F3 Debug menu   F2 Help   Enemies {}/{}: {}",
            gallery.actors.len(),
            enemy_gallery::MAX_ACTORS,
            gallery.status
        );
        let label = pause_menu::encode_text(&status);
        let size =
            12_f32.min(12. * 480. / field_command_menu::text_width(&label, &font, 12.).max(1.));
        draws.push(Draw::Quads {
            quads: field_command_menu::text_quads_sized(&label, [16., 20.], [1.; 4], &font, size),
            z: 0,
            sheet: *sheet,
        });
    }
    // The debug menu (F3) draws over everything, also while it closes.
    if debug.visible()
        && let Some((sheet, widths)) = menu_font.as_ref()
    {
        let white = textures.len();
        textures.push(Texture {
            rgba: &debug_menu::WHITE,
            size: [1, 1],
            texel_scale: 1.,
        });
        draws.extend(debug_menu::draws(&debug.view, white, *sheet, widths));
    }
    canvas.draw(image.id(), *scale, &draws, &textures);
    if let Some(c) = compare {
        c.frame(&draws, &textures, image, &mut commands);
    }
}

/// One tick of the Keyblade's attack windows against the enemy, then the
/// enemy's own tick. Attack spheres: weapon bone 2 entries of the window's
/// collision group, placed through Sora's hand and swept from last frame;
/// target spheres: the enemy's HIT entries on its animated bones.
/// The enemy's TARGET shapes this tick, in simulation space.
pub fn enemy_targets(rt: &EnemyRuntime) -> Vec<player::ptya::Target> {
    if !rt.enabled {
        return Vec::new();
    }
    let e = &rt.enemy;
    let turn = Quat::from_rotation_y(e.yaw);
    let at = Vec3::from_array(e.position);
    let Some(ec) = rt.clips.0.get(&e.motion) else {
        return Vec::new();
    };
    let Some(bones) = ec
        .bones
        .get((e.motion_tick as usize).min(ec.bones.len().saturating_sub(1)))
    else {
        return Vec::new();
    };
    rt.targets
        .iter()
        .filter_map(|&(b, offset, radius, height)| {
            let m = bones.get(&b)?;
            Some(player::ptya::Target {
                centre: (at + turn * m.transform_point3(offset)).to_array(),
                radius,
                height,
            })
        })
        .collect()
}

pub fn combat_tick(game: &mut Game, tick: u64) {
    let Game {
        sora: Fighter { player, vitals, .. },
        sora_obj_shapes,
        sora_weight,
        clips,
        clip_poses,
        poses,
        enemy,
        params,
        world,
        action_started,
        autoplay,
        log,
        sound_at,
        sound_owned,
        sound_keys,
        sound_fades,
        motion_sounds,
        effect_queue,
        fx_calls,
        magic,
        debug_blow,
        drive,
        cheats,
        sora_attack,
        hero_hit_tick,
        enemy_battle_tour,
        sephiroth_tour,
        magic_tour,
        magic_shift,
        wall,
        party,
        versus,
        ..
    } = game;
    let Some(rt) = enemy.as_mut() else { return };
    // The unattended run's test blows (not with another player: that
    // Sora's hits are the test there).
    let debug_blow = std::mem::take(debug_blow)
        || (autoplay.is_some()
            && !*enemy_battle_tour
            && !*sephiroth_tour
            && !*magic_tour
            && !*versus
            && AUTOPLAY_BLOWS.contains(&tick));
    let act_at_start = rt.enemy.current_act();
    let place = if *magic_tour {
        magic_tour::place(tick, *magic_shift)
    } else {
        tick == 380
    };
    if autoplay.is_some() && !*enemy_battle_tour && place {
        // Unattended runs place the target just ahead of Sora.
        let f = Vec3::new(player.yaw.sin(), 0., player.yaw.cos());
        let distance = if *magic_tour {
            magic_tour::place_distance(tick, *magic_shift)
        } else {
            110.
        };
        let at = Vec3::from_array(player.position) + f * distance;
        rt.enemy.position = at.to_array();
        rt.enemy.spawn = at.to_array();
    }
    let sora_at = Vec3::from_array(player.position);
    let sora_turn = Quat::from_rotation_y(player.yaw);
    let clip = poses[&player.pose_key()];
    let frame = player.motion_frame(clips) as usize;
    let cp = &clip_poses[clip];
    // Each Keyblade slot's place (`keyblade_origin`): a weapon-bank hit
    // sound plays there.
    let blades = [&cp.weapon, &cp.weapon2].map(|w| {
        let m = w.get(frame.min(w.len().checked_sub(1)?))?;
        let at = (sora_at + sora_turn * m.transform_point3(Vec3::ZERO)).to_array();
        Some(SoundWeapon { at, bank: None })
    });
    let e = &rt.enemy;
    let targetable = rt.enabled && e.targetable();
    let enemy_turn = Quat::from_rotation_y(e.yaw);
    let enemy_at = Vec3::from_array(e.position);
    let ec = &rt.clips.0[&e.motion];
    let bones = &ec.bones[(e.motion_tick as usize).min(ec.bones.len() - 1)];
    let body: Vec<(Vec3, f32, bool)> = rt
        .body
        .iter()
        .filter_map(|&(b, offset, r, high)| {
            let m = bones.get(&b)?;
            Some((enemy_at + enemy_turn * m.transform_point3(offset), r, high))
        })
        .collect();
    let mut hit = None;
    // Live guard (ATKP Type 2/3) spheres: centre, radius, ATKP.
    let mut guards: Vec<(Vec3, f32, u16, Option<u64>)> = Vec::new();
    // The attack windows this frame: slot 0's Keyblade, slot 1's (Valor,
    // Master and Final), then Sora's own (the drive motions' ATKP 124 /
    // 125 on his object's attack shapes), each with its spheres.
    let mut active: Vec<ActiveVolume> = Vec::new();
    for (hand, (blade, weapon, hits)) in [
        (&cp.blade, &cp.weapon, &cp.hits),
        (&cp.blade2, &cp.weapon2, &cp.hits2),
    ]
    .into_iter()
    .enumerate()
    {
        if blade.is_empty() || weapon.is_empty() {
            continue;
        }
        let f = frame.min(blade.len() - 1);
        let to_model = weapon[f.min(weapon.len() - 1)] * blade[f];
        for (w, &(start, end, atkp, group)) in hits.iter().enumerate() {
            if (frame as u32) < start || frame as u32 > end {
                continue;
            }
            let spheres = rt.blade[hand]
                .get(&group)
                .into_iter()
                .flatten()
                .map(|&(offset, radius)| {
                    (
                        sora_at + sora_turn * to_model.transform_point3(offset),
                        radius,
                        radius,
                    )
                })
                .collect();
            active.push((
                (*action_started << 7) | (hand as u64) << 5 | w as u64,
                atkp,
                spheres,
            ));
        }
    }
    if let Some(bones) = cp.body.get(frame.min(cp.body.len().saturating_sub(1))) {
        for (w, &(start, end, atkp, group)) in cp.actor_hits.iter().enumerate() {
            if (frame as u32) < start || frame as u32 > end {
                continue;
            }
            let spheres = sora_attack
                .get(&group)
                .into_iter()
                .flatten()
                .filter_map(|s| Some((s.centre(bones, sora_at, sora_turn)?, s.radius, s.height)))
                .collect();
            active.push(((*action_started << 7) | 2 << 5 | w as u64, atkp, spheres));
        }
    }
    for (instance, atkp, spheres) in active {
        ensure_attack_rows(rt, atkp, 0);
        // Guard types never test bodies (FUN_1403cff40).
        let guard = rt.rows.get(&atkp).is_some_and(|r| matches!(r.kind, 2 | 3));
        // FUN_1403cf400 / FUN_1403cf490: the attack's id and combo group
        // (ATKP ComboGroup, else a fresh one per attack).
        rt.instance_seen.insert(instance, tick);
        let (aid, _) = *rt.instance_ids.entry(instance).or_insert_with(|| {
            let combo = rt
                .steps
                .get(&(atkp, 0))
                .map_or(0, |r| r[0].combo_group as i32);
            let group = if combo != 0 {
                combo
            } else {
                combat::allocate_group(&mut rt.next_group)
            };
            (rt.ids.allocate(), group)
        });
        // FUN_1403d2060: an attack hits a target once per record bit.
        if !guard && rt.enemy.record.has(aid) {
            continue;
        }
        for (i, (centre, radius, height)) in spheres.into_iter().enumerate() {
            let previous = rt.previous.insert((instance, i), centre);
            if guard {
                guards.push((centre, radius, atkp, None));
                continue;
            }
            if !targetable {
                continue;
            }
            for c in combat::swept(centre.to_array(), previous.map(|p| p.to_array()), radius) {
                if hit.is_none()
                    && let Some(&(target, target_radius, high)) = body.iter().find(|(b, r, _)| {
                        combat::volume_hits_sphere(c, radius, height, b.to_array(), *r)
                    })
                {
                    let at = (Vec3::from_array(c), target, target_radius);
                    hit = Some((instance, atkp, 0u8, high, at, None::<Vec3>, None::<u64>));
                }
            }
        }
    }
    // Spell volumes (YS::ATTACK_MAGIC): guards join the clash list, damaging
    // volumes are tested against the Shadow's HIT spheres after the weapon
    // (one body hit per target per frame, FUN_1403cff40).
    if let Some(m) = magic.as_mut() {
        let volumes = m.volumes.clone();
        for v in &volumes {
            ensure_attack_rows(rt, v.atkp, v.sub);
        }
        for v in &volumes {
            let centre = Vec3::from_array(v.centre);
            match v.role {
                player::magic::Role::Guard => {
                    guards.push((centre, v.radius, v.atkp, Some(v.key)));
                }
                player::magic::Role::Damage => {
                    if !targetable || hit.is_some() {
                        continue;
                    }
                    let key = magic_room::KEY_BASE | v.key;
                    rt.instance_seen.insert(key, tick);
                    let (aid, _) = *rt.instance_ids.entry(key).or_insert_with(|| {
                        let combo = rt
                            .steps
                            .get(&(v.atkp, v.sub))
                            .map_or(0, |r| r[0].combo_group as i32);
                        let group = if combo != 0 {
                            combo
                        } else {
                            combat::allocate_group(&mut rt.next_group)
                        };
                        (rt.ids.allocate(), group)
                    });
                    if rt.enemy.record.has(aid) {
                        continue;
                    }
                    for c in combat::swept_volume(v.centre, v.previous, v.radius, v.height) {
                        if hit.is_none()
                            && let Some(&(target, target_radius, high)) =
                                body.iter().find(|(b, r, _)| {
                                    combat::volume_hits_sphere(
                                        c,
                                        v.radius,
                                        v.height,
                                        b.to_array(),
                                        *r,
                                    )
                                })
                        {
                            let at = (Vec3::from_array(c), target, target_radius);
                            let moving = v.moving.map(Vec3::from_array);
                            hit = Some((key, v.atkp, v.sub, high, at, moving, Some(v.key)));
                        }
                    }
                }
            }
        }
    }
    // The enemy's record advances once a tick (FUN_1403cf4b0), like Sora's.
    let in_damage_motion = (10..=39).contains(&player.motion_id(clips));
    vitals.record.tick(1., in_damage_motion);
    rt.enemy.record.tick(1., false);
    if let Some((instance, ..)) = &hit {
        // The volume hit an actor: it no longer tests the map (wall_hit.rs).
        wall.struck(*instance);
    }
    if let Some((instance, atkp, sub, high, (attack_centre, target, target_radius), moving, key)) =
        hit
        && let Some(rows) = rt.steps.get(&(atkp, sub))
        && let Some(&(aid, group)) = rt.instance_ids.get(&instance)
    {
        // The hit direction (FUN_1404373e0): a moving volume's direction,
        // else toward the target from the volume's centre; the weapon uses
        // Sora's facing toward the Shadow.
        let d = match (moving, key) {
            (Some(m), _) => m,
            (None, Some(_)) => enemy_at - attack_centre,
            (None, None) => enemy_at - sora_at,
        } * Vec3::new(1., 0., 1.);
        let dir = d.normalize_or(Vec3::new(player.yaw.sin(), 0., player.yaw.cos()));
        // FUN_1403cf600: record the hit; the consecutive-hit count of its
        // combo group picks the ATKP level row (FUN_1403eb230).
        let cure = matches!(rows[0].kind, 5 | 6);
        let (counted, row) = rt.enemy.record.hit(aid, group, cure, |count| {
            let r = data::battle_tables::step_index(rows, count);
            (r, rows[r].interval)
        });
        let attack = params_of(&rows[row]);
        // The attacker's ability terms (FUN_1403c12f0).
        let ab = &player.abilities;
        vitals.attacker.mods = combat::AttackerMods {
            player_type: true,
            mp_charging: player.mp_charging,
            berserk_strength: ab.berserk_strength as i32,
            element_percent: ab.element.map(i32::from),
            combo_step: player.combo.step as i32,
            ground_limit: ab.ground_combo as i32,
            air_limit: ab.air_combo as i32,
            combo_boost: ab.combo_boost as i32,
            air_combo_boost: ab.air_combo_boost as i32,
            reaction_boost: ab.reaction_boost as i32,
            combo_boost_enabled: ab.has(abilities::bit::COMBO_BOOST),
            air_combo_boost_enabled: ab.has(abilities::bit::AIR_COMBO_BOOST),
            reaction_boost_enabled: ab.has(abilities::bit::REACTION_BOOST),
        };
        if !counted {
            // Recorded but not counted: no damage and no reaction.
        } else if let Some(damage) = rt.enemy.hit(
            dir.to_array(),
            high,
            &attack,
            &vitals.attacker,
            rt.difficulty,
        ) {
            // FUN_140411300: the Shadow remembers who hit it last.
            rt.last_attacker = party_room::Attacker::Sora;
            // FUN_1403d12c0: the attacker's obj+0x120 bit 25, which lets
            // the next press chain the combo.
            player.connected = true;
            // FUN_1403d1730: ATKP +0x2f comes back as HP (vt+0xe8,
            // FUN_1403a75f0 -> FUN_1403d5e50).
            vitals.hp = (vitals.hp + i32::from(rows[row].hp_drain)).min(vitals.target.max_hp);
            effect_queue.push(EffectRequest::VictimSound {
                object: 0,
                reaction: rows[row].reaction,
                key: 0,
            });
            // FUN_1403a8800: the row's DriveDrain fills the gauge (the
            // Shadow is a ZAKO).
            let (mp_charging, boost) = (player.mp_charging, player.abilities.drive_boost);
            // FUN_1403e86b0: each hit Sora lands is Valor Form EXP.
            if let Some(d) = drive.as_mut()
                && d.active
                && d.form == player::forms::VALOR
            {
                d.pending_exp += 1;
            }
            player
                .drive
                .hit(rows[row].drive_drain, true, mp_charging, boost);
            // ATKP HitSound (FUN_1403d12c0 → FUN_1403dadf0); 500xxx ids
            // resolve to the equipped weapon's bank, 500 for this Keyblade.
            // It plays at the struck enemy, a 500xxx id at the Keyblade that
            // owns the window (Sora's own windows: his slot-0 weapon,
            // obj+0xd60); [I] a spell's at the enemy.
            if let Some(&id) = rt.hit_sounds.get(&atkp)
                && id >= 0
            {
                let weapon = match key {
                    Some(_) => None,
                    None if (instance >> 5) & 3 == 1 => blades[1],
                    None => blades[0],
                };
                let (id, at) = object_sound(id as u32, rt.enemy.position, weapon);
                sound_at.push((id, "hit", at));
            }
            // Spark at the contact point on the target's hit shape
            // (FUN_1403d1b40; a sphere here, so height = radius).
            // A spell's row names its own spark.
            let spark = rt
                .hit_effects
                .get(&atkp)
                .copied()
                .or_else(|| key.map(|_| (rows[row].hit_effect, rows[row].hit_effect_random)));
            if let Some((effect, random)) = spark
                && effect != 0
            {
                let v = attack_centre - target;
                let h = target_radius;
                let y = v.y.clamp(-h, h);
                let across = Vec3::new(v.x, 0., v.z).normalize_or_zero()
                    * target_radius
                    * (1. - (y / h) * (y / h)).max(0.).sqrt();
                let contact = target + across + Vec3::Y * y;
                // A spell's spark comes from the spell's own PAX.
                let spell_spark = key.and_then(|k| {
                    magic.as_mut().and_then(|m| {
                        magic_room::spark(m, k, effect, contact.to_array(), dir.to_array(), 1)
                    })
                });
                match spell_spark {
                    Some(calls) => fx_calls.extend(calls),
                    None => effect_queue.push(EffectRequest::Hit {
                        effect,
                        random,
                        contact,
                        direction: dir,
                        container: match (key, (instance >> 5) & 3) {
                            (None, 2) => HitContainer::Own,
                            (None, 1) => HitContainer::Second,
                            _ => HitContainer::Weapon,
                        },
                        // [I] The legacy Shadow sparks only on a counted,
                        // damaging hit; it has no "cannot be damaged" state
                        // or zero resist.
                        context: 1,
                        zero: false,
                    }),
                }
            }
            if let (Some(k), Some(m)) = (key, magic.as_mut()) {
                m.feedback.hit.push(k);
                // The struck object for the hit callback: the room's enemy.
                m.struck.push((k, magic_room::ROOM_ENEMY));
                // Reaction 5 (Magnet): held at a radius drawn between KB1
                // and KB2 (DAT_140783ca0 LCG), spinning by ATKP +0x10.
                if combat::reaction_class(attack.reaction) == 5
                    && let Some(v) = m.volumes.iter().find(|v| v.key == k)
                {
                    let r = &rows[row];
                    let hold = rt.rng.range(r.knockback[0] as f32, r.knockback[1] as f32);
                    rt.enemy.capture(
                        k,
                        Vec3::from_array(v.centre).to_array(),
                        hold,
                        r.spin as f32,
                    );
                }
            }
            rt.hits_landed += 1;
            let record = serde_json::json!({"event":"hit","tick":tick,"atkp":atkp,"sub":sub,"damage":damage,
                "step":row,"combo":player.combo.step,"enemy_hp":rt.enemy.hp,"reaction":format!("{:?}", rt.enemy.reaction),
                "act":format!("{:?}", rt.enemy.current_act()),"high":high});
            if let Some(file) = log.as_mut() {
                let _ = serde_json::to_writer(&mut *file, &record);
                let _ = std::io::Write::write_all(file, b"\n");
            }
        }
    }
    let _ = params;
    // The Shadow's claws against Sora's HIT spheres.
    let e = &rt.enemy;
    let ec = &rt.clips.0[&e.motion];
    let tick_in = e.motion_tick;
    let mut sora_hit = None;
    let mut clash = None;
    // FUN_1403d1f40: R = ReflectRange (0: no test); the attacker of the
    // other attack must lie within R° of this attack's owner's facing.
    let cone = |row: &data::battle_tables::Attack, facing: Vec3, v: Vec3| {
        if row.reflect_range == 0 {
            return true;
        }
        let turn = Quat::from_rotation_y((row.reflect_angle as f32 * 2.).to_radians());
        let f = turn * facing;
        v.dot(f) < -(row.reflect_range as f32).to_radians().cos()
    };
    let sora_facing = Vec3::new(player.yaw.sin(), 0., player.yaw.cos());
    let shadow_facing = Vec3::new(e.yaw.sin(), 0., e.yaw.cos());
    let from_shadow = ((sora_at - enemy_at) * Vec3::new(1., 0., 1.)).normalize_or_zero();
    let clashes = |guard: u16, claw: u16| {
        let (Some(g), Some(c)) = (rt.rows.get(&guard), rt.rows.get(&claw)) else {
            return false;
        };
        // DAT_1405c5e98: the symmetric clash pairs 0-0, 0-2, 0-3, 1-3.
        let pair = (g.kind.min(c.kind), g.kind.max(c.kind));
        matches!(pair, (0, 0) | (0, 2) | (0, 3) | (1, 3))
            && cone(g, sora_facing, from_shadow)
            && cone(c, shadow_facing, -from_shadow)
    };
    let mut claw_samples: Vec<party_room::ClawSample> = Vec::new();
    if rt.enabled && e.alive() && !e.sunk {
        let bones = &ec.bones[(tick_in as usize).min(ec.bones.len() - 1)];
        let sora_bones = &cp.body[frame.min(cp.body.len().saturating_sub(1))];
        let sora_spheres: Vec<(Vec3, f32, bool)> = rt
            .sora_body
            .iter()
            .filter_map(|&(b, offset, r, high)| {
                let m = sora_bones.get(&b)?;
                Some((sora_at + sora_turn * m.transform_point3(offset), r, high))
            })
            .collect();
        for (w, &(start, end, atkp, group)) in ec.windows.iter().enumerate() {
            if tick_in < start || tick_in > end {
                continue;
            }
            let instance = (1 << 63) | ((e.motion_serial as u64) << 4) | w as u64;
            rt.instance_seen.insert(instance, tick);
            let (aid, _) = *rt.instance_ids.entry(instance).or_insert_with(|| {
                let combo = rt
                    .steps
                    .get(&(atkp, 0))
                    .map_or(0, |r| r[0].combo_group as i32);
                let group = if combo != 0 {
                    combo
                } else {
                    combat::allocate_group(&mut rt.next_group)
                };
                (rt.ids.allocate(), group)
            });
            let sora_has = vitals.record.has(aid);
            let group_id = rt.instance_ids[&instance].1;
            for (i, &(b, offset, radius)) in rt.claws.get(&group).into_iter().flatten().enumerate()
            {
                let Some(m) = bones.get(&b) else { continue };
                let centre = enemy_at + enemy_turn * m.transform_point3(offset);
                let previous = rt.claw_previous.insert((instance, i), centre);
                let points =
                    combat::swept(centre.to_array(), previous.map(|p| p.to_array()), radius);
                if let Some(rows) = rt.steps.get(&(atkp, 0)) {
                    claw_samples.push(party_room::ClawSample {
                        instance,
                        object: 0,
                        atkp,
                        aid,
                        group: group_id,
                        radius,
                        centre,
                        points: points.clone(),
                        rows: rows.clone(),
                        only: None,
                        strike: None,
                    });
                }
                if sora_has {
                    continue;
                }
                for c in points {
                    // Attack-vs-attack clashes run before the body pass.
                    if clash.is_none()
                        && let Some(&(g, gr, guard, gkey)) =
                            guards.iter().find(|(g, gr, guard, _)| {
                                combat::spheres_overlap(c, radius, g.to_array(), *gr)
                                    && clashes(*guard, atkp)
                            })
                    {
                        clash = Some((instance, atkp, guard, Vec3::from_array(c), g, gr, gkey));
                    }
                    if sora_hit.is_none()
                        && clash.is_none_or(|k| k.0 != instance)
                        && let Some(&(body, body_radius, high)) = sora_spheres
                            .iter()
                            .find(|(b, r, _)| combat::spheres_overlap(c, radius, b.to_array(), *r))
                    {
                        sora_hit = Some((
                            instance,
                            atkp,
                            high,
                            (Vec3::from_array(c), body, body_radius),
                        ));
                    }
                }
            }
        }
    }
    rt.claws_now = claw_samples;
    // A guarded claw: FUN_1403d2140 both ways, Sora's FUN_1403d61d0 and the
    // Shadow's FUN_140411060.
    if let Some((instance, claw, guard, claw_at, g, gr, gkey)) = clash
        && let (Some(&gr_row), Some(&claw_row)) = (rt.rows.get(&guard), rt.rows.get(&claw))
    {
        // attack_get_reflect_count (+0xb0): each clash bumps the guard's
        // counter, which Reflect's counter tiers read.
        if let (Some(k), Some(m)) = (gkey, magic.as_mut()) {
            *m.reflected.entry(k).or_insert(0) += 1;
        }
        if let Some(&(aid, _)) = rt.instance_ids.get(&instance) {
            vitals.record.mark(aid);
        }
        // FUN_1403d61d0 first sets obj+0x120 bit 25 ("connected").
        player.connected = true;
        // FUN_1403d0f00: at the guard sphere's surface toward the claw.
        let contact = g + (claw_at - g).normalize_or_zero() * gr;
        let (s, t) = (gr_row.refact_self, claw_row.refact_other);
        let outcome = if s == 2 || t == 2 {
            effect_queue.push(EffectRequest::ClashSpark {
                object: 0,
                effect: claw_row.hit_effect,
                own: claw_row.refact_self == 2,
                guard: Some((gr_row.hit_effect, gr_row.refact_self == 2)),
                member: None,
                element: 13,
                at: contact,
            });
            "pass"
        } else if !player.action.airborne() && (s != 0 || t != 0) {
            // Sora is the player character (0x6c8 bit 7): effect 11.
            effect_queue.push(EffectRequest::ClashSpark {
                object: 0,
                effect: claw_row.hit_effect,
                own: claw_row.refact_self == 2,
                guard: Some((gr_row.hit_effect, gr_row.refact_self == 2)),
                member: None,
                element: 11,
                at: contact,
            });
            if player
                .guard_recoil([from_shadow.x, from_shadow.z], clips)
                .is_some()
            {
                *action_started = tick;
            }
            vitals.invulnerable = 80.;
            "guard"
        } else {
            // FUN_1403d61d0's last branch: the bounce.
            effect_queue.push(EffectRequest::ClashSpark {
                object: 0,
                effect: claw_row.hit_effect,
                own: claw_row.refact_self == 2,
                guard: Some((gr_row.hit_effect, gr_row.refact_self == 2)),
                member: None,
                element: 13,
                at: contact,
            });
            if player.guard_bounce(&rt.enemy.sstm, clips).is_some() {
                *action_started = tick;
            }
            "bounce"
        };
        if claw_row.refact_self != 2 && claw_row.reflect_motion != 0 {
            rt.enemy.reflect(
                claw_row.reflect_motion as usize,
                claw_row.reflect_hit_back as f32,
            );
        }
        let record = serde_json::json!({"event":"guard","tick":tick,"outcome":outcome,
            "guard_atkp":guard,"claw_atkp":claw,"reflect_motion":claw_row.reflect_motion,
            "contact":contact.to_array()});
        if let Some(file) = log.as_mut() {
            let _ = serde_json::to_writer(&mut *file, &record);
            let _ = std::io::Write::write_all(file, b"\n");
        }
    }
    vitals.invulnerable = (vitals.invulnerable - 1.).max(0.);
    if debug_blow && vitals.hp > 0 {
        // Reaction 4 with KB1 and KB2 both 0 (the SSTM blow), away from
        // the enemy; no damage.
        let d = ((sora_at - enemy_at) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::Z);
        let hit = player::Hit {
            reaction: 4,
            original: 4,
            direction: [d.x, d.z],
            high: true,
            knockback: [0, 0],
        };
        let started = player.react(&hit, &rt.enemy.sstm, clips);
        if started.is_some() {
            *action_started = tick;
        }
        let record = serde_json::json!({"event":"sora_blow_debug","tick":tick,
            "reaction":format!("{started:?}")});
        if let Some(file) = log.as_mut() {
            let _ = serde_json::to_writer(&mut *file, &record);
            let _ = std::io::Write::write_all(file, b"\n");
        }
    }
    // Aerial Recovery's range 27 (obj+0x18c bit 22) takes no damage.
    if player.range_invulnerable(clips) || cheats.invincible {
        vitals.invulnerable = vitals.invulnerable.max(1.);
    }
    if let Some((instance, atkp, _, _)) = sora_hit
        && vitals.invulnerable > 0.
    {
        // FUN_1403d65a0: no damage while +0xd70 runs (the hit is still
        // recorded).
        if let Some(&(aid, group)) = rt.instance_ids.get(&instance) {
            vitals.record.hit(aid, group, false, |_| (0, 0));
        }
        let record = serde_json::json!({"event":"sora_hit_invulnerable","tick":tick,"atkp":atkp});
        if let Some(file) = log.as_mut() {
            let _ = serde_json::to_writer(&mut *file, &record);
            let _ = std::io::Write::write_all(file, b"\n");
        }
    } else if let Some((instance, atkp, high, (claw_at, body_at, body_radius))) = sora_hit
        && let Some(rows) = rt.steps.get(&(atkp, 0))
        && let Some(&(aid, group)) = rt.instance_ids.get(&instance)
        && vitals.hp > 0
    {
        // FUN_1403cf600 on Sora's record (obj+0xc98): a player-type object
        // locks out other attack groups for 30 ticks.
        let cure = matches!(rows[0].kind, 5 | 6);
        let (counted, row) = vitals.record.hit(aid, group, cure, |count| {
            let r = data::battle_tables::step_index(rows, count);
            (r, rows[r].interval)
        });
        let attack = params_of(&rows[row]);
        if let Some(&id) = rt.hit_sounds.get(&atkp)
            && id >= 0
        {
            sound_at.push((id as u32, "sora_hit", player.position));
        }
        // No victim sound for Sora: FUN_140410d60 is reached only from
        // enemy-type classes.
        // The claw's spark on Sora's hit shape, from the Shadow's own
        // effects (FUN_1403d1b40; a sphere here, so height = radius).
        if counted && rows[row].hit_effect != 0 {
            let v = claw_at - body_at;
            let y = v.y.clamp(-body_radius, body_radius);
            let across = Vec3::new(v.x, 0., v.z).normalize_or_zero()
                * body_radius
                * (1. - (y / body_radius).powi(2)).max(0.).sqrt();
            let heading = (sora_at - enemy_at) * Vec3::new(1., 0., 1.);
            effect_queue.push(EffectRequest::EnemyHit {
                object: 0,
                effect: rows[row].hit_effect,
                random: rows[row].hit_effect_random,
                contact: body_at + across + Vec3::Y * y,
                direction: heading.normalize_or(Vec3::Z),
                victim: HitVictim::Sora,
                context: 1,
            });
        }
        let ab = &player.abilities;
        let state = combat::TargetState {
            hp: vitals.hp,
            player_type: true,
            defender: ab.defender as i32,
            damage_control: ab.damage_control,
            damage_control_ratio: 50,
            difficulty: rt.difficulty,
            antiform: player.drive.antiform(),
        };
        if counted {
            *hero_hit_tick = Some(tick);
        }
        let damage = if counted {
            combat::damage_with(&rt.shadow_attacker, &attack, &vitals.target, &state)
        } else {
            0
        };
        // FUN_1403d6670: Second Chance (ability 127) and Once More (128).
        let veto = combat::kill_veto(ab.has(127), ab.has(128), vitals.hp, 0, in_damage_motion);
        vitals.hp =
            combat::apply_damage(vitals.hp, 0, vitals.target.max_hp, damage, veto && counted);

        let d = (sora_at - enemy_at) * Vec3::new(1., 0., 1.);
        let dir = d.normalize_or(Vec3::Z);
        // FUN_1403d2fe0: the reaction class picks the motion and physics
        // (flinch and slide, air flinch and hop, blow).
        let hit = player::Hit {
            reaction: attack.reaction,
            original: attack.reaction,
            direction: [dir.x, dir.z],
            high,
            knockback: attack.knockback,
        };
        let started = if counted {
            player.react(&hit, &rt.enemy.sstm, clips)
        } else {
            None
        };
        if started.is_some() {
            *action_started = tick;
        }
        // Damage Drive (FUN_1403a85f0): damage taken fills the gauge.
        let damage_drive = player.abilities.damage_drive;
        player
            .drive
            .damaged(damage, vitals.target.max_hp, damage_drive);
        // MP Rage (FUN_1403d5e50): damage taken outside MP Charge gives
        // MP by its share of max HP × the ability's value.
        if damage > 0 && !player.mp.charging() && player.abilities.mp_rage > 0. {
            let gain =
                (damage as f32 / vitals.target.max_hp as f32 * player.abilities.mp_rage) as i32;
            if gain > 0 {
                player.mp.add(gain);
            }
        }
        // FUN_140404d60: HP 0 plays DEAD.
        if vitals.hp == 0 && player.die(clips).is_some() {
            *action_started = tick;
        }
        let record = serde_json::json!({"event":"sora_hit","tick":tick,"atkp":atkp,"damage":damage,
            "counted":counted,"step":row,"sora_hp":vitals.hp,"reaction":format!("{started:?}")});
        if let Some(file) = log.as_mut() {
            let _ = serde_json::to_writer(&mut *file, &record);
            let _ = std::io::Write::write_all(file, b"\n");
        }
    }
    if vitals.hp == 0 {
        vitals.ko_ticks += 1;
        if vitals.ko_ticks >= 120 {
            // [test-room] No game-over flow: stand up with full HP.
            vitals.hp = vitals.target.max_hp;
            vitals.ko_ticks = 0;
        }
    }
    // Healed while dead (the camp, a Cure): FUN_1403c3c30 stands him up.
    if player.dead() && vitals.hp > 0 {
        player.revive();
        *action_started = tick;
    }
    // A Magnet's hold follows its volume and ends with it.
    if let Some(h) = rt.enemy.held {
        match magic
            .as_ref()
            .and_then(|m| m.volumes.iter().find(|v| v.key == h.key))
        {
            Some(v) => {
                if let Some(held) = rt.enemy.held.as_mut() {
                    held.centre = v.centre;
                }
            }
            None => rt.enemy.release_held(),
        }
    }
    let before = rt.enemy.current_act();
    // The revenge target: the last player-side attacker, when it is alive.
    rt.enemy.attacker_pos = match rt.last_attacker {
        party_room::Attacker::Sora => Some(player.position),
        party_room::Attacker::Member(i) => party
            .get(i)
            .filter(|m| !m.stored && m.follower.down.is_none())
            .map(|m| m.follower.position),
    };
    if rt.enabled && !cheats.enemy_frozen {
        rt.enemy.tick(
            &mut rt.rng,
            &rt.clips,
            &RoomFloor(world),
            player.position,
            player.position,
        );
    }
    // FUN_1403b9090 → FUN_14040ad70: Sora and the Shadow push each other
    // apart by weight (a dead or gone Shadow has no active shapes,
    // FUN_1403ba970). [I] Resolved once a tick after both moved; the
    // pushed positions skip the wall sweep.
    if rt.enabled
        && !rt.enemy.gone
        && rt.enemy.current_act() != Some(shadow::ActKind::Dead)
        && !player.dead()
    {
        let mut sora = actor_push::sora(sora_obj_shapes, *sora_weight, player, clips);
        let mut other = player::body_push::Body {
            shapes: actor_push::shapes(&rt.obj_shapes, rt.enemy.position, rt.enemy.yaw),
            weight: rt.weight,
            fixed: false,
        };
        let (moved, back) = player::body_push::resolve(&mut sora, &mut other, [0.; 3]);
        if moved != [0.; 3] || back != [0.; 3] {
            rt.enemy.position[0] += moved[0];
            rt.enemy.position[2] += moved[2];
            player.position[0] -= back[0];
            player.position[2] -= back[2];
        }
    }
    // The enemy motion's frame-8 sounds reached this tick, through its own
    // slots (FUN_1403c8280); a new motion fades the last one's first
    // (FUN_1403c8a40 -> FUN_1403c7300).
    let e = &rt.enemy;
    let slots = motion_sounds
        .entry(motion_sound::Owner::RoomEnemy)
        .or_default();
    if rt
        .sound_tick
        .is_some_and(|(serial, _)| serial != e.motion_serial)
    {
        sound_fades.extend(slots.clear());
    }
    let from = match rt.sound_tick {
        Some((serial, t)) if serial == e.motion_serial && t <= e.motion_tick => Some(t),
        _ => None,
    };
    if !e.gone
        && let Some(c) = rt.clips.0.get(&e.motion)
    {
        for &(at, id) in &c.sounds {
            if from.is_none_or(|t| at > t) && at <= e.motion_tick {
                slot_sound(
                    slots,
                    sound_keys,
                    sound_owned,
                    sound_at,
                    (id, "enemy", motion_sound::Owner::RoomEnemy, e.position),
                );
            }
        }
    }
    rt.sound_tick = Some((e.motion_serial, e.motion_tick));
    let after = rt.enemy.current_act();
    if act_at_start != after && after == Some(shadow::ActKind::Dead) {
        effect_queue.push(EffectRequest::EnemyDead);
    }
    if before != after
        && let Some(file) = log.as_mut()
    {
        let record = serde_json::json!({"event":"enemy_act","tick":tick,"act":format!("{after:?}"),
            "motion":rt.enemy.motion,"position":rt.enemy.position});
        let _ = serde_json::to_writer(&mut *file, &record);
        let _ = std::io::Write::write_all(file, b"\n");
    }
}

/// Places the spell-volume placeholders on this tick's volumes.
pub fn present_spells(
    game: Res<Game>,
    mut volumes: Query<(
        &SpellVolume,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let live: Vec<_> = game
        .magic
        .as_ref()
        .map(|m| m.volumes.clone())
        .unwrap_or_default();
    let shown = game.show_collision;
    for (slot, mut transform, mut visibility, material) in &mut volumes {
        match live.get(slot.0).filter(|_| shown) {
            Some(v) => {
                *visibility = Visibility::Visible;
                transform.translation = Vec3::from_array(v.centre);
                // Horizontal radius r, vertical half-extent h.
                transform.scale = Vec3::new(v.radius, v.height, v.radius);
                if let Some(mut m) = materials.get_mut(&material.0) {
                    let c = spell_tint(v.atkp);
                    m.base_color = Color::srgba(c[0], c[1], c[2], c[3]);
                }
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

pub fn present_enemy(
    game: Res<Game>,
    mut roots: Query<(&mut Transform, &mut Visibility), With<EnemyRoot>>,
    parts: Query<(&EnemyPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(rt) = &game.enemy else { return };
    let e = &rt.enemy;
    if let Ok((mut t, mut v)) = roots.single_mut() {
        t.translation = Vec3::from_array(e.position);
        t.rotation = Quat::from_rotation_y(e.yaw);
        t.scale = Vec3::new(1., e.scale_y.max(0.01), 1.);
        // Alpha fades are shown as visible/hidden at half alpha.
        *v = if !rt.enabled || e.gone || e.alpha < 0.5 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    let clip = &rt.clips.0[&e.motion];
    let pose = &clip.frames[(e.motion_tick as usize).min(clip.frames.len() - 1)];
    for (part, handle) in &parts {
        let positions = rt.indices[part.0]
            .iter()
            .map(|&i| pose[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

/// The weapon root, distinct from Sora's root transform.
pub type WeaponOnly = (With<WeaponRoot>, Without<SoraRoot>);
/// The camera never shares a transform with Sora's hierarchy.
pub type CameraOnly = (
    With<Camera3d>,
    Without<SoraRoot>,
    Without<WeaponRoot>,
    Without<SnapshotCamera>,
    Without<MenuCamera>,
);

/// Sora's body parts and the Keyblade's.
pub type SoraOrWeapon = Or<(With<SoraPart>, With<WeaponPart>)>;

/// FUN_1403efa60 for Sora's Keyblade (slot 0, slot 1 the same): hidden when
/// its set has no motion for his slot, out, with element 0 and a fade, on
/// variant 0 or 3. In a limit's or summon's scene and for a Sora another
/// instance moves, it just follows the stance they set. The executable has no
/// put-away here: after a battle he keeps it in hand, lowered.
fn keyblade_tick(game: &mut Game, tick: u64) {
    let p = &game.sora.player;
    if game.party_limit.is_some() || game.replica || summon::sora_camera_pose(game).is_some() {
        game.sora.player.weapon = player::party_motion::WeaponDraw {
            shown: game.sora.player.armed,
            alpha: 1.,
        };
        return;
    }
    let Some(cp) = game
        .poses
        .get(&p.pose_key())
        .and_then(|&c| game.clip_poses.get(c))
    else {
        return;
    };
    let motion = cp.weapon_motions[0].is_some();
    let variant = p.clip(&game.clips).slot & 3;
    let was = p.weapon.shown;
    if game.sora.player.weapon.tick(motion, variant, false)
        && let Some(pax) = game.weapon_pax.clone().filter(|p| p.by_id(0).is_some())
    {
        // [I] At the hand: effects have no weapon object to bind to yet.
        let root = Transform::from_translation(Vec3::from_array(game.sora.player.position))
            .with_rotation(Quat::from_rotation_y(game.sora.player.yaw));
        let at = root.transform_point(game.display_hand.translation);
        game.fx_calls.push(spell_fx::Call {
            pax: Some(pax),
            fx: player::magic::Fx::Start {
                key: 1 << 62 | tick << 8 | 0xf0,
                id: 0,
                bound: None,
                at: Some(at.to_array()),
            },
        });
    }
    if game.sora.player.weapon.shown != was {
        let (shown, motion) = (
            game.sora.player.weapon.shown,
            game.sora.player.motion_id(&game.clips),
        );
        game.event(
            serde_json::json!({"event":"sora_weapon_draw","tick":tick,"shown":shown,
            "motion":motion,"variant":variant}),
        );
    }
}

/// First person hides Sora (the ramp at `actor+0xa10`): his body and the
/// Keyblade he carries fade with it [I: the weapon follows the owner's flag,
/// FUN_1403d9fe0, not a measured capture]. The Keyblade's own fade multiplies
/// it (`+0xa9c`).
pub fn first_person_fade(
    game: Res<Game>,
    rig: Res<CameraRig>,
    mut materials: ResMut<Assets<FogMaterial>>,
    parts: Query<(&MeshMaterial3d<FogMaterial>, Has<WeaponPart>), SoraOrWeapon>,
) {
    let body = rig.fade.value.clamp(0., 1.);
    let keyblade = body * game.sora.player.weapon.alpha;
    for (material, is_keyblade) in &parts {
        let alpha = if is_keyblade { keyblade } else { body };
        let Some(current) = materials.get(&material.0) else {
            continue;
        };
        if (current.base.base_color.alpha() - alpha).abs() < 1e-4 {
            continue;
        }
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.base.base_color = m.base.base_color.with_alpha(alpha);
            m.base.alpha_mode = if alpha < 1. {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            };
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn camera_control(
    motion: Res<AccumulatedMouseMotion>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    controls: Res<input::Controls>,
    mut rig: ResMut<CameraRig>,
    mut camera: Query<(&mut Transform, &mut Projection), CameraOnly>,
    talk: Option<Res<Talk>>,
    settings: Res<settings_room::SettingsRes>,
    game: Res<Game>,
) {
    // Mouse-look (input::mouse_look): the PC version reads the mouse while
    // its window is active with the cursor inside (FUN_140105810), and not
    // in an instance given a controller alone. The room's Camera Speed
    // scales it, 5 as the PC version.
    let inside = windows
        .single()
        .is_ok_and(|w| w.focused && w.cursor_position().is_some());
    if inside && controls.devices.keyboard() {
        rig.mouse_counts += motion.delta;
    }
    rig.mouse_gain = controls.bindings.mouse_gain() * settings.current.camera_factor();
    // The party-animation tour frames Donald and Goofy from the follow
    // camera's side, close enough to see their motions.
    let party_view = (game.party_anim_tour && game.party.len() >= 2).then(|| {
        let a = Vec3::from_array(game.party[0].follower.position);
        let b = Vec3::from_array(game.party[1].follower.position);
        let centre = (a + b) * 0.5 + Vec3::Y * 60.;
        // Member positions are scene coordinates; the follow camera's are
        // the game's.
        let from = from_world(rig.camera.eye) - centre;
        let side = Vec3::new(from.x, 0., from.z).normalize_or(Vec3::Z);
        let eye = centre + side * (260. + a.distance(b) * 0.7) + Vec3::Y * 110.;
        (eye, centre)
    });
    let (eye, look_at, fov) = match talk.as_ref().and_then(|t| t.camera).or(party_view) {
        // The talk camera (FUN_140175e50): 60° in the game's horizontal
        // 4:3 sense, converted like the follow camera's.
        Some((eye, target)) => (
            eye,
            target,
            2. * (240. / (320. / (TALK_FOV / 2.).tan())).atan(),
        ),
        None => (
            from_world(rig.camera.eye),
            from_world(rig.camera.look_at),
            rig.camera.vertical_fov(),
        ),
    };
    // A mission overlay's event camera takes the view while it runs; with
    // its camera collision on (opcode 0x46) the eye is kept out of the map
    // as the follow camera's is (FUN_140164940 from the target). [I] The
    // camera system's own test for event cameras (FUN_1401780d0) is taken
    // to be that one.
    // An extension's cameras, under a mission's.
    let extra_view = (hooks().camera_view)(&game, fov).or(rig.extra_view);

    let (pose, fov) = match game
        .overlay_camera
        .or(game.mickey_camera)
        .or(game.chest_camera)
        .or(extra_view)
    {
        Some(v) => {
            let mut eye = v.eye;
            if v.collision {
                let target = to_world(v.target.to_array());
                let cast = |a: [f32; 3], b: [f32; 3]| rig.collision.cast(a, b);
                if let Some(p) =
                    follow_camera::clip(target, target, to_world(eye.to_array()), &cast)
                {
                    eye = from_world(p);
                }
            }
            let mut pose = Transform::from_translation(eye).looking_at(v.target, Vec3::Y);
            pose.rotate_local_z(v.roll);
            (pose, v.fov)
        }
        None => (
            Transform::from_translation(eye).looking_at(look_at, Vec3::Y),
            fov,
        ),
    };
    if let Ok((mut transform, mut projection)) = camera.single_mut() {
        *transform = pose;
        if let Projection::Perspective(p) = projection.as_mut()
            && p.fov != fov
        {
            p.fov = fov;
        }
    }
}

/// The devices this instance reads in its window's title, when they are
/// not all of them (two windows on one PC).
pub fn show_devices(
    controls: Res<input::Controls>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut base: Local<Option<String>>,
) {
    if !controls.is_changed() {
        return;
    }
    let Ok(mut w) = windows.single_mut() else {
        return;
    };
    let base = base.get_or_insert_with(|| w.title.clone());
    w.title = match controls.devices {
        input::Devices::Both => base.clone(),
        d => format!("[{}] {base}", d.label()),
    };
}

/// The skateboard's fixed step: start a ride on the room's collision, step
/// the Skate 3 skater and put Sora where it is. An area change ends the ride.
pub fn skate_tick(
    mut skate: ResMut<crate::skate::Skate>,
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    audio: Option<Res<Audio>>,
) {
    // Skate 3's riding sounds play through the room's mixer.
    if let Some(change) = skate.take_stream_change()
        && let Some(output) = audio.as_ref().and_then(|a| a.output.as_ref())
        && let Ok(mut mixer) = output.mixer.lock()
    {
        mixer.set_stream(change);
    }
    if area.as_deref().is_some_and(|a| a.transition.is_some()) {
        if skate.riding() {
            skate.stop();
        }
        return;
    }
    if skate.wants_start() {
        let triangles = game.world.skate_triangles();
        let position = Vec3::from_array(game.sora.player.position);
        skate.start(&triangles, position, game.sora.player.yaw);
    }
    if let Some(ride) = skate.step() {
        game.sora.player.position = ride.position.to_array();
        game.sora.player.yaw = ride.yaw;
    }
}

/// Riding uses Skate 3's own gameplay camera in place of the follow camera.
pub fn skate_camera(
    mut skate: ResMut<crate::skate::Skate>,
    mut camera: Query<(&mut Transform, &mut Projection), CameraOnly>,
) {
    let Ok((mut transform, mut projection)) = camera.single_mut() else {
        return;
    };
    if let Projection::Perspective(p) = projection.as_mut() {
        skate.aspect = p.aspect_ratio;
        if let Some((view, fov)) = skate.camera() {
            *transform = view;
            p.fov = fov;
        }
    }
}

#[derive(Component)]
pub struct SkateBoard;

/// The optional skateboard's presentation (the Skate 3 score HUD).
pub struct SkatePlugins;

impl Plugin for SkatePlugins {
    fn build(&self, _app: &mut App) {
        #[cfg(feature = "skate3")]
        _app.add_plugins(crate::skate_hud::SkateHudPlugin);
    }
}

pub type BoardOnly = (With<SkateBoard>, Without<SoraRoot>);

/// Sora's skinning and the rider retarget built on his bind pose.
#[derive(Resource)]
pub struct SoraRig {
    pub skinning: data::model_pose::Skinning,
    pub rig: Option<crate::skate_rig::Rig>,
}

/// The skateboard's models: the equipped Keyblade's, read from the install
/// the first time it is ridden.
#[derive(Resource)]
pub struct BoardModels {
    pub keyblades: crate::keyblade_board::Keyblades,
    /// The room's own weapon model (the hand Keyblade's meshes serve it).
    pub hand: String,
    pub source: Arc<ProbeSource>,
    /// The Keyblades' shared idle motion (W_EX010.mset motion 0: every
    /// Keyblade model on the install uses that motion set), which swings the
    /// keychain.
    pub motion: Option<motion::SelectedMotion>,
    /// Model name -> the board model (None: unreadable).
    pub models: HashMap<String, Option<BoardModel>>,
    /// The model the spawned board shows.
    pub shown: Option<String>,
}

/// A Keyblade as the board: its model and its vertices for each 60 Hz frame
/// of the idle motion (one bind-pose frame without a usable motion).
pub struct BoardModel {
    pub model: model_inspection::InspectionModel,
    pub frames: Vec<Vec<Vec3>>,
    pub loop_start: usize,
    /// Its placement on the board frame and how far that raised it.
    pub placement: Transform,
    pub lift: f32,
}

/// The rider bone the board is drawn on (skate-sim's skeleton order).
pub const BOARD_BONE: usize = 25;

impl BoardModel {
    pub fn frame(&self, tick: u64) -> &[Vec3] {
        let n = self.frames.len() as u64;
        let i = if tick < n {
            tick
        } else {
            let start = (self.loop_start as u64).min(n - 1);
            start + (tick - start) % (n - start)
        };
        &self.frames[i as usize]
    }
}

/// One mesh of the board's Keyblade (its model part ordinal).
#[derive(Component)]
pub struct BoardPart(pub usize);

/// `obj/<name>.mdlx` from whichever index holds it, with its vertices in
/// its root joint's space (as the hand Keyblade's bind pose).
pub fn read_board_model(
    source: &ProbeSource,
    name: &str,
    idle: Option<&motion::SelectedMotion>,
) -> Result<BoardModel, Box<dyn std::error::Error>> {
    let hash = data::name_hash::of_path(&format!("obj/{name}.mdlx"));
    for (index, _) in validation::required_files()
        .into_iter()
        .filter(|(n, _)| n.ends_with(".hed"))
    {
        let checked = source.open_index(&index)?;
        let Some(ordinal) = checked
            .inventory
            .entries
            .iter()
            .position(|e| e.name_hash == hash)
        else {
            continue;
        };
        drop(checked);
        let mut models = model_inspection::read_model_at(source, &index, ordinal, hash)?;
        if models.is_empty() {
            break;
        }
        let model = models.remove(0);
        let pose = model.poses.first().ok_or("model pose absent")?;
        let root = pose.matrix_bits.first().map_or(Mat4::IDENTITY, |m| {
            Mat4::from_cols_array(&m.map(f32::from_bits))
        });
        let inverse = root.inverse();
        let points = pose
            .position_bits
            .iter()
            .map(|p| inverse.transform_point3(Vec3::from_array(p.map(f32::from_bits))))
            .collect();
        // The idle motion's frames, as the hand Keyblade's (its posed
        // vertices are in the grip joint's space).
        let animated = idle.and_then(|idle| {
            let (clip, key_start) = clip_for(idle).ok()?;
            let frames = (0..=clip.end)
                .map(|offset| {
                    let (pose, _) = model
                        .skinning
                        .sample_evaluated(&idle.motion, (key_start + offset) as f32)
                        .ok()?;
                    Some(
                        pose.position_bits
                            .iter()
                            .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                            .collect::<Vec<_>>(),
                    )
                })
                .collect::<Option<Vec<_>>>()?;
            Some((frames, clip.loop_start as usize))
        });
        let (frames, loop_start) = animated.unwrap_or_else(|| {
            eprintln!("Keyblade board {name}: no idle motion, shown still");
            (vec![points], 0)
        });
        let (placement, lift) = crate::keyblade_board::deck_transform(&frames[0]);
        return Ok(BoardModel {
            model,
            frames,
            loop_start,
            placement,
            lift,
        });
    }
    Err(format!("obj/{name}.mdlx is not in the install").into())
}

/// Sora's root while skating, and his GPU pose when skinned there.
type SkateRoot = (
    &'static mut Transform,
    Option<&'static mut visual::skin::SkinPose>,
);

/// Sora rides the Skate 3 rider's pose, and the Kingdom Key follows the
/// deck as the board.
// Bevy systems take each resource as a parameter.
#[allow(clippy::too_many_arguments)]
pub fn skate_present(
    mut commands: Commands,
    skate: Res<crate::skate::Skate>,
    game: Res<Game>,
    sora: Option<Res<SoraRig>>,
    mut roots: Query<SkateRoot, (With<SoraRoot>, Without<SkateBoard>)>,
    mut boards: Query<(Entity, &mut Transform), BoardOnly>,
    parts: Query<(&SoraPart, &Mesh3d)>,
    keyblade: Query<(&Mesh3d, &MeshMaterial3d<FogMaterial>), With<WeaponPart>>,
    mut hand: Query<&mut Visibility, (With<WeaponRoot>, Without<SkateBoard>)>,
    camp: Option<Res<CampRes>>,
    mut board_models: ResMut<BoardModels>,
    board_parts: Query<(&BoardPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut fog_materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(physics_deck) = skate.deck() else {
        for (entity, _) in &boards {
            commands.entity(entity).despawn();
        }
        board_models.shown = None;
        return;
    };
    // The equipped Keyblade is the board; an equipment change mid-ride
    // swaps it.
    let wanted = camp
        .as_deref()
        .and_then(|c| board_models.keyblades.model(c.equipment.weapon))
        .unwrap_or(&board_models.hand)
        .to_owned();
    if board_models.shown.as_deref() != Some(wanted.as_str()) {
        for (entity, _) in &boards {
            commands.entity(entity).despawn();
        }
    }
    // The Keyblade is the board, so it leaves Sora's hand.
    if let Ok(mut visibility) = hand.single_mut() {
        *visibility = Visibility::Hidden;
    }
    // The board is drawn where Skate 3 draws it: on the rider's animated
    // board bone (SKATEBOARD_ROOT, 25), which carries flips and shuvits; at
    // rest it coincides with the physics deck.
    let deck = skate
        .rider()
        .and_then(|(root, bones, rest)| {
            let (now, rest) = (bones.get(BOARD_BONE)?, rest.get(BOARD_BONE)?);
            let turn = now.to_scale_rotation_translation().1
                * rest.to_scale_rotation_translation().1.inverse();
            Some(Transform {
                translation: root.transform_point(now.w_axis.truncate()),
                rotation: (root.rotation * turn).normalize(),
                scale: Vec3::ONE,
            })
        })
        .unwrap_or(physics_deck);
    // How far the board was raised to clear the ground: Sora rises with it.
    let lift = board_models
        .models
        .get(&wanted)
        .and_then(Option::as_ref)
        .map_or(0., |b| b.lift);
    // With the rider retarget Sora takes the rider's root and pose;
    // otherwise he stands sideways on the deck in his current pose.
    let posed = sora.as_deref().and_then(|s| {
        let (root, bones, rest) = skate.rider()?;
        let matrices = s.rig.as_ref()?.pose(bones, rest)?;
        // A body skinned on the GPU takes the matrices themselves.
        if game.sora_skinned {
            return Some((*root, Vec::new(), matrices));
        }
        let rows: Vec<[[f32; 4]; 4]> = matrices.iter().map(Mat4::to_cols_array_2d).collect();
        let positions = s.skinning.positions_with(&rows).ok()?;
        Some((*root, positions, Vec::new()))
    });
    if let Ok((mut root, _)) = roots.single_mut() {
        match &posed {
            Some((rider, ..)) => {
                *root = *rider;
                root.translation += deck.rotation * Vec3::Y * lift;
            }
            None => {
                root.translation =
                    deck.translation + deck.rotation * Vec3::Y * crate::skate::DECK_TOP;
                root.rotation = deck.rotation * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            }
        }
    }
    if let Some((_, _, matrices)) = &posed
        && game.sora_skinned
        && let Ok((_, Some(mut pose))) = roots.single_mut()
        && pose.matrices.len() == matrices.len()
    {
        pose.matrices.copy_from_slice(matrices);
    }
    if let Some((_, positions, _)) = &posed
        && !game.sora_skinned
    {
        for (part, handle) in &parts {
            let part_positions = game.part_indices[part.0]
                .iter()
                .filter_map(|&i| positions.get(i as usize).copied());
            visual::room::set_positions(&mut meshes, &handle.0, part_positions);
        }
    }
    if board_models.shown.as_deref() == Some(wanted.as_str())
        && let Ok((_, mut transform)) = boards.single_mut()
    {
        *transform = deck;
        // The keychain: this tick's idle-motion frame.
        if let Some(Some(b)) = board_models.models.get(&wanted)
            && b.frames.len() > 1
        {
            let frame = b.frame(game.tick);
            for (part, handle) in &board_parts {
                let positions = b.model.parts[part.0]
                    .indices
                    .iter()
                    .filter_map(|&i| frame.get(i as usize).map(|v| v.to_array()));
                visual::room::set_positions(&mut meshes, &handle.0, positions);
            }
        }
        return;
    }
    let board = commands
        .spawn((SkateBoard, deck, Visibility::default()))
        .id();
    if !board_models.models.contains_key(&wanted) {
        let model = read_board_model(&board_models.source, &wanted, board_models.motion.as_ref())
            .inspect_err(|e| eprintln!("Keyblade board {wanted}: {e}"))
            .ok();
        board_models.models.insert(wanted.clone(), model);
    }
    match board_models.models.get(&wanted).and_then(Option::as_ref) {
        // The Keyblade's own model, its keychain swinging with the idle
        // motion (placed by the first frame).
        Some(b) => {
            let blade = commands
                .spawn((b.placement, Visibility::default(), ChildOf(board)))
                .id();
            for (ordinal, entity) in spawn_model(
                &mut commands,
                &b.model,
                b.frame(game.tick),
                blade,
                &mut meshes,
                &mut fog_materials,
                &mut images,
            ) {
                if let Some(entity) = entity {
                    commands.entity(entity).insert(BoardPart(ordinal));
                }
            }
        }
        // The room's own Keyblade: its hand meshes.
        None if !keyblade.is_empty() => {
            let blade = commands
                .spawn((
                    crate::keyblade_board::deck_transform(&game.weapon_display).0,
                    Visibility::default(),
                    ChildOf(board),
                ))
                .id();
            for (mesh, material) in &keyblade {
                commands.spawn((mesh.clone(), material.clone(), ChildOf(blade)));
            }
        }
        None => {
            let [w, h, l] = crate::skate::DECK_SIZE;
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(w, h, l))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgb(0.12, 0.12, 0.13),
                    perceptual_roughness: 0.9,
                    ..default()
                })),
                ChildOf(board),
            ));
        }
    }
    board_models.shown = Some(wanted);
}

/// Sora's skinned target pose, its joints and its (kit, clip, frame).
pub type ShownTarget = Option<(
    (usize, usize, usize, bool),
    ShownShape,
    Option<Vec<data::motion_eval::World>>,
    Vec<data::motion_eval::ChainTop>,
)>;

/// A kept target pose: its vertices, or its bones' matrices for a body
/// skinned on the GPU.
pub enum ShownShape {
    Vertices(Vec<Vec3>),
    Bones(Vec<Mat4>),
}

// Bevy systems take each resource as a parameter.
#[allow(clippy::too_many_arguments)]
pub fn present(
    fixed: Res<Time<Fixed>>,
    virt: Res<Time<Virtual>>,
    mut game: ResMut<Game>,
    mut roots: Query<&mut Transform, (With<SoraRoot>, Without<WeaponRoot>)>,
    mut hands: Query<(&mut Transform, &mut Visibility), WeaponOnly>,
    parts: Query<(&SoraPart, &Mesh3d)>,
    weapon_parts: Query<(&WeaponPart, &Mesh3d)>,
    mut skins: Query<&mut visual::skin::SkinPose, With<SoraRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shown_target: Local<ShownTarget>,
) {
    if (hooks().draws_soras)(&game) {
        return;
    }
    let action = game.sora.player.action;
    let started = game.action_started;
    let previous = game.shown_action;
    if game.shown_action != Some((action, started)) {
        if game.shown_action.is_some() {
            game.blend_from = Some((game.display.clone(), game.display_hand, game.action_started));
            game.blend_from_bones = game.display_bones.clone();
            game.blend_from_joints = std::mem::take(&mut game.display_joints);
            game.blend_from_chains = std::mem::take(&mut game.display_chains);
        }
        game.shown_action = Some((action, started));
    }
    let frame = game.sora.player.motion_frame(&game.clips) as usize;
    let clip = game.poses[&game.sora.player.pose_key()];
    let skin = game.clip_poses[clip].skin.clone();
    // Skinned on the GPU, the pose is its bones' matrices; the vertices are
    // made only for the unattended logs.
    let gpu = game.sora_skinned;
    // `KH2RW_NO_POSE_LOG` leaves them out, for cost comparisons.
    let logging = game.autoplay.is_some() && std::env::var_os("KH2RW_NO_POSE_LOG").is_none();
    let vertices_of = |bones: &[Mat4]| -> Vec<Vec3> {
        let rows: Vec<[[f32; 4]; 4]> = bones.iter().map(Mat4::to_cols_array_2d).collect();
        skin.as_ref()
            .and_then(|s| s.skinning.positions_with(&rows).ok())
            .map(|p| p.into_iter().map(Vec3::from_array).collect())
            .unwrap_or_default()
    };
    // The skinned target is kept while the kit, clip and frame stay (the
    // pose changes once per tick; frames between ticks reuse it).
    let key = (game.clip_poses.as_ptr() as usize, clip, frame, gpu);
    if shown_target.as_ref().is_none_or(|(k, ..)| *k != key) {
        let (shape, joints, chains) = if gpu {
            let (bones, joints, chains) = game.clip_poses[clip].bones_with_chains(frame);
            (ShownShape::Bones(bones), joints, chains)
        } else {
            let (vertices, joints, chains) = game.clip_poses[clip].posed_with_chains(frame);
            (ShownShape::Vertices(vertices), joints, chains)
        };
        *shown_target = Some((key, shape, joints, chains));
    }
    let (_, target, target_joints, target_chains) =
        shown_target.as_ref().expect("target pose kept");
    let (target, mut bones) = match target {
        ShownShape::Vertices(v) => (v.clone(), Vec::new()),
        ShownShape::Bones(b) if logging => (vertices_of(b), b.clone()),
        ShownShape::Bones(b) => (Vec::new(), b.clone()),
    };
    // Unattended runs log how far each switch of action moves the shown
    // pose when it is not blended (the first frame of the new motion
    // against the pose left behind).
    let switched = if game.autoplay.is_some()
        && let Some((from, _)) = previous
        && previous != Some((action, started))
        && game.display.len() == target.len()
    {
        let jump = target
            .iter()
            .zip(&game.display)
            .map(|(a, b)| a.distance(*b))
            .fold(0f32, f32::max);
        Some((format!("{from:?}"), jump, game.display_frame))
    } else {
        None
    };
    let mut display = target;
    let weapons = &game.clip_poses[clip].weapon;
    let mut hand = Transform::from_matrix(weapons[frame.min(weapons.len() - 1)]);
    // Crossfade measured in simulation ticks (plus the fixed-step overstep),
    // applied to the body and the Keyblade alike. The reference starts a
    // blend's clock at 2 and counts one tick before the first shown frame
    // (FUN_1403c8a40, FUN_1403c6740), and takes durations of 2 or less as no
    // blend; the weight is that clock over the duration.
    let mut shown_joints = target_joints.clone().unwrap_or_default();
    let mut shown_chains = target_chains.clone();
    if let Some((from, from_hand, start)) = &game.blend_from {
        // A held clock (an unattended capture) shows the tick itself.
        let overstep = if virt.is_paused() {
            0.
        } else {
            fixed.overstep_fraction()
        };
        let elapsed = (game.tick - start) as f32 + overstep;
        let blend = game.sora.player.blend;
        let weight = if blend > 2. {
            ((elapsed + 3.) / blend).clamp(0., 1.)
        } else {
            1.
        };
        if weight >= 1. {
            game.blend_from = None;
            game.blend_from_joints.clear();
            game.blend_from_chains.clear();
            game.blend_from_bones.clear();
        } else if let (Some(skin), Some(to)) = (&skin, target_joints)
            && game.blend_from_joints.len() == to.len()
            && let Ok(pose) = {
                shown_joints = data::motion_eval::blend_poses_with_chains(
                    &skin.parents,
                    &skin.helpers,
                    &data::motion_eval::ChainBlend {
                        lengths: &skin.lengths,
                        from: &game.blend_from_chains,
                        to: target_chains,
                    },
                    &game.blend_from_joints,
                    to,
                    weight,
                );
                shown_chains.clear();
                if gpu {
                    Ok(None)
                } else {
                    skin.skinning.pose_from_worlds(&shown_joints).map(Some)
                }
            }
        {
            // Joint by joint, as the reference blends (FUN_1401c3a30 with
            // FUN_1401c3970, FUN_1401c6150 for helper joints and
            // FUN_1401c57b0 re-solving the IK chains): the body's joints
            // turn between the two poses instead of the skinned points
            // sliding past each other.
            match pose {
                Some(pose) => {
                    display = pose
                        .position_bits
                        .iter()
                        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                        .collect();
                    if let Some(m) = pose.matrix_bits.get(skin.weapon_joint) {
                        hand =
                            Transform::from_matrix(Mat4::from_cols_array(&m.map(f32::from_bits)));
                    }
                }
                None => {
                    bones = world_matrices(&shown_joints, skin.skinning.bones.len());
                    if let Some(m) = bones.get(skin.weapon_joint) {
                        hand = Transform::from_matrix(*m);
                    }
                    if logging {
                        display = vertices_of(&bones);
                    }
                }
            }
        } else {
            if gpu {
                // Each vertex follows one bone, so its point between the
                // two poses is its bone's matrix between them.
                if game.blend_from_bones.len() == bones.len() {
                    for (b, f) in bones.iter_mut().zip(&game.blend_from_bones) {
                        *b = *f + (*b - *f) * weight;
                    }
                }
                if logging {
                    display = vertices_of(&bones);
                }
            } else {
                for (d, f) in display.iter_mut().zip(from) {
                    *d = f.lerp(*d, weight);
                }
            }
            hand = Transform {
                translation: from_hand.translation.lerp(hand.translation, weight),
                rotation: from_hand.rotation.slerp(hand.rotation, weight),
                scale: from_hand.scale.lerp(hand.scale, weight),
            };
            shown_joints.clear();
            shown_chains.clear();
        }
    }
    // Stitch's limit re-attaches the Keyblades at bone code 0x4000 (Sora's
    // own frame, FUN_1401c9d60 -> FUN_1403b50f0, no hand bone and no flip):
    // the captured weapon pose is drawn in his root's space.
    if summon::sora_camera_pose(&game).is_some() {
        hand = Transform::IDENTITY;
    }
    game.display_joints = shown_joints;
    game.display_chains = shown_chains;
    game.display_hand = hand;
    if let Ok((mut transform, mut visibility)) = hands.single_mut() {
        *transform = hand;
        // FUN_1403efa60's state, kept by `keyblade_tick`.
        *visibility = if game.sora.player.weapon.shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if gpu {
        if let Ok(mut pose) = skins.single_mut()
            && pose.matrices.len() == bones.len()
            && pose.matrices != bones
        {
            pose.matrices.copy_from_slice(&bones);
        }
    } else {
        for (part, handle) in &parts {
            let positions = game.part_indices[part.0]
                .iter()
                .map(|&i| display[i as usize].to_array());
            visual::room::set_positions(&mut meshes, &handle.0, positions);
        }
    }
    if let Some((from, jump, from_frame)) = switched {
        let (tick, blend) = (game.tick, game.sora.player.blend);
        game.event(serde_json::json!({"event":"pose_switch","tick":tick,"from":from,
            "to":format!("{action:?}"),"jump":jump,"blend":blend,"from_frame":from_frame,"frame":frame}));
    }
    // Unattended runs log every sudden change of the shown pose, with the
    // action, its frame and the blend, to find abrupt motion ends.
    if game.autoplay.is_some() && game.display.len() == display.len() {
        let jump = display
            .iter()
            .zip(&game.display)
            .map(|(a, b)| a.distance(*b))
            .fold(0f32, f32::max);
        if jump > POSE_JUMP_LOG {
            let (tick, frame, blend) = (game.tick, frame, game.sora.player.blend);
            game.event(
                serde_json::json!({"event":"pose_jump","tick":tick,"action":format!("{action:?}"),
                "frame":frame,"jump":jump,"blend":blend}),
            );
        }
    }
    game.display = display;
    game.display_bones = bones;
    game.display_frame = frame;
    // The Keyblade's own motion (key chain and blade) at the same frame.
    if let Some(pose) = keyblade_pose(&game, clip, frame) {
        for (part, handle) in &weapon_parts {
            let positions = game.weapon_indices[part.0]
                .iter()
                .map(|&i| pose[i as usize].to_array());
            visual::room::set_positions(&mut meshes, &handle.0, positions);
        }
    }
    if let Ok(mut root) = roots.single_mut() {
        root.translation = Vec3::from_array(game.sora.player.position);
        root.rotation = (hooks().sora_turn)(&game.sora);
        // Stitch's limit draws Sora in camera space (FUN_1403cbfc0 with
        // Stitch's second matrix).
        if let Some((at, turn)) = summon::sora_camera_pose(&game) {
            root.translation = at;
            root.rotation = turn;
        }
    }
}

/// Unattended runs start with simulation time paused until rendering has
/// warmed up, so the first capture is not a blank frame.
pub fn pause_for_autoplay(game: Res<Game>, mut time: ResMut<Time<Virtual>>) {
    if game.autoplay.is_some() {
        time.pause();
    }
}

// Bevy systems take each resource as a parameter.
#[allow(clippy::too_many_arguments)]
pub fn finish(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut overlay: Query<&mut Visibility, With<CollisionOverlay>>,
    mut game: ResMut<Game>,
    mut time: ResMut<Time<Virtual>>,
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
    music: Option<Res<MusicRes>>,
    compose: Option<Res<Compose>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    game_settings: Option<Res<crate::game_settings::GameSettings>>,
) {
    // Unattended runs warm up once the music decodes have finished (they
    // compete with the first pipeline compiles).
    let music_ready = music.is_none_or(|m| {
        m.pending
            .iter()
            .flatten()
            .all(|slot| slot.lock().map_or(true, |r| r.is_some()))
    });
    let settled = compose.is_none_or(|c| c.stable_frames >= AUTOPLAY_WARMUP_FRAMES);
    if music_ready && settled {
        game.rendered_frames += 1;
    }
    if game.autoplay.is_some()
        && time.is_paused()
        && !game.capture_pending
        && game.rendered_frames >= AUTOPLAY_WARMUP_FRAMES
    {
        time.unpause();
    }
    if let Some(dir) = game.autoplay.clone()
        && !game.capture_pending
        && let Some(&at) = game.captures.get(game.captures_taken)
        && game.tick >= at
    {
        game.capture_pending = true;
        // Hold simulation time so the capture shows exactly this tick.
        time.pause();
        let index = game.captures_taken;
        let path = dir.join(format!("test-room-{index:02}.png"));
        let action = format!("{:?}", game.sora.player.action);
        let tick = game.tick;
        commands.spawn(Screenshot::primary_window()).observe(
            move |event: On<ScreenshotCaptured>,
                  mut game: ResMut<Game>,
                  mut time: ResMut<Time<Virtual>>| {
                let image = event
                    .image
                    .clone()
                    .try_into_dynamic()
                    .expect("test room capture");
                let luma = image.to_luma8();
                let (low, high) = luma.pixels().fold((u8::MAX, u8::MIN), |(l, h), p| {
                    (l.min(p.0[0]), h.max(p.0[0]))
                });
                let uniform = high.saturating_sub(low) < 8;
                if uniform {
                    game.autoplay_failed = true;
                }
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .expect("new private capture");
                image
                    .write_to(&mut file, image::ImageFormat::Png)
                    .expect("capture encode");
                file.sync_all().expect("capture flush");
                game.capture_pending = false;
                game.captures_taken += 1;
                time.unpause();
                game.event(
                    serde_json::json!({"event":"capture","index":index,"tick":tick,"action":action,
                    "luma_range":[low,high],"uniform":uniform}),
                );
            },
        );
    }
    if keys.just_pressed(KeyCode::F1) {
        game.show_collision = !game.show_collision;
    }
    // F1 and the debug menu's View tab both switch the overlay.
    if let Ok(mut visibility) = overlay.single_mut() {
        visibility.set_if_neq(if game.show_collision {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    let autoplay_done = game.autoplay.is_some()
        && game.tick >= game.autoplay_end
        && game.captures_taken == game.captures.len();
    if autoplay_done && game.exit_code.is_none() && game.enemy_tour {
        let pass = gallery.actors.len() == enemy_tour::MODELS.len()
            && gallery
                .actors
                .iter()
                .zip(enemy_tour::MODELS)
                .all(|(a, model)| {
                    gallery.catalog.entries[a.entry].model_name == *model
                        && a.error.is_none()
                        && a.motion_choice.is_some()
                });
        game.autoplay_failed |= !pass;
        game.event(serde_json::json!({"event":"enemy_tour_verdict","pass":pass,
            "actors":gallery.actors.iter().map(|a| serde_json::json!({"id":a.id,
                "model":gallery.catalog.entries[a.entry].model_name,
                "object_id":gallery.catalog.entries[a.entry].object_id,
                "motion_choice":a.motion_choice,"frame":a.frame,"error":a.error})).collect::<Vec<_>>(),
            "installed_comparison":"NOT RUN"}));
    }
    // The badge and journal tours (their Sora has the unattended run's extra
    // ability) have no ability verdict.
    if autoplay_done
        && game.exit_code.is_none()
        && !game.badge_tour
        && !game.journal_tour
        && let Some(tour) = &game.ability_tour
    {
        let expected = game
            .ability_source
            .build(&tour.expected_slots, &game.equipment);
        let pass = game.sora.player.abilities == expected;
        game.autoplay_failed |= !pass;
        let verdict = serde_json::json!({"event":"ability_tour_verdict","pass":pass,
            "growth":game.sora.player.abilities.growth,"ground_combo":game.sora.player.abilities.ground_combo,
            "air_combo":game.sora.player.abilities.air_combo,"finishers":game.sora.player.abilities.finishers});
        game.event(verdict);
    }
    if autoplay_done && game.exit_code.is_none() && game.party_camp_tour {
        let pass = game
            .party
            .iter()
            .find(|m| m.kind.character == 2)
            .is_some_and(|m| party_camp_tour::donald_passes(&m.save));
        game.autoplay_failed |= !pass;
        game.event(serde_json::json!({"event":"party_camp_verdict","pass":pass}));
    }
    let window_closed = closed.read().count() > 0;
    // Esc opens the Game Settings overlay (`game_settings`); its Quit Game
    // leaves, as on PC.
    let quit = match &game_settings {
        Some(g) => g.quit,
        None => keys.just_pressed(KeyCode::Escape),
    };
    if quit || window_closed || autoplay_done || game.limit.is_some_and(|n| game.tick >= n) {
        // A chain test's hand-over (`KH2RW_CHAIN`, e.g. the last fight into
        // the ending) ends the tour as a success so the next part starts.
        let handed_over = crate::save_files::chain_test() && crate::host::next_pending();
        let code = if game.autoplay.is_some()
            && (!autoplay_done || game.autoplay_failed)
            && !handed_over
        {
            1
        } else {
            0
        };
        if game.exit_code.is_none() {
            game.exit_code = Some(code);
            let tick = game.tick;
            game.event(serde_json::json!({"event":"exit","tick":tick,"code":code,"window_closed":window_closed}));
            exit.write(if code == 0 {
                AppExit::Success
            } else {
                AppExit::Error(std::num::NonZeroU8::new(code).unwrap())
            });
        }
    }
}

/// The camp (pause) menu: its sources, the open menu and the menu pad.
#[derive(Resource)]
pub struct CampRes {
    pub source: CampSource,
    pub open: Option<Camp>,
    /// The shop's screen, its files and each member's face.
    pub shop: Option<visual::pause_menu::shop::Shop>,
    pub world_menu: Option<world_menu_room::WorldMenuUp>,
    pub shop_art: Option<shop_room::ShopArt>,
    pub shop_faces: Vec<Option<usize>>,
    /// Progress flags a synthesis collection set, for the area's progress.
    pub shop_flags: Vec<i16>,
    /// Cursor memory and the save's config bits / game mode.
    pub memory: pause_menu::Memory,
    /// What FUN_1403030e0 compares: party count, forms held, world; and the
    /// row at the last close (DAT_140beed60).
    pub memory_key: Option<(usize, usize, u8)>,
    pub memory_row: Option<[u8; 4]>,
    pub config_flags: u32,
    pub game_mode: u32,
    pub pad: Pad,
    /// Sheet slots: camp art per glyph variant, then the font.
    pub art: [Option<usize>; 4],
    pub font_sheet: usize,
    pub icon_sheet: usize,
    pub glyph: usize,
    pub keyboard_last: bool,
    /// The room's stock (ROOM_STOCK, then what the camp leaves) and the
    /// stock list's seen marks.
    pub stock: std::collections::BTreeMap<u16, u8>,
    pub seen: Vec<u16>,
    /// The items the room starts with (never NEW!).
    pub starting: Vec<u16>,
    /// Sora's 80 ability slots, seeded from the installed development catalog.
    pub ability_slots: Vec<u16>,
    /// Shortcut command ids (save+0x36f8; empty in a new save [test-room
    /// value]) and the MP-charge bits (save+0x3744).
    pub shortcuts: [u16; 4],
    pub no_charge: u8,
    /// Sora's equipment [test-room values]: the Kingdom Key, one empty
    /// armor and accessory slot, two empty item slots.
    pub equipment: pause_menu::items::Equipment,
    /// The equipment last logged from the open menu.
    pub logged_equipment: Option<pause_menu::items::Equipment>,
    /// The menu chain past the camp: the journal and the curtain between.
    pub journal_source: Option<JournalSource>,
    pub journal: Option<Journal>,
    pub curtain: Option<Curtain>,
    pub journal_sheets: JournalSheets,
    /// The item pictures: the selected source they load from at run time
    /// (`itempic/item-%03d.imd` in kh2_fifth) and their sheets (None:
    /// the install has no such file).
    pub picture_source: Option<std::sync::Arc<ProbeSource>>,
    /// The journal's seen `char` and `albu` rows (save+0x4c38 / 0x4c7c).
    pub seen_chars: Vec<u16>,
    pub seen_albums: Vec<u16>,
    pub seen_limits: Vec<u16>,
    pub seen_quests: Vec<u16>,
    pub seen_minigames: Vec<u16>,
    pub seen_story: Vec<u16>,
    pub seen_synthesis: Vec<u8>,
    pub seen_reports: Vec<u16>,
    /// The save's puzzle fields [test-room values: no piece lies in the
    /// rooms yet].
    pub puzzles: journal::PuzzleSave,
    pub seen_chests: Vec<u16>,
    pub seen_maps: Vec<u16>,
    pub picture_sheets: HashMap<u16, Option<usize>>,
    pub notice_sheets: HashMap<String, usize>,
    /// The menus' language code (`menu/<lang>/` notice and photo files).
    pub lang: String,
    /// The save point's file menu (save.2ld), read the first time it opens
    /// with its sheets; the install it saves beside.
    pub files: Option<crate::save_files::Files>,
    pub steam_root: PathBuf,
    /// Each character's obtained-order ability list and seen bits
    /// (save+0x4278 / +0x41f8 for Sora, +0x4318 / +0x4204 for the party),
    /// by character id (Sora 1).
    pub ability_marks: HashMap<u8, (Vec<u16>, Vec<bool>)>,
    /// The same for the forms and Lion (save+0x4798, +0x424c), by form bit.
    pub form_marks: HashMap<u8, (Vec<u16>, Vec<bool>)>,
    /// The journal's numbers a loaded save holds.
    pub journal_save: game_save::JournalSave,
    /// The forms' and Summons' seen bits (save+0x4274).
    pub status_seen: u16,
    /// The kill counters by object key, and the reaction commands' use counts
    /// by counter.
    pub kills: HashMap<u16, u32>,
    pub command_uses: HashMap<u16, u16>,
}

/// FUN_140368ed0 at the camp's start for one member: its order list and
/// seen bits from the room, the new marks of this camp.
pub fn with_marks(
    c: &CampRes,
    character: u8,
    mut m: pause_menu::abilities::MemberAbilities,
) -> pause_menu::abilities::MemberAbilities {
    let cap = if character == SORA_CHARACTER { 80 } else { 48 };
    let (mut order, mut seen) = c.ability_marks.get(&character).cloned().unwrap_or_default();
    m.new = pause_menu::abilities::new_marks(&mut order, &mut seen, &m.slots, cap);
    m.order = order;
    m.seen = seen;
    m
}

/// Sora's character id (FUN_1403e60c0 maps Roxas 0xe to it too).
pub const SORA_CHARACTER: u8 = 1;

/// Sheet slots of the journal's images.
#[derive(Default)]
pub struct JournalSheets {
    pub book: usize,
    pub curtain: usize,
    pub worlds: Vec<usize>,
    pub tops: HashMap<String, Vec<usize>>,
    /// jmface_<code>.2ld faces by journal world, photos by `albu` row
    /// (loaded when the journal asks).
    pub faces: HashMap<u8, Vec<usize>>,
    pub photos: HashMap<u16, usize>,
    /// Puzzle pictures by `puzz` row.
    pub puzzles: HashMap<u8, usize>,
    /// The Character Files' model target, once a page has asked for it.
    pub model: Option<usize>,
}

impl CampRes {
    /// A menu (camp, curtain or journal) holds the screen and the pad.
    pub fn menu_up(&self) -> bool {
        self.open.is_some()
            || self.shop.is_some()
            || self.world_menu.is_some()
            || self.journal.is_some()
            || self.curtain.is_some()
            || self.files.as_ref().is_some_and(|f| f.ui.is_some())
    }
}

/// Unattended camp check after the combat plan: open, down to Status,
/// the character list, the stat browser (column switch, move), back out,
/// down to Config, change Field Camera and Summon Effects, jump to the
/// bottom with R1, R2 to the Graphics page, back out, close with START.
pub const AUTOPLAY_CAMP: &[(u64, u64)] = &[
    (1810, 0x2),
    (1840, 0x20),
    (1850, 0x20),
    (1860, 0x20),
    (1870, 0x20),
    (1890, 0x4),
    (1940, 0x4),
    (2040, 0x80),
    (2060, 0x20),
    (2090, 0x8),
    (2140, 0x8),
    (2240, 0x20),
    (2250, 0x20),
    (2270, 0x4),
    (2320, 0x80),
    (2340, 0x20),
    (2350, 0x20),
    (2360, 0x20),
    (2380, 0x80),
    (2400, 0x4000),
    // R2: the Graphics settings page.
    (2405, 0x1_0000),
    (2430, 0x8),
    (2480, 0x2),
    // Items: reopen, wrap to Items, Stock, the consumables tab, use an
    // Ether, use another (MP full: the no-effect box), throw it away.
    (2600, 0x2),
    (2640, 0x20),
    (2660, 0x4),
    (2700, 0x20),
    (2730, 0x4),
    (2770, 0x80),
    (2790, 0x1_0000),
    (2830, 0x20),
    (2850, 0x4),
    (2920, 0x4),
    (2960, 0x4),
    (3010, 0x4),
    (3040, 0x4),
    (3080, 0x4),
    (3120, 0x4),
    (3150, 0x8),
    (3180, 0x20),
    (3200, 0x4),
    (3240, 0x40),
    (3260, 0x4),
    (3310, 0x8),
    (3350, 0x8),
    (3430, 0x2),
    // Abilities: reopen, down to Abilities, Sora, the list; unequip Guard
    // with TRIANGLE, re-equip it in the popup, back out, SQUARE to Items
    // and back, close.
    (3490, 0x2),
    (3530, 0x20),
    (3550, 0x4),
    (3610, 0x4),
    (3710, 0x20),
    (3730, 0x10),
    (3750, 0x1000),
    (3780, 0x4),
    (3850, 0x20),
    (3880, 0x4),
    (3950, 0x8),
    (4020, 0x800),
    (4110, 0x800),
    (4200, 0x8),
    (4270, 0x2),
    // Party: reopen, down to Party, the card (nothing to switch), back.
    (4330, 0x2),
    (4370, 0x20),
    (4380, 0x20),
    (4400, 0x4),
    (4470, 0x80),
    (4490, 0x8),
    (4570, 0x2),
    // Customize: reopen, up to Customize, Sora, shortcut 1 → Potion, back
    // out, close.
    (4630, 0x2),
    (4670, 0x10),
    (4690, 0x4),
    (4750, 0x4),
    (4860, 0x4),
    (4930, 0x20),
    (4950, 0x4),
    (5050, 0x8),
    (5150, 0x8),
    (5220, 0x2),
    // Equip: reopen, up to Items, Sora, item slot 1 → Potion, auto-reload
    // on with TRIANGLE, back to Items, close.
    (5290, 0x2),
    (5330, 0x10),
    (5340, 0x10),
    (5360, 0x4),
    (5440, 0x4),
    (5610, 0x20),
    (5620, 0x20),
    (5630, 0x20),
    (5670, 0x4),
    (5760, 0x20),
    (5800, 0x4),
    (5910, 0x1000),
    (5950, 0x8),
    (6050, 0x8),
    (6120, 0x2),
    // Journal: reopen, down to Jiminy's Journal (curtain, Notes of the
    // world), Characters (the free hand walks left and down onto Donald),
    // back, down to Album, the list, a photo, R2, back out, Select World,
    // out (the camp comes back as the curtain lifts), close.
    (6190, 0x2),
    (6230, 0x20),
    (6240, 0x20),
    (6250, 0x20),
    (6260, 0x20),
    (6270, 0x20),
    (6290, 0x4),
    (6360, 0x4),
    (6450, 0x40),
    (6451, 0x40),
    (6452, 0x40),
    (6453, 0x40),
    (6454, 0x40),
    (6455, 0x40),
    (6456, 0x40),
    (6457, 0x40),
    (6458, 0x40),
    (6459, 0x40),
    (6460, 0x40),
    (6461, 0x40),
    (6462, 0x40),
    (6450, 0x20),
    (6451, 0x20),
    (6452, 0x20),
    (6453, 0x20),
    (6454, 0x20),
    (6455, 0x20),
    (6456, 0x20),
    (6457, 0x20),
    (6458, 0x20),
    (6500, 0x4),
    (6540, 0x8),
    (6610, 0x20),
    (6620, 0x20),
    (6650, 0x4),
    (6760, 0x4),
    (6880, 0x1_0000),
    (6980, 0x8),
    (7040, 0x8),
    (7110, 0x8),
    (7180, 0x8),
    (7270, 0x2),
    // Character Files: reopen, Journal (Notes), R1 to Collection, the
    // first option (Character Files), the world menu, the list, a detail page, R2, then
    // back out and close.
    (7450, 0x2),
    (7500, 0x4),
    (7580, 0x4000),
    (7740, 0x4),
    (7820, 0x4),
    (7900, 0x4),
    (7980, 0x1_0000),
    (8120, 0x8),
    (8190, 0x8),
    (8260, 0x8),
    (8400, 0x2),
    (8480, 0x2),
    // Treasures: reopen, Journal (Notes), down to Treasures, the grid, a
    // few cursor moves, START.
    (8550, 0x2),
    (8600, 0x4),
    (8680, 0x20),
    (8700, 0x20),
    (8720, 0x20),
    (8780, 0x4),
    (8960, 0x20),
    (8990, 0x80),
    (9020, 0x80),
    (9050, 0x4000),
    (9200, 0x100),
];
pub fn camp_setup(
    camp: Option<ResMut<CampRes>>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut c) = camp else { return };
    upload_camp_sheets(&mut c, &mut frame, &mut images);
}

/// The camp's and the journal's images as 2D sheets (again after a text
/// language change).
pub fn upload_camp_sheets(c: &mut CampRes, frame: &mut Ui2dFrame, images: &mut Assets<Image>) {
    for n in 0..4 {
        if let Some((t, scale)) = c.source.menu.texture_for(0, n) {
            let (rgba, size) = (t.rgba.clone(), t.size);
            c.art[n] = Some(frame.add_sheet(images, rgba, size, scale));
        }
    }
    c.font_sheet = frame.add_sheet(
        images,
        std::mem::take(&mut c.source.font.rgba),
        c.source.font.size,
        c.source.font.texel_scale as f32,
    );
    c.icon_sheet = frame.add_sheet(
        images,
        std::mem::take(&mut c.source.icons.rgba),
        c.source.icons.size,
        c.source.icons.texel_scale as f32,
    );
    if let Some(j) = c.journal_source.as_mut() {
        let mut add = |t: &mut menu_screen::Texture| {
            frame.add_sheet(images, std::mem::take(&mut t.rgba), t.size, t.texel_scale)
        };
        let s = &mut c.journal_sheets;
        let book = j.book.texture_for(0, 0).map(|(_, k)| k);
        if let (Some(t), Some(k)) = (j.book.replacements[0].as_mut(), book) {
            t.texel_scale = k;
            s.book = add(t);
        }
        let curtain = j.curtain.texture_for(0, 0).map(|(_, k)| k);
        if let (Some(t), Some(k)) = (j.curtain.replacements[0].as_mut(), curtain) {
            t.texel_scale = k;
            s.curtain = add(t);
        }
        s.worlds = j.world_icons.iter_mut().map(&mut add).collect();
        for (code, t) in &mut j.tops {
            s.tops
                .insert(code.clone(), t.iter_mut().map(&mut add).collect());
        }
    }
}

pub fn field_running(
    camp: Option<Res<CampRes>>,
    debug: Res<debug_menu::DebugMenu>,
    game_over: Option<Res<game_over::GameOverRes>>,
    tutorial_pause: Option<Res<tutorial_pause::TutorialPause>>,
    mission_choice: Option<Res<mission_choice::MissionChoice>>,
    game_settings: Option<Res<crate::game_settings::GameSettings>>,
    game: Res<Game>,
) -> bool {
    // Another player in the room keeps playing: it never pauses.
    game.field_step
        && (game.versus
            || camp.is_none_or(|c| !c.menu_up())
                && tutorial_pause.is_none_or(|p| !p.up())
                && mission_choice.is_none_or(|p| !p.up())
                && game_settings.is_none_or(|g| !g.up())
                && (!debug.open || game.outfit_tour.is_some())
                && game_over.is_none_or(|g| g.field_runs()))
}

/// START (logical 0x2 in the field's pad mode) opens the camp
/// (FUN_1401572b0 → FUN_1402e4950(0)); while it runs the field is not
/// stepped, the menu reads pad mode 7 and the frame counter keeps going.
#[allow(clippy::too_many_arguments)]
pub fn camp_tick(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    camp: Option<ResMut<CampRes>>,
    mut game: ResMut<Game>,
    mut audio: ResMut<Audio>,
    mut hud: Option<ResMut<Hud>>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
    mut settings: ResMut<settings_room::SettingsRes>,
    debug: Res<debug_menu::DebugMenu>,
    controls: Res<input::Controls>,
    area: Option<Res<AreaRes>>,
    tutorial: Option<Res<field_tutorial::FieldTutorial>>,
    tutorial_pause: Option<Res<tutorial_pause::TutorialPause>>,
    game_settings: Option<Res<crate::game_settings::GameSettings>>,
) {
    let Some(mut c) = camp else { return };
    let c = &mut *c;
    // FUN_1401572b0: while a system tutorial has pushed its pause definition,
    // Start opens that (`tutorial_pause`) instead of the camp.
    let tutorial_held =
        tutorial.is_some_and(|t| t.open()) || tutorial_pause.is_some_and(|p| p.up());
    let (data, keyboard, glyph) = input::read_devices(&keys, &mouse, 0., &pads, &controls);
    if keyboard {
        c.keyboard_last = true;
    } else if glyph.is_some() {
        c.keyboard_last = false;
    }
    let mut g = if c.keyboard_last {
        0
    } else {
        glyph.map_or(c.glyph, usize::from)
    };
    // Button Icons (CButtonIcon): a chosen type replaces the pad's own
    // (FUN_1403af840 with Auto off).
    if g != 0 && (1..=3).contains(&settings.current.button_icons) {
        g = usize::from(settings.current.button_icons);
    }
    // A window given a controller alone shows a pad's glyphs from the start.
    if g == 0
        && let Some(f) = input::pad_family(&pads, &controls)
    {
        c.keyboard_last = false;
        g = usize::from(f);
    }
    if c.art[g].is_some() {
        c.glyph = g;
    }
    let menu = c.menu_up();
    let mode = if menu {
        controller::MODE_TITLE
    } else {
        controller::MODE_FIELD
    };
    // Level-ups change the Status numbers and teach abilities.
    let gear = game.gear;
    let g = &mut *game;
    if let Some(rt) = g.enemy.as_mut()
        && rt.numbers_dirty
    {
        rt.numbers_dirty = false;
        let v = &g.sora.vitals;
        if let Some(row) = rt.sora_levels.get(v.level as usize - 1) {
            let n = &mut c.source.numbers;
            // The AP row moves with the level (FUN_1403c1d90), the bonus stays.
            let old_ap = rt
                .sora_levels
                .get(n.level.max(1) as usize - 1)
                .map_or(0, |r| i32::from(r.ap));
            n.ap += i32::from(row.ap) - old_ap;
            n.level = v.level;
            n.next_exp = row.exp.saturating_sub(rt.exp_total);
            n.strength = v.attacker.strength - i32::from(gear.strength);
            n.magic = v.attacker.magic - i32::from(gear.magic);
            n.defense = v.target.defense - i32::from(gear.defense);
        }
        for id in rt.learned.drain(..) {
            if !c.ability_slots.iter().any(|&s| s & 0x7fff == id)
                && let Some(slot) = c.ability_slots.iter_mut().find(|s| **s == 0)
            {
                *slot = id;
            }
        }
    }
    let tick = game.tick;
    if game.autoplay.is_some() {
        let logical = if let Some(tour) = &game.ability_tour {
            tour.logical(game.tick)
        } else if game.save_point_tour {
            reaction_command::save_tour_logical(tick)
        } else if game.magic_tour
            || game.sephiroth_tour
            || game.enemy_battle_tour
            || game.outfit_tour.is_some()
            || minigame_room::holds_sora()
            || mickey::tour()
        {
            // The magic, Sephiroth, enemy combat and outfit tours never open the
            // camp (the enemy roster runs past the camp check's ticks), nor does
            // a run a course minigame drives, nor King Mickey's tour (its
            // light runs past them).
            0
        } else if game.versus {
            // A screen's script's keys.
            std::mem::take(&mut game.camp_press)
        } else {
            AUTOPLAY_CAMP
                .iter()
                .filter(|(at, _)| *at == tick)
                .fold(0, |acc, &(_, b)| {
                    // Menu START is 0x100 in mode 7.
                    acc | if menu && b == 0x2 { 0x100 } else { b }
                })
        };
        let logical = if menu && logical == 2 { 0x100 } else { logical };
        c.pad.update(logical, 1.);
    } else {
        c.pad.update_raw(controller::raw(&data), mode, 1.);
    }
    // The Game Settings overlay runs in a loop of its own on PC
    // (FUN_140103440): the camp under it takes no press, and a button held
    // when it closes is no new press.
    let overlay_up = game_settings.is_some_and(|g| g.up());
    if overlay_up {
        c.pad.pressed = 0;
        c.pad.repeat = 0;
        c.pad.released = 0;
    }
    // The debug menu holds the pad while it is open.
    if debug.open {
        return;
    }
    if game.versus && c.open.is_none() && game.camp_request.is_none() && c.pad.pressed & 0x2 != 0 {
        game.start_pressed = true;
    }
    if shop_room::tick(c, &mut game, &mut audio, &mut frame, &mut images) {
        return;
    }
    if world_menu_room::tick(c, &mut game, &mut audio) {
        return;
    }
    if save_menu_tick(
        c,
        &mut game,
        &mut audio,
        &mut frame,
        &mut images,
        area.as_deref(),
    ) {
        return;
    }
    let mut sounds = Vec::new();
    let layout = &c.source.menu.layout;
    // The room's HP/MP; the munny, level and clock as a save holds them.
    let (hp, max_hp, mp, max_mp) = match (&game.enemy, &hud) {
        (Some(_), Some(_)) => (
            game.sora.vitals.hp,
            game.sora.vitals.target.max_hp,
            game.sora.player.mp.cur,
            game.sora.player.mp.max,
        ),
        (None, Some(h)) => (
            h.stats.hp,
            h.stats.max_hp,
            game.sora.player.mp.cur,
            game.sora.player.mp.max,
        ),
        _ => (1, 1, 0, 1),
    };
    // The party list (FUN_1402fc360): Sora, then the members in the row's
    // order, which a swap changes at once while the field keeps its own until
    // the next area (FUN_14036b460) — also one a Drive form holds out of the
    // field [I: the camp's MENU_FRIEND objects stand for them].
    let party_row = game_save::world_party(
        &game.save.party_table,
        area.as_deref().map_or(0, |a| a.current.world),
    );
    let by_row = game_save::party_order(
        &party_row,
        &game
            .party
            .iter()
            .map(|m| m.kind.character)
            .collect::<Vec<_>>(),
    );
    let mut party_models: Vec<usize> = std::iter::once(0)
        .chain(by_row.iter().map(|&i| i + 1))
        .collect();
    let mut party: Vec<CampMember> = by_row
        .iter()
        .map(|&i| &game.party[i])
        .map(|m| CampMember {
            character: m.kind.character,
            hp: m.hp,
            max_hp: m.max_hp,
            mp: m.mp.cur,
            max_mp: m.mp.max,
            save: m.save,
        })
        .collect();
    // The party list holds the row's fourth too (FUN_1402fc360); its model is
    // the member after the two in the field.
    if let Some(r) = &game.reserve {
        party.push(CampMember {
            character: r.character,
            hp: r.hp,
            max_hp: r.max_hp,
            mp: r.mp,
            max_mp: r.max_mp,
            save: r.save,
        });
        party_models.push(3);
    }
    let panels = pause_menu::Panels {
        munny: game.enemy.as_ref().map_or(0, |rt| rt.munny),
        time_frames: game.save.play_frames(tick),
        members: std::iter::once(pause_menu::Member {
            name: c.source.name.clone(),
            level: i32::from(game.sora.vitals.level),
            hp,
            max_hp,
            mp,
            max_mp,
        })
        .chain(party.iter().map(|m| pause_menu::Member {
            name: party_source(c, m.character).map_or_else(Vec::new, |s| s.name.clone()),
            level: 1,
            hp: m.hp,
            max_hp: m.max_hp,
            mp: m.mp,
            max_mp: m.max_mp,
        }))
        .collect(),
        labels: c.source.labels.clone(),
    };
    let panels_again = panels.clone();
    // Status values are built when the camp opens (FUN_140354340).
    let gear = game.gear;
    let form_weapon = game.form_weapon();
    // Equip's form rows: the owned Valor, Master and Final Forms and the
    // Keyblade each holds (FUN_1402fc630).
    let form_slots: Vec<(u8, u16)> = game
        .drive
        .as_ref()
        .map(|d| {
            [
                player::forms::VALOR,
                player::forms::MASTER,
                player::forms::FINAL,
            ]
            .into_iter()
            .filter(|&f| d.forms.owned[f as usize])
            .map(|f| (f, d.forms.record(f).map_or(0, |r| r.keyblade)))
            .collect()
        })
        .unwrap_or_default();
    let side = CampSide {
        party_models,
        gear,
        form_slots,
        ability_forms: status_forms::ability_forms(
            &game,
            c,
            area.as_deref().map_or(0, |a| a.current.world),
        ),
        form_weapon,
        hp,
        max_hp,
        mp,
        max_mp,
        party,
        journal_tour: game.journal_tour,
        status: status_forms::numbers(&game, c, area.as_deref().map_or(0, |a| a.current.world)),
        party_locked: {
            let world = area.as_deref().map_or(0, |a| a.current.world);
            let row = game_save::world_party(&game.save.party_table, world);
            let absent: Vec<u8> = game
                .party
                .iter()
                .filter(|m| m.stored)
                .map(|m| game_save::character_type(m.kind.character))
                .collect();
            (0..4)
                .map(|k| game_save::party_locked(&row, k, &absent))
                .collect()
        },
    };
    // The menu chain (menu mode 10, FUN_14031aac0): the camp; deciding a
    // journal brings the curtain down over the camp's close; the journal
    // runs; then the camp is rebuilt as the curtain lifts.
    if let Some(menu) = c.open.as_mut() {
        // The images loaded so far (FUN_1403018e0's cache).
        menu.pictures.loaded = c
            .picture_sheets
            .iter()
            .filter(|(_, s)| s.is_some())
            .map(|(&id, _)| id)
            .collect();
        let time = game.save.play_frames(tick);
        let t0 = std::time::Instant::now();
        sounds = menu.frame(layout, c.pad.pressed, c.pad.repeat, time);
        if menu_timing() {
            game.event(serde_json::json!({"event":"camp_timing","tick":tick,
                "state":format!("{:?}",menu.state),"sub":menu.substate,
                "pressed":c.pad.pressed,"ms":wall_ms(),"frame_us":t0.elapsed().as_micros() as u64}));
        }
        game.tick += 1;
        // The settings pages apply as they change; while the overlay is up
        // its pages hold the settings and the camp's copy follows them.
        if let Some(s) = &mut menu.data.settings {
            if overlay_up {
                s.clone_from(&settings.current);
            } else {
                settings.current.clone_from(s);
            }
        }
        // Each equipment change in the open menu, with the totals the
        // Equip screen then shows.
        let shown = menu.data.items.equipment.first().cloned();
        if shown != c.logged_equipment {
            if let Some(e) = &shown {
                let totals = menu.data.equip.totals.first().copied().unwrap_or_default();
                let gg = game.gear;
                game.event(serde_json::json!({"event":"menu_equipment","weapon":e.weapon,
                    "forms":e.forms,"armor":e.armor,"accessories":e.accessories,
                    "ap":totals.ap,"strength":totals.strength,"magic":totals.magic,
                    "defense":totals.defense,"resists":totals.resists,
                    "weapon_ability":menu.data.abilities.members.first().map(|m| m.weapon_ability),
                    "tick":tick,"level_base":[c.source.numbers.strength,c.source.numbers.magic,c.source.numbers.defense],
                    "game_gear":[gg.strength,gg.magic,gg.defense]}));
            }
            c.logged_equipment = shown;
        }
        if menu.journal.is_some()
            && c.curtain.is_none()
            && let Some(j) = &c.journal_source
        {
            c.curtain = Some(Curtain::cover(&j.curtain.layout));
        }
        // FUN_140305480 once the curtain holds black.
        if menu.journal.is_some()
            && !menu.closed
            && c.curtain.as_ref().is_some_and(Curtain::covered)
        {
            menu.kill_all();
        }
        if menu.closed {
            settings.save_if_changed();
            // A screen's cursor places are not the player's own menu's.
            if menu.data.duel.is_none() {
                c.memory = menu.memory;
            }
            c.config_flags = menu.data.config_flags;
            game.config_flags = c.config_flags;
            c.stock = menu.data.items.counts.clone();
            c.seen = menu.data.items.seen.clone();
            c.status_seen = menu.data.status_seen;
            // The obtained-order lists and seen bits stay with each
            // character (a Party swap reorders the camp's pages).
            for (i, a) in menu.data.abilities.members.iter().enumerate() {
                let character = match i {
                    0 => SORA_CHARACTER,
                    _ => menu.data.items.equipment.get(i).map_or(0, |e| e.character),
                };
                if character != 0 {
                    c.ability_marks
                        .insert(character, (a.order.clone(), a.seen.clone()));
                }
            }
            for f in &menu.data.abilities.forms {
                c.form_marks
                    .insert(f.bit, (f.own.order.clone(), f.own.seen.clone()));
            }
            c.shortcuts = menu.data.customize.shortcuts;
            if let Some(e) = menu.data.items.equipment.first() {
                c.equipment = e.clone();
            }
            // The Equip menu's form weapons (FUN_1402fc7c0) and the member's
            // Keyblade: a change replaces the weapon objects.
            let previous_weapon = game.equipment.weapon;
            game.equipment = c.equipment.clone();
            if let Some(d) = game.drive.as_mut() {
                let mut changed = c.equipment.weapon != previous_weapon;
                for (&f, &id) in c.equipment.form_ids.iter().zip(&c.equipment.forms) {
                    if let Some(r) = d.forms.record_mut(f)
                        && r.keyblade != id
                    {
                        r.keyblade = id;
                        changed |= d.active && d.form == f;
                    }
                }
                if changed {
                    d.keyblades_changed(c.equipment.weapon);
                }
            }
            c.source.weapon_ability = game
                .ability_source
                .equipment_abilities
                .get(&c.equipment.weapon)
                .copied()
                .unwrap_or(0);
            c.no_charge = menu.data.customize.no_charge;
            if let Some(it) = game.items.as_mut() {
                it.slots = c.equipment.items.clone();
                it.originals = c.equipment.originals.clone();
                it.stock = c.stock.clone();
            }
            if let Some(m) = menu.data.abilities.members.first() {
                c.ability_slots = m.slots.clone();
            }
            // The battle ability record follows the equipped slots;
            // Guard's ability bit gates PTYA 0x0b (FUN_140402750).
            // In a Drive form the form's own slots are linked as well.
            let slots = c.ability_slots.clone();
            drive_room::rebuild_abilities(&mut game, Some(&slots));
            let equipped = serde_json::json!({"event":"equipped_abilities","growth":game.sora.player.abilities.growth,
                "ground_combo":game.sora.player.abilities.ground_combo,"air_combo":game.sora.player.abilities.air_combo,
                "finishers":game.sora.player.abilities.finishers,"combo_boost":game.sora.player.abilities.combo_boost,
                "air_combo_boost":game.sora.player.abilities.air_combo_boost,"reaction_boost":game.sora.player.abilities.reaction_boost});
            game.event(equipped);
            // Owned spell levels (the element items), the shortcut slots
            // and the MP-charge toggles follow the camp.
            game.shortcuts = c.shortcuts;
            if let Some(m) = game.magic.as_mut() {
                for (t, item) in ELEMENT_ITEMS.iter().enumerate() {
                    m.levels[t] = c.stock.get(item).copied().unwrap_or(0);
                }
                m.dont_charge = c.no_charge;
            }
            // The party members' records and HP / MP, by character (a Party
            // swap reorders the camp's pages; the room's party order is
            // not written back).
            let Game {
                party,
                ability_source,
                party_reload,
                party_limits,
                ..
            } = &mut *game;
            for rt in party.iter_mut() {
                let Some(m) = menu
                    .data
                    .items
                    .equipment
                    .iter()
                    .skip(1)
                    .position(|e| e.character == rt.kind.character)
                    .map(|p| p + 1)
                else {
                    continue;
                };
                if let Some(e) = menu.data.items.equipment.get(m) {
                    write_member(
                        &mut rt.save,
                        e,
                        menu.data.abilities.members.get(m),
                        menu.data.customize.styles.get(m).copied(),
                    );
                    // FUN_1402fc760 → FUN_1403c2100: the record's status
                    // totals follow its equipment.
                    rt.gear = ability_source.gear(e, None);
                    rt.abilities = party_room::member_abilities(ability_source, &rt.save);
                    // A new staff or shield: the member's weapon object.
                    if let Some(src) = party_reload.as_ref() {
                        party_room::start_reweapon(src, party_limits, rt);
                    }
                }
                if let Some(p) = menu.data.panels.members.get(m) {
                    rt.hp = p.hp;
                    let delta = p.mp - rt.mp.cur;
                    if delta != 0 {
                        rt.mp.add(delta);
                    }
                }
            }
            // FUN_14036b460: a Party swap goes into the world's table.
            let world = area.as_deref().map_or(0, |a| a.current.world);
            let order: Vec<u8> = menu.data.items.equipment[1..]
                .iter()
                .map(|e| e.character)
                .collect();
            // The reserve's own record, as the camp left it (FUN_14036b210: its
            // new weapon reloads nothing until it joins).
            if let Some(r) = game.reserve.as_mut()
                && let Some(m) = menu
                    .data
                    .items
                    .equipment
                    .iter()
                    .skip(1)
                    .position(|e| e.character == r.character)
                    .map(|p| p + 1)
            {
                if let Some(e) = menu.data.items.equipment.get(m) {
                    write_member(
                        &mut r.save,
                        e,
                        menu.data.abilities.members.get(m),
                        menu.data.customize.styles.get(m).copied(),
                    );
                }
                if let Some(p) = menu.data.panels.members.get(m) {
                    r.hp = p.hp;
                    r.mp = p.mp;
                }
            }
            let mut row = game_save::world_party(&game.save.party_table, world);
            let camp = game_save::camp_row(&row, &order);
            // `DAT_140742da4`: 1 for the player's camp, 0 or 2 for an event's,
            // whose following jump rebuilds the field.
            let field_camp = menu.data.party_notice.is_none();
            let leaver = game_save::write_party_order(&mut row, &camp, field_camp);
            if let Some(to) = game.save.party_table.get_mut(world as usize) {
                *to = row;
            }
            // The reserve came out: it replaces the leaver's field object at once
            // and the leaver takes the reserve (FUN_14036b400). With no field
            // object only the bytes changed.
            if let Some(l) = leaver
                && let Some(i) = game
                    .party
                    .iter()
                    .position(|m| game_save::character_type(m.kind.character) == l.party_type)
                && let Some(new) = game.reserve.take()
            {
                let m = &game.party[i];
                let object = area.as_deref().and_then(|a| {
                    a.current
                        .members
                        .objects
                        .get(l.party_type as usize)
                        .copied()
                });
                game.reserve = Some(party_room::Reserve {
                    character: m.kind.character,
                    object: object.unwrap_or(0),
                    save: m.save,
                    hp: m.hp,
                    max_hp: m.max_hp,
                    mp: m.mp.cur,
                    max_mp: m.mp.max,
                });
                party_room::start_replace(&mut game, i, new);
            }
            // The field's list keeps its order until the next area: gauges and
            // follow angles read it, not the row (FUN_1401b7f70, FUN_1403c2db0).
            let field: Vec<u8> = game.party.iter().map(|m| m.kind.character).collect();
            game.event(
                serde_json::json!({"event":"party_row","tick":tick,"row":row,"field":field}),
            );
            c.memory_row = Some(row);
            if !game.party.is_empty() {
                let records: Vec<_> = game.party.iter().map(|m| serde_json::json!({
                    "character": m.kind.character, "style": m.save.style,
                    "frequency": m.save.frequency.to_vec(), "items": m.save.items.to_vec(),
                    "originals": m.save.originals.to_vec(),
                    "abilities": m.save.abilities.iter().filter(|&&v| v != 0).copied().collect::<Vec<_>>(),
                    "weapon": m.save.weapon, "hp": m.hp, "mp": m.mp.cur,
                    "gear": [m.gear.strength, m.gear.magic, m.gear.defense],
                    "element": m.abilities.element})).collect();
                game.event(serde_json::json!({"event":"camp_party","tick":tick,"members":records}));
            }
            // Items used in the camp change the room's HP / MP.
            if let Some(sora) = menu.data.panels.members.first() {
                if game.enemy.is_some() {
                    game.sora.vitals.hp = sora.hp;
                }
                if let Some(h) = hud.as_mut() {
                    h.stats.hp = sora.hp;
                }
                // Items used in the camp restore MP through the charge
                // rules (FUN_1403c0890).
                let delta = sora.mp - game.sora.player.mp.cur;
                if delta != 0 {
                    game.sora.player.mp.add(delta);
                }
            }
            let kind = menu.journal;
            c.open = None;
            game.event(serde_json::json!({"event":"camp_close","tick":tick}));
            if let (Some(kind), Some(j)) = (kind, &c.journal_source) {
                let data = journal_data(c, j, kind, 2, game.journal_tour);
                let (opened, s) = Journal::open(&j.book.layout, data);
                game.event(serde_json::json!({"event":"journal_open","tick":tick,
                    "kind":kind,"state":opened.state}));
                c.journal = Some(opened);
                sounds.extend(s);
            }
        }
    } else if let Some(open) = c.journal.as_mut() {
        let j = c.journal_source.as_ref().expect("journal source");
        // The left stick drives the Characters page's free hand.
        let stick = if game.autoplay.is_some() {
            [0.; 3]
        } else {
            controller::analog(data.left)
        };
        sounds = open.frame(
            &j.book.layout,
            c.pad.pressed,
            c.pad.repeat,
            c.pad.held,
            stick,
        );
        game.tick += 1;
        if open.closed {
            (c.seen_chars, c.seen_albums) = open.seen();
            c.seen_limits = open.seen_limits();
            (c.seen_quests, c.seen_minigames) = open.seen_lists();
            c.seen_story = open.seen_story();
            c.seen_synthesis = open.seen_synthesis();
            c.seen_reports = open.seen_reports();
            (c.seen_chests, c.seen_maps) = open.seen_treasures();
            take_journal_puzzles(open, &mut c.stock, &mut c.puzzles);
            c.journal = None;
            game.event(serde_json::json!({"event":"journal_close","tick":tick}));
            // FUN_140304ea0: the camp is rebuilt (its open sound) and the
            // curtain lifts (FUN_14031a690).
            let (menu, s) = Camp::open(
                layout,
                camp_data(c, panels, game.items.as_ref(), &settings, &side),
                c.memory,
            );
            c.open = Some(menu);
            sounds.extend(s);
            if let Some(cur) = c.curtain.as_mut() {
                cur.uncover(&j.curtain.layout);
            }
            game.event(serde_json::json!({"event":"camp_open","tick":tick}));
        }
    } else if c.curtain.is_none()
        && !tutorial_held
        // A member being replaced: the camp's order is read from the field.
        && game.party.iter().all(|m| m.replacing.is_none())
        && (c.pad.pressed & 0x2 != 0
            || std::mem::take(&mut game.camp_open_request)
            || (game.party_notice.is_some() && game.tick > NOTICE_AFTER))
        && !game.talking
        && (!game.versus || game.camp_request.is_some())
    {
        let notice = if game.tick > NOTICE_AFTER {
            game.party_notice.take()
        } else {
            None
        };
        // FUN_1403030e0: the party count, the forms held, Pride Lands, the world
        // or the row against the last close zeroes the cursor memory.
        let world = area.as_deref().map_or(0, |a| a.current.world);
        let row = game_save::world_party(&game.save.party_table, world);
        let key = (
            game.party.len(),
            game.drive
                .as_ref()
                .map_or(0, |d| d.forms.owned.iter().filter(|&&o| o).count()),
            world,
        );
        let same_row = c.memory_row.is_none_or(|last| {
            (0..4).all(|k| game_save::party_type(last[k]) == game_save::party_type(row[k]))
        });
        if c.memory_key.is_some_and(|last| last != key) || !same_row {
            c.memory.clear();
        }
        c.memory_key = Some(key);
        let mut data = camp_data(c, panels, game.items.as_ref(), &settings, &side);
        if let Some((old, mode)) = notice {
            let objects = area
                .as_deref()
                .map_or(&[][..], |a| &a.current.members.objects);
            data.party_notice = Some(party_room::notice_texts(
                &game, c, objects, world, old, mode,
            ));
        }
        // A screen's request: its entries (the camp's own by id)
        // and its pages on the Config screen, the cursor on its first entry.
        let (menu, s) = if let Some(req) = game.camp_request.take() {
            data.entries = req
                .entries
                .iter()
                .filter_map(|e| match e {
                    extension::CampItem::Own(id) => {
                        data.entries.iter().find(|x| x.id == *id).cloned()
                    }
                    extension::CampItem::New(e) => Some(e.clone()),
                })
                .collect();
            data.duel = Some(req.pages);
            data.settings = None;
            let memory = pause_menu::Memory {
                entry: data.entries.first().map_or(0, |e| e.id),
                config_page: 0,
                config_row: 0,
                ..c.memory
            };
            if req.on_config {
                (Camp::open_on_config(layout, data, memory, 0), Vec::new())
            } else {
                Camp::open(layout, data, memory)
            }
        } else if data.party_notice.is_some() {
            (Camp::open_party_notice(layout, data, c.memory), Vec::new())
        } else {
            Camp::open(layout, data, c.memory)
        };
        c.open = Some(menu);
        sounds = s;
        game.tick += 1;
        game.event(serde_json::json!({"event":"camp_open","tick":tick}));
    }
    load_wanted_picture(c, &mut frame, &mut images);
    load_wanted_notice(c, &mut frame, &mut images);
    load_wanted_journal(c, &mut frame, &mut images);
    if let (Some(cur), Some(j)) = (c.curtain.as_mut(), c.journal_source.as_ref()) {
        cur.update(&j.curtain.layout);
        if cur.dead {
            c.curtain = None;
        }
    }
    for n in sounds {
        game.event(serde_json::json!({"event":"sound","tick":tick,"id":n,"cause":"camp"}));
        let Audio { output, banks, .. } = &mut *audio;
        if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, n, r.volume, 1.);
            }
        }
    }
    // A new text language: the menus reload in it and the camp comes back
    // on Config with its state.
    if settings.language_pending() && c.open.is_some() {
        match settings.switch_language(c, hud.as_deref_mut(), &mut frame, &mut images) {
            Ok(()) => {
                let mut old = c.open.take().expect("camp open");
                old.commit_config();
                let mut data = camp_data(c, panels_again, game.items.as_ref(), &settings, &side);
                let o = &old.data;
                data.config_flags = o.config_flags;
                data.items.counts.clone_from(&o.items.counts);
                data.items.seen.clone_from(&o.items.seen);
                data.items.equipment.clone_from(&o.items.equipment);
                data.customize.shortcuts = o.customize.shortcuts;
                data.customize.no_charge = o.customize.no_charge;
                data.customize.styles.clone_from(&o.customize.styles);
                data.abilities.members.clone_from(&o.abilities.members);
                data.notice.flags.clone_from(&o.notice.flags);
                for (m, was) in data.panels.members.iter_mut().zip(&o.panels.members) {
                    m.hp = was.hp;
                    m.mp = was.mp;
                }
                let row = old.config_cursor();
                c.open = Some(Camp::open_on_config(
                    &c.source.menu.layout,
                    data,
                    old.memory,
                    row,
                ));
                settings.save_if_changed();
                game.event(serde_json::json!({"event":"language","tick":tick,
                    "language":settings.current.language}));
            }
            Err(e) => {
                eprintln!("Text language not changed: {e}");
                settings.keep_loaded_language();
                if let Some(s) = c.open.as_mut().and_then(|m| m.data.settings.as_mut()) {
                    s.language.clone_from(&settings.current.language);
                }
            }
        }
    }
}

/// What the field (or the world map) lends the camp: the equipment's
/// totals, the owned forms with their Keyblades and abilities, the form
/// weapon, Sora's HP and MP and the party members.
pub struct CampSide {
    pub gear: player::equipment_stats::Totals,
    pub form_slots: Vec<(u8, u16)>,
    pub ability_forms: Vec<pause_menu::abilities::FormAbilities>,
    pub form_weapon: Option<u16>,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub party: Vec<CampMember>,
    /// The journal tour's extras count toward the Journal badge.
    pub journal_tour: bool,
    /// Party slots that cannot be picked (FUN_1403e37c0).
    pub party_locked: Vec<bool>,
    /// Which member's model each card shows: the actor of its row's slot.
    pub party_models: Vec<usize>,
    /// The Status list's forms and Summons.
    pub status: status_forms::Numbers,
}

pub fn party_source(c: &CampRes, character: u8) -> Option<&PartyCampSource> {
    c.source.party.iter().find(|s| s.character == character)
}

/// A party member's camp pages: its equipment (Equip, Items, Customize),
/// abilities with frequencies, level base, totals and Status row (bit
/// `bit`) — FUN_140354340 and FUN_1403c1d90 for a member record.
pub fn member_pages(
    c: &CampRes,
    m: &CampMember,
    bit: u8,
) -> (
    pause_menu::items::Equipment,
    pause_menu::abilities::MemberAbilities,
    player::equipment_stats::Totals,
    pause_menu::equip::Totals,
    pause_menu::StatusEntry,
) {
    let s = &m.save;
    let source = party_source(c, m.character);
    let take = |v: &[u16; 8], n: u8| v[..usize::from(n.min(8))].to_vec();
    let equipment = pause_menu::items::Equipment {
        character: m.character,
        weapon: s.weapon,
        armor: take(&s.armor, s.armor_slots),
        accessories: take(&s.accessories, s.accessory_slots),
        items: take(&s.items, s.item_slots),
        originals: take(&s.originals, s.item_slots),
        ..Default::default()
    };
    let level = source.map(|p| p.level);
    let [ap, strength, magic, defense] = s.bonus.map(u16::from);
    let base = player::equipment_stats::Totals::start(
        level.map_or(0, |l| u16::from(l.strength)) + strength,
        level.map_or(0, |l| u16::from(l.magic)) + magic,
        level.map_or(0, |l| u16::from(l.defense)) + defense,
        level.map_or(0, |l| u16::from(l.ap)) + ap,
    );
    let (totals, weapon_ability) = pause_menu::equip::gear_totals(
        &c.source.items.table,
        &c.source.equip_stats,
        base,
        &equipment,
        None,
    );
    let abilities = with_marks(
        c,
        m.character,
        pause_menu::abilities::MemberAbilities {
            slots: s.abilities.to_vec(),
            ap_max: totals.ap,
            weapon_ability,
            frequency: s.frequency.to_vec(),
            ..Default::default()
        },
    );
    let used = pause_menu::abilities::used(&pause_menu::abilities::entries(
        &c.source.items.table,
        &abilities,
    ));
    // The shared EXP pool is 0 in the room (as Sora's row shows).
    let value = |b: usize| -> String {
        match b {
            0 => "1".into(),
            1 => "0".into(),
            2 => format!("{}", level.map_or(0, |l| l.exp)),
            3 => format!("{}/{}", m.hp, m.max_hp),
            4 => format!("{}/{}", m.mp, m.max_mp),
            5 => format!("{used}/{}", totals.ap),
            10 => format!("{}", totals.strength),
            11 => format!("{}", totals.magic),
            12 => format!("{}", totals.defense),
            13..=16 => format!("{}%", 100 - i32::from(totals.resists[b - 13])),
            _ => String::new(),
        }
    };
    let mut stats = vec![None; 20];
    for (b, label, help, style) in &c.source.stats {
        if PARTY_STATS >> b & 1 != 0 {
            stats[*b] = Some(pause_menu::Stat {
                label: label.clone(),
                help: help.clone(),
                style: *style,
                value: pause_menu::encode_number(&value(*b)),
            });
        }
    }
    let status = pause_menu::StatusEntry {
        bit,
        label: source.map_or_else(Vec::new, |p| p.name.clone()),
        help: source.map_or_else(Vec::new, |p| p.help.clone()),
        stats,
    };
    (equipment, abilities, base, totals, status)
}

/// The camp's changes to a party member's record: equipment, item slots and
/// auto-reload, abilities, frequencies, battle style, HP and MP.
pub fn write_member(
    save: &mut player::party_members::Save,
    e: &pause_menu::items::Equipment,
    a: Option<&pause_menu::abilities::MemberAbilities>,
    style: Option<u8>,
) {
    let put = |dst: &mut [u16; 8], src: &[u16]| {
        for (k, d) in dst.iter_mut().enumerate() {
            *d = src.get(k).copied().unwrap_or(0);
        }
    };
    save.weapon = e.weapon;
    put(&mut save.armor, &e.armor);
    put(&mut save.accessories, &e.accessories);
    put(&mut save.items, &e.items);
    put(&mut save.originals, &e.originals);
    if let Some(a) = a {
        for (d, &s) in save.abilities.iter_mut().zip(&a.slots) {
            *d = s;
        }
        for (d, &f) in save.frequency.iter_mut().zip(&a.frequency) {
            *d = f;
        }
    }
    if let Some(s) = style {
        save.style = s;
    }
}

/// The camp's data when it opens (FUN_140354340 and the pages' sources):
/// the room's camp state, the panels and what the field (or the world map)
/// lends it.
pub fn camp_data(
    c: &CampRes,
    panels: pause_menu::Panels,
    battle_items: Option<&item_room::ItemRt>,
    settings: &settings_room::SettingsRes,
    side: &CampSide,
) -> pause_menu::Data {
    let CampSide {
        party_locked: _,
        party_models: _,
        status: status_numbers,
        gear,
        form_slots,
        ability_forms,
        form_weapon,
        hp,
        max_hp,
        mp,
        max_mp,
        party,
        journal_tour,
    } = side;
    let (gear, hp, max_hp, mp, max_mp) = (*gear, *hp, *max_hp, *mp, *max_mp);
    // The battle's item slots and stock are the live ones.
    let mut equipment = c.equipment.clone();
    equipment.form_ids = form_slots.iter().map(|s| s.0).collect();
    equipment.forms = form_slots.iter().map(|s| s.1).collect();
    let mut counts = c.stock.clone();
    if let Some(it) = battle_items {
        equipment.items = it.slots.clone();
        equipment.originals = it.originals.clone();
        counts = it.stock.clone();
    }
    // The camp's "new" bits (FUN_140369520): what the stock holds now
    // that the save has not marked seen. The room's starting stock
    // never shows NEW! [I: the new-game save's seen bits are not
    // decoded].
    let new_items = pause_menu::items::new_items(&counts, &c.seen, &c.starting);
    // Level and record numbers plus what the equipment adds (stats
    // +0x188..+0x18e, resists +0x1a8..).
    let mut n = c.source.numbers;
    n.strength += i32::from(gear.strength);
    n.magic += i32::from(gear.magic);
    n.defense += i32::from(gear.defense);
    n.ap += i32::from(gear.ap);
    let sora_abilities = with_marks(
        c,
        SORA_CHARACTER,
        pause_menu::abilities::MemberAbilities {
            slots: c.ability_slots.clone(),
            ap_max: n.ap,
            weapon_ability: c.source.weapon_ability,
            ..Default::default()
        },
    );
    let ap_used = pause_menu::abilities::used(&pause_menu::abilities::entries(
        &c.source.items.table,
        &sora_abilities,
    ));
    let value = |bit: usize| -> String {
        match bit {
            0 => format!("{}", n.level),
            1 => format!("{}", status_numbers.exp),
            7 => format!("{}", status_numbers.bonus_levels),
            2 => format!("{}", n.next_exp),
            3 => format!("{hp}/{max_hp}"),
            4 => format!("{mp}/{max_mp}"),
            5 => format!("{ap_used}/{}", n.ap),
            10 => format!("{}", n.strength),
            11 => format!("{}", n.magic),
            12 => format!("{}", n.defense),
            13..=16 => format!("{}%", 100 - i32::from(gear.resist[bit - 12])),
            _ => "0%".into(),
        }
    };
    let mut stats = vec![None; 20];
    for (bit, label, help, style) in &c.source.stats {
        stats[*bit] = Some(pause_menu::Stat {
            label: label.clone(),
            help: help.clone(),
            style: *style,
            value: pause_menu::encode_number(&value(*bit)),
        });
    }
    status_forms::sora_rows(&c.source.status_texts, status_numbers, &mut stats);
    // The party members after Sora (status bits 7.., party order).
    let pages: Vec<_> = party
        .iter()
        .enumerate()
        .map(|(k, m)| member_pages(c, m, 7 + k as u8))
        .collect();
    let mut status = vec![pause_menu::StatusEntry {
        bit: 0,
        label: c.source.name.clone(),
        help: c.source.help.clone(),
        stats,
    }];
    status.extend(status_forms::entries(
        &c.source.status_texts,
        status_numbers,
    ));
    let mut equipments = vec![equipment];
    let mut ability_members = vec![sora_abilities.clone()];
    let sora_totals = pause_menu::equip::Totals {
        ap: n.ap,
        strength: n.strength,
        magic: n.magic,
        defense: n.defense,
        resists: [
            gear.resist[1],
            gear.resist[2],
            gear.resist[3],
            gear.resist[4],
        ],
    };
    let mut totals = vec![sora_totals];
    let mut bases = vec![player::equipment_stats::Totals::start(
        c.source.numbers.strength as u16,
        c.source.numbers.magic as u16,
        c.source.numbers.defense as u16,
        c.source.numbers.ap as u16,
    )];
    let mut form_weapons = vec![form_weapon.unwrap_or(0)];
    let mut styles = vec![0];
    for ((e, a, base, t, s), m) in pages.into_iter().zip(party) {
        equipments.push(e);
        ability_members.push(a);
        bases.push(base);
        totals.push(t);
        form_weapons.push(0);
        status.push(s);
        styles.push(m.save.style);
    }
    pause_menu::Data {
        entries: c.source.entries.clone(),
        panels,
        status,
        banner: c.source.banner.clone(),
        config: c.source.config.clone(),
        config_flags: c.config_flags,
        game_mode: c.game_mode,
        items: pause_menu::items::ItemsData {
            counts,
            equipment: equipments,
            seen: c.seen.clone(),
            new_items,
            ..c.source.items.clone()
        },
        abilities: pause_menu::abilities::AbilitiesData {
            members: ability_members,
            forms: ability_forms.clone(),
            texts: c.source.abilities.clone(),
        },
        party_help: c.source.party_help.clone(),
        party_locked: side.party_locked.clone(),
        party_models: side.party_models.clone(),
        party_notice: None,
        status_new: status_numbers.new & !c.status_seen,
        status_seen: c.status_seen,
        equip: pause_menu::equip::EquipData {
            stats: c.source.equip_stats.clone(),
            totals,
            bases,
            form_weapons,
            texts: c.source.equip_texts.clone(),
        },
        customize: pause_menu::customize::CustomizeData {
            shortcuts: c.shortcuts,
            no_charge: c.no_charge,
            styles,
            texts: c.source.customize.clone(),
        },
        picture_sequence: c.source.picture_sequence.clone(),
        notice: pause_menu::notice::NoticeData {
            flags: c
                .journal_source
                .as_ref()
                .map_or_else(Vec::new, |j| j.flags.clone()),
            headings: c.source.notice_headings.clone(),
            page: c.source.notice_page.clone(),
            callouts: c.source.notice_callouts.clone(),
        },
        settings: Some(settings.current.clone()),
        languages: settings.languages.clone(),
        duel: None,
        // FUN_140305dc0: DAT_140beec27 = FUN_140346b30() as the camp
        // starts.
        journal_new: c
            .journal_source
            .as_ref()
            .is_some_and(|j| journal_data(c, j, 1, 2, *journal_tour).any_new()),
    }
}

/// The journal's data when it opens: its tables and the camp's seen marks;
/// `world` is the game world it opens for (DAT_140717008) and `tour` the
/// journal tour's extras.
/// The puzzle fields after the journal; a solved puzzle's item goes to the
/// stock (FUN_1403c3f00).
pub fn take_journal_puzzles(
    open: &Journal,
    stock: &mut std::collections::BTreeMap<u16, u8>,
    puzzles: &mut journal::PuzzleSave,
) {
    let mut save = open.take_puzzles();
    for item in save.rewards.drain(..) {
        let count = stock.entry(item).or_default();
        *count = count.saturating_add(1);
    }
    *puzzles = save;
}

pub fn journal_data(
    c: &CampRes,
    j: &JournalSource,
    kind: u8,
    world: i32,
    tour: bool,
) -> journal::JournalData {
    // The tour's pieces are its own until its first journal has closed.
    let puzzles = if tour && c.puzzles == journal::PuzzleSave::default() {
        journal_tour::puzzles()
    } else {
        c.puzzles.clone()
    };
    journal::JournalData {
        kind,
        world,
        worlds: j.worlds.clone(),
        stories: j.stories.clone(),
        flags: {
            let mut f = j.flags.clone();
            f.extend(&c.journal_save.story_flags);
            // The tour shows everything (story flag 0x4837).
            if tour {
                f.extend(journal_tour::STORY_FLAGS);
            }
            f
        },
        // FUN_140339500: a `limi` command's limit used (save+0x3d48,
        // FUN_1403e7c30 / FUN_1403e8150); the others from the same save.
        unlocks: journal::Unlocks {
            limits: tour
                || j.limits.iter().any(|l| {
                    c.journal_save
                        .limit_counts
                        .get(&l.id)
                        .is_some_and(|&n| n > 0)
                }),
            pieces: !puzzles.owned.is_empty(),
            reports: j.reports.iter().any(|r| c.stock.contains_key(&r.item)),
            minigames: c.journal_save.minigames.iter().any(|r| r.0 > 1),
            missions: !c.journal_save.menu_flags.is_empty(),
            synthesis: c.journal_save.synthesis.moogle_seen
                || c.journal_save.synthesis.materials > 0,
        },
        puzzles: j.puzzles.clone(),
        pieces: j.pieces.clone(),
        puzzle: puzzles,
        ipic: j.ipic.clone(),
        texts: j.texts.clone(),
        tops: j.tops.iter().map(|(code, _)| code.clone()).collect(),
        world_icons: !j.world_icons.is_empty(),
        chars: j.chars.clone(),
        kills: j
            .char_keys
            .iter()
            .map(|k| c.kills.get(k).copied().unwrap_or(0))
            .collect(),
        file_rows: j
            .char_keys
            .iter()
            .map(|k| {
                j.key_commands.get(k).map_or_else(Vec::new, |rows| {
                    rows.iter()
                        .map(|(name, counter)| {
                            let n = c.command_uses.get(counter).copied().unwrap_or(0);
                            (name.clone(), n)
                        })
                        .collect()
                })
            })
            .collect(),
        diag: j.diag.clone(),
        albums: j.albums.clone(),
        reports: j.reports.clone(),
        seen_reports: c.seen_reports.clone(),
        seen_chests: c.seen_chests.clone(),
        seen_maps: c.seen_maps.clone(),
        treasures: j.treasures.clone(),
        item_names: j.item_names.clone(),
        opened_bits: {
            let mut b = j.opened_bits.clone();
            b.extend(&c.journal_save.opened_bits);
            b
        },
        owned_items: {
            let mut o = j.owned_items.clone();
            o.extend(c.stock.keys());
            o
        },
        seen_chars: c.seen_chars.clone(),
        seen_albums: c.seen_albums.clone(),
        // FUN_140339500 reads each `limi` command's limit in save+0x3d48.
        limit_counts: (0..j.limits.len())
            .map(|i| {
                if tour {
                    journal_tour::LIMIT_COUNTS.get(i).copied().unwrap_or(0)
                } else {
                    c.journal_save
                        .limit_counts
                        .get(&j.limits[i].id)
                        .copied()
                        .unwrap_or(0)
                }
            })
            .collect(),
        limits: j.limits.clone(),
        seen_limits: c.seen_limits.clone(),
        quests: j.quests.clone(),
        minigames: j.minigames.clone(),
        minigame_records: if tour {
            journal_tour::minigame_records()
        } else {
            c.journal_save.minigames.clone()
        },
        menu_flags: c.journal_save.menu_flags.clone(),
        seen_quests: c.seen_quests.clone(),
        seen_minigames: c.seen_minigames.clone(),
        seen_story: c.seen_story.clone(),
        // The tour gives the Moogle and some finds.
        synthesis: if tour {
            journal_tour::SYNTHESIS
        } else {
            c.journal_save.synthesis
        },
        moogle_names: j.moogle_names.clone(),
        seen_synthesis: c.seen_synthesis.clone(),
    }
}

/// The save point's file menu (FUN_1403a8b10 case 0x37 → FUN_1402e78e0):
/// opened when Save is chosen, then fed the camp's pad until it closes.
/// Returns true while it holds the pad.
pub fn save_menu_tick(
    c: &mut CampRes,
    game: &mut Game,
    audio: &mut Audio,
    frame: &mut Ui2dFrame,
    images: &mut Assets<Image>,
    area: Option<&AreaRes>,
) -> bool {
    let tick = game.tick;
    let mut sounds = Vec::new();
    if std::mem::take(&mut game.save_menu_wanted) && !c.menu_up() {
        if c.files.is_none()
            && let Some(source) = c.picture_source.clone()
        {
            // Unattended runs save into generated files kept in memory.
            let backend = if game.autoplay.is_some() {
                Ok(crate::save_files::FileBackend::in_memory(
                    crate::save_files::synthetic_container(),
                ))
            } else {
                crate::save_files::FileBackend::open(&crate::launcher::data_dir(), &c.steam_root)
            };
            let sys = &c.source.sys;
            match backend.and_then(|b| {
                crate::save_files::Files::load(
                    &source,
                    (&sys.index, sys.ordinal, sys.name_hash),
                    b,
                    0,
                )
            }) {
                Ok(mut f) => {
                    for k in 0..f.menu.image_sizes.len() {
                        if let Some(t) = f.menu.replacements[k].take() {
                            f.sheets
                                .push(frame.add_sheet(images, t.rgba, t.size, t.texel_scale));
                        }
                    }
                    c.files = Some(f);
                }
                Err(e) => {
                    game.event(
                        serde_json::json!({"event":"file_menu_unavailable","tick":tick,
                        "error":e.to_string()}),
                    );
                }
            }
        }
        let snapshot = game_save::capture(game, c, area);
        let world_map = game_save::at_world_point(game, area);
        if world_map {
            game_save::world_map_ahead(game, c, area);
        }
        if let Some(f) = c.files.as_mut() {
            f.backend.set_snapshot(snapshot);
            let menu = save::menu::Menu::new(
                save::menu::Kind::SavePoint { world_map },
                &f.backend,
                f.last_slot,
            );
            f.ui = Some(visual::file_menu::FileMenu::new(
                menu,
                f.texts.clone(),
                &f.menu.layout,
                c.source.font.widths.clone(),
            ));
            // The menu asks for its open sound (se000 #11) itself.
            game.event(serde_json::json!({"event":"file_menu_open","tick":tick}));
        }
    }
    let Some(f) = c.files.as_mut() else {
        return false;
    };
    let Some(ui) = f.ui.as_mut() else {
        return false;
    };
    let pressed = crate::save_files::inputs(c.pad.pressed, c.pad.repeat);
    let layout = &f.menu.layout;
    let mut to_world_map = false;
    for e in ui.frame(layout, &mut f.backend, &pressed) {
        match e {
            save::menu::Event::Sound(n) => sounds.push(n as u32),
            save::menu::Event::JumpToWorldMap => {
                to_world_map = true;
                ui.close(layout);
            }
            save::menu::Event::Saved { slot } => {
                f.last_slot = Some(slot);
                game.files_saved += 1;
                if let Some(path) = &game.save.dump {
                    use save::menu::Backend;
                    if let Err(e) = std::fs::write(path, f.backend.capture().bytes()) {
                        eprintln!("Save dump rejected: {e}");
                    }
                }
                game.event(serde_json::json!({"event":"file_saved","tick":tick,"slot":slot}));
            }
            save::menu::Event::Closed => ui.close(layout),
            // FUN_140154dd0(0): the room closes and the launcher starts the
            // title.
            save::menu::Event::ReturnToTitle => {
                if !crate::host::handoff("Title") {
                    crate::load_timer::trace("handoff room Title");
                    println!("kh2fm-handoff Title");
                }
                game.limit = Some(tick);
                ui.close(layout);
            }
            other => {
                game.event(serde_json::json!({"event":"file_menu","tick":tick,
                    "what":format!("{other:?}")}));
                ui.close(layout);
            }
        }
    }
    if ui.is_finished() {
        f.ui = None;
        game.event(serde_json::json!({"event":"file_menu_closed","tick":tick}));
    }
    if to_world_map {
        game_save::jump_to_world_map(game, c, area);
    }
    game.tick += 1;
    for n in sounds {
        game.event(serde_json::json!({"event":"sound","tick":tick,"id":n,"cause":"file menu"}));
        let Audio { output, banks, .. } = audio;
        if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, n, r.volume, 1.);
            }
        }
    }
    true
}

/// FUN_1403018e0's load (here at once): the item picture the camp asks for,
/// from the install (`itempic/item-%03d.imd`).
pub fn load_wanted_picture(c: &mut CampRes, frame: &mut Ui2dFrame, images: &mut Assets<Image>) {
    let Some(menu) = c.open.as_mut() else { return };
    let Some(id) = menu.pictures.wanted.take() else {
        return;
    };
    let Some(source) = &c.picture_source else {
        return;
    };
    if c.picture_sheets.contains_key(&id) {
        return;
    }
    let path = format!("itempic/item-{id:03}.imd");
    let sheet = match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
        Ok(Some(t)) => Some(frame.add_sheet(images, t.rgba, t.size, t.texel_scale)),
        Ok(None) => None,
        Err(e) => {
            eprintln!("Item picture {path} rejected: {e}");
            None
        }
    };
    c.picture_sheets.insert(id, sheet);
    if sheet.is_some() {
        menu.pictures.loaded.insert(id);
    }
}

/// The journal's face and photo files, loaded when a page asks
/// (FUN_14032db20 / FUN_14032a670): `menu/jmface_<code>.2ld` and
/// `menu/us/jm_photo/<code><nn>.bin`.
pub fn load_wanted_journal(c: &mut CampRes, frame: &mut Ui2dFrame, images: &mut Assets<Image>) {
    let (Some(open), Some(j), Some(source)) = (
        c.journal.as_mut(),
        c.journal_source.as_ref(),
        c.picture_source.as_ref(),
    ) else {
        return;
    };
    let code_of = |world: u8| {
        match world {
            0x10 => return Some("ex".to_owned()),
            0x11 => return Some("heart".to_owned()),
            0x12 => return Some("no".to_owned()),
            _ => {}
        }
        j.worlds
            .iter()
            .find(|w| w.world as u8 == world)
            .map(|w| w.code.clone())
    };
    if let Some(key) = open.cache.wanted_face.take() {
        if let std::collections::hash_map::Entry::Vacant(slot) = c.journal_sheets.faces.entry(key) {
            let faces = code_of(key).and_then(|code| {
                let path = format!("menu/jmface_{code}.2ld");
                match menu_screen::load_images_named(source, PICTURE_INDEX, &path) {
                    Ok(f) => f,
                    Err(e) => {
                        eprintln!("Journal faces {path} rejected: {e}");
                        None
                    }
                }
            });
            slot.insert(
                faces
                    .into_iter()
                    .flatten()
                    .map(|t| frame.add_sheet(images, t.rgba, t.size, t.texel_scale))
                    .collect(),
            );
        }
        open.cache.faces.insert(key);
    }
    if let Some(row) = open.cache.wanted_puzzle.take()
        && let Some(p) = j.puzzles.get(row as usize)
    {
        if let std::collections::hash_map::Entry::Vacant(sheet) =
            c.journal_sheets.puzzles.entry(row)
        {
            let path = format!("menu/jm_puzzle/{}.bin", p.file);
            match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
                Ok(Some(t)) => {
                    sheet.insert(frame.add_sheet(images, t.rgba, t.size, t.texel_scale));
                }
                Ok(None) => eprintln!("Journal puzzle {path} missing"),
                Err(e) => eprintln!("Journal puzzle {path} rejected: {e}"),
            }
        }
        if c.journal_sheets.puzzles.contains_key(&row) {
            open.cache.puzzles.insert(row);
        }
    }
    if let Some(id) = open.cache.pictures.wanted.take() {
        if let std::collections::hash_map::Entry::Vacant(slot) = c.picture_sheets.entry(id) {
            let path = format!("itempic/item-{id:03}.imd");
            slot.insert(match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
                Ok(Some(t)) => Some(frame.add_sheet(images, t.rgba, t.size, t.texel_scale)),
                Ok(None) => None,
                Err(e) => {
                    eprintln!("Item picture {path} rejected: {e}");
                    None
                }
            });
        }
        if c.picture_sheets.get(&id).is_some_and(Option::is_some) {
            open.cache.pictures.loaded.insert(id);
        }
    }
    if let Some(row) = open.cache.wanted_photo
        && c.journal_sheets.photos.contains_key(&row)
    {
        open.cache.wanted_photo = None;
        open.cache.photos.insert(row);
    }
    if let Some(row) = open.cache.wanted_photo.take()
        && !c.journal_sheets.photos.contains_key(&row)
        && let Some(a) = j.albums.get(row as usize)
        && let Some(code) = code_of(a.world as u8)
    {
        let mut path = format!("menu/{}/jm_photo/{code}{}.bin", c.lang, a.suffix);
        if c.lang != "us"
            && !matches!(
                menu_screen::load_imgd(source, PICTURE_INDEX, &path),
                Ok(Some(_))
            )
        {
            path = format!("menu/us/jm_photo/{code}{}.bin", a.suffix);
        }
        match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
            Ok(Some(t)) => {
                let slot = frame.add_sheet(images, t.rgba, t.size, t.texel_scale);
                c.journal_sheets.photos.insert(row, slot);
                open.cache.photos.insert(row);
            }
            other => {
                if let Err(e) = other {
                    eprintln!("Journal photo {path} rejected: {e}");
                }
            }
        }
    }
}

/// The notice file the camp asks for (FUN_140367150): `menu/us/<name>.bar`.
pub fn load_wanted_notice(c: &mut CampRes, frame: &mut Ui2dFrame, images: &mut Assets<Image>) {
    let Some(menu) = c.open.as_mut() else { return };
    let Some(file) = menu.notice_files.wanted.take() else {
        return;
    };
    let Some(source) = &c.picture_source else {
        return;
    };
    let mut path = format!("menu/{}/{file}", c.lang);
    if c.lang != "us"
        && !matches!(
            menu_screen::load_imgd(source, PICTURE_INDEX, &path),
            Ok(Some(_))
        )
    {
        path = format!("menu/us/{file}");
    }
    match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
        Ok(Some(t)) => {
            let slot = frame.add_sheet(images, t.rgba, t.size, t.texel_scale);
            c.notice_sheets.insert(file.clone(), slot);
            menu.notice_files.loaded.insert(file);
        }
        other => {
            if let Err(e) = other {
                eprintln!("Notice {path} rejected: {e}");
            }
            menu.notice_files.missing.insert(file);
        }
    }
}

/// The camp over the frozen field (the field HUD is hidden meanwhile
/// [inferred]), the curtain (0x7554) over it, the journal (0x7557 up) over
/// that.
/// `KH2RW_MENU_TIMING` set: every camp tick logs a `camp_timing` record
/// (state, substate, buttons, wall-clock ms and the menu's own cost), for
/// timing screen changes. Off by default: logs stay free of wall time.
pub fn menu_timing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("KH2RW_MENU_TIMING").is_some())
}

/// Milliseconds since the first call.
pub fn wall_ms() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.
}

pub fn camp_present(
    camp: Option<ResMut<CampRes>>,
    model: Option<Res<MenuModel>>,
    mut frame: ResMut<Ui2dFrame>,
) {
    let Some(mut c) = camp else { return };
    let c = &mut *c;
    let font = field_command_menu::Font {
        widths: &c.source.font.widths,
        // The keyboard or mouse was last used: key caps (pad 0).
        pad: c.glyph as u8,
    };
    if let Some(f) = &c.files
        && let Some(ui) = &f.ui
    {
        let d = ui.draw(&f.menu, &font);
        for (image, quads) in d.art {
            if let Some(&sheet) = f.sheets.get(image) {
                frame.draws.push((sheet, quads));
            }
        }
        for (sheet, quads) in d.sheets {
            let slot = match sheet {
                visual::sprite_player::Sheet::Art(image) => f.sheets.get(image).copied(),
                visual::sprite_player::Sheet::Font => Some(c.font_sheet),
                visual::sprite_player::Sheet::Icon => Some(c.icon_sheet),
            };
            if let Some(slot) = slot {
                frame.draws.push((slot, quads));
            }
        }
    }
    shop_room::present(c, &mut frame, &font);
    world_menu_room::present(c, &mut frame, &font);
    if let Some(menu) = c.open.as_mut() {
        let art = c.art[c.glyph].or(c.art[0]).expect("camp art");
        for (sheet, mut quads) in menu.draw(&c.source.menu.layout, &font) {
            let slot = match sheet {
                pause_menu::Sheet::Art => art,
                pause_menu::Sheet::Font => c.font_sheet,
                pause_menu::Sheet::Icon => c.icon_sheet,
                // Sora's target, or the member's (MENU_FRIEND_n).
                pause_menu::Sheet::Model(i) => {
                    let sheet = model.as_ref().and_then(|m| match i {
                        0 => Some(m.sheet),
                        _ => m.friends.get(i - 1)?.as_ref().map(|f| f.sheet),
                    });
                    let Some(sheet) = sheet else {
                        continue;
                    };
                    for q in &mut quads {
                        q.uv = [0, 0, MENU_TARGET[0] as i32, MENU_TARGET[1] as i32];
                    }
                    sheet
                }
                pause_menu::Sheet::Picture(id) => {
                    let Some(&Some(s)) = c.picture_sheets.get(&id) else {
                        continue;
                    };
                    s
                }
                pause_menu::Sheet::Notice(name) => {
                    let Some(&s) = c.notice_sheets.get(&name) else {
                        continue;
                    };
                    s
                }
            };
            frame.draws.push((slot, quads));
        }
    }
    let Some(j) = &c.journal_source else { return };
    let s = &c.journal_sheets;
    if let Some(cur) = &c.curtain {
        frame.draws.push((s.curtain, cur.quads(&j.curtain.layout)));
    }
    if let Some(open) = &c.journal {
        let top = open.top.as_ref().and_then(|code| s.tops.get(code));
        for (sheet, quads) in open.draw(&j.book.layout, &font) {
            let slot = match sheet {
                journal::Sheet::Art => Some(s.book),
                journal::Sheet::Font => Some(c.font_sheet),
                journal::Sheet::Icon => Some(c.icon_sheet),
                journal::Sheet::World(i) => s.worlds.get(i).copied(),
                journal::Sheet::Top(i) => top.and_then(|t| t.get(i).copied()),
                journal::Sheet::Face(k, i) => {
                    s.faces.get(&k).and_then(|v| v.get(i as usize).copied())
                }
                journal::Sheet::Photo(r) => s.photos.get(&r).copied(),
                journal::Sheet::Puzzle(r) => s.puzzles.get(&r).copied(),
                journal::Sheet::Picture(i) => c.picture_sheets.get(&i).copied().flatten(),
                journal::Sheet::Model => s.model,
            };
            if let Some(slot) = slot {
                frame.draws.push((slot, quads));
            }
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
/// Battle when an enemy is within this horizontal distance; switch after
/// the target differs 45 frames (to battle) or 120 (to field), at once
/// in the first 30 frames after a reset.
pub const BATTLE_DISTANCE: f32 = 1200.;

/// FUN_1403ab6f0's target for the battle state DAT_142a11404: the room's
/// Shadow, or any battle actor (FUN_1403db9d0's enemy list) that is a
/// boss or a team-2 enemy within [`BATTLE_DISTANCE`]. The music and the
/// Drive gauge read the same state.
pub fn battle_target(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> bool {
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
            })
        })
}

pub fn music_tick(
    music: Option<ResMut<MusicRes>>,
    mut game: ResMut<Game>,
    audio: Res<Audio>,
    gallery: Res<enemy_gallery::EnemyGallery>,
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
    if game.music_held {
        return;
    }
    // Room entry: the field track at full level, no fade.
    if !m.started
        && let Some(field) = &m.clips[0]
    {
        if let Ok(mut mixer) = output.mixer.lock() {
            mixer.play(
                field.clip.clone(),
                MUSIC_KEYS[0],
                BGM_LEVEL * field.volume,
                1.,
            );
        }
        m.started = true;
        game.event(serde_json::json!({"event":"bgm_start","slot":0,"tick":tick}));
    }
    // One track for field and battle: nothing switches. A forced battle
    // style (a mission's record flag bit 0, DAT_142a11404 = 2) also keeps
    // FUN_1403ab6f0 from changing the state.
    if m.one_track || game.battle_style == 2 {
        return;
    }
    // FUN_1403ab6f0: the target state and its hysteresis.
    let target = battle_target(&game, &gallery);
    m.since_reset = m.since_reset.saturating_add(1);
    if target != m.battle {
        m.counter += 1;
        let need = if target { 45 } else { 120 };
        if m.since_reset <= 30 || m.counter >= need {
            m.battle = target;
            m.counter = 0;
            let (Some(field), Some(battle)) = (&m.clips[0], &m.clips[1]) else {
                return;
            };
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
        return Ok(crate::host::run(
            crate::host::Request::new("room", args.clone()),
            crate::host::Boot {
                visible: true,
                unattended: crate::host::unattended(&args),
                prepare: crate::host::prepare,
            },
        ));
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

/// Decodes the room a program name and its arguments start (`room`,
/// `talk`, `play`, `tt`, `eh`; no arguments: their launch files).
pub fn prepare(
    program: &str,
    args: Vec<PathBuf>,
) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    let args = match program {
        "talk" if args.is_empty() => vec!["talk".into()],
        "play" if args.is_empty() => crate::launcher::play_args()?,
        "tt" | "eh" if args.is_empty() => crate::launcher::field_args(program)?,
        _ => args,
    };
    prepare_with(args, None).map(|(part, _)| part)
}

/// The room's decode; the arguments it returns are those an extension's
/// `build_app` sees (after its own options are taken).
fn prepare_with(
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
    let started = Instant::now();
    if args.len() < 3 {
        return Err("usage: room <Steam-root> <manifest> <test-room-config> [--log new.jsonl] [--frames N] [--autoplay <new-capture-dir> | --ability-tour <new-capture-dir> | --gear-tour <new-capture-dir> | --enemy-tour <new-capture-dir>] [--enemy-audit <new-private-report.json>] [--gamepad] [--show-collision] [--basic-fk] [--uncapped | --frame-cap N] [--perf-overlay]".into());
    }
    let mut log_path = None;
    let mut limit = None;
    let mut autoplay = None;
    let mut show_collision = false;
    let mut perf_overlay = false;
    let mut basic_fk = false;
    let mut input_assign = input::Assign::Auto;
    let mut ability_tour = false;
    let mut gear_tour = false;
    let mut gear_tour_quick = false;
    let mut enemy_tour = false;
    let mut enemy_battle_tour = false;
    let mut boss_fight = false;
    let mut sephiroth = false;
    let mut sephiroth_result: Option<PathBuf> = None;
    let mut sephiroth_tour = false;
    let mut magic_tour = false;
    let mut soak = false;
    let mut soak_ticks = soak_tour::DEFAULT_TICKS;
    let mut soak_rooms: Vec<(u8, u8)> = Vec::new();
    let mut soak_rooms_every = soak_tour::DEFAULT_ROOMS_EVERY;
    let mut room_survey = false;
    let mut survey_rooms: Vec<(u8, u8)> = Vec::new();
    let mut survey_ms = soak_tour::DEFAULT_SURVEY_MS;
    let mut survey_settle = soak_tour::DEFAULT_SURVEY_SETTLE;
    let mut party_hit_tour = false;
    let mut party_anim_tour = false;
    let mut magic_form = 0u8;
    let mut growth_tour = false;
    let mut prize_tour = false;
    let mut chest_tour = false;
    let mut crowd_tour = false;
    let mut piece_tour = false;
    let mut npc_tour = false;
    let mut save_point_tour = false;
    let mut badge_tour = false;
    let mut journal_tour = false;
    let mut deck_tour = false;
    let mut summon_tour = false;
    let mut limit_tour = false;
    let mut limit_form_tour = false;
    let mut outfit_tour = None;
    let mut place_tour = false;
    let mut party_items_tour = false;
    let mut party_camp_tour = false;
    let mut game_over_tour = false;
    let mut enemy_audit = None;
    // `--load-image <file>`: start from a save image (the title's Load, tests);
    // `--save-dump <file>`: each written save also goes to a file (tests).
    let mut load_image: Option<save::data::SaveData> = None;
    let mut party_notice = None;
    let mut event_skipped = false;
    let mut story_resume = None;
    let mut save_dump: Option<PathBuf> = None;
    // Capture ticks replacing the unattended run's own list (research).
    let mut capture_at: Option<Vec<u64>> = None;
    // `--party-styles D:G` (or D,G): the members' battle styles [tour setup].
    let mut party_styles: Vec<u8> = Vec::new();
    // `--perf <new-dir>`: the per-frame record (perf-diag builds).
    #[cfg(feature = "perf-diag")]
    let mut perf_dir: Option<PathBuf> = None;
    // `--uncapped` / `--frame-cap N`: no V-Sync and no limit, or a cap of N
    // frames per second, whatever the settings say (frame-rate checks).
    let mut frame_rate: Option<Option<u16>> = None;
    if let Some(e) = extension.as_mut() {
        let kept = e.take_options(&args[3..])?;
        args.truncate(3);
        args.extend(kept);
    }
    let schedule = extension.as_ref().and_then(|e| e.schedule());
    let mut options = args[3..].iter();
    while let Some(option) = options.next() {
        match option.to_str() {
            #[cfg(feature = "perf-diag")]
            Some("--perf") if perf_dir.is_none() => {
                perf_dir = Some(options.next().cloned().ok_or("perf directory absent")?);
            }
            Some("--uncapped") => frame_rate = Some(None),
            Some("--frame-cap") => {
                let cap = options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("frame cap absent")?
                    .parse::<u16>()?;
                frame_rate = Some(Some(cap.max(1)));
            }
            // Pads are always read now; the flag is accepted for old launch files.
            Some("--gamepad") => {}
            Some("--show-collision") => show_collision = true,
            Some("--perf-overlay") => perf_overlay = true,
            Some("--basic-fk") => basic_fk = true,
            Some("--input") => {
                let v = options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("input devices absent")?;
                input_assign =
                    input::Assign::parse(v).ok_or("--input takes auto, kbm, pad, pad:N or both")?;
            }
            Some("--load-image") => {
                let path = options.next().ok_or("save image absent")?;
                load_image = Some(game_save::read_image(path)?);
            }
            Some("--party-notice") => {
                let v = options.next().ok_or("party notice absent")?;
                party_notice = party_room::parse_notice(&v.to_string_lossy());
            }
            Some("--event-skipped") => event_skipped = true,
            Some("--story-resume") => {
                let v = options.next().ok_or("story resume place absent")?;
                story_resume = story_events::parse_resume(&v.to_string_lossy());
            }
            Some("--save-dump") => {
                save_dump = Some(options.next().cloned().ok_or("save dump file absent")?);
            }
            Some("--enemy-audit") if enemy_audit.is_none() => {
                enemy_audit = Some(options.next().cloned().ok_or("enemy audit output absent")?);
            }
            Some("--log") if log_path.is_none() => log_path = options.next().cloned(),
            Some("--party-styles") => {
                party_styles = options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("party styles absent")?
                    .split([',', ':'])
                    .map(|s| s.trim().parse::<u8>().map(|v| v.min(5)))
                    .collect::<Result<_, _>>()?;
            }
            Some("--frames") if limit.is_none() => {
                limit = Some(
                    options
                        .next()
                        .and_then(|v| v.to_str())
                        .ok_or("frame limit absent")?
                        .parse::<u64>()?,
                )
            }
            Some("--autoplay") if autoplay.is_none() => autoplay = options.next().cloned(),
            Some("--outfit-tour") => outfit_tour = Some(0),
            Some("--place-tour") => {
                outfit_tour = Some(0);
                place_tour = true;
            }
            Some("--capture-at") if capture_at.is_none() => {
                capture_at = Some(
                    options
                        .next()
                        .and_then(|v| v.to_str())
                        .ok_or("capture ticks absent")?
                        .split(',')
                        .map(str::parse)
                        .collect::<Result<_, _>>()?,
                )
            }
            Some("--enemy-tour") if autoplay.is_none() => {
                enemy_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("enemy tour capture directory absent")?,
                );
            }
            Some("--boss-fight") => {
                boss_fight = true;
                enemy_battle::set_boss_fight();
            }
            Some("--sephiroth") => sephiroth = true,
            Some("--sephiroth-result") => {
                sephiroth_result = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("sephiroth result file absent")?,
                )
            }
            Some("--sephiroth-tour") if autoplay.is_none() => {
                sephiroth = true;
                sephiroth_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("Sephiroth tour capture directory absent")?,
                );
            }
            Some("--enemy-combat-tour") if autoplay.is_none() => {
                enemy_battle_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("enemy combat tour capture directory absent")?,
                );
            }
            Some("--magic-form") => {
                magic_form = options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("magic form absent")?
                    .parse::<u8>()?;
            }
            Some("--form-moves") => magic_tour::set_moves_only(),
            Some("--form-moves-chain") => magic_tour::set_chain(),
            Some("--magic-tour") if autoplay.is_none() => {
                magic_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("magic tour capture directory absent")?,
                );
            }
            Some("--soak") if autoplay.is_none() => {
                magic_tour = true;
                soak = true;
                magic_tour::set_looped();
                autoplay = Some(options.next().cloned().ok_or("soak directory absent")?);
            }
            Some("--soak-ticks") => {
                soak_ticks = options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("soak ticks absent")?
                    .parse()?;
            }
            Some("--soak-rooms") => {
                soak_rooms = options
                    .next()
                    .and_then(|v| v.to_str())
                    .and_then(soak_tour::parse_rooms)
                    .ok_or("soak rooms: world:area,...")?;
            }
            Some("--soak-rooms-every") => {
                soak_rooms_every = options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("soak room time absent")?
                    .parse()?;
            }
            Some("--room-survey") if autoplay.is_none() => {
                magic_tour = true;
                room_survey = true;
                magic_tour::set_idle();
                autoplay = Some(options.next().cloned().ok_or("survey directory absent")?);
            }
            Some("--survey-rooms") => {
                survey_rooms = options
                    .next()
                    .and_then(|v| v.to_str())
                    .and_then(soak_tour::parse_rooms)
                    .ok_or("survey rooms: world:area,...")?;
            }
            Some("--survey-ms") => {
                survey_ms = options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("survey time absent")?
                    .parse()?;
            }
            Some("--survey-settle") => {
                survey_settle = options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("survey settle absent")?
                    .parse()?;
            }
            // The party-hit tour runs inside the magic tour's setup (an
            // invincible Sora, a frozen Shadow, no menus) with its own
            // schedule in place of the magic tour's.
            // The party-animation tour: the same setup, Sora walking on a
            // schedule (party_anim_tour.rs).
            Some("--party-anim-tour") if autoplay.is_none() => {
                magic_tour = true;
                party_anim_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("party animation tour capture directory absent")?,
                );
            }
            Some("--party-hit-tour") if autoplay.is_none() => {
                magic_tour = true;
                party_hit_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("party hit tour capture directory absent")?,
                );
            }
            Some(flag @ ("--gear-tour" | "--gear-tour-quick")) if autoplay.is_none() => {
                ability_tour = true;
                gear_tour = true;
                gear_tour_quick = flag == "--gear-tour-quick";
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("gear tour capture directory absent")?,
                );
            }
            Some("--game-over-tour") if autoplay.is_none() => {
                game_over_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("game over tour capture directory absent")?,
                );
            }
            Some("--save-point-tour") if autoplay.is_none() => {
                save_point_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("save point tour capture directory absent")?,
                );
            }
            Some("--npc-tour") if autoplay.is_none() => {
                npc_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("npc tour capture directory absent")?,
                );
            }
            // The deck tour runs in the magic tour's setup (Sora still, the
            // Shadow frozen nearby) with the magic schedule pushed away.
            Some("--command-deck-tour") if autoplay.is_none() => {
                magic_tour = true;
                deck_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("command deck tour capture directory absent")?,
                );
            }
            // So does the summon tour.
            Some("--summon-tour") if autoplay.is_none() => {
                magic_tour = true;
                summon_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("summon tour capture directory absent")?,
                );
            }
            // The limit tour too runs in the magic tour's setup.
            Some("--party-limit-tour") if autoplay.is_none() => {
                magic_tour = true;
                limit_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("party limit tour capture directory absent")?,
                );
            }
            // So does the Limit Form tour, in the form.
            Some("--limit-form-tour") if autoplay.is_none() => {
                magic_tour = true;
                limit_form_tour = true;
                magic_form = player::forms::LIMIT;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("limit form tour capture directory absent")?,
                );
            }
            // And the party items tour.
            Some("--party-items-tour") if autoplay.is_none() => {
                magic_tour = true;
                party_items_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("party items tour capture directory absent")?,
                );
            }
            // The party's camp pages.
            Some("--party-camp-tour") if autoplay.is_none() => {
                ability_tour = true;
                party_camp_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("party camp tour capture directory absent")?,
                );
            }
            Some("--journal-tour") if autoplay.is_none() => {
                ability_tour = true;
                journal_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("journal tour capture directory absent")?,
                );
            }
            Some("--badge-tour") if autoplay.is_none() => {
                ability_tour = true;
                badge_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("badge tour capture directory absent")?,
                );
            }
            Some("--chest-tour") if autoplay.is_none() => {
                chest_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("chest tour capture directory absent")?,
                );
            }
            Some("--piece-tour") if autoplay.is_none() => {
                piece_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("piece tour capture directory absent")?,
                );
            }
            Some("--crowd-tour") if autoplay.is_none() => {
                crowd_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("crowd tour capture directory absent")?,
                );
            }
            Some("--prize-tour") if autoplay.is_none() => {
                prize_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("prize tour capture directory absent")?,
                );
            }
            Some("--growth-tour") if autoplay.is_none() => {
                growth_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("growth tour capture directory absent")?,
                );
            }
            Some("--ability-tour") if autoplay.is_none() => {
                ability_tour = true;
                autoplay = Some(
                    options
                        .next()
                        .cloned()
                        .ok_or("ability tour capture directory absent")?,
                );
            }
            _ => return Err("unknown/duplicate test room option".into()),
        }
    }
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
    let board_source = source.clone();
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
    let area_res = loaded.area.map(|(mut source, mut current)| {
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
            banner: source
                .place_name(current.world, current.area)
                .map(|t| (t.clone(), 120)),
            guide: None,
            guide_hold: 0,
            visited: std::iter::once((current.world, current.area)).collect(),
            groups: Vec::new(),
            source,
            current,
            previous: None,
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
            explore: !stay && !soak && !room_survey,
            talk_npc: None,
            was_talking: false,
        }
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
    // A form's change takes about 260 ticks before the first cast.
    let magic_shift = if party_hit_tour
        || deck_tour
        || limit_tour
        || summon_tour
        || limit_form_tour
        || party_items_tour
        || party_anim_tour
    {
        // The magic tour's schedule never comes up.
        1 << 40
    } else if magic_form != 0 {
        260
    } else {
        0
    };
    let captures = if party_hit_tour {
        // The tour asks for its captures as its cases happen.
        Vec::new()
    } else if deck_tour {
        deck_tour::captures()
    } else if summon_tour {
        summon_tour::captures()
    } else if limit_form_tour {
        limit_form_tour::captures()
    } else if party_items_tour {
        party_items_tour::captures()
    } else if limit_tour {
        limit_tour::captures()
    } else if party_anim_tour {
        party_anim_tour::captures()
    } else if journal_tour {
        journal_tour::captures()
    } else if npc_tour {
        capture_at
            .clone()
            .unwrap_or_else(|| NPC_TOUR_CAPTURES.to_vec())
    } else if save_point_tour {
        reaction_command::SAVE_TOUR_CAPTURES.to_vec()
    } else if soak || room_survey {
        capture_at.clone().unwrap_or_default()
    } else if magic_tour {
        // `--capture-at` replaces the tour's own shots (frame-by-frame checks).
        capture_at
            .clone()
            .unwrap_or_else(|| magic_tour::captures(magic_shift))
    } else if chest_tour {
        chest::CAPTURES.to_vec()
    } else if crowd_tour {
        crowd::CAPTURES.to_vec()
    } else if piece_tour {
        piece::CAPTURES.to_vec()
    } else if prize_tour {
        prize_room::CAPTURES.to_vec()
    } else if growth_tour {
        level_growth::CAPTURES.to_vec()
    } else if game_over_tour {
        game_over::CAPTURES.to_vec()
    } else if sephiroth_tour {
        sephiroth::tour_captures()
    } else if enemy_battle_tour {
        enemy_battle_tour::captures()
    } else if enemy_tour {
        enemy_tour::CAPTURES.to_vec()
    } else if let Some((captures, _)) = &schedule {
        captures.clone()
    } else {
        tour.as_ref()
            .map(|t| t.captures.clone())
            .unwrap_or_else(|| {
                if talk_room {
                    capture_at
                        .clone()
                        .unwrap_or_else(|| AUTOPLAY_TALK_CAPTURES.to_vec())
                } else {
                    capture_at
                        .clone()
                        .unwrap_or_else(|| AUTOPLAY_CAPTURES.to_vec())
                }
            })
    };
    let autoplay_end = if party_hit_tour {
        party_hit_tour::END
    } else if deck_tour {
        deck_tour::end()
    } else if summon_tour {
        summon_tour::end()
    } else if limit_form_tour {
        limit_form_tour::end()
    } else if party_items_tour {
        party_items_tour::end()
    } else if limit_tour {
        limit_tour::end()
    } else if party_anim_tour {
        party_anim_tour::END
    } else if journal_tour {
        journal_tour::end()
    } else if npc_tour {
        NPC_TOUR_END
    } else if save_point_tour {
        reaction_command::SAVE_TOUR_END
    } else if soak {
        soak_ticks
    } else if room_survey {
        // The survey sets its end when the last room is done.
        u64::MAX
    } else if magic_tour {
        magic_tour::end() + magic_shift
    } else if chest_tour {
        chest::END
    } else if crowd_tour {
        crowd::end()
    } else if piece_tour {
        piece::END
    } else if prize_tour {
        prize_room::END
    } else if growth_tour {
        level_growth::END
    } else if game_over_tour {
        game_over::END
    } else if sephiroth_tour {
        sephiroth::tour_end()
    } else if enemy_battle_tour {
        enemy_battle_tour::end()
    } else if enemy_tour {
        enemy_tour::END
    } else if let Some((_, end)) = &schedule {
        *end
    } else {
        tour.as_ref().map_or(
            if talk_room {
                AUTOPLAY_TALK_END
            } else if let Some(last) = capture_at.as_ref().and_then(|c| c.last()) {
                last + 2
            } else {
                AUTOPLAY_END
            },
            |t| t.end,
        )
    };
    player.abilities = loaded.abilities.build(&ability_slots, &equipment);
    player.fmab = std::mem::take(&mut loaded.fmab);
    if autoplay.is_some() {
        // The unattended run strikes Sora with blows and recovers with
        // Retaliating Slash (ability bit 101), which is unequipped by
        // default.
        player.abilities.set(101);
    }
    if let Some(h) = &loaded.hud {
        player.mp = magic::Mp::new(h.stats.1);
    }
    // The rivals' kit: the room's starting one, shared with the room Sora.
    let base_clip_poses = Arc::new(std::mem::take(&mut loaded.kit.clip_poses));
    let rival_kit = Arc::new(rival::RivalKit {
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
    let mut game = Game {
        ability_source: loaded.abilities,
        equipment,
        gear: player::equipment_stats::Totals::start(0, 0, 0, 0),
        ability_slots,
        ability_tour: tour,
        enemy_tour,
        enemy_battle_tour,
        boss_fight,
        sephiroth,
        sephiroth_result,
        sephiroth_tour,
        magic_tour,
        soak,
        room_survey,
        magic_form,
        magic_shift,
        growth_tour,
        prize_tour,
        npc_tour,
        save_point_tour,
        badge_tour,
        journal_tour,
        hero_hit_tick: None,
        enemy_incoming_hits: 0,
        sora_damages: Vec::new(),
        mission_damage_seen: HashMap::new(),
        enemy_outgoing_hits: 0,
        lock_queued: false,
        cycle_queued: false,
        selected_target: None,
        target_locked: false,
        player_target_shape: loaded.kit.target_shape,
        player_head_shape: loaded.kit.head_shape,
        player_push_shapes: loaded.kit.push_shapes.clone(),
        sora_obj_shapes: loaded.kit.obj_shapes.clone(),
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
        camp_open_request: false,
        camp_request: None,
        start_pressed: false,
        menu_held: false,
        music_held: false,
        camp_press: 0,
        poses,
        clip_poses: base_clip_poses,
        part_indices: Vec::new(),
        display_frame: 0,
        tick: 0,
        log,
        limit,
        autoplay,
        captures_taken: 0,
        capture_pending: false,
        pad: Pad::default(),
        pad_data: controller::PadData::default(),
        jump_queued: false,
        attack_queued: false,
        guard_queued: false,
        face_queued: 0,
        shortcut_queued: 0,
        back_queued: false,
        debug_blow: false,
        cheats: debug_menu::Cheats {
            invincible: magic_tour || outfit_tour.is_some(),
            // The survey's rooms keep their enemies moving.
            enemy_frozen: magic_tour && !room_survey || outfit_tour.is_some(),
            ..Default::default()
        },
        shortcuts: ROOM_SHORTCUTS,
        drive: None,
        voices: loaded.voices.take(),
        step_bank,
        ambient,
        step_info: loaded.step_info.take(),
        steps: visual::footsteps::Steps::default(),
        step_scan: None,
        map_pax: None,
        dust_scan: None,
        move_se_scan: None,
        motion_sounds: HashMap::new(),
        sound_owned: Vec::new(),
        sound_keys: 0,
        sound_fades: Vec::new(),
        sound_key_stops: Vec::new(),
        actor_stopped: std::collections::HashSet::new(),
        actor_held: HashMap::new(),
        sound_mute: Vec::new(),
        vibration: loaded.vibration.take(),
        rumble: player::vibration::Playback::default(),
        motors: [0; 2],
        motors_fresh: false,
        vibration_scan: None,
        sora_attack: std::mem::take(&mut loaded.kit.attack),
        reserve: None,
        party_notice,
        event_skipped,
        story_resume,
        party: loaded
            .party
            .into_iter()
            .enumerate()
            .map(|(i, kind)| party_room::MemberRt {
                replacing: None,
                away: false,
                hp: kind.hp,
                max_hp: kind.hp,
                mp: player::magic::Mp::new(kind.mp),
                kind: kind.clone(),
                follower: player::party_members::Follower::spawn(
                    loaded.spawn.to_array(),
                    loaded.yaw,
                    i as u8,
                )
                .with_personality(player::party_members::Personality {
                    jump_max: kind.jump_max,
                    ..kind.member.personality
                }),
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
                heal_ticks: 0.,
                cast_motion: 0,
                reflected: false,
                targeting: player::party_style::Targeting::default(),
                attacker: None,
                riding: None,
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
        victim_hits: HashMap::new(),
        wall: wall_hit::WallHit::new(
            loaded.sstm,
            std::mem::take(&mut loaded.atkp),
            std::mem::take(&mut loaded.wall_blade),
        ),
        menu_up_queued: false,
        menu_down_queued: false,
        enemy: None,
        display: Vec::new(),
        sora_skinned: false,
        display_bones: Vec::new(),
        blend_from_bones: Vec::new(),
        blend_from: None,
        display_joints: Vec::new(),
        display_chains: Vec::new(),
        blend_from_chains: Vec::new(),
        blend_from_joints: Vec::new(),
        display_hand: Transform::IDENTITY,
        weapon_indices: Vec::new(),
        weapon2_indices: Vec::new(),
        weapon_pax: None,
        weapon_pax_changed: false,
        weapon_display: Vec::new(),
        fx_calls: Vec::new(),
        party_spells: !party_hit_tour && !party_anim_tour,
        party_battle: party_room::BattleMode::default(),
        second_deck: loaded.second_deck.take(),
        summons: loaded.summons.take(),
        summon: None,
        summon_request: None,
        summon_dismiss: false,
        summon_serial: 0,
        summon_octant: 0,
        // The camp's new-game config (FUN_1402e4fc0).
        config_flags: 0x40b,
        summons_seen: 0,
        summon_form: 0,
        genie_command: None,
        summon_stick: [0.; 3],
        limit_tour,
        limit_form_tour,
        outfit_tour,
        place_tour,
        party_items_tour,
        party_camp_tour,
        party_limits: Arc::new(std::mem::take(&mut loaded.party_limits)),
        party_reload: loaded.party_reload.take().map(Arc::new),
        party_limit: None,
        limit_request: None,
        limit_decide: None,
        deck_saved: None,
        deck_tour,
        summon_tour,
        deck_queued: false,
        open_queued: false,
        party_hit_tour,
        party_hit_state: party_hit_tour::State::default(),
        party_anim_tour,
        party_anim_state: party_anim_tour::State::default(),
        enemy_guards: Vec::new(),
        party_volumes: Vec::new(),
        gallery_targets: Vec::new(),
        party_fixed_target: None,
        party_items: Vec::new(),
        party_struck: Vec::new(),
        fx_live: HashMap::new(),
        cure_target: 0,
        cure_pick: None,
        shown_action: None,
        action_started: 0,
        exit_code: None,
        show_collision,
        perf_overlay,
        rendered_frames: 0,
        autoplay_failed: false,
        sound_queue: Vec::new(),
        info_texts: Vec::new(),
        sound_at: Vec::new(),
        sound_follow: Vec::new(),
        laser_show: None,
        laser_looks: None,
        laser_fx: None,
        sound_range: audio::spatial::silence_range(-1),
        reverb_wet: audio::reverb::PRESET_WET * audio::reverb::level(-1),
        spots: Vec::new(),
        treasure_items: Vec::new(),
        defeated_keys: Vec::new(),
        command_presses: Vec::new(),
        treasure_boxes: Vec::new(),
        treasure_events: Vec::new(),
        decide_now: false,
        chest_wanted: None,
        chest_tour,
        crowd_tour,
        piece_tour,
        jigsaw_got: Vec::new(),
        treasure_texts: Vec::new(),
        sound_frame: None,
        effect_queue: Vec::new(),
        fx_queue: Vec::new(),
        fx_styled: Vec::new(),
        cleanups: Vec::new(),
        actor_poses: HashMap::new(),
        actor_bones: HashMap::new(),
        actor_centres: HashMap::new(),
        actor_scan: HashMap::new(),
        trail_live: [false; 2],
        trail_length: [None; 2],
        weapon2_pax: None,
        fx_release: Vec::new(),
        fx_fade: Vec::new(),
        fx_clear_map: Vec::new(),
        map_fx_pending: true,
        sound_stops: Vec::new(),
        enemy_voice_slots: HashMap::new(),
        party_voices: HashMap::new(),
        keyblade_banks: [None; 2],
        pending_banks: Vec::new(),
        party_push: Vec::new(),
        talking: false,
        rc_queued: false,
        flow_queued: false,
        save_menu_wanted: false,
        gate_wanted: None,
        shop_wanted: None,
        world_menu_wanted: None,
        answer_signal: None,
        answer_jump: None,
        door_out: None,
        files_saved: 0,
        save_place: None,
        save: game_save::SaveState {
            items: std::mem::take(&mut loaded.item_rows),
            dump: save_dump,
            args: args[..3].to_vec(),
            ..Default::default()
        },
        reaction_commands: None,
        reaction: Default::default(),
        offers_seen: 0,
        battle_won: false,
        camera_watch: None,
        menu_object_skin: None,
        overlay_camera: None,
        chest_camera: None,
        overlay_blur: None,
        screen_fade: Fade::default(),
        enemy_voice_banks: HashMap::new(),
        sora_weight: 100.,
        scene_tint: [0x80; 3],
        mission: None,
        mickey: None,
        mickey_rng: enemy::world::Lcg::default(),
        mickey_stand_up: None,
        mickey_event: None,
        mickey_camera: None,
        current_event: Default::default(),
        mickey_lying: None,
        mickey_friends_fade: Vec::new(),
        mission_tried: false,
        mission_failed: false,
        mission_signals: Vec::new(),
        cycle_prompt: Default::default(),
        cycle_prompt_plays: Vec::new(),
        sora_zone: None,
        actor_zones: Vec::new(),
        story_signals: Vec::new(),
        mission_cleared: false,
        colosseum_prize: false,
        struggle_prize: false,
        struggle_orbs: Vec::new(),
        no_gameover: false,
        pete_curtain: false,
        choice_wanted: None,
        no_gameover_raised: false,
        game_speed: 1.,
        speed_carry: 0.,
        field_step: true,
        battle_style: 0,
        advance_queued: false,
        captures,
        autoplay_end,
    };
    game.event(loaded.summary);
    // The first room's 12soundinfo row: 3D rate, reverb, spot sounds (a
    // room change sets them in `area_transition`).
    if let Some((world, area)) = first_room {
        game.sound_range = audio::spatial::silence_range(room_rate(&game.step_info, world, area));
        let row = game.step_info.as_ref().filter(|(w, _)| *w == world);
        game.reverb_wet = audio::reverb::PRESET_WET
            * audio::reverb::level(row.map_or(-1, |(_, i)| i.reverb(area)));
        if let RoomWorld::Map(map) = &game.world {
            game.spots = spot_sounds::collect(map.collision(), row.and_then(|(_, i)| i.spot(area)));
        }
    }
    game.refresh_gear();
    {
        let Game {
            party,
            ability_source,
            ..
        } = &mut game;
        for m in party.iter_mut() {
            m.abilities = party_room::member_abilities(ability_source, &m.save);
        }
    }
    game.event(serde_json::json!({"event":"ability_inventory","slots":game.ability_slots,
        "ap_budget":game.ability_source.inventory.ap,"growth_tiers":game.ability_source.inventory.growth}));
    let drop_view = item_drop_view::load(&source);
    let mut drive_fx = drive_fx::DriveFx::default();
    game.reaction_commands = loaded.reaction_commands.take();
    game.sora_weight = loaded.sora_weight;
    if let Some(mut src) = loaded.forms.take() {
        drive_fx = drive_fx::DriveFx::new(
            src.texcommon.take(),
            src.prize_pax.take(),
            src.prize_tt_pax.take(),
            src.prize_po_pax.take(),
        );
        let mut d = drive_room::DriveRt::new(src, Arc::clone(&source), loaded.enemy_character);
        if let Some(p) = loaded.kit.pax.take() {
            d.paxes.insert(0, Arc::new(p));
        }
        game.sora.player.drive.max = drive_room::ROOM_DRIVE_MAX;
        // Test-room choice: the gauge starts full (FUN_1403c2020), so every
        // owned form can be tried at once; unattended runs keep it empty.
        if game.autoplay.is_none() {
            game.sora.player.drive.refill();
        }
        game.event(serde_json::json!({"event":"drive_forms","form_objects":d.src.form_objects,
            "commands":d.src.form_command,"owned":d.forms.owned,
            "records":d.forms.records.iter().map(|r| serde_json::json!({"level":r.level,"keyblade":r.keyblade,
                "abilities":r.abilities})).collect::<Vec<_>>(),"enemy_character":loaded.enemy_character}));
        game.drive = Some(d);
        // The room's body is the place's (`memt`), from its first frame.
        if let Some(area) = area_res.as_ref() {
            let player = player::light_cycle::place_player(
                area.current.members.player,
                area.current.state.setup.missions.iter().map(|m| m.0),
            );
            drive_room::start_on_place(&mut game, player);
        }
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
        ambient: None,
        placed: HashMap::new(),
        owned: HashMap::new(),
    };
    let (talk, npc_model) = match loaded.npc {
        Some(n) => {
            let position = loaded.spawn + n.offset;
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
                }),
                Some(n.model),
            )
        }
        None => (
            loaded.area_talk.map(|t| Talk {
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
            }),
            None,
        ),
    };
    let (effects, effect_atlas) = match loaded.effects {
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
            game.enemy_voice_banks = e.enemy_voices.clone();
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
    };
    if let Some(a) = &area_res {
        let setup = &a.current.state.setup;
        game.event(serde_json::json!({"event":"area_start","world":a.current.world,
            "area":a.current.area,"programs":a.current.programs,
            "shops":a.current.shops.iter().map(|s| s.signal).collect::<Vec<_>>(),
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
    let mut enemy_model = None;
    if let Some(e) = loaded.enemy {
        let spawn = loaded.spawn + e.offset;
        let to_sora = loaded.spawn - spawn;
        let enemy = Shadow::new(
            spawn.to_array(),
            to_sora.x.atan2(to_sora.z),
            e.stats,
            loaded.sstm,
        );
        game.event(serde_json::json!({"event":"enemy","hp":e.stats.max_hp,"defense":e.stats.defense,
            "damage_cap":e.stats.cap,"damage_min":e.stats.min,"sora_strength":e.sora.strength,
            "hit_spheres":e.body.len(),"blade_groups":e.blade.keys().collect::<Vec<_>>(),"position":spawn,
            "claw_groups":e.claws.iter().map(|(g, v)| (g.to_string(), v.len())).collect::<HashMap<_, _>>(),
            "claw_windows":e.clips.0.iter().filter(|(_, c)| !c.windows.is_empty()).map(|(s, c)| (s.to_string(), c.windows.clone())).collect::<HashMap<_, _>>(),
            "sora_hit_spheres":e.sora_body.len(),"target_reach":e.target_reach,"sora_target":format!("{:?}", e.sora_target),"shadow_attacker":format!("{:?}", e.shadow_attacker),
            "obj_shapes":format!("{:?}", e.obj_shapes),"weight":loaded.enemy_weight,
            "sora_obj_shapes":format!("{:?}", loaded.kit.obj_shapes),"sora_weight":loaded.sora_weight}));
        enemy_model = Some(e.model);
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
            enabled: !game.enemy_battle_tour
                && !game.sephiroth
                && !game.boss_fight
                && !area_res.as_ref().is_some_and(|a| {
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
            battle_level: area_res.as_ref().map_or(e.battle_level, |a| {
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
            last_attacker: party_room::Attacker::Sora,
            hits_landed: 0,
            obj_shapes: e.obj_shapes,
            weight: loaded.enemy_weight,
            ids: combat::AttackIds::default(),
            instance_ids: HashMap::new(),
            instance_seen: HashMap::new(),
            next_group: 0x100,
            claw_previous: HashMap::new(),
            exp_rule: e.exp,
            prize: e.prize,
            sora_levels: e.sora_levels,
            exp_total: 0,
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
        game.gear = player::equipment_stats::Totals::start(0, 0, 0, 0);
        game.refresh_gear();
    }
    game.save.world = area_res.as_ref().map(|a| a.current.world);
    game.colosseum_prize = area_res
        .as_ref()
        .is_some_and(|a| boss::has_colosseum_prize(&a.current.state));
    game.struggle_prize = area_res
        .as_ref()
        .is_some_and(|a| struggle_orbs::has_prize(&a.current.state));
    if let Some(image) = &load_image {
        game_save::apply_game(&mut game, image);
    }
    let unattended_input = game.autoplay.is_some();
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
    // The host adds the per-frame record (`--perf`) to the app.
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
    let part = crate::host::Part::new(window_title, move |app: &mut crate::host::PartApp| {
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
            c.numbers.ap = c.numbers.ap.max(game.ability_source.inventory.ap);
            game.event(serde_json::json!({"event":"camp_loaded","props":c.menu.layout.props.len(),
            "scenes":c.menu.layout.scenes.len(),"sequences":c.menu.layout.sequences.len(),
            "replacements":c.menu.replacements.iter().map(|r| r.as_ref().map(|t| t.size)).collect::<Vec<_>>(),
            "entries":c.entries.len(),"stats":c.stats.len(),"config_rows":c.config.len(),
            "picture_groups":c.picture_sequence.as_ref().map(|s| s.groups.len())}));
            let mut camp = CampRes {
                source: c,
                open: None,
                shop: None,
                world_menu: None,
                shop_art: None,
                shop_faces: Vec::new(),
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
                stock: gear::with_owned_equipment(room_stock(), &game.ability_source.owned),
                starting: gear::with_owned_equipment(room_stock(), &game.ability_source.owned)
                    .into_keys()
                    .collect(),
                seen: Vec::new(),
                shortcuts: ROOM_SHORTCUTS,
                no_charge: 0,
                equipment: room_equipment(),
                logged_equipment: None,
                ability_slots: game.ability_slots.clone(),
                journal_source: loaded.journal,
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
            };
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
        app.insert_resource(controls);
        app.add_systems(Update, show_devices);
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
            .insert_resource(BoardModels {
                keyblades: loaded.keyblades,
                hand: loaded.weapon_model,
                source: board_source,
                motion: loaded.board_motion,
                models: HashMap::new(),
                shown: None,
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
    });
    Ok((part, part_args))
}

/// The room's own resources and its systems, in order. `RoomSet` names the
/// places an extension can order its systems around.
pub fn room_systems(app: &mut crate::host::PartApp) {
    {
        app.init_resource::<crate::skate::Skate>()
            .init_resource::<debug_menu::DebugMenu>()
            .init_resource::<perf_overlay::PerfOverlay>()
            .init_resource::<enemy_battle_tour::Checks>()
            .init_resource::<area_enemies::AreaEnemies>()
            .init_resource::<sephiroth::Fight>()
            .init_resource::<boss_fight::Fight>()
            .init_resource::<minigame_room::Minigames>()
            .init_resource::<skateboard_room::Boards>()
            .init_resource::<carpet_room::Carpet>()
            .init_resource::<light_cycle_race::CycleBody>()
            .init_resource::<pooh_room::Pooh>()
            .add_systems(
                Startup,
                (setup, pause_for_autoplay, camp_setup, game_over::setup),
            )
            .add_systems(Update, crate::skate::toggle)
            .add_systems(Update, settings_room::apply_settings)
            .init_resource::<crate::game_settings::GameSettings>()
            .add_systems(
                Update,
                (
                    crate::game_settings::tick,
                    crate::game_settings::open_keys,
                    crate::game_settings::draw,
                )
                    .chain()
                    // Over everything the room draws.
                    .after(RoomSet::Finish),
            )
            .add_systems(Update, rumble_output)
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
                            pooh_room::tick,
                        )
                            .chain(),
                        summon::tick.in_set(RoomSet::SummonTick),
                        skate_tick,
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
                            chest::sync_holdings,
                            voice_partner::story_flags,
                            story_events::tick,
                            field_tutorial::tick,
                            area_reset::tick,
                        )
                            .chain(),
                        talk_tick,
                        effects_tick.in_set(RoomSet::EffectsTick),
                        drive_fx::tick.in_set(RoomSet::DriveFxTick),
                        spell_fx::tick,
                        hud_tick.in_set(RoomSet::HudTick),
                        play_sounds.in_set(RoomSet::PlaySounds),
                        music_tick.in_set(RoomSet::MusicTick),
                    )
                        .chain()
                        .run_if(field_running),
                    keep_weapon_pose.in_set(RoomSet::KeepWeaponPose),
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
                            .chain(),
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
                            pooh_room::present,
                            light_cycle_race::present,
                        ),
                        dissolve_present,
                        (camera_control, room_planes::apply).chain(),
                        first_person_fade,
                        game_over::camera,
                        skate_camera,
                    )
                        .chain(),
                    (
                        drive_room::present,
                        present.in_set(RoomSet::Present),
                        drive_room::thrown_keyblade.in_set(RoomSet::ThrownKeyblade),
                        skate_present,
                        present_enemy,
                        (enemy_gallery::present, present_spells, summon::present).chain(),
                        (
                            party_room::renumber,
                            party_room::swap_weapons,
                            party_room::present,
                            mickey::friends_fade,
                        )
                            .chain(),
                        drive_room::party_visibility,
                        present_npc,
                        present_effects,
                        (drive_fx::present, spell_fx::present).chain(),
                        item_drop_view::present,
                        hud_present,
                        resize_scene,
                        afterimage.run_if(resource_exists::<Afterimage>),
                        compose_2d,
                        (
                            menu_friend::sync,
                            menu_model_present,
                            journal_model::present,
                        )
                            .chain(),
                        (
                            camp_present,
                            game_over::present,
                            tutorial_pause::present,
                            mission_choice::present,
                            game_over::snap,
                            perf_overlay::sample,
                            perf_overlay::present.in_set(RoomSet::PerfPresent),
                        )
                            .chain(),
                        finish.in_set(RoomSet::Finish),
                        frame_stats,
                    )
                        .chain(),
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    outfit::crown.after(drive_room::present),
                    outfit::hud_faces.before(RoomSet::Finish),
                ),
            );
    }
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
