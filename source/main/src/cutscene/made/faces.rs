//! A made scene's 2D faces, played from its frame: each texture node of an
//! actor's model shows what `creator::scene::node_at` says (its face clips,
//! else its idle animation), and each page whose nodes changed is drawn
//! whole and put on the page's materials. The same painter draws Mythril
//! Studio's stage, so a face looks the same in the editor and in the game.
//! [rewrite design: the original paints its face nodes in place
//! (`texa`, `test_room::face_animation`)]
use crate::test_room::FogMaterial;
use bevy::prelude::*;
use data::model_inspection::InspectionModel;
use data::model_inspection_textures::{InspectionTextures, TextureMode};
use serde_json::Value;
use std::sync::{Arc, Weak};

/// One texture page of an actor's model that has animated nodes.
pub struct Page {
    environment: usize,
    /// The nodes (places in the set's `play`).
    nodes: Vec<usize>,
    materials: Vec<Handle<FogMaterial>>,
    shown: Option<Vec<Option<u16>>>,
}

/// An actor's face pages.
#[derive(Default)]
pub struct Player {
    pub pages: Vec<Page>,
    pub made: bool,
}

/// The pages of `m`, from its spawned parts (ordinal, material).
pub fn player(m: &InspectionModel, parts: &[(usize, Handle<FogMaterial>)]) -> Player {
    let mut out = Player {
        pages: Vec::new(),
        made: true,
    };
    let Some(set) = &m.textures else {
        return out;
    };
    let Some(routes) = m.texture_routes.first() else {
        return out;
    };
    for (ordinal, material) in parts {
        let Some(route) = routes.parts.get(*ordinal) else {
            continue;
        };
        let env = route.environment_ordinal;
        if !set.play.iter().any(|p| p.patch.environment == env) {
            continue;
        }
        match out.pages.iter_mut().find(|p| p.environment == env) {
            Some(p) => {
                if !p.materials.contains(material) {
                    p.materials.push(material.clone());
                }
            }
            None => out.pages.push(Page {
                environment: env,
                nodes: (0..set.play.len())
                    .filter(|i| set.play[*i].patch.environment == env)
                    .collect(),
                materials: vec![material.clone()],
                shown: None,
            }),
        }
    }
    out
}

/// A page's picture in a state: its set, page, each node's image, the
/// picture and whether it has holes.
type Picture = (
    Weak<InspectionTextures>,
    usize,
    Vec<Option<u16>>,
    Handle<Image>,
    bool,
);

/// Pictures of pages in a state, shared by every actor of the same model.
#[derive(Default)]
pub struct Pictures(Vec<Picture>);

const MOST: usize = 96;

impl Pictures {
    fn get(
        &mut self,
        set: &Arc<InspectionTextures>,
        page: &Page,
        state: &[Option<u16>],
        images: &mut Assets<Image>,
    ) -> Option<(Handle<Image>, bool)> {
        self.0.retain(|(s, ..)| s.strong_count() > 0);
        if state.iter().all(Option::is_none) {
            let i = set
                .bind_hd_or_original(page.environment)
                .ok()?
                .image_index?;
            return Some((crate::test_room::model_texture(set, i, images), false));
        }
        if let Some((.., h, holes)) = self.0.iter().find(|(s, env, st, ..)| {
            *env == page.environment
                && st.as_slice() == state
                && s.upgrade().is_some_and(|s| Arc::ptr_eq(&s, set))
        }) {
            return Some((h.clone(), *holes));
        }
        let (w, h, rgba, holes) = picture(set, page.environment, &page.nodes, state)?;
        let handle = visual::room::static_rgba_image(w, h, rgba, images);
        if self.0.len() >= MOST {
            self.0.remove(0);
        }
        self.0.push((
            Arc::downgrade(set),
            page.environment,
            state.to_vec(),
            handle.clone(),
            holes,
        ));
        Some((handle, holes))
    }
}

/// Whether a rectangle of a page has a pixel under half alpha.
fn holes(rgba: &[u8], texture_width: u32, rect: [u32; 4]) -> bool {
    let [x, y, width, height] = rect;
    (0..height).any(|row| {
        let from = (((y + row) * texture_width + x) * 4) as usize;
        rgba.get(from..from + (width * 4) as usize)
            .is_some_and(|line| line.as_chunks::<4>().0.iter().any(|p| p[3] < 0x80))
    })
}

/// The page of `environment` with each node's image on it, as the game's
/// `face_animation::picture` makes it: the remaster's strips at one
/// multiple over its page, else the original page with the original
/// images. Its size, pixels and whether a node's image has holes.
fn picture(
    set: &InspectionTextures,
    environment: usize,
    nodes: &[usize],
    state: &[Option<u16>],
) -> Option<(u32, u32, Vec<u8>, bool)> {
    let original = set
        .bind(environment, TextureMode::OriginalIndexed)
        .ok()?
        .image_index?;
    let original = &set.images[original].levels[0];
    let strips: Vec<Option<(u32, usize)>> = nodes.iter().map(|n| set.play[*n].strip).collect();
    let k = strips
        .first()
        .copied()
        .flatten()
        .map(|(k, _)| k)
        .filter(|k| strips.iter().all(|s| s.is_some_and(|(sk, _)| sk == *k)));
    let Some(k) = k else {
        let mut rgba = original.pixels_rgba.clone();
        let mut open = false;
        for (node, image) in nodes.iter().zip(state) {
            if let Some(image) = image {
                let play = &set.play[*node];
                let p = &play.patch;
                p.paint(&mut rgba, original.width, *image, &play.clut_rgba);
                open |= holes(&rgba, original.width, [p.x, p.y, p.width, p.height]);
            }
        }
        return Some((original.width, original.height, rgba, open));
    };
    let (width, height) = (original.width * k, original.height * k);
    let page = set
        .bind_hd_or_original(environment)
        .ok()
        .and_then(|b| b.image_index)
        .map(|i| &set.images[i].levels[0])
        .filter(|page| page.width == width && page.height == height);
    let mut rgba = match page {
        Some(page) => page.pixels_rgba.clone(),
        None => {
            let mut rgba = vec![0u8; (width * height * 4) as usize];
            for y in 0..height {
                for x in 0..width {
                    let from = (((y / k) * original.width + x / k) * 4) as usize;
                    let to = ((y * width + x) * 4) as usize;
                    if let (Some(s), Some(d)) = (
                        original.pixels_rgba.get(from..from + 4),
                        rgba.get_mut(to..to + 4),
                    ) {
                        d.copy_from_slice(s);
                    }
                }
            }
            rgba
        }
    };
    let mut open = false;
    for ((node, image), strip) in nodes.iter().zip(state).zip(&strips) {
        let (Some(image), Some((_, strip))) = (image, strip) else {
            continue;
        };
        let p = &set.play[*node].patch;
        let strip = &set.images[*strip].levels[0];
        p.paint_strip(
            &mut rgba,
            width,
            *image,
            &strip.pixels_rgba,
            (strip.width, strip.height),
            k,
        );
        open |= holes(&rgba, width, [p.x * k, p.y * k, p.width * k, p.height * k]);
    }
    Some((width, height, rgba, open))
}

/// An actor's faces at `frame` of its track `t`: each page whose state
/// changed gets its picture on its materials. Whether one changed.
pub fn show(
    player: &mut Player,
    set: &Arc<InspectionTextures>,
    t: &Value,
    frame: f32,
    pictures: &mut Pictures,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> bool {
    let mut changed = false;
    for page in &mut player.pages {
        let state: Vec<Option<u16>> = page
            .nodes
            .iter()
            .map(|n| ::creator::scene::node_at(set, *n, t, frame))
            .collect();
        if page.shown.as_ref() == Some(&state) {
            continue;
        }
        let Some((handle, holes)) = pictures.get(set, page, &state, images) else {
            continue;
        };
        for material in &page.materials {
            if let Some(mut m) = materials.get_mut(material) {
                m.base.base_color_texture = Some(handle.clone());
                if holes && matches!(m.base.alpha_mode, AlphaMode::Opaque) {
                    m.base.alpha_mode = AlphaMode::Mask(0.5);
                }
            }
        }
        page.shown = Some(state);
        changed = true;
    }
    changed
}
