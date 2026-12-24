//! The raw host API v1: every function the game offers in module `kh2`.
//! Use the safe wrappers in the other modules; these are here for
//! completeness and for other languages' bindings (the names, argument
//! types and order are the ABI). Pointers are offsets in this module's
//! memory; see docs/modding/api-reference.md.

#[link(wasm_import_module = "kh2")]
unsafe extern "C" {
    // core
    pub safe fn api_version() -> i32;
    pub fn log(level: i32, ptr: *const u8, len: i32);
    pub safe fn tick_count() -> i64;
    /// 1.3
    pub safe fn screen() -> i32;
    /// 1.3
    pub fn item_name(id: i32, out: *mut u8, cap: i32) -> i32;
    /// 1.3
    pub fn item_find(name: *const u8, len: i32) -> i32;
    /// 1.3
    pub safe fn item_kind(id: i32) -> i32;
    pub safe fn field_state() -> i32;
    pub fn event_next(out: *mut u8) -> i32;
    pub safe fn random_seed() -> i64;
    pub safe fn tick_budget(ms: i32) -> i32;

    // input
    pub safe fn key_down(key: i32) -> i32;
    pub safe fn key_pressed(key: i32) -> i32;
    pub safe fn key_released(key: i32) -> i32;
    pub safe fn pad_connected() -> i32;
    pub safe fn pad_down(button: i32) -> i32;
    pub safe fn pad_pressed(button: i32) -> i32;
    pub safe fn pad_released(button: i32) -> i32;
    pub safe fn pad_axis(axis: i32) -> f32;
    pub fn bind(name: *const u8, len: i32, key: i32, button: i32) -> i32;
    pub safe fn binding_down(handle: i32) -> i32;
    pub safe fn binding_pressed(handle: i32) -> i32;
    pub fn mouse_delta(out: *mut f32) -> i32;
    pub safe fn mouse_capture(on: i32);
    /// 1.3
    pub fn mouse_position(out: *mut f32) -> i32;
    /// 1.3
    pub safe fn mouse_wheel() -> f32;
    /// 1.5
    pub safe fn title_release();

    // player
    pub safe fn player_present() -> i32;
    pub fn player_position(out: *mut f32) -> i32;
    pub safe fn player_yaw() -> f32;
    pub fn player_velocity(out: *mut f32) -> i32;
    pub safe fn player_grounded() -> i32;
    pub safe fn player_hp() -> i32;
    pub safe fn player_max_hp() -> i32;
    pub safe fn player_mp() -> i32;
    pub safe fn player_max_mp() -> i32;
    pub safe fn player_level() -> i32;
    pub safe fn player_action() -> i32;
    pub safe fn player_action_detail() -> i32;
    pub fn player_action_name(out: *mut u8, cap: i32) -> i32;
    pub fn player_root(out: *mut f32) -> i32;
    pub safe fn player_bone_count() -> i32;
    pub fn player_bones(out: *mut f32, first: i32, count: i32) -> i32;
    pub fn player_rest_bones(out: *mut f32, first: i32, count: i32) -> i32;
    pub fn player_bone_parents(out: *mut i32, first: i32, count: i32) -> i32;
    pub fn player_weapon_model(out: *mut u8, cap: i32) -> i32;

    // control
    pub safe fn control_lock(on: i32);
    pub safe fn control_block(mask: i32);
    pub safe fn player_hide_weapon(on: i32);
    pub safe fn player_set_position(x: f32, y: f32, z: f32) -> i32;
    pub safe fn player_set_yaw(yaw: f32) -> i32;
    pub fn player_set_pose(matrices: *const f32, count: i32) -> i32;
    /// 1.10
    pub fn deck_party(label: *const u8, label_len: i32, rows: *const u8, rows_len: i32) -> i32;
    pub safe fn player_set_hp(hp: i32);
    pub safe fn player_set_mp(mp: i32);

    // camera
    pub fn camera_get(out: *mut f32) -> i32;
    pub safe fn camera_fov() -> f32;
    pub safe fn camera_set_look(
        ex: f32,
        ey: f32,
        ez: f32,
        tx: f32,
        ty: f32,
        tz: f32,
        fov: f32,
    ) -> i32;
    pub fn camera_set_matrix(matrix: *const f32, fov: f32) -> i32;
    pub safe fn camera_release();

    // hud
    pub fn hud_canvas(out: *mut f32);
    pub fn texture_create(width: i32, height: i32, rgba: *const u8, len: i32) -> i32;
    pub fn texture_update(id: i32, rgba: *const u8, len: i32) -> i32;
    pub safe fn texture_delete(id: i32) -> i32;
    pub fn hud_triangles(texture: i32, vertices: *const u8, count: i32, blend: i32) -> i32;
    pub fn hud_text(
        x: f32,
        y: f32,
        size: f32,
        rgba: i32,
        align: f32,
        face: i32,
        text: *const u8,
        len: i32,
    ) -> i32;
    pub safe fn hud_hide_game(on: i32);
    pub safe fn hud_hide(mask: i32);

    // sound
    pub fn sound_create(
        channels: i32,
        rate: i32,
        samples: *const i16,
        frames: i32,
        loop_start: i32,
        loop_end: i32,
    ) -> i32;
    /// 1.3
    pub fn sound_load(
        file: *const u8,
        len: i32,
        loop_start: i32,
        loop_end: i32,
        info: *mut i32,
    ) -> i32;
    pub safe fn sound_play(id: i32, gain: f32, pitch: f32, pan: f32) -> i32;
    pub safe fn sound_stop(voice: i32);
    /// 1.3
    pub fn sound_game(name: *const u8, name_len: i32, gain: f32, pitch: f32, pan: f32) -> i32;
    /// 1.3
    pub fn sound_game_name(index: i32, out: *mut u8, cap: i32) -> i32;
    pub safe fn sound_game_id(id: i32, gain: f32, pitch: f32, pan: f32) -> i32;
    pub safe fn sound_voice(kind: i32, line: i32, gain: f32, pitch: f32, pan: f32) -> i32;
    pub fn stream_push(samples: *const f32, frames: i32) -> i32;
    pub safe fn stream_queued() -> i32;

    // world
    pub safe fn area_id() -> i32;
    pub fn area_name(out: *mut u8, cap: i32) -> i32;
    /// 1.8
    pub fn world_find(name: *const u8, len: i32) -> i32;
    pub safe fn collision_count() -> i32;
    pub fn collision_triangles(out: *mut f32, first: i32, count: i32) -> i32;
    pub fn raycast(fx: f32, fy: f32, fz: f32, tx: f32, ty: f32, tz: f32, out: *mut f32) -> i32;

    // enemies
    pub safe fn enemy_count() -> i32;
    pub fn enemy_get(index: i32, out: *mut u8) -> i32;
    pub fn enemy_name(index: i32, out: *mut u8, cap: i32) -> i32;

    // needs
    pub fn need_size(id: *const u8, len: i32) -> i64;
    pub fn need_read(id: *const u8, len: i32, offset: i64, out: *mut u8, out_len: i32) -> i32;

    // cache
    pub fn cache_size(name: *const u8, len: i32) -> i64;
    pub fn cache_read(name: *const u8, len: i32, offset: i64, out: *mut u8, out_len: i32) -> i32;
    pub fn cache_write(
        name: *const u8,
        len: i32,
        data: *const u8,
        data_len: i32,
        append: i32,
    ) -> i32;
    pub fn cache_delete(name: *const u8, len: i32) -> i32;
    pub safe fn cache_used() -> i64;
    pub safe fn cache_limit() -> i64;

    // attack
    pub safe fn attack_sphere(
        key: i32,
        atkp: i32,
        x: f32,
        y: f32,
        z: f32,
        radius: f32,
        height: f32,
    ) -> i32;

    // models
    pub fn model_show(name: *const u8, len: i32, matrix: *const f32) -> i32;
    /// 1.3
    pub fn model_play(
        name: *const u8,
        name_len: i32,
        matrix: *const f32,
        motion: i32,
        time: f32,
        flags: i32,
    ) -> i32;
    /// 1.3
    pub fn model_motion_length(name: *const u8, name_len: i32, motion: i32) -> i32;
    pub fn model_motion_ticks(
        name: *const u8,
        name_len: i32,
        motion: *const u8,
        motion_len: i32,
    ) -> i32;
    pub fn model_motion_bones(
        name: *const u8,
        name_len: i32,
        motion: *const u8,
        motion_len: i32,
        time: f32,
        flags: i32,
        out: *mut f32,
        cap: i32,
    ) -> i32;
    pub fn model_bounds(name: *const u8, len: i32, out: *mut f32) -> i32;
    pub fn mesh_create(
        vertices: *const u8,
        vertex_count: i32,
        indices: *const u32,
        index_count: i32,
        width: i32,
        height: i32,
        rgba: *const u8,
    ) -> i32;
    pub safe fn mesh_delete(id: i32) -> i32;
    pub fn mesh_update(id: i32, vertices: *const u8, vertex_count: i32) -> i32;
    pub fn mesh_show(id: i32, matrix: *const f32, flags: i32) -> i32;

    // settings
    /// 1.3
    pub safe fn enemy_kind_count() -> i32;
    /// 1.3
    pub fn enemy_kind_name(index: i32, out: *mut u8, cap: i32) -> i32;
    /// 1.3
    pub fn enemy_spawn(name: *const u8, len: i32, x: f32, y: f32, z: f32, yaw: f32) -> i32;
    pub fn enemy_spawn_dummy(name: *const u8, len: i32, x: f32, y: f32, z: f32, yaw: f32) -> i32;
    /// 1.3
    pub safe fn munny() -> i32;
    /// 1.3
    pub safe fn munny_set(n: i32) -> i32;
    /// 1.3
    pub safe fn item_count(id: i32) -> i32;
    /// 1.3
    pub safe fn item_set(id: i32, count: i32) -> i32;
    /// 1.3
    pub fn ability_slots(out: *mut u16, cap: i32) -> i32;
    /// 1.3
    pub safe fn ability_slot_set(index: i32, value: i32) -> i32;
    /// 1.3
    pub fn drive_gauge(out: *mut i32) -> i32;
    /// 1.3
    pub safe fn drive_gauge_set(level: i32, max: i32) -> i32;
    /// 1.3
    pub safe fn story_flag(flag: i32) -> i32;
    /// 1.3
    pub safe fn story_flag_set(flag: i32, on: i32) -> i32;
    /// 1.4
    pub safe fn party_manage(on: i32);
    /// 1.4
    pub safe fn party_count() -> i32;
    /// 1.4
    pub fn party_member(index: i32, out: *mut u8) -> i32;
    /// 1.4
    pub fn party_row(out: *mut i32) -> i32;
    /// 1.4
    pub safe fn party_place(kind: i32) -> i32;
    /// 1.4
    pub fn party_place_friends(out: *mut i32, cap: i32) -> i32;
    /// 1.4
    pub safe fn party_object_character(object: i32) -> i32;
    /// 1.4
    pub safe fn party_join(object: i32) -> i32;
    /// 1.4
    pub safe fn party_remove(character: i32) -> i32;
    /// 1.4
    pub safe fn party_out(character: i32, out: i32) -> i32;
    /// 1.4
    pub safe fn party_call(character: i32) -> i32;
    /// 1.6
    pub fn model_pose(
        name: *const u8,
        len: i32,
        matrix: *const f32,
        bones: *const f32,
        count: i32,
        flags: i32,
    ) -> i32;
    /// 1.6
    pub safe fn net_open(port: i32) -> i32;
    /// 1.6
    pub safe fn net_close(handle: i32);
    /// 1.6
    pub safe fn net_port(handle: i32) -> i32;
    /// 1.6
    pub fn net_send(handle: i32, to: *const u8, data: *const u8, len: i32) -> i32;
    /// 1.6
    pub fn net_recv(handle: i32, out: *mut u8, cap: i32, from: *mut u8) -> i32;
    /// 1.6
    pub fn net_local_ip(out: *mut u8) -> i32;
    /// 1.6
    pub safe fn title_continue() -> i32;
    /// 1.6
    pub safe fn travel(world: i32, area: i32, entrance: i32) -> i32;
    /// 1.6
    pub safe fn travel_world_map() -> i32;
    /// 1.6
    pub safe fn debug_menu_allow(on: i32);
    /// 1.7
    pub safe fn area_entrance() -> i32;
    /// 1.7
    pub fn player_state(out: *mut u8, cap: i32) -> i32;
    /// 1.7
    pub fn other_show(slot: i32, tick: i32, state: *const u8, len: i32) -> i32;
    /// 1.7
    pub safe fn other_hide(slot: i32) -> i32;
    /// 1.7
    pub fn other_at(slot: i32, out: *mut f32) -> i32;
    pub fn other_gauge(slot: i32, out: *mut f32) -> i32;
    /// 1.7
    pub fn ship_state(out: *mut f32) -> i32;
    /// 1.10
    pub fn other_pose(slot: i32, matrices: *const f32, count: i32, flags: i32) -> i32;
    /// 1.7
    pub fn other_ship(slot: i32, tick: i32, at: *const f32) -> i32;
    /// 1.7
    pub safe fn other_ship_hide(slot: i32) -> i32;
    /// 1.7
    pub fn enemies_state(out: *mut u8, cap: i32) -> i32;
    /// 1.7
    pub fn enemies_show(me: i32, tick: i32, bytes: *const u8, len: i32) -> i32;
    /// 1.7
    pub safe fn enemies_hide() -> i32;
    /// 1.7
    pub safe fn players_seat(seat: i32) -> i32;
    pub fn players_face(seat: i32, out: *mut u8, cap: i32) -> i32;
    /// 1.9
    pub safe fn duel_set(mask: i32, damage: i32, magic: i32, hit_cap: i32, flags: i32) -> i32;
    pub fn duel_hits(slot: i32, out: *mut u8, cap: i32) -> i32;
    pub fn duel_take(slot: i32, bytes: *const u8, len: i32) -> i32;
    pub fn duel_tally(slot: i32, out: *mut u8) -> i32;
    pub safe fn duel_refill() -> i32;
    pub safe fn duel_speed(hundredths: i32) -> i32;
    pub safe fn duel_effect(id: i32, x: f32, y: f32, z: f32) -> i32;
    pub fn settings_get(id: *const u8, len: i32) -> i32;
    pub fn settings_text(id: *const u8, len: i32, out: *mut u8, cap: i32) -> i32;

    // added in 1.13
    /// 1.13
    pub safe fn api_minor() -> i32;
    /// 1.13
    pub safe fn game_version() -> i32;
    /// 1.13
    pub safe fn pad_count() -> i32;
    /// 1.13
    pub fn pad_state(index: i32, out: *mut u8) -> i32;
    /// 1.13
    pub safe fn pad_rumble(index: i32, strong: f32, weak: f32, ticks: i32) -> i32;
    /// 1.13
    pub fn text_typed(out: *mut u8, cap: i32) -> i32;
    /// 1.13
    pub fn hud_text_size(size: f32, face: i32, text: *const u8, len: i32, out: *mut f32) -> i32;
    /// 1.13
    pub safe fn sound_play_at(id: i32, gain: f32, pitch: f32, x: f32, y: f32, z: f32) -> i32;
    /// 1.13
    pub fn enemy_state(index: i32, out: *mut i32) -> i32;
    /// 1.13
    pub fn lock_target(out: *mut i32) -> i32;
    /// 1.13
    pub safe fn enemy_set_hp(id: i32, hp: i32) -> i32;
    /// 1.13
    pub safe fn enemy_move(id: i32, x: f32, y: f32, z: f32) -> i32;
    /// 1.13
    pub safe fn enemy_remove(id: i32) -> i32;
    /// 1.13
    pub fn player_stats(out: *mut i32, cap: i32) -> i32;
    /// 1.13
    pub fn equipment(kind: i32, out: *mut i32, cap: i32) -> i32;
    /// 1.13
    pub safe fn drive_gauge_fill(part: i32, level: i32) -> i32;
    /// 1.13
    pub fn settings_set(id: *const u8, len: i32, value: i32) -> i32;
    /// 1.13
    pub fn settings_value(id: *const u8, len: i32, out: *mut i32) -> i32;
    /// 1.13
    pub safe fn effect_play(id: i32, x: f32, y: f32, z: f32) -> i32;
    /// 1.13
    pub safe fn asset_count() -> i32;
    /// 1.13
    pub fn asset_name(index: i32, out: *mut u8, cap: i32) -> i32;
    /// 1.13
    pub fn asset_size(path: *const u8, len: i32) -> i64;
    /// 1.13
    pub fn asset_read(path: *const u8, len: i32, offset: i64, out: *mut u8, out_len: i32) -> i32;
    /// 1.13
    pub fn texture_load(file: *const u8, len: i32, out: *mut i32) -> i32;
    /// 1.13
    pub fn texture_asset(path: *const u8, len: i32, out: *mut i32) -> i32;
    /// 1.13
    pub fn sound_asset(
        path: *const u8,
        len: i32,
        loop_start: i32,
        loop_end: i32,
        info: *mut i32,
    ) -> i32;
    /// 1.14
    pub fn model_asset(path: *const u8, len: i32) -> i32;
    /// 1.14
    pub fn model_asset_bounds(id: i32, out: *mut f32) -> i32;
    /// 1.14
    pub fn model_asset_show(id: i32, matrix: *const f32, flags: i32) -> i32;
    /// 1.14
    pub fn model_asset_play(id: i32, matrix: *const f32, slot: i32, time: f32, flags: i32) -> i32;
    /// 1.14
    pub fn model_asset_pose(
        id: i32,
        matrix: *const f32,
        bones: *const f32,
        count: i32,
        flags: i32,
    ) -> i32;
    /// 1.14
    pub safe fn model_asset_motion_ticks(id: i32, slot: i32) -> i32;
    /// 1.14
    pub fn model_texture(name: *const u8, len: i32, index: i32, texture: i32) -> i32;
    /// 1.14
    pub safe fn model_asset_texture(id: i32, index: i32, texture: i32) -> i32;
    /// 1.14
    pub fn font_asset(path: *const u8, len: i32) -> i32;
    /// 1.14
    pub fn hud_text_font(
        font: i32,
        x: f32,
        y: f32,
        size: f32,
        rgba: i32,
        align: f32,
        text: *const u8,
        len: i32,
    ) -> i32;
    /// 1.14
    pub fn hud_text_font_size(
        font: i32,
        size: f32,
        text: *const u8,
        len: i32,
        out: *mut f32,
    ) -> i32;
    /// 1.14
    pub safe fn music_play(sound: i32, gain: f32, fade: i32) -> i32;
    /// 1.14
    pub safe fn music_play_game(track: i32, gain: f32, fade: i32) -> i32;
    /// 1.14
    pub safe fn music_stop(fade: i32) -> i32;
    /// 1.14
    pub safe fn music_pause(on: i32);
    /// 1.14
    pub safe fn game_music_hold(hold: i32, fade: i32) -> i32;
    /// 1.14
    pub fn hud_game_text(
        x: f32,
        y: f32,
        size: f32,
        rgba: i32,
        align: f32,
        text: *const u8,
        len: i32,
    ) -> i32;
    /// 1.14
    pub fn hud_game_text_size(size: f32, text: *const u8, len: i32, out: *mut f32) -> i32;
    /// 1.14
    pub safe fn hud_icon(icon: i32, x: f32, y: f32, size: f32, rgba: i32) -> i32;
    /// 1.14
    pub safe fn hud_pad_icon(button: i32, kind: i32) -> i32;
    /// 1.14
    pub safe fn hud_pad_kind() -> i32;
    /// 1.14
    pub safe fn hud_clip(x: f32, y: f32, w: f32, h: f32) -> i32;
    /// 1.14
    pub safe fn hud_clip_clear();
    /// 1.14
    pub safe fn item_icon(id: i32) -> i32;
    /// 1.14
    pub safe fn magic_level(magic: i32) -> i32;
    /// 1.14
    pub safe fn magic_level_set(magic: i32, level: i32) -> i32;
    /// 1.14
    pub fn form_state(form: i32, out: *mut i32) -> i32;
    /// 1.14
    pub fn summon_state(out: *mut i32) -> i32;
    /// 1.14
    pub fn party_stats(index: i32, out: *mut i32) -> i32;
    /// 1.14
    pub safe fn party_set_hp(character: i32, hp: i32) -> i32;
    /// 1.14
    pub safe fn party_set_mp(character: i32, mp: i32) -> i32;
    /// 1.14
    pub safe fn npc_count() -> i32;
    /// 1.14
    pub fn npc_state(index: i32, out: *mut u8) -> i32;
    /// 1.14
    pub fn npc_name(index: i32, out: *mut u8, cap: i32) -> i32;
    /// 1.14
    pub safe fn chest_count() -> i32;
    /// 1.14
    pub fn chest_state(index: i32, out: *mut u8) -> i32;
    /// 1.14
    pub safe fn prize_count() -> i32;
    /// 1.14
    pub fn prize_state(index: i32, out: *mut u8) -> i32;
    /// 1.14
    pub safe fn prize_drop(kind: i32, x: f32, y: f32, z: f32) -> i32;
    /// 1.14
    pub safe fn sound_follow(voice: i32, gain: f32, kind: i32, id: i32) -> i32;
    /// 1.14
    pub safe fn sound_move(voice: i32, gain: f32, x: f32, y: f32, z: f32) -> i32;
    /// 1.14
    pub safe fn touch_count() -> i32;
    /// 1.14
    pub fn touch_state(index: i32, out: *mut u8) -> i32;
    /// 1.14
    pub safe fn players_version() -> i32;
    /// 1.15
    pub fn talk_show(text: *const u8, len: i32) -> i32;
    /// 1.15
    pub fn talk_choice(text: *const u8, len: i32, rows: *const u8, rows_len: i32) -> i32;
    /// 1.15
    pub safe fn talk_close() -> i32;
    /// 1.15
    pub fn info_show(kind: i32, icon: i32, text: *const u8, len: i32) -> i32;
    /// 1.15
    pub fn prompt_set(
        key: i32,
        label: *const u8,
        len: i32,
        x: f32,
        y: f32,
        z: f32,
        radius: f32,
        height: f32,
    ) -> i32;
    /// 1.15
    pub safe fn prompt_clear(key: i32) -> i32;
    /// 1.15
    pub safe fn enemy_attack_sphere(
        key: i32,
        atkp: i32,
        x: f32,
        y: f32,
        z: f32,
        radius: f32,
        height: f32,
        power: i32,
    ) -> i32;
    /// 1.15
    pub safe fn save_data_size() -> i32;
    /// 1.15
    pub fn save_data_read(offset: i32, out: *mut u8, cap: i32) -> i32;
    /// 1.15
    pub fn save_data_write(bytes: *const u8, len: i32) -> i32;
    /// 1.15
    pub fn cutscene_play(world: i32, area: i32, event: *const u8, len: i32) -> i32;
    /// 1.15
    pub fn cutscene_play_made(name: *const u8, len: i32) -> i32;
    /// 1.16
    pub safe fn player_attack(record: i32) -> i32;
    /// 1.16
    pub safe fn player_cast(magic: i32, target: i32) -> i32;
    /// 1.16
    pub safe fn player_use_item(item: i32) -> i32;
    /// 1.16
    pub safe fn drive_change(form: i32) -> i32;
    /// 1.16
    pub safe fn deck_command_count() -> i32;
    /// 1.16
    pub fn deck_command_get(index: i32, out: *mut i32) -> i32;
    /// 1.16
    pub safe fn deck_command(command: i32) -> i32;
    /// 1.16
    pub safe fn reaction_take() -> i32;
    /// 1.16
    pub safe fn equip(kind: i32, slot: i32, item: i32) -> i32;
    /// 1.16
    pub safe fn damage_scale(side: i32, percent: i32) -> i32;
    /// 1.16
    pub safe fn player_invulnerable(ticks: i32) -> i32;
    /// 1.16
    pub safe fn enemy_invulnerable(id: i32, ticks: i32) -> i32;
    /// 1.16
    pub safe fn player_tune(what: i32, percent: i32) -> i32;
    /// 1.16
    pub safe fn ability_grant(ability: i32, on: i32) -> i32;
    /// 1.16
    pub safe fn field_speed(percent: i32, ticks: i32) -> i32;
    /// 1.16
    pub fn deck_rows(list: i32, rows: *const u8, len: i32) -> i32;
    /// 1.16
    pub fn deck_attack(label: *const u8, len: i32) -> i32;
    /// 1.17
    pub fn mission_state(out: *mut i32, cap: i32) -> i32;
    /// 1.17
    pub fn mission_name(out: *mut u8, cap: i32) -> i32;
    /// 1.17
    pub fn mission_start(name: *const u8, len: i32) -> i32;
    /// 1.17
    pub safe fn mission_stop() -> i32;
    /// 1.17
    pub safe fn shop_count() -> i32;
    /// 1.17
    pub safe fn shop_signal(index: i32) -> i32;
    /// 1.17
    pub fn shop_goods(signal: i32, out: *mut i32, cap: i32) -> i32;
    /// 1.17
    pub safe fn shop_open(signal: i32) -> i32;
    /// 1.17
    pub safe fn shop_stock(signal: i32, item: i32, how: i32) -> i32;
    /// 1.17
    pub safe fn chest_bit(index: i32) -> i32;
    /// 1.17
    pub safe fn world_state(world: i32) -> i32;
    /// 1.17
    pub safe fn world_state_set(world: i32, state: i32) -> i32;
    /// 1.17
    pub safe fn menu_flag(flag: i32) -> i32;
    /// 1.17
    pub safe fn menu_flag_set(flag: i32, on: i32) -> i32;
    /// 1.17
    pub safe fn chest_opened(bit: i32) -> i32;
    /// 1.17
    pub safe fn chest_opened_set(bit: i32, on: i32) -> i32;
    /// 1.17
    pub safe fn puzzle_piece(puzzle: i32, piece: i32) -> i32;
    /// 1.17
    pub safe fn puzzle_piece_set(puzzle: i32, piece: i32, on: i32) -> i32;
    /// 1.17
    pub fn synthesis_state(out: *mut i32, cap: i32) -> i32;
    /// 1.17
    pub safe fn synthesis_stock(item: i32) -> i32;
    /// 1.17
    pub safe fn synthesis_stock_set(item: i32, count: i32) -> i32;
    /// 1.17
    pub safe fn player_exp_add(exp: i32) -> i32;
    /// 1.17
    pub safe fn form_level_set(form: i32, level: i32) -> i32;
    /// 1.17
    pub safe fn summon_level_set(level: i32) -> i32;
    /// 1.18
    pub safe fn enemy_act_count(id: i32) -> i32;
    /// 1.18
    pub fn enemy_act_name(id: i32, index: i32, out: *mut u8, cap: i32) -> i32;
    /// 1.18
    pub safe fn enemy_act(id: i32, index: i32) -> i32;
    /// 1.18
    pub safe fn enemy_motion(id: i32, slot: i32) -> i32;
    /// 1.18
    pub safe fn enemy_freeze(id: i32, ticks: i32) -> i32;
    /// 1.18
    pub safe fn enemy_target(id: i32, who: i32) -> i32;
    /// 1.18
    pub safe fn exit_count() -> i32;
    /// 1.18
    pub fn exit_state(index: i32, out: *mut u8) -> i32;
    /// 1.18
    pub fn room_fog_get(out: *mut f32) -> i32;
    /// 1.18
    pub fn room_light_get(index: i32, out: *mut u8) -> i32;
    /// 1.18
    pub safe fn solid_box(
        key: i32,
        x: f32,
        y: f32,
        z: f32,
        hx: f32,
        hy: f32,
        hz: f32,
        yaw: f32,
    ) -> i32;
    /// 1.18
    pub safe fn solid_clear(key: i32) -> i32;
    /// 1.18
    pub safe fn exit_block(index: i32, on: i32) -> i32;
    /// 1.18
    pub safe fn room_fog_set(
        r: i32,
        g: i32,
        b: i32,
        near: f32,
        far: f32,
        min: f32,
        max: f32,
    ) -> i32;
    /// 1.18
    pub safe fn room_fog_reset();
    /// 1.18
    pub safe fn room_tint(r: i32, g: i32, b: i32) -> i32;
    /// 1.18
    pub safe fn room_light_set(index: i32, rgba: i32, on: i32) -> i32;
    /// 1.18
    pub safe fn npc_hide(index: i32, on: i32) -> i32;
    /// 1.18
    pub safe fn chest_hide(index: i32, on: i32) -> i32;
    /// 1.19
    pub fn language(out: *mut u8, cap: i32) -> i32;
    /// 1.19
    pub safe fn volume_get(which: i32) -> i32;
    /// 1.19
    pub safe fn sound_playing(voice: i32) -> i32;
    /// 1.19
    pub safe fn sound_voice_of(
        member: i32,
        kind: i32,
        line: i32,
        gain: f32,
        pitch: f32,
        pan: f32,
    ) -> i32;
    /// 1.19
    pub fn music_stream(path: *const u8, len: i32, gain: f32, fade: i32, looped: i32) -> i32;
    /// 1.19
    pub safe fn screen_fade(rgba: i32, ticks: i32) -> i32;
    /// 1.19
    pub safe fn screen_flash(rgba: i32, ticks: i32) -> i32;
    /// 1.19
    pub safe fn camera_shake(strength: f32, ticks: i32) -> i32;
    /// 1.19
    pub safe fn hud_clip_push(x: f32, y: f32, w: f32, h: f32) -> i32;
    /// 1.19
    pub safe fn hud_clip_pop() -> i32;
    /// 1.19
    pub safe fn hud_layer(layer: i32) -> i32;
    /// 1.19
    pub safe fn hud_screens(mask: i32) -> i32;
    /// 1.19
    pub fn hud_part_rect(part: i32, out: *mut f32) -> i32;
    /// 1.19
    pub safe fn map_marker(key: i32, x: f32, y: f32, z: f32, rgba: i32) -> i32;
    /// 1.19
    pub safe fn map_marker_clear(key: i32) -> i32;
    /// 1.19
    pub safe fn model_shadows(on: i32);
    /// 1.19
    pub safe fn model_asset_clip_count(id: i32) -> i32;
    /// 1.19
    pub safe fn model_asset_clip_ticks(id: i32, clip: i32) -> i32;
    /// 1.19
    pub fn model_asset_clip(id: i32, matrix: *const f32, clip: i32, time: f32, flags: i32) -> i32;
    /// 1.19
    pub fn effect_file(name: *const u8, len: i32) -> i32;
    /// 1.19
    pub fn effect_asset(path: *const u8, len: i32) -> i32;
    /// 1.19
    pub fn effect_file_state(file: i32, out: *mut i32) -> i32;
    /// 1.19
    pub safe fn effect_element(file: i32, index: i32) -> i32;
    /// 1.19
    pub safe fn effect_start(file: i32, element: i32, x: f32, y: f32, z: f32, yaw: f32) -> i32;
    /// 1.19
    pub safe fn effect_start_on(file: i32, element: i32, who: i32, id: i32, bone: i32) -> i32;
    /// 1.19
    pub safe fn effect_move(handle: i32, x: f32, y: f32, z: f32) -> i32;
    /// 1.19
    pub safe fn effect_face(handle: i32, x: f32, y: f32, z: f32) -> i32;
    /// 1.19
    pub safe fn effect_scale(handle: i32, x: f32, y: f32, z: f32) -> i32;
    /// 1.19
    pub safe fn effect_colour(handle: i32, rgba: i32) -> i32;
    /// 1.19
    pub safe fn effect_stop(handle: i32, how: i32) -> i32;
    /// 1.19
    pub safe fn effect_alive(handle: i32) -> i32;
    /// 1.19
    pub fn video_open(path: *const u8, len: i32, gain: f32) -> i32;
    /// 1.19
    pub fn video_open_game(name: *const u8, len: i32, gain: f32) -> i32;
    /// 1.19
    pub safe fn video_texture(id: i32) -> i32;
    /// 1.19
    pub fn video_state(id: i32, out: *mut i32) -> i32;
    /// 1.19
    pub safe fn video_close(id: i32) -> i32;
    /// 1.20
    pub fn action_state(out: *mut u32) -> i32;
    /// 1.20
    pub fn action_sticks(out: *mut f32) -> i32;
    /// 1.20
    pub fn binding_inputs(handle: i32, out: *mut i32) -> i32;
    /// 1.20
    pub fn clock_now(out: *mut u8) -> i32;
    /// 1.20
    pub fn camp_entry(label: *const u8, label_len: i32, help: *const u8, help_len: i32) -> i32;
    /// 1.20
    pub safe fn camp_page_state() -> i32;
    /// 1.20
    pub safe fn camp_page_close() -> i32;
    /// 1.20
    pub safe fn other_body(slot: i32, shown: i32) -> i32;
    /// 1.21
    pub safe fn players_fall_waits(on: i32) -> i32;
    /// 1.21
    pub fn net_vpn_ip(out: *mut u8) -> i32;
    /// 1.21
    pub safe fn travel_program(
        world: i32,
        area: i32,
        entrance: i32,
        map: i32,
        btl: i32,
        evt: i32,
    ) -> i32;
    /// 1.21
    pub fn area_programs(out: *mut i32) -> i32;
    /// 1.21
    pub safe fn travel_cancel() -> i32;
    /// 1.21
    pub safe fn story_on() -> i32;
    /// 1.22
    pub safe fn steam_state() -> i32;
    /// 1.22
    pub fn steam_name(out: *mut u8, cap: i32) -> i32;
}
