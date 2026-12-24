//! Host API v1: every function a code mod can import from module `kh2`
//! (docs/modding/api-reference.md is the contract). Each reads the tick's
//! snapshot or records a request; none reaches the game directly.
//!
//! Pointers are offsets into the mod's exported `memory`. A pointer or
//! length outside it is a bug in the mod: the call traps and the mod is
//! turned off. Other failures return a negative code (`ERR_*`).

use crate::frame::{self, CameraOverride, HudDraw, SoundOp, TextureOp, Vertex};
use crate::spec::Group;
#[cfg(feature = "runtime")]
use crate::{ERR_ARG, ERR_IO, ERR_LIMIT, ERR_MISSING, ERR_NONE, Host};
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
#[cfg(feature = "runtime")]
use wasmtime::{Caller, Linker, Memory, Result, bail};

#[cfg(feature = "runtime")]
mod v1_15;
#[cfg(feature = "runtime")]
mod v1_16;
#[cfg(feature = "runtime")]
mod v1_17;
#[cfg(feature = "runtime")]
mod v1_18;
#[cfg(feature = "runtime")]
mod v1_19;
#[cfg(feature = "runtime")]
mod v1_20;
#[cfg(feature = "runtime")]
mod v1_21;
#[cfg(feature = "runtime")]
mod v1_22;
pub use v1_15_limits::*;
pub use v1_16_limits::*;
pub use v1_17_limits::*;
pub use v1_18_limits::*;
#[cfg(feature = "runtime")]
pub(crate) use v1_19::{State19, begin_1_19};
pub use v1_19_limits::*;
pub use v1_20_limits::*;

/// Host API 1.20's limits.
mod v1_20_limits {
    /// The most characters of a camp entry's label and of its help line
    /// (what the camp menu's row and its one help line hold).
    pub const CAMP_LABEL: usize = 12;
    pub const CAMP_HELP: usize = 48;
}

/// Host API 1.19's limits.
mod v1_19_limits {
    /// The effect files one mod may have asked for, the most bytes of a
    /// game file's name and of a mod's own effect file (16 MiB).
    pub const EFFECT_FILES: usize = 16;
    pub const EFFECT_NAME: usize = 64;
    pub const EFFECT_FILE: usize = 16 << 20;
    /// The effects one mod may have running, the starts and the changes
    /// it may ask in a tick, and the ticks an effect just started counts
    /// as running before the game has made it.
    pub const EFFECTS_RUNNING: usize = 32;
    pub const EFFECT_STARTS: usize = 16;
    pub const EFFECT_OPS: usize = 256;
    pub const EFFECT_GRACE: u64 = 4;
    /// The highest bone number `effect_start_on` takes, and the least and
    /// the most of a scale.
    pub const EFFECT_BONE: i32 = 0x7fff;
    pub const EFFECT_SCALE: (f32, f32) = (0.01, 100.);
    /// The longest a cover's fade, a flash and an effect's fade-out take,
    /// in ticks (ten seconds).
    pub const COVER_TICKS: i32 = 600;
    /// `camera_shake`: the most strength (field units) and ticks.
    pub const SHAKE_STRENGTH: f32 = 100.;
    pub const SHAKE_TICKS: i32 = 600;
    /// `hud_clip_push`: how deep the rectangles nest.
    pub const CLIP_DEPTH: usize = 16;
    /// `map_marker`: the marks one mod may hold.
    pub const MARKERS: usize = 32;
    /// The videos one mod may have open, the largest file of its own (64
    /// MiB) and the most bytes of a game movie's name.
    pub const VIDEOS: usize = 2;
    pub const VIDEO_FILE: usize = 64 << 20;
    pub const VIDEO_NAME: usize = 32;
    /// The ticks a voice just asked for counts as sounding before the
    /// mixer has it.
    pub const VOICE_GRACE: usize = 8;
    /// The clips of a glTF model `model_asset_clip` can name.
    pub const GLTF_CLIPS: i32 = 256;
}

/// Host API 1.18's limits.
mod v1_18_limits {
    /// `enemy_freeze`: the most ticks one call holds an enemy (ten
    /// seconds), and how many enemies a mod may ask about in a tick.
    pub const FREEZE_TICKS: i32 = 600;
    pub const FREEZES: usize = 16;
    /// `enemy_target`: the enemies one mod may direct at once.
    pub const TARGETS: usize = 16;
    /// `solid_box`: the boxes one mod may have, and the least and the most
    /// of a half size.
    pub const SOLIDS: usize = 16;
    pub const SOLID_HALF: (f32, f32) = (1., 5000.);
    /// `exit_block`: the destinations one mod may shut.
    pub const EXITS_SHUT: usize = 16;
    /// `npc_hide`, `chest_hide`: how many of each one mod may hide.
    pub const HIDDEN: usize = 64;
    /// `exit_state`: the bytes it writes.
    pub const EXIT_BYTES: usize = 52;
}

/// Host API 1.17's limits.
mod v1_17_limits {
    /// `mission_start`: the most bytes of a mission's name.
    pub const MISSION_NAME: usize = 32;
    /// `shop_stock`: changes one mod may hold.
    pub const SHOP_CHANGES: usize = 64;
    /// `synthesis_stock_set`: the most the Moogle holds of a material.
    pub const SYNTHESIS_STOCK: i32 = 999;
    /// `player_exp_add`: the most EXP one call gives.
    pub const EXP_ADD: i32 = 9_999_999;
    /// `form_level_set`, `summon_level_set`: the highest level.
    pub const FORM_LEVEL: i32 = 7;
    /// `mission_state`: the numbers it writes.
    pub const MISSION_VALUES: usize = 10;
}

/// Host API 1.16's limits.
mod v1_16_limits {
    /// `player_cast`: the most a Cure's target is (0 Sora, 1 + n a member).
    pub const PARTY_TARGETS: i32 = 3;
    /// `damage_scale`: the most percent.
    pub const DAMAGE_PERCENT: i32 = 1000;
    /// `player_invulnerable`, `enemy_invulnerable`: the most ticks one call
    /// gives (ten seconds).
    pub const INVULNERABLE_TICKS: i32 = 600;
    /// `player_tune`: the least and most percent.
    pub const TUNE_PERCENT: (i32, i32) = (10, 500);
    /// `ability_grant`: abilities one mod may hold.
    pub const GRANTS: usize = 32;
    /// `field_speed`: the most ticks of a slowed field, and of a stopped
    /// one.
    pub const SPEED_TICKS: i32 = 600;
    pub const STOP_TICKS: i32 = 60;
    /// `deck_rows`, `deck_attack`: the most rows a list takes from one mod
    /// and the most bytes of a row.
    pub const LIST_ROWS: usize = 4;
    pub const LIST_ROW: usize = 40;
    /// `equip`: the item kinds a Keyblade, an armor and an accessory are.
    pub const EQUIP_KINDS: [u8; 3] = [2, 14, 15];
}

/// Host API 1.15's limits.
mod v1_15_limits {
    /// `talk_show`, `talk_choice`: the most bytes of a window's text, the
    /// most rows of a choice and the most bytes of one row.
    pub const TALK_TEXT: usize = 1024;
    pub const TALK_ROWS: usize = 4;
    pub const TALK_ROW: usize = 64;
    /// `info_show`: the most bytes of a line, and the lines a mod may have
    /// waiting for the field.
    pub const INFO_TEXT: usize = 120;
    pub const INFOS: usize = 4;
    /// `prompt_set`: the prompts one mod may have, the most bytes of a
    /// label and the largest radius or height.
    pub const PROMPTS: usize = 16;
    pub const PROMPT_LABEL: usize = 40;
    pub const PROMPT_SIZE: f32 = 5000.;
    /// `enemy_attack_sphere`: volumes one mod may put in a tick, and the
    /// most power.
    pub const ENEMY_ATTACKS: usize = 16;
    pub const ENEMY_POWER: i32 = 999;
    /// `save_data_write`: the most bytes a mod keeps with a save.
    pub const SAVE_DATA: usize = crate::save_data::LIMIT;
    /// `cutscene_play_made`: the most bytes of a scene's name.
    pub const SCENE_NAME: usize = 64;
}

/// Every function and the group it belongs to.
pub const FUNCTIONS: &[(&str, Group)] = &[
    ("api_version", Group::Core),
    ("log", Group::Core),
    ("tick_count", Group::Core),
    ("field_state", Group::Core),
    ("screen", Group::Core),
    ("item_name", Group::Core),
    ("item_find", Group::Core),
    ("item_kind", Group::Core),
    ("event_next", Group::Core),
    ("random_seed", Group::Core),
    ("tick_budget", Group::Core),
    ("key_down", Group::Input),
    ("key_pressed", Group::Input),
    ("key_released", Group::Input),
    ("pad_connected", Group::Input),
    ("pad_down", Group::Input),
    ("pad_pressed", Group::Input),
    ("pad_released", Group::Input),
    ("pad_axis", Group::Input),
    ("bind", Group::Input),
    ("binding_down", Group::Input),
    ("binding_pressed", Group::Input),
    ("mouse_delta", Group::Input),
    ("mouse_capture", Group::Input),
    ("mouse_position", Group::Input),
    ("mouse_wheel", Group::Input),
    ("title_release", Group::Input),
    ("player_present", Group::Player),
    ("player_position", Group::Player),
    ("player_yaw", Group::Player),
    ("player_velocity", Group::Player),
    ("player_grounded", Group::Player),
    ("player_hp", Group::Player),
    ("player_max_hp", Group::Player),
    ("player_mp", Group::Player),
    ("player_max_mp", Group::Player),
    ("player_level", Group::Player),
    ("player_action", Group::Player),
    ("player_action_detail", Group::Player),
    ("player_action_name", Group::Player),
    ("player_root", Group::Player),
    ("player_bone_count", Group::Player),
    ("player_bones", Group::Player),
    ("player_rest_bones", Group::Player),
    ("player_bone_parents", Group::Player),
    ("player_weapon_model", Group::Player),
    ("control_lock", Group::Control),
    ("control_block", Group::Control),
    ("player_hide_weapon", Group::Control),
    ("player_set_position", Group::Control),
    ("player_set_yaw", Group::Control),
    ("player_set_pose", Group::Control),
    ("deck_party", Group::Control),
    ("player_set_hp", Group::Control),
    ("player_set_mp", Group::Control),
    ("camera_get", Group::Camera),
    ("camera_fov", Group::Camera),
    ("camera_set_look", Group::Camera),
    ("camera_set_matrix", Group::Camera),
    ("camera_release", Group::Camera),
    ("hud_canvas", Group::Hud),
    ("texture_create", Group::Hud),
    ("texture_update", Group::Hud),
    ("texture_delete", Group::Hud),
    ("hud_triangles", Group::Hud),
    ("hud_text", Group::Hud),
    ("hud_hide_game", Group::Hud),
    ("hud_hide", Group::Hud),
    ("sound_create", Group::Sound),
    ("sound_load", Group::Sound),
    ("sound_play", Group::Sound),
    ("sound_stop", Group::Sound),
    ("sound_game", Group::Sound),
    ("sound_game_name", Group::Sound),
    ("sound_game_id", Group::Sound),
    ("sound_voice", Group::Sound),
    ("stream_push", Group::Sound),
    ("stream_queued", Group::Sound),
    ("area_id", Group::World),
    ("area_name", Group::World),
    ("world_find", Group::World),
    ("collision_count", Group::World),
    ("collision_triangles", Group::World),
    ("raycast", Group::World),
    ("enemy_count", Group::Enemies),
    ("enemy_get", Group::Enemies),
    ("enemy_name", Group::Enemies),
    ("need_size", Group::Needs),
    ("need_read", Group::Needs),
    ("cache_size", Group::Cache),
    ("cache_read", Group::Cache),
    ("cache_write", Group::Cache),
    ("cache_delete", Group::Cache),
    ("cache_used", Group::Cache),
    ("cache_limit", Group::Cache),
    ("attack_sphere", Group::Attack),
    ("model_show", Group::Models),
    ("model_bounds", Group::Models),
    ("model_play", Group::Models),
    ("model_motion_length", Group::Models),
    ("model_motion_ticks", Group::Models),
    ("model_motion_bones", Group::Models),
    ("mesh_create", Group::Models),
    ("mesh_delete", Group::Models),
    ("mesh_update", Group::Models),
    ("mesh_show", Group::Models),
    ("settings_get", Group::Settings),
    ("settings_text", Group::Settings),
    ("munny", Group::Save),
    ("munny_set", Group::Save),
    ("item_count", Group::Save),
    ("item_set", Group::Save),
    ("ability_slots", Group::Save),
    ("ability_slot_set", Group::Save),
    ("drive_gauge", Group::Save),
    ("drive_gauge_set", Group::Save),
    ("story_flag", Group::Save),
    ("story_flag_set", Group::Save),
    ("enemy_kind_count", Group::Spawn),
    ("enemy_kind_name", Group::Spawn),
    ("enemy_spawn", Group::Spawn),
    ("enemy_spawn_dummy", Group::Spawn),
    ("party_manage", Group::Party),
    ("party_count", Group::Party),
    ("party_member", Group::Party),
    ("party_row", Group::Party),
    ("party_place", Group::Party),
    ("party_place_friends", Group::Party),
    ("party_object_character", Group::Party),
    ("party_join", Group::Party),
    ("party_remove", Group::Party),
    ("party_out", Group::Party),
    ("party_call", Group::Party),
    ("model_pose", Group::Models),
    ("net_open", Group::Net),
    ("net_close", Group::Net),
    ("net_port", Group::Net),
    ("net_send", Group::Net),
    ("net_recv", Group::Net),
    ("net_local_ip", Group::Net),
    ("title_continue", Group::Session),
    ("travel", Group::Session),
    ("travel_world_map", Group::Session),
    ("debug_menu_allow", Group::Session),
    ("area_entrance", Group::Session),
    ("player_state", Group::Players),
    ("other_show", Group::Players),
    ("other_hide", Group::Players),
    ("other_pose", Group::Players),
    ("other_at", Group::Players),
    ("other_gauge", Group::Players),
    ("ship_state", Group::Players),
    ("other_ship", Group::Players),
    ("other_ship_hide", Group::Players),
    ("enemies_state", Group::Players),
    ("enemies_show", Group::Players),
    ("enemies_hide", Group::Players),
    ("players_seat", Group::Players),
    ("players_face", Group::Players),
    ("duel_set", Group::Players),
    ("duel_hits", Group::Players),
    ("duel_take", Group::Players),
    ("duel_tally", Group::Players),
    ("duel_refill", Group::Players),
    ("duel_speed", Group::Players),
    ("duel_effect", Group::Players),
    ("api_minor", Group::Core),
    ("game_version", Group::Core),
    ("pad_count", Group::Input),
    ("pad_state", Group::Input),
    ("pad_rumble", Group::Input),
    ("text_typed", Group::Input),
    ("hud_text_size", Group::Hud),
    ("sound_play_at", Group::Sound),
    ("enemy_state", Group::Enemies),
    ("lock_target", Group::Enemies),
    ("enemy_set_hp", Group::Spawn),
    ("enemy_move", Group::Spawn),
    ("enemy_remove", Group::Spawn),
    ("player_stats", Group::Save),
    ("equipment", Group::Save),
    ("drive_gauge_fill", Group::Save),
    ("settings_set", Group::Settings),
    ("settings_value", Group::Settings),
    ("effect_play", Group::Models),
    ("asset_count", Group::Core),
    ("asset_name", Group::Core),
    ("asset_size", Group::Core),
    ("asset_read", Group::Core),
    ("texture_load", Group::Hud),
    ("texture_asset", Group::Hud),
    ("sound_asset", Group::Sound),
    ("model_asset", Group::Models),
    ("model_asset_bounds", Group::Models),
    ("model_asset_show", Group::Models),
    ("model_asset_play", Group::Models),
    ("model_asset_pose", Group::Models),
    ("model_asset_motion_ticks", Group::Models),
    ("model_texture", Group::Models),
    ("model_asset_texture", Group::Models),
    ("font_asset", Group::Hud),
    ("hud_text_font", Group::Hud),
    ("hud_text_font_size", Group::Hud),
    ("music_play", Group::Sound),
    ("music_play_game", Group::Sound),
    ("music_stop", Group::Sound),
    ("music_pause", Group::Sound),
    ("game_music_hold", Group::Sound),
    ("hud_game_text", Group::Hud),
    ("hud_game_text_size", Group::Hud),
    ("hud_icon", Group::Hud),
    ("hud_pad_icon", Group::Hud),
    ("hud_pad_kind", Group::Hud),
    ("hud_clip", Group::Hud),
    ("hud_clip_clear", Group::Hud),
    ("item_icon", Group::Core),
    ("magic_level", Group::Save),
    ("magic_level_set", Group::Save),
    ("form_state", Group::Save),
    ("summon_state", Group::Save),
    ("party_stats", Group::Party),
    ("party_set_hp", Group::Party),
    ("party_set_mp", Group::Party),
    ("npc_count", Group::World),
    ("npc_state", Group::World),
    ("npc_name", Group::World),
    ("chest_count", Group::World),
    ("chest_state", Group::World),
    ("prize_count", Group::World),
    ("prize_state", Group::World),
    ("prize_drop", Group::Spawn),
    ("sound_follow", Group::Sound),
    ("sound_move", Group::Sound),
    ("touch_count", Group::Input),
    ("touch_state", Group::Input),
    ("players_version", Group::Players),
    ("talk_show", Group::Control),
    ("talk_choice", Group::Control),
    ("talk_close", Group::Control),
    ("info_show", Group::Hud),
    ("prompt_set", Group::Control),
    ("prompt_clear", Group::Control),
    ("enemy_attack_sphere", Group::Attack),
    ("save_data_size", Group::Cache),
    ("save_data_read", Group::Cache),
    ("save_data_write", Group::Cache),
    ("cutscene_play", Group::Session),
    ("cutscene_play_made", Group::Session),
    ("player_attack", Group::Control),
    ("player_cast", Group::Control),
    ("player_use_item", Group::Control),
    ("drive_change", Group::Control),
    ("deck_command_count", Group::Control),
    ("deck_command_get", Group::Control),
    ("deck_command", Group::Control),
    ("reaction_take", Group::Control),
    ("equip", Group::Save),
    ("damage_scale", Group::Attack),
    ("player_invulnerable", Group::Attack),
    ("enemy_invulnerable", Group::Attack),
    ("player_tune", Group::Control),
    ("ability_grant", Group::Control),
    ("field_speed", Group::Control),
    ("deck_rows", Group::Control),
    ("deck_attack", Group::Control),
    ("mission_state", Group::World),
    ("mission_name", Group::World),
    ("mission_start", Group::Session),
    ("mission_stop", Group::Session),
    ("shop_count", Group::World),
    ("shop_signal", Group::World),
    ("shop_goods", Group::World),
    ("shop_open", Group::Control),
    ("shop_stock", Group::Save),
    ("chest_bit", Group::World),
    ("world_state", Group::Save),
    ("world_state_set", Group::Save),
    ("menu_flag", Group::Save),
    ("menu_flag_set", Group::Save),
    ("chest_opened", Group::Save),
    ("chest_opened_set", Group::Save),
    ("puzzle_piece", Group::Save),
    ("puzzle_piece_set", Group::Save),
    ("synthesis_state", Group::Save),
    ("synthesis_stock", Group::Save),
    ("synthesis_stock_set", Group::Save),
    ("player_exp_add", Group::Save),
    ("form_level_set", Group::Save),
    ("summon_level_set", Group::Save),
    ("enemy_act_count", Group::Enemies),
    ("enemy_act_name", Group::Enemies),
    ("enemy_act", Group::Spawn),
    ("enemy_motion", Group::Spawn),
    ("enemy_freeze", Group::Spawn),
    ("enemy_target", Group::Spawn),
    ("exit_count", Group::World),
    ("exit_state", Group::World),
    ("room_fog_get", Group::World),
    ("room_light_get", Group::World),
    ("solid_box", Group::Room),
    ("solid_clear", Group::Room),
    ("exit_block", Group::Room),
    ("room_fog_set", Group::Room),
    ("room_fog_reset", Group::Room),
    ("room_tint", Group::Room),
    ("room_light_set", Group::Room),
    ("npc_hide", Group::Room),
    ("chest_hide", Group::Room),
    // Host API 1.19.
    ("language", Group::Core),
    ("volume_get", Group::Sound),
    ("sound_playing", Group::Sound),
    ("sound_voice_of", Group::Sound),
    ("music_stream", Group::Sound),
    ("screen_fade", Group::Hud),
    ("screen_flash", Group::Hud),
    ("camera_shake", Group::Camera),
    ("hud_clip_push", Group::Hud),
    ("hud_clip_pop", Group::Hud),
    ("hud_layer", Group::Hud),
    ("hud_screens", Group::Hud),
    ("hud_part_rect", Group::Hud),
    ("map_marker", Group::Hud),
    ("map_marker_clear", Group::Hud),
    ("model_shadows", Group::Models),
    ("model_asset_clip_count", Group::Models),
    ("model_asset_clip_ticks", Group::Models),
    ("model_asset_clip", Group::Models),
    ("effect_file", Group::Models),
    ("effect_asset", Group::Models),
    ("effect_file_state", Group::Models),
    ("effect_element", Group::Models),
    ("effect_start", Group::Models),
    ("effect_start_on", Group::Models),
    ("effect_move", Group::Models),
    ("effect_face", Group::Models),
    ("effect_scale", Group::Models),
    ("effect_colour", Group::Models),
    ("effect_stop", Group::Models),
    ("effect_alive", Group::Models),
    ("video_open", Group::Hud),
    ("video_open_game", Group::Hud),
    ("video_texture", Group::Hud),
    ("video_state", Group::Hud),
    ("video_close", Group::Hud),
    ("action_state", Group::Input),
    ("action_sticks", Group::Input),
    ("binding_inputs", Group::Input),
    ("clock_now", Group::Core),
    ("camp_entry", Group::Hud),
    ("camp_page_state", Group::Hud),
    ("camp_page_close", Group::Hud),
    ("other_body", Group::Players),
    ("players_fall_waits", Group::Players),
    ("net_vpn_ip", Group::Net),
    ("travel_program", Group::Session),
    ("area_programs", Group::Session),
    ("travel_cancel", Group::Session),
    ("story_on", Group::Session),
    ("steam_state", Group::Online),
    ("steam_name", Group::Online),
];

/// Enemies one mod may bring in a tick.
pub const SPAWNS: usize = 4;
/// `deck_party`: the most rows, bytes of a label or a row, and bytes of
/// all the rows.
pub const DECK_ROWS: usize = 128;
pub const DECK_TEXT: usize = 40;
pub const DECK_ROWS_BYTES: usize = DECK_ROWS * (DECK_TEXT + 1);
/// The most munny, of one item, Drive bars, and the ability slots (as the
/// game keeps them).
pub const MUNNY_MAX: i32 = 999_999;
pub const ITEM_MAX: i32 = 99;
pub const DRIVE_BARS: i32 = 9;
pub const ABILITY_SLOTS: usize = frame::ABILITY_SLOTS;

/// A change to the game's progress, accepted while the field runs.
#[cfg(feature = "runtime")]
fn save_op(c: &mut C<'_>, op: frame::SaveOp) -> i32 {
    let h = c.data_mut();
    let running = h.snapshot.field & frame::field::RUNNING != 0;
    if h.snapshot.save.is_none() || !running {
        return ERR_NONE;
    }
    if h.req.save.len() >= 256 {
        return ERR_LIMIT;
    }
    h.req.save.push(op);
    0
}

#[cfg(feature = "runtime")]
fn link_save(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    let m = "kh2";
    linker.func_wrap(m, "munny", |c: C<'_>| {
        match c.data().snapshot.save.as_ref().and_then(|s| s.munny) {
            Some(n) => n.min(i32::MAX as u32) as i32,
            None => ERR_NONE,
        }
    })?;
    linker.func_wrap(m, "munny_set", |mut c: C<'_>, n: i32| {
        let has = c
            .data()
            .snapshot
            .save
            .as_ref()
            .is_some_and(|s| s.munny.is_some());
        if !has {
            return ERR_NONE;
        }
        save_op(&mut c, frame::SaveOp::Munny(n.clamp(0, MUNNY_MAX) as u32))
    })?;
    linker.func_wrap(m, "item_count", |c: C<'_>, id: i32| {
        let Ok(id) = u16::try_from(id) else {
            return ERR_ARG;
        };
        match c.data().snapshot.save.as_ref() {
            Some(s) => s.items.get(&id).copied().unwrap_or(0) as i32,
            None => ERR_NONE,
        }
    })?;
    linker.func_wrap(m, "item_set", |mut c: C<'_>, id: i32, count: i32| {
        let (Ok(id), true) = (u16::try_from(id), id > 0) else {
            return ERR_ARG;
        };
        save_op(
            &mut c,
            frame::SaveOp::Item(id, count.clamp(0, ITEM_MAX) as u8),
        )
    })?;
    linker.func_wrap(
        m,
        "ability_slots",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(slots) = c.data().snapshot.save.as_ref().map(|s| s.abilities.clone()) else {
                return Ok(ERR_NONE);
            };
            let n = slots.len().min(cap.max(0) as usize);
            let bytes: Vec<u8> = slots[..n].iter().flat_map(|v| v.to_le_bytes()).collect();
            write_bytes(&mut c, out, &bytes, "ability_slots")?;
            Ok(n as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "ability_slot_set",
        |mut c: C<'_>, index: i32, value: i32| {
            let (Ok(index), Ok(value)) = (u8::try_from(index), u16::try_from(value)) else {
                return ERR_ARG;
            };
            if index as usize >= ABILITY_SLOTS {
                return ERR_ARG;
            }
            save_op(&mut c, frame::SaveOp::AbilitySlot(index, value))
        },
    )?;
    linker.func_wrap(m, "drive_gauge", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some(d) = c.data().snapshot.save.as_ref().map(|s| s.drive) else {
            return Ok(ERR_NONE);
        };
        let bytes: Vec<u8> = d.iter().flat_map(|v| (*v as i32).to_le_bytes()).collect();
        write_bytes(&mut c, out, &bytes, "drive_gauge")?;
        Ok(1)
    })?;
    linker.func_wrap(
        m,
        "drive_gauge_set",
        |mut c: C<'_>, level: i32, max: i32| {
            if !(0..=DRIVE_BARS).contains(&max) || !(0..=max).contains(&level) {
                return ERR_ARG;
            }
            save_op(&mut c, frame::SaveOp::Drive(level as u8, max as u8))
        },
    )?;
    linker.func_wrap(m, "story_flag", |c: C<'_>, flag: i32| {
        let Ok(flag) = u32::try_from(flag) else {
            return ERR_ARG;
        };
        match c
            .data()
            .snapshot
            .save
            .as_ref()
            .and_then(|s| s.story_flag(flag))
        {
            Some(on) => on as i32,
            None => ERR_NONE,
        }
    })?;
    linker.func_wrap(m, "story_flag_set", |mut c: C<'_>, flag: i32, on: i32| {
        let Ok(flag) = u32::try_from(flag) else {
            return ERR_ARG;
        };
        let has = c
            .data()
            .snapshot
            .save
            .as_ref()
            .is_some_and(|s| s.story_flag(flag).is_some());
        if !has {
            return ERR_NONE;
        }
        save_op(&mut c, frame::SaveOp::StoryFlag(flag, on != 0))
    })?;
    Ok(())
}

/// `count` mesh vertices from the mod's memory; None when one is not finite.
#[cfg(feature = "runtime")]
fn mesh_vertices(
    c: &mut C<'_>,
    ptr: i32,
    count: usize,
    what: &str,
) -> Result<Option<Vec<frame::MeshVertex>>> {
    let b = read_bytes(c, ptr, (count * MESH_VERTEX) as i32, what)?;
    let verts: Vec<frame::MeshVertex> = b
        .as_chunks::<MESH_VERTEX>()
        .0
        .iter()
        .map(|v| frame::MeshVertex {
            position: [f32_at(v, 0), f32_at(v, 4), f32_at(v, 8)],
            normal: [f32_at(v, 12), f32_at(v, 16), f32_at(v, 20)],
            uv: [f32_at(v, 24), f32_at(v, 28)],
            rgba: u32::from_le_bytes([v[32], v[33], v[34], v[35]]),
        })
        .collect();
    let finite = verts.iter().all(|v| {
        v.position
            .iter()
            .chain(&v.normal)
            .chain(&v.uv)
            .all(|f| f.is_finite())
    });
    Ok(finite.then_some(verts))
}

pub fn group_of(name: &str) -> Option<Group> {
    FUNCTIONS.iter().find(|(n, _)| *n == name).map(|(_, g)| *g)
}

/// The functions added after host API 1.0, with the minor version each
/// came in (docs/modding/compatibility.md). A function not listed has been
/// there since 1.0. A function is never taken out of `FUNCTIONS` or given
/// other arguments within a major version: a change is a new function
/// under a new name.
pub const ADDED: &[(&str, u32)] = &[
    ("attack_sphere", 1),
    ("model_show", 1),
    ("model_bounds", 1),
    ("player_weapon_model", 1),
    ("player_hide_weapon", 1),
    ("hud_hide", 1),
    ("settings_get", 1),
    ("settings_text", 1),
    ("mouse_delta", 1),
    ("mouse_capture", 1),
    ("mesh_create", 2),
    ("mesh_delete", 2),
    ("mesh_update", 2),
    ("mesh_show", 2),
    ("sound_game", 3),
    ("sound_game_name", 3),
    ("mouse_position", 3),
    ("mouse_wheel", 3),
    ("model_play", 3),
    ("model_motion_length", 3),
    ("model_motion_ticks", 12),
    ("model_motion_bones", 12),
    ("sound_game_id", 12),
    ("sound_voice", 12),
    ("sound_load", 3),
    ("screen", 3),
    ("title_release", 5),
    ("item_name", 3),
    ("item_find", 3),
    ("item_kind", 3),
    ("munny", 3),
    ("munny_set", 3),
    ("item_count", 3),
    ("item_set", 3),
    ("ability_slots", 3),
    ("ability_slot_set", 3),
    ("drive_gauge", 3),
    ("drive_gauge_set", 3),
    ("story_flag", 3),
    ("story_flag_set", 3),
    ("enemy_kind_count", 3),
    ("enemy_kind_name", 3),
    ("enemy_spawn", 3),
    ("party_manage", 4),
    ("party_count", 4),
    ("party_member", 4),
    ("party_row", 4),
    ("party_place", 4),
    ("party_place_friends", 4),
    ("party_object_character", 4),
    ("party_join", 4),
    ("party_remove", 4),
    ("party_out", 4),
    ("party_call", 4),
    ("model_pose", 6),
    ("net_open", 6),
    ("net_close", 6),
    ("net_port", 6),
    ("net_send", 6),
    ("net_recv", 6),
    ("net_local_ip", 6),
    ("title_continue", 6),
    ("travel", 6),
    ("travel_world_map", 6),
    ("debug_menu_allow", 6),
    ("area_entrance", 7),
    ("player_state", 7),
    ("other_show", 7),
    ("other_hide", 7),
    ("deck_party", 10),
    ("other_pose", 10),
    ("other_at", 7),
    ("other_gauge", 7),
    ("ship_state", 7),
    ("other_ship", 7),
    ("other_ship_hide", 7),
    ("enemies_state", 7),
    ("enemies_show", 7),
    ("enemies_hide", 7),
    ("players_seat", 7),
    ("players_face", 7),
    ("enemy_spawn_dummy", 8),
    ("world_find", 8),
    ("duel_set", 9),
    ("duel_hits", 9),
    ("duel_take", 9),
    ("duel_tally", 9),
    ("duel_refill", 9),
    ("duel_speed", 11),
    ("duel_effect", 11),
    ("api_minor", 13),
    ("game_version", 13),
    ("pad_count", 13),
    ("pad_state", 13),
    ("pad_rumble", 13),
    ("text_typed", 13),
    ("hud_text_size", 13),
    ("sound_play_at", 13),
    ("enemy_state", 13),
    ("lock_target", 13),
    ("enemy_set_hp", 13),
    ("enemy_move", 13),
    ("enemy_remove", 13),
    ("player_stats", 13),
    ("equipment", 13),
    ("drive_gauge_fill", 13),
    ("settings_set", 13),
    ("settings_value", 13),
    ("effect_play", 13),
    ("asset_count", 13),
    ("asset_name", 13),
    ("asset_size", 13),
    ("asset_read", 13),
    ("texture_load", 13),
    ("texture_asset", 13),
    ("sound_asset", 13),
    ("model_asset", 14),
    ("model_asset_bounds", 14),
    ("model_asset_show", 14),
    ("model_asset_play", 14),
    ("model_asset_pose", 14),
    ("model_asset_motion_ticks", 14),
    ("model_texture", 14),
    ("model_asset_texture", 14),
    ("font_asset", 14),
    ("hud_text_font", 14),
    ("hud_text_font_size", 14),
    ("music_play", 14),
    ("music_play_game", 14),
    ("music_stop", 14),
    ("music_pause", 14),
    ("game_music_hold", 14),
    ("hud_game_text", 14),
    ("hud_game_text_size", 14),
    ("hud_icon", 14),
    ("hud_pad_icon", 14),
    ("hud_pad_kind", 14),
    ("hud_clip", 14),
    ("hud_clip_clear", 14),
    ("item_icon", 14),
    ("magic_level", 14),
    ("magic_level_set", 14),
    ("form_state", 14),
    ("summon_state", 14),
    ("party_stats", 14),
    ("party_set_hp", 14),
    ("party_set_mp", 14),
    ("npc_count", 14),
    ("npc_state", 14),
    ("npc_name", 14),
    ("chest_count", 14),
    ("chest_state", 14),
    ("prize_count", 14),
    ("prize_state", 14),
    ("prize_drop", 14),
    ("sound_follow", 14),
    ("sound_move", 14),
    ("touch_count", 14),
    ("touch_state", 14),
    ("players_version", 14),
    ("talk_show", 15),
    ("talk_choice", 15),
    ("talk_close", 15),
    ("info_show", 15),
    ("prompt_set", 15),
    ("prompt_clear", 15),
    ("enemy_attack_sphere", 15),
    ("save_data_size", 15),
    ("save_data_read", 15),
    ("save_data_write", 15),
    ("cutscene_play", 15),
    ("cutscene_play_made", 15),
    ("player_attack", 16),
    ("player_cast", 16),
    ("player_use_item", 16),
    ("drive_change", 16),
    ("deck_command_count", 16),
    ("deck_command_get", 16),
    ("deck_command", 16),
    ("reaction_take", 16),
    ("equip", 16),
    ("damage_scale", 16),
    ("player_invulnerable", 16),
    ("enemy_invulnerable", 16),
    ("player_tune", 16),
    ("ability_grant", 16),
    ("field_speed", 16),
    ("deck_rows", 16),
    ("deck_attack", 16),
    ("mission_state", 17),
    ("mission_name", 17),
    ("mission_start", 17),
    ("mission_stop", 17),
    ("shop_count", 17),
    ("shop_signal", 17),
    ("shop_goods", 17),
    ("shop_open", 17),
    ("shop_stock", 17),
    ("chest_bit", 17),
    ("world_state", 17),
    ("world_state_set", 17),
    ("menu_flag", 17),
    ("menu_flag_set", 17),
    ("chest_opened", 17),
    ("chest_opened_set", 17),
    ("puzzle_piece", 17),
    ("puzzle_piece_set", 17),
    ("synthesis_state", 17),
    ("synthesis_stock", 17),
    ("synthesis_stock_set", 17),
    ("player_exp_add", 17),
    ("form_level_set", 17),
    ("summon_level_set", 17),
    ("enemy_act_count", 18),
    ("enemy_act_name", 18),
    ("enemy_act", 18),
    ("enemy_motion", 18),
    ("enemy_freeze", 18),
    ("enemy_target", 18),
    ("exit_count", 18),
    ("exit_state", 18),
    ("room_fog_get", 18),
    ("room_light_get", 18),
    ("solid_box", 18),
    ("solid_clear", 18),
    ("exit_block", 18),
    ("room_fog_set", 18),
    ("room_fog_reset", 18),
    ("room_tint", 18),
    ("room_light_set", 18),
    ("npc_hide", 18),
    ("chest_hide", 18),
    ("language", 19),
    ("volume_get", 19),
    ("sound_playing", 19),
    ("sound_voice_of", 19),
    ("music_stream", 19),
    ("screen_fade", 19),
    ("screen_flash", 19),
    ("camera_shake", 19),
    ("hud_clip_push", 19),
    ("hud_clip_pop", 19),
    ("hud_layer", 19),
    ("hud_screens", 19),
    ("hud_part_rect", 19),
    ("map_marker", 19),
    ("map_marker_clear", 19),
    ("model_shadows", 19),
    ("model_asset_clip_count", 19),
    ("model_asset_clip_ticks", 19),
    ("model_asset_clip", 19),
    ("effect_file", 19),
    ("effect_asset", 19),
    ("effect_file_state", 19),
    ("effect_element", 19),
    ("effect_start", 19),
    ("effect_start_on", 19),
    ("effect_move", 19),
    ("effect_face", 19),
    ("effect_scale", 19),
    ("effect_colour", 19),
    ("effect_stop", 19),
    ("effect_alive", 19),
    ("video_open", 19),
    ("video_open_game", 19),
    ("video_texture", 19),
    ("video_state", 19),
    ("video_close", 19),
    ("action_state", 20),
    ("action_sticks", 20),
    ("binding_inputs", 20),
    ("clock_now", 20),
    ("camp_entry", 20),
    ("camp_page_state", 20),
    ("camp_page_close", 20),
    ("other_body", 20),
    ("players_fall_waits", 21),
    ("net_vpn_ip", 21),
    ("travel_program", 21),
    ("area_programs", 21),
    ("travel_cancel", 21),
    ("story_on", 21),
    ("steam_state", 22),
    ("steam_name", 22),
];

/// `sound_game_id`: ids past this are no sound (the banks are numbered
/// below 1000, each with fewer than 1000 sounds).
pub const GAME_SOUND_IDS: u32 = 1_000_000;

/// A game sound for this mod's voice list; ERR_ARG for a gain, pitch or
/// pan that is not a number.
#[cfg(feature = "runtime")]
fn play_game_sound(c: &mut C<'_>, sound: u32, gain: f32, pitch: f32, pan: f32) -> i32 {
    if ![gain, pitch, pan].iter().all(|v| v.is_finite()) {
        return ERR_ARG;
    }
    let h = c.data_mut();
    h.next_voice = h.next_voice.wrapping_add(1).max(1);
    let voice = h.next_voice;
    h.req.sounds.push(SoundOp::Game {
        sound,
        voice,
        gain: gain.clamp(0., 4.),
        pitch: pitch.clamp(0.125, 8.),
        pan: pan.clamp(-1., 1.),
    });
    voice as i32
}

/// A motion's length for `model_motion_length` / `model_motion_ticks`:
/// ticks, 0 while it is read (asked for), ERR_MISSING for none.
#[cfg(feature = "runtime")]
fn motion_ticks(c: &mut C<'_>, key: (String, String)) -> i32 {
    match c.data().snapshot.motions.get(&key) {
        Some(Some(f)) => f.frames.len().min(i32::MAX as usize) as i32,
        Some(None) => ERR_MISSING,
        None => {
            want_motion(c, key);
            0
        }
    }
}

#[cfg(feature = "runtime")]
fn want_motion(c: &mut C<'_>, key: (String, String)) {
    let req = &mut c.data_mut().req;
    if req.motion_loads.len() < MODELS && !req.motion_loads.contains(&key) {
        req.motion_loads.push(key);
    }
}

/// A motion name a mod gives (`frame::motion_name`); None when it is not
/// one.
#[cfg(feature = "runtime")]
fn read_motion_name(c: &mut C<'_>, ptr: i32, len: i32, what: &str) -> Result<Option<String>> {
    if !(1..=frame::MOTION_NAME as i32).contains(&len) {
        return Ok(None);
    }
    let bytes = read_bytes(c, ptr, len, what)?;
    Ok(frame::motion_name(&bytes))
}

/// The game's own sounds a mod may play by name (`sound_game`): the system
/// bank's (se000) sounds the field and its menus play, by their se000
/// number (the field's sound requests, `room_sound`). Names only ever join
/// this list; one never changes its sound.
pub const GAME_SOUNDS: &[(&str, u32)] = &[
    ("cursor", 1),
    ("decide", 2),
    ("menu_open", 3),
    ("menu_close", 4),
    ("cannot", 5),
    ("lock_on", 7),
    ("lock_off", 8),
    ("low_hp", 9),
    ("window", 10),
    ("camp_open", 11),
    ("deck_swap", 20),
    ("chest_open", 22),
    ("tutorial_page", 24),
    ("save_point", 29),
    ("info_bar", 34),
    ("item_used", 37),
    // 1.9: the duel's (KH: Connected's match cues): the countdown's beep,
    // the draw's and the loss's stingers, the win's fanfare.
    ("timer_beep", 43),
    ("minigame_end", 44),
    ("game_over", 19),
    ("cup_won", 53),
    // 1.9: the cups' bank (se007), read while a duel is on: the match's
    // start and a new round's.
    ("cup_start", 7013),
    ("cup_round", 7016),
];

/// The host API version `name` came in; None for a function the host has
/// not got.
pub fn since(name: &str) -> Option<crate::ApiVersion> {
    group_of(name)?;
    let minor = ADDED
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(0, |(_, minor)| *minor);
    Some(crate::ApiVersion::new(crate::HOST_API.major, minor))
}

/// `tick_budget`: the longest one tick may ask for, and how many ticks
/// apart two asks must be.
pub const LONG_TICK_MS: u64 = 5000;
pub const LONG_TICK_EVERY: u64 = 60;

/// Per-tick and per-mod caps (the design doc's table).
pub const HUD_VERTICES: usize = 20_000;
pub const HUD_TEXTS: usize = 200;
pub const TEXT_CHARS: usize = 500;
pub const TEXTURES: usize = 64;
pub const TEXTURE_SIDE: u32 = 2048;
pub const SOUNDS: usize = 256;
pub const SOUND_SAMPLES: usize = 64 << 20;
/// The largest file `sound_load` decodes (64 MiB).
pub const SOUND_FILE: usize = 64 << 20;
pub const BINDINGS: usize = 64;
pub const LOG_PER_SECOND: u32 = 200;
pub const LOG_CHARS: usize = 1000;
/// Stream buffer: one second of 48 kHz stereo.
pub const STREAM_FRAMES: usize = 48_000;
/// The most bytes one cache or needs call moves.
pub const IO_CHUNK: usize = 64 << 20;
/// Attack volumes one mod may put in one tick, and their largest size.
pub const ATTACKS: usize = 16;
pub const ATTACK_SIZE: f32 = 5000.;
/// `model_play` flags: 1 loops the motion, 2 lights the model by the
/// area's light (1.3). The highest motion slot a set may hold.
pub const MODEL_LOOP: i32 = 1;
pub const MODEL_LIT: i32 = 2;
pub const MOTION_SLOTS: i32 = frame::MOTION_SLOT_LIMIT as i32;
/// Models one mod may show in one tick, and the longest name.
pub const MODELS: usize = 4;
pub const MODEL_NAME: usize = 32;
/// A mod's own meshes: how many it may hold, the most vertices and indices
/// of one and of all together, and how many it may draw in one tick.
pub const MESHES: usize = 32;
pub const MESH_VERTICES: usize = 65_536;
pub const MESH_INDICES: usize = 262_144;
pub const MESH_VERTICES_ALL: usize = 400_000;
pub const MESH_DRAWS: usize = 32;
/// `mesh_show` flags: 1 in front of the room (1.2), 2 lit by the area's
/// light as the game's characters are (1.3).
pub const MESH_LIT: i32 = 2;
const MESH_FLAGS: i32 = 1 | MESH_LIT;
/// The bytes of one mesh vertex: position, normal, texture position (8
/// f32) and its colour.
pub const MESH_VERTEX: usize = 36;
/// The longest `"<page>.<option>"` a settings call reads.
pub const SETTING_ADDR: usize = 2 * crate::settings::ID_LEN + 1;

/// A settings call's `"<page>.<option>"`; None when it cannot be one.
#[cfg(feature = "runtime")]
fn read_setting_addr(c: &mut C<'_>, ptr: i32, len: i32) -> Result<Option<String>> {
    if !(3..=SETTING_ADDR as i32).contains(&len) {
        return Ok(None);
    }
    let bytes = read_bytes(c, ptr, len, "settings")?;
    Ok(String::from_utf8(bytes).ok())
}

/// A model name: 1 to `MODEL_NAME` of A-Z, a-z, 0-9 and _.
fn model_name(bytes: &[u8]) -> Option<String> {
    (!bytes.is_empty()
        && bytes.len() <= MODEL_NAME
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_'))
    .then(|| String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(feature = "runtime")]
fn read_model_name(c: &mut C<'_>, ptr: i32, len: i32, what: &str) -> Result<Option<String>> {
    if !(1..=MODEL_NAME as i32).contains(&len) {
        return Ok(None);
    }
    let bytes = read_bytes(c, ptr, len, what)?;
    Ok(model_name(&bytes))
}

#[cfg(feature = "runtime")]
type C<'a> = Caller<'a, Host>;

#[cfg(feature = "runtime")]
fn memory(c: &mut C<'_>) -> Result<Memory> {
    match c.get_export("memory").and_then(|e| e.into_memory()) {
        Some(m) => Ok(m),
        None => bail!("the mod exports no memory"),
    }
}

#[cfg(feature = "runtime")]
fn span(ptr: i32, len: i32, size: usize, what: &str) -> Result<std::ops::Range<usize>> {
    let (p, l) = (ptr as u32 as usize, len as u32 as usize);
    if len < 0 || p.checked_add(l).is_none_or(|end| end > size) {
        bail!("{what}: pointer {p} and length {l} are outside the mod's memory ({size} bytes)");
    }
    Ok(p..p + l)
}

#[cfg(feature = "runtime")]
fn read_bytes(c: &mut C<'_>, ptr: i32, len: i32, what: &str) -> Result<Vec<u8>> {
    let m = memory(c)?;
    let data = m.data(&*c);
    Ok(data[span(ptr, len, data.len(), what)?].to_vec())
}

#[cfg(feature = "runtime")]
fn read_str(c: &mut C<'_>, ptr: i32, len: i32, what: &str) -> Result<String> {
    let bytes = read_bytes(c, ptr, len, what)?;
    match String::from_utf8(bytes) {
        Ok(s) => Ok(s),
        Err(_) => bail!("{what}: the text is not UTF-8"),
    }
}

/// Text of at most `most` bytes: a longer one is cut there, back to the
/// end of a whole character, so a cut never lands inside one (a text cut
/// by the host never traps; text that is not UTF-8 still does).
#[cfg(feature = "runtime")]
fn read_text(c: &mut C<'_>, ptr: i32, len: i32, most: usize, what: &str) -> Result<String> {
    let cut = len > 0 && len as usize > most;
    let mut bytes = read_bytes(c, ptr, len.min(most as i32), what)?;
    if cut
        && let Err(e) = std::str::from_utf8(&bytes)
        && e.error_len().is_none()
    {
        bytes.truncate(e.valid_up_to());
    }
    match String::from_utf8(bytes) {
        Ok(s) => Ok(s),
        Err(_) => bail!("{what}: the text is not UTF-8"),
    }
}

#[cfg(feature = "runtime")]
fn write_bytes(c: &mut C<'_>, ptr: i32, bytes: &[u8], what: &str) -> Result<()> {
    let m = memory(c)?;
    let data = m.data_mut(&mut *c);
    let r = span(ptr, bytes.len() as i32, data.len(), what)?;
    data[r].copy_from_slice(bytes);
    Ok(())
}

fn f32s(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[cfg(feature = "runtime")]
fn write_f32s(c: &mut C<'_>, ptr: i32, values: &[f32], what: &str) -> Result<()> {
    write_bytes(c, ptr, &f32s(values), what)
}

fn f32_at(b: &[u8], i: usize) -> f32 {
    f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// A binding's two inputs as the player has them (host API 1.20): each
/// 0 for none, a key's code (1 to 93) or `settings::PAD` + a pad button.
#[cfg(feature = "runtime")]
fn bind_inputs(h: &Host, handle: usize) -> Option<[i32; 2]> {
    let (_, key, button) = h.bindings.get(handle)?;
    let coded = [
        key.or(button.map(|b| crate::settings::PAD + b))
            .unwrap_or(0),
        match (key, button) {
            (Some(_), Some(b)) => crate::settings::PAD + b,
            _ => 0,
        },
    ];
    let &(page, row) = h.bind_rows.get(handle)?;
    let Ok(v) = h.settings.lock() else {
        return Some(coded);
    };
    Some([
        v.value(page, row).unwrap_or(coded[0]),
        v.value(page, row + 1).unwrap_or(coded[1]),
    ])
}

fn flag(b: bool) -> i32 {
    b as i32
}

/// A slice of matrices out to the mod: how many were written.
#[cfg(feature = "runtime")]
fn write_mats(
    c: &mut C<'_>,
    out: i32,
    first: i32,
    count: i32,
    mats: &[[f32; 16]],
    what: &str,
) -> Result<i32> {
    if first < 0 || count < 0 {
        return Ok(ERR_ARG);
    }
    let from = (first as usize).min(mats.len());
    let to = (from + count as usize).min(mats.len());
    let flat: Vec<f32> = mats[from..to].iter().flatten().copied().collect();
    write_f32s(c, out, &flat, what)?;
    Ok((to - from) as i32)
}

#[cfg(feature = "runtime")]
pub fn link(linker: &mut Linker<Host>) -> Result<()> {
    let m = "kh2";
    // Core.
    linker.func_wrap(m, "api_version", |_: C<'_>| crate::API_VERSION as i32)?;
    linker.func_wrap(
        m,
        "log",
        |mut c: C<'_>, level: i32, ptr: i32, len: i32| -> Result<()> {
            let text = read_text(&mut c, ptr, len, LOG_CHARS * 4, "log")?;
            c.data_mut().log(level, &text);
            Ok(())
        },
    )?;
    linker.func_wrap(m, "tick_count", |c: C<'_>| c.data().snapshot.tick as i64)?;
    linker.func_wrap(m, "field_state", |c: C<'_>| c.data().snapshot.field as i32)?;
    linker.func_wrap(m, "screen", |c: C<'_>| c.data().snapshot.screen as i32)?;
    // The game's item (and ability) names, from the install's own text.
    linker.func_wrap(
        m,
        "item_name",
        |mut c: C<'_>, id: i32, out: i32, cap: i32| -> Result<i32> {
            let names = c.data().snapshot.item_names.clone();
            if names.is_empty() {
                return Ok(ERR_NONE);
            }
            let Some(item) = u16::try_from(id)
                .ok()
                .and_then(|id| names.iter().find(|i| i.id == id))
            else {
                return Ok(ERR_MISSING);
            };
            let n = item.name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &item.name.as_bytes()[..n], "item_name")?;
            Ok(item.name.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "item_find",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            if !(1..=64).contains(&len) {
                return Ok(ERR_ARG);
            }
            let want = String::from_utf8_lossy(&read_bytes(&mut c, ptr, len, "item_find")?)
                .trim()
                .to_lowercase();
            let names = &c.data().snapshot.item_names;
            if names.is_empty() {
                return Ok(ERR_NONE);
            }
            // The last of a name: the table's dummies come first.
            Ok(names
                .iter()
                .rev()
                .find(|i| i.name.to_lowercase() == want)
                .map_or(ERR_MISSING, |i| i.id as i32))
        },
    )?;
    linker.func_wrap(m, "item_kind", |c: C<'_>, id: i32| {
        let names = &c.data().snapshot.item_names;
        if names.is_empty() {
            return ERR_NONE;
        }
        u16::try_from(id)
            .ok()
            .and_then(|id| names.iter().find(|i| i.id == id))
            .map_or(ERR_MISSING, |i| i.kind as i32)
    })?;
    linker.func_wrap(m, "event_next", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some(e) = c.data_mut().events.pop_front() else {
            return Ok(0);
        };
        let mut b = Vec::with_capacity(32);
        for v in [e.kind as i32, e.a, e.b, e.c] {
            b.extend(v.to_le_bytes());
        }
        b.extend(f32s(&[e.x, e.y, e.z, e.w]));
        write_bytes(&mut c, out, &b, "event_next")?;
        Ok(1)
    })?;
    linker.func_wrap(m, "random_seed", |c: C<'_>| c.data().seed as i64)?;
    linker.func_wrap(m, "tick_budget", |mut c: C<'_>, ms: i32| -> i32 {
        let h = c.data_mut();
        let most = (h.init_ms).min(LONG_TICK_MS);
        let tick = h.snapshot.tick;
        if ms < 1 || ms as u64 > most {
            return ERR_ARG;
        }
        if h.long_tick_at.is_some_and(|at| tick < at + LONG_TICK_EVERY) {
            return ERR_LIMIT;
        }
        h.long_tick_at = Some(tick);
        h.next_budget = Some(ms as u32);
        0
    })?;

    // Input.
    linker.func_wrap(m, "key_down", |c: C<'_>, k: i32| {
        flag(c.data().snapshot.key(k).0)
    })?;
    linker.func_wrap(m, "key_pressed", |c: C<'_>, k: i32| {
        flag(c.data().snapshot.key(k).1)
    })?;
    linker.func_wrap(m, "key_released", |c: C<'_>, k: i32| {
        flag(c.data().snapshot.key(k).2)
    })?;
    linker.func_wrap(m, "pad_connected", |c: C<'_>| {
        flag(c.data().snapshot.pad.connected)
    })?;
    linker.func_wrap(m, "pad_down", |c: C<'_>, b: i32| {
        flag(c.data().snapshot.button(b).0)
    })?;
    linker.func_wrap(m, "pad_pressed", |c: C<'_>, b: i32| {
        flag(c.data().snapshot.button(b).1)
    })?;
    linker.func_wrap(m, "pad_released", |c: C<'_>, b: i32| {
        flag(c.data().snapshot.button(b).2)
    })?;
    linker.func_wrap(m, "pad_axis", |c: C<'_>, a: i32| {
        usize::try_from(a)
            .ok()
            .and_then(|a| c.data().snapshot.pad.axes.get(a).copied())
            .unwrap_or(0.)
    })?;
    linker.func_wrap(
        m,
        "bind",
        |mut c: C<'_>, ptr: i32, len: i32, key: i32, button: i32| -> Result<i32> {
            let name = read_text(&mut c, ptr, len, 256, "bind")?;
            let h = c.data_mut();
            if h.bindings.len() >= BINDINGS {
                return Ok(ERR_LIMIT);
            }
            let key = Some(key).filter(|k| (1..frame::KEYS.len() as i32).contains(k));
            let button = Some(button).filter(|b| (0..frame::BUTTONS.len() as i32).contains(b));
            let name: String = name.chars().take(40).collect();
            // Host API 1.20: the player can change both in the camp menu
            // (two rows on a "Controls" page), and what was chosen there
            // is what the binding reads.
            let first = key
                .or(button.map(|b| crate::settings::PAD + b))
                .unwrap_or(0);
            let second = match (key, button) {
                (Some(_), Some(b)) => crate::settings::PAD + b,
                _ => 0,
            };
            let rows = match h.settings.lock() {
                Ok(mut v) => v.add_bind(&name, first, second),
                Err(_) => (usize::MAX, 0),
            };
            h.bind_rows.push(rows);
            h.bindings.push((name, key, button));
            Ok(h.bindings.len() as i32 - 1)
        },
    )?;
    let binding = |c: &C<'_>, h: i32| -> (bool, bool) {
        let host = c.data();
        let Some(inputs) = usize::try_from(h).ok().and_then(|h| bind_inputs(host, h)) else {
            return (false, false);
        };
        let s = &host.snapshot;
        let read = |v: i32| match v {
            1..=93 => s.key(v),
            _ if (crate::settings::PAD..crate::settings::PAD + 16).contains(&v) => {
                s.button(v - crate::settings::PAD)
            }
            _ => (false, false, false),
        };
        let (a, b) = (read(inputs[0]), read(inputs[1]));
        (a.0 || b.0, a.1 || b.1)
    };
    linker.func_wrap(m, "binding_down", move |c: C<'_>, h: i32| {
        flag(binding(&c, h).0)
    })?;
    linker.func_wrap(m, "binding_pressed", move |c: C<'_>, h: i32| {
        flag(binding(&c, h).1)
    })?;

    linker.func_wrap(m, "mouse_delta", |mut c: C<'_>, out: i32| -> Result<i32> {
        let d = c.data().snapshot.mouse;
        write_f32s(&mut c, out, &d, "mouse_delta")?;
        Ok(1)
    })?;
    linker.func_wrap(m, "mouse_capture", |mut c: C<'_>, on: i32| {
        c.data_mut().req.capture_mouse = on != 0;
    })?;
    linker.func_wrap(m, "title_release", |mut c: C<'_>| {
        c.data_mut().req.title_release = true;
    })?;
    linker.func_wrap(
        m,
        "mouse_position",
        |mut c: C<'_>, out: i32| -> Result<i32> {
            let Some(p) = c.data().snapshot.pointer else {
                return Ok(0);
            };
            write_f32s(&mut c, out, &p, "mouse_position")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "mouse_wheel", |c: C<'_>| c.data().snapshot.wheel)?;

    // Player.
    linker.func_wrap(m, "player_present", |c: C<'_>| {
        flag(c.data().snapshot.player.is_some())
    })?;
    linker.func_wrap(
        m,
        "player_position",
        |mut c: C<'_>, out: i32| -> Result<i32> {
            let Some(p) = c.data().snapshot.player.as_ref().map(|p| p.position) else {
                return Ok(0);
            };
            write_f32s(&mut c, out, &p, "player_position")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "player_yaw", |c: C<'_>| {
        c.data().snapshot.player.as_ref().map_or(0., |p| p.yaw)
    })?;
    linker.func_wrap(
        m,
        "player_velocity",
        |mut c: C<'_>, out: i32| -> Result<i32> {
            let Some(v) = c.data().snapshot.player.as_ref().map(|p| p.velocity) else {
                return Ok(0);
            };
            write_f32s(&mut c, out, &v, "player_velocity")?;
            Ok(1)
        },
    )?;
    fn player_i32(c: &C<'_>, f: impl Fn(&frame::Player) -> i32) -> i32 {
        c.data().snapshot.player.as_ref().map_or(ERR_NONE, f)
    }
    linker.func_wrap(m, "player_grounded", |c: C<'_>| {
        player_i32(&c, |p| flag(p.grounded))
    })?;
    linker.func_wrap(m, "player_hp", |c: C<'_>| player_i32(&c, |p| p.hp))?;
    linker.func_wrap(m, "player_max_hp", |c: C<'_>| player_i32(&c, |p| p.max_hp))?;
    linker.func_wrap(m, "player_mp", |c: C<'_>| player_i32(&c, |p| p.mp))?;
    linker.func_wrap(m, "player_max_mp", |c: C<'_>| player_i32(&c, |p| p.max_mp))?;
    linker.func_wrap(m, "player_level", |c: C<'_>| player_i32(&c, |p| p.level))?;
    linker.func_wrap(m, "player_action", |c: C<'_>| player_i32(&c, |p| p.action))?;
    linker.func_wrap(m, "player_action_detail", |c: C<'_>| {
        player_i32(&c, |p| p.action_detail)
    })?;
    linker.func_wrap(
        m,
        "player_action_name",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(name) = c
                .data()
                .snapshot
                .player
                .as_ref()
                .map(|p| p.action_name.clone())
            else {
                return Ok(ERR_NONE);
            };
            let n = name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &name.as_bytes()[..n], "player_action_name")?;
            Ok(name.len() as i32)
        },
    )?;
    linker.func_wrap(m, "player_root", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some(r) = c.data().snapshot.player.as_ref().map(|p| p.root) else {
            return Ok(0);
        };
        write_f32s(&mut c, out, &r, "player_root")?;
        Ok(1)
    })?;
    linker.func_wrap(m, "player_bone_count", |c: C<'_>| {
        player_i32(&c, |p| p.bones.len() as i32)
    })?;
    linker.func_wrap(
        m,
        "player_bones",
        |mut c: C<'_>, out: i32, first: i32, count: i32| -> Result<i32> {
            let Some(b) = c.data().snapshot.player.as_ref().map(|p| p.bones.clone()) else {
                return Ok(ERR_NONE);
            };
            write_mats(&mut c, out, first, count, &b, "player_bones")
        },
    )?;
    linker.func_wrap(
        m,
        "player_rest_bones",
        |mut c: C<'_>, out: i32, first: i32, count: i32| -> Result<i32> {
            let Some(b) = c.data().snapshot.player.as_ref().map(|p| p.rest.clone()) else {
                return Ok(ERR_NONE);
            };
            write_mats(&mut c, out, first, count, &b, "player_rest_bones")
        },
    )?;
    linker.func_wrap(
        m,
        "player_bone_parents",
        |mut c: C<'_>, out: i32, first: i32, count: i32| -> Result<i32> {
            let Some(p) = c.data().snapshot.player.as_ref().map(|p| p.parents.clone()) else {
                return Ok(ERR_NONE);
            };
            if first < 0 || count < 0 {
                return Ok(ERR_ARG);
            }
            let from = (first as usize).min(p.len());
            let to = (from + count as usize).min(p.len());
            let b: Vec<u8> = p[from..to].iter().flat_map(|v| v.to_le_bytes()).collect();
            write_bytes(&mut c, out, &b, "player_bone_parents")?;
            Ok((to - from) as i32)
        },
    )?;

    linker.func_wrap(
        m,
        "player_weapon_model",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(name) = c
                .data()
                .snapshot
                .player
                .as_ref()
                .map(|p| p.weapon.clone())
                .filter(|w| !w.is_empty())
            else {
                return Ok(ERR_NONE);
            };
            let n = name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &name.as_bytes()[..n], "player_weapon_model")?;
            Ok(name.len() as i32)
        },
    )?;

    // Control.
    linker.func_wrap(m, "control_lock", |mut c: C<'_>, on: i32| {
        c.data_mut().req.lock = on != 0;
    })?;
    linker.func_wrap(m, "player_hide_weapon", |mut c: C<'_>, on: i32| {
        c.data_mut().req.hide_weapon = on != 0;
    })?;
    linker.func_wrap(m, "control_block", |mut c: C<'_>, mask: i32| {
        c.data_mut().req.block = mask as u32 & frame::block::ALL;
    })?;
    linker.func_wrap(
        m,
        "player_set_position",
        |mut c: C<'_>, x: f32, y: f32, z: f32| -> i32 {
            if !(x.is_finite() && y.is_finite() && z.is_finite()) {
                return ERR_ARG;
            }
            c.data_mut().req.position = Some([x, y, z]);
            0
        },
    )?;
    linker.func_wrap(m, "player_set_yaw", |mut c: C<'_>, yaw: f32| -> i32 {
        if !yaw.is_finite() {
            return ERR_ARG;
        }
        c.data_mut().req.yaw = Some(yaw);
        0
    })?;
    linker.func_wrap(
        m,
        "player_set_pose",
        |mut c: C<'_>, ptr: i32, count: i32| -> Result<i32> {
            if count <= 0 {
                c.data_mut().req.pose = None;
                return Ok(0);
            }
            if count > 1024 {
                return Ok(ERR_LIMIT);
            }
            let b = read_bytes(&mut c, ptr, count * 64, "player_set_pose")?;
            let mats: Vec<[f32; 16]> = b
                .as_chunks::<64>()
                .0
                .iter()
                .map(|m| std::array::from_fn(|i| f32_at(m, i * 4)))
                .collect();
            if mats.iter().flatten().any(|v| !v.is_finite()) {
                return Ok(ERR_ARG);
            }
            c.data_mut().req.pose = Some(Arc::new(mats));
            Ok(0)
        },
    )?;
    // Host API 1.10: the mod's own command in the Party row's place.
    linker.func_wrap(
        m,
        "deck_party",
        |mut c: C<'_>, label: i32, label_len: i32, rows: i32, rows_len: i32| -> Result<i32> {
            if label_len <= 0 {
                c.data_mut().req.deck_party = None;
                return Ok(0);
            }
            if label_len > DECK_TEXT as i32 || !(0..=DECK_ROWS_BYTES as i32).contains(&rows_len) {
                return Ok(ERR_LIMIT);
            }
            let label = read_str(&mut c, label, label_len, "deck_party")?;
            let rows = read_str(&mut c, rows, rows_len, "deck_party")?;
            let rows: Vec<String> = rows
                .split('\n')
                .filter(|r| !r.is_empty())
                .map(str::to_owned)
                .collect();
            if rows.len() > DECK_ROWS || rows.iter().any(|r| r.len() > DECK_TEXT) {
                return Ok(ERR_LIMIT);
            }
            c.data_mut().req.deck_party = Some(Arc::new(crate::frame::DeckParty { label, rows }));
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "player_set_hp", |mut c: C<'_>, hp: i32| {
        c.data_mut().req.hp = Some(hp.max(0));
    })?;
    linker.func_wrap(m, "player_set_mp", |mut c: C<'_>, mp: i32| {
        c.data_mut().req.mp = Some(mp.max(0));
    })?;

    // Camera.
    linker.func_wrap(m, "camera_get", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some(cam) = c.data().snapshot.camera else {
            return Ok(0);
        };
        write_f32s(&mut c, out, &cam.matrix, "camera_get")?;
        Ok(1)
    })?;
    linker.func_wrap(m, "camera_fov", |c: C<'_>| {
        c.data().snapshot.camera.map_or(0., |cam| cam.fov)
    })?;
    linker.func_wrap(
        m,
        "camera_set_look",
        |mut c: C<'_>, ex: f32, ey: f32, ez: f32, tx: f32, ty: f32, tz: f32, fov: f32| -> i32 {
            let all = [ex, ey, ez, tx, ty, tz, fov];
            if all.iter().any(|v| !v.is_finite()) || !(0.01..3.1).contains(&fov) {
                return ERR_ARG;
            }
            c.data_mut().req.camera = Some(CameraOverride::Look {
                eye: [ex, ey, ez],
                target: [tx, ty, tz],
                fov,
            });
            0
        },
    )?;
    linker.func_wrap(
        m,
        "camera_set_matrix",
        |mut c: C<'_>, ptr: i32, fov: f32| -> Result<i32> {
            let b = read_bytes(&mut c, ptr, 64, "camera_set_matrix")?;
            let matrix: [f32; 16] = std::array::from_fn(|i| f32_at(&b, i * 4));
            if matrix.iter().any(|v| !v.is_finite()) || !(0.01..3.1).contains(&fov) {
                return Ok(ERR_ARG);
            }
            c.data_mut().req.camera = Some(CameraOverride::Matrix { matrix, fov });
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "camera_release", |mut c: C<'_>| {
        c.data_mut().req.camera = None;
    })?;

    // HUD.
    linker.func_wrap(m, "hud_canvas", |mut c: C<'_>, out: i32| -> Result<()> {
        let canvas = c.data().snapshot.canvas;
        write_f32s(&mut c, out, &canvas, "hud_canvas")
    })?;
    let texture_put = |c: &mut C<'_>, id: u32, w: i32, h: i32, ptr: i32, len: i32| -> Result<i32> {
        if !(1..=TEXTURE_SIDE as i32).contains(&w) || !(1..=TEXTURE_SIDE as i32).contains(&h) {
            return Ok(ERR_ARG);
        }
        if len != w * h * 4 {
            return Ok(ERR_ARG);
        }
        let rgba = read_bytes(c, ptr, len, "texture")?;
        c.data_mut().req.textures.push(TextureOp::Put {
            id,
            width: w as u32,
            height: h as u32,
            rgba: Arc::new(rgba),
        });
        Ok(id as i32)
    };
    linker.func_wrap(
        m,
        "texture_create",
        move |mut c: C<'_>, w: i32, h: i32, ptr: i32, len: i32| -> Result<i32> {
            let h_ = c.data_mut();
            if h_.textures.len() >= TEXTURES {
                return Ok(ERR_LIMIT);
            }
            let id = h_.next_texture;
            let made = texture_put(&mut c, id, w, h, ptr, len)?;
            if made > 0 {
                let host = c.data_mut();
                host.next_texture += 1;
                host.textures.insert(id, (w as u32, h as u32));
            }
            Ok(made)
        },
    )?;
    linker.func_wrap(
        m,
        "texture_update",
        move |mut c: C<'_>, id: i32, ptr: i32, len: i32| -> Result<i32> {
            let Some(&(w, h)) = c.data().textures.get(&(id as u32)) else {
                return Ok(ERR_MISSING);
            };
            texture_put(&mut c, id as u32, w as i32, h as i32, ptr, len).map(|r| r.min(0))
        },
    )?;
    linker.func_wrap(m, "texture_delete", |mut c: C<'_>, id: i32| -> i32 {
        let h = c.data_mut();
        if h.textures.remove(&(id as u32)).is_none() {
            return ERR_MISSING;
        }
        h.req.textures.push(TextureOp::Delete(id as u32));
        0
    })?;
    linker.func_wrap(
        m,
        "hud_triangles",
        |mut c: C<'_>, texture: i32, ptr: i32, count: i32, blend: i32| -> Result<i32> {
            if count < 0 || count % 3 != 0 {
                return Ok(ERR_ARG);
            }
            let used: usize = c
                .data()
                .req
                .hud
                .iter()
                .map(|d| match d {
                    HudDraw::Triangles { vertices, .. } => vertices.len(),
                    _ => 0,
                })
                .sum();
            if used + count as usize > HUD_VERTICES {
                return Ok(ERR_LIMIT);
            }
            if texture != 0 && !c.data().textures.contains_key(&(texture as u32)) {
                return Ok(ERR_MISSING);
            }
            let b = read_bytes(&mut c, ptr, count * 20, "hud_triangles")?;
            let vertices: Vec<Vertex> = b
                .as_chunks::<20>()
                .0
                .iter()
                .map(|v| Vertex {
                    x: f32_at(v, 0),
                    y: f32_at(v, 4),
                    u: f32_at(v, 8),
                    v: f32_at(v, 12),
                    rgba: u32::from_le_bytes([v[16], v[17], v[18], v[19]]),
                })
                .collect();
            if vertices
                .iter()
                .any(|v| ![v.x, v.y, v.u, v.v].iter().all(|f| f.is_finite()))
            {
                return Ok(ERR_ARG);
            }
            c.data_mut().req.hud.push(HudDraw::Triangles {
                texture: texture as u32,
                blend: (blend == 1) as u8,
                vertices,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "hud_text",
        |mut c: C<'_>,
         x: f32,
         y: f32,
         size: f32,
         rgba: i32,
         align: f32,
         face: i32,
         ptr: i32,
         len: i32|
         -> Result<i32> {
            if hud_texts(c.data()) >= HUD_TEXTS {
                return Ok(ERR_LIMIT);
            }
            if ![x, y, size, align].iter().all(|v| v.is_finite()) || !(1. ..=400.).contains(&size) {
                return Ok(ERR_ARG);
            }
            let text: String = read_text(&mut c, ptr, len, TEXT_CHARS * 4, "hud_text")?
                .chars()
                .filter(|ch| !ch.is_control())
                .take(TEXT_CHARS)
                .collect();
            c.data_mut().req.hud.push(HudDraw::Text {
                x,
                y,
                size,
                rgba: rgba as u32,
                align: align.clamp(0., 1.),
                face: face.clamp(0, 4) as u8,
                font: 0,
                text,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "hud_hide_game", |mut c: C<'_>, on: i32| {
        c.data_mut().req.hide_hud = if on != 0 { frame::hud::ALL } else { 0 };
    })?;
    linker.func_wrap(m, "hud_hide", |mut c: C<'_>, mask: i32| {
        c.data_mut().req.hide_hud = mask as u32 & frame::hud::ALL;
    })?;

    // Sound.
    linker.func_wrap(
        m,
        "sound_create",
        |mut c: C<'_>,
         channels: i32,
         rate: i32,
         ptr: i32,
         frames: i32,
         loop_start: i32,
         loop_end: i32|
         -> Result<i32> {
            if !(1..=2).contains(&channels) || !(8000..=96_000).contains(&rate) || frames <= 0 {
                return Ok(ERR_ARG);
            }
            let samples = frames as usize * channels as usize;
            let h = c.data();
            if h.sounds >= SOUNDS as u32 || h.sound_samples + samples > SOUND_SAMPLES {
                return Ok(ERR_LIMIT);
            }
            let b = read_bytes(&mut c, ptr, (samples * 2) as i32, "sound_create")?;
            let pcm: Arc<[i16]> = b
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| i16::from_le_bytes(*s))
                .collect();
            let looped = (loop_start >= 0 && loop_end > loop_start && loop_end <= frames)
                .then_some((loop_start as u32, loop_end as u32));
            let h = c.data_mut();
            h.sounds += 1;
            h.sound_samples += samples;
            let id = h.sounds;
            h.req.sounds.push(SoundOp::Create {
                id,
                channels: channels as u16,
                rate: rate as u32,
                samples: pcm,
                looped,
            });
            Ok(id as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "sound_load",
        |mut c: C<'_>,
         ptr: i32,
         len: i32,
         loop_start: i32,
         loop_end: i32,
         info: i32|
         -> Result<i32> {
            if !(1..=SOUND_FILE as i32).contains(&len) {
                return Ok(ERR_ARG);
            }
            let bytes = read_bytes(&mut c, ptr, len, "sound_load")?;
            sound_from(&mut c, &bytes, (loop_start, loop_end), info, "sound_load")
        },
    )?;
    linker.func_wrap(
        m,
        "sound_play",
        |mut c: C<'_>, id: i32, gain: f32, pitch: f32, pan: f32| -> i32 {
            let h = c.data_mut();
            if !(1..=h.sounds as i32).contains(&id)
                || ![gain, pitch, pan].iter().all(|v| v.is_finite())
            {
                return ERR_ARG;
            }
            h.next_voice = h.next_voice.wrapping_add(1).max(1);
            let voice = h.next_voice;
            h.req.sounds.push(SoundOp::Play {
                id: id as u32,
                voice,
                gain: gain.clamp(0., 4.),
                pitch: pitch.clamp(0.125, 8.),
                pan: pan.clamp(-1., 1.),
            });
            voice as i32
        },
    )?;
    linker.func_wrap(m, "sound_stop", |mut c: C<'_>, voice: i32| {
        let h = c.data_mut();
        h.follows.retain(|f| f.voice != voice as u32);
        h.req.sounds.push(SoundOp::Stop(voice as u32));
    })?;
    linker.func_wrap(
        m,
        "sound_game",
        |mut c: C<'_>, ptr: i32, len: i32, gain: f32, pitch: f32, pan: f32| -> Result<i32> {
            if !(1..=32).contains(&len) {
                return Ok(ERR_ARG);
            }
            let name = read_bytes(&mut c, ptr, len, "sound_game")?;
            let Some(&(_, sound)) = GAME_SOUNDS.iter().find(|(n, _)| n.as_bytes() == name) else {
                return Ok(ERR_MISSING);
            };
            Ok(play_game_sound(&mut c, sound, gain, pitch, pan))
        },
    )?;
    // Host API 1.12: one of the game's sounds by its id (bank x 1000 +
    // sound) in the field's banks, and Sora's battle voice lines.
    linker.func_wrap(
        m,
        "sound_game_id",
        |mut c: C<'_>, id: i32, gain: f32, pitch: f32, pan: f32| -> i32 {
            match u32::try_from(id) {
                Ok(id) if id < GAME_SOUND_IDS => play_game_sound(&mut c, id, gain, pitch, pan),
                _ => ERR_ARG,
            }
        },
    )?;
    linker.func_wrap(
        m,
        "sound_voice",
        |mut c: C<'_>, kind: i32, line: i32, gain: f32, pitch: f32, pan: f32| -> i32 {
            let (Ok(kind), Ok(line)) = (u8::try_from(kind), usize::try_from(line)) else {
                return ERR_ARG;
            };
            let Some(voices) = c.data().snapshot.voices.clone() else {
                return ERR_NONE;
            };
            match voices.line(kind, line) {
                Some(id) => play_game_sound(&mut c, id, gain, pitch, pan),
                None => ERR_MISSING,
            }
        },
    )?;
    linker.func_wrap(
        m,
        "sound_game_name",
        |mut c: C<'_>, index: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(&(name, _)) = usize::try_from(index).ok().and_then(|i| GAME_SOUNDS.get(i))
            else {
                return Ok(ERR_MISSING);
            };
            let n = name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &name.as_bytes()[..n], "sound_game_name")?;
            Ok(name.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "stream_push",
        |mut c: C<'_>, ptr: i32, frames: i32| -> Result<i32> {
            if frames < 0 {
                return Ok(ERR_ARG);
            }
            let room = {
                let s = c.data().stream.lock().map_or(0, |s| s.room());
                s.min(frames as usize)
            };
            let b = read_bytes(&mut c, ptr, (room * 8) as i32, "stream_push")?;
            if let Ok(mut s) = c.data().stream.lock() {
                s.push(b.as_chunks::<4>().0.iter().map(|v| f32::from_le_bytes(*v)));
            }
            Ok(room as i32)
        },
    )?;
    linker.func_wrap(m, "stream_queued", |c: C<'_>| {
        c.data().stream.lock().map_or(0, |s| s.queued()) as i32
    })?;

    // World.
    linker.func_wrap(m, "area_id", |c: C<'_>| {
        c.data()
            .snapshot
            .area
            .as_ref()
            .map_or(ERR_NONE, |a| (a.world as i32) << 8 | a.area as i32)
    })?;
    linker.func_wrap(
        m,
        "area_name",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(name) = c.data().snapshot.area.as_ref().map(|a| a.name.clone()) else {
                return Ok(ERR_NONE);
            };
            let n = name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &name.as_bytes()[..n], "area_name")?;
            Ok(name.len() as i32)
        },
    )?;
    // A world's number by its file code or a made world's own name
    // (host API 1.8): a made world's number is handed out as the mods are
    // read, so a mod asks for it.
    linker.func_wrap(
        m,
        "world_find",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            let name = read_text(&mut c, ptr, len, 64, "world_find")?;
            Ok(data::worlds::index(&name).map_or(ERR_NONE, i32::from))
        },
    )?;
    linker.func_wrap(m, "collision_count", |c: C<'_>| {
        c.data().snapshot.collision.triangles.len() as i32
    })?;
    linker.func_wrap(
        m,
        "collision_triangles",
        |mut c: C<'_>, out: i32, first: i32, count: i32| -> Result<i32> {
            if first < 0 || count < 0 {
                return Ok(ERR_ARG);
            }
            let col = c.data().snapshot.collision.clone();
            let t = &col.triangles;
            let from = (first as usize).min(t.len());
            let to = (from + count as usize).min(t.len());
            let flat: Vec<f32> = t[from..to].iter().flatten().flatten().copied().collect();
            write_f32s(&mut c, out, &flat, "collision_triangles")?;
            Ok((to - from) as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "raycast",
        |mut c: C<'_>,
         fx: f32,
         fy: f32,
         fz: f32,
         tx: f32,
         ty: f32,
         tz: f32,
         out: i32|
         -> Result<i32> {
            if ![fx, fy, fz, tx, ty, tz].iter().all(|v| v.is_finite()) {
                return Ok(ERR_ARG);
            }
            let col = c.data().snapshot.collision.clone();
            let Some(hit) = col.raycast([fx, fy, fz], [tx, ty, tz]) else {
                return Ok(0);
            };
            let [px, py, pz] = hit.point;
            let [nx, ny, nz] = hit.normal;
            write_f32s(&mut c, out, &[px, py, pz, nx, ny, nz, hit.t], "raycast")?;
            Ok(1)
        },
    )?;

    // Enemies.
    linker.func_wrap(m, "enemy_count", |c: C<'_>| {
        c.data().snapshot.enemies.len() as i32
    })?;
    linker.func_wrap(
        m,
        "enemy_get",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(e) = usize::try_from(index)
                .ok()
                .and_then(|i| c.data().snapshot.enemies.get(i).cloned())
            else {
                return Ok(0);
            };
            let mut b = Vec::with_capacity(32);
            for v in [e.id as i32, e.alive as i32, e.hp, e.max_hp] {
                b.extend(v.to_le_bytes());
            }
            b.extend(f32s(&[e.position[0], e.position[1], e.position[2], e.yaw]));
            write_bytes(&mut c, out, &b, "enemy_get")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "enemy_name",
        |mut c: C<'_>, index: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(name) = usize::try_from(index)
                .ok()
                .and_then(|i| c.data().snapshot.enemies.get(i).map(|e| e.name.clone()))
            else {
                return Ok(ERR_MISSING);
            };
            let n = name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &name.as_bytes()[..n], "enemy_name")?;
            Ok(name.len() as i32)
        },
    )?;

    // Needs.
    linker.func_wrap(
        m,
        "need_size",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i64> {
            let id = read_text(&mut c, ptr, len, 512, "need_size")?;
            Ok(match c.data().need_path(&id) {
                Ok(p) => std::fs::metadata(p)
                    .ok()
                    .filter(|m| m.is_file())
                    .map_or(ERR_MISSING as i64, |m| m.len() as i64),
                Err(e) => e as i64,
            })
        },
    )?;
    linker.func_wrap(
        m,
        "need_read",
        |mut c: C<'_>, ptr: i32, len: i32, offset: i64, out: i32, out_len: i32| -> Result<i32> {
            let id = read_text(&mut c, ptr, len, 512, "need_read")?;
            if offset < 0 || out_len < 0 || out_len as usize > IO_CHUNK {
                return Ok(ERR_ARG);
            }
            let path = match c.data().need_path(&id) {
                Ok(p) => p,
                Err(e) => return Ok(e),
            };
            let mut buf = vec![0; out_len as usize];
            let n = {
                let host = c.data_mut();
                let file = match host.open_needs.entry(path.clone()) {
                    std::collections::hash_map::Entry::Occupied(f) => f.into_mut(),
                    std::collections::hash_map::Entry::Vacant(v) => {
                        match std::fs::File::open(&path) {
                            Ok(f) => v.insert(f),
                            Err(_) => return Ok(ERR_MISSING),
                        }
                    }
                };
                if file.seek(SeekFrom::Start(offset as u64)).is_err() {
                    return Ok(ERR_IO);
                }
                let mut n = 0;
                while n < buf.len() {
                    match file.read(&mut buf[n..]) {
                        Ok(0) => break,
                        Ok(k) => n += k,
                        Err(_) => return Ok(ERR_IO),
                    }
                }
                n
            };
            write_bytes(&mut c, out, &buf[..n], "need_read")?;
            Ok(n as i32)
        },
    )?;

    // Cache.
    linker.func_wrap(
        m,
        "cache_size",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i64> {
            let name = read_text(&mut c, ptr, len, 512, "cache_size")?;
            Ok(c.data()
                .cache
                .size(&name)
                .map_or(ERR_MISSING as i64, |s| s as i64))
        },
    )?;
    linker.func_wrap(
        m,
        "cache_read",
        |mut c: C<'_>, ptr: i32, len: i32, offset: i64, out: i32, out_len: i32| -> Result<i32> {
            let name = read_text(&mut c, ptr, len, 512, "cache_read")?;
            if offset < 0 || out_len < 0 || out_len as usize > IO_CHUNK {
                return Ok(ERR_ARG);
            }
            let mut buf = vec![0; out_len as usize];
            match c.data().cache.read(&name, offset as u64, &mut buf) {
                Ok(n) => {
                    write_bytes(&mut c, out, &buf[..n], "cache_read")?;
                    Ok(n as i32)
                }
                Err(e) => Ok(e),
            }
        },
    )?;
    linker.func_wrap(
        m,
        "cache_write",
        |mut c: C<'_>, ptr: i32, len: i32, data: i32, data_len: i32, append: i32| -> Result<i32> {
            let name = read_text(&mut c, ptr, len, 512, "cache_write")?;
            if data_len < 0 || data_len as usize > IO_CHUNK {
                return Ok(ERR_ARG);
            }
            let bytes = read_bytes(&mut c, data, data_len, "cache_write")?;
            Ok(match c.data_mut().cache.write(&name, &bytes, append != 0) {
                Ok(()) => 0,
                Err(e) => e,
            })
        },
    )?;
    linker.func_wrap(
        m,
        "cache_delete",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            let name = read_text(&mut c, ptr, len, 512, "cache_delete")?;
            Ok(match c.data_mut().cache.delete(&name) {
                Ok(()) => 0,
                Err(e) => e,
            })
        },
    )?;
    linker.func_wrap(m, "cache_used", |mut c: C<'_>| {
        c.data_mut().cache.used() as i64
    })?;
    linker.func_wrap(m, "cache_limit", |c: C<'_>| c.data().cache.limit() as i64)?;

    // Attack.
    linker.func_wrap(
        m,
        "attack_sphere",
        |mut c: C<'_>,
         key: i32,
         atkp: i32,
         x: f32,
         y: f32,
         z: f32,
         radius: f32,
         height: f32|
         -> i32 {
            let size = 0. ..=ATTACK_SIZE;
            if !(0..=u16::MAX as i32).contains(&atkp)
                || ![x, y, z].iter().all(|v| v.is_finite())
                || !(radius > 0. && size.contains(&radius))
                || !size.contains(&height)
            {
                return ERR_ARG;
            }
            let req = &mut c.data_mut().req;
            if req.attacks.len() >= ATTACKS {
                return ERR_LIMIT;
            }
            req.attacks.push(frame::Attack {
                key: key as u32,
                atkp: atkp as u16,
                centre: [x, y, z],
                radius,
                height,
            });
            0
        },
    )?;

    // Models.
    linker.func_wrap(
        m,
        "model_show",
        |mut c: C<'_>, ptr: i32, len: i32, matrix: i32| -> Result<i32> {
            let Some(name) = read_model_name(&mut c, ptr, len, "model_show")? else {
                return Ok(ERR_ARG);
            };
            let b = read_bytes(&mut c, matrix, 64, "model_show")?;
            let matrix: [f32; 16] = std::array::from_fn(|i| f32_at(&b, i * 4));
            if matrix.iter().any(|v| !v.is_finite()) {
                return Ok(ERR_ARG);
            }
            let req = &mut c.data_mut().req;
            if req.models.len() >= MODELS {
                return Ok(ERR_LIMIT);
            }
            req.models.push(frame::ModelDraw {
                name,
                matrix,
                motion: None,
                lit: false,
                bones: None,
                shadow: false,
                clip: None,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "model_play",
        |mut c: C<'_>,
         ptr: i32,
         len: i32,
         matrix: i32,
         slot: i32,
         time: f32,
         flags: i32|
         -> Result<i32> {
            let Some(name) = read_model_name(&mut c, ptr, len, "model_play")? else {
                return Ok(ERR_ARG);
            };
            let b = read_bytes(&mut c, matrix, 64, "model_play")?;
            let matrix: [f32; 16] = std::array::from_fn(|i| f32_at(&b, i * 4));
            if matrix.iter().any(|v| !v.is_finite())
                || !(0..MOTION_SLOTS).contains(&slot)
                || !time.is_finite()
                || flags & !(MODEL_LOOP | MODEL_LIT) != 0
            {
                return Ok(ERR_ARG);
            }
            let req = &mut c.data_mut().req;
            if req.models.len() >= MODELS {
                return Ok(ERR_LIMIT);
            }
            req.models.push(frame::ModelDraw {
                name,
                matrix,
                motion: Some(frame::ModelMotion {
                    slot: slot as u32,
                    time: time.max(0.),
                    looped: flags & MODEL_LOOP != 0,
                }),
                lit: flags & MODEL_LIT != 0,
                bones: None,
                shadow: false,
                clip: None,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "model_motion_length",
        |mut c: C<'_>, ptr: i32, len: i32, slot: i32| -> Result<i32> {
            let Some(name) = read_model_name(&mut c, ptr, len, "model_motion_length")? else {
                return Ok(ERR_ARG);
            };
            if !(0..MOTION_SLOTS).contains(&slot) {
                return Ok(ERR_ARG);
            }
            Ok(motion_ticks(&mut c, (name, slot.to_string())))
        },
    )?;
    // Host API 1.12: a model's motion by name (a slot or an event motion),
    // its length and its bones.
    linker.func_wrap(
        m,
        "model_motion_ticks",
        |mut c: C<'_>, ptr: i32, len: i32, motion: i32, motion_len: i32| -> Result<i32> {
            let Some(name) = read_model_name(&mut c, ptr, len, "model_motion_ticks")? else {
                return Ok(ERR_ARG);
            };
            let Some(motion) = read_motion_name(&mut c, motion, motion_len, "model_motion_ticks")?
            else {
                return Ok(ERR_ARG);
            };
            Ok(motion_ticks(&mut c, (name, motion)))
        },
    )?;
    linker.func_wrap(
        m,
        "model_motion_bones",
        |mut c: C<'_>,
         ptr: i32,
         len: i32,
         motion: i32,
         motion_len: i32,
         time: f32,
         flags: i32,
         out: i32,
         cap: i32|
         -> Result<i32> {
            let Some(name) = read_model_name(&mut c, ptr, len, "model_motion_bones")? else {
                return Ok(ERR_ARG);
            };
            let Some(motion) = read_motion_name(&mut c, motion, motion_len, "model_motion_bones")?
            else {
                return Ok(ERR_ARG);
            };
            if !time.is_finite() || flags & !MODEL_LOOP != 0 || cap < 0 {
                return Ok(ERR_ARG);
            }
            let key = (name, motion);
            let frames = match c.data().snapshot.motions.get(&key) {
                Some(Some(f)) => f.clone(),
                Some(None) => return Ok(ERR_MISSING),
                None => {
                    want_motion(&mut c, key);
                    return Ok(0);
                }
            };
            let Some(bones) = frames.at(time, flags & MODEL_LOOP != 0) else {
                return Ok(ERR_MISSING);
            };
            let n = bones.len().min(cap as usize);
            let bytes: Vec<u8> = bones[..n]
                .iter()
                .flatten()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            write_bytes(&mut c, out, &bytes, "model_motion_bones")?;
            Ok(bones.len() as i32)
        },
    )?;
    // A mod's own meshes.
    linker.func_wrap(
        m,
        "mesh_create",
        |mut c: C<'_>,
         vertices: i32,
         vertex_count: i32,
         indices: i32,
         index_count: i32,
         width: i32,
         height: i32,
         rgba: i32|
         -> Result<i32> {
            let (vn, inn) = (vertex_count as usize, index_count as usize);
            if vertex_count < 3
                || vn > MESH_VERTICES
                || index_count < 3
                || inn > MESH_INDICES
                || inn % 3 != 0
            {
                return Ok(ERR_ARG);
            }
            let side = 0..=TEXTURE_SIDE as i32;
            if !side.contains(&width) || !side.contains(&height) || (width == 0) != (height == 0) {
                return Ok(ERR_ARG);
            }
            {
                let h = c.data();
                if h.meshes.len() >= MESHES
                    || h.meshes.values().sum::<usize>() + vn > MESH_VERTICES_ALL
                {
                    return Ok(ERR_LIMIT);
                }
            }
            let Some(verts) = mesh_vertices(&mut c, vertices, vn, "mesh_create")? else {
                return Ok(ERR_ARG);
            };
            let ib = read_bytes(&mut c, indices, (inn * 4) as i32, "mesh_create")?;
            let idx: Vec<u32> = ib
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect();
            if idx.iter().any(|&i| i as usize >= vn) {
                return Ok(ERR_ARG);
            }
            let picture = if width > 0 {
                read_bytes(&mut c, rgba, width * height * 4, "mesh_create")?
            } else {
                Vec::new()
            };
            let h = c.data_mut();
            let id = h.next_mesh;
            h.next_mesh += 1;
            h.meshes.insert(id, vn);
            h.req.meshes.push(frame::MeshOp::Put {
                id,
                vertices: Arc::new(verts),
                indices: Arc::new(idx),
                width: width as u32,
                height: height as u32,
                rgba: Arc::new(picture),
            });
            Ok(id as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "mesh_update",
        |mut c: C<'_>, id: i32, vertices: i32, vertex_count: i32| -> Result<i32> {
            let Some(&made) = c.data().meshes.get(&(id as u32)) else {
                return Ok(ERR_MISSING);
            };
            if vertex_count < 0 || vertex_count as usize != made {
                return Ok(ERR_ARG);
            }
            let Some(verts) = mesh_vertices(&mut c, vertices, made, "mesh_update")? else {
                return Ok(ERR_ARG);
            };
            // The last update of a tick is the one that counts.
            let ops = &mut c.data_mut().req.meshes;
            ops.retain(
                |op| !matches!(op, frame::MeshOp::Update { id: other, .. } if *other == id as u32),
            );
            ops.push(frame::MeshOp::Update {
                id: id as u32,
                vertices: Arc::new(verts),
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "mesh_delete", |mut c: C<'_>, id: i32| -> i32 {
        let h = c.data_mut();
        if h.meshes.remove(&(id as u32)).is_none() {
            return ERR_MISSING;
        }
        h.req.meshes.push(frame::MeshOp::Delete(id as u32));
        0
    })?;
    linker.func_wrap(
        m,
        "mesh_show",
        |mut c: C<'_>, id: i32, matrix: i32, flags: i32| -> Result<i32> {
            if !c.data().meshes.contains_key(&(id as u32)) {
                return Ok(ERR_MISSING);
            }
            let b = read_bytes(&mut c, matrix, 64, "mesh_show")?;
            let matrix: [f32; 16] = std::array::from_fn(|i| f32_at(&b, i * 4));
            if matrix.iter().any(|v| !v.is_finite()) || flags & !MESH_FLAGS != 0 {
                return Ok(ERR_ARG);
            }
            let req = &mut c.data_mut().req;
            if req.mesh_draws.len() >= MESH_DRAWS {
                return Ok(ERR_LIMIT);
            }
            req.mesh_draws.push(frame::MeshDraw {
                id: id as u32,
                matrix,
                front: flags & 1 != 0,
                lit: flags & MESH_LIT != 0,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "model_bounds",
        |mut c: C<'_>, ptr: i32, len: i32, out: i32| -> Result<i32> {
            let Some(name) = read_model_name(&mut c, ptr, len, "model_bounds")? else {
                return Ok(ERR_ARG);
            };
            let known = c.data().snapshot.models.get(&name).copied();
            match known {
                Some(Some(bounds)) => {
                    write_f32s(&mut c, out, &bounds, "model_bounds")?;
                    Ok(1)
                }
                Some(None) => Ok(ERR_MISSING),
                None => {
                    let req = &mut c.data_mut().req;
                    if req.model_loads.len() < MODELS && !req.model_loads.contains(&name) {
                        req.model_loads.push(name);
                    }
                    Ok(0)
                }
            }
        },
    )?;
    // The game's progress (`save`, 1.3): read from the tick's snapshot;
    // changes go in while the field runs and are applied after the tick.
    link_save(linker)?;
    // The game's own enemies brought into the room (`spawn`, 1.3).
    linker.func_wrap(m, "enemy_kind_count", |c: C<'_>| {
        c.data().snapshot.enemy_kinds.len() as i32
    })?;
    linker.func_wrap(
        m,
        "enemy_kind_name",
        |mut c: C<'_>, index: i32, out: i32, cap: i32| -> Result<i32> {
            let kinds = c.data().snapshot.enemy_kinds.clone();
            let Some(name) = usize::try_from(index).ok().and_then(|i| kinds.get(i)) else {
                return Ok(ERR_MISSING);
            };
            let n = name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &name.as_bytes()[..n], "enemy_kind_name")?;
            Ok(name.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "enemy_spawn",
        |mut c: C<'_>, ptr: i32, len: i32, x: f32, y: f32, z: f32, yaw: f32| -> Result<i32> {
            let Some(kind) = read_model_name(&mut c, ptr, len, "enemy_spawn")? else {
                return Ok(ERR_ARG);
            };
            if ![x, y, z, yaw].iter().all(|v| v.is_finite()) {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            if !h.snapshot.enemy_kinds.contains(&kind) {
                return Ok(ERR_MISSING);
            }
            if h.snapshot.field & frame::field::RUNNING == 0 {
                return Ok(ERR_NONE);
            }
            if h.req.spawns.len() >= SPAWNS {
                return Ok(ERR_LIMIT);
            }
            h.req.spawns.push(frame::Spawn {
                kind,
                position: [x, y, z],
                yaw,
                dummy: false,
            });
            Ok(0)
        },
    )?;
    // Host API 1.8: a practice dummy, as the debug menu's spawn with
    // Infinite health and Doesn't attack back.
    linker.func_wrap(
        m,
        "enemy_spawn_dummy",
        |mut c: C<'_>, ptr: i32, len: i32, x: f32, y: f32, z: f32, yaw: f32| -> Result<i32> {
            let Some(kind) = read_model_name(&mut c, ptr, len, "enemy_spawn_dummy")? else {
                return Ok(ERR_ARG);
            };
            if ![x, y, z, yaw].iter().all(|v| v.is_finite()) {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            if !h.snapshot.enemy_kinds.contains(&kind) {
                return Ok(ERR_MISSING);
            }
            if h.snapshot.field & frame::field::RUNNING == 0 {
                return Ok(ERR_NONE);
            }
            if h.req.spawns.len() >= SPAWNS {
                return Ok(ERR_LIMIT);
            }
            h.req.spawns.push(frame::Spawn {
                kind,
                position: [x, y, z],
                yaw,
                dummy: true,
            });
            Ok(0)
        },
    )?;
    party(linker, m)?;
    session_net(linker, m)?;
    players(linker, m)?;
    added_1_13(linker, m)?;
    added_1_14(linker, m)?;
    v1_15::link(linker, m)?;
    v1_16::link(linker, m)?;
    v1_17::link(linker, m)?;
    v1_18::link(linker, m)?;
    v1_19::link(linker, m)?;
    v1_20::link(linker, m)?;
    v1_21::link(linker, m)?;
    v1_22::link(linker, m)?;
    // Settings: the values the player chose in the camp menu (the shared
    // values, so a change shows on the mod's next tick).
    linker.func_wrap(
        m,
        "settings_get",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            let Some(addr) = read_setting_addr(&mut c, ptr, len)? else {
                return Ok(ERR_ARG);
            };
            let v = c.data().settings.lock().ok().and_then(|s| s.get(&addr));
            Ok(v.unwrap_or(ERR_ARG))
        },
    )?;
    linker.func_wrap(
        m,
        "settings_text",
        |mut c: C<'_>, ptr: i32, len: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(addr) = read_setting_addr(&mut c, ptr, len)? else {
                return Ok(ERR_ARG);
            };
            let text = c.data().settings.lock().ok().and_then(|s| s.text(&addr));
            let Some(text) = text else {
                return Ok(ERR_ARG);
            };
            let n = text.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &text.as_bytes()[..n], "settings_text")?;
            Ok(text.len() as i32)
        },
    )?;
    Ok(())
}

/// Bytes `party_member` writes: character, object, HP, maximum HP, MP,
/// maximum MP, flags (i32 each), position (3 f32) and yaw (f32).
pub const PARTY_MEMBER_BYTES: usize = 44;
/// Changes to the party a mod may ask for in one tick.
const PARTY_OPS: usize = 16;

/// The party (`party`, host API 1.4): who stands beside Sora, the world's
/// row and the place's party objects; joining, leaving, sending out and
/// calling back. The game carries the changes out on the field's tick.
#[cfg(feature = "runtime")]
fn party(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    // Held until changed: the mod decides who stands in the field.
    linker.func_wrap(m, "party_manage", |mut c: C<'_>, on: i32| {
        c.data_mut().req.party_manage = on != 0;
    })?;
    linker.func_wrap(m, "party_count", |c: C<'_>| {
        c.data()
            .snapshot
            .party
            .as_ref()
            .map_or(ERR_NONE, |p| p.members.len() as i32)
    })?;
    linker.func_wrap(
        m,
        "party_member",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let member = {
                let Some(p) = c.data().snapshot.party.as_ref() else {
                    return Ok(ERR_NONE);
                };
                let Some(v) = usize::try_from(index).ok().and_then(|i| p.members.get(i)) else {
                    return Ok(ERR_ARG);
                };
                *v
            };
            let mut b = Vec::with_capacity(PARTY_MEMBER_BYTES);
            for v in [
                i32::from(member.character),
                i32::from(member.object),
                member.hp,
                member.max_hp,
                member.mp,
                member.max_mp,
                member.flags as i32,
            ] {
                b.extend(v.to_le_bytes());
            }
            for f in member.position.iter().chain([&member.yaw]) {
                b.extend(f.to_le_bytes());
            }
            write_bytes(&mut c, out, &b, "party_member")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "party_row", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some((row, set)) = c.data().snapshot.party.as_ref().map(|p| (p.row, p.row_set)) else {
            return Ok(ERR_NONE);
        };
        let b: Vec<u8> = row
            .iter()
            .flat_map(|&v| i32::from(v).to_le_bytes())
            .collect();
        write_bytes(&mut c, out, &b, "party_row")?;
        Ok(set as i32)
    })?;
    linker.func_wrap(m, "party_place", |c: C<'_>, kind: i32| {
        let Some(p) = c.data().snapshot.party.as_ref() else {
            return ERR_NONE;
        };
        usize::try_from(kind)
            .ok()
            .map_or(ERR_ARG, |t| p.place.get(t).map_or(0, |&o| i32::from(o)))
    })?;
    linker.func_wrap(
        m,
        "party_place_friends",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(friends) = c.data().snapshot.party.as_ref().map(|p| p.friends.clone()) else {
                return Ok(ERR_NONE);
            };
            let n = friends.len().min(cap.max(0) as usize);
            let b: Vec<u8> = friends[..n]
                .iter()
                .flat_map(|&o| i32::from(o).to_le_bytes())
                .collect();
            write_bytes(&mut c, out, &b, "party_place_friends")?;
            Ok(friends.len() as i32)
        },
    )?;
    linker.func_wrap(m, "party_object_character", |c: C<'_>, object: i32| {
        let Some(p) = c.data().snapshot.party.as_ref() else {
            return ERR_NONE;
        };
        p.characters
            .iter()
            .find(|(o, _)| i32::from(*o) == object)
            .map_or(ERR_ARG, |&(_, ch)| i32::from(ch))
    })?;
    linker.func_wrap(m, "party_join", |mut c: C<'_>, object: i32| {
        let h = c.data_mut();
        let Some(p) = h.snapshot.party.as_ref() else {
            return ERR_NONE;
        };
        let Some(&(object, _)) = p.characters.iter().find(|(o, _)| i32::from(*o) == object) else {
            return ERR_ARG;
        };
        let asked = h
            .req
            .party
            .iter()
            .filter(|op| matches!(op, frame::PartyOp::Join(_)))
            .count();
        if p.members.len() + asked >= frame::PARTY_MAX {
            return ERR_LIMIT;
        }
        party_op(h, frame::PartyOp::Join(object))
    })?;
    linker.func_wrap(m, "party_remove", |mut c: C<'_>, character: i32| {
        let h = c.data_mut();
        match member_character(h, character) {
            Some(ch) => party_op(h, frame::PartyOp::Remove(ch)),
            None => ERR_ARG,
        }
    })?;
    linker.func_wrap(m, "party_call", |mut c: C<'_>, character: i32| {
        let h = c.data_mut();
        match member_character(h, character) {
            Some(ch) => party_op(h, frame::PartyOp::Call(ch)),
            None => ERR_ARG,
        }
    })?;
    linker.func_wrap(m, "party_out", |mut c: C<'_>, character: i32, out: i32| {
        let h = c.data_mut();
        let Some(character) = member_character(h, character) else {
            return ERR_ARG;
        };
        party_op(h, frame::PartyOp::Out(character, out != 0))
    })?;
    Ok(())
}

/// `character` when it is a member of the party (ERR: None).
#[cfg(feature = "runtime")]
fn member_character(h: &Host, character: i32) -> Option<u8> {
    let p = h.snapshot.party.as_ref()?;
    let ch = u8::try_from(character).ok()?;
    p.members.iter().any(|m| m.character == ch).then_some(ch)
}

/// Queues a party change while the field runs.
#[cfg(feature = "runtime")]
fn party_op(h: &mut Host, op: frame::PartyOp) -> i32 {
    let running = h.snapshot.field & frame::field::RUNNING != 0;
    if h.snapshot.party.is_none() || !running {
        return ERR_NONE;
    }
    if h.req.party.len() >= PARTY_OPS {
        return ERR_LIMIT;
    }
    h.req.party.push(op);
    0
}

/// The most bones `model_pose` takes.
pub const POSE_BONES: usize = 512;

/// Host API 1.6: a model in a pose the mod gives, the LAN (`net`) and the
/// session asks (`session`). [rewrite design: the original has no mods]
#[cfg(feature = "runtime")]
fn session_net(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    use crate::net;
    use crate::session::{self, Travel};
    linker.func_wrap(
        m,
        "model_pose",
        |mut c: C<'_>,
         ptr: i32,
         len: i32,
         matrix: i32,
         bones: i32,
         count: i32,
         flags: i32|
         -> Result<i32> {
            let Some(name) = read_model_name(&mut c, ptr, len, "model_pose")? else {
                return Ok(ERR_ARG);
            };
            let b = read_bytes(&mut c, matrix, 64, "model_pose")?;
            let matrix: [f32; 16] = std::array::from_fn(|i| f32_at(&b, i * 4));
            let Some(n) = usize::try_from(count)
                .ok()
                .filter(|n| (1..=POSE_BONES).contains(n))
            else {
                return Ok(ERR_ARG);
            };
            let b = read_bytes(&mut c, bones, (n * 64) as i32, "model_pose")?;
            let pose: Vec<[f32; 16]> = (0..n)
                .map(|k| std::array::from_fn(|i| f32_at(&b, k * 64 + i * 4)))
                .collect();
            if matrix
                .iter()
                .chain(pose.iter().flatten())
                .any(|v| !v.is_finite())
                || flags & !MODEL_LIT != 0
            {
                return Ok(ERR_ARG);
            }
            let req = &mut c.data_mut().req;
            if req.models.len() >= MODELS {
                return Ok(ERR_LIMIT);
            }
            req.models.push(frame::ModelDraw {
                name,
                matrix,
                motion: None,
                lit: flags & MODEL_LIT != 0,
                bones: Some(Arc::new(pose)),
                shadow: false,
                clip: None,
            });
            Ok(0)
        },
    )?;
    // The LAN.
    linker.func_wrap(m, "net_open", |mut c: C<'_>, port: i32| {
        let Ok(port) = u16::try_from(port) else {
            return ERR_ARG;
        };
        if port != 0 && port < 1024 {
            return ERR_ARG;
        }
        match c.data_mut().net.open(port) {
            Ok(h) => h as i32,
            Err(e) if e.kind() == std::io::ErrorKind::OutOfMemory => ERR_LIMIT,
            Err(e) => {
                c.data_mut().log(2, &format!("net_open({port}): {e}"));
                ERR_IO
            }
        }
    })?;
    linker.func_wrap(m, "net_close", |mut c: C<'_>, handle: i32| {
        c.data_mut().net.close(handle);
    })?;
    linker.func_wrap(m, "net_port", |c: C<'_>, handle: i32| {
        c.data().net.port(handle).map_or(ERR_ARG, i32::from)
    })?;
    linker.func_wrap(
        m,
        "net_send",
        |mut c: C<'_>, handle: i32, to: i32, data: i32, len: i32| -> Result<i32> {
            let addr = read_bytes(&mut c, to, net::ADDR_BYTES as i32, "net_send")?;
            if !(0..=net::PACKET as i32).contains(&len) {
                return Ok(ERR_ARG);
            }
            let bytes = read_bytes(&mut c, data, len, "net_send")?;
            let Some(to) = net::decode(&addr) else {
                return Ok(ERR_ARG);
            };
            Ok(match c.data_mut().net.send(handle, to, &bytes) {
                Ok(n) => n as i32,
                Err(None) => ERR_ARG,
                Err(Some(_)) => ERR_IO,
            })
        },
    )?;
    linker.func_wrap(
        m,
        "net_recv",
        |mut c: C<'_>, handle: i32, out: i32, cap: i32, from: i32| -> Result<i32> {
            let mut buf = vec![0u8; net::PACKET];
            let got = match c.data_mut().net.recv(handle, &mut buf) {
                Ok(g) => g,
                Err(None) => return Ok(ERR_ARG),
                Err(Some(_)) => return Ok(ERR_IO),
            };
            let Some((n, sender)) = got else {
                return Ok(0);
            };
            // A packet longer than `cap` is cut: what fits is given.
            let n = n.min(cap.max(0) as usize);
            write_bytes(&mut c, out, &buf[..n], "net_recv")?;
            write_bytes(&mut c, from, &net::encode(sender), "net_recv")?;
            Ok(n as i32)
        },
    )?;
    linker.func_wrap(m, "net_local_ip", |mut c: C<'_>, out: i32| -> Result<i32> {
        match net::local_ip() {
            Some(ip) => {
                write_bytes(&mut c, out, &ip.octets(), "net_local_ip")?;
                Ok(0)
            }
            None => Ok(ERR_MISSING),
        }
    })?;
    // The session.
    linker.func_wrap(m, "title_continue", |c: C<'_>| {
        if c.data().snapshot.screen != frame::screen::TITLE {
            return ERR_NONE;
        }
        session::ask_title_continue();
        0
    })?;
    linker.func_wrap(
        m,
        "travel",
        |_c: C<'_>, world: i32, area: i32, entrance: i32| {
            let Some((world, area, entrance)) = session::place(world, area, entrance) else {
                return ERR_ARG;
            };
            session::ask_travel(Travel::Area {
                world,
                area,
                entrance,
                programs: session::OWN_PROGRAMS,
            });
            0
        },
    )?;
    linker.func_wrap(m, "travel_world_map", |_c: C<'_>| {
        session::ask_travel(Travel::WorldMap);
        0
    })?;
    linker.func_wrap(m, "debug_menu_allow", |c: C<'_>, on: i32| {
        session::allow_debug_menu(c.data().owner, on != 0);
    })?;
    Ok(())
}

/// Host API 1.7: other players' Soras and ships (`players`), and the
/// entrance the field came in by (`session`).
#[cfg(feature = "runtime")]
fn players(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    use crate::players::{self, Ask, ENEMY_BYTES, EnemiesAsk, SLOTS, STATE_BYTES};
    // A slot of another player: 1 to 3.
    let other = |slot: i32| {
        u8::try_from(slot)
            .ok()
            .filter(|s| (1..SLOTS as u8).contains(s))
    };
    linker.func_wrap(m, "area_entrance", |_c: C<'_>| {
        // World, area and entrance together, so a mod never pairs a new
        // area with the last one's entrance.
        crate::session::here().map_or(ERR_NONE, |(w, a, e)| {
            i32::from(w) << 16 | i32::from(a) << 8 | i32::from(e)
        })
    })?;
    // Host API 1.10: another player drawn in the mod's pose.
    linker.func_wrap(
        m,
        "other_pose",
        move |mut c: C<'_>, slot: i32, ptr: i32, count: i32, flags: i32| -> Result<i32> {
            let Some(slot) = other(slot) else {
                return Ok(ERR_ARG);
            };
            players::touch(c.data().owner);
            if count <= 0 {
                players::set_pose(slot, None);
                return Ok(0);
            }
            if count > 1024 {
                return Ok(ERR_LIMIT);
            }
            let b = read_bytes(&mut c, ptr, count * 64, "other_pose")?;
            let bones: Vec<[f32; 16]> = b
                .as_chunks::<64>()
                .0
                .iter()
                .map(|m| std::array::from_fn(|i| f32_at(m, i * 4)))
                .collect();
            if bones.iter().flatten().any(|v| !v.is_finite()) {
                return Ok(ERR_ARG);
            }
            players::set_pose(
                slot,
                Some(players::Pose {
                    bones: Arc::new(bones),
                    hide_weapon: flags & 1 != 0,
                }),
            );
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "player_state",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(state) = players::mine() else {
                return Ok(ERR_NONE);
            };
            if cap < state.len() as i32 {
                return Ok(ERR_LIMIT);
            }
            write_bytes(&mut c, out, &state, "player_state")?;
            Ok(state.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "other_show",
        move |mut c: C<'_>, slot: i32, tick: i32, ptr: i32, len: i32| -> Result<i32> {
            let Some(slot) = other(slot) else {
                return Ok(ERR_ARG);
            };
            if !(1..=STATE_BYTES as i32).contains(&len) {
                return Ok(ERR_ARG);
            }
            let state = read_bytes(&mut c, ptr, len, "other_show")?;
            players::touch(c.data().owner);
            players::ask(Ask::Show {
                slot,
                tick: tick as u32,
                state,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "other_hide", move |c: C<'_>, slot: i32| {
        let Some(slot) = other(slot) else {
            return ERR_ARG;
        };
        players::touch(c.data().owner);
        players::ask(Ask::Hide { slot });
        0
    })?;
    linker.func_wrap(
        m,
        "other_at",
        move |mut c: C<'_>, slot: i32, out: i32| -> Result<i32> {
            let Some(slot) = other(slot) else {
                return Ok(ERR_ARG);
            };
            let Some(s) = players::shown(slot) else {
                return Ok(ERR_MISSING);
            };
            let [sx, sy] = s.screen.unwrap_or([0., 0.]);
            write_f32s(
                &mut c,
                out,
                &[s.at[0], s.at[1], s.at[2], s.yaw, s.top, sx, sy],
                "other_at",
            )?;
            Ok(flag(s.screen.is_some()))
        },
    )?;
    linker.func_wrap(
        m,
        "other_gauge",
        move |mut c: C<'_>, slot: i32, out: i32| -> Result<i32> {
            let Some(slot) = other(slot) else {
                return Ok(ERR_ARG);
            };
            let Some(at) = players::gauge(slot) else {
                return Ok(ERR_MISSING);
            };
            write_f32s(&mut c, out, &at, "other_gauge")?;
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "ship_state", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some(at) = players::ship() else {
            return Ok(ERR_NONE);
        };
        write_f32s(&mut c, out, &at, "ship_state")?;
        Ok(0)
    })?;
    linker.func_wrap(
        m,
        "other_ship",
        move |mut c: C<'_>, slot: i32, tick: i32, ptr: i32| -> Result<i32> {
            let Some(slot) = other(slot) else {
                return Ok(ERR_ARG);
            };
            let b = read_bytes(&mut c, ptr, 16, "other_ship")?;
            let at: [f32; 4] = std::array::from_fn(|i| f32_at(&b, i * 4));
            if at.iter().any(|v| !v.is_finite()) {
                return Ok(ERR_ARG);
            }
            players::touch(c.data().owner);
            players::ask(Ask::Ship {
                slot,
                tick: tick as u32,
                at,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "other_ship_hide", move |c: C<'_>, slot: i32| {
        let Some(slot) = other(slot) else {
            return ERR_ARG;
        };
        players::touch(c.data().owner);
        players::ask(Ask::HideShip { slot });
        0
    })?;
    linker.func_wrap(
        m,
        "enemies_state",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(bytes) = players::enemies() else {
                return Ok(ERR_NONE);
            };
            if cap < bytes.len() as i32 {
                return Ok(ERR_LIMIT);
            }
            write_bytes(&mut c, out, &bytes, "enemies_state")?;
            Ok(bytes.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "enemies_show",
        |mut c: C<'_>, me: i32, tick: i32, ptr: i32, len: i32| -> Result<i32> {
            if !(1..=ENEMY_BYTES as i32).contains(&len) || !(0..SLOTS as i32).contains(&me) {
                return Ok(ERR_ARG);
            }
            let bytes = read_bytes(&mut c, ptr, len, "enemies_show")?;
            players::touch(c.data().owner);
            players::ask_enemies(EnemiesAsk::Show {
                me: me as u8,
                tick: tick as u32,
                bytes,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(m, "enemies_hide", |c: C<'_>| {
        players::touch(c.data().owner);
        players::ask_enemies(EnemiesAsk::Hide);
        0
    })?;
    linker.func_wrap(m, "players_seat", |c: C<'_>, seat: i32| {
        if !(-1..SLOTS as i32).contains(&seat) {
            return ERR_ARG;
        }
        players::touch(c.data().owner);
        players::set_seat(u8::try_from(seat).ok());
        0
    })?;
    linker.func_wrap(
        m,
        "players_face",
        |mut c: C<'_>, seat: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(seat) = u8::try_from(seat).ok().filter(|s| usize::from(*s) < SLOTS) else {
                return Ok(ERR_ARG);
            };
            let Some(bytes) = players::face(seat) else {
                return Ok(ERR_NONE);
            };
            if cap < bytes.len() as i32 {
                return Ok(ERR_LIMIT);
            }
            write_bytes(&mut c, out, &bytes, "players_face")?;
            Ok(bytes.len() as i32)
        },
    )?;
    duel(linker, m, other)
}

/// Host API 1.9: this game's Sora against the other players' (`duel`, in
/// the `players` group; `crate::duel`).
#[cfg(feature = "runtime")]
fn duel(
    linker: &mut Linker<Host>,
    m: &str,
    other: impl Fn(i32) -> Option<u8> + Copy + Send + Sync + 'static,
) -> Result<()> {
    use crate::duel::{self, HIT_BYTES, Rules};
    linker.func_wrap(
        m,
        "duel_set",
        |c: C<'_>, mask: i32, damage: i32, magic: i32, hit_cap: i32, flags: i32| {
            // Slots 1 to 3 only.
            if mask & !0b1110 != 0 {
                return ERR_ARG;
            }
            crate::players::touch(c.data().owner);
            if mask == 0 {
                duel::set(None);
                return 0;
            }
            let Some(rules) = Rules::from_mod(damage, magic, hit_cap, flags) else {
                return ERR_ARG;
            };
            duel::set(Some((mask as u8, rules)));
            0
        },
    )?;
    linker.func_wrap(
        m,
        "duel_hits",
        move |mut c: C<'_>, slot: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(slot) = other(slot) else {
                return Ok(ERR_ARG);
            };
            let Some(bytes) = duel::out(slot) else {
                return Ok(ERR_NONE);
            };
            if cap < bytes.len() as i32 {
                return Ok(ERR_LIMIT);
            }
            write_bytes(&mut c, out, &bytes, "duel_hits")?;
            Ok(bytes.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "duel_take",
        move |mut c: C<'_>, slot: i32, ptr: i32, len: i32| -> Result<i32> {
            let Some(slot) = other(slot) else {
                return Ok(ERR_ARG);
            };
            if !(1..=HIT_BYTES as i32).contains(&len) {
                return Ok(ERR_ARG);
            }
            let bytes = read_bytes(&mut c, ptr, len, "duel_take")?;
            crate::players::touch(c.data().owner);
            duel::take_in(slot, bytes);
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "duel_tally",
        move |mut c: C<'_>, slot: i32, out: i32| -> Result<i32> {
            let Some(slot) = other(slot) else {
                return Ok(ERR_ARG);
            };
            let t = duel::tally(slot);
            let bytes: Vec<u8> = [t.landed, t.taken, t.damage]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            write_bytes(&mut c, out, &bytes, "duel_tally")?;
            Ok(flag(duel::settings().is_some()))
        },
    )?;
    linker.func_wrap(m, "duel_refill", |c: C<'_>| {
        crate::players::touch(c.data().owner);
        duel::ask_refill();
        0
    })?;
    linker.func_wrap(m, "duel_speed", |c: C<'_>, hundredths: i32| {
        // 0 (the game's own) or 10 to 100.
        if hundredths != 0 && !(10..=100).contains(&hundredths) {
            return ERR_ARG;
        }
        crate::players::touch(c.data().owner);
        duel::set_speed(hundredths as u16);
        0
    })?;
    linker.func_wrap(
        m,
        "duel_effect",
        |c: C<'_>, id: i32, x: f32, y: f32, z: f32| {
            // The system effects the field plays (a hit's flash, a
            // level-up's sparkle): 0 to 63.
            if !(0..64).contains(&id) || ![x, y, z].iter().all(|v| v.is_finite()) {
                return ERR_ARG;
            }
            if duel::settings().is_none() {
                return ERR_NONE;
            }
            crate::players::touch(c.data().owner);
            // At most 16 wait for the field; one past that is dropped and
            // still answers 0 (1.11's answer, kept).
            duel::add_effect(id as u16, [x, y, z]);
            0
        },
    )?;
    Ok(())
}

/// `pad_state`'s bytes: the buttons held (u32, one bit per button code) and
/// the six axes (f32 each).
pub const PAD_STATE_BYTES: usize = 28;
/// Changes to the room's enemies, system effects and rumbles one mod may
/// ask for in a tick; the longest rumble, in ticks.
pub const ENEMY_OPS: usize = 16;
pub const EFFECTS: usize = 16;
pub const RUMBLES: usize = 4;
pub const RUMBLE_TICKS: i32 = 600;
/// The most bytes one of a mod's own files (`assets/`) may hold to be read
/// with `asset_read`; never more than the mod's memory limit.
pub const ASSET_BYTES: u64 = 64 << 20;
/// The most bytes of a picture file `texture_load` and `texture_asset`
/// take.
pub const TEXTURE_FILE: usize = 16 << 20;
/// The longest path of an asset, bytes.
pub const ASSET_PATH: usize = 260;

/// A mod's path of one of its own files, under its `assets/` folder, as the
/// game lists them (`/` between the parts): None for a path that is empty,
/// too long, names a drive, starts at a root, or has a `.` or `..` part.
pub fn asset_path(written: &str) -> Option<String> {
    let path = written.replace('\\', "/");
    let plain = !path.is_empty()
        && path.len() <= ASSET_PATH
        && !path.contains(':')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
    plain.then_some(path)
}

/// A clip made of a `.wav` or `.ogg` file's bytes (`sound_load`,
/// `sound_asset`): its id, with its channels, rate and frames written to
/// `info`. -1 for a file that cannot be decoded (the log says why), -3 past
/// the mod's clips.
#[cfg(feature = "runtime")]
fn sound_from(
    c: &mut C<'_>,
    bytes: &[u8],
    (loop_start, loop_end): (i32, i32),
    info: i32,
    what: &str,
) -> Result<i32> {
    let decoded = match crate::decode::decode(bytes) {
        Ok(d) => d,
        Err(why) => {
            eprintln!("[mod {}] {what}: {why}.", c.data().name);
            return Ok(ERR_ARG);
        }
    };
    let channels = decoded.channels as usize;
    let frames = decoded.samples.len() / channels;
    let h = c.data();
    if h.sounds >= SOUNDS as u32 || h.sound_samples + decoded.samples.len() > SOUND_SAMPLES {
        return Ok(ERR_LIMIT);
    }
    let mut out = [0u8; 12];
    out[..4].copy_from_slice(&(channels as i32).to_le_bytes());
    out[4..8].copy_from_slice(&(decoded.rate as i32).to_le_bytes());
    out[8..].copy_from_slice(&(frames as i32).to_le_bytes());
    write_bytes(c, info, &out, what)?;
    let looped = (loop_start >= 0 && loop_end > loop_start && loop_end as usize <= frames)
        .then_some((loop_start as u32, loop_end as u32));
    let h = c.data_mut();
    h.sounds += 1;
    h.sound_samples += decoded.samples.len();
    let id = h.sounds;
    h.req.sounds.push(SoundOp::Create {
        id,
        channels: decoded.channels,
        rate: decoded.rate,
        samples: decoded.samples.into(),
        looped,
    });
    Ok(id as i32)
}

/// A texture made of a picture file's bytes (`texture_load`,
/// `texture_asset`): a PNG, or a DDS of the kinds the game's own pictures
/// and mods' pictures are (`data::hd_image`). Its id, with its width and
/// height written to `out`. -1 for bytes that are no such picture (the log
/// says why), -3 past the mod's textures or over `TEXTURE_SIDE` a side.
#[cfg(feature = "runtime")]
fn texture_from(c: &mut C<'_>, bytes: &[u8], out: i32, what: &str) -> Result<i32> {
    if c.data().textures.len() >= TEXTURES {
        return Ok(ERR_LIMIT);
    }
    // Its header's size first: a small file can name a picture of hundreds
    // of megabytes, and decoding is the host's own work, which the mod's
    // tick time does not stop.
    if let Some((width, height)) = picture_size(bytes)
        && (width > TEXTURE_SIDE || height > TEXTURE_SIDE)
    {
        eprintln!(
            "[mod {}] {what}: the picture is {width} x {height}; a texture is at most {TEXTURE_SIDE} a side.",
            c.data().name
        );
        return Ok(ERR_LIMIT);
    }
    let picture = match data::hd_image::decode_hd_image(bytes, bytes.len()) {
        Ok(p) => p,
        Err(why) => {
            eprintln!("[mod {}] {what}: {why}.", c.data().name);
            return Ok(ERR_ARG);
        }
    };
    let (width, height) = (picture.width, picture.height);
    if width > TEXTURE_SIDE || height > TEXTURE_SIDE {
        eprintln!(
            "[mod {}] {what}: the picture is {width} x {height}; a texture is at most {TEXTURE_SIDE} a side.",
            c.data().name
        );
        return Ok(ERR_LIMIT);
    }
    let mut size = [0u8; 8];
    size[..4].copy_from_slice(&(width as i32).to_le_bytes());
    size[4..].copy_from_slice(&(height as i32).to_le_bytes());
    write_bytes(c, out, &size, what)?;
    let h = c.data_mut();
    let id = h.next_texture;
    h.next_texture += 1;
    h.textures.insert(id, (width, height));
    h.req.textures.push(TextureOp::Put {
        id,
        width,
        height,
        rgba: Arc::new(picture.pixels_rgba),
    });
    Ok(id as i32)
}

/// The width and height a picture file's header names (a PNG's first
/// chunk, a DDS's header), without decoding it; None for neither.
pub fn picture_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let word = |at: usize| -> Option<[u8; 4]> { bytes.get(at..at + 4)?.try_into().ok() };
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.get(12..16) == Some(b"IHDR") {
        Some((u32::from_be_bytes(word(16)?), u32::from_be_bytes(word(20)?)))
    } else if bytes.starts_with(b"DDS ") {
        Some((u32::from_le_bytes(word(16)?), u32::from_le_bytes(word(12)?)))
    } else {
        None
    }
}

/// `effect_play`: the system effects are numbered below this.
pub const SYSTEM_EFFECTS: i32 = 64;
/// `sound_play_at`: the room's sounds are at their full volume within this
/// distance of the camera (the game's own rule, `audio::spatial`), a sound
/// behind the camera loses up to this share, and the range of a room that
/// names none.
pub const SOUND_FULL_RANGE: f32 = 560.;
pub const SOUND_REAR_CUT: f32 = 0.18;
pub const SOUND_RANGE: f32 = 3550.;

/// This game's version as one number: major << 16 | minor << 8 | patch.
pub fn game_version() -> i32 {
    let mut parts = env!("CARGO_PKG_VERSION")
        .split('.')
        .map(|p| p.parse::<i32>().unwrap_or(0).clamp(0, 255));
    let mut next = || parts.next().unwrap_or(0);
    next() << 16 | next() << 8 | next()
}

/// A sound at `at` as the camera hears it (`sound_play_at`): the volume's
/// share and the pan. The game's rule for its own placed sounds
/// (`audio::spatial::Listener::place`): full within `SOUND_FULL_RANGE`,
/// then falling in a line to none at `range`; up to `SOUND_REAR_CUT` less
/// behind the camera; the pan is its side.
pub fn heard(camera: &[f32; 16], at: [f32; 3], range: f32) -> (f32, f32) {
    let o = [at[0] - camera[12], at[1] - camera[13], at[2] - camera[14]];
    let axis = |k: usize| o[0] * camera[k] + o[1] * camera[k + 1] + o[2] * camera[k + 2];
    // The camera's space: +X right, +Y up, -Z forward.
    let rel = [axis(0), axis(4), axis(8)];
    let d = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
    let range = if range > SOUND_FULL_RANGE {
        range
    } else {
        SOUND_RANGE
    };
    if d >= range {
        return (0., 0.);
    }
    let mut v = if d >= SOUND_FULL_RANGE {
        1. - (d - SOUND_FULL_RANGE) / (range - SOUND_FULL_RANGE)
    } else {
        1.
    };
    use std::f32::consts::{FRAC_PI_2, PI};
    let mut a = rel[2].atan2(rel[0]) + FRAC_PI_2;
    if a >= PI {
        a -= 2. * PI;
    }
    let mut s = (a.abs() - FRAC_PI_2).sin();
    if s >= 0. {
        let e = rel[1].atan2(rel[2]);
        let f = 2. * (1. - e / FRAC_PI_2);
        if f <= 1. {
            s *= f;
        }
        v *= (1. - SOUND_REAR_CUT * s).max(0.);
    }
    (v, if d > 1e-6 { rel[0] / d } else { 0. })
}

/// Host API 1.13: the host's minor version and the game's, an event's hold
/// on the field in `field_state`, every controller and its motors, typed
/// text, a text's size, a sound at a place, an enemy's state and the
/// lock-on's target, changes to enemies, Sora's numbers and equipment, a
/// setting written from code, and a system effect outside a duel.
/// [rewrite design: the original has no mods]
#[cfg(feature = "runtime")]
fn added_1_13(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "api_minor", |_: C<'_>| crate::HOST_API.minor as i32)?;
    linker.func_wrap(m, "game_version", |_: C<'_>| game_version())?;
    // Input.
    linker.func_wrap(m, "pad_count", |c: C<'_>| {
        c.data().snapshot.pads.len() as i32
    })?;
    linker.func_wrap(
        m,
        "pad_state",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(pad) = usize::try_from(index)
                .ok()
                .and_then(|i| c.data().snapshot.pads.get(i).copied())
            else {
                return Ok(0);
            };
            let mut b = Vec::with_capacity(PAD_STATE_BYTES);
            b.extend(pad.down.to_le_bytes());
            b.extend(f32s(&pad.axes));
            write_bytes(&mut c, out, &b, "pad_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "pad_rumble",
        |mut c: C<'_>, index: i32, strong: f32, weak: f32, ticks: i32| -> i32 {
            if !strong.is_finite() || !weak.is_finite() || !(1..=RUMBLE_TICKS).contains(&ticks) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            let Some(pad) = u8::try_from(index)
                .ok()
                .filter(|i| usize::from(*i) < h.snapshot.pads.len())
            else {
                return ERR_MISSING;
            };
            if h.req.rumble.len() >= RUMBLES {
                return ERR_LIMIT;
            }
            h.req.rumble.push(frame::Rumble {
                pad,
                strong: strong.clamp(0., 1.),
                weak: weak.clamp(0., 1.),
                ticks: ticks as u16,
            });
            0
        },
    )?;
    linker.func_wrap(
        m,
        "text_typed",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let typed = c.data().snapshot.typed.clone();
            // What fits, to the end of a whole character.
            let mut n = typed.len().min(cap.max(0) as usize);
            while !typed.is_char_boundary(n) {
                n -= 1;
            }
            write_bytes(&mut c, out, &typed.as_bytes()[..n], "text_typed")?;
            Ok(typed.len() as i32)
        },
    )?;
    // HUD.
    linker.func_wrap(
        m,
        "hud_text_size",
        |mut c: C<'_>, size: f32, face: i32, ptr: i32, len: i32, out: i32| -> Result<i32> {
            if !(1. ..=400.).contains(&size) {
                return Ok(ERR_ARG);
            }
            // As `hud_text` draws it: no control characters, `TEXT_CHARS`.
            let text: String = read_text(&mut c, ptr, len, TEXT_CHARS * 4, "hud_text_size")?
                .chars()
                .filter(|ch| !ch.is_control())
                .take(TEXT_CHARS)
                .collect();
            let Some(measure) = c.data().snapshot.measure.clone() else {
                return Ok(ERR_NONE);
            };
            let size = (measure.0)(face.clamp(0, 4) as u8, size, &text);
            write_f32s(&mut c, out, &size, "hud_text_size")?;
            Ok(1)
        },
    )?;
    // Sound.
    linker.func_wrap(
        m,
        "sound_play_at",
        |mut c: C<'_>, id: i32, gain: f32, pitch: f32, x: f32, y: f32, z: f32| -> i32 {
            let h = c.data_mut();
            if !(1..=h.sounds as i32).contains(&id)
                || ![gain, pitch, x, y, z].iter().all(|v| v.is_finite())
            {
                return ERR_ARG;
            }
            let Some(camera) = h.snapshot.camera else {
                return ERR_NONE;
            };
            let (share, pan) = heard(&camera.matrix, [x, y, z], h.snapshot.sound_range);
            h.next_voice = h.next_voice.wrapping_add(1).max(1);
            let voice = h.next_voice;
            h.req.sounds.push(SoundOp::Play {
                id: id as u32,
                voice,
                gain: gain.clamp(0., 4.) * share,
                pitch: pitch.clamp(0.125, 8.),
                pan: pan.clamp(-1., 1.),
            });
            voice as i32
        },
    )?;
    // Enemies.
    linker.func_wrap(
        m,
        "enemy_state",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(e) = usize::try_from(index)
                .ok()
                .and_then(|i| c.data().snapshot.enemies.get(i).cloned())
            else {
                return Ok(0);
            };
            let b: Vec<u8> = [e.motion, e.act, e.elapsed, e.flags as i32]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            write_bytes(&mut c, out, &b, "enemy_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "lock_target", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some(t) = c.data().snapshot.lock else {
            return Ok(0);
        };
        let b: Vec<u8> = [t.id as i32, t.held as i32, i32::from(t.kind)]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        write_bytes(&mut c, out, &b, "lock_target")?;
        Ok(1)
    })?;
    // Changes to the room's enemies (`spawn`), while the field runs.
    fn enemy_op(c: &mut C<'_>, id: i32, op: impl FnOnce(u32) -> frame::EnemyOp) -> i32 {
        let h = c.data_mut();
        if h.snapshot.field & frame::field::RUNNING == 0 {
            return ERR_NONE;
        }
        if !h.snapshot.enemies.iter().any(|e| e.id == id as u32) {
            return ERR_MISSING;
        }
        if h.req.enemy_ops.len() >= ENEMY_OPS {
            return ERR_LIMIT;
        }
        h.req.enemy_ops.push(op(id as u32));
        0
    }
    linker.func_wrap(m, "enemy_set_hp", |mut c: C<'_>, id: i32, hp: i32| {
        enemy_op(&mut c, id, |id| frame::EnemyOp::SetHp(id, hp.max(0)))
    })?;
    linker.func_wrap(
        m,
        "enemy_move",
        |mut c: C<'_>, id: i32, x: f32, y: f32, z: f32| {
            if ![x, y, z].iter().all(|v| v.is_finite()) {
                return ERR_ARG;
            }
            enemy_op(&mut c, id, |id| frame::EnemyOp::Move(id, [x, y, z]))
        },
    )?;
    linker.func_wrap(m, "enemy_remove", |mut c: C<'_>, id: i32| {
        // Only an enemy a mod brought in: the area's own stay its own
        // (their rooms and missions count them).
        let s = &c.data().snapshot;
        if s.field & frame::field::RUNNING == 0 {
            return ERR_NONE;
        }
        let own = s
            .enemies
            .iter()
            .any(|e| e.id == id as u32 && e.flags & frame::enemy_flag::BROUGHT == 0);
        if own {
            return ERR_ARG;
        }
        enemy_op(&mut c, id, frame::EnemyOp::Remove)
    })?;
    // Sora's numbers and equipment, and the Drive gauge's part (`save`).
    linker.func_wrap(
        m,
        "player_stats",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let Some(stats) = c.data().snapshot.save.as_ref().and_then(|s| s.stats) else {
                return Ok(ERR_NONE);
            };
            let values = stats.values();
            let n = values.len().min(cap.max(0) as usize);
            let b: Vec<u8> = values[..n].iter().flat_map(|v| v.to_le_bytes()).collect();
            write_bytes(&mut c, out, &b, "player_stats")?;
            Ok(values.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "equipment",
        |mut c: C<'_>, kind: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(worn) = c.data().snapshot.save.as_ref().map(|s| s.equipment.clone()) else {
                return Ok(ERR_NONE);
            };
            let Some(list) = usize::try_from(kind).ok().and_then(|k| worn.get(k)) else {
                return Ok(ERR_ARG);
            };
            let n = list.len().min(cap.max(0) as usize);
            let b: Vec<u8> = list[..n]
                .iter()
                .flat_map(|v| i32::from(*v).to_le_bytes())
                .collect();
            write_bytes(&mut c, out, &b, "equipment")?;
            Ok(list.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "drive_gauge_fill",
        |mut c: C<'_>, part: i32, level: i32| {
            let Some(max) = c.data().snapshot.save.as_ref().map(|s| s.drive[2]) else {
                return ERR_NONE;
            };
            if !(0..100).contains(&part) || !(0..=i32::from(max)).contains(&level) {
                return ERR_ARG;
            }
            save_op(&mut c, frame::SaveOp::DriveFill(part as u8, level as u8))
        },
    )?;
    // Settings written from code: brought into the option's range, shown in
    // the camp menu and kept as the player's own changes are.
    linker.func_wrap(
        m,
        "settings_set",
        |mut c: C<'_>, ptr: i32, len: i32, value: i32| -> Result<i32> {
            let Some(addr) = read_setting_addr(&mut c, ptr, len)? else {
                return Ok(ERR_ARG);
            };
            let Ok(mut s) = c.data().settings.lock() else {
                return Ok(ERR_ARG);
            };
            let Some((page, option)) = s.find(&addr) else {
                return Ok(ERR_ARG);
            };
            // Written to its file once, after the mod's tick.
            s.set_later(page, option, value);
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "settings_value",
        |mut c: C<'_>, ptr: i32, len: i32, out: i32| -> Result<i32> {
            let Some(addr) = read_setting_addr(&mut c, ptr, len)? else {
                return Ok(ERR_ARG);
            };
            let v = c.data().settings.lock().ok().and_then(|s| s.get(&addr));
            let Some(v) = v else {
                return Ok(ERR_ARG);
            };
            write_bytes(&mut c, out, &v.to_le_bytes(), "settings_value")?;
            Ok(1)
        },
    )?;
    // One of the field's system effects at a place (as `duel_effect`, with
    // no duel needed).
    linker.func_wrap(
        m,
        "effect_play",
        |mut c: C<'_>, id: i32, x: f32, y: f32, z: f32| {
            if !(0..SYSTEM_EFFECTS).contains(&id) || ![x, y, z].iter().all(|v| v.is_finite()) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if h.snapshot.field & frame::field::RUNNING == 0 {
                return ERR_NONE;
            }
            if h.req.effects.len() >= EFFECTS {
                return ERR_LIMIT;
            }
            h.req.effects.push((id as u16, [x, y, z]));
            0
        },
    )?;
    // The mod's own files, under its `assets/` folder.
    linker.func_wrap(m, "asset_count", |c: C<'_>| c.data().assets.len() as i32)?;
    linker.func_wrap(
        m,
        "asset_name",
        |mut c: C<'_>, index: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(name) = usize::try_from(index)
                .ok()
                .and_then(|i| c.data().assets.get(i))
                .map(|(path, _)| path.clone())
            else {
                return Ok(ERR_NONE);
            };
            let n = name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &name.as_bytes()[..n], "asset_name")?;
            Ok(name.len() as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "asset_size",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i64> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "asset_size")?;
            let h = c.data();
            Ok(match h.asset_index(&path) {
                Ok(index) => h.asset_len(index).map_or(ERR_IO as i64, |n| n as i64),
                Err(e) => e as i64,
            })
        },
    )?;
    linker.func_wrap(
        m,
        "asset_read",
        |mut c: C<'_>, ptr: i32, len: i32, offset: i64, out: i32, out_len: i32| -> Result<i32> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "asset_read")?;
            if offset < 0 || out_len < 0 || out_len as usize > IO_CHUNK {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            let index = match h.asset_index(&path) {
                Ok(i) => i,
                Err(e) => return Ok(e),
            };
            // The read that finds the end (a "read until 0" loop's last)
            // needs no bytes: the file is not unpacked again for it.
            let open = h.open_asset.as_ref().is_some_and(|(i, _)| *i == index);
            if !open
                && h.asset_len(index)
                    .is_some_and(|n| n <= h.asset_limit && offset as u64 >= n)
            {
                return Ok(0);
            }
            let bytes = match h.asset_bytes(index, ASSET_BYTES) {
                Ok(b) => b,
                Err(e) => return Ok(e),
            };
            let from = (offset as u64).min(bytes.len() as u64) as usize;
            let to = from.saturating_add(out_len as usize).min(bytes.len());
            // Kept whole until its end is read, so a packed file read in
            // parts is unpacked once.
            h.open_asset = (to < bytes.len()).then(|| (index, bytes.clone()));
            write_bytes(&mut c, out, &bytes[from..to], "asset_read")?;
            Ok((to - from) as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "texture_load",
        |mut c: C<'_>, ptr: i32, len: i32, out: i32| -> Result<i32> {
            if !(1..=TEXTURE_FILE as i32).contains(&len) {
                return Ok(ERR_ARG);
            }
            let bytes = read_bytes(&mut c, ptr, len, "texture_load")?;
            texture_from(&mut c, &bytes, out, "texture_load")
        },
    )?;
    linker.func_wrap(
        m,
        "texture_asset",
        |mut c: C<'_>, ptr: i32, len: i32, out: i32| -> Result<i32> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "texture_asset")?;
            let h = c.data_mut();
            let bytes = match h
                .asset_index(&path)
                .and_then(|i| h.asset_bytes(i, TEXTURE_FILE as u64))
            {
                Ok(b) => b,
                Err(e) => return Ok(e),
            };
            texture_from(&mut c, &bytes, out, "texture_asset")
        },
    )?;
    linker.func_wrap(
        m,
        "sound_asset",
        |mut c: C<'_>,
         ptr: i32,
         len: i32,
         loop_start: i32,
         loop_end: i32,
         info: i32|
         -> Result<i32> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "sound_asset")?;
            let h = c.data_mut();
            let bytes = match h
                .asset_index(&path)
                .and_then(|i| h.asset_bytes(i, SOUND_FILE as u64))
            {
                Ok(b) => b,
                Err(e) => return Ok(e),
            };
            sound_from(&mut c, &bytes, (loop_start, loop_end), info, "sound_asset")
        },
    )?;
    Ok(())
}

/// Host API 1.14: a mod's own models and fonts from its `assets/` folder,
/// a texture of the mod's on a model it shows, and music.
pub const MODEL_ASSETS: usize = 8;
/// The largest model file (and motion set) `model_asset` reads (16 MiB).
pub const MODEL_FILE: usize = 16 << 20;
/// The textures one mod may have put on models, and the highest place
/// among a model's textures one may name.
pub const MODEL_TEXTURES: usize = 32;
pub const MODEL_TEXTURE_PLACES: i32 = 64;
/// A mod's own fonts, and the largest font file (8 MiB).
pub const FONTS: usize = 4;
pub const FONT_FILE: usize = 8 << 20;
/// The longest fade a music call takes, in ticks (10 s).
pub const MUSIC_FADE: i32 = 600;
/// The game's music tracks a mod may play are `bgm/music000` to `music999`.
pub const GAME_MUSIC: i32 = 1000;

/// What a model file of a mod's is, by its name's ending.
pub fn model_kind(path: &str) -> Option<frame::ModelKind> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".glb") || lower.ends_with(".gltf") {
        Some(frame::ModelKind::Gltf)
    } else if lower.ends_with(".mdlx") {
        Some(frame::ModelKind::Mdlx)
    } else {
        None
    }
}

/// The name the draws of the mod's own model `id` carry; None for a
/// number `model_asset` did not give.
#[cfg(feature = "runtime")]
fn asset_model(h: &Host, id: i32) -> Option<String> {
    let id = u32::try_from(id).ok().filter(|i| *i >= 1)?;
    (id as usize <= h.model_assets.len()).then(|| frame::asset_model_key(h.owner, id))
}

/// One draw of a model this tick: 0, or -3 past `MODELS`.
#[cfg(feature = "runtime")]
fn draw_model(h: &mut Host, draw: frame::ModelDraw) -> i32 {
    if h.req.models.len() >= MODELS {
        return ERR_LIMIT;
    }
    h.req.models.push(draw);
    0
}

/// Puts the mod's texture `texture` in place `index` of the textures of
/// the model `name` wherever the mod shows it (0 takes it off again).
#[cfg(feature = "runtime")]
fn set_model_texture(h: &mut Host, name: String, index: i32, texture: i32) -> i32 {
    if !(0..MODEL_TEXTURE_PLACES).contains(&index)
        || texture < 0
        || (texture != 0 && !h.textures.contains_key(&(texture as u32)))
    {
        return ERR_ARG;
    }
    let (index, texture) = (index as u32, texture as u32);
    let list = &mut h.req.model_textures;
    let at = list.iter().position(|(n, i, _)| *n == name && *i == index);
    match (at, texture) {
        (Some(at), 0) => {
            list.remove(at);
        }
        (Some(at), t) => list[at].2 = t,
        (None, 0) => {}
        (None, t) => {
            if list.len() >= MODEL_TEXTURES {
                return ERR_LIMIT;
            }
            list.push((name, index, t));
        }
    }
    0
}

/// A text as `hud_text` draws it: no control characters, `TEXT_CHARS`.
#[cfg(feature = "runtime")]
fn read_hud_text(c: &mut C<'_>, ptr: i32, len: i32, what: &str) -> Result<String> {
    Ok(read_text(c, ptr, len, TEXT_CHARS * 4, what)?
        .chars()
        .filter(|ch| !ch.is_control())
        .take(TEXT_CHARS)
        .collect())
}

#[cfg(feature = "runtime")]
fn read_matrix(c: &mut C<'_>, ptr: i32, what: &str) -> Result<Option<[f32; 16]>> {
    let b = read_bytes(c, ptr, 64, what)?;
    let matrix: [f32; 16] = std::array::from_fn(|i| f32_at(&b, i * 4));
    Ok(matrix.iter().all(|v| v.is_finite()).then_some(matrix))
}

#[cfg(feature = "runtime")]
fn added_1_14(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    // The mod's own models (`assets/models`).
    linker.func_wrap(
        m,
        "model_asset",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "model_asset")?;
            let h = c.data_mut();
            let Some(kind) = model_kind(&path) else {
                return Ok(ERR_ARG);
            };
            let index = match h.asset_index(&path) {
                Ok(i) => i,
                Err(e) => return Ok(e),
            };
            let listed = h.assets[index].0.clone();
            if let Some(at) = h.model_assets.iter().position(|p| *p == listed) {
                return Ok(at as i32 + 1);
            }
            if h.model_assets.len() >= MODEL_ASSETS {
                return Ok(ERR_LIMIT);
            }
            let bytes = match h.asset_bytes(index, MODEL_FILE as u64) {
                Ok(b) => b,
                Err(e) => return Ok(e),
            };
            // An `.mdlx`'s motions: the `.mset` of the same name beside it.
            let motions = match kind {
                frame::ModelKind::Mdlx => {
                    let beside = format!("{}.mset", &listed[..listed.len() - 5]);
                    h.asset_index(&beside)
                        .ok()
                        .and_then(|i| h.asset_bytes(i, MODEL_FILE as u64).ok())
                }
                frame::ModelKind::Gltf => None,
            };
            h.model_assets.push(listed);
            let id = h.model_assets.len() as u32;
            h.req.model_assets.push(frame::ModelAsset {
                key: frame::asset_model_key(h.owner, id),
                kind,
                bytes,
                motions,
            });
            Ok(id as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "model_asset_bounds",
        |mut c: C<'_>, id: i32, out: i32| -> Result<i32> {
            let Some(name) = asset_model(c.data(), id) else {
                return Ok(ERR_ARG);
            };
            let known = c.data().snapshot.models.get(&name).copied();
            match known {
                Some(Some(bounds)) => {
                    write_f32s(&mut c, out, &bounds, "model_asset_bounds")?;
                    Ok(1)
                }
                Some(None) => Ok(ERR_MISSING),
                None => Ok(0),
            }
        },
    )?;
    linker.func_wrap(
        m,
        "model_asset_show",
        |mut c: C<'_>, id: i32, matrix: i32, flags: i32| -> Result<i32> {
            let Some(name) = asset_model(c.data(), id) else {
                return Ok(ERR_ARG);
            };
            let Some(matrix) = read_matrix(&mut c, matrix, "model_asset_show")? else {
                return Ok(ERR_ARG);
            };
            if flags & !MODEL_LIT != 0 {
                return Ok(ERR_ARG);
            }
            Ok(draw_model(
                c.data_mut(),
                frame::ModelDraw {
                    name,
                    matrix,
                    motion: None,
                    lit: flags & MODEL_LIT != 0,
                    bones: None,
                    shadow: false,
                    clip: None,
                },
            ))
        },
    )?;
    linker.func_wrap(
        m,
        "model_asset_play",
        |mut c: C<'_>, id: i32, matrix: i32, slot: i32, time: f32, flags: i32| -> Result<i32> {
            let Some(name) = asset_model(c.data(), id) else {
                return Ok(ERR_ARG);
            };
            let Some(matrix) = read_matrix(&mut c, matrix, "model_asset_play")? else {
                return Ok(ERR_ARG);
            };
            if !(0..MOTION_SLOTS).contains(&slot)
                || !time.is_finite()
                || flags & !(MODEL_LOOP | MODEL_LIT) != 0
            {
                return Ok(ERR_ARG);
            }
            Ok(draw_model(
                c.data_mut(),
                frame::ModelDraw {
                    name,
                    matrix,
                    motion: Some(frame::ModelMotion {
                        slot: slot as u32,
                        time: time.max(0.),
                        looped: flags & MODEL_LOOP != 0,
                    }),
                    lit: flags & MODEL_LIT != 0,
                    bones: None,
                    shadow: false,
                    clip: None,
                },
            ))
        },
    )?;
    linker.func_wrap(
        m,
        "model_asset_pose",
        |mut c: C<'_>, id: i32, matrix: i32, bones: i32, count: i32, flags: i32| -> Result<i32> {
            let Some(name) = asset_model(c.data(), id) else {
                return Ok(ERR_ARG);
            };
            let Some(matrix) = read_matrix(&mut c, matrix, "model_asset_pose")? else {
                return Ok(ERR_ARG);
            };
            let Some(n) = usize::try_from(count)
                .ok()
                .filter(|n| (1..=POSE_BONES).contains(n))
            else {
                return Ok(ERR_ARG);
            };
            let b = read_bytes(&mut c, bones, (n * 64) as i32, "model_asset_pose")?;
            let pose: Vec<[f32; 16]> = (0..n)
                .map(|k| std::array::from_fn(|i| f32_at(&b, k * 64 + i * 4)))
                .collect();
            if pose.iter().flatten().any(|v| !v.is_finite()) || flags & !MODEL_LIT != 0 {
                return Ok(ERR_ARG);
            }
            Ok(draw_model(
                c.data_mut(),
                frame::ModelDraw {
                    name,
                    matrix,
                    motion: None,
                    lit: flags & MODEL_LIT != 0,
                    bones: Some(Arc::new(pose)),
                    shadow: false,
                    clip: None,
                },
            ))
        },
    )?;
    linker.func_wrap(
        m,
        "model_asset_motion_ticks",
        |mut c: C<'_>, id: i32, slot: i32| -> i32 {
            let Some(name) = asset_model(c.data(), id) else {
                return ERR_ARG;
            };
            if !(0..MOTION_SLOTS).contains(&slot) {
                return ERR_ARG;
            }
            motion_ticks(&mut c, (name, slot.to_string()))
        },
    )?;
    // One of the mod's textures on a model it shows.
    linker.func_wrap(
        m,
        "model_texture",
        |mut c: C<'_>, ptr: i32, len: i32, index: i32, texture: i32| -> Result<i32> {
            let Some(name) = read_model_name(&mut c, ptr, len, "model_texture")? else {
                return Ok(ERR_ARG);
            };
            Ok(set_model_texture(c.data_mut(), name, index, texture))
        },
    )?;
    linker.func_wrap(
        m,
        "model_asset_texture",
        |mut c: C<'_>, id: i32, index: i32, texture: i32| -> i32 {
            let Some(name) = asset_model(c.data(), id) else {
                return ERR_ARG;
            };
            set_model_texture(c.data_mut(), name, index, texture)
        },
    )?;
    // The mod's own fonts (`assets/fonts`).
    linker.func_wrap(
        m,
        "font_asset",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "font_asset")?;
            let lower = path.to_ascii_lowercase();
            if !(lower.ends_with(".ttf") || lower.ends_with(".otf")) {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            let index = match h.asset_index(&path) {
                Ok(i) => i,
                Err(e) => return Ok(e),
            };
            let listed = h.assets[index].0.clone();
            if let Some(at) = h.fonts.iter().position(|(p, _)| *p == listed) {
                return Ok(at as i32 + 1);
            }
            let Some(load) = h.font_load.clone() else {
                return Ok(ERR_NONE);
            };
            if h.fonts.len() >= FONTS {
                return Ok(ERR_LIMIT);
            }
            let bytes = match h.asset_bytes(index, FONT_FILE as u64) {
                Ok(b) => b,
                Err(e) => return Ok(e),
            };
            let Some(measure) = (load.0)(&bytes) else {
                eprintln!(
                    "[mod {}] font_asset: {listed} is not a font the game can read.",
                    h.name
                );
                return Ok(ERR_ARG);
            };
            h.fonts.push((listed, measure));
            let id = h.fonts.len() as u32;
            h.req.fonts.push((id, bytes));
            Ok(id as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "hud_text_font",
        |mut c: C<'_>,
         font: i32,
         x: f32,
         y: f32,
         size: f32,
         rgba: i32,
         align: f32,
         ptr: i32,
         len: i32|
         -> Result<i32> {
            let h = c.data();
            if !(1..=h.fonts.len() as i32).contains(&font)
                || ![x, y, size, align].iter().all(|v| v.is_finite())
                || !(1. ..=400.).contains(&size)
            {
                return Ok(ERR_ARG);
            }
            if hud_texts(h) >= HUD_TEXTS {
                return Ok(ERR_LIMIT);
            }
            let text = read_hud_text(&mut c, ptr, len, "hud_text_font")?;
            c.data_mut().req.hud.push(HudDraw::Text {
                x,
                y,
                size,
                rgba: rgba as u32,
                align: align.clamp(0., 1.),
                face: 0,
                font: font as u32,
                text,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "hud_text_font_size",
        |mut c: C<'_>, font: i32, size: f32, ptr: i32, len: i32, out: i32| -> Result<i32> {
            if !(1..=c.data().fonts.len() as i32).contains(&font) || !(1. ..=400.).contains(&size) {
                return Ok(ERR_ARG);
            }
            let text = read_hud_text(&mut c, ptr, len, "hud_text_font_size")?;
            let measure = c.data().fonts[font as usize - 1].1.clone();
            let size = measure(size, &text);
            write_f32s(&mut c, out, &size, "hud_text_font_size")?;
            Ok(1)
        },
    )?;
    // Music: one of the mod's clips, or one of the game's tracks, as the
    // mod's music; and the field's own music held silent meanwhile.
    linker.func_wrap(
        m,
        "music_play",
        |mut c: C<'_>, id: i32, gain: f32, fade: i32| -> i32 {
            let h = c.data_mut();
            if !(1..=h.sounds as i32).contains(&id)
                || !gain.is_finite()
                || !(0..=MUSIC_FADE).contains(&fade)
            {
                return ERR_ARG;
            }
            v1_19::music_ends(h, fade as u16);
            h.req.sounds.push(SoundOp::Music {
                id: id as u32,
                gain: gain.clamp(0., 4.),
                fade: fade as u16,
            });
            0
        },
    )?;
    linker.func_wrap(
        m,
        "music_play_game",
        |mut c: C<'_>, track: i32, gain: f32, fade: i32| -> i32 {
            let h = c.data_mut();
            if !(0..GAME_MUSIC).contains(&track)
                || !gain.is_finite()
                || !(0..=MUSIC_FADE).contains(&fade)
            {
                return ERR_ARG;
            }
            // The game's files are read in the field.
            if !matches!(
                h.snapshot.screen,
                frame::screen::FIELD | frame::screen::MINIGAME
            ) {
                return ERR_NONE;
            }
            v1_19::music_ends(h, fade as u16);
            h.req.sounds.push(SoundOp::MusicGame {
                track: track as u16,
                gain: gain.clamp(0., 4.),
                fade: fade as u16,
            });
            0
        },
    )?;
    linker.func_wrap(m, "music_stop", |mut c: C<'_>, fade: i32| -> i32 {
        if !(0..=MUSIC_FADE).contains(&fade) {
            return ERR_ARG;
        }
        let h = c.data_mut();
        v1_19::music_ends(h, fade as u16);
        h.req.sounds.push(SoundOp::MusicStop(fade as u16));
        0
    })?;
    linker.func_wrap(m, "music_pause", |mut c: C<'_>, on: i32| {
        let h = c.data_mut();
        v1_19::music_held(h, on != 0);
        h.req.sounds.push(SoundOp::MusicPause(on != 0));
    })?;
    linker.func_wrap(
        m,
        "game_music_hold",
        |mut c: C<'_>, hold: i32, fade: i32| -> i32 {
            if !(0..=MUSIC_FADE).contains(&fade) {
                return ERR_ARG;
            }
            let req = &mut c.data_mut().req;
            (req.music_hold, req.music_release) = if hold != 0 {
                (Some(fade as u16), None)
            } else {
                (None, Some(fade as u16))
            };
            0
        },
    )?;
    // The HUD: the game's own font and icons, and a clip rectangle.
    linker.func_wrap(
        m,
        "hud_game_text",
        |mut c: C<'_>,
         x: f32,
         y: f32,
         size: f32,
         rgba: i32,
         align: f32,
         ptr: i32,
         len: i32|
         -> Result<i32> {
            let h = c.data();
            if ![x, y, size, align].iter().all(|v| v.is_finite()) || !(1. ..=400.).contains(&size) {
                return Ok(ERR_ARG);
            }
            if h.snapshot.game_text.is_none() {
                return Ok(ERR_NONE);
            }
            if hud_texts(h) >= HUD_TEXTS {
                return Ok(ERR_LIMIT);
            }
            let text = read_hud_text(&mut c, ptr, len, "hud_game_text")?;
            c.data_mut().req.hud.push(HudDraw::GameText {
                x,
                y,
                size,
                rgba: rgba as u32,
                align: align.clamp(0., 1.),
                text,
            });
            Ok(0)
        },
    )?;
    linker.func_wrap(
        m,
        "hud_game_text_size",
        |mut c: C<'_>, size: f32, ptr: i32, len: i32, out: i32| -> Result<i32> {
            if !(1. ..=400.).contains(&size) {
                return Ok(ERR_ARG);
            }
            let Some(measure) = c.data().snapshot.game_text.clone() else {
                return Ok(ERR_NONE);
            };
            let text = read_hud_text(&mut c, ptr, len, "hud_game_text_size")?;
            let size = (measure.0)(size, &text);
            write_f32s(&mut c, out, &size, "hud_game_text_size")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "hud_icon",
        |mut c: C<'_>, icon: i32, x: f32, y: f32, size: f32, rgba: i32| -> i32 {
            let h = c.data_mut();
            if !(0..=255).contains(&icon)
                || ![x, y, size].iter().all(|v| v.is_finite())
                || !(1. ..=400.).contains(&size)
            {
                return ERR_ARG;
            }
            if h.snapshot.game_text.is_none() {
                return ERR_NONE;
            }
            let icons = h
                .req
                .hud
                .iter()
                .filter(|d| matches!(d, HudDraw::Icon { .. }))
                .count();
            if icons >= HUD_ICONS {
                return ERR_LIMIT;
            }
            h.req.hud.push(HudDraw::Icon {
                icon: icon as u8,
                x,
                y,
                size,
                rgba: rgba as u32,
            });
            0
        },
    )?;
    linker.func_wrap(m, "hud_pad_icon", |_: C<'_>, button: i32, kind: i32| {
        pad_icon(button, kind).map_or(ERR_ARG, i32::from)
    })?;
    linker.func_wrap(m, "hud_pad_kind", |c: C<'_>| {
        i32::from(c.data().snapshot.pad_kind.min(3))
    })?;
    linker.func_wrap(
        m,
        "hud_clip",
        |mut c: C<'_>, x: f32, y: f32, w: f32, hh: f32| -> i32 {
            let h = c.data_mut();
            if ![x, y, w, hh].iter().all(|v| v.is_finite()) || w < 0. || hh < 0. {
                return ERR_ARG;
            }
            let clips = h
                .req
                .hud
                .iter()
                .filter(|d| matches!(d, HudDraw::Clip(_)))
                .count();
            if clips >= HUD_CLIPS {
                return ERR_LIMIT;
            }
            h.req.hud.push(HudDraw::Clip(Some([x, y, w, hh])));
            0
        },
    )?;
    linker.func_wrap(m, "hud_clip_clear", |mut c: C<'_>| {
        let h = c.data_mut();
        // (Only a clip that was set is ended, so these stay as few.)
        let set = h.req.hud.iter().rev().find_map(|d| match d {
            HudDraw::Clip(clip) => Some(clip.is_some()),
            _ => None,
        });
        if set == Some(true) {
            h.req.hud.push(HudDraw::Clip(None));
        }
    })?;
    linker.func_wrap(m, "item_icon", |c: C<'_>, id: i32| {
        let names = &c.data().snapshot.item_names;
        if names.is_empty() {
            return ERR_NONE;
        }
        u16::try_from(id)
            .ok()
            .and_then(|id| names.iter().find(|i| i.id == id))
            .map_or(ERR_MISSING, |i| i32::from(i.icon))
    })?;
    state_1_14(linker, m)
}

/// A voice that follows something (`sound_follow`, host API 1.14): the
/// gain asked, and what it follows (1 Sora, 2 an enemy by id, 3 a party
/// member by its place in the party).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    pub voice: u32,
    pub gain: f32,
    pub kind: u8,
    pub id: u32,
}

/// The voices of one mod that follow something at a time; one more takes
/// the oldest's place.
pub const FOLLOWS: usize = 32;
/// The orbs one mod may drop a tick (`prize_drop`).
pub const PRIZE_DROPS: usize = 32;

/// Where what a voice follows is now; None once it is gone.
#[cfg(feature = "runtime")]
fn follow_target(s: &frame::Snapshot, kind: u8, id: u32) -> Option<[f32; 3]> {
    match kind {
        1 => s.player.as_ref().map(|p| p.position),
        2 => s
            .enemies
            .iter()
            .find(|e| e.id == id && e.alive)
            .map(|e| e.position),
        3 => s
            .party
            .as_ref()?
            .members
            .get(id as usize)
            .filter(|m| m.flags & (frame::party_flag::OUT | frame::party_flag::HELD) == 0)
            .map(|m| m.position),
        _ => None,
    }
}

/// Before a mod's tick: each voice that follows something is heard from
/// where that is now; one whose target is gone follows no more (it plays
/// on where it was).
#[cfg(feature = "runtime")]
pub(crate) fn follow_sounds(h: &mut Host) {
    if h.follows.is_empty() {
        return;
    }
    let snapshot = h.snapshot.clone();
    let Some(camera) = snapshot.camera else {
        return;
    };
    let sounds = &mut h.req.sounds;
    h.follows.retain(|f| {
        let Some(at) = follow_target(&snapshot, f.kind, f.id) else {
            return false;
        };
        let (share, pan) = heard(&camera.matrix, at, snapshot.sound_range);
        sounds.push(SoundOp::Place {
            voice: f.voice,
            gain: f.gain * share,
            pan: pan.clamp(-1., 1.),
        });
        true
    });
}

/// Host API 1.14, the game's state: spell, form and summon levels, the
/// party's numbers, the room's people, chests and prizes, a sound that
/// follows something, touches, and the players' state version.
#[cfg(feature = "runtime")]
fn state_1_14(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    fn i32s(values: &[i32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
    linker.func_wrap(m, "magic_level", |c: C<'_>, magic: i32| {
        let Some(levels) = c.data().snapshot.save.as_ref().and_then(|s| s.magic) else {
            return ERR_NONE;
        };
        usize::try_from(magic)
            .ok()
            .and_then(|i| levels.get(i))
            .map_or(ERR_ARG, |l| i32::from(*l))
    })?;
    linker.func_wrap(
        m,
        "magic_level_set",
        |mut c: C<'_>, magic: i32, level: i32| {
            if !(0..6).contains(&magic) || !(0..=3).contains(&level) {
                return ERR_ARG;
            }
            if c.data()
                .snapshot
                .save
                .as_ref()
                .is_none_or(|s| s.magic.is_none())
            {
                return ERR_NONE;
            }
            save_op(&mut c, frame::SaveOp::Magic(magic as u8, level as u8))
        },
    )?;
    linker.func_wrap(
        m,
        "form_state",
        |mut c: C<'_>, form: i32, out: i32| -> Result<i32> {
            if !(1..=6).contains(&form) {
                return Ok(ERR_ARG);
            }
            let Some(forms) = c.data().snapshot.save.as_ref().and_then(|s| s.forms) else {
                return Ok(ERR_NONE);
            };
            let (level, exp, owned) = forms[form as usize - 1];
            let b = i32s(&[i32::from(level), exp, i32::from(owned)]);
            write_bytes(&mut c, out, &b, "form_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "summon_state", |mut c: C<'_>, out: i32| -> Result<i32> {
        let Some((level, exp)) = c.data().snapshot.save.as_ref().and_then(|s| s.summon) else {
            return Ok(ERR_NONE);
        };
        write_bytes(&mut c, out, &i32s(&[i32::from(level), exp]), "summon_state")?;
        Ok(1)
    })?;
    linker.func_wrap(
        m,
        "party_stats",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let member = {
                let Some(p) = c.data().snapshot.party.as_ref() else {
                    return Ok(ERR_NONE);
                };
                let Some(v) = usize::try_from(index).ok().and_then(|i| p.members.get(i)) else {
                    return Ok(ERR_ARG);
                };
                *v
            };
            let b = i32s(&[member.strength, member.magic, member.defense]);
            write_bytes(&mut c, out, &b, "party_stats")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "party_set_hp",
        |mut c: C<'_>, character: i32, hp: i32| {
            let h = c.data_mut();
            let Some(character) = member_character(h, character) else {
                return ERR_ARG;
            };
            party_op(h, frame::PartyOp::Hp(character, hp.max(1)))
        },
    )?;
    linker.func_wrap(
        m,
        "party_set_mp",
        |mut c: C<'_>, character: i32, mp: i32| {
            let h = c.data_mut();
            let Some(character) = member_character(h, character) else {
                return ERR_ARG;
            };
            party_op(h, frame::PartyOp::Mp(character, mp.max(0)))
        },
    )?;
    // The room's people, chests and prizes.
    linker.func_wrap(m, "npc_count", |c: C<'_>| {
        let room = c.data().snapshot.room.as_ref();
        room.map_or(ERR_NONE, |r| r.npcs.len() as i32)
    })?;
    linker.func_wrap(
        m,
        "npc_state",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(room) = c.data().snapshot.room.clone() else {
                return Ok(ERR_NONE);
            };
            let Some(n) = usize::try_from(index).ok().and_then(|i| room.npcs.get(i)) else {
                return Ok(0);
            };
            let mut b = i32s(&[n.object as i32, i32::from(n.talk), n.flags as i32]);
            b.extend(f32s(&[n.position[0], n.position[1], n.position[2], n.yaw]));
            write_bytes(&mut c, out, &b, "npc_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "npc_name",
        |mut c: C<'_>, index: i32, out: i32, cap: i32| -> Result<i32> {
            let Some(room) = c.data().snapshot.room.clone() else {
                return Ok(ERR_NONE);
            };
            let Some(n) = usize::try_from(index).ok().and_then(|i| room.npcs.get(i)) else {
                return Ok(ERR_MISSING);
            };
            let len = n.name.len().min(cap.max(0) as usize);
            write_bytes(&mut c, out, &n.name.as_bytes()[..len], "npc_name")?;
            Ok(n.name.len() as i32)
        },
    )?;
    linker.func_wrap(m, "chest_count", |c: C<'_>| {
        let room = c.data().snapshot.room.as_ref();
        room.map_or(ERR_NONE, |r| r.chests.len() as i32)
    })?;
    linker.func_wrap(
        m,
        "chest_state",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(room) = c.data().snapshot.room.clone() else {
                return Ok(ERR_NONE);
            };
            let Some(ch) = usize::try_from(index).ok().and_then(|i| room.chests.get(i)) else {
                return Ok(0);
            };
            let mut b = i32s(&[ch.object as i32, i32::from(ch.item), i32::from(ch.state)]);
            b.extend(f32s(&[
                ch.position[0],
                ch.position[1],
                ch.position[2],
                ch.yaw,
            ]));
            write_bytes(&mut c, out, &b, "chest_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "prize_count", |c: C<'_>| {
        let room = c.data().snapshot.room.as_ref();
        room.map_or(ERR_NONE, |r| r.prizes.len() as i32)
    })?;
    linker.func_wrap(
        m,
        "prize_state",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let Some(room) = c.data().snapshot.room.clone() else {
                return Ok(ERR_NONE);
            };
            let Some(p) = usize::try_from(index).ok().and_then(|i| room.prizes.get(i)) else {
                return Ok(0);
            };
            let mut b = i32s(&[i32::from(p.kind), i32::from(p.item)]);
            b.extend(f32s(&p.position));
            write_bytes(&mut c, out, &b, "prize_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "prize_drop",
        |mut c: C<'_>, kind: i32, x: f32, y: f32, z: f32| -> i32 {
            let h = c.data_mut();
            if !(0..=i32::from(frame::prize::BIG_DRIVE)).contains(&kind)
                || ![x, y, z].iter().all(|v| v.is_finite())
            {
                return ERR_ARG;
            }
            if h.snapshot.room.is_none() || h.snapshot.field & frame::field::RUNNING == 0 {
                return ERR_NONE;
            }
            if h.req.prizes.len() >= PRIZE_DROPS {
                return ERR_LIMIT;
            }
            h.req.prizes.push((kind as u8, [x, y, z]));
            0
        },
    )?;
    // A playing voice moved, or following something.
    linker.func_wrap(
        m,
        "sound_move",
        |mut c: C<'_>, voice: i32, gain: f32, x: f32, y: f32, z: f32| -> i32 {
            let h = c.data_mut();
            if voice <= 0 || ![gain, x, y, z].iter().all(|v| v.is_finite()) {
                return ERR_ARG;
            }
            let Some(camera) = h.snapshot.camera else {
                return ERR_NONE;
            };
            h.follows.retain(|f| f.voice != voice as u32);
            let (share, pan) = heard(&camera.matrix, [x, y, z], h.snapshot.sound_range);
            h.req.sounds.push(SoundOp::Place {
                voice: voice as u32,
                gain: gain.clamp(0., 4.) * share,
                pan: pan.clamp(-1., 1.),
            });
            0
        },
    )?;
    linker.func_wrap(
        m,
        "sound_follow",
        |mut c: C<'_>, voice: i32, gain: f32, kind: i32, id: i32| -> i32 {
            let h = c.data_mut();
            if voice <= 0 || !gain.is_finite() || !(0..=3).contains(&kind) {
                return ERR_ARG;
            }
            h.follows.retain(|f| f.voice != voice as u32);
            if kind == 0 {
                return 0;
            }
            let Some(camera) = h.snapshot.camera else {
                return ERR_NONE;
            };
            let Some(at) = follow_target(&h.snapshot, kind as u8, id as u32) else {
                return ERR_MISSING;
            };
            if h.follows.len() >= FOLLOWS {
                h.follows.pop_front();
            }
            let gain = gain.clamp(0., 4.);
            h.follows.push_back(Follow {
                voice: voice as u32,
                gain,
                kind: kind as u8,
                id: id as u32,
            });
            let (share, pan) = heard(&camera.matrix, at, h.snapshot.sound_range);
            h.req.sounds.push(SoundOp::Place {
                voice: voice as u32,
                gain: gain * share,
                pan: pan.clamp(-1., 1.),
            });
            0
        },
    )?;
    linker.func_wrap(m, "touch_count", |c: C<'_>| {
        c.data().snapshot.touches.len() as i32
    })?;
    linker.func_wrap(
        m,
        "touch_state",
        |mut c: C<'_>, index: i32, out: i32| -> Result<i32> {
            let touch = usize::try_from(index)
                .ok()
                .and_then(|i| c.data().snapshot.touches.get(i).copied());
            let Some(t) = touch else {
                return Ok(0);
            };
            let mut b = i32s(&[t.id as i32, i32::from(t.phase)]);
            b.extend(f32s(&t.at));
            write_bytes(&mut c, out, &b, "touch_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "players_version",
        |_: C<'_>| match crate::players::version() {
            0 => ERR_NONE,
            v => v,
        },
    )?;
    Ok(())
}

/// The game's icons and clip rectangles one mod may draw a tick.
pub const HUD_ICONS: usize = 256;
pub const HUD_CLIPS: usize = 256;

/// How many texts the mod has drawn this tick, in any font.
#[cfg(feature = "runtime")]
fn hud_texts(h: &Host) -> usize {
    h.req
        .hud
        .iter()
        .filter(|d| matches!(d, HudDraw::Text { .. } | HudDraw::GameText { .. }))
        .count()
}

/// `hud_pad_icon`: the game's icon for one of its buttons as a pad of
/// `kind` shows it (1 Xbox, 2 PlayStation, 3 another pad), from the exe's
/// prompt table (0x1405c4d40, the rows the text codes `09 dc`.. draw).
/// The buttons, by their PlayStation names as the game's texts have them:
/// 0 circle, 1 cross, 2 square, 3 triangle, 4 L1, 5 R1, 6 L2, 7 R2, 8
/// SELECT, 9 START, 10 the D-pad.
pub fn pad_icon(button: i32, kind: i32) -> Option<u8> {
    const ICONS: [[u8; 3]; 11] = [
        [37, 70, 92],
        [35, 68, 90],
        [36, 69, 91],
        [34, 67, 89],
        [32, 73, 95],
        [30, 71, 93],
        [33, 74, 96],
        [31, 72, 94],
        [20, 79, 97],
        [21, 80, 98],
        [22, 81, 22],
    ];
    let row = ICONS.get(usize::try_from(button).ok()?)?;
    row.get(usize::try_from(kind).ok()?.checked_sub(1)?)
        .copied()
}
