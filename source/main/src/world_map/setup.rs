//! Building the scene: the world state's open symbols, the startup system,
//! the UI and the map's draw groups.

use super::*;

/// Applies the world state to the actors, the draw groups and the map
/// objects, in the order the area start runs it: the dark set
/// (FUN_1403f0b70), the objects' looks (FUN_140390510, FUN_140397490,
/// FUN_14039a410) and the symbol slots (FUN_14038df20).
pub(super) fn apply_world_state(
    wm: &mut WorldMap,
    state: &world_state::WorldState,
    tables: Option<&world_state::WorldTables>,
    eh_flag: bool,
    bobs: usize,
) {
    let mut switches = Vec::new();
    if let Some(set) = tables.and_then(|t| t.draw_group_set(state.draw_group_set as i32)) {
        for bit in 0..64 {
            if set.on >> bit & 1 != 0 {
                switches.push(Switch::Group {
                    group: bit,
                    on: true,
                });
            } else if set.off >> bit & 1 != 0 {
                switches.push(Switch::Group {
                    group: bit,
                    on: false,
                });
            }
        }
    }
    wm.eh_symbol = None;
    for i in 0..wm.actors.len() {
        // The held effects: a slot's element starts when the slot is empty
        // and goes when the look wants none (FUN_140390510).
        if let Kind::Symbol(entry) = wm.actors[i].kind {
            let record = state.record(entry.world).copied().unwrap_or_default();
            let look = objects::symbol_look(entry.world, &record, eh_flag);
            for (slot, want) in objects::held_effects(&look).into_iter().enumerate() {
                match (want, wm.actors[i].held[slot]) {
                    (Some(id), None) => {
                        let h = wm.start_effect(i, id);
                        wm.actors[i].held[slot] = Some(h);
                    }
                    (None, Some(h)) => {
                        wm.fx_requests.push(FxRequest::Stop(h));
                        wm.actors[i].held[slot] = None;
                    }
                    _ => {}
                }
            }
            wm.actors[i].applied = (record.state, record.flags);
        }
        if let Kind::Gumi(route) = wm.actors[i].kind {
            wm.actors[i].applied = (state.symbol_slot(route), 0);
        }
        let a = &mut wm.actors[i];
        match a.kind {
            Kind::Cursor | Kind::Other(_) => {}
            Kind::Symbol(entry) => {
                let record = state.record(entry.world).copied().unwrap_or_default();
                let look = objects::symbol_look(entry.world, &record, eh_flag);
                a.drawn = look.drawn;
                a.reacts = look.drawn && look.reacts;
                a.tint = look.tint.map(|c| c as f32 / 128.);
                if a.motion != look.motion {
                    a.motion = look.motion;
                    a.time = 0.;
                }
                if entry.group != 0 {
                    switches.push(Switch::Group {
                        group: entry.group,
                        on: look.group_on,
                    });
                }
                // FUN_140397c70: the eh symbol bends the camera once its
                // world is open and its record flag bit 1 is clear.
                if entry.world == 0x12 && record.state >= 2 && record.flags & 2 == 0 {
                    wm.eh_symbol = Some(a.position);
                }
            }
            // A made world's route (`made::place_routes`) is always there
            // and has no route lines on the map.
            Kind::Gumi(route) if route >= data::worlds::ROUTE => a.drawn = true,
            Kind::Gumi(route) => {
                let look = objects::gumi_look(route, state);
                a.drawn = look.drawn;
                switches.extend(look.switches);
            }
        }
    }
    switches.extend(objects::slot_switches(state));
    wm.hidden_bobs = vec![false; bobs];
    for s in switches {
        match s {
            Switch::Group { group, on } if group < 64 => {
                if on {
                    wm.bg_mask |= 1 << group;
                } else {
                    wm.bg_mask &= !(1 << group);
                }
                if let Some(c) = wm.collision.as_mut() {
                    c.set_group(group, on);
                }
            }
            Switch::Group { .. } => {}
            // FUN_14016ec50 / FUN_14016f3a0 count the drawn map objects in
            // list order; here the area's map-object placements [I].
            Switch::Object { index, shown } => {
                if let Some(h) = wm.hidden_bobs.get_mut(index as usize) {
                    *h = !shown;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn setup(
    mut commands: Commands,
    mut startup: ResMut<StartupRes>,
    wm: Res<WorldMap>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Startup { room, area, glow } = startup.0.take().expect("startup data");
    let root = commands
        .spawn((Transform::default(), Visibility::default(), MapRoot))
        .id();
    // The widget models, outside the map so that hiding it leaves them.
    for (i, w) in wm.widget_models.iter().enumerate() {
        let widget_root = commands
            .spawn((Transform::default(), Visibility::Hidden, WidgetRoot(i)))
            .id();
        let pose: Vec<Vec3> = w.model.poses[0]
            .position_bits
            .iter()
            .map(|v| Vec3::from_array(v.map(f32::from_bits)))
            .collect();
        for (part, entity) in spawn_model(
            &mut commands,
            &w.model,
            &pose,
            widget_root,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            if let Some(e) = entity {
                commands.entity(e).insert(WidgetPart { model: i, part });
            }
        }
    }
    spawn_room(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &room,
        root,
        false,
        wm.bg_mask,
    );
    // The map objects keep their vertex colours too (the rings' soft
    // edges).
    spawn_bobs_with(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &area,
        root,
        wm.bg_mask,
        Some(&blend),
    );
    super::made::spawn(
        &mut commands,
        &wm,
        root,
        &mut meshes,
        &mut materials,
        &mut images,
    );
    for (i, a) in wm.actors.iter().enumerate() {
        let Some(model) = &a.model else { continue };
        let actor_root = commands
            .spawn((
                ChildOf(root),
                Transform::default(),
                Visibility::Hidden,
                ActorRoot(i),
            ))
            .id();
        // The objects' parts carry their own vertex colours: the symbols'
        // baked shading and their glow cards' soft edges (alpha 0..126).
        // With one bone per vertex the parts are skinned on the GPU from the
        // root's SkinPose (present writes its matrices), from the bind pose.
        let rigid = model.skinning.rigid().filter(|_| visual::skin::enabled());
        let spawned = match rigid {
            Some(rigid) => {
                let bind = model.poses[0]
                    .matrix_bits
                    .iter()
                    .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
                    .collect();
                commands
                    .entity(actor_root)
                    .insert(visual::skin::SkinPose::new(bind));
                spawn_skinned_model_shaded(
                    &mut commands,
                    model,
                    &rigid,
                    actor_root,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &blend,
                )
            }
            None => {
                let pose: Vec<Vec3> = model.poses[0]
                    .position_bits
                    .iter()
                    .map(|v| Vec3::from_array(v.map(f32::from_bits)))
                    .collect();
                spawn_model_shaded(
                    &mut commands,
                    model,
                    &pose,
                    actor_root,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &blend,
                )
            }
        };
        for (part, entity) in spawned {
            if let Some(e) = entity {
                commands.entity(e).insert(ActorPart { actor: i, part });
            }
        }
    }
    commands.insert_resource(BobState(area.bobs));
    commands.spawn((
        Projection::Perspective(PerspectiveProjection {
            fov: horizontal_to_vertical(world_map::camera::FOV_DEGREES.to_radians()),
            near: MAP_NEAR,
            far: 200_000.,
            ..default()
        }),
        Transform::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        NoIndirectDrawing,
        visual::effect_draw::scene_compositing(),
        visual::glow::camera(glow, None),
        MapCamera,
        RoomPart,
    ));
}

/// Uploads the 2D sheets: the layout's images, the fonts and the
/// world-point pictures.
pub(super) fn setup_ui(
    mut ui: ResMut<UiRes>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
    mut camp: ResMut<CampHost>,
) {
    if let Some(c) = camp.0.as_mut() {
        c.upload(&mut frame, &mut images);
    }
    let ui = &mut *ui;
    for k in 0..ui.ui.layout.image_sizes.len() {
        if let Some(t) = ui.ui.layout.replacements.get_mut(k).and_then(Option::take) {
            ui.images
                .push(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
        }
    }
    if let Some(menu) = ui.ui.gummi_lists.as_mut() {
        for k in 0..menu.image_sizes.len() {
            if let Some(t) = menu.replacements.get_mut(k).and_then(Option::take) {
                ui.gummi_list_images.push(frame.add_sheet(
                    &mut images,
                    t.rgba,
                    t.size,
                    t.texel_scale,
                ));
            }
        }
    }
    if let Some(menu) = ui.ui.gummi_sprites.as_mut() {
        for k in 0..menu.image_sizes.len() {
            if let Some(t) = menu.replacements.get_mut(k).and_then(Option::take) {
                ui.gummi_sprite_images.push(frame.add_sheet(
                    &mut images,
                    t.rgba,
                    t.size,
                    t.texel_scale,
                ));
            }
        }
    }
    if let Some((menu, _)) = ui.ui.gummi.as_mut() {
        for k in 0..menu.image_sizes.len() {
            if let Some(t) = menu.replacements.get_mut(k).and_then(Option::take) {
                ui.gummi_images
                    .push(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
            }
        }
    }
    for t in std::mem::take(&mut ui.ui.pictures) {
        ui.pictures
            .push(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
    }
    let f = &mut ui.ui.font;
    ui.font = frame.add_sheet(
        &mut images,
        std::mem::take(&mut f.rgba),
        f.size,
        f.texel_scale as f32,
    );
    let i = &mut ui.ui.icons;
    ui.icon = frame.add_sheet(
        &mut images,
        std::mem::take(&mut i.rgba),
        i.size,
        i.texel_scale as f32,
    );
    if let Some(w) = ui.ui.window.as_mut() {
        ui.window = Some(frame.add_sheet(
            &mut images,
            std::mem::take(&mut w.texture_rgba),
            w.texture_size,
            w.texel_scale as f32,
        ));
    }
    if let Some(e) = ui.ui.event_font.as_mut() {
        ui.event_font = Some(frame.add_sheet(
            &mut images,
            std::mem::take(&mut e.rgba),
            e.size,
            e.texel_scale as f32,
        ));
    }
    ui.white = frame.add_sheet(&mut images, vec![255; 4], [1, 1], 1.);
    if let Some((_, c)) = ui.ui.command.as_mut() {
        ui.command = Some(frame.add_sheet(
            &mut images,
            std::mem::take(&mut c.texture_rgba),
            c.texture_size,
            c.texel_scale as f32,
        ));
    }
    if let Some((_, f)) = ui.ui.field.as_mut() {
        ui.fiel = Some(frame.add_sheet(
            &mut images,
            std::mem::take(&mut f.texture_rgba),
            f.texture_size,
            f.texel_scale as f32,
        ));
    }
}

/// The map's draw groups as they change (FUN_140162a00 / FUN_1401629b0):
/// room chunks and map objects whose group is off hide.
pub(super) fn apply_draw_groups(wm: Res<WorldMap>, mut parts: Query<(&BgChunk, &mut Visibility)>) {
    for (chunk, mut v) in &mut parts {
        let want = if visual::room::chunk_visible(chunk.0, wm.bg_mask) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
}
