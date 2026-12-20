//! Each party player's Sora in his seat's colours [Rewrite design, the
//! owner's party mode]: the host (seat 1) is Sora as the game draws him;
//! seats 2, 3 and 4 wear the same model with their clothes recoloured
//! (`SEAT_PALETTES`), in every game, this game's own Sora too. The clothes
//! are found in the install itself: the texels Valor, Wisdom and Master
//! Form each colour their own way (red, blue, yellow) are his outfit; what
//! they leave alike (his face, hair, eyes and skin, which every form either
//! keeps or changes the same way) keeps its own colours. A
//! seat's Sora in a Drive form wears that form's model recoloured the same
//! way. The recoloured copy is drawn over the Sora, posed bone for bone
//! from his shown bones (one skeleton), and hides him. The game has no
//! such colours; they are only a look, his moves stay his.

use super::FogMaterial;
use super::enemy_gallery::EnemyGallery;
use super::other_players::{OtherPart, OtherRoot};
use super::room_spawn::{spawn_model, spawn_skinned_model};
use super::room_state::{Game, Hud, SoraPart, SoraRoot};
use bevy::prelude::*;
use code_mods::players;
use data::model_inspection::InspectionModel;
use data::probe_source::ProbeSource;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use visual::hud;
use visual::skin::SkinPose;

/// A seat's colours (sRGB, 0..1): its clothes' main colour (where they are
/// dark or plain) and their accents' (where they are bright-coloured, as
/// Sora's yellow trims).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub name: &'static str,
    pub main: [f32; 3],
    pub accent: [f32; 3],
}

/// Each seat's palette: none for the host (Sora's own colours), then
/// green with white trims, purple with pink, orange with slate; none of
/// them a Drive form's colour (Valor red, Wisdom blue, Master yellow,
/// Final silver) [rewrite design]. The multiplayer mod's own screens use
/// the same (its `art::PALETTES`).
pub const SEAT_PALETTES: [Option<Palette>; 4] = [
    None,
    Some(Palette {
        name: "Green",
        main: [0.10, 0.58, 0.22],
        accent: [0.92, 0.92, 0.86],
    }),
    Some(Palette {
        name: "Purple",
        main: [0.50, 0.22, 0.78],
        accent: [0.98, 0.72, 0.90],
    }),
    Some(Palette {
        name: "Orange",
        main: [0.95, 0.42, 0.08],
        accent: [0.22, 0.24, 0.30],
    }),
];

/// A texel a form moves by more than this (of 255, in any channel) is
/// clothes.
const CHANGED: u8 = 15;
/// Holes in the clothes this many texels across (per 256 texels of the
/// picture's width) are filled, and as thin bits dropped.
const CLOSE: usize = 2;

/// The Drive forms whose models mark Sora's clothes: Valor, Wisdom and
/// Master Form, his outfit in their own colours. (Final Form's and Limit
/// Form's are other clothes and hair.)
const MASK_FORMS: [&str; 3] = ["P_EX100_BTLF", "P_EX100_MAGF", "P_EX100_TRIF"];

/// Which texels of a picture are clothes: those the `forms` (each the
/// same size as `base`) change from `base` and colour differently from each
/// other (a change every form makes alike, as Sora's hair's, is not the
/// outfit's colour), the mask closed (`CLOSE`) so a pattern a form paints
/// in a few strokes recolours the whole cloth.
pub fn clothes_mask(base: &[u8], forms: &[&[u8]], width: usize, height: usize) -> Vec<bool> {
    let mut mask = vec![false; width * height];
    let forms: Vec<&[u8]> = forms
        .iter()
        .copied()
        .filter(|f| f.len() == base.len())
        .collect();
    let apart = |a: &[u8; 4], b: &[u8; 4]| (0..3).any(|c| a[c].abs_diff(b[c]) > CHANGED);
    if let Some((first, rest)) = forms.split_first() {
        let texels = |p: &'_ [u8]| p.as_chunks::<4>().0.to_vec();
        let (base, first) = (texels(base), texels(first));
        let rest: Vec<Vec<[u8; 4]>> = rest.iter().map(|f| texels(f)).collect();
        for (k, m) in mask.iter_mut().enumerate() {
            let changed = apart(&base[k], &first[k]) || rest.iter().any(|f| apart(&base[k], &f[k]));
            *m = changed && rest.iter().any(|f| apart(&first[k], &f[k]));
        }
    }
    let r = (CLOSE * width / 256).max(1);
    let grown = spread(&mask, width, height, r, true);
    spread(&grown, width, height, r, false)
}

/// The mask grown (`on`) or shrunk (`!on`) by a square of half-width `r`.
fn spread(mask: &[bool], width: usize, height: usize, r: usize, on: bool) -> Vec<bool> {
    let pass = |src: &[bool], along: bool| -> Vec<bool> {
        let (n, lines) = if along {
            (width, height)
        } else {
            (height, width)
        };
        let at = |line: usize, i: usize| {
            if along {
                line * width + i
            } else {
                i * width + line
            }
        };
        let mut out = vec![!on; src.len()];
        for line in 0..lines {
            // How many texels of the window hold `on`.
            let mut count = 0;
            for i in 0..r.min(n) {
                count += usize::from(src[at(line, i)] == on);
            }
            for i in 0..n {
                if i + r < n {
                    count += usize::from(src[at(line, i + r)] == on);
                }
                if i > r {
                    count -= usize::from(src[at(line, i - r - 1)] == on);
                }
                out[at(line, i)] = if count > 0 { on } else { !on };
            }
        }
        out
    };
    pass(&pass(mask, true), false)
}

/// `palette` on the texels of `rgba` (`width` x `height`) the clothes mask
/// (`mask_width` x `mask_height`, the picture's first level) holds: each
/// texel's lightness kept, its colour the palette's (the accent where the
/// texel was bright-coloured). Returns whether any texel was recoloured.
pub fn recolor(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    mask: &[bool],
    mask_size: (usize, usize),
    palette: &Palette,
) -> bool {
    let (mw, mh) = mask_size;
    if width == 0 || height == 0 || mask.len() != mw * mh {
        return false;
    }
    let tone = |c: [f32; 3], lum: f32| -> [f32; 3] {
        c.map(|v| {
            if lum < 0.5 {
                v * (0.28 + 1.44 * lum)
            } else {
                v + (1. - v) * (lum - 0.5) * 1.6
            }
        })
    };
    let mut any = false;
    for (k, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (k % width, k / width);
        if y >= height || !mask[(y * mh / height) * mw + x * mw / width] {
            continue;
        }
        let rgb = [px[0], px[1], px[2]].map(|v| f32::from(v) / 255.);
        let lum = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
        let (hi, lo) = (
            rgb.iter().copied().fold(0., f32::max),
            rgb.iter().copied().fold(1., f32::min),
        );
        let saturation = if hi > 0. { (hi - lo) / hi } else { 0. };
        let w = ((saturation - 0.25) / 0.35).clamp(0., 1.);
        let (m, a) = (tone(palette.main, lum), tone(palette.accent, lum));
        for c in 0..3 {
            px[c] = ((m[c] * (1. - w) + a[c] * w).clamp(0., 1.) * 255.).round() as u8;
        }
        any = true;
    }
    any
}

/// Each picture's clothes mask (its first level), None where no form
/// shares its size.
type Masks = Vec<Option<(usize, usize, Vec<bool>)>>;

fn texture_masks(base: &InspectionModel, forms: &[InspectionModel]) -> Masks {
    let Some(textures) = &base.textures else {
        return Vec::new();
    };
    textures
        .images
        .iter()
        .enumerate()
        .map(|(i, image)| {
            let level = image.levels.first()?;
            let same: Vec<&[u8]> = forms
                .iter()
                .filter_map(|f| f.textures.as_ref()?.images.get(i)?.levels.first())
                .filter(|l| (l.width, l.height) == (level.width, level.height))
                .map(|l| l.pixels_rgba.as_slice())
                .collect();
            let (w, h) = (level.width as usize, level.height as usize);
            let mask = clothes_mask(&level.pixels_rgba, &same, w, h);
            (!same.is_empty() && mask.contains(&true)).then_some((w, h, mask))
        })
        .collect()
}

/// `model` with `palette` on its clothes (`masks`, made from the same
/// pictures' sizes); None when nothing could be recoloured (a form whose
/// pictures are not Sora's, as Antiform's).
fn recolored(
    mut model: InspectionModel,
    masks: &Masks,
    palette: &Palette,
) -> Option<InspectionModel> {
    let textures = Arc::get_mut(model.textures.as_mut()?)?;
    let mut any = false;
    for (image, mask) in textures.images.iter_mut().zip(masks) {
        let Some((mw, mh, mask)) = mask else { continue };
        if image
            .levels
            .first()
            .is_none_or(|l| (l.width as usize, l.height as usize) != (*mw, *mh))
        {
            continue;
        }
        for level in &mut image.levels {
            let (w, h) = (level.width as usize, level.height as usize);
            any |= recolor(&mut level.pixels_rgba, w, h, mask, (*mw, *mh), palette);
        }
    }
    any.then_some(model)
}

/// A player's face on a party gauge's ring (room_hud's `OTHER_FACE_SCALE`).
const PLAYER_FACE_ON_PARTY: f32 = 0.62;

/// What is read once a party starts: the clothes masks of Sora's model
/// and of his face, and each seat's face.
struct Read {
    masks: Arc<Masks>,
    faces: Vec<Option<hud::Sheet>>,
}

/// Each seat's Sora, read once a party starts, and the faces given to the
/// HUD.
#[derive(Resource, Default)]
pub struct PartyBodies {
    read: Option<Arc<OnceLock<Read>>>,
    /// Each seat's recoloured model for each kit it has worn (its model
    /// name), read on a worker thread when first wanted.
    models: HashMap<(u8, String), Arc<OnceLock<Option<Arc<InspectionModel>>>>>,
    /// Each seat's face as pushed into the HUD's sheets: where, and its
    /// texture (to see the HUD was made again).
    pushed: [Option<(usize, usize)>; 4],
    /// This game's own gauge's face as put in: its texture.
    own: Option<usize>,
}

/// A recoloured Sora drawn over a Sora: the seat it is, the root whose
/// bones move it, the kit model it is, and (posed on the CPU) each part's
/// vertex list.
#[derive(Component)]
pub struct Body {
    seat: u8,
    of: Entity,
    kit: String,
    skinned: bool,
    indices: Vec<Vec<u32>>,
}

/// One part of a body (posed on the CPU, or skinned).
#[derive(Component)]
pub struct BodyPart(usize);

/// A Sora part hidden under a body, shown again when it goes.
#[derive(Component)]
pub struct HiddenForBody;

fn read_model(source: &ProbeSource, name: &str) -> Option<InspectionModel> {
    let library = data::path_lookup::Library::open(source).ok()?;
    let found = library.find(&format!("obj/{name}.mdlx"))?;
    let mut models =
        data::model_inspection::read_model_at(source, found.index, found.ordinal, found.name_hash)
            .ok()?;
    (!models.is_empty()).then(|| models.remove(0))
}

/// The clothes masks of `base` (base Sora's kit model) from his Drive
/// forms' kits (`forms`), and each seat's face recoloured the same way
/// (its mask from the forms' faces).
fn read_all(source: &ProbeSource, base: &str, forms: &[String]) -> Read {
    let sora = read_model(source, base);
    let form_models: Vec<InspectionModel> =
        forms.iter().filter_map(|f| read_model(source, f)).collect();
    let masks = sora
        .as_ref()
        .map(|s| texture_masks(s, &form_models))
        .unwrap_or_default();
    let face = super::outfit::load_face(source, base);
    let form_faces: Vec<hud::Sheet> = forms
        .iter()
        .filter_map(|f| super::outfit::load_face(source, f))
        .collect();
    let face_mask = face.as_ref().map(|face| {
        let [w, h] = face.texture_size.map(|v| v as usize);
        let same: Vec<&[u8]> = form_faces
            .iter()
            .filter(|f| f.texture_size == face.texture_size)
            .map(|f| f.texture_rgba.as_slice())
            .collect();
        (w, h, clothes_mask(&face.texture_rgba, &same, w, h))
    });
    let faces = SEAT_PALETTES
        .iter()
        .enumerate()
        .map(|(seat, palette)| {
            let mut sheet = copy(face.as_ref()?);
            if let (Some(palette), Some((w, h, mask))) = (palette, &face_mask) {
                recolor(&mut sheet.texture_rgba, *w, *h, mask, (*w, *h), palette);
                let bytes =
                    face_bytes(sheet.texture_size, &sheet.texture_rgba, players::FACE_SHEET);
                players::set_face(seat as u8, Some(Arc::new(bytes)));
            }
            Some(sheet)
        })
        .collect();
    eprintln!(
        "Party Soras: clothes found in {} of Sora's pictures from {} forms; face {}.",
        masks.iter().filter(|m| m.is_some()).count(),
        form_models.len(),
        if face_mask.as_ref().is_some_and(|m| m.2.contains(&true)) {
            "recoloured"
        } else {
            "as Sora's"
        }
    );
    Read {
        masks: Arc::new(masks),
        faces,
    }
}

/// A face as `players_face` gives it: width, height, layout, 0, RGBA.
fn face_bytes(size: [u32; 2], rgba: &[u8], layout: u8) -> Vec<u8> {
    let [w, h] = size.map(|v| v.min(u32::from(u16::MAX)) as u16);
    let mut out = Vec::with_capacity(6 + rgba.len());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&[layout, 0]);
    out.extend_from_slice(rgba);
    out
}

fn copy(sheet: &hud::Sheet) -> hud::Sheet {
    hud::Sheet {
        sequence: sheet.sequence.clone(),
        texture_rgba: sheet.texture_rgba.clone(),
        texture_size: sheet.texture_size,
        texel_scale: sheet.texel_scale,
    }
}

/// Puts each seat's face among the HUD's sheets for the party gauges that
/// show other players, and this game's own seat's face on its own gauge.
pub fn faces(mut bodies: ResMut<PartyBodies>, hud: Option<ResMut<Hud>>) {
    let Some(mut hud) = hud else {
        return;
    };
    let Some(cell) = bodies.read.clone() else {
        return;
    };
    let Some(read) = cell.get() else {
        return;
    };
    if hud.is_added() {
        // A new room's HUD: none of the faces put in the last one are here
        // (a sheet's address may be taken again by another).
        bodies.pushed = [None; 4];
        bodies.own = None;
    }
    let hud = &mut *hud;
    let Some(me) = players::seat() else {
        // Out of the party: Sora's own face again where a seat's was.
        let shown = hud.sheets.get(1).map(|s| s.texture_rgba.as_ptr() as usize);
        if bodies.own.is_some()
            && shown == bodies.own
            && let Some(sora) = &read.faces[0]
        {
            hud.sheets[1] = copy(sora);
            let sequences: Vec<_> = hud.sheets.iter().map(|s| &s.sequence).collect();
            hud.gauge.face_changed(&sequences);
            hud.updated = true;
            hud.forget = true;
        }
        bodies.own = None;
        return;
    };
    let mut changed = false;
    for seat in 0..4 {
        let at = |b: &PartyBodies, hud: &Hud| {
            b.pushed[seat].filter(|&(at, texture)| {
                hud.sheets
                    .get(at)
                    .is_some_and(|s| s.texture_rgba.as_ptr() as usize == texture)
            })
        };
        if at(&bodies, hud).is_none()
            && let Some(face) = &read.faces[seat]
        {
            let sheet = copy(face);
            let texture = sheet.texture_rgba.as_ptr() as usize;
            bodies.pushed[seat] = Some((hud.sheets.len(), texture));
            hud.sheets.push(sheet);
            changed = true;
        }
    }
    let faces: [Option<(usize, f32)>; 4] =
        std::array::from_fn(|seat| bodies.pushed[seat].map(|(at, _)| (at, PLAYER_FACE_ON_PARTY)));
    if hud.seat_faces != faces {
        hud.seat_faces = faces;
        changed = true;
    }
    // This game's own gauge: its seat's face (base Sora's, recoloured, in
    // a Drive form too).
    let seat = usize::from(me);
    let own = SEAT_PALETTES[seat]
        .and(read.faces.get(seat))
        .and_then(Option::as_ref);
    let shown = hud.sheets.get(1).map(|s| s.texture_rgba.as_ptr() as usize);
    if let Some(face) = own
        && shown.is_some()
        && shown != bodies.own
    {
        let sheet = copy(face);
        bodies.own = Some(sheet.texture_rgba.as_ptr() as usize);
        hud.sheets[1] = sheet;
        let sequences: Vec<_> = hud.sheets.iter().map(|s| &s.sequence).collect();
        hud.gauge.face_changed(&sequences);
        changed = true;
    } else if bodies.own.is_some() && shown != bodies.own {
        bodies.own = None;
    }
    if changed {
        // A gauge holds its face from when it is made: the players' are
        // made again.
        for i in 0..hud.friends.len() {
            if hud.friend_players[i].is_some() {
                hud.friends[i] = None;
            }
        }
        hud.updated = true;
        // The canvas knows a sheet by its address: a sheet freed and another
        // made at the same place would keep the old picture.
        hud.forget = true;
    }
}

/// The seat of the player a game shows in `slot`, for the game at seat
/// `me` (the mod's `slot_of` turned round: the seats before `me` move up
/// one).
pub fn seat_of_slot(slot: u8, me: u8) -> u8 {
    if slot <= me {
        slot.saturating_sub(1)
    } else {
        slot
    }
}

/// The kit model a Sora shows: base Sora's (`base`) or his Drive form's,
/// named by this game's Drive tables (every game has the same).
fn kit_model(game: &Game, shown: u8) -> Option<String> {
    let drive = game.drive.as_ref();
    match drive {
        Some(d) => d.src.kit_model(shown),
        None => (shown == 0).then(|| "P_EX100".to_owned()),
    }
}

/// Draws each party player's Sora in his seat's colours over his Sora,
/// this game's own and the others', posed from the Sora's shown bones, and
/// hides the Sora under it; out of a party they go.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn present(
    mut commands: Commands,
    mut bodies: ResMut<PartyBodies>,
    mut game: ResMut<Game>,
    gallery: Option<Res<EnemyGallery>>,
    sora_roots: Query<Entity, With<SoraRoot>>,
    other_roots: Query<(Entity, &OtherRoot, Option<&SkinPose>), Without<Body>>,
    mut shown: Query<(Entity, &mut Body, Option<&mut SkinPose>)>,
    body_parts: Query<(&BodyPart, &ChildOf, &Mesh3d)>,
    mut sora_parts: Query<(Entity, &mut Visibility, Has<HiddenForBody>), With<SoraPart>>,
    mut other_parts: Query<
        (Entity, &OtherPart, &mut Visibility, Has<HiddenForBody>),
        Without<SoraPart>,
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut why: Local<String>,
) {
    let me = players::seat();
    if me.is_some()
        && bodies.read.is_none()
        && let Some(gallery) = &gallery
    {
        let base = kit_model(&game, 0).unwrap_or_else(|| "P_EX100".to_owned());
        let forms: Vec<String> = MASK_FORMS.map(String::from).to_vec();
        let cell = Arc::new(OnceLock::new());
        let (into, source) = (cell.clone(), gallery.source.clone());
        let started = std::thread::Builder::new()
            .name("party soras".into())
            .spawn(move || {
                let _ = into.set(read_all(&source, &base, &forms));
            });
        if started.is_ok() {
            bodies.read = Some(cell);
        }
    }
    let masks = bodies
        .read
        .as_ref()
        .and_then(|r| r.get())
        .map(|r| r.masks.clone());
    // The Soras that wear a recoloured body: the root, its seat, its shown
    // bones and its kit's model.
    let mut wanted: Vec<(Entity, u8, Vec<Mat4>, String)> = Vec::new();
    if let (Some(me), Some(_)) = (me, &masks) {
        if let Ok(root) = sora_roots.single()
            && SEAT_PALETTES[usize::from(me) % 4].is_some()
        {
            // The GPU-skinned body's bones, else this frame's clip frame.
            let bones = if game.pose_display.display_bones.is_empty() {
                let clip = game.poses.get(&game.sora.player.pose_key()).copied();
                clip.and_then(|c| game.clip_poses.get(c))
                    .map(|c| c.frame_bones(game.pose_display.display_frame))
                    .unwrap_or_default()
            } else {
                game.pose_display.display_bones.clone()
            };
            let shown = game.drive.as_ref().map_or(0, |d| d.shown);
            if !bones.is_empty()
                && let Some(kit) = kit_model(&game, shown)
            {
                wanted.push((root, me, bones, kit));
            }
        }
        for (root, other, pose) in &other_roots {
            let seat = seat_of_slot(other.0, me);
            if let Some(pose) = pose
                && SEAT_PALETTES[usize::from(seat) % 4].is_some()
            {
                let shown = game
                    .rivals
                    .iter()
                    .find(|r| r.slot == other.0)
                    .and_then(|r| r.own.drive.as_ref())
                    .map_or(0, |d| d.shown);
                if let Some(kit) = kit_model(&game, shown) {
                    wanted.push((root, seat, pose.matrices.clone(), kit));
                }
            }
        }
    }
    // Each wanted seat's kit read and recoloured once, on a worker thread.
    let mut ready: Vec<(Entity, u8, Vec<Mat4>, String, Arc<InspectionModel>)> = Vec::new();
    for (root, seat, bones, kit) in wanted {
        let key = (seat, kit.clone());
        if !bodies.models.contains_key(&key)
            && let (Some(gallery), Some(masks), Some(palette)) =
                (&gallery, &masks, SEAT_PALETTES[usize::from(seat) % 4])
        {
            let cell = Arc::new(OnceLock::new());
            bodies.models.insert(key.clone(), cell.clone());
            let (source, masks, name) = (gallery.source.clone(), masks.clone(), kit.clone());
            let spawned = std::thread::Builder::new()
                .name(format!("party sora {seat}"))
                .spawn(move || {
                    let model = read_model(&source, &name)
                        .and_then(|m| recolored(m, &masks, &palette))
                        .map(Arc::new);
                    let _ = cell.set(model);
                });
            if spawned.is_err()
                && let Some(cell) = bodies.models.get(&key)
            {
                let _ = cell.set(None);
            }
        }
        if let Some(model) = bodies
            .models
            .get(&key)
            .and_then(|c| c.get())
            .and_then(Clone::clone)
        {
            ready.push((root, seat, bones, kit, model));
        }
    }
    // Unattended runs log why this game's own Sora wears no colours.
    if game.unattended.autoplay.is_some() {
        let roots = sora_roots.iter().count();
        let now = match (me, &masks) {
            (None, _) => "no seat".to_owned(),
            (Some(_), None) => "reading".to_owned(),
            (Some(me), Some(_)) if SEAT_PALETTES[usize::from(me) % 4].is_none() => {
                "host colours".to_owned()
            }
            (Some(me), Some(_)) if !ready.iter().any(|w| w.1 == me) => {
                format!("not worn (roots {roots})")
            }
            _ => "worn".to_owned(),
        };
        if *why != now {
            let tick = game.tick;
            game.event(serde_json::json!({"event":"party_body_own","tick":tick,"state":now}));
            *why = now;
        }
    }
    // Bodies no longer wanted (another seat, or another kit) go.
    let mut kept = Vec::new();
    for (entity, body, _) in &shown {
        if ready
            .iter()
            .any(|w| w.0 == body.of && w.1 == body.seat && w.3 == body.kit)
        {
            kept.push(body.of);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (root, seat, bones, kit, model) in &ready {
        if kept.contains(root) {
            for (entity, body, pose) in &mut shown {
                if body.of != *root {
                    continue;
                }
                if body.skinned {
                    if let Some(mut pose) = pose
                        && pose.matrices.len() == bones.len()
                        && pose.matrices != *bones
                    {
                        pose.matrices.clone_from(bones);
                    }
                    continue;
                }
                let points = points(model, bones);
                for (part, of, mesh) in &body_parts {
                    if of.parent() != entity {
                        continue;
                    }
                    if let Some(indices) = body.indices.get(part.0) {
                        let positions = indices
                            .iter()
                            .filter_map(|&i| points.get(i as usize).map(|v| v.to_array()));
                        visual::room::set_positions(&mut meshes, &mesh.0, positions);
                    }
                }
            }
            continue;
        }
        if model.skinning.bones.len() != bones.len() {
            continue;
        }
        let rigid = model.skinning.rigid().filter(|_| visual::skin::enabled());
        let entity = commands
            .spawn((ChildOf(*root), Transform::default(), Visibility::default()))
            .id();
        let (skinned, spawned) = match rigid {
            Some(rigid) => {
                commands.entity(entity).insert(SkinPose::new(bones.clone()));
                let spawned = spawn_skinned_model(
                    &mut commands,
                    model,
                    &rigid,
                    entity,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                );
                // The Sora under it keeps casting the shadow.
                commands
                    .entity(entity)
                    .remove::<visual::actor_shadow::ShadowCaster>();
                (true, spawned)
            }
            None => {
                let spawned = spawn_model(
                    &mut commands,
                    model,
                    &points(model, bones),
                    entity,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                );
                (false, spawned)
            }
        };
        for (ordinal, part) in &spawned {
            if let Some(part) = part {
                commands.entity(*part).insert(BodyPart(*ordinal));
            }
        }
        let mut indices = vec![Vec::new(); model.parts.len()];
        for (ordinal, _) in &spawned {
            indices[*ordinal] = model.parts[*ordinal].indices.clone();
        }
        commands.entity(entity).insert(Body {
            seat: *seat,
            of: *root,
            kit: kit.clone(),
            skinned,
            indices,
        });
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"party_body","tick":tick,"seat":seat,
            "model":kit,"palette":SEAT_PALETTES[usize::from(*seat) % 4].map(|p| p.name),
            "skinned":skinned,"bones":model.skinning.bones.len()}),
        );
    }
    // The Soras under a body are hidden; those whose body went show again.
    let local = sora_roots
        .single()
        .ok()
        .is_some_and(|r| ready.iter().any(|w| w.0 == r));
    for (entity, mut visibility, hidden) in &mut sora_parts {
        hide(&mut commands, entity, &mut visibility, hidden, local);
    }
    let slots: Vec<u8> = other_roots
        .iter()
        .filter(|(r, ..)| ready.iter().any(|w| w.0 == *r))
        .map(|(_, o, _)| o.0)
        .collect();
    for (entity, part, mut visibility, hidden) in &mut other_parts {
        hide(
            &mut commands,
            entity,
            &mut visibility,
            hidden,
            slots.contains(&part.0),
        );
    }
}

/// The model's vertices posed by `bones`, for a body not skinned on the
/// GPU.
fn points(model: &InspectionModel, bones: &[Mat4]) -> Vec<Vec3> {
    let m: Vec<[[f32; 4]; 4]> = bones.iter().map(Mat4::to_cols_array_2d).collect();
    model
        .skinning
        .positions_with(&m)
        .map(|p| p.into_iter().map(Vec3::from_array).collect())
        .unwrap_or_default()
}

fn hide(
    commands: &mut Commands,
    part: Entity,
    visibility: &mut Visibility,
    hidden: bool,
    under: bool,
) {
    if under {
        if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
        if !hidden {
            commands.entity(part).insert(HiddenForBody);
        }
    } else if hidden {
        *visibility = Visibility::Inherited;
        commands.entity(part).remove::<HiddenForBody>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texels two forms colour differently are the clothes; a
    /// one-texel hole in them is filled; texels both change alike (hair)
    /// and untouched texels keep their colour, clothes take the
    /// palette's.
    #[test]
    fn clothes_from_forms_recoloured() {
        let (w, h) = (16, 16);
        let base = vec![20u8; w * h * 4];
        let (mut form, mut other) = (base.clone(), base.clone());
        for y in 0..8 {
            for x in 0..16 {
                if (x, y) != (5, 3) {
                    form[(y * w + x) * 4] = 200;
                    other[(y * w + x) * 4 + 2] = 200;
                }
            }
        }
        // Both forms change the bottom rows alike.
        for k in 14 * w..16 * w {
            form[k * 4 + 1] = 90;
            other[k * 4 + 1] = 90;
        }
        let mask = clothes_mask(&base, &[&form, &other], w, h);
        assert!(mask[3 * w + 5], "the hole is filled");
        assert!(mask[2 * w + 2] && !mask[12 * w + 2] && !mask[15 * w + 2]);
        let mut rgba = base.clone();
        let green = SEAT_PALETTES[1].unwrap();
        assert!(recolor(&mut rgba, w, h, &mask, (w, h), &green));
        let at = |x: usize, y: usize| &rgba[(y * w + x) * 4..(y * w + x) * 4 + 3];
        assert_eq!(at(2, 12), [20, 20, 20]);
        let cloth = at(2, 2);
        assert!(cloth[1] > cloth[0] && cloth[1] > cloth[2], "{cloth:?}");
        // A smaller level follows the first level's mask.
        let mut small = vec![20u8; 4 * 4 * 4];
        recolor(&mut small, 4, 4, &mask, (w, h), &green);
        assert!(small[1] > small[0] && small[(3 * 4) * 4] == 20);
    }

    /// The three palettes differ from each other.
    #[test]
    fn palettes_differ() {
        let p: Vec<Palette> = SEAT_PALETTES.iter().flatten().copied().collect();
        assert_eq!(p.len(), 3);
        for (i, a) in p.iter().enumerate() {
            for b in &p[i + 1..] {
                let d: f32 = (0..3).map(|c| (a.main[c] - b.main[c]).abs()).sum();
                assert!(d > 0.5, "{} and {}", a.name, b.name);
            }
        }
    }
}
