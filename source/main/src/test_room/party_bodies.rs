//! Another body for a party player: Riku, Kairi or Roxas moved by Sora's
//! own motions [Rewrite design, the owner's party mode]. Sora's skeleton
//! drives the other: each of the body's bones follows the Sora bones nearest
//! it when both stand in their bind poses (the nearest almost alone; a skirt
//! between his legs follows both), the body first scaled to Sora's height
//! so the two line up, and drawn at Sora's size so his Keyblade sits
//! in its hand. Each bone then keeps its own length from its parent and is
//! turned to point where it went, so a limb whose joints sit apart from
//! Sora's (Kairi's shoulders are higher) bends with his and never
//! stretches. The game has no such retarget; the body is only a look,
//! Sora's moves and attacks stay his.

use super::FogMaterial;
use super::enemy_gallery::EnemyGallery;
use super::other_players::{OtherPart, OtherRoot};
use super::room_spawn::{spawn_model, spawn_skinned_model};
use super::room_state::{Game, Hud, SoraPart, SoraRoot};
use bevy::prelude::*;
use code_mods::players;
use data::model_inspection::InspectionModel;
use data::probe_source::ProbeSource;
use std::sync::{Arc, OnceLock};
use visual::hud;
use visual::skin::SkinPose;

/// The body each party seat wears (seat 0, the host, stays Sora): Riku's
/// field model, Kairi's (her pink dress, as in her worlds), Roxas's.
pub const SEAT_BODIES: [Option<&str>; 4] =
    [None, Some("P_EH000"), Some("N_EX560"), Some("P_EX110")];

/// A body and how Sora's bones move it.
pub struct BodyMap {
    pub model: Arc<InspectionModel>,
    /// For each of the body's bones, the Sora bones it follows and how
    /// much.
    pick: Vec<Vec<(usize, f32)>>,
    /// The body's bind matrices, scaled to Sora's height.
    bind: Vec<Mat4>,
    /// The inverse of Sora's bind matrices.
    sora_unbind: Vec<Mat4>,
    /// Each of the body's bones' parent (before it), and its longest child.
    parent: Vec<Option<usize>>,
    child: Vec<Option<usize>>,
    /// The body's height over Sora's.
    pub scale: f32,
}

fn binds(model: &InspectionModel) -> Option<Vec<Mat4>> {
    let pose = model.poses.first()?;
    let m: Vec<Mat4> = pose
        .matrix_bits
        .iter()
        .map(|w| Mat4::from_cols_array(&w.map(f32::from_bits)))
        .collect();
    (m.len() == model.skinning.bones.len() && !m.is_empty()).then_some(m)
}

/// The turn in a bone's move, its scale taken out.
fn rotation(m: &Mat4) -> Quat {
    let x = m.x_axis.truncate().normalize_or(Vec3::X);
    let y = (m.y_axis.truncate() - x * x.dot(m.y_axis.truncate())).normalize_or(Vec3::Y);
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).normalize()
}

fn height(model: &InspectionModel) -> Option<f32> {
    let pose = model.poses.first()?;
    let top = pose
        .position_bits
        .iter()
        .map(|p| f32::from_bits(p[1]))
        .fold(f32::MIN, f32::max);
    (top.is_finite() && top > 1.).then_some(top)
}

impl BodyMap {
    /// The map of `body` onto `sora`'s skeleton; None when either has no
    /// bind pose.
    pub fn new(sora: &InspectionModel, body: Arc<InspectionModel>) -> Option<Self> {
        let sora_bind = binds(sora)?;
        let body_bind = binds(&body)?;
        let scale = height(&body)? / height(sora)?;
        let fit = Mat4::from_scale(Vec3::splat(1. / scale));
        let bind: Vec<Mat4> = body_bind.iter().map(|m| fit * *m).collect();
        let pick = pick_bones(
            &sora_bind
                .iter()
                .map(|m| m.w_axis.truncate())
                .collect::<Vec<_>>(),
            &bind.iter().map(|m| m.w_axis.truncate()).collect::<Vec<_>>(),
        );
        let parent: Vec<Option<usize>> = body
            .skinning
            .bones
            .iter()
            .enumerate()
            .map(|(k, b)| usize::try_from(b.header_i32[1]).ok().filter(|&p| p < k))
            .collect();
        let mut child: Vec<Option<(usize, f32)>> = vec![None; bind.len()];
        for (k, p) in parent.iter().enumerate() {
            if let Some(p) = *p {
                let length = (bind[k].w_axis - bind[p].w_axis).truncate().length();
                if child[p].is_none_or(|(_, l)| length > l) {
                    child[p] = Some((k, length));
                }
            }
        }
        Some(Self {
            model: body,
            pick,
            bind,
            sora_unbind: sora_bind.iter().map(|m| m.inverse()).collect(),
            parent,
            child: child.into_iter().map(|c| c.map(|(k, _)| k)).collect(),
            scale,
        })
    }

    /// The body's bone matrices for Sora's `bones` (one a Sora bone), at
    /// Sora's height.
    pub fn bones(&self, sora: &[Mat4]) -> Vec<Mat4> {
        // How each Sora bone moved from his bind pose.
        let moved: Vec<Mat4> = sora
            .iter()
            .zip(&self.sora_unbind)
            .map(|(posed, unbind)| *posed * *unbind)
            .collect();
        // Where each body joint is carried, and how it is turned: the
        // followed Sora bones' moves, mixed by their shares.
        let (carried, turned): (Vec<Vec3>, Vec<Quat>) = self
            .pick
            .iter()
            .zip(&self.bind)
            .map(|(pick, bind)| {
                let at = bind.w_axis.truncate();
                let mut sum = Vec3::ZERO;
                let mut turn = Vec4::ZERO;
                let mut weight = 0.;
                for &(j, w) in pick {
                    let Some(m) = moved.get(j) else { continue };
                    sum += m.transform_point3(at) * w;
                    let q = Vec4::from(rotation(m));
                    turn += if turn.dot(q) < 0. { -q } else { q } * w;
                    weight += w;
                }
                if weight > 0. && turn.length_squared() > 1e-12 {
                    (sum / weight, Quat::from_vec4(turn.normalize()))
                } else {
                    (at, Quat::IDENTITY)
                }
            })
            .unzip();
        // Each joint at its own distance from its parent, toward where it
        // was carried.
        let mut placed = carried.clone();
        for (k, parent) in self.parent.iter().enumerate() {
            let Some(p) = *parent else { continue };
            let offset = (self.bind[k].w_axis - self.bind[p].w_axis).truncate();
            let toward = carried[k] - placed[p];
            placed[k] = if toward.length() > 1e-4 {
                placed[p] + toward.normalize() * offset.length()
            } else {
                placed[p] + turned[k] * offset
            };
        }
        // Each bone turned on to point at its longest child where it went.
        self.bind
            .iter()
            .enumerate()
            .map(|(k, bind)| {
                let mut turn = turned[k];
                if let Some(c) = self.child[k] {
                    let from = turn * (self.bind[c].w_axis - bind.w_axis).truncate();
                    let to = placed[c] - placed[k];
                    if from.length() > 1e-4 && to.length() > 1e-4 {
                        turn = Quat::from_rotation_arc(from.normalize(), to.normalize()) * turn;
                    }
                }
                Mat4::from_translation(placed[k])
                    * Mat4::from_quat(turn)
                    * Mat4::from_mat3(Mat3::from_mat4(*bind))
            })
            .collect()
    }

    /// The body's vertices under [`Self::bones`], for a body not skinned on
    /// the GPU.
    pub fn points(&self, sora: &[Mat4]) -> Vec<Vec3> {
        let m: Vec<[[f32; 4]; 4]> = self
            .bones(sora)
            .iter()
            .map(Mat4::to_cols_array_2d)
            .collect();
        self.model
            .skinning
            .positions_with(&m)
            .map(|p| p.into_iter().map(Vec3::from_array).collect())
            .unwrap_or_default()
    }
}

/// The HUD face each seat's player shows, and whether it is a player's
/// face (drawn for the player's own gauge) or a party member's (Riku's,
/// for the smaller ring). Kairi has none of her own: one is made from her
/// model in Sora's face's shapes (`visual::portrait`).
const SEAT_FACES: [Option<(&str, bool)>; 4] = [
    Some(("P_EX100", true)),
    Some(("P_EH000", false)),
    None,
    Some(("P_EX110", true)),
];
/// A player's face on a party gauge's ring (room_hud's `OTHER_FACE_SCALE`),
/// and a member's on the player's own gauge.
const PLAYER_FACE_ON_PARTY: f32 = 0.62;
const MEMBER_FACE_ON_OWN: f32 = 1. / PLAYER_FACE_ON_PARTY;

/// What is read once a party starts: each seat's body and face.
struct Read {
    maps: Vec<Option<Arc<BodyMap>>>,
    faces: Vec<Option<(hud::Sheet, bool)>>,
}

/// Each seat's body, read once a party starts, and the faces given to the
/// HUD.
#[derive(Resource, Default)]
pub struct PartyBodies {
    read: Option<Arc<OnceLock<Read>>>,
    /// Each seat's face as pushed into the HUD's sheets: where, and its
    /// texture (to see the HUD was made again).
    pushed: [Option<(usize, usize)>; 4],
    /// This game's own gauge's face as put in: its texture.
    own: Option<usize>,
}

/// A body drawn over a Sora: the seat it is, the root whose bones move it,
/// and (posed on the CPU) each part's vertex list.
#[derive(Component)]
pub struct Body {
    seat: u8,
    of: Entity,
    skinned: bool,
    indices: Vec<Vec<u32>>,
    /// The Drive form colour its materials have (`form_tint`).
    tint: Vec3,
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

/// Each seat's body map (None for Sora's seat and a body that did not
/// read) and face.
fn read_all(source: &ProbeSource) -> Read {
    let sora = read_model(source, "P_EX100");
    let maps: Vec<Option<Arc<BodyMap>>> = SEAT_BODIES
        .iter()
        .map(|name| {
            let body = read_model(source, (*name)?)?;
            BodyMap::new(sora.as_ref()?, Arc::new(body)).map(Arc::new)
        })
        .collect();
    let mut faces: Vec<Option<(hud::Sheet, bool)>> = SEAT_FACES
        .iter()
        .map(|face| {
            let (model, player) = (*face)?;
            Some((super::outfit::load_face(source, model)?, player))
        })
        .collect();
    // A body with no face of its own: the player's own picture of it in
    // Sora's face sheet's places when there is one (`own_face`), else its
    // bust from its model in the shapes of Sora's face (so his face's
    // flashes play on it). The mods' own screens get it (`players_face`).
    for (seat, (face, map)) in faces.iter_mut().zip(&maps).enumerate() {
        let (None, Some(map), Some(name)) = (&face, map, SEAT_BODIES[seat]) else {
            continue;
        };
        let Some((sora, _)) = read_sora_face(source) else {
            continue;
        };
        let made = match own_face(name).and_then(|p| in_sora_places(&sora, p)) {
            Some(sheet) => Some((sheet, players::FACE_SHEET)),
            None => {
                let aspect = visual::portrait::face_aspect(&sora, MADE_FACE_GROUP);
                visual::portrait::bust(&map.model, aspect).map(|bust| {
                    let sheet = visual::portrait::in_face_shapes(&sora, bust);
                    (sheet, players::FACE_WHOLE)
                })
            }
        };
        if let Some((sheet, layout)) = made {
            let bytes = face_bytes(sheet.texture_size, &sheet.texture_rgba, layout);
            players::set_face(seat as u8, Some(Arc::new(bytes)));
            *face = Some((sheet, true));
        }
    }
    Read { maps, faces }
}

/// The folder in the mods folder where the player may put a face picture
/// for a body the game has none for, named for the body's model
/// (`N_EX560.dds` or `.png`), laid out as Sora's face sheet (his normal,
/// hurt and low-HP faces in their places) at any whole multiple of its
/// size. [rewrite design]
pub const OWN_FACES: &str = "party-faces";

/// The player's own face picture for a body (`OWN_FACES`), decoded.
fn own_face(body: &str) -> Option<data::hd_image::DecodedHdImage> {
    let dir = crate::mods::mods_dir().join(OWN_FACES);
    ["dds", "png"].iter().find_map(|ext| {
        let bytes = std::fs::read(dir.join(format!("{body}.{ext}"))).ok()?;
        match data::hd_image::decode_hd_image(&bytes, bytes.len()) {
            Ok(picture) => Some(picture),
            Err(e) => {
                eprintln!("Party face {body}.{ext} not read: {e}");
                None
            }
        }
    })
}

/// The player's own face pictures (`OWN_FACES`) given to the mods' screens
/// (`players_face`) as soon as the mods start: the party's page is shown
/// before the field reads the faces. A picture must be twice as wide as it
/// is high, as Sora's face sheet; the field checks it against the sheet.
pub fn publish_own_faces() {
    for (seat, name) in SEAT_BODIES.iter().enumerate() {
        if SEAT_FACES[seat].is_some() {
            continue;
        }
        if let Some(picture) = name.and_then(own_face)
            && picture.width == picture.height * 2
        {
            let bytes = face_bytes(
                [picture.width, picture.height],
                &picture.pixels_rgba,
                players::FACE_SHEET,
            );
            players::set_face(seat as u8, Some(Arc::new(bytes)));
        }
    }
}

/// Sora's face sheet with `picture` as its texture, when the picture is a
/// whole multiple of the sheet's own size.
fn in_sora_places(
    sora: &hud::Sheet,
    picture: data::hd_image::DecodedHdImage,
) -> Option<hud::Sheet> {
    let scale = sora.texel_scale.max(1);
    let [w, h] = sora.texture_size.map(|v| v / scale);
    let texel_scale = picture.width / w.max(1);
    (texel_scale > 0 && picture.width == w * texel_scale && picture.height == h * texel_scale)
        .then(|| hud::Sheet {
            sequence: sora.sequence.clone(),
            texture_rgba: picture.pixels_rgba,
            texture_size: [picture.width, picture.height],
            texel_scale,
        })
        .or_else(|| {
            eprintln!(
                "Party face {}x{} is not Sora's face sheet ({w}x{h}) at a whole size",
                picture.width, picture.height
            );
            None
        })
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

/// The face group a made face is sized by: Sora's normal face (the gauge's
/// `FACE[0]`).
const MADE_FACE_GROUP: usize = 3;

fn read_sora_face(source: &ProbeSource) -> Option<(hud::Sheet, bool)> {
    Some((super::outfit::load_face(source, SEAT_FACES[0]?.0)?, true))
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
/// show other players, and this game's own body's face on its own gauge
/// (back to the form's after a Drive form put its own there).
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
        // Out of the party: Sora's own face again where a body's was.
        let shown = hud.sheets.get(1).map(|s| s.texture_rgba.as_ptr() as usize);
        if bodies.own.is_some() && shown == bodies.own {
            if let Some((sora, _)) = &read.faces[0] {
                hud.sheets[1] = copy(sora);
                let sequences: Vec<_> = hud.sheets.iter().map(|s| &s.sequence).collect();
                hud.gauge.face_changed(&sequences);
                hud.updated = true;
                hud.forget = true;
            }
            hud.gauge.scale_face(1.);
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
            && let Some((face, _)) = &read.faces[seat]
        {
            let sheet = copy(face);
            let texture = sheet.texture_rgba.as_ptr() as usize;
            bodies.pushed[seat] = Some((hud.sheets.len(), texture));
            hud.sheets.push(sheet);
            changed = true;
        }
    }
    let scale = |seat: usize| match read.faces[seat] {
        Some((_, true)) => PLAYER_FACE_ON_PARTY,
        _ => 1.,
    };
    // A seat with no face at all shows Sora's.
    let faces: [Option<(usize, f32)>; 4] = std::array::from_fn(|seat| {
        let from = if read.faces[seat].is_some() { seat } else { 0 };
        bodies.pushed[from].map(|(at, _)| (at, scale(from)))
    });
    if hud.seat_faces != faces {
        hud.seat_faces = faces;
        changed = true;
    }
    // This game's own gauge: its body's face, in a Drive form too (the
    // form's face is Sora's in the form's outfit; the body keeps its own).
    let seat = usize::from(me);
    let own = (seat != 0)
        .then(|| read.faces.get(seat).and_then(Option::as_ref))
        .flatten();
    let shown = hud.sheets.get(1).map(|s| s.texture_rgba.as_ptr() as usize);
    if let Some((face, player)) = own
        && shown.is_some()
        && shown != bodies.own
    {
        let sheet = copy(face);
        bodies.own = Some(sheet.texture_rgba.as_ptr() as usize);
        hud.sheets[1] = sheet;
        let sequences: Vec<_> = hud.sheets.iter().map(|s| &s.sequence).collect();
        hud.gauge.face_changed(&sequences);
        hud.gauge
            .scale_face(if *player { 1. } else { MEMBER_FACE_ON_OWN });
        changed = true;
    } else if bodies.own.is_some() && shown != bodies.own {
        // Back to Sora's own face (out of a party), at its own size.
        bodies.own = None;
        hud.gauge.scale_face(1.);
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

/// Draws each party player's body over his Sora, this game's own and the
/// others', posed from the Sora's shown bones, and hides the Sora under
/// it; out of a party they go.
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
    part_materials: Query<(&ChildOf, &MeshMaterial3d<FogMaterial>), With<BodyPart>>,
    mut tints: Local<std::collections::HashMap<u8, Vec3>>,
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
        let cell = Arc::new(OnceLock::new());
        let (into, source) = (cell.clone(), gallery.source.clone());
        let started = std::thread::Builder::new()
            .name("party bodies".into())
            .spawn(move || {
                let _ = into.set(read_all(&source));
            });
        if started.is_ok() {
            bodies.read = Some(cell);
        }
    }
    let maps = bodies.read.as_ref().and_then(|r| r.get()).map(|r| &r.maps);
    // The Soras that wear a body: the root, its seat and its shown bones.
    let mut wanted: Vec<(Entity, u8, Vec<Mat4>, Vec3)> = Vec::new();
    // A Drive form's colour, from its kit's model against the base kit's.
    // (Base Sora's model is the same in every game: this game's stands in
    // for another player's, whose Drive state may not have built it.)
    let base = game
        .drive
        .as_ref()
        .and_then(|d| d.models.get(&0))
        .map(|m| m.0.clone());
    let mut tint_of = |drive: Option<&super::drive_room::DriveRt>| -> Vec3 {
        let Some(d) = drive.filter(|d| d.shown != 0) else {
            return Vec3::ONE;
        };
        if let Some(&tint) = tints.get(&d.shown) {
            return tint;
        }
        let base = d.models.get(&0).map(|m| &m.0).or(base.as_ref());
        match (base, d.models.get(&d.shown)) {
            (Some(base), Some(form)) => *tints
                .entry(d.shown)
                .or_insert_with(|| form_tint(base, &form.0)),
            // Not built yet: plain until it is.
            _ => Vec3::ONE,
        }
    };
    if let (Some(me), Some(maps)) = (me, maps) {
        if let Ok(root) = sora_roots.single()
            && maps.get(usize::from(me)).is_some_and(Option::is_some)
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
            if !bones.is_empty() {
                let tint = tint_of(game.drive.as_ref());
                wanted.push((root, me, bones, tint));
            }
        }
        for (root, other, pose) in &other_roots {
            let seat = seat_of_slot(other.0, me);
            if let Some(pose) = pose
                && maps.get(usize::from(seat)).is_some_and(Option::is_some)
            {
                let drive = game
                    .rivals
                    .iter()
                    .find(|r| r.slot == other.0)
                    .and_then(|r| r.own.drive.as_ref());
                wanted.push((root, seat, pose.matrices.clone(), tint_of(drive)));
            }
        }
    }
    // Unattended runs log why this game's own Sora wears no body.
    if game.unattended.autoplay.is_some() {
        let roots = sora_roots.iter().count();
        let now = match (me, maps) {
            (None, _) => "no seat".to_owned(),
            (Some(_), None) => "reading".to_owned(),
            (Some(me), Some(_)) if !wanted.iter().any(|w| w.1 == me) => {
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
    // Bodies no longer wanted (or of another seat) go.
    let mut kept = Vec::new();
    for (entity, body, _) in &shown {
        if wanted.iter().any(|w| w.0 == body.of && w.1 == body.seat) {
            kept.push(body.of);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (root, seat, bones, tint) in &wanted {
        let Some(map) = maps
            .and_then(|m| m.get(usize::from(*seat)))
            .cloned()
            .flatten()
        else {
            continue;
        };
        let posed = map.bones(bones);
        if kept.contains(root) {
            for (entity, mut body, pose) in &mut shown {
                if body.of != *root {
                    continue;
                }
                if body.tint != *tint {
                    body.tint = *tint;
                    let tick = game.tick;
                    game.event(serde_json::json!({"event":"party_body_tint","tick":tick,
                        "seat":seat,"tint":tint.to_array()}));
                    let colour = Color::srgb(tint.x, tint.y, tint.z);
                    for (of, material) in &part_materials {
                        if of.parent() == entity
                            && let Some(mut m) = materials.get_mut(&material.0)
                        {
                            m.base.base_color = colour;
                        }
                    }
                }
                if body.skinned {
                    if let Some(mut pose) = pose
                        && pose.matrices.len() == posed.len()
                    {
                        pose.matrices = posed.clone();
                    }
                    continue;
                }
                let points = map.points(bones);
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
        let model = &map.model;
        let rigid = model.skinning.rigid().filter(|_| visual::skin::enabled());
        let entity = commands
            .spawn((ChildOf(*root), Transform::default(), Visibility::default()))
            .id();
        let (skinned, spawned) = match rigid {
            Some(rigid) => {
                commands.entity(entity).insert(SkinPose::new(posed));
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
                for (ordinal, part) in &spawned {
                    if let Some(part) = part {
                        commands.entity(*part).insert(BodyPart(*ordinal));
                    }
                }
                (true, spawned)
            }
            None => {
                let points = map.points(bones);
                let spawned = spawn_model(
                    &mut commands,
                    model,
                    &points,
                    entity,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                );
                for (ordinal, part) in &spawned {
                    if let Some(part) = part {
                        commands.entity(*part).insert(BodyPart(*ordinal));
                    }
                }
                (false, spawned)
            }
        };
        let mut indices = vec![Vec::new(); model.parts.len()];
        for (ordinal, _) in &spawned {
            indices[*ordinal] = model.parts[*ordinal].indices.clone();
        }
        commands.entity(entity).insert(Body {
            seat: *seat,
            of: *root,
            skinned,
            indices,
            tint: Vec3::ONE,
        });
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"party_body","tick":tick,"seat":seat,
            "model":SEAT_BODIES[usize::from(*seat)],"skinned":skinned,
            "bones":model.skinning.bones.len()}),
        );
    }
    // The Soras under a body are hidden; those whose body went show again.
    let local = sora_roots
        .single()
        .ok()
        .is_some_and(|r| wanted.iter().any(|w| w.0 == r));
    for (entity, mut visibility, hidden) in &mut sora_parts {
        hide(&mut commands, entity, &mut visibility, hidden, local);
    }
    let slots: Vec<u8> = other_roots
        .iter()
        .filter(|(r, ..)| wanted.iter().any(|w| w.0 == *r))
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

/// How much of a Drive form's colour a body takes: its clothes are not
/// Sora's, so the whole body takes a share of it [rewrite design].
const FORM_SHARE: f32 = 0.6;
/// A texture whose mean moves less than this (each channel, as a ratio) is
/// one the form leaves alone.
const UNCHANGED: f32 = 0.1;

/// A Drive form's colour on a body (Valor red, Wisdom blue, Master yellow,
/// Final silver, Antiform dark) [rewrite design]: the form's kit model's
/// textures against the base kit's, image by image where the two have the
/// same images (the form's outfit pages are recoloured, its face and hair
/// are not), else the whole of each; taken [`FORM_SHARE`] of the way.
pub fn form_tint(base: &InspectionModel, form: &InspectionModel) -> Vec3 {
    fn mean(pixels: &[u8]) -> (Vec3, f32) {
        let (mut sum, mut n) = (Vec3::ZERO, 0.);
        // Every fourth texel is plenty for a mean.
        for p in pixels
            .as_chunks::<4>()
            .0
            .iter()
            .step_by(4)
            .filter(|p| p[3] > 128)
        {
            sum += Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
            n += 1.;
        }
        (sum, n)
    }
    let images = |m: &InspectionModel| -> Vec<(u32, u32, Vec3, f32)> {
        m.textures.as_ref().map_or_else(Vec::new, |t| {
            t.images
                .iter()
                .filter_map(|i| i.levels.first())
                .map(|l| {
                    let (sum, n) = mean(&l.pixels_rgba);
                    (l.width, l.height, sum, n)
                })
                .collect()
        })
    };
    let (a, b) = (images(base), images(form));
    let ratio = |x: Vec3, nx: f32, y: Vec3, ny: f32| -> Option<Vec3> {
        (nx > 0. && ny > 0.).then(|| (y / ny) / (x / nx).max(Vec3::splat(1.)))
    };
    let same = a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| (x.0, x.1) == (y.0, y.1));
    let whole = if same {
        // The texel-weighted mean of the pages the form changed.
        let (mut sum, mut n) = (Vec3::ZERO, 0.);
        for (x, y) in a.iter().zip(&b) {
            if let Some(r) = ratio(x.2, x.3, y.2, y.3)
                && (r - Vec3::ONE).abs().max_element() > UNCHANGED
            {
                sum += r * y.3;
                n += y.3;
            }
        }
        (n > 0.).then(|| sum / n)
    } else {
        let total = |v: &[(u32, u32, Vec3, f32)]| {
            v.iter()
                .fold((Vec3::ZERO, 0.), |(s, n), i| (s + i.2, n + i.3))
        };
        let ((x, nx), (y, ny)) = (total(&a), total(&b));
        ratio(x, nx, y, ny)
    };
    whole.map_or(Vec3::ONE, |r| {
        Vec3::ONE.lerp(r.min(Vec3::splat(2.)), FORM_SHARE)
    })
}

/// Sora joints a body joint follows at most.
const FOLLOWS: usize = 3;
/// How fast a farther joint's share falls (the distance's power).
const FALL: i32 = 4;
/// A share smaller than this is dropped.
const LEAST: f32 = 0.05;

/// For each body joint, the nearest Sora joints and their shares: each by
/// the inverse of its distance to the power [`FALL`], so the nearest leads
/// unless others are about as near.
fn pick_bones(sora: &[Vec3], body: &[Vec3]) -> Vec<Vec<(usize, f32)>> {
    body.iter()
        .map(|p| {
            let mut near: Vec<(usize, f32)> = sora
                .iter()
                .enumerate()
                .map(|(j, s)| (j, s.distance(*p)))
                .collect();
            near.sort_by(|a, b| a.1.total_cmp(&b.1));
            near.truncate(FOLLOWS);
            let mut shares: Vec<(usize, f32)> = near
                .iter()
                .map(|&(j, d)| (j, 1. / (d + 0.5).powi(FALL)))
                .collect();
            let total: f32 = shares.iter().map(|s| s.1).sum();
            shares.retain(|s| s.1 / total >= LEAST);
            let total: f32 = shares.iter().map(|s| s.1).sum();
            shares.iter().map(|&(j, w)| (j, w / total)).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_joints_lead() {
        let sora = [
            Vec3::ZERO,
            Vec3::new(0., 100., 0.),
            Vec3::new(50., 120., 0.),
            Vec3::new(-10., 50., 0.),
            Vec3::new(10., 50., 0.),
        ];
        let body = [
            Vec3::new(1., 2., 0.),
            Vec3::new(48., 118., 3.),
            Vec3::new(0., 50., 0.),
        ];
        let picks = pick_bones(&sora, &body);
        // Alone where one joint is much the nearest.
        assert_eq!(picks[0].len(), 1);
        assert_eq!(picks[0][0].0, 0);
        assert_eq!(picks[1][0].0, 2);
        // Halfway between two legs: both, alike.
        let legs: Vec<usize> = picks[2].iter().map(|p| p.0).collect();
        assert!(legs.contains(&3) && legs.contains(&4));
        let total: f32 = picks[2].iter().map(|p| p.1).sum();
        assert!((total - 1.).abs() < 1e-5);
    }
}
