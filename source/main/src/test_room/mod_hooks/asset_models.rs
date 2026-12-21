//! A code mod's own models (`model_asset`, host API 1.14): read from the
//! bytes of a file in the mod's `assets/` folder, a glTF as made content's
//! models are (`creator::import`, `crate::imported_model`) or the game's own
//! model format with the motion set beside it. And the mod's textures put
//! on the models it shows (`model_texture`, `model_asset_texture`).
//! [rewrite design: the original has no mods]

use super::{ModHooks, ModModels, ModelRead, MotionRead};
use bevy::prelude::*;
use code_mods::frame as f;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use visual::area_fog::FogMaterial;

/// A posed glTF model: what tells the pose from another (clip, tick) and
/// each part's vertices.
pub(super) type Posed = ((u32, u32), Vec<Vec<[f32; 3]>>);

/// A mod's glTF model as read, and its bounds as drawn with the identity
/// transform (game units).
pub(super) struct GltfRead {
    pub model: creator::import::Imported,
    pub bounds: [f32; 6],
    /// Host API 1.19 (`model_asset_clip`): the file's own animations, for
    /// a file that has any.
    pub actor: Option<creator::scene::glb::GlbActor>,
}

impl GltfRead {
    /// Each of its clips' length in ticks (60 a second).
    pub fn clip_ticks(&self) -> Vec<u32> {
        let Some(actor) = self.actor.as_ref() else {
            return Vec::new();
        };
        (0..)
            .map_while(|i| actor.length(i))
            .map(|t| t.max(1.) as u32)
            .collect()
    }

    /// The parts' vertices (game units) with clip `motion.slot` at its
    /// time, and what tells this pose from another (clip, tick); the rest
    /// pose for a clip the file has not.
    pub fn posed(&self, motion: f::ModelMotion) -> Option<Posed> {
        let actor = self.actor.as_ref()?;
        let clip = motion.slot as usize;
        let (sign, layers) = match actor.length(clip) {
            Some(length) => {
                let tick = if motion.looped {
                    motion.time.rem_euclid(length.max(1.))
                } else {
                    motion.time.clamp(0., length)
                }
                .round();
                ((motion.slot, tick as u32), vec![(clip, tick, 1.)])
            }
            None => ((u32::MAX, 0), Vec::new()),
        };
        Some((sign, actor.posed(&actor.bones(&layers))))
    }
}

/// One glTF unit (a metre) in game units, as made content's models are
/// placed (`imported_model::Placement`'s own scale).
pub(super) const GLTF_SCALE: f32 = 100.;

/// The most triangles of a mod's glTF model.
const GLTF_TRIANGLES: usize = 200_000;

fn read_gltf(bytes: &[u8]) -> Result<GltfRead, String> {
    let model = creator::import::read_gltf(bytes)?;
    let triangles = model.triangles();
    if triangles == 0 {
        return Err("it has no triangles".into());
    }
    if triangles > GLTF_TRIANGLES {
        return Err(format!(
            "it has {triangles} triangles; a mod's model has at most {GLTF_TRIANGLES}"
        ));
    }
    let (lo, hi) = model.bounds();
    let s = GLTF_SCALE;
    let actor = (!model.clips.is_empty()).then(|| creator::scene::glb::GlbActor::of(model.clone()));
    Ok(GltfRead {
        actor,
        model,
        bounds: [
            lo[0] * s,
            lo[1] * s,
            lo[2] * s,
            hi[0] * s,
            hi[1] * s,
            hi[2] * s,
        ],
    })
}

/// A model in the game's own format from its file's bytes (an `.mdlx`:
/// the archive's model and its textures), in its bind pose.
fn read_mdlx(bytes: &[u8]) -> ModelRead {
    let table = data::bar::read_bar(bytes).ok()?;
    let slice = |kind: u16| {
        let e = table
            .entries
            .iter()
            .find(|e| e.entry_type == kind && e.size > 0)?;
        let at = e.offset as usize;
        Some((bytes.get(at..at + e.size as usize)?, at))
    };
    let (payload, _) = slice(4)?;
    let bank = slice(7).map(|(b, at)| (b, at, 0));
    let mut model = data::model_inspection::model_from_payload(payload, bank, &[]).ok()?;
    model.merge_parts_by_texture();
    super::posed(model)
}

/// Slot `motion` of the motion set `set` (an `.mset`'s bytes) on the model
/// of `model`'s bytes.
fn read_motion(model: &[u8], set: &[u8], motion: &str) -> MotionRead {
    let slot: usize = motion.parse().ok()?;
    let model = read_mdlx(model)?;
    let table = data::bar::read_bar(set).ok()?;
    let entry = table
        .entries
        .get(slot)
        .filter(|e| e.offset > 0 && e.size > 0)?;
    let anb = set.get(entry.offset as usize..entry.offset as usize + entry.size as usize)?;
    let sel = data::motion::read_anb(anb, slot).ok()?;
    super::motion_frames(&model, &sel)
}

/// The mod a model's name is of (`f::asset_model_key`'s first part).
fn owner_of(key: &str) -> &str {
    key.split('/').next().unwrap_or(key)
}

impl ModModels {
    /// One of a mod's own models to read (`model_asset`), on a worker
    /// thread as the game's are.
    pub(super) fn add_asset(&mut self, slot: usize, asset: f::ModelAsset) {
        if self.assets.contains_key(&asset.key) {
            return;
        }
        // Another mod has started in this slot (a reload): the models of
        // the one before it go.
        if self
            .assets
            .iter()
            .any(|(k, (s, _))| *s == slot && owner_of(k) != owner_of(&asset.key))
        {
            self.drop_assets(slot);
        }
        let key = asset.key.clone();
        let bytes = asset.bytes.clone();
        let spawned = match asset.kind {
            f::ModelKind::Mdlx => {
                let cell = Arc::new(OnceLock::new());
                self.reads.insert(key.clone(), cell.clone());
                let named = key.clone();
                std::thread::Builder::new()
                    .name("mod model asset".into())
                    .spawn(move || {
                        let read = read_mdlx(&bytes);
                        match &read {
                            Some(m) => eprintln!(
                                "Code mods: a mod's model {named} read ({} vertices, bounds {:?}).",
                                m.posed.pose.len(),
                                m.bounds
                            ),
                            None => eprintln!(
                                "Code mods: a mod's model {named} is not a model the game can read."
                            ),
                        }
                        let _ = cell.set(read);
                    })
                    .is_ok()
            }
            f::ModelKind::Gltf => {
                let cell = Arc::new(OnceLock::new());
                self.gltf.insert(key.clone(), cell.clone());
                let named = key.clone();
                std::thread::Builder::new()
                    .name("mod model asset".into())
                    .spawn(move || {
                        let read = match read_gltf(&bytes) {
                            Ok(m) => {
                                eprintln!(
                                    "Code mods: a mod's glTF model {named} read ({} triangles, bounds {:?}).",
                                    m.model.triangles(),
                                    m.bounds
                                );
                                Some(Arc::new(m))
                            }
                            Err(why) => {
                                eprintln!(
                                    "Code mods: a mod's glTF model {named} cannot be read: {why}."
                                );
                                None
                            }
                        };
                        let _ = cell.set(read);
                    })
                    .is_ok()
            }
        };
        if !spawned {
            if let Some(cell) = self.reads.get(&key) {
                let _ = cell.set(None);
            }
            if let Some(cell) = self.gltf.get(&key) {
                let _ = cell.set(None);
            }
        }
        self.assets.insert(key, (slot, asset));
    }

    /// Starts reading motion `motion` of a mod's own model once, from the
    /// motion set that came with it.
    pub(super) fn want_asset_motion(&mut self, name: &str, motion: &str) {
        let key = (name.to_owned(), motion.to_owned());
        if self.motions.contains_key(&key) {
            return;
        }
        let Some((_, asset)) = self.assets.get(name) else {
            return;
        };
        let cell = Arc::new(OnceLock::new());
        self.motions.insert(key.clone(), cell.clone());
        let (model, set) = (asset.bytes.clone(), asset.motions.clone());
        let (named, motion) = (name.to_owned(), motion.to_owned());
        let spawned = std::thread::Builder::new()
            .name("mod model asset motion".into())
            .spawn(move || {
                let read = set.and_then(|set| read_motion(&model, &set, &motion));
                match &read {
                    Some(m) => eprintln!(
                        "Code mods: motion {motion} of a mod's model {named} read ({} ticks).",
                        m.frames.len()
                    ),
                    None => eprintln!("Code mods: a mod's model {named} has no motion {motion}."),
                }
                let _ = cell.set(read);
            });
        if spawned.is_err()
            && let Some(cell) = self.motions.get(&key)
        {
            let _ = cell.set(None);
        }
    }

    /// The mod in `slot` is off: its own models are let go (their drawn
    /// copies go with `gone_holders`).
    pub(super) fn drop_assets(&mut self, slot: usize) {
        if !self.assets.values().any(|(s, _)| *s == slot) {
            return;
        }
        let gone: Vec<String> = self
            .assets
            .iter()
            .filter(|(_, (s, _))| *s == slot)
            .map(|(k, _)| k.clone())
            .collect();
        for key in &gone {
            self.assets.remove(key);
            self.reads.remove(key);
            self.gltf.remove(key);
        }
        self.motions.retain(|(name, _), _| !gone.contains(name));
        self.gone.extend(gone);
        // The snapshot's lists are made again.
        self.counted = usize::MAX;
        self.motions_counted = usize::MAX;
    }
}

/// What `model_textures` keeps of one drawn model: its textures' places
/// (the materials that draw with each of the model's own textures, in the
/// order its parts first use them, and that texture), and what each place
/// shows now.
#[derive(Default)]
pub struct Skinned {
    places: Vec<(Vec<Handle<FogMaterial>>, Handle<Image>)>,
    shown: Vec<AssetId<Image>>,
}

/// The mods' textures on the models they show (`model_texture`,
/// `model_asset_texture`): each drawn copy's materials of the named place
/// draw with the mod's texture until the mod takes it off, turns off or
/// deletes the texture, when the model's own comes back. A copy's
/// materials are its own, so no other model changes.
pub fn model_textures(
    hooks: Res<ModHooks>,
    children: Query<&Children>,
    parts: Query<&MeshMaterial3d<FogMaterial>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut kept: Local<HashMap<Entity, Skinned>>,
) {
    let m = &hooks.models;
    if hooks.model_textures.is_empty() && kept.is_empty() {
        return;
    }
    kept.retain(|e, _| m.holders.values().any(|h| h == e));
    for ((slot, name, _, _), &holder) in &m.holders {
        let wanted = |place: usize| {
            hooks
                .model_textures
                .iter()
                .find(|(s, n, i, _)| s == slot && n == name && *i as usize == place)
                .and_then(|(_, _, _, texture)| hooks.texture_handles.get(&(*slot, *texture)))
        };
        let asked = hooks
            .model_textures
            .iter()
            .any(|(s, n, ..)| s == slot && n == name);
        if !asked && !kept.contains_key(&holder) {
            continue;
        }
        let skin = kept.entry(holder).or_default();
        if skin.places.is_empty() {
            // Its parts are there the frame after it is made.
            for part in children.iter_descendants(holder) {
                let Ok(material) = parts.get(part) else {
                    continue;
                };
                // (A part with no texture of its own has no place: it has
                // no texture coordinates to draw one with.)
                let Some(own) = materials
                    .get(&material.0)
                    .and_then(|m| m.base.base_color_texture.clone())
                else {
                    continue;
                };
                match skin.places.iter_mut().find(|(_, t)| *t == own) {
                    Some((list, _)) => {
                        if !list.contains(&material.0) {
                            list.push(material.0.clone());
                        }
                    }
                    None => skin.places.push((vec![material.0.clone()], own)),
                }
            }
            skin.shown = skin.places.iter().map(|(_, t)| t.id()).collect();
        }
        for (place, (list, own)) in skin.places.iter().enumerate() {
            let want = wanted(place).unwrap_or(own);
            if skin.shown[place] == want.id() {
                continue;
            }
            for handle in list {
                if let Some(mut material) = materials.get_mut(handle) {
                    material.base.base_color_texture = Some(want.clone());
                }
            }
            skin.shown[place] = want.id();
        }
    }
}
