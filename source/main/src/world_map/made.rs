//! Made worlds on the world map [rewrite design: the game's map holds its
//! own worlds only, each a model placed by the map's script and a row of a
//! table in the exe]. A world a mod adds, when its recipe gives it a place
//! on the map (`data::worlds::MapSpot`), stands there as a symbol too: a
//! picture turned to the camera (the mod's own, else the test symbol), with
//! the shapes the map's own symbols have, so that the cursor's landing
//! command, the lock-on and the close-up treat it as one of them. It is open
//! from the start (`world_state::WorldState::record`): made worlds have no
//! story flags yet. Leaving such a world for the map puts the cursor beside
//! its symbol.

use super::*;

/// The object number of a made world's symbol: none of the game's.
pub(super) const OBJECT: u32 = 0;

/// How far the landing command reaches from a made symbol, at the least
/// (the game's own reach 1000 to 1500).
const REACH: f32 = 1100.;

/// A made world's symbol's picture in the scene: which actor it stands for
/// and how far its middle is above the actor's place.
#[derive(Component)]
pub(super) struct MadeSymbol {
    actor: usize,
    lift: f32,
    /// A model's turn about up, in radians, and the seconds one turn of
    /// its own takes (0: it stands still). None: a picture, which is
    /// turned to the camera.
    turn: Option<(f32, f32)>,
}

/// The game's own worlds on the map, from the map's script
/// (`ard/us/wm00.ard`): each world's number and where its symbol stands (x
/// and z). Mythril Studio draws its map of the worlds from this.
pub fn game_symbols(ard: &[u8]) -> Vec<(u8, [f32; 2])> {
    let Ok(table) = data::bar::read_bar(ard) else {
        return Vec::new();
    };
    let mut out: Vec<(u8, [f32; 2])> = Vec::new();
    // (Entry type 12: a spawn set.)
    for e in table.entries.iter().filter(|e| e.entry_type == 12) {
        let Some(set) = ard
            .get(e.offset as usize..(e.offset as usize).saturating_add(e.size as usize))
            .and_then(|body| data::ard::spawn_set(body).ok())
        else {
            continue;
        };
        for entity in set.points.iter().flat_map(|p| &p.entities) {
            if let Some(s) = objects::symbol(entity.object)
                && !out.iter().any(|(w, _)| *w == s.world)
            {
                out.push((s.world, [entity.position[0], entity.position[2]]));
            }
        }
    }
    out
}

/// The made world a world-map entrance past the game's own stands for
/// (`world_state::world_map_entry`). The map itself has no such entrance:
/// it starts at its entrance 0, and the cursor is put beside that world's
/// symbol ([`place`]).
pub(super) fn entrance(target: &mut world_state::Target) -> Option<data::worlds::Made> {
    if target.entrance < data::worlds::MAP_ENTRANCE {
        return None;
    }
    let made = data::worlds::of_map_entrance(target.entrance);
    target.entrance = 0;
    made
}

/// The made world whose Gummi route a world-map entrance stands for
/// (`data::worlds::ROUTE_ENTRANCE`): where its flight comes back to. The
/// map starts at its entrance 0 and the cursor is put beside that route's
/// object ([`place_routes`]).
pub(super) fn route_entrance(target: &mut world_state::Target) -> Option<data::worlds::Made> {
    let made = data::worlds::of_route_entrance(target.entrance)?;
    target.entrance = 0;
    Some(made)
}

/// Whether made world `made`'s route has been flown to its end: its
/// story flag (`data::worlds::ROUTE_FLAG`).
fn route_flag(made: &data::worlds::Made) -> data::made_story::Flag {
    data::made_story::Flag::Made {
        world: made.id.clone(),
        name: data::worlds::ROUTE_FLAG.to_owned(),
    }
}

/// A flight of made world `world`'s route came to its end: its flag is
/// set and kept. True when this flight was the first, so the world's
/// symbol is not on the map yet.
pub(super) fn route_flown(world: u8) -> bool {
    data::worlds::made(world)
        .is_some_and(|made| crate::save_files::raise_made_flag(&route_flag(&made)))
}

/// A map route's flight and, for a made world's route, the world: route
/// `data::worlds::ROUTE + k` flies the flight its recipe names; the game's
/// own nine are their own.
pub(super) fn flight(route: u8) -> (u8, Option<u8>) {
    match data::worlds::of_route(route) {
        Some((made, r)) => (r.flight, Some(made.index)),
        None => (route, None),
    }
}

/// [In progress, open item G: written and compiling, not yet run in the
/// game. Without a `route` in a world's recipe nothing here is reached.]
/// Puts the made worlds' Gummi routes among the map's actors: each a copy
/// of the route object of the game's flight it flies (its model, motions
/// and shapes, so the cursor's route command and the close-up treat it as
/// one of the game's), at the place its recipe gives, numbered
/// `data::worlds::ROUTE + k`. The cursor is put beside the route a flight
/// came back from (`from`), unless the run named its place itself.
pub(super) fn place_routes(
    actors: &mut Vec<Actor>,
    cursor: usize,
    from: Option<&data::worlds::Made>,
    cursor_fixed: bool,
) {
    for made in data::worlds::all_made() {
        let (Some(route), Some(number)) = (
            made.map.as_ref().and_then(|m| m.route.as_ref()),
            data::worlds::route_number(made.index),
        ) else {
            continue;
        };
        let Some(source) = actors
            .iter()
            .position(|a| matches!(a.kind, Kind::Gumi(r) if r == route.flight))
        else {
            eprintln!(
                "{}'s Gummi route is not on the world map: the map has no route object of flight {}.",
                made.name, route.flight
            );
            continue;
        };
        let a = &actors[source];
        let copy = Actor {
            live_sounds: Vec::new(),
            kind: Kind::Gumi(number),
            model: a.model.clone(),
            motions: a.motions.clone(),
            triggers: a.triggers.clone(),
            ranges: a.ranges.clone(),
            push: a.push.clone(),
            weight: a.weight,
            position: [route.at[0] as f32, a.position[1], route.at[1] as f32],
            yaw: a.yaw,
            motion: a.motion,
            time: 0.,
            drawn: true,
            tint: [1.; 4],
            shapes: a.shapes.clone(),
            reacts: false,
            pax: a.pax.clone(),
            hidden_parts: 0,
            clock: None,
            held: [None; 3],
            episode_effect: None,
            applied: (0, 0),
            blend: 0.,
        };
        actors.push(copy);
        if !cursor_fixed && from.is_some_and(|f| f.index == made.index) {
            actors[cursor].position[0] = route.at[0] as f32;
            actors[cursor].position[2] = route.at[1] as f32 - REACH * 0.5;
        }
    }
}

/// The places a landing on `made` offers: its landing spots whose rooms
/// the mods of this run bring, a world point's only once Sora has been in
/// its room. With none of them open, the world's first room.
pub(super) fn landings(src: &AreaSource, made: &data::worlds::Made) -> Vec<data::worlds::Landing> {
    let open = open_landings(src, made);
    if open.is_empty()
        && let Some(first) = first_landing(src, made)
    {
        return vec![first];
    }
    open
}

/// The landing spots of `made` the menu offers as boxes: those whose rooms
/// the mods of this run bring, a reached one's only once Sora has been in
/// its room. None: the menu has its two rows and lands in the first room.
pub(super) fn open_landings(
    src: &AreaSource,
    made: &data::worlds::Made,
) -> Vec<data::worlds::Landing> {
    let rooms = src.rooms(made.index);
    made.map
        .iter()
        .flat_map(|m| &m.landings)
        .filter(|l| rooms.contains(&l.area))
        .filter(|l| {
            !l.reach
                || data::worlds::landing_point(made.index, l.area)
                    .is_none_or(|p| src.progress().world.point_touched(p))
        })
        .cloned()
        .collect()
}

/// A landing with no spot open yet: the world's first room at its first
/// entrance, when the mods of this run bring it and the world has a
/// landing spot at all.
pub(super) fn first_landing(
    src: &AreaSource,
    made: &data::worlds::Made,
) -> Option<data::worlds::Landing> {
    let rooms = src.rooms(made.index);
    let any = made
        .map
        .iter()
        .flat_map(|m| &m.landings)
        .any(|l| rooms.contains(&l.area));
    (any && rooms.contains(&made.first.0)).then(|| data::worlds::Landing {
        area: made.first.0,
        entrance: made.first.1,
        picture: None,
        reach: false,
    })
}

/// Words as one of the game's messages. A character the game's font does
/// not have is left out.
pub(super) fn text(words: &str) -> Vec<u8> {
    data::message_write::encode_text(words).unwrap_or_else(|_| {
        let kept: String = words
            .chars()
            .filter(|c| {
                !matches!(c, '{' | '}') && data::message_write::encode_text(&c.to_string()).is_ok()
            })
            .collect();
        data::message_write::encode_text(&kept).unwrap_or_default()
    })
}

/// Words broken into lines of at most `width` characters, `lines` at the
/// most (the landing menu's boxes do not break lines themselves).
pub(super) fn wrapped(words: &str, width: usize, lines: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    for word in words.split_whitespace() {
        match out.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => out.push(word.to_owned()),
        }
    }
    out.truncate(lines);
    out.join("\n")
}

/// How wide and tall a made symbol's picture is drawn, in the map's units.
fn drawn_size(spot: &data::worlds::MapSpot) -> [f32; 2] {
    let width = f32::from(spot.width);
    if spot.model.is_some() {
        return [width, f32::from(spot.model_tall)];
    }
    let [w, h] = spot.picture.as_ref().map_or([1, 1], |p| p.size);
    [width, width * h as f32 / w.max(1) as f32]
}

/// How far a made symbol's picture's middle is above its actor's place: it
/// stands on the cursor's level with a little of it below.
fn lift(spot: &data::worlds::MapSpot) -> f32 {
    drawn_size(spot)[1] * 0.38
}

/// Puts the made worlds' symbols among the map's actors, and the cursor
/// beside the symbol of the world it left (`from`), unless the run named
/// its place itself. `commands` are 03system's commands and what each
/// executes: a made symbol's reaction shape names the landing command (the
/// one that executes 0x9f) of one of the game's symbols, so it is offered
/// in the same words.
pub(super) fn place(
    actors: &mut Vec<Actor>,
    cursor: usize,
    src: &AreaSource,
    commands: &HashMap<u16, u16>,
    from: Option<&data::worlds::Made>,
    cursor_fixed: bool,
) {
    let level = actors[cursor].position[1];
    let lands = |id: u16| commands.get(&id) == Some(&landing::LAND_EXEC);
    let land = actors
        .iter()
        .filter(|a| matches!(a.kind, Kind::Symbol(_)))
        .flat_map(|a| &a.shapes)
        .filter(|s| s.kind == object_collision::REACTION)
        .map(|s| s.argument as u16)
        .find(|id| lands(*id))
        .or_else(|| commands.keys().copied().filter(|id| lands(*id)).min());
    for made in data::worlds::all_made() {
        let Some(spot) = &made.map else { continue };
        if landings(src, &made).is_empty() {
            eprintln!(
                "{} is not on the world map: none of its landing spots' rooms are there.",
                made.name
            );
            continue;
        }
        // A world that waits on a story flag (`data::made_story`) stands
        // on the map once the flag is set.
        if !data::made_story::world_open(made.index, &|flag| src.story_flag(flag)) {
            eprintln!(
                "{} is not on the world map yet: the story flag it waits on is not set.",
                made.name
            );
            continue;
        }
        // A world behind a Gummi route stands on the map once the route
        // has been flown to its end.
        if spot.route.is_some() && !data::made_story::is_set(&made.id, data::worlds::ROUTE_FLAG) {
            eprintln!(
                "{} is not on the world map yet: its Gummi route has not been flown.",
                made.name
            );
            continue;
        }
        let [width, _] = drawn_size(spot);
        let reach = (width * 0.75).max(REACH);
        let shape = |kind: u8, argument: i16, position: [f32; 3], radius: f32, height: f32| {
            object_collision::Entry {
                group: 0,
                parts: 0,
                argument,
                kind,
                shape: object_collision::SPHERE,
                bone: 0,
                position: position.map(|v| v as i16),
                position_height: 0,
                radius: radius as i16,
                height: height as i16,
            }
        };
        let up = -lift(spot);
        let mut shapes = vec![
            // The lock-on's target and the close-up's frame: the picture.
            // (The close-up's radius and height are in the game's own
            // symbols' measure: Twilight Town's are 4000 and 500 for a
            // model some 1900 wide.)
            shape(object_collision::TARGET, 0, [0., up, 0.], width * 0.5, 0.),
            shape(7, 0, [0., up, 0.], width * 2.1, width * 0.27),
        ];
        // The landing command, offered on the camera's side of the picture
        // as the game's symbols offer theirs (a shape's place is in the
        // model's space, which faces -Z: `landing::shape_centre`).
        if let Some(command) = land {
            shapes.push(shape(
                object_collision::REACTION,
                command as i16,
                [0., 0., reach * 0.5],
                reach,
                0.,
            ));
        }
        actors.push(Actor {
            live_sounds: Vec::new(),
            kind: Kind::Symbol(objects::SymbolEntry {
                object: OBJECT,
                world: made.index,
                group: 0,
                info: 0,
            }),
            model: None,
            motions: MotionMap::default(),
            triggers: TriggerMap::default(),
            ranges: RangeMap::default(),
            // The cursor does not fly through it.
            push: vec![shape(0, 0, [0.; 3], width * 0.3, 0.)],
            weight: 0.,
            position: [spot.at[0] as f32, level, spot.at[1] as f32],
            yaw: 0.,
            motion: 0,
            time: 0.,
            drawn: true,
            tint: [1.; 4],
            shapes,
            reacts: false,
            pax: None,
            hidden_parts: 0,
            clock: None,
            held: [None; 3],
            episode_effect: None,
            applied: (0, 0),
            blend: 0.,
        });
        if !cursor_fixed && from.is_some_and(|f| f.index == made.index) {
            actors[cursor].position[0] = spot.at[0] as f32;
            actors[cursor].position[2] = spot.at[1] as f32 - reach * 0.9;
        }
    }
}

/// The made symbols' pictures, each a card of its own under the map's root.
pub(super) fn spawn(
    commands: &mut Commands,
    wm: &WorldMap,
    root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let mut test: Option<Handle<Image>> = None;
    for (i, a) in wm.actors.iter().enumerate() {
        let Kind::Symbol(entry) = a.kind else {
            continue;
        };
        let Some(spot) = data::worlds::made(entry.world).and_then(|m| m.map) else {
            continue;
        };
        // A model of the mod's stands in the picture's place: as wide as the
        // symbol, its middle where the picture's would be, turned as its
        // recipe says.
        if let Some(model) = spot
            .model
            .as_ref()
            .and_then(|b| creator::import::read_gltf(b).ok())
            && let Some((low, high)) = creator::world::model_bounds(&model)
        {
            let wide = (high[0] - low[0]).max(high[2] - low[2]).max(1e-3);
            let scale = f32::from(spot.width) / wide;
            let holder = commands
                .spawn((
                    ChildOf(root),
                    Transform::default(),
                    Visibility::Hidden,
                    MadeSymbol {
                        actor: i,
                        lift: lift(&spot),
                        turn: Some((
                            f32::from(spot.model_turn).to_radians(),
                            f32::from(spot.model_spin),
                        )),
                    },
                ))
                .id();
            crate::imported_model::spawn(
                commands,
                &model,
                &crate::imported_model::Placement {
                    scale,
                    rotate: [0.; 3],
                    offset: std::array::from_fn(|k| -(low[k] + high[k]) * 0.5 * scale),
                },
                holder,
                None,
                meshes,
                materials,
                images,
            );
            continue;
        }
        let mut upload = |p: &data::worlds::Picture| {
            // (The colour of its see-through pixels comes from the ones
            // beside them: a soft edge takes no dark rim.)
            let p = &p.bled();
            let mut image = Image::new(
                Extent3d {
                    width: p.size[0],
                    height: p.size[1],
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                p.rgba.clone(),
                TextureFormat::Rgba8UnormSrgb,
                bevy::asset::RenderAssetUsages::default(),
            );
            image.sampler = bevy::image::ImageSampler::linear();
            images.add(image)
        };
        let picture = match &spot.picture {
            Some(p) => upload(p),
            None => test
                .get_or_insert_with(|| upload(&data::worlds::test_symbol()))
                .clone(),
        };
        let [width, height] = drawn_size(&spot);
        // Blended, so that its edges stay as soft as the picture has them,
        // and covering the glow of the sky behind it as far as it covers
        // the sky (`visual::glow::cover_alpha`): a plain blended draw would
        // take that glow over all of it.
        let mut soft = visual::area_fog::material(
            StandardMaterial {
                base_color_texture: Some(picture),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            },
            false,
        );
        soft.extension.covers_glow = true;
        commands.spawn((
            ChildOf(root),
            Mesh3d(meshes.add(Rectangle::new(width, height))),
            MeshMaterial3d(materials.add(soft)),
            Transform::default(),
            Visibility::Hidden,
            MadeSymbol {
                actor: i,
                lift: lift(&spot),
                turn: None,
            },
        ));
    }
}

/// Each made symbol's picture at its actor's place, turned to the camera.
pub(super) fn present_made(
    wm: Res<WorldMap>,
    time: Res<Time>,
    cameras: Query<&Transform, (With<MapCamera>, Without<MadeSymbol>)>,
    mut symbols: Query<(&MadeSymbol, &mut Transform, &mut Visibility)>,
) {
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    for (symbol, mut transform, mut visibility) in &mut symbols {
        let a = &wm.actors[symbol.actor];
        let p = a.position;
        let rotation = match symbol.turn {
            // (A model stands as it is turned, and turns on if it spins.)
            Some((turn, spin)) => {
                let spun = if spin > 0. {
                    time.elapsed_secs() / spin * std::f32::consts::TAU
                } else {
                    0.
                };
                Quat::from_rotation_y(turn + spun)
            }
            None => camera.rotation,
        };
        *transform =
            Transform::from_translation(present::to_scene([p[0], p[1] - symbol.lift, p[2]]))
                .with_rotation(rotation);
        let want = if a.drawn {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
}
