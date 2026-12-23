//! Traps that hand a request to a subsystem this crate does not own (the
//! camera, the screen, the mission HUD, sound, the party, the prize tables)
//! and the world state a few of them change (lights, the global status bits,
//! enemy units). Translated from the executable (Steam build 15194255); each
//! doc line names the wrapper and the routine it calls.
//!
//! A request becomes an [`Event::Service`] carrying the trap's name and its
//! operands decoded as far as the wrapper does before the hand-over (objects
//! resolved, vectors read in the engine's +Y-up frame). What the host does
//! with it is the host's; this crate only guarantees that the script's call
//! was made with these operands, in this order. [U] Where a trap returns a
//! value from the other subsystem the value comes from the host's
//! [`Env`](crate::env::Env) (0 when it has none).

use super::math::{native, read_native};
use crate::script::{Fault, Memory, Slot};
use crate::sysobj::class_flag;
use crate::world::{
    Ctx, Event, LIGHT_HANDLES, Light, MESSAGE_HANDLES, MUNNY_CAP, ObjId, PICTURE_HANDLES,
    PLAYER_OBJECT, SysRef, TrapFn, VACUUM_HANDLES, Vacuum, status,
};

type Args = [Slot; 16];

pub fn lookup(table: u16, index: u16) -> Option<TrapFn> {
    Some(match (table, index) {
        // What the bosses' and field objects' scripts ask of hosts not here.
        (1, 36) => bg_hide,
        (1, 37) => bg_show,
        (1, 158) => bg_belt_conveyor,
        (1, 159) => bg_uvscroll_speed,
        (1, 200) => bg_collision_type,
        (1, 275) => recov_holylight,
        (1, 322) => command_enable_item,
        (1, 334) => command_enable,
        (1, 349) => effect_kill_all,
        (2, 0) => exec_damage,
        (10, 43) => set_use_mp,
        // Lights.
        (1, 181) => light_create,
        (1, 182) => light_set_flag,
        (1, 183) => light_set_color,
        (1, 184) => light_fadeout,
        (1, 251) => light_fadein,
        (1, 257) => light_fog_near,
        (1, 258) => light_fog_far,
        (1, 259) => light_fog_min,
        (1, 260) => light_fog_max,
        // The global status bits and the enemy units.
        (1, 187) => prize_drain_start,
        (1, 188) => prize_drain_end,
        (1, 204) => force_leave_start,
        (1, 286) => hide_shadow,
        (1, 287) => show_shadow,
        (6, 19) => peterpan_prize_drain_start,
        (6, 20) => peterpan_prize_drain_end,
        // Battle and summon state.
        (1, 244) => is_battle,
        (1, 274) => event_rest_time,
        (2, 75) => summon_is_tink_exist,
        (1, 205) => force_leave_end,
        (1, 202) => unit_disable,
        (1, 203) => unit_enable,
        (1, 320) => unit_enemy_count,
        // Host state read by scripts.
        (0, 80) => pad_is_button,
        (0, 81) => pad_is_trigger,
        (1, 197) => area_cost_rest,
        (4, 35) => score_type,
        (4, 36) => score_score,
        (1, 355) => player_can_capture_form,
        (7, 33) => enemy_summon_entry,
        (1, 316) | (8, 8) => host_vector,
        (0, 54) => effect_dir,
        // Requests handed on.
        (0, 31) => screen_whiteout,
        (0, 87) => screen_fadeout,
        (0, 88) => screen_fadein,
        (0, 104) => sound_set_bgse_volume,
        (0, 65) => sound_play_system,
        (1, 261) => sheet_munny,
        (1, 280) => sheet_add_munny,
        (1, 164) => object_camera_start_global,
        (1, 193) => camera_warp,
        (1, 207) => camera_watch,
        (1, 223) => camera_cancel_event,
        (1, 237) => command_override_top,
        (1, 281) => camera_begin_scope,
        (1, 283) => camera_end_scope,
        (1, 312) => camera_scope_zoom,
        (1, 313) => camera_scope_closeup,
        (1, 314) => camera_scope_target,
        (6, 0) => camera_shake,
        (1, 326) => bg_animation_speed,
        (1, 354) => event_layer_off,
        (1, 356) => event_layer_on,
        (1, 91) => obj_star,
        (1, 185) => set_parts_color,
        (1, 186) => reset_parts_color,
        (1, 194) => set_stealth,
        (1, 195) => reset_stealth,
        (1, 255) => disable_occ,
        (1, 256) => enable_occ,
        (1, 335) => disable_occ_bone,
        (1, 336) => enable_occ_bone,
        (1, 344) => clear_occ,
        (1, 26) => area_battle_set,
        (1, 310) => obj_get_weight,
        (1, 317) => no_gameover,
        (1, 117) => command_cage_on,
        (1, 118) => command_cage_off,
        (1, 268) => action_lightcycle,
        (6, 62) => carpet_idle,
        (1, 226) => scatter_prize_mu,
        (1, 278) => scatter_prize,
        (1, 279) => prize_appear_tr,
        (1, 363) => prize_appear_xaldin,
        (6, 1) => prize_appear,
        (1, 327) => prize_get_all,
        (1, 342) => prize_appear_num,
        (1, 362) => treasure_get,
        (1, 364) => jigsaw_get,
        (1, 296) => tutorial_open,
        (1, 337) => command_set_side_b,
        (1, 284) => tutorial_pause,
        (1, 359) => hook_command_image,
        (1, 360) => reset_command_image,
        (1, 365) => command_disable_group,
        (1, 366) => command_enable_group,
        (1, 285) => show_picture,
        (1, 290) => picture_change,
        (1, 315) => picture_set_pos,
        (6, 27) => player_dice,
        (6, 28) => dice_set_spec,
        (6, 29) => player_card,
        (6, 30) => card_set_spec,
        (6, 70) => play_se_loop,
        (6, 71) => fadeout_se,
        (1, 277) => reraise,
        (4, 38) => score_get,
        (8, 2) => set_xyzrot,
        (8, 3) => crowd_laser_start,
        (8, 4) => crowd_laser_attack,
        (8, 5) => crowd_laser_end,
        (8, 6) => laser_optimize,
        (8, 7) => laser_optimize_end,
        (10, 6) => friend_set_special_command,
        (10, 7) => friend_reset_special_command,
        (10, 14) => friend_set_target,
        (10, 48) => friend_disable_follow,
        (10, 56) => friend_invalidate_warp,
        (10, 57) => friend_add_warp,
        (6, 13) => friend_force_warp,
        (6, 14) => friend_get,
        (6, 59) => xemnas_get_obj,
        (1, 234) => party_get_weapon,
        (6, 58) => act_child_push,
        (1, 169) => effect_unbind,
        (10, 58) => friend_link_magic,
        (10, 35) => friend_get_action_param,
        (1, 242) => player_capture_form,
        (1, 243) => player_capture_form_end,
        // Vacuums.
        (2, 77) => vacuum_create,
        (2, 78) => vacuum_destroy,
        (2, 79) => vacuum_set_flag,
        (2, 80) => vacuum_set_position,
        (2, 81) => vacuum_set_18,
        (2, 82) => vacuum_set_24,
        (2, 83) => vacuum_set_28,
        (2, 84) => vacuum_set_2c,
        (7, 32) => vacuum_set_effective_range,
        // Requests and reads whose subsystem the host owns.
        (1, 157) | (1, 219) => object_camera_start,
        (1, 165) => command_override,
        (0, 32) => screen_whitein,
        (1, 295) => camera_reset,
        (0, 14) => progress_set_flag,
        (1, 32) => message_open,
        (1, 33) => message_close,
        // The object list and the map.
        (1, 331) => obj_each_all,
        (2, 4) => enemy_each,
        (1, 135) => bg_cross_pos,
        _ => return None,
    })
}

// --- Decoding -----------------------------------------------------------

pub(super) fn object_of(ctx: &Ctx<'_>, m: &Memory<'_>, ai: u32) -> Option<ObjId> {
    match ctx.sys_ref_ai(m, ai).ok()? {
        SysRef::Player => Some(PLAYER_OBJECT),
        SysRef::Object(id) => Some(id),
    }
}

/// Hand a request on. `object` and `other` name the arguments that are AI
/// objects, `vector` the one that is a vector.
fn forward(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &Args,
    name: &'static str,
    object: Option<usize>,
    other: Option<usize>,
    vector: Option<usize>,
) -> Result<(), Fault> {
    let object = object.and_then(|k| object_of(ctx, m, args[k].value));
    let other = other.and_then(|k| object_of(ctx, m, args[k].value));
    let vector = match vector {
        Some(k) => Some(read_native(ctx, m, args[k].value)?),
        None => None,
    };
    let mut words = [0u32; 8];
    for (k, w) in words.iter_mut().enumerate() {
        *w = args[k].value;
    }
    ctx.world.events.push(Event::Service {
        name,
        object,
        other,
        words,
        vector,
    });
    Ok(())
}

/// FUN_1403db2f0: the object's camera `name` (its first four characters
/// packed, FUN_1403a6480 type 0x16) becomes the current event (kind 0xb,
/// FUN_1403abdc0 / FUN_1403ad2d0) until it has played. [U] The camera's view
/// is the host's; a camera the host does not know makes no event.
fn camera_event(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let entry = ctx.object(id)?.sys.entry_id;
    let text = m.string(args[1].value, 64).unwrap_or_default();
    let mut name = [0u8; 4];
    for (k, c) in text.iter().take(4).enumerate() {
        name[k] = *c;
    }
    if let Some(ticks) = ctx.env.object_camera_ticks(entry, name) {
        ctx.world.camera_event = Some(ticks);
    }
    // The host plays the camera: the request carries the name FUN_1403db2f0
    // packs (its second word is the script's string otherwise).
    if let Some(Event::Service {
        name: "obj_camera_start" | "obj_camera_start_global",
        words,
        ..
    }) = ctx.world.events.last_mut()
    {
        words[1] = u32::from_le_bytes(name);
    }
    Ok(())
}
/// 1:157 / 1:219 FUN_14042e070 and 1:164 FUN_14042e0d0 -> FUN_1403db2f0.
fn object_camera_start(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    obj_camera_start(ctx, m, args)?;
    camera_event(ctx, m, args)
}
fn object_camera_start_global(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    camera_start_global(ctx, m, args)?;
    camera_event(ctx, m, args)
}

/// 1:200 FUN_14042da80 (`obj_set_bg_collision_type`): the object's map
/// collision class (obj+0x740 bits 3-6) becomes the argument's low four bits.
/// The class picks the map polygons its body and its map-line queries meet
/// (class 2: polygons with attribute bit 6).
fn bg_collision_type(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let class = args[1].value & 0xf;
    let sys = &mut ctx.object(id)?.sys;
    sys.map_class = Some(class);
    if let Some(body) = sys.map_body.as_mut() {
        body.class = class;
    }
    Ok(())
}

/// 1:223 FUN_140430be0 (`camera_cancel`): while an event runs, it ends it
/// (state 4) and keeps its last view for the field camera when the argument
/// is nonzero (DAT_140b64fa0, as op 0x31 does). [U] The view is the host's:
/// the request goes on with its argument; the object camera's event that
/// `event_is_exec` reports ends here.
fn camera_cancel_event(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    ctx.world.camera_event = None;
    camera_cancel(ctx, m, args)
}

/// 8:3..8:5: the request is reported, and the crowd of lasers itself runs
/// in the script's world ([`super::laser`]).
fn crowd_laser_start(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    laser_start(ctx, m, args)?;
    super::laser::start(ctx, m, args)
}
fn crowd_laser_attack(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    laser_attack(ctx, m, args)?;
    super::laser::attack(ctx, m, args)
}
fn crowd_laser_end(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    laser_end(ctx, m, args)?;
    super::laser::end(ctx, m, args)
}

/// 2:0 FUN_140431b10: the first object's reaction (its vt+0xc8, FUN_1403d2fe0)
/// to the damage record the second argument names, at once. The record is
/// the object's own last one (the scripts call it from their damage trigger
/// with the record they were handed).
fn exec_damage(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let env = ctx.env;
    // A carried object let go runs its attach's routine (FUN_1403e2000), as
    // `obj_detach` does.
    if let Some(callback) = ctx.object(id)?.exec_damage(env) {
        ctx.attach_callback(callback);
    }
    Ok(())
}

macro_rules! forward_traps {
    ($($name:ident = $label:literal, $object:expr, $other:expr, $vector:expr;)*) => {$(
        fn $name(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
            forward(ctx, m, args, $label, $object, $other, $vector)
        }
    )*};
}

forward_traps! {
    // 1:36 FUN_14042e690 and 1:37 FUN_14042e6a0: a group of the room's map
    // goes or comes, its meshes, collision and effects together.
    bg_hide = "bg_hide", None, None, None;
    bg_show = "bg_show", None, None, None;
    bg_belt_conveyor = "bg_set_belt_conveyor", None, None, Some(0);
    bg_uvscroll_speed = "bg_set_uvscroll_speed", None, None, None;
    recov_holylight = "obj_recov_holylight", Some(0), None, None;
    command_enable_item = "command_enable_item", None, None, None;
    command_enable = "command_enable", None, None, None;
    effect_kill_all = "obj_effect_kill_all", Some(0), None, None;
    set_use_mp = "obj_set_use_mp", Some(0), None, None;
    obj_camera_start = "obj_camera_start", Some(0), Some(2), None;
    command_override = "command_override", None, Some(2), None;
    screen_whitein = "func_screen_whitein", None, None, None;
    camera_reset = "camera_reset", None, None, None;
    message_close = "message_close", None, None, None;
    screen_whiteout = "func_screen_whiteout", None, None, None;
    screen_fadein = "screen_fadein", None, None, None;
    screen_fadeout = "screen_fadeout", None, None, None;
    // 0:104 FUN_14041e840: every request of kind 2 (FUN_1401ddde0, the
    // room's ambient bed, FUN_140155340 / FUN_140155380) is muted (+0x28
    // bit 3) for `args[0]` 0 or less, and heard again above 0.
    sound_set_bgse_volume = "sound_set_bgse_volume", None, None, None;
    camera_start_global = "obj_camera_start_global", Some(0), None, None;
    camera_warp = "camera_warp", None, None, None;
    camera_watch = "camera_watch", Some(0), None, None;
    camera_cancel = "camera_cancel", None, None, None;
    command_override_top = "command_override_top", Some(4), None, None;
    camera_begin_scope = "camera_begin_scope", Some(0), None, None;
    camera_end_scope = "camera_end_scope", None, None, None;
    camera_scope_zoom = "camera_set_scope_zoom", None, None, None;
    camera_scope_closeup = "camera_set_scope_closeup_distance", None, None, None;
    camera_scope_target = "camera_set_scope_target_pos", None, None, Some(0);
    camera_shake = "camera_shake", None, None, None;
    bg_animation_speed = "bg_set_animation_speed", None, None, None;
    event_layer_off = "event_layer_off", None, None, None;
    event_layer_on = "event_layer_on", None, None, None;
    obj_star = "obj_star", Some(0), None, None;
    disable_occ = "obj_disable_occ", Some(0), None, None;
    enable_occ = "obj_enable_occ", Some(0), None, None;
    disable_occ_bone = "obj_disable_occ_bone", Some(0), None, None;
    enable_occ_bone = "obj_enable_occ_bone", Some(0), None, None;
    // 1:344 FUN_14042c500: the object's meshes are dropped (the host's).
    clear_occ = "obj_clear_occ", Some(0), None, None;
    carpet_idle = "obj_carpet_obj_idle", Some(0), None, None;
    // `PRIZE_TR`'s prizes (objentry 0x74b, class 0xc: FUN_14042a920 keeps
    // its pool in DAT_142af8b48). 1:278 FUN_14042c9e0 and 1:279
    // FUN_1404313a0 (a NaN word read as 0) -> FUN_14042a980: `args[1]` of
    // them at the object or at the vector; 1:327 FUN_140431430 ->
    // FUN_14042a9d0: every one not taken yet flies into the object
    // (FUN_140413650 mode 0). The host keeps the pool.
    scatter_prize = "obj_scatter_prize_tr", Some(0), None, None;
    // 1:226 FUN_14042c990 -> FUN_140414220: `PRIZE_MU`'s prizes worth the
    // float `args[1]` at the object (FUN_1403b5cb0). The host keeps the pool.
    scatter_prize_mu = "obj_scatter_prize_mu", Some(0), None, None;
    prize_appear_tr = "prize_appear_tr", None, None, Some(0);
    // 1:363 FUN_140431610 (a NaN word read as 0) -> FUN_14042ad40: `args[1]`
    // of `PRIZE_M_EX350_03`'s prizes (DAT_142af8b90) at the vector.
    prize_appear_xaldin = "prize_appear_xaldin", None, None, Some(0);
    prize_appear = "prize_appear", None, None, Some(0);
    prize_get_all = "prize_get_all_tr", Some(0), None, None;
    prize_appear_num = "prize_appear_num", None, None, Some(0);
    treasure_get = "treasure_get", None, None, None;
    // 1:364 FUN_140431820: bit (piece & 31) of word (piece >> 5) + puzzle * 2
    // of the save's piece words (save+0x24a0) is set; nothing else. The host
    // owns the save.
    jigsaw_get = "jigsaw_get", None, None, None;
    // FUN_1404316e0 makes a menu::TutorialWidget; the room has none.
    tutorial_open = "trap_tutorial_open", None, None, None;
    // 1:337 FUN_140430170: Sora's command menu shows its second deck
    // (+0xbd4 = 6, FUN_1403b2800(mgr, 6, 0)) with its submenu closed
    // (FUN_1403b20f0(mgr, 0)), neither with a sound.
    command_set_side_b = "command_set_side_b", None, None, None;
    // 1:284 FUN_140431680 makes a YS::TUTORIAL_PAUSE over the message (its
    // pages shown as a pause screen); the host records it [not drawn].
    tutorial_pause = "trap_tutorial_pause", None, None, None;
    hook_command_image = "obj_hook_command_image", Some(0), None, None;
    reset_command_image = "obj_reset_command_image", Some(0), None, None;
    command_disable_group = "command_disable_group", None, None, None;
    command_enable_group = "command_enable_group", None, None, None;
    picture_change = "picture_change", None, None, None;
    picture_set_pos = "picture_set_pos", None, None, None;
    player_dice = "player_dice", None, None, None;
    dice_set_spec = "dice_set_spec", None, None, None;
    player_card = "player_card", None, None, None;
    card_set_spec = "card_set_spec", None, None, None;
    // 6:71 FUN_14053f290 (FUN_1401de500 inlined): the request with handle
    // `args[0]` fades out over `args[1]` units (FUN_1401de320); 0 stops it.
    fadeout_se = "obj_fadeout_se", None, None, None;
    // 1:277 FUN_14042e1e0 -> FUN_1403aa8d0: the object (Sora, by Tinker
    // Bell) stands up again with its sheet's HP; the host revives it.
    reraise = "obj_reraise", Some(0), None, None;
    // 4:15 FUN_1403fb4d0: the running mission's 2D widgets are taken down
    // (FUN_1403fc0f0) when up, else +4 bit 1 asks for it; the host's.
    set_xyzrot = "obj_set_xyzrot", Some(0), None, Some(1);
    laser_start = "special_last_xemnus_laser_start", Some(0), None, None;
    laser_attack = "special_last_xemnus_laser_attack", None, None, None;
    laser_end = "special_last_xemnus_laser_end", None, None, None;
    laser_optimize = "special_last_xemnus_laser_optimize", None, None, None;
    laser_optimize_end = "special_last_xemnus_laser_optimize_end", None, None, None;
    // 10:6 FUN_140536540 -> FUN_1403db140(object, mode): the command menu
    // takes sheet mode `args[1]` (FUN_1403b2a90; FUN_1404060e0 builds the
    // mode's rows with the object as their target) and wears the `comd`
    // image and sequence of the object's archive (+0x928, types 0x18 /
    // 0x19); +0x124 bit 11 marks it. 10:7 FUN_1403db100 takes it off while
    // that bit is set. Only B_EX170_LAST calls it, on itself, with mode 12.
    // The host builds the deck.
    friend_set_special_command = "obj_set_special_command", Some(0), None, None;
    friend_reset_special_command = "obj_reset_special_command", Some(0), None, None;
    friend_disable_follow = "friend_disable_follow_player", Some(0), None, None;
    friend_link_magic = "friend_link_magic", Some(0), Some(1), None;
    player_capture_form = "player_capture_form", None, None, None;
    player_capture_form_end = "player_capture_form_end", None, None, None;
    act_child_push = "obj_act_child_push", Some(0), Some(1), None;
    effect_unbind = "obj_effect_unbind", Some(0), None, None;
}

/// A request that returns an AI object the host made: forward it and hand the
/// script a null object (the executable returns 0 when the other subsystem
/// has nothing).
/// 1:268: the object enters `YS::ACTION_LIGHTCYCLE` (action 0x17,
/// FUN_1403b4da0): its enter FUN_140421c40 sets the forward speed (obj+0x28)
/// to the run speed. The host still hears of it.
fn action_lightcycle(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    forward(ctx, m, args, "obj_action_lightcycle", Some(0), None, None)?;
    let run = ctx.env.lightcycle_speed();
    let id = ctx.sys_of_ai(m, args[0].value)?;
    ctx.object(id)?.sys.cycle = Some(run);
    Ok(())
}

macro_rules! forward_object_traps {
    ($($name:ident = $label:literal, $object:expr;)*) => {$(
        fn $name(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
            forward(ctx, m, args, $label, $object, None, None)?;
            args[0] = Slot::address(0);
            Ok(())
        }
    )*};
}

forward_object_traps! {
    party_get_weapon = "party_get_weapon", Some(0);
    score_get = "score_get", None;
}

/// 1:285 FUN_14042beb0 -> FUN_1403db2a0: a scene (the second argument) of
/// the object's 2LD starts as a layout task, whose handle comes back
/// (FUN_1404ad240). The task is the host's: it gets the object, the scene
/// and the handle (word 2), which `picture_change` (1:290) and
/// `picture_set_pos` (1:315) name as their first argument.
fn show_picture(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let object = object_of(ctx, m, args[0].value);
    let handle = PICTURE_HANDLES + (ctx.world.pictures_shown % 0x10_0000) * 16;
    ctx.world.pictures_shown += 1;
    let mut words = [0u32; 8];
    words[0] = args[0].value;
    words[1] = args[1].value;
    words[2] = handle;
    ctx.world.events.push(Event::Service {
        name: "obj_show_picture",
        object,
        other: None,
        words,
        vector: None,
    });
    args[0] = Slot::address(handle);
    Ok(())
}

/// The final Xemnas' character id (objentry +0x4c, `B_EX170_LAST`).
const LAST_XEMNAS: u16 = 0xfa7;

/// 6:59 FUN_14053ed70 -> FUN_14053ab50: the first object on the object list
/// (FUN_1403bf4f0) whose character is 0xfa7; with argument 0 the one whose
/// unit argument 1 is 1, otherwise one whose unit argument 1 is not. The
/// script gets its engine handle (FUN_1404ad240; 0 when there is none) and
/// wraps it in an AI object of its own.
fn xemnas_get_obj(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let which = args[0].as_int();
    let found = ctx
        .search(|o| o.sys.entry_part == LAST_XEMNAS && (o.sys.spawn_args[1] == 1) == (which == 0));
    args[0] = Slot::address(found.map_or(0, crate::world::object_handle));
    Ok(())
}

/// 10:35 FUN_140536d20 -> FUN_1401cc770: the address of the friend's action
/// record whose id is `args[1]` (0 when it has none). The host's record is
/// copied into eight static cells taken together, so it is contiguous.
fn friend_get_action_param(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let object = ctx.sys_of_ai(m, args[0].value)?;
    let id = args[1].as_int();
    let Some(words) = ctx.env.action_param(object, id) else {
        args[0] = Slot::address(0);
        return Ok(());
    };
    let slot = (id as u16 & 0x0fff) * 8;
    let base = ctx.world.static_cell(10, 35, slot);
    for k in 1..8 {
        ctx.world.static_cell(10, 35, slot + k);
    }
    for (k, w) in words.iter().enumerate() {
        ctx.world.static_write(base + 4 * k as u32, *w);
    }
    args[0] = Slot::address(base);
    Ok(())
}

/// 6:70 FUN_14053f210 -> FUN_1403dadf0: sound `args[1]` at the object, as
/// `obj_play_se` plays it (no 0x60708 test here), and the script gets the
/// request's handle (FUN_1401de150 answers its +0x14; 0 for an id of 0 or
/// less, which starts nothing). Whether it loops is the sound's own. The
/// host plays it and keeps the handle for 6:71.
fn play_se_loop(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let handle = if args[1].as_int() > 0 {
        let handle = ctx.world.next_effect_handle();
        super::query::sound_at_object(ctx, m, args, Some(handle))?;
        handle as i32
    } else {
        0
    };
    args[0] = Slot::int(handle);
    Ok(())
}

// --- Lights ---------------------------------------------------------------

/// 6:14 FUN_14053e600 -> FUN_1403c3270(n): party list entry `n`
/// (DAT_142a239b0). The first (`n` 0) is the host's first party member, its
/// stand-in ([`crate::world::World::partner_stand_in`]), the others theirs
/// ([`crate::world::World::member_stand_in`]); 0 past the list's end.
fn friend_get(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let n = args[0].as_int();
    let member = u32::try_from(n)
        .ok()
        .and_then(|n| Some((n, ctx.env.party_member(n)?)));
    let handle = match member {
        Some((n, (at, yaw, character))) => {
            crate::world::object_handle(ctx.world.member_stand_in(n, at, yaw, character))
        }
        None => 0,
    };
    args[0] = Slot::address(handle);
    Ok(())
}

/// The warp-point calls, for the host's party: 10:56 FUN_1405371f0 ->
/// FUN_1401b4f00 (the place and a radius), 10:57 FUN_140537260 ->
/// FUN_1401b1b10 (the place), each lane that is not a number read as 0;
/// 6:13 FUN_14053e5e0 -> FUN_1401b48d0 on a member. Words: 0 the radius,
/// 1..3 the place, 4 the party list entry + 1 the object stands in for (0
/// none).
fn warp_call(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &Args,
    name: &'static str,
) -> Result<(), Fault> {
    let mut words = [0u32; 8];
    let (object, vector) = if name == "friend_force_warp" {
        let object = object_of(ctx, m, args[0].value);
        words[4] = member_entry(ctx, object).map_or(0, |n| n + 1);
        (object, None)
    } else {
        let mut v = read_native(ctx, m, args[0].value)?;
        for x in &mut v {
            if x.is_nan() {
                *x = 0.;
            }
        }
        if name == "friend_invalidate_warp_point" {
            words[0] = args[1].as_float().to_bits();
        }
        for k in 0..3 {
            words[1 + k] = v[k].to_bits();
        }
        (None, Some(v))
    };
    ctx.world.events.push(Event::Service {
        name,
        object,
        other: None,
        words,
        vector,
    });
    Ok(())
}

/// The party list entry `object` stands in for (`friend_get`'s stand-ins).
fn member_entry(ctx: &Ctx<'_>, object: Option<ObjId>) -> Option<u32> {
    let world = &ctx.world;
    let id = object?;
    if world.partner_proxy == Some(id) {
        return Some(0);
    }
    world
        .member_proxies
        .iter()
        .find(|&&(_, o)| o == id)
        .map(|&(n, _)| n)
}

fn friend_invalidate_warp(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    warp_call(ctx, m, args, "friend_invalidate_warp_point")
}

fn friend_add_warp(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    warp_call(ctx, m, args, "friend_add_warp_point")
}

fn friend_force_warp(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    warp_call(ctx, m, args, "friend_force_warp")
}

/// 10:14 FUN_140536750 -> FUN_1401b8070(member, mode, place): the member's
/// target override (+0xbf8): mode 1 a place (and its +0x10 word), mode 3
/// cleared (FUN_1403bda50). The member is the host's: handed on with the
/// mode (word 0) and, for mode 1, the place.
fn friend_set_target(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let object = object_of(ctx, m, args[0].value);
    let mode = args[1].as_int();
    let vector = if mode == 1 {
        Some(read_native(ctx, m, args[2].value)?)
    } else {
        None
    };
    let mut words = [0u32; 8];
    words[0] = mode as u32;
    // Word 4: the party list entry + 1 the object stands in for (0 none).
    words[4] = member_entry(ctx, object).map_or(0, |n| n + 1);
    // The place's lanes also in words 1..3 (the room's presentation list
    // keeps words only).
    if let Some(v) = vector {
        for k in 0..3 {
            words[1 + k] = v[k].to_bits();
        }
    }
    ctx.world.events.push(Event::Service {
        name: "friend_set_target",
        object,
        other: None,
        words,
        vector,
    });
    Ok(())
}

/// 1:32 FUN_14042e5c0: a YS::WINDOW_BALLOON (FUN_1403bb270: message
/// `args[0]`, its second word `args[1]`) inside a YS::WINDOW_OBJ2D at sprite
/// priority 25000 (FUN_1403bb5c0); the window's handle comes back. The
/// window is the host's: it gets the message, the second word and the
/// handle (words 0..2). 1:33 (`message_close`) hands the handle back.
fn message_open(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let handle = MESSAGE_HANDLES + (ctx.world.messages_opened % 0x10_0000) * 16;
    ctx.world.messages_opened += 1;
    let mut words = [0u32; 8];
    words[0] = args[0].value;
    words[1] = args[1].value;
    words[2] = handle;
    ctx.world.events.push(Event::Service {
        name: "message_open",
        object: None,
        other: None,
        words,
        vector: None,
    });
    args[0] = Slot::address(handle);
    Ok(())
}

fn light<'a>(ctx: &'a mut Ctx<'_>, handle: u32) -> Result<&'a mut Light, Fault> {
    let slot = ctx.world.light_slot(handle).ok_or(Fault::Memory(handle))?;
    ctx.world.lights[slot].as_mut().ok_or(Fault::Memory(handle))
}

/// 1:181 FUN_140430950 -> FUN_1403f6f80: a light of the given kind, fully
/// faded in, grey (0x80808080), no flags. A kind 1 light takes the map's
/// fog.
fn light_create(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let kind = args[0].as_int();
    let fog = if kind == 1 {
        ctx.env.default_fog()
    } else {
        [0.; 4]
    };
    let slot = ctx.world.lights.iter().position(Option::is_none);
    let slot = slot.unwrap_or_else(|| {
        ctx.world.lights.push(None);
        ctx.world.lights.len() - 1
    });
    ctx.world.lights[slot] = Some(Light {
        kind,
        fade: crate::sysobj::Fade {
            value: 1.0,
            rate: 0.0,
        },
        flags: vec![0],
        color: [0x80; 4],
        fog,
    });
    args[0] = Slot::address(LIGHT_HANDLES + slot as u32 * 16);
    Ok(())
}

/// 1:182 FUN_140430980: set flag bit `n`.
fn light_set_flag(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let bit = args[1].value;
    let light = light(ctx, args[0].value)?;
    let word = (bit >> 5) as usize;
    if light.flags.len() <= word {
        light.flags.resize(word + 1, 0);
    }
    light.flags[word] |= 1 << (bit & 31);
    Ok(())
}

/// 1:183 FUN_1404309c0 -> FUN_1403f76e0: the colour (r, g, b, alpha 0x80) and
/// a fade in from nothing over `ticks`.
fn light_set_color(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let color = [1, 2, 3].map(|k| args[k].value as u8);
    let ticks = args[4].as_float();
    let light = light(ctx, args[0].value)?;
    light.color = [color[0], color[1], color[2], 0x80];
    light.fade.start(0.0, 1.0, ticks);
    Ok(())
}

/// 1:184 FUN_140430a20 -> FUN_1403f76a0: fade out from the current level.
fn light_fadeout(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let ticks = args[1].as_float();
    let light = light(ctx, args[0].value)?;
    let from = light.fade.value;
    light.fade.start(from, 0.0, ticks);
    Ok(())
}

/// 1:251 FUN_140430b10 -> FUN_1403f7680: fade in from nothing.
fn light_fadein(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let ticks = args[1].as_float();
    light(ctx, args[0].value)?.fade.start(0.0, 1.0, ticks);
    Ok(())
}

macro_rules! fog_traps {
    ($($name:ident = $slot:literal;)*) => {$(
        fn $name(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
            let v = args[1].as_float();
            light(ctx, args[0].value)?.fog[$slot] = v;
            Ok(())
        }
    )*};
}

fog_traps! {
    light_fog_near = 0;
    light_fog_far = 1;
    light_fog_min = 2;
    light_fog_max = 3;
}

// --- Vacuums -------------------------------------------------------------------

fn vacuum<'a>(ctx: &'a mut Ctx<'_>, handle: u32) -> Result<&'a mut Vacuum, Fault> {
    let slot = ctx.world.vacuum_slot(handle).ok_or(Fault::Memory(handle))?;
    ctx.world.vacuums[slot]
        .as_mut()
        .ok_or(Fault::Memory(handle))
}

/// 2:77 FUN_140433200 -> FUN_1403f8f20: a vacuum at the point, with the
/// argument in its three strength values, range 0, +0x28 = 100, +0x2c = 0.01.
fn vacuum_create(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let at = read_native(ctx, m, args[0].value)?;
    let strength = args[1].as_float();
    let slot = ctx.world.vacuums.iter().position(Option::is_none);
    let slot = slot.unwrap_or_else(|| {
        ctx.world.vacuums.push(None);
        ctx.world.vacuums.len() - 1
    });
    ctx.world.vacuums[slot] = Some(Vacuum {
        position: at,
        flags: 0,
        effective_range: 0.,
        at_18: [strength; 3],
        at_24: 0.,
        at_28: 100.,
        at_2c: 0.01,
    });
    args[0] = Slot::address(VACUUM_HANDLES + slot as u32 * 16);
    Ok(())
}

/// 2:78 FUN_1404332c0: unlink and free the vacuum.
fn vacuum_destroy(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    if let Some(slot) = ctx.world.vacuum_slot(args[0].value) {
        ctx.world.vacuums[slot] = None;
    }
    Ok(())
}

/// 2:79 FUN_1404332f0: flag bit `n` (+0x10).
fn vacuum_set_flag(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let bit = args[1].value & 31;
    vacuum(ctx, args[0].value)?.flags |= 1 << bit;
    Ok(())
}

/// 2:80 FUN_140433320: the point it pulls toward (+0).
fn vacuum_set_position(
    ctx: &mut Ctx<'_>,
    m: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    let at = read_native(ctx, m, args[1].value)?;
    vacuum(ctx, args[0].value)?.position = at;
    Ok(())
}

/// 2:81 FUN_1404333a0: the three values at +0x18.
fn vacuum_set_18(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let v = [1, 2, 3].map(|k| args[k].as_float());
    vacuum(ctx, args[0].value)?.at_18 = v;
    Ok(())
}

macro_rules! vacuum_float_traps {
    ($($name:ident = $field:ident;)*) => {$(
        fn $name(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
            let v = args[1].as_float();
            vacuum(ctx, args[0].value)?.$field = v;
            Ok(())
        }
    )*};
}

vacuum_float_traps! {
    vacuum_set_24 = at_24;
    vacuum_set_28 = at_28;
    vacuum_set_2c = at_2c;
    vacuum_set_effective_range = effective_range;
}

// --- The object list and the map ----------------------------------------------------

/// 1:331 FUN_14042e040 -> FUN_1403bf4f0: the object after the one handed in
/// (the first for 0), or 0.
fn obj_each_all(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let after = crate::world::object_from_handle(args[0].value);
    let next = ctx.next_object(after, |_| true);
    args[0] = Slot::address(next.map_or(0, crate::world::object_handle));
    Ok(())
}

/// 2:4 FUN_140431ce0 -> FUN_1403db9d0: the next object of the enemy class
/// (+0x6c8 bit 4) after the one handed in, or 0.
fn enemy_each(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let after = crate::world::object_from_handle(args[0].value);
    let next = ctx.next_object(after, |o| o.sys.class_flags & class_flag::ENEMY != 0);
    args[0] = Slot::address(next.map_or(0, crate::world::object_handle));
    Ok(())
}

/// 1:135 FUN_14042e6b0 -> FUN_1403f3c60: does the map (of the collision
/// class the script passes) cross the segment from `a` to `b`; the first
/// crossing goes into the vector `out` when it does.
fn bg_cross_pos(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let a = read_native(ctx, m, args[0].value)?;
    let b = read_native(ctx, m, args[1].value)?;
    let out = args[2].value;
    // The fourth argument is FUN_14040c2b0's mask.
    let class = args[3].value;
    let hit = ctx
        .env
        .line_hit_class([a[0], a[1], a[2]], [b[0], b[1], b[2]], class);
    if let Some(at) = hit {
        for (k, lane) in native([at[0], at[1], at[2], 1.0])[..3].iter().enumerate() {
            ctx.write_f32(m, out + 4 * k as u32, *lane);
        }
    }
    args[0] = Slot::int(hit.is_some() as i32);
    Ok(())
}

// --- Global state -----------------------------------------------------------

fn set_status(ctx: &mut Ctx<'_>, bit: u32, on: bool) {
    if on {
        ctx.world.status |= bit;
    } else {
        ctx.world.status &= !bit;
    }
}

/// 1:26 FUN_14042e390: the current place's battle program (DAT_14071700e).
fn area_battle_set(_: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    args[0] = Slot::int(crate::world::place_battle());
    Ok(())
}

/// 1:310 FUN_14042c020: the object's entry weight (objentry +0x50, a float).
fn obj_get_weight(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let weight = ctx.object(id)?.sys.entry_weight;
    args[0] = Slot::float(weight);
    Ok(())
}

/// 1:117 FUN_1403ab690: the command cage. FUN_1403ad610(6) and the battle
/// state DAT_142a11404 = 2, which FUN_1403ab4a0 then keeps. [U] What
/// FUN_1403ad610's request 6 does is not traced.
fn command_cage_on(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.command_cage = true;
    Ok(())
}

/// 1:118 FUN_1403ab4a0 (after FUN_1403ad5e0(6)): the battle state is
/// worked out again from the enemies near Sora, as every frame.
fn command_cage_off(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    ctx.world.command_cage = false;
    Ok(())
}

/// 1:317 FUN_140430920: DAT_142a11400 bit 17.
fn no_gameover(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    set_status(ctx, status::NO_GAMEOVER, true);
    Ok(())
}

/// 1:187 and 1:188 FUN_140430840 / FUN_140430850: DAT_142a11400 bit 3.
fn prize_drain_start(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    set_status(ctx, status::PRIZE_DRAIN, true);
    Ok(())
}

fn prize_drain_end(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    set_status(ctx, status::PRIZE_DRAIN, false);
    Ok(())
}

/// 1:204 and 1:205 FUN_140430860 / FUN_140430870: DAT_142a11400 bit 7.
fn force_leave_start(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    set_status(ctx, status::FORCE_LEAVE, true);
    Ok(())
}

fn force_leave_end(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    set_status(ctx, status::FORCE_LEAVE, false);
    Ok(())
}

/// 1:286 and 1:287 (0x1404308e0 / 0x1404308f0): DAT_142a11400 bit 12.
fn hide_shadow(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    set_status(ctx, status::HIDE_SHADOW, true);
    Ok(())
}

fn show_shadow(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, _: &mut Args) -> Result<(), Fault> {
    set_status(ctx, status::HIDE_SHADOW, false);
    Ok(())
}

/// 6:19 and 6:20 FUN_14053e660 / FUN_14053e670: DAT_142a11400 bit 11.
fn peterpan_prize_drain_start(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    _: &mut Args,
) -> Result<(), Fault> {
    set_status(ctx, status::PETERPAN_PRIZE_DRAIN, true);
    Ok(())
}

fn peterpan_prize_drain_end(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    _: &mut Args,
) -> Result<(), Fault> {
    set_status(ctx, status::PETERPAN_PRIZE_DRAIN, false);
    Ok(())
}

/// 1:244 FUN_1404308a0: the battle flag (FUN_1403abb20).
fn is_battle(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    args[0] = Slot::int(ctx.env.battle() as i32);
    Ok(())
}

/// 1:274 FUN_140430650: the event's time left (FUN_1403ac190) [U: with no
/// event running the executable leaves the float register as it was; here 0].
fn event_rest_time(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    args[0] = Slot::float(ctx.env.event_rest_time());
    Ok(())
}

/// 2:75 FUN_1404331e0: Peter Pan is out with Tinker Bell (FUN_1403de320).
fn summon_is_tink_exist(
    ctx: &mut Ctx<'_>,
    _: &mut Memory<'_>,
    args: &mut Args,
) -> Result<(), Fault> {
    args[0] = Slot::int(ctx.env.summon_with_tink() as i32);
    Ok(())
}

/// 1:202 and 1:203 FUN_140430ff0 / FUN_140431000: bit 0 of the unit's status
/// word in the area's enemy unit table (DAT_142ae8134..).
fn unit_disable(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    ctx.world.unit_requests.push((args[0].value, false));
    Ok(())
}

fn unit_enable(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    ctx.world.unit_requests.push((args[0].value, true));
    Ok(())
}

// --- Host state -----------------------------------------------------------------

/// 1:320 FUN_140431010 -> FUN_1403fdfc0: how many enemies the area's units
/// still have (the sum of the table's per-unit counts).
fn unit_enemy_count(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let n = ctx.env.service_value("unit_enemy_count", 0);
    args[0] = Slot::int(n);
    Ok(())
}

/// 0:14 FUN_14041db40 -> FUN_14039afc0: set a game progress flag (with its
/// script, which the host runs when it takes the request).
fn progress_set_flag(_: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    crate::world::progress_request(args[0].value);
    Ok(())
}

/// 0:65 FUN_14041e830: system sound `id` (FUN_1401df790(2, id, 0, 0x3fff,
/// 0x40), the call FUN_1401dd170 makes for se000 sounds such as the timer's
/// numerals), handed to the host with the widgets' sounds. The Twilight
/// Town jobs play their new-record sound (10) this way.
fn sound_play_system(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = args[0].as_int();
    if let Ok(mut t) = ctx.world.teamwork.lock() {
        t.sounds.push(id);
    }
    Ok(())
}

/// 1:261 FUN_1404311c0: the save's munny (+0x2440), as the host handed it
/// over this frame.
fn sheet_munny(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let munny = ctx.world.teamwork.lock().map_or(0, |t| t.munny);
    args[0] = Slot::int(munny as i32);
    Ok(())
}

/// 1:280 FUN_1404311e0 -> FUN_140302470: adds `n` to the save's munny,
/// held at 999999 when the unsigned sum reaches a million, and answers the
/// new total. The Twilight Town jobs pay their wage this way.
fn sheet_add_munny(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let n = args[0].as_int();
    let total = ctx.world.teamwork.lock().map_or(0, |mut t| {
        let sum = t.munny.wrapping_add(n as u32);
        t.munny = if sum < 1_000_000 { sum } else { MUNNY_CAP };
        t.munny_set = Some(t.munny);
        t.munny
    });
    args[0] = Slot::int(total as i32);
    Ok(())
}

/// 0:80 FUN_14041daa0: bit `n` of the held pad buttons.
fn pad_is_button(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let bit = args[0].value & 63;
    args[0] = Slot::int((ctx.env.pad_held() >> bit & 1) as i32);
    Ok(())
}

/// 0:81 FUN_14041dae0: bit `n` of the buttons pressed this frame.
fn pad_is_trigger(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let bit = args[0].value & 63;
    args[0] = Slot::int((ctx.env.pad_pressed() >> bit & 1) as i32);
    Ok(())
}

/// A trap that returns a number the host knows (`argument` is the index of
/// the argument handed over with the query, if any).
/// 7:33 FUN_14053fa90 -> FUN_140542030: one of eight enemies (DAT_140788b18:
/// objentry 122, 73, 123, 125, 18, 7, 306, 305), at random. [I] All eight
/// count as available: the executable leaves out those FUN_1403e0160 reports
/// in resident heap 0 or FUN_1403a1f00 finds over the area's capacity, and
/// falls back on the caller's own entry. The entry is remembered so the host
/// can make the object a fighter of its own (`World::summoned`).
fn enemy_summon_entry(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    const TABLE: [u32; 8] = [122, 73, 123, 125, 18, 7, 306, 305];
    let draw = ctx.world.rng.step();
    let divisor = (TABLE.len() as u64 - 1 + 0x1_0000_0000) / TABLE.len() as u64;
    let entry = TABLE[(u64::from(draw) / divisor) as usize];
    ctx.world.summoned.push(entry);
    args[0] = Slot::int(entry as i32);
    Ok(())
}

macro_rules! host_value_traps {
    ($($name:ident = $label:literal, $argument:expr;)*) => {$(
        fn $name(ctx: &mut Ctx<'_>, _: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
            let argument: Option<usize> = $argument;
            let argument = argument.map_or(0, |k| args[k].as_int());
            let v = ctx.env.service_value($label, argument);
            args[0] = Slot::int(v);
            Ok(())
        }
    )*};
}

host_value_traps! {
    area_cost_rest = "area_cost_rest", None;
    score_type = "score_type", Some(0);
    score_score = "score_score", Some(0);
    player_can_capture_form = "player_can_capture_form", None;

}

/// A vector the camera or the effect system computes (the projection of a
/// point, the inverse of a camera transform). The host answers; with no
/// answer the script gets the zero vector (w 1).
fn host_vector(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let input = read_native(ctx, m, args[0].value).unwrap_or([0.; 4]);
    let v = ctx.env.camera_vector(input).unwrap_or([0., 0., 0., 1.]);
    let cell = ctx.world.static_cell(1, 316, 0);
    for (k, lane) in native(v).iter().enumerate() {
        ctx.write_f32(m, cell + 4 * k as u32, *lane);
    }
    args[0] = Slot::address(cell);
    Ok(())
}

/// 0:54 FUN_14041e380: the direction an effect faces (its matrix applied to
/// the default forward vector).
fn effect_dir(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    // The effect's matrix on (0, 0, 1, 0). A handle trigger 0x10 just gave
    // the script has no running effect yet: the element's own start, as
    // `effect_pos` (0:53) reads it.
    let handle = args[0].value;
    let v = ctx
        .env
        .effect_direction(handle)
        .or_else(|| {
            let (object, id) = ctx.world.events.iter().rev().find_map(|e| match *e {
                crate::world::Event::MotionEffect {
                    object,
                    id,
                    handle: h,
                } if h == handle => Some((object, id)),
                _ => None,
            })?;
            ctx.env.motion_effect_direction(object, id)
        })
        .map_or([0.; 4], |d| [d[0], d[1], d[2], 0.]);
    let cell = ctx.world.static_cell(0, 54, 0);
    for (k, lane) in native(v).iter().enumerate() {
        ctx.write_f32(m, cell + 4 * k as u32, *lane);
    }
    args[0] = Slot::address(cell);
    Ok(())
}

/// 1:185 FUN_14042cb40 -> FUN_1403cd670.
fn set_parts_color(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let (mask, color, ticks) = (args[1].value, args[2].value, args[3].as_float());
    ctx.object(id)?.sys.set_parts_color(mask, color, ticks);
    Ok(())
}

/// 1:194 FUN_14042cbd0 -> FUN_1401a8990: the part's mesh groups are drawn
/// as stealth.
fn set_stealth(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    ctx.object(id)?.sys.set_stealth(args[1].value, true);
    Ok(())
}

/// 1:195 FUN_14042cc00 -> FUN_1401a85e0.
fn reset_stealth(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    ctx.object(id)?.sys.set_stealth(args[1].value, false);
    Ok(())
}

/// 1:186 FUN_14042cb90 -> FUN_1403cd4c0.
fn reset_parts_color(ctx: &mut Ctx<'_>, m: &mut Memory<'_>, args: &mut Args) -> Result<(), Fault> {
    let id = ctx.sys_of_ai(m, args[0].value)?;
    let (mask, ticks) = (args[1].value, args[2].as_float());
    ctx.object(id)?.sys.reset_parts_color(mask, ticks);
    Ok(())
}
