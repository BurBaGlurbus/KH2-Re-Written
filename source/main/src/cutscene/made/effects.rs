//! A made scene's effect tracks, played as Mythril Studio's stage plays
//! them (its `cutscene/effects.rs`): each track runs its file (one
//! element, or all of them) while the scene's frame is in its life, from
//! its first frame, placed by its channels (in its actor's bone when it is
//! attached) and tinted by its `tint` times its opacity. It is stepped by
//! whole scene frames, the effect VM seeing it from the shot's camera; when
//! its life ends, the scene ends or is skipped, it is taken away with every
//! particle of it. The element's own sound is not played (the Studio plays
//! none either). [rewrite design: the original has no made scenes]
use super::{Event, EventCamera, Made};
use crate::world_map::effects::{Effects, Start, Step, present, view};
use bevy::prelude::*;
use creator::scene::{self, Kind};
use data::object_effect::{Dpd, Pax};
use data::path_lookup::Library;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use visual::effect_draw::EffectMaterial;
use visual::effect_mesh::EffectMesh;

/// At most this many frames are caught up at once (four seconds), as the
/// Studio's stage.
const CATCH_UP: i32 = 240;

/// What a playing effect was started from: its file, element and first
/// frame. A change of any starts it again.
type From = (String, Option<u64>, i64);

struct Slot {
    fx: Effects,
    parent: Entity,
    /// The frame of its life it was stepped to.
    at: f32,
    from: From,
}

/// The scene's effect files, read before it starts, and what plays.
#[derive(Resource, Default)]
pub(in crate::cutscene) struct MadeFx {
    files: HashMap<String, Arc<Pax>>,
    common: Option<Arc<Dpd>>,
    slots: HashMap<u64, Slot>,
}

fn from_of(t: &Value) -> From {
    (
        t.get("file")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        t.get("part").and_then(Value::as_u64),
        scene::frames(t).map_or(0, |f| f[0] as i64),
    )
}

/// Reads every effect file the scene's tracks name (the ones that are not
/// switched off) and the shared pictures; one that is not there is said
/// once and left out.
pub(in crate::cutscene) fn read(library: &mut Library, doc: &Value) -> MadeFx {
    let mut out = MadeFx::default();
    for t in scene::tracks(doc)
        .iter()
        .filter(|t| scene::kind_of(t) == Some(Kind::Effect) && !scene::is_off(t))
    {
        let file = from_of(t).0;
        if file.is_empty() || out.files.contains_key(&file) {
            continue;
        }
        match data::object_effect::read_file_pax(library, &file) {
            Some(pax) => {
                out.files.insert(file, Arc::new(pax));
            }
            None => eprintln!("made scene: the effect {file} is not in the game; left out"),
        }
    }
    if !out.files.is_empty() {
        out.common = data::object_effect::read_dpd_file(library, "effect/texcommon.dpd")
            .ok()
            .map(Arc::new);
    }
    out
}

/// How many effect files were read.
pub(in crate::cutscene) fn count(fx: &MadeFx) -> usize {
    fx.files.len()
}

fn tint_of(t: &Value, opacity: f32) -> [f32; 4] {
    let tint: Vec<f32> = t
        .get("tint")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_f64)
                .map(|x| x as f32)
                .collect()
        })
        .unwrap_or_default();
    [
        tint.first().copied().unwrap_or(1.),
        tint.get(1).copied().unwrap_or(1.),
        tint.get(2).copied().unwrap_or(1.),
        tint.get(3).copied().unwrap_or(1.) * opacity,
    ]
}

/// One picture's effects, after the actors are placed (`super::present`).
#[allow(clippy::too_many_arguments)]
pub(in crate::cutscene) fn system(
    mut commands: Commands,
    made: Res<Made>,
    event: Res<Event>,
    mut s: ResMut<MadeFx>,
    camera: Query<&Transform, With<EventCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fx_materials: ResMut<Assets<EffectMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut seen: Query<&mut Visibility, With<EffectMesh>>,
) {
    let s = &mut *s;
    // The scene ended or was skipped: nothing stays behind.
    if event.finished {
        for (_, slot) in s.slots.drain() {
            commands.entity(slot.parent).despawn();
        }
        return;
    }
    let doc = &made.doc;
    let frame = made.shown;
    let live: Vec<&Value> = scene::tracks(doc)
        .iter()
        .filter(|t| scene::kind_of(t) == Some(Kind::Effect) && !scene::is_off(t))
        .filter(|t| scene::frames(t).is_some_and(|f| f[0] <= frame && frame <= f[1]))
        .collect();
    s.slots.retain(|id, slot| {
        let keep = live
            .iter()
            .any(|t| scene::id_of(t) == *id && from_of(t) == slot.from);
        if !keep {
            commands.entity(slot.parent).despawn();
        }
        keep
    });
    let eye = camera
        .single()
        .ok()
        .map(|c| (c.translation, c.translation + c.forward().as_vec3() * 100.));
    for t in live {
        let id = scene::id_of(t);
        let from = from_of(t);
        let Some(pax) = s.files.get(&from.0).cloned() else {
            continue;
        };
        let tick = frame - scene::frames(t).map_or(0., |f| f[0]);
        let world = Mat4::from_cols_array(&scene::world_at(t, frame, &made.places));
        let transform = Transform::from_matrix(world);
        let opacity = scene::sample(t, "opacity", frame)[0].clamp(0., 1.);
        let tint = tint_of(t, opacity);
        let shared = s.common.clone();
        let slot = s.slots.entry(id).or_insert_with(|| {
            let parent = commands.spawn((transform, Visibility::Visible)).id();
            let mut fx = Effects::with_common(shared);
            let mut out = Step::default();
            let indices: Vec<usize> = match from.1 {
                Some(n) => vec![n as usize],
                None => (0..pax.elements.len()).collect(),
            };
            for index in indices.into_iter().filter(|i| *i < pax.elements.len()) {
                fx.start(
                    index as u64,
                    &pax,
                    Start::Map { index },
                    |_, _| None,
                    &mut out,
                );
            }
            Slot {
                fx,
                parent,
                at: 0.,
                from: from.clone(),
            }
        });
        slot.fx.tint = (tint != [1.; 4]).then_some(tint);
        commands.entity(slot.parent).insert(transform);
        if let Some((e, target)) = eye {
            // The camera in the effect's own space, in the engine's axes.
            let inverse = world.inverse();
            let engine = |v: Vec3| [v.x, -v.y, -v.z];
            let look = view(
                engine(inverse.transform_point3(e)),
                engine(inverse.transform_point3(target)),
            );
            let mut out = Step::default();
            let steps = ((tick - slot.at).floor() as i32).clamp(0, CATCH_UP);
            for _ in 0..steps {
                slot.fx.step(&look, &mut out);
            }
            slot.at += steps as f32;
        }
        present(
            &mut commands,
            &mut slot.fx,
            Some(slot.parent),
            &mut meshes,
            &mut fx_materials,
            &mut images,
            &mut seen,
        );
    }
}
