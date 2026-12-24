//! The room's game state resource (`Game`) and the state it owns: menu and
//! HUD state, the camera rig, fades, camera collision and the marker
//! components of Sora's and the Keyblade's entities.

use super::clip_poses::ClipPoses;
use super::field_npcs::SnapshotCamera;
use super::journal_model::JournalModelCamera;
use super::menu_models::MenuCamera;
use super::room_area::{RoomWorld, to_world};
use super::room_effects::EffectRequest;
use super::room_enemy::EnemyRuntime;
use super::room_hud::{MissionCountHud, MissionGaugeHud};
use super::room_load::AbilitySource;
use super::room_sound::{slot_sound, slot_sound_as};
use super::{
    ability_inventory, boss, bound_object, character_kit, cleanup, current_event, debug_menu,
    drive_fx, drive_room, enemy_battle, enemy_combat, enemy_script, enemy_target, extension,
    fighter, game_over, game_save, hud_compare, item_room, magic_room, mickey, mission_readout,
    motion_sound, move_runner, nav_map, party_anim_tour, party_change, party_hit_tour, party_limit,
    party_room, reaction_command, rival, second_deck, spell_fx, spot_sounds, struggle_orbs, summon,
    wall_hit,
};
use bevy::prelude::*;
use data::{object_collision, object_effect};
use player::follow_camera::FollowCamera;
use player::{Action, Clips, Params, follow_camera, magic};
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use visual::controller::Pad;
use visual::enemy_gauge::EnemyGauge;
use visual::fade::Fade;
use visual::field_command_menu::{CommandMenu, Item};
use visual::gauge::{Draw, FriendGauge, Gauge, GaugeStats};
use visual::hud::{Sheet, SystemFont};
use visual::{controller, pause_menu};

#[derive(Resource)]
pub struct Game {
    pub params: Params,
    /// Sora's record: abilities, equipment, gear totals, slots, attack shapes, weight and shortcuts.
    pub sora_record: SoraRecord,
    /// The unattended tours that are on (`--<name>-tour`).
    pub tours: Tours,
    pub ability_tour: Option<ability_inventory::Tour>,
    /// An area's boss fight (`--boss-fight`, boss_fight.rs): the room's own
    /// Shadow is off.
    pub boss_fight: bool,
    /// The Sephiroth fight (`--sephiroth`): the room's own Shadow is off and
    /// the boss is summoned from the area's placement.
    pub sephiroth: bool,
    /// `--sephiroth-result <file>`: written with `won` after the boss dies, then
    /// the room closes (the chained run goes on to the outro).
    pub sephiroth_result: Option<PathBuf>,
    /// The unattended run and the debug state: autoplay, captures, the exit code, the overlays and cheats.
    pub unattended: Unattended,
    /// The hits of this tick and the last: Sora's, the enemies', the victims', defeats and presses.
    pub hit_state: HitState,
    /// The mission's damage, tries, outcome and the game-over and choice requests.
    pub mission_state: MissionState,
    /// The pad and the presses queued for the field's next tick.
    pub input_queues: InputQueues,
    /// The lock-on: the selected target, the lock, Sora's own target and push shapes, the camera's watched actor.
    pub target_state: TargetState,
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
    /// Requests to open the camp, the save menu and the shop, and the presses that ask.
    pub menu_asks: MenuAsks,
    pub poses: HashMap<(Action, bool), usize>,
    pub clip_poses: Arc<Vec<ClipPoses>>,
    /// How Sora's body and Keyblades are drawn: skinning, parts and the weapon's meshes and effects.
    pub body_display: BodyDisplay,
    pub tick: u64,
    pub log: Option<File>,
    /// The limits: the second deck, the party limits and the one running, requests and their camera event.
    pub limits: Limits,
    /// Sora's magic: owned spells, running casts and their volumes.
    pub magic: Option<magic_room::MagicRt>,
    /// The effect queues and what the effect players keep between ticks.
    pub fx_state: FxState,
    /// The party's battle, spells, volumes, items, reserve and change requests.
    pub party_state: PartyState,
    /// The summons' tables, the summon out, and what the menu asked for.
    pub summons: Option<summon::Source>,
    pub summon: Option<summon::Summoned>,
    /// Summons asked for and dismissed, and what the summon commands keep.
    pub summon_asks: SummonAsks,
    /// The save's config bits (+0x41a4) as the camp's Config last left
    /// them, and the summons whose `appear` event has played
    /// (DAT_142a24ed8).
    pub config_flags: u32,
    /// The stick's request the summon's script reads (`player_get_movement`).
    pub summon_stick: [f32; 3],
    /// The unattended `--outfit-tour` (outfit.rs): its next step.
    pub outfit_tour: Option<usize>,
    /// Donald and Goofy, following Sora.
    pub party: Vec<party_room::MemberRt>,
    /// The area's and the story's signals: gates, the world menu, answers, doors, zones and resumes.
    pub world_signals: WorldSignals,
    pub items: Option<item_room::ItemRt>,
    /// Drive forms (None when the form tables could not be read).
    pub drive: Option<drive_room::DriveRt>,
    /// Sora's battle voices: 00battle `vtbl`, the voice bank and the scan.
    pub voices: Option<drive_room::Voices>,
    /// The field's sound bookkeeping: footsteps, ambience, stops, follows, banks and voices.
    pub sound_state: SoundState,
    /// The sounds asked for this tick and the ones playing: queues, owners, keys, fades, steps and spots.
    pub sound_requests: SoundRequests,
    /// What an effect started with a gallery actor reads of it each tick
    /// (FUN_1402c5f70 / FUN_1402c58f0); gone once the actor is deleted.
    pub(super) actor_held: HashMap<u64, bound_object::Held>,
    /// The pad's vibration: its library, this tick's rumble and the motors.
    pub vibrations: Vibrations,
    /// The Keyblade swings' environment test (wall_hit.rs).
    pub wall: wall_hit::WallHit,
    pub enemy: Option<EnemyRuntime>,
    pub display: Vec<Vec3>,
    /// Sora's shown pose: the frame, bones, joints and chains drawn and the pose a blend starts from.
    pub pose_display: PoseDisplay,
    /// The camera's and the screen's requests: moves, fades, overlay and chest cameras, blur, tint, lasers.
    pub screen_state: ScreenState,
    /// What was picked up this tick for the HUD's notices, and the chest or pieces it came from.
    pub treasure: Treasure,
    /// A created attack's move builder parts while Sora plays it.
    pub move_runner: move_runner::Runner,
    /// Code mods' attack volumes this tick (`mod_hooks`, `attack_sphere`):
    /// instance key, ATKP row, spheres; struck as Sora's own.
    pub mod_attacks: Vec<super::screen_compose::ActiveVolume>,
    /// What code mods asked of the field with host API 1.15: talk windows,
    /// information lines, Triangle prompts, enemy-side attack volumes and
    /// cutscenes (`mod_ui`).
    pub mod_ui: super::mod_ui::ModUi,
    /// The battle actors' poses, bones and centres as last shown.
    pub actor_state: ActorState,
    /// Field talk: control locked, and this tick's reaction / advance
    /// presses (Triangle; decide, back or Triangle).
    pub talking: bool,
    /// The save the room started from and what a new one is built on.
    pub save: game_save::SaveState,
    /// The reaction-command search's records and the command manager's
    /// reaction state: the slot, the held command, this tick's press
    /// (reaction_command.rs).
    pub reaction_commands: Option<reaction_command::Commands>,
    pub reaction: reaction_command::State,
    /// Offers the search made so far (the tours alternate on it).
    pub offers_seen: u32,
    /// The battle's state and rules: the won flag, its style, the prizes, the game speed and the field's step.
    pub battle_rules: BattleRules,
    /// The object whose own `comd` art the command menu wears
    /// (`obj_hook_command_image`, FUN_1403daf00).
    pub menu_object_skin: Option<u32>,
    /// A script object's list deck (`obj_set_special_command`,
    /// object_deck.rs).
    pub object_deck: Option<super::object_deck::Deck>,
    /// The battle actor whose script leads the party member (its thread
    /// hooked on the member's stand-in, boss.rs `lead_partner`).
    pub partner_lead: Option<u64>,
    /// The area's mission (boss.rs), whether its load was tried, the event
    /// signals posted for it, and whether its clear has finished.
    pub mission: Option<boss::Mission>,
    /// King Mickey's turn after Sora's fall (mickey.rs).
    pub mickey: Option<mickey::MickeyTurn>,
    /// Mickey's rescue: his random stream, stand-up, event, lying and the friends' fade.
    pub mickey_state: MickeyState,
    /// The current events held apart from their objects (current_event.rs).
    pub current_event: current_event::Holds,
}

/// Sora's record: abilities, equipment, gear totals, slots, attack shapes, weight and shortcuts.
pub struct SoraRecord {
    /// Builds the player's ability record from equipped slots.
    pub ability_source: AbilitySource,
    /// Current equipment feeding the battle ability rebuild, separate from decoded data.
    pub equipment: pause_menu::items::Equipment,
    /// What that equipment adds to Sora's Strength, Magic, Defense, AP and
    /// resists (FUN_1403c1d90); the level and record numbers excluded.
    pub gear: player::equipment_stats::Totals,
    /// The member's 80 ability slots persist even when no camp UI is loaded.
    pub ability_slots: Vec<u16>,
    /// The shown kit's attack shapes by collision group.
    pub sora_attack: HashMap<u8, Vec<character_kit::AttackShape>>,
    /// Sora's objentry weight (vacuums).
    pub sora_weight: f32,
    pub shortcuts: [u16; 4],
}

/// The battle's state and rules: the won flag, its style, the prizes, the game speed and the field's step.
pub struct BattleRules {
    /// DAT_142a11400 bit 1: a mission's boss was beaten (commands locked,
    /// Sora cannot be hurt).
    pub battle_won: bool,
    /// DAT_142a11404: the battle style (2: a mission's boss style, forced
    /// for the whole mission by its record's flag bit 0, FUN_1403ab690).
    pub battle_style: u8,
    /// The place has a `PRIZE_COLOSSEUM` (objentry 0x859, the Coliseum
    /// rounds' set `b_z0`): its singleton (DAT_142aea420) scores each kill
    /// (FUN_140414b50).
    pub colosseum_prize: bool,
    /// The place has a `PRIZE_TT` (a Struggle match) and its orbs out.
    pub struggle_prize: bool,
    pub struggle_orbs: Vec<struggle_orbs::StruggleOrb>,
    /// The game speed (DAT_140717424) a running overlay set, the share of a
    /// field step it has accumulated, and whether the field steps now.
    pub game_speed: f32,
    pub speed_carry: f32,
    pub field_step: bool,
}

/// The limits: the second deck, the party limits and the one running, requests and their camera event.
pub struct Limits {
    pub limit: Option<u64>,
    /// The second command deck (Summon, Party, Limit) and its lists.
    pub second_deck: Option<second_deck::SecondDeck>,
    /// The party limits' files, the limit running and the one the menu
    /// asked for.
    pub party_limits: Arc<party_limit::LimitSource>,
    pub party_limit: Option<party_limit::Running>,
    pub limit_request: Option<u16>,
    /// Decide on a row a limit's command took this tick: its override
    /// record (0 the Attack row, 2 the Limit row).
    pub limit_decide: Option<usize>,
    /// A limit's camera event (trap 2:50, FUN_1403d8cf0) and the view it
    /// gives this frame.
    pub limit_event: Option<boss::Overlay>,
    /// The top deck's rows while a limit has the menu.
    pub deck_saved: Option<(Vec<Item>, Vec<Option<usize>>)>,
}

/// The battle actors' poses, bones and centres as last shown.
pub struct ActorState {
    /// Battle actors' scene position and yaw this tick, and the motion
    /// serial and frame their triggers were last scanned at.
    pub actor_poses: HashMap<u64, (Vec3, f32)>,
    /// The battle actors' bones of this tick (effects bound to them).
    pub actor_bones: HashMap<u64, enemy_combat::ActorBones>,
    /// Each battle actor's body-centre and heal-point offsets (bone codes
    /// 0x4001 / 0x4009, [`enemy_combat::centre_offsets`]).
    pub actor_centres: HashMap<u64, [Vec3; 2]>,
    pub actor_scan: HashMap<u64, (u64, f32)>,
}

/// A script's call on the party's warp trail (10:56, 10:57, 6:13).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WarpCall {
    /// Room coordinates (scene), and 10:56's radius.
    Point([f32; 3], Option<f32>),
    Force(usize),
}

/// The area's and the story's signals: gates, the world menu, answers, doors, zones and resumes.
pub struct WorldSignals {
    /// A gate's reaction was taken: `LoadedArea::gates` index.
    pub gate_wanted: Option<usize>,
    /// The same for an object that is made as an actor too and whose own
    /// shape won the slot: its command and where it stands (the gate is
    /// looked up by them, `room_simulate`).
    pub gate_object_wanted: Option<(u16, Vec3)>,
    /// A world screen's open signal (FUN_1402e4570), and the answer it
    /// raised on close (FUN_1402f5e50).
    pub world_menu_wanted: Option<i32>,
    pub answer_signal: Option<i32>,
    /// A Coliseum cup's Yes (FUN_14030a3b0): battle program, entrance.
    pub answer_jump: Option<(u16, u8)>,
    /// The other world a door is fading out to, and the map, battle and
    /// event programs to enter it by (-1: the story's own).
    pub door_out: Option<((u8, u8, u8), [i16; 3])>,
    pub mission_signals: Vec<(i32, i32)>,
    /// The map groups the scripts showed or hid (1:36 / 1:37), in order.
    pub map_groups: Vec<(u8, bool)>,
    /// The groups they have shown and hidden in this load of the room, a bit
    /// each, for a party's other players (`shared_enemies::RoomShows`).
    pub script_groups: [u64; 2],
    /// The tutorial windows the mission's script asked for (1:296), for
    /// `field_tutorial::tick` to open.
    pub tutorials: Vec<u32>,
    /// A tutorial window exists (DAT_142a16328, native 1:301's answer).
    pub tutorial_open: bool,
    /// The scripts' message balloons this frame (1:32 / 1:33): the window's
    /// handle, and the message to open (`None`: close it).
    pub balloons: Vec<(u32, Option<u32>)>,
    /// Each balloon still up and its window state (0 while it opens, 3 once
    /// its last page is read), for `method_message_is_end`.
    pub balloon_states: Vec<(u32, u8)>,
    /// The scripts' warp-point calls this tick (`party_warp::tick` takes
    /// them): a place pushed (radius `None`), a place with its radius, or a
    /// member's forced warp (party list entry).
    pub warp_calls: Vec<WarpCall>,
    /// The party's warp trail (DAT_140ad6ae0) and each slot's part of it.
    pub party_trail: player::party_warp::Trail,
    pub party_warp: [player::party_warp::Member; 3],
    /// FUN_1403a1f50: the area's object budget left (`area_cost_rest`,
    /// 1:197), as area_enemies.rs counts it.
    pub area_cost_rest: f32,
    /// The Light Cycle's turn prompt task and this frame's HUD plays
    /// (light_cycle_race.rs).
    pub cycle_prompt: player::light_cycle::Prompt,
    pub cycle_prompt_plays: Vec<player::light_cycle::PromptPlay>,
    /// The same signals, after the mission's, for the area's event entries
    /// (story_events.rs; only with the switch on).
    pub story_signals: Vec<(i32, i32)>,
    /// The area's zone task (FUN_1403a4f90): Sora's zone tag (+0xcf4,
    /// `touch_zone`; `None` without an area) and each battle actor's, by
    /// actor id. Scripts read them the frame after.
    pub sora_zone: Option<u32>,
    pub actor_zones: Vec<(u64, u32)>,
    /// The event before this room was skipped (`DAT_142a104a8`): arrivals
    /// pass through skippable entries (story_events.rs) until the field
    /// starts.
    pub event_skipped: bool,
    /// `--story-resume x,y,z,yaw`: an event with no jump ended and the field
    /// comes back in place (FUN_1403ac750 state 9 with kind 0): Sora where
    /// he stood, and FUN_1403ac000 raises 0x4c in place of the arrival's
    /// signal 0 (story_events.rs).
    pub story_resume: Option<([f32; 3], f32, bool)>,
}

/// The camera's and the screen's requests: moves, fades, overlay and chest cameras, blur, tint, lasers.
pub struct ScreenState {
    /// A script's `camera_warp` (1:193) for the follow camera's next update.
    pub camera_warp: bool,
    /// A created move's camera this tick (`move_runner`): how far it turns
    /// to the locked target, and its shake (camera side, up).
    pub move_camera: (f32, [f32; 2]),
    pub screen_fade: Fade,
    /// A running mission overlay's camera (scene transform, field of view)
    /// and its `SeqBlur` weight with the event frame it belongs to.
    pub overlay_camera: Option<boss::OverlayView>,
    /// A big chest's event camera.
    pub chest_camera: Option<boss::OverlayView>,
    pub overlay_blur: Option<(f32, i32)>,
    /// The scripts' lights' scene tint (0x80 = 1.0, FUN_1403f7040).
    pub scene_tint: [u8; 3],
    pub mickey_camera: Option<boss::OverlayView>,
    pub limit_camera: Option<boss::OverlayView>,
    /// The final Xemnas's crowd of lasers as its host left it this tick
    /// (actor, object, crowd), for its effects to draw.
    pub laser_show: Option<(u64, u32, enemy::traps::laser::Crowd)>,
    /// The looks the crowd's effects wrote back, for its host's next tick.
    pub laser_looks: Option<enemy_script::LaserLooks>,
    /// The actor whose crowd's four effects are started.
    pub laser_fx: Option<u64>,
}

/// The sounds asked for this tick and the ones playing: queues, owners, keys, fades, steps and spots.
pub struct SoundRequests {
    /// Sound requests raised this tick: (id, cause).
    pub sound_queue: Vec<(u32, &'static str)>,
    /// Sound requests with a place (FUN_1401de150): (id, cause, scene
    /// position).
    pub sound_at: Vec<(u32, &'static str, [f32; 3])>,
    /// A created move's shaped sounds (`move_runner`): id, place, shape and
    /// the tick it started; and the ones playing, by key, with the tick
    /// their fade out begins and its length in seconds.
    pub move_sounds: Vec<(u32, [f32; 3], data::creations::SoundShape, f32)>,
    /// Each object's motion-sound slots (motion_sound), by owner.
    pub motion_sounds: HashMap<motion_sound::Owner, motion_sound::MotionSoundSlots>,
    /// Requests an object owns raised this tick (each with its own mixer
    /// key), the key counter, and owned keys to fade out over
    /// `motion_sound::SLOT_FADE` (FUN_1403c7300) or to stop at once.
    pub sound_owned: Vec<motion_sound::Request>,
    pub sound_keys: u32,
    pub sound_fades: Vec<u32>,
    pub steps: visual::footsteps::Steps,
    /// The room's spot sounds (`spot_sounds`).
    pub spots: Vec<spot_sounds::Spot>,
    /// Each battle actor's voice slot (enemy_battle::VoiceSlot).
    pub enemy_voice_slots: HashMap<u64, enemy_battle::VoiceSlot>,
    /// The voice bank of each battle enemy object (objentry id).
    pub enemy_voice_banks: HashMap<u32, u16>,
}

/// The unattended run and the debug state: autoplay, captures, the exit code, the overlays and cheats.
pub struct Unattended {
    pub autoplay: Option<PathBuf>,
    pub captures_taken: usize,
    pub capture_pending: bool,
    pub exit_code: Option<u8>,
    pub show_collision: bool,
    /// The debug menu's performance overlay (`perf_overlay`).
    pub perf_overlay: bool,
    pub rendered_frames: u64,
    pub autoplay_failed: bool,
    /// Texts for the information bar raised this tick (FUN_14017b710).
    pub info_texts: Vec<Vec<u8>>,
    /// Unattended capture ticks and end for this room.
    pub captures: Vec<u64>,
    pub autoplay_end: u64,
    /// Test-room aid (F4): a blow-reaction hit with no damage, to try the
    /// blow, Aerial Recovery and Retaliating Slash without a blowing enemy.
    pub debug_blow: bool,
    /// What the debug menu (F3) left switched on.
    pub cheats: debug_menu::Cheats,
    /// `--soak`: the magic tour's first part again and again, with Drive
    /// forms (soak_tour.rs); `--room-survey`: Sora stands, the view turns.
    pub soak: bool,
    pub room_survey: bool,
    /// The Drive form the tour casts in (`--magic-form`, 0 = none) and the
    /// ticks its change takes before the first cast.
    pub magic_form: u8,
    pub magic_shift: u64,
}

/// How Sora's body and Keyblades are drawn: skinning, parts and the weapon's meshes and effects.
pub struct BodyDisplay {
    /// Sora's body is skinned on the GPU (visual::skin): his root holds
    /// `display_bones` and `display` is kept only for unattended logs.
    pub sora_skinned: bool,
    /// The Keyblade (slot 0) and the Drive forms' second one (slot 1) are
    /// skinned on the GPU from their hand's `SkinPose` (room_spawn.rs
    /// `spawn_weapon`).
    pub weapon_skinned: bool,
    pub weapon2_skinned: bool,
    /// A skinned Keyblade's vertices as (bone, coordinates), for its parts'
    /// posed sort centres.
    pub weapon_rigid: Vec<(u16, [f32; 3])>,
    pub display_hand: Transform,
    pub weapon_indices: Vec<Vec<u32>>,
    /// The same for slot 1's Keyblade (the form's own).
    pub weapon2_indices: Vec<Vec<u32>>,
    /// The equipped Keyblade's own effects once a kit was built for it (None:
    /// the room's default), and whether the effect sources must take it.
    pub weapon_pax: Option<Arc<object_effect::Pax>>,
    pub weapon_pax_changed: bool,
    /// Slot 1's Keyblade effects (its own `obj/<model>.a.us`).
    pub weapon2_pax: Option<Arc<object_effect::Pax>>,
    /// The slot 0 Keyblade's model name (`obj/<name>.mdlx`), for code mods.
    pub weapon_name: String,
    pub part_indices: Vec<Vec<u32>>,
}

/// The party's battle, spells, volumes, items, reserve and change requests.
pub struct PartyState {
    /// The party's AI may cast (Donald's spells).
    pub party_spells: bool,
    /// The battle flag (`DAT_142a11404`) with its switching delay.
    pub party_battle: party_room::BattleMode,
    /// What the members' kinds are rebuilt from (a weapon change).
    pub party_reload: Option<Arc<party_room::ReloadSource>>,
    /// Aladdin's limit asked for every prize in the field this tick
    /// (`limit_aladdin_prize_drain`, FUN_1403dc0d0).
    pub prize_drain: bool,
    /// The field's party change running (YS::CHANGEIN, DAT_142ae5758) and
    /// the member (character) a Party-list entry asked to change.
    pub change_in: Option<party_change::ChangeIn>,
    pub party_change_request: Option<u8>,
    pub party_hit_state: party_hit_tour::State,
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
    /// The field talk's fade of the party, Sora included (FUN_140400f90:
    /// FUN_1403b7810(+0xa08, 1, 0, 10) on the three party slots of
    /// FUN_1403d5c50 as the talk starts, 0 -> 1 after it ends); `None` is
    /// shown.
    pub talk_fade: Option<enemy::sysobj::Fade>,
    /// The party slot the Magic menu's Cure target list picked (0 Sora)
    /// and the Magic row Cure was chosen from, while that list is open.
    pub cure_target: usize,
    pub cure_pick: Option<usize>,
    /// The row's reserve (`row[3]`).
    pub reserve: Option<party_room::Reserve>,
    /// A member joining beside the others while it loads (a code mod's
    /// `party_full`).
    pub joining: Option<party_room::Joining>,
    /// The party changes code mods asked for (`party` group, host API 1.4)
    /// not carried out yet, oldest first (`party_room::apply_mod_ops`).
    pub mod_ops: std::collections::VecDeque<code_mods::frame::PartyOp>,
    /// Members (by character) a mod asked to leave the party; their meshes
    /// go in `swap_weapons`.
    pub removing: Vec<u8>,
    /// Party events for the code mods' next tick: kind, a, b.
    pub mod_events: Vec<(u32, i32, i32)>,
    /// An event changed the party: the row before it, and sub-op 7's mode.
    pub party_notice: Option<([u8; 4], i16)>,
    /// The vacuums' pull on each party member this tick (boss::requests).
    pub party_push: Vec<[f32; 3]>,
}

/// The hits of this tick and the last: Sora's, the enemies', the victims', defeats and presses.
pub struct HitState {
    pub hero_hit_tick: Option<u64>,
    pub enemy_incoming_hits: u64,
    /// Hits Sora took this tick, for the mission's OBJ_DAMAGE; and the hit
    /// counts of the fighters it has seen.
    pub sora_damages: Vec<super::enemy_script::SoraDamage>,
    pub enemy_outgoing_hits: u64,
    /// Hits each victim has taken, for the alternating hit sound.
    pub victim_hits: HashMap<u64, u8>,
    /// This tick's defeated objects' keys (FUN_1403db680) and the reaction
    /// commands taken (FUN_1403a8b10), for the journal's counters.
    pub defeated_keys: Vec<u16>,
    pub command_presses: Vec<u16>,
    pub action_started: u64,
}

/// The effect queues and what the effect players keep between ticks.
pub struct FxState {
    /// The spell scripts' effect calls of this tick and the effects' state
    /// after the last effect update (`spell_fx`).
    pub fx_calls: Vec<spell_fx::Call>,
    /// Effect keys started with no anchor whose script's own object still
    /// owns them for the end rule (`BrainFx::owners`).
    pub fx_owners: Vec<(u64, player::magic::Anchor)>,
    /// Effect keys a code mod starts on a bone (host API 1.19,
    /// `effect_start_on`): the element follows its object's bone whatever
    /// its own flags say, the bone given or (None) its own.
    pub fx_binds: Vec<(u64, Option<i16>)>,
    pub fx_live: HashMap<u64, magic::FxLive>,
    pub effect_queue: Vec<EffectRequest>,
    /// Elements to start next tick at a place other than Sora's own.
    pub fx_queue: Vec<drive_fx::Placed>,
    /// Elements an extension starts, each with its style.
    pub fx_styled: Vec<(drive_fx::Placed, drive_fx::Style)>,
    /// Effect owners whose running instances are to be released.
    pub fx_release: Vec<u8>,
    /// Effect owners whose running instances fade out over the frames.
    pub fx_fade: Vec<(u8, f32)>,
    /// Map effect groups to end (None = all of them).
    pub fx_clear_map: Vec<Option<u8>>,
    /// The area's map effects still to be started (a new area).
    pub map_fx_pending: bool,
    /// The map's own effects, whose category elements are the ground dust.
    pub map_pax: Option<Arc<object_effect::Pax>>,
    /// Weapon trail: whether its effect is alive (the exe's handle at
    /// `obj+0xc00`, FUN_1403effa0), and the calibrated bone length.
    /// Each weapon slot's trail: live, and the blade length it measured.
    pub trail_live: [bool; 2],
    pub trail_length: [Option<f32>; 2],
    /// Cleanups asked for (cleanup.rs).
    pub cleanups: Vec<cleanup::Scope>,
}

/// The lock-on: the selected target, the lock, Sora's own target and push shapes, the camera's watched actor.
pub struct TargetState {
    pub selected_target: Option<[f32; 3]>,
    /// `friend_set_target` (10:14) mode 1 on a party member (by list
    /// entry): the place its battle target is held at, until mode 3 clears
    /// it.
    pub party_forced: [Option<[f32; 3]>; 3],
    pub target_locked: bool,
    pub player_target_shape: Option<object_collision::Entry>,
    /// Sora's HEAD shape (kind 0x11), the shown kit's: camera mode 6's anchor.
    pub player_head_shape: Option<object_collision::Entry>,
    /// Sora's push shapes (object collision kind 4).
    pub player_push_shapes: Vec<object_collision::Entry>,
    /// Sora's body shapes (kind 1, the shown kit's): what battle objects
    /// push each other with (FUN_14040ad70).
    pub sora_obj_shapes: Vec<object_collision::Entry>,
    /// Sora's item point (the shown kit's kind-8 entry,
    /// `CharacterKit::item_point`).
    pub sora_item_point: Option<object_collision::Entry>,
    /// Camera mode 3 (`camera_watch`) and the global screen fade dk::Fade
    /// scripts drive (boss.rs).
    pub camera_watch: Option<boss::Watch>,
}

/// The pad and the presses queued for the field's next tick.
#[derive(Default)]
pub struct InputQueues {
    /// The room's pad record (logical bits, pad mode 1 in the field) and
    /// this tick's PADDATA (stick bytes).
    pub pad: Pad,
    pub pad_data: controller::PadData,
    pub lock_queued: bool,
    pub cycle_queued: bool,
    pub jump_queued: bool,
    pub attack_queued: bool,
    pub guard_queued: bool,
    /// Face buttons pressed (logical bits 24..27) for a list-mode deck.
    pub face_queued: u8,
    /// L1-held shortcut presses of this tick (bit k = slot k) and the
    /// shortcut command ids (camp Customize).
    pub shortcut_queued: u8,
    /// The back button (Circle, logical bit 3) pressed this tick.
    pub back_queued: bool,
    /// The deck swap (left, logical 0x10000) and open (right, 0x10000000)
    /// pressed since the last tick.
    pub deck_queued: bool,
    pub open_queued: bool,
    pub menu_up_queued: bool,
    pub menu_down_queued: bool,
    pub rc_queued: bool,
    /// Triangle pressed since the last tick, for an extension's driver.
    pub flow_queued: bool,
    pub advance_queued: bool,
    /// The field's decide press this tick.
    pub decide_now: bool,
}

impl InputQueues {
    /// `simulate`'s menu Up and Down. While a field talk holds Sora they
    /// stay queued for the talk window's choice: `talk_tick` runs after
    /// `simulate` and takes them (FUN_1403bce30 mode 2 reads the pad
    /// itself, not through Sora's controls).
    pub fn take_menu_up_down(&mut self, talking: bool) -> (bool, bool) {
        let queued = (self.menu_up_queued, self.menu_down_queued);
        if !talking {
            self.menu_up_queued = false;
            self.menu_down_queued = false;
        }
        queued
    }

    /// `simulate`'s jump and decide; the decide stays queued during a talk
    /// as [`Self::take_menu_up_down`]'s presses do.
    pub fn take_jump_decide(&mut self, talking: bool) -> (bool, bool) {
        let queued = (self.jump_queued, self.attack_queued);
        self.jump_queued = false;
        if !talking {
            self.attack_queued = false;
        }
        queued
    }

    /// Drops every queued press (the pad state stays): an area's arrival
    /// turns the pad on with no edges pending (FUN_14039b6d0).
    pub fn drop_presses(&mut self) {
        *self = Self {
            pad: std::mem::take(&mut self.pad),
            pad_data: std::mem::take(&mut self.pad_data),
            ..Self::default()
        };
    }

    /// `talk_tick`'s Up, Down and Decide, taken every tick of a talk so a
    /// press made while a page reads does not decide the next page's choice.
    pub fn take_choice_presses(&mut self) -> [bool; 3] {
        [
            std::mem::take(&mut self.menu_up_queued),
            std::mem::take(&mut self.menu_down_queued),
            std::mem::take(&mut self.attack_queued),
        ]
    }
}

/// Requests to open the camp, the save menu and the shop, and the presses that ask.
pub struct MenuAsks {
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
    /// A save point's Save was chosen: the camp opens the file menu.
    pub save_menu_wanted: bool,
    /// A shop's signal was raised (FUN_1401518e0).
    pub shop_wanted: Option<i16>,
    /// Files the save point's menu wrote this run, and the world and area
    /// of the save point last used.
    pub files_saved: u32,
    pub save_place: Option<(u8, u8)>,
}

/// The field's sound bookkeeping: footsteps, ambience, stops, follows, banks and voices.
pub struct SoundState {
    /// Footsteps (frame trigger 2): the world's 12soundinfo, the current
    /// room's Sora bank, the step counter and the clip scan.
    pub step_info: Option<(u8, visual::footsteps::WorldInfo)>,
    pub step_bank: Option<i16>,
    /// The room's ambient bed request id (12soundinfo bank and number).
    pub ambient: Option<u32>,
    /// An enemy script's `sound_set_bgse_volume` this tick: the bed heard
    /// (`true`) or muted.
    pub ambient_heard: Option<bool>,
    pub step_scan: Option<(u64, Action, u32)>,
    pub dust_scan: Option<(u64, Action, u32)>,
    /// The scan of the actor's own frame-8 sounds.
    pub move_se_scan: Option<(u64, Action, u32)>,
    pub sound_key_stops: Vec<u32>,
    /// Gallery actors whose object is stopped this tick (stop requests,
    /// obj+0x64c bit 0: FUN_1403baad0).
    pub actor_stopped: std::collections::HashSet<u64>,
    /// Placed requests muted this frame: their effect is not drawn or its
    /// object is stopped (FUN_1402c58f0 -> FUN_1401df020).
    pub sound_mute: Vec<u32>,
    /// Where each placed request that follows its effect is this tick (id,
    /// scene position; FUN_1402c58f0 -> FUN_1401deee0).
    pub sound_follow: Vec<(u32, [f32; 3])>,
    /// How far this room's sounds carry (12soundinfo's 3D rate,
    /// FUN_1401def80).
    pub sound_range: f32,
    /// The room reverb's wet return (presetWet × the 12soundinfo level).
    pub reverb_wet: f32,
    /// Action start tick and clip tick already scanned for sound triggers.
    pub sound_frame: Option<(u64, u32)>,
    /// Looping sound requests to stop (a map effect that ended).
    pub sound_stops: Vec<u32>,
    /// The sounds of spell and Drive elements that finished this tick and
    /// that no running element still follows: their looping voices fade
    /// out (`Mixer::end_loops`); a one-shot plays to its end.
    pub loop_stops: Vec<u32>,
    pub move_sound_ends: Vec<(u32, u64, f32)>,
    pub move_sound_serial: u32,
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
    /// Sounds to decode ahead off the game's thread (the ambient beds of
    /// the areas next door, `Banks::warm_fresh` in `play_sounds`).
    pub warm_sounds: Vec<u32>,
}

/// The mission's damage, tries, outcome and the game-over and choice requests.
pub struct MissionState {
    pub mission_damage_seen: HashMap<u32, u32>,
    pub mission_tried: bool,
    /// `trap_mission_failed` ran: a boss fight's room ends (boss_fight.rs).
    pub mission_failed: bool,
    /// The failure's end calls the game over (`boss::fail_over`).
    pub game_over_wanted: bool,
    pub mission_cleared: bool,
    /// DAT_142a11400 bit 17 (`trap_status_no_gameover`, a Coliseum round's
    /// mission sets it): Sora's fall raises 0x5a instead of the game over
    /// (FUN_140403300); and whether it was raised for this fall.
    pub no_gameover: bool,
    pub no_gameover_raised: bool,
    /// DAT_142a11400 bit 20 (`status_close_pete_curtain`) as the mission's
    /// script left it: one of the terms that shut camera mode 6's follow gate.
    pub pete_curtain: bool,
    /// The command cage the mission's script holds (`command_cage_on`):
    /// the battle state stays on (DAT_142a11404 = 2).
    pub command_cage: bool,
    /// A mission's end asked for a mode-8 list (FUN_1403a3540): the
    /// definition and whether the mission was the Coliseum's (kind 0x1e).
    pub choice_wanted: Option<(u16, bool)>,
}

/// Mickey's rescue: his random stream, stand-up, event, lying and the friends' fade.
pub struct MickeyState {
    /// The engine generator (DAT_140783ca0) for Mickey's roll.
    pub mickey_rng: enemy::world::Lcg,
    /// Sora's stand-up after Mickey's revive (Mickey's motion slot 0xfd,
    /// FUN_140416100), by Mickey's object, waiting for Sora's own kit.
    pub mickey_stand_up: Option<u16>,
    /// The event of Mickey's archive FUN_1403db2f0 runs (his arrival's "00",
    /// the revive's "10"), the object its base follows, and its camera.
    pub mickey_event: Option<(boss::Overlay, mickey::EventBase)>,
    /// Sora's body lying in Mickey's motion slot 0xfc while Mickey plays.
    pub mickey_lying: Option<mickey::Lying>,
    /// The friends made anew after Mickey's revive, fading in (party index,
    /// their +0xa08 ramp).
    pub mickey_friends_fade: Vec<(usize, enemy::sysobj::Fade)>,
}

/// Summons asked for and dismissed, and what the summon commands keep.
pub struct SummonAsks {
    pub summon_request: Option<u16>,
    pub summon_dismiss: bool,
    pub summon_serial: u64,
    /// FUN_1403f3fa0's direction counter (DAT_142ae5d78).
    pub summon_octant: u32,
    pub summons_seen: u32,
    /// DAT_1409acdd7: Genie's form number (1 Valor, 2 Wisdom, 4 Master,
    /// 5 Final), kept between summons.
    pub summon_form: u8,
    /// A Genie form command picked from the deck (trigger 11 on Genie).
    pub genie_command: Option<u16>,
}

/// Sora's shown pose: the frame, bones, joints and chains drawn and the pose a blend starts from.
pub struct PoseDisplay {
    /// The clip frame the shown pose came from (research logging).
    pub display_frame: usize,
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
    pub shown_action: Option<(Action, u64)>,
}

/// The pad's vibration: its library, this tick's rumble and the motors.
pub struct Vibrations {
    /// Vibration: the waves, the running one, this tick's motor bytes (set
    /// once per simulation tick, sent to the pad by `rumble_output`) and the
    /// frame trigger 31 scan.
    pub vibration: Option<player::vibration::Library>,
    pub rumble: player::vibration::Playback,
    pub motors: [u8; 2],
    pub motors_fresh: bool,
    pub vibration_scan: Option<(u64, Action, u32)>,
}

/// What was picked up this tick for the HUD's notices, and the chest or pieces it came from.
pub struct Treasure {
    /// Items whose name window is due (FUN_1401595d0): the boxes that arrived.
    pub treasure_items: Vec<u16>,
    /// Items a chest gave, for its window (FUN_140159550).
    pub treasure_boxes: Vec<u16>,
    /// A big chest's item, for dk::TREASURE_EVENT_INFO (FUN_1401595b0).
    pub treasure_events: Vec<u16>,
    /// Texts due in the prize window as they are (FUN_1401595d0 with a
    /// message already made, as a taken puzzle piece's name).
    pub treasure_texts: Vec<Vec<u8>>,
    /// A chest's reaction was taken (reaction_command.rs).
    pub chest_wanted: Option<usize>,
    /// Pieces a script's `jigsaw_get` gave this tick: (puzzle, piece).
    pub jigsaw_got: Vec<(u8, u8)>,
}

/// Which unattended tours this run plays. Some go together (the party
/// tours run inside the magic tour's setup, the place tour inside the
/// outfit tour), so they are flags, not one choice.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tours {
    /// `--enemy-tour`.
    pub enemy: bool,
    /// `--enemy-battle-tour`.
    pub enemy_battle: bool,
    /// `--sephiroth-tour <dir>`: the fight played unattended (sephiroth.rs).
    pub sephiroth: bool,
    /// `--magic-tour`: the scripted spell and combo run (magic_tour.rs).
    pub magic: bool,
    /// The unattended `--growth-tour` (level-up and bonus panels).
    pub growth: bool,
    /// The unattended `--prize-tour` (prize sprites and the heal effect).
    pub prize: bool,
    /// The unattended `--npc-tour` (Sora walks into a townsperson).
    pub npc: bool,
    /// The unattended `--save-point-tour` (Sora stands on the area's save
    /// point with his MP spent).
    pub save_point: bool,
    /// The unattended `--journal-tour` (the journal's Limits pages).
    pub journal: bool,
    /// The unattended `--badge-tour` (an item pickup, then the camp's NEW! badges).
    pub badge: bool,
    /// The unattended `--command-deck-tour` (deck_tour.rs).
    pub deck: bool,
    /// The unattended `--party-limit-tour` (limit_tour.rs).
    pub limit: bool,
    /// The unattended `--limit-form-tour` (limit_form_tour.rs).
    pub limit_form: bool,
    /// That tour goes through the costume worlds (`--place-tour`).
    pub place: bool,
    /// The unattended `--party-items-tour` (party_items_tour.rs).
    pub party_items: bool,
    /// The unattended `--party-camp-tour` (party_camp_tour.rs).
    pub party_camp: bool,
    /// The unattended `--summon-tour` (summon_tour.rs).
    pub summon: bool,
    /// The party-hit tour (`--party-hit-tour`).
    pub party_hit: bool,
    /// The party-animation tour (`--party-anim-tour`).
    pub party_anim: bool,
    /// The unattended `--chest-tour`.
    pub chest: bool,
    /// The unattended `--crowd-tour`.
    pub crowd: bool,
    /// The unattended `--piece-tour`.
    pub piece: bool,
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
    pub friends: [Option<FriendGauge>; 3],
    pub friend_faces: [Option<usize>; 3],
    /// The other player (slot) each gauge shows instead of a member.
    /// [rewrite design]
    pub friend_players: [Option<u8>; 3],
    /// Each party seat's face (its sheet here and its scale on a party
    /// gauge), for the gauges that show other players (party_bodies.rs).
    /// [rewrite design]
    pub seat_faces: [Option<(usize, f32)>; 4],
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
    /// The canvas image and its pixels per layout unit across and down.
    pub image: Handle<Image>,
    pub scale: [f32; 2],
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
    /// HUD layers 7..10 are off (FUN_14017b440: flag 2 on every object of
    /// those layers, the limit's gauge and counter and the mission's
    /// gauges, counters and timers): a summon's `appear` event runs
    /// (FUN_1403de610, until FUN_14017b4a0).
    pub widgets_hidden: bool,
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
    pub(super) const SHOWN: FadeRamp = FadeRamp {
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
        let key = motion_sound::next_key(&mut self.sound_requests.sound_keys);
        self.sound_requests.sound_owned.push(motion_sound::Request {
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
            self.sound_requests.motion_sounds.entry(owner).or_default(),
            &mut self.sound_requests.sound_keys,
            &mut self.sound_requests.sound_owned,
            &mut self.sound_requests.sound_at,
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
            self.sound_requests.motion_sounds.entry(owner).or_default(),
            &mut self.sound_requests.sound_keys,
            &mut self.sound_requests.sound_owned,
            &mut self.sound_requests.sound_at,
            (slot_id, id, cause, owner, at),
        );
    }

    /// FUN_1403c7300 on `owner`'s slots (a motion start, the object's
    /// removal): their sounds fade out and the slots clear.
    pub fn clear_slot_sounds(&mut self, owner: motion_sound::Owner) {
        if let Some(slots) = self.sound_requests.motion_sounds.get_mut(&owner) {
            let keys = slots.clear();
            self.sound_requests.sound_fades.extend(keys);
        }
    }

    /// A gallery actor was deleted: its slot sounds fade (FUN_1403dabe0)
    /// and its voice line stops (FUN_1403da540 -> FUN_1403cd8e0).
    pub fn forget_actor(&mut self, id: u64) {
        self.clear_slot_sounds(motion_sound::Owner::Actor(id));
        self.sound_requests
            .motion_sounds
            .remove(&motion_sound::Owner::Actor(id));
        if let Some(key) = self
            .sound_requests
            .enemy_voice_slots
            .remove(&id)
            .and_then(|s| s.playing_key())
        {
            self.sound_state.sound_key_stops.push(key);
        }
        self.sound_state.actor_stopped.remove(&id);
        self.actor_held.remove(&id);
        // Spell effects snapshot these maps every frame. Retaining a
        // deleted actor would keep its last transform and bone data alive.
        self.actor_state.actor_poses.remove(&id);
        self.actor_state.actor_bones.remove(&id);
        self.actor_state.actor_centres.remove(&id);
        self.actor_state.actor_scan.remove(&id);
    }

    /// A run log is open (`--log`): `event` writes only then, so records
    /// built only for the log can be skipped without one.
    pub fn logging(&self) -> bool {
        self.log.is_some()
    }

    pub fn event(&mut self, value: serde_json::Value) {
        crate::event_log::write_to(&mut self.log, &value);
    }
}

/// The weapon root, distinct from Sora's root transform.
pub type WeaponOnly = (With<WeaponRoot>, Without<SoraRoot>);

/// The camera never shares a transform with Sora's hierarchy. The model
/// targets' cameras (the camp members', the journal / shop / world screen
/// model's) are left out too: one of them matching made `single_mut` fail
/// and the room's camera stood still for good after the shop showed its
/// Moogle (T1184). The debug menu's model preview camera too: while it
/// stood the room's camera stopped where it was (T1302).
pub type CameraOnly = (
    With<Camera3d>,
    Without<SoraRoot>,
    Without<WeaponRoot>,
    Without<SnapshotCamera>,
    Without<MenuCamera>,
    Without<JournalModelCamera>,
    Without<super::debug_menu::preview::PreviewCamera>,
);

/// Sora's body parts and the Keyblade's.
pub type SoraOrWeapon = Or<(With<SoraPart>, With<WeaponPart>)>;

#[cfg(test)]
mod tests {
    use super::InputQueues;

    /// T1182: a field talk's choice gets the presses `simulate` saw (it
    /// runs first), and they are gone after; outside a talk `simulate`
    /// keeps taking them.
    #[test]
    fn talk_choice_keeps_presses_from_simulate() {
        let mut q = InputQueues {
            menu_down_queued: true,
            attack_queued: true,
            jump_queued: true,
            ..Default::default()
        };
        assert_eq!(q.take_menu_up_down(true), (false, true));
        assert_eq!(q.take_jump_decide(true), (true, true));
        assert!(!q.jump_queued);
        assert_eq!(q.take_choice_presses(), [false, true, true]);
        assert_eq!(q.take_choice_presses(), [false; 3]);

        q.menu_up_queued = true;
        q.attack_queued = true;
        assert_eq!(q.take_menu_up_down(false), (true, false));
        assert_eq!(q.take_jump_decide(false), (false, true));
        assert_eq!(q.take_choice_presses(), [false; 3]);
    }
}
