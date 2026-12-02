//! The test room's launch configuration: the JSON config file's shape (area,
//! journal, NPC, effect, enemy and arena sections) and their defaults.

use super::camp_load::MenuSources;
use super::room_effects::BankSource;
use bevy::prelude::*;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Clone, Deserialize)]
pub struct Locator {
    pub index: String,
    pub ordinal: usize,
    pub name_hash: [u8; 16],
}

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
