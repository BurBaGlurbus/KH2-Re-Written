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
pub mod user_look;
pub use debug_menu::DebugMenu;
pub mod area_enemies;
pub mod area_units;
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
pub mod guest_limit_tour;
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
pub mod move_runner;
pub mod npc_motion;
pub mod object_camera;
pub mod outfit;
pub mod party_anim_tour;
pub mod party_blade;
pub mod party_camp_tour;
pub mod party_change;
pub mod party_change_tour;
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
pub mod summon_picture;
pub mod summon_tour;
pub mod unlock_all;
pub mod victim_hit;
pub mod voice_partner;
pub mod voice_slot;
pub mod wall_hit;
pub mod weapon_trail;
pub mod world_map_camp;
pub mod world_menu_room;
pub mod world_player_tour;

mod camp_load;
pub use camp_load::{
    ABILITY_MESSAGES, CAMP_CONFIG, CAMP_ENTRIES, CAMP_STATS, CUSTOMIZE_MESSAGES, CampMember,
    CampSource, ELEMENT_ITEMS, EQUIP_MESSAGES, HudSource, ITEM_MESSAGES, JournalSource,
    KINGDOM_KEY, MENU_MESSAGES, MenuSources, PARTY_STATS, PartyCampSource, ROOM_EXTRA_AP,
    ROOM_GEAR_SLOTS, ROOM_ITEM_SLOTS, ROOM_SHORTCUTS, ROOM_STOCK, SoraNumbers, load_camp_abilities,
    load_camp_items, load_camp_source, load_journal, load_wanted_journal, load_wanted_notice,
    load_wanted_picture, room_equipment, room_stock,
};
mod camp_menu;
pub use camp_menu::{
    AUTOPLAY_CAMP, CampRes, CampSide, JournalSheets, SORA_CHARACTER, camp_data, camp_present,
    camp_setup, camp_tick, field_running, journal_data, member_pages, menu_timing, party_source,
    save_menu_tick, take_journal_puzzles, upload_camp_sheets, wall_ms, with_marks, write_member,
};
mod clip_poses;
pub use clip_poses::{
    BoneMatrices, ClipPoses, Skin, WeaponMotion, clip_for, keep_weapon_pose, keyblade_bones,
    keyblade_pose,
};
mod field_npcs;
pub use field_npcs::{
    DISSOLVE_FRAMES, FieldNpcPart, FieldNpcRoot, NPC_TOUR_CAPTURES, NPC_TOUR_END, NpcPart, NpcRoot,
    NpcSource, REACTION_SPHERE, SORA_OBJ, Shape, SnapshotCamera, TALK_FOV, TALK_LABEL, Talk,
    dissolve_present, field_npc_present, field_npc_spawn_new, field_npc_tick, load_npc,
    present_npc, spawn_field_npcs, talk_camera, talk_tick,
};
mod menu_models;
use menu_models::NOTICE_AFTER;
pub use menu_models::{
    MENU_LAYER, MENU_TARGET, MenuCamera, MenuFrames, MenuFriendView, MenuModel, MenuModelPart,
    MenuModelRoot, MenuPose, MenuSlot, menu_model_present, spawn_menu_parts, spawn_menu_slot,
};
mod room_area;
pub use room_area::{
    AreaJob, AreaRes, AreaTalk, ArenaFloor, BgChunk, BobLevel, BobPart, BobRoot, PlaceBanner,
    RoomFloor, RoomPart, RoomWorld, SceneRoot, TexaWorker, TexaWorkers, Transition, UvScroll,
    area_glow, area_tick, area_transition, bg_visibility, bob_levels, bob_present, floor_levels,
    from_world, place_banner, spawn_bobs, spawn_bobs_with, start_area_job, start_area_job_with,
    texa_advance, texa_tick, to_world, transition_time, uv_scroll_apply, uv_scroll_tick,
};
mod room_camera;
pub use room_camera::{camera_control, camera_input, first_person_allowed, first_person_fade};
use room_camera::{follow_hang, log_zoom_lock, tour_hang, tour_zoom, zoom_action};
mod room_config;
pub use room_config::{
    AreaConfig, ArenaConfig, Config, EffectConfig, EnemyConfig, JournalConfig, Locator, NpcConfig,
    RoomMusic, ShapeConfig, no_programs, player_object_default, standard_difficulty,
};
mod room_effects;
pub use room_effects::{
    BankSource, ENEMY_HIT_OWNER, EffectMesh, EffectRequest, EffectSources, Effects, HitContainer,
    HitVictim, LASER_FX, MEMBER_VICTIM_OWNER, PLAYER_OBJECT, PLAYER_VICTIM, ReadEffects,
    RunningEffect, SPARK_FADE, SparkRing, VICTIM_FADE, VICTIM_OWNER, dust_ground_bit, effects_tick,
    hit_bits, hit_pick, present_effects, read_effect_sources, sora_dust, start_map_effects,
};
mod room_enemy;
pub use room_enemy::{
    EnemyClip, EnemyClips, EnemyPart, EnemyRoot, EnemyRuntime, EnemySource, SpellVolume,
    combat_tick, enemy_targets, load_enemy, present_enemy, present_spells, spell_tint,
};
mod room_hud;
pub use room_hud::{MissionCountHud, MissionGaugeHud, hud_present, hud_tick, menu_sheet};
mod room_input;
use room_input::FIELD_PARTY;
pub use room_input::{
    AUTOPLAY_ADVANCE, AUTOPLAY_BLOWS, AUTOPLAY_CAPTURES, AUTOPLAY_END, AUTOPLAY_GUARDS,
    AUTOPLAY_TALK, AUTOPLAY_TALK_CAPTURES, AUTOPLAY_TALK_END, AUTOPLAY_WARMUP_FRAMES,
    PICTURE_INDEX, POSE_JUMP_LOG, autoplay_input, party_names, pause_for_autoplay, read_pad,
    show_devices,
};
mod room_launch;
pub use room_launch::{launch_file_args, main, prepare, room_systems, run};
mod room_load;
pub use room_load::{
    AbilitySource, Loaded, bar_entry, bar_entry_typed, ensure_attack_rows, load, params_of,
    player_params, ptya_record, read_archive, read_limited, read_named,
};
mod room_music;
pub use room_music::{
    BATTLE_DISTANCE, BATTLE_IN, BATTLE_OUT, BGM_LEVEL, FIELD_PAUSE, FIELD_RESUME, MUSIC_KEYS,
    MusicRes, area_music, battle_target, music_tick,
};
mod room_present;
pub use room_present::{FrameStats, ShownShape, ShownTarget, finish, frame_stats, present};
mod room_simulate;
pub use room_simulate::{
    BODY_HEIGHT, BODY_RADIUS, FLOOR_MIN_NORMAL_Y, LOCOMOTION, PARTY_COLLIDE, PARTY_STAND,
    SORA_GUARD, STEP_HEIGHT, WALK_THRESHOLD, bound_world, game_view, simulate,
};
mod room_sound;
pub use room_sound::{
    AMBIENT_KEY, Audio, Footsteps, HURT_COUNT, OwnedSound, PlacedSounds, SE_CLOSE, SE_CURSOR,
    SE_DECK, SE_LOCK, SE_LOW_HP, SE_OPEN, SE_TREASURE, SE_UNLOCK, SORA_HURT, SOUND_BANK_LIMIT,
    SoundWeapon, WEAPON_BANK, keyblade_origin, keyblade_sound_weapon, object_sound, play_sounds,
    read_footsteps, room_ambient, room_rate, rumble_output, slot_sound, slot_sound_as, sora_sounds,
    sora_vibration, sound_triggers, step_room_bank, vibration_library,
};
mod room_spawn;
pub use room_spawn::{
    MODEL_TEXTURES, MergedChunk, ModelTextureCache, Startup, model_texture, setup, spawn_model,
    spawn_model_shaded, spawn_room, spawn_skinned_model, spawn_skinned_model_shaded,
    spawn_skinned_unshadowed, spawn_sora_body, spawn_weapon, weapon_bind_bones, world_matrices,
};
use room_spawn::{Parts, spawn_parts};
mod room_state;
mod room_touch;
pub use room_state::{
    CameraCollision, CameraOnly, CameraRig, CollisionOverlay, FadeRamp, Game, Hud, MenuState,
    SoraOrWeapon, SoraPart, SoraRoot, WeaponOnly, WeaponPart, WeaponRoot,
};
mod screen_compose;
pub use screen_compose::{
    ActiveVolume, Afterimage, Compose, afterimage, compose_2d, resize_hud, resize_scene,
};
mod skate_view;
pub use skate_view::{
    BOARD_BONE, BoardModel, BoardModels, BoardOnly, BoardPart, SkateBoard, SkatePlugins, SoraRig,
    read_board_model, skate_camera, skate_present, skate_tick,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Closing,
    Black,
    Loading,
    Opening,
}
