//! The world map's effects for `kh2fm wm`: the map's own PAX elements, run
//! per draw group (FUN_1402c7010 when a group switches on, FUN_1402c65a0
//! when it switches off), and the world map objects' PAX elements
//! (FUN_1403b6630 / FUN_1403b6670 → FUN_1402c6b30 on the object's
//! container).
//!
//! FUN_1402c6b30 gives an element its own translation, rotation and scale
//! and nothing else: an element that is not bound (flag bit 0 clear) stays
//! where its PAX puts it in the map, as the symbols' elements 1 and 3 do.
//! A bound element is placed on its bone every tick (FUN_1402c58f0 →
//! FUN_1402c49d0): flag 4 takes only the bone's position, 0x100 keeps the
//! bone's scale, 2 binds only until its start wait has passed; with flag
//! 0x20 the motion that started it holds it (FUN_1403c8000) and the next
//! motion ends it (FUN_1402c7300: 0x80 releases it, 0x40 fades it over its
//! fade frames). A bound element waits a tenth of a tick more
//! (`DAT_1406239f8`).
//!
//! The effect VM is `effect`; the drawing follows the test
//! room's object effects (`test_room/drive_fx.rs`): the PC's texture for
//! each TEX0 ([`visual::effect_draw`]; the element's own textures shadow
//! `effect/texcommon.dpd`), OMD model draws, and blend and layer batches.
use ::effect::{Instance, ModelDraw, Quad, Rng, math::Mat};
use bevy::prelude::*;
use data::object_effect::{self, Dpd, OmdHeader, OmdMesh, Pax};
use std::{collections::HashMap, sync::Arc};
use visual::effect_draw::{Blend, EffectMaterial, PageCache, TexKey, model_alpha, report_missing};
use visual::effect_mesh::{EffectMesh, EffectMeshes, Vertices, clear_batches};

/// The particle heap's size (FUN_1402bdb50's allocation, 0x80000 bytes at
/// start-up; the area start may pass another, which is not traced).
const PARTICLE_HEAP: usize = 0x80000;

/// Where an element starts.
pub enum Start {
    /// The map's element at this table index, placed by its own
    /// translation, rotation and scale (engine world space); it belongs to
    /// its draw group.
    Map { index: usize },
    /// Object `actor`'s element by id.
    Object { actor: usize, id: u16 },
}

/// FUN_1402c7300 for an element its motion held: flag 0x80 releases it
/// (FUN_1402be8f0), 0x40 fades it over its own fade frames (PAX +5,
/// FUN_1402be6a0); with neither it stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionEnd {
    Release,
    Fade(f32),
    Stay,
}

impl MotionEnd {
    pub fn of(element: &object_effect::Element) -> Self {
        if element.flags & 0x80 != 0 {
            Self::Release
        } else if element.flags & 0x40 != 0 {
            Self::Fade(f32::from(element.fadeout_frame))
        } else {
            Self::Stay
        }
    }
}

/// A bound element: the object and bone code it keeps to, its own
/// transform, its flags and the ticks left of its start wait.
#[derive(Clone, Copy, Debug)]
struct Bind {
    actor: usize,
    bone: i16,
    t: [f32; 3],
    r: [f32; 3],
    s: [f32; 3],
    flags: u32,
    wait: f32,
}

/// The extra start wait of a bound element (FUN_1402c6b30,
/// `DAT_1406239f8`).
const BOUND_WAIT: f32 = 0.1;

/// Axes without their scale.
fn unit_axes(m: &Mat) -> Mat {
    let mut out = *m;
    for axis in out.iter_mut().take(3) {
        let v = Vec3::new(axis[0], axis[1], axis[2]).normalize_or_zero();
        *axis = [v.x, v.y, v.z, axis[3]];
    }
    out
}

/// FUN_1402c49d0: a bound element's matrix on its bone's (engine space).
/// The element's translation goes through the bone; the rotation follows
/// the bone's unless only its position binds (flag 4); the element's own
/// scale unless it keeps the bone's (flag 0x100).
fn bound_world(bone: &Mat, b: &Bind) -> Mat {
    let [x, y, z] = b.t;
    let o = ::effect::math::apply(bone, [x, y, z, 1.]);
    if b.flags & 4 != 0 {
        return ::effect::instance_matrix([o[0], o[1], o[2]], b.r, b.s);
    }
    let turn = if b.flags & 0x100 != 0 {
        *bone
    } else {
        unit_axes(bone)
    };
    let mut world = ::effect::math::mul(&turn, &::effect::instance_matrix([0.; 3], b.r, b.s));
    world[3] = [o[0], o[1], o[2], 1.];
    world
}

/// An instance's draws of one kind with its DPD, PDATA texture mask and
/// layer rank.
type Drawn<T> = (Arc<Dpd>, [u8; 16], i8, Vec<T>);

type ParsedModel = (OmdHeader, Vec<OmdMesh>);

/// A batch's vertices, kept between ticks.
type Batch = Vertices;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BatchKey {
    texture: Option<TexKey>,
    blend: Blend,
    repeat: bool,
    layer: i8,
}

struct Running {
    handle: u64,
    /// The PAX and element, for the log.
    label: (String, u16),
    instance: Instance,
    dpd: Arc<Dpd>,
    /// The draw group of a map element.
    group: Option<u8>,
    /// A bound element's object and bone.
    bind: Option<Bind>,
    /// The object whose motion holds the element (bound, flag 0x20:
    /// FUN_1403c8000), and how the next motion ends it.
    motion: Option<usize>,
    end: MotionEnd,
    /// The element's sound (a map element's loops until its group goes)
    /// and the ticks until it plays.
    sound: Option<u32>,
    sound_wait: f32,
    sound_started: bool,
    /// +0xc bit 23 (FUN_1402bebb0): stepped, not drawn, its sound muted.
    hidden: bool,
}

/// Odd layers behind everything, even layers in front, 0 by depth
/// (FUN_1402c2720 / FUN_1402c27a0).
fn layer_rank(layer: u8) -> i8 {
    match layer {
        0 => 0,
        v if v % 2 == 1 => -((v as i8 + 1) / 2),
        v => (v / 2) as i8,
    }
}

/// The camera's view matrix in engine world space (Y down), in the effect
/// VM's convention: view x right, y down, z forward (as the test room's).
pub fn view(eye: [f32; 3], target: [f32; 3]) -> Mat {
    let e = Vec3::from_array(eye);
    let f = (Vec3::from_array(target) - e).normalize_or(Vec3::Z);
    let down = (Vec3::Y - f * Vec3::Y.dot(f)).normalize_or(Vec3::Y);
    let right = down.cross(f);
    [
        [right.x, down.x, f.x, 0.],
        [right.y, down.y, f.y, 0.],
        [right.z, down.z, f.z, 0.],
        [-right.dot(e), -down.dot(e), -f.dot(e), 1.],
    ]
}

fn scene(p: [f32; 3]) -> [f32; 3] {
    [p[0], -p[1], -p[2]]
}

/// What one tick asks of the sound side and the log.
#[derive(Default)]
pub struct Step {
    pub sounds: Vec<u32>,
    pub stops: Vec<u32>,
    /// Sounds muted (true) for the frame or sounding again (false): a map
    /// element's while it is hidden (FUN_1402c58f0 -> FUN_1401df020).
    pub mutes: Vec<(u32, bool)>,
    pub log: Vec<serde_json::Value>,
}

#[derive(Resource, Default)]
pub struct Effects {
    common: Option<Arc<Dpd>>,
    running: Vec<Running>,
    rng: Rng,
    models: HashMap<(usize, i16), Option<ParsedModel>>,
    batches: HashMap<BatchKey, Batch>,
    dirty: bool,
    images: PageCache,
    materials: HashMap<BatchKey, Handle<EffectMaterial>>,
    missing: Vec<(usize, u16)>,
    meshes: EffectMeshes<BatchKey>,
    dpds: Vec<Arc<Dpd>>,
    reported: Vec<u32>,
    /// The draw groups whose map elements run.
    pub map_mask: u64,
    /// The map's elements were hidden when the event's widgets came.
    pub map_hidden: bool,
}

impl Effects {
    pub fn new(common: Option<Dpd>) -> Self {
        Effects {
            common: common.map(Arc::new),
            ..Default::default()
        }
    }

    /// FUN_1402c6b30 / FUN_1402c7010's per-element start. The element's
    /// sound (> 0) plays at its start, after its start wait. `bone` gives
    /// the matrix of an object's bone code now (FUN_1403b50f0, engine
    /// space).
    pub fn start(
        &mut self,
        handle: u64,
        pax: &Arc<Pax>,
        start: Start,
        bone: impl Fn(usize, i16) -> Option<Mat>,
        out: &mut Step,
    ) {
        let element = match &start {
            Start::Map { index } => pax.elements.get(*index),
            Start::Object { id, .. } => pax.by_id(*id),
        };
        let Some(element) = element else {
            out.log.push(serde_json::json!({"event":"effect_missing","pax":pax.name,
                "start":match start { Start::Map { index } => format!("map {index}"), Start::Object { id, .. } => format!("element {id}") }}));
            return;
        };
        let Some(dpx) = pax.effect(element.effect_number) else {
            return;
        };
        let local = ::effect::instance_matrix(element.translation, element.rotation, element.scale);
        let bound = matches!(start, Start::Object { .. }) && element.flags & 1 != 0;
        let wait = element.start_wait + if bound { BOUND_WAIT } else { 0. };
        let bind = match &start {
            Start::Object { actor, .. } if bound => Some(Bind {
                actor: *actor,
                bone: element.bone,
                t: element.translation,
                r: element.rotation,
                s: element.scale,
                flags: element.flags,
                wait,
            }),
            _ => None,
        };
        // An unbound element keeps its own transform, in the map's space. A
        // bound one whose bone is not posed yet starts on the object.
        let world = match &bind {
            Some(b) => bone(b.actor, b.bone)
                .or_else(|| bone(b.actor, 0x4000))
                .map_or(local, |m| bound_world(&m, b)),
            None => local,
        };
        let motion = bind.filter(|b| b.flags & 0x20 != 0).map(|b| b.actor);
        let dpd = pax.dpds[dpx.dpd].clone();
        let sound = (element.sound > 0).then_some(element.sound as u32);
        if let Some(id) = sound
            && wait <= 0.
        {
            out.sounds.push(id);
        }
        let group = matches!(start, Start::Map { .. }).then_some(element.group);
        out.log.push(
            serde_json::json!({"event":"effect","pax":pax.name,"element":element.id,
            "group":group,"dpd":dpx.dpd,"pdata":dpx.pdata,"sound":sound,"wait":wait,
            "flags":element.flags,"bone":element.bone,
            "at":[world[3][0],world[3][1],world[3][2]]}),
        );
        if let Some(instance) = Instance::new(dpd.clone(), dpx.pdata, world, wait) {
            if !self.dpds.iter().any(|x| Arc::ptr_eq(x, &dpd)) {
                self.dpds.push(dpd.clone());
            }
            self.running.push(Running {
                handle,
                label: (pax.name.clone(), element.id),
                instance,
                dpd,
                group,
                bind,
                motion,
                end: MotionEnd::of(element),
                sound,
                sound_wait: wait,
                sound_started: wait <= 0.,
                hidden: false,
            });
        }
    }

    /// FUN_1402be8a0: the element is freed at once.
    pub fn stop(&mut self, handle: u64, out: &mut Step) {
        for r in self.running.iter().filter(|r| r.handle == handle) {
            if r.group.is_some()
                && let Some(id) = r.sound.filter(|_| r.sound_started)
            {
                out.stops.push(id);
            }
        }
        self.running.retain(|r| r.handle != handle);
    }

    /// FUN_1402be8f0 / FUN_1402c2830: the element is released (+0x91 = 1)
    /// and ends as its program does.
    pub fn release(&mut self, handle: u64) {
        for r in self.running.iter_mut().filter(|r| r.handle == handle) {
            r.instance.release();
        }
    }

    /// FUN_1401625f0 (true) / FUN_140162460 (false), which FUN_14038ee70 and
    /// FUN_14038f1f0 / FUN_14038f150 run when the event's first widget
    /// comes and its last goes: every live element of the map's container
    /// is hidden (FUN_1402bebb0, +0xc bit 23) or shown again (FUN_1402bea70).
    /// A hidden element still steps; it is not drawn and its sound is muted.
    /// Returns how many elements it changed.
    pub fn hide_map(&mut self, hidden: bool, out: &mut Step) -> usize {
        let mut n = 0;
        for r in self.running.iter_mut().filter(|r| r.group.is_some()) {
            if r.hidden != hidden {
                n += 1;
            }
            r.hidden = hidden;
            if !hidden && let Some(id) = r.sound.filter(|_| r.sound_started) {
                out.mutes.push((id, false));
            }
        }
        n
    }

    /// FUN_1402c65a0: the group's map elements leave, their sounds stop.
    pub fn stop_group(&mut self, group: u8, out: &mut Step) {
        for r in self.running.iter().filter(|r| r.group == Some(group)) {
            if let Some(id) = r.sound.filter(|_| r.sound_started) {
                out.stops.push(id);
            }
        }
        self.running.retain(|r| r.group != Some(group));
    }

    /// FUN_1403c7300 at a motion change: the elements the object's motion
    /// holds are marked (+0xc bit 25) and FUN_1402c7300 ends them by their
    /// flags.
    pub fn release_motion(&mut self, object: usize) {
        for r in self.running.iter_mut().filter(|r| r.motion == Some(object)) {
            r.motion = None;
            match r.end {
                MotionEnd::Release => r.instance.release(),
                MotionEnd::Fade(frames) => r.instance.fade_out(frames),
                MotionEnd::Stay => {}
            }
        }
    }

    /// FUN_1402c58f0 each tick: bound elements follow their bones (`bone`:
    /// an object's bone code's matrix, none while the object has no posed
    /// skeleton yet); flag 2 stops following once the start wait has
    /// passed.
    pub fn follow(&mut self, bone: impl Fn(usize, i16) -> Option<Mat>) {
        for r in self.running.iter_mut() {
            if let Some(b) = r.bind.as_mut() {
                // A bone not posed yet holds the element back: its clock
                // waits for the first placement.
                let Some(m) = bone(b.actor, b.bone) else {
                    continue;
                };
                if b.flags & 2 == 0 || b.wait > 0. {
                    r.instance.world = bound_world(&m, b);
                }
                b.wait -= 1.;
            }
        }
    }

    /// Each running element and its live parts, for the log.
    pub fn parts(&self) -> Vec<(String, u16, usize)> {
        self.running
            .iter()
            .map(|r| (r.label.0.clone(), r.label.1, r.instance.live_parts()))
            .collect()
    }

    /// The vertices this tick drew.
    pub fn vertices(&self) -> usize {
        self.batches.values().map(|b| b.positions.len()).sum()
    }

    pub fn running(&self) -> usize {
        self.running.len()
    }

    /// One tick: every instance steps against the camera and what it drew
    /// is batched in scene space.
    pub fn step(&mut self, view: &Mat, out: &mut Step) {
        for r in self.running.iter_mut() {
            if !r.sound_started {
                r.sound_wait -= 1.;
                if r.sound_wait <= 0. {
                    r.sound_started = true;
                    if let Some(id) = r.sound {
                        out.sounds.push(id);
                    }
                }
            }
            // FUN_1402c58f0: a hidden element's sound is muted each frame.
            if r.hidden
                && let Some(id) = r.sound.filter(|_| r.sound_started)
            {
                out.mutes.push((id, true));
            }
        }
        // The particle heap every running effect shares: each instance may
        // grow into what is free this tick (parts only; the emitters' own
        // pools are not counted) [I].
        let used: Vec<usize> = self
            .running
            .iter()
            .map(|r| r.instance.heap_used())
            .collect();
        let total: usize = used.iter().sum();
        for (r, u) in self.running.iter_mut().zip(used) {
            r.instance.heap_limit = Some(u + PARTICLE_HEAP.saturating_sub(total));
        }
        let view_inverse = Mat4::from_cols_array_2d(view).inverse();
        clear_batches(&mut self.batches);
        self.dirty = true;
        let mut quads: Vec<Drawn<Quad>> = Vec::new();
        let mut draws: Vec<Drawn<ModelDraw>> = Vec::new();
        let mut triangles: Vec<(i8, Vec<::effect::Triangle>)> = Vec::new();
        for r in self.running.iter_mut() {
            let q = r.instance.frame(view, &mut self.rng);
            for &k in &r.instance.unsupported {
                if !self.reported.contains(&k) {
                    self.reported.push(k);
                    out.log
                        .push(serde_json::json!({"event":"effect_unsupported","program":k}));
                }
            }
            // A program this translation lacks: stepped, not shown; a
            // hidden element is stepped and not drawn either (FUN_1402bd830).
            let complete = r.instance.unsupported.is_empty() && !r.hidden;
            let d = std::mem::take(&mut r.instance.model_draws);
            let t = std::mem::take(&mut r.instance.triangles);
            let layer = layer_rank(r.instance.layer());
            let mask = r.instance.use_texture();
            if complete && !q.is_empty() {
                quads.push((r.dpd.clone(), mask, layer, q));
            }
            if complete && !d.is_empty() {
                draws.push((r.dpd.clone(), mask, layer, d));
            }
            if complete && !t.is_empty() {
                triangles.push((layer, t));
            }
        }
        self.running.retain(|r| !r.instance.finished());
        let to_scene = |p: [f32; 3]| {
            scene(
                view_inverse
                    .transform_point3(Vec3::from_array(p))
                    .to_array(),
            )
        };
        let grade = |c: [f32; 4]| c.map(|v| v.clamp(0., 1.99));
        for (dpd, mask, layer, list) in quads {
            for q in list {
                let Some(key) = TexKey::pick(&dpd, &mask, self.common.as_ref(), q.tex0) else {
                    let at = Arc::as_ptr(&dpd) as usize;
                    report_missing(&mut self.missing, at, q.tex0, "world map sprite");
                    continue;
                };
                let size = key.size();
                let blend = Blend::of(q.blend);
                let batch = self
                    .batches
                    .entry(BatchKey {
                        texture: Some(key),
                        blend,
                        repeat: true,
                        layer,
                    })
                    .or_default();
                for i in [0, 1, 2, 0, 2, 3] {
                    batch.positions.push(to_scene(q.corners[i]));
                    batch
                        .uvs
                        .push([q.uv[i][0] / size[0] as f32, q.uv[i][1] / size[1] as f32]);
                    batch
                        .colors
                        .push(grade(q.corner_colours.map_or(q.colour, |c| c[i])));
                }
            }
        }
        // Untextured gouraud triangles (GS colour bytes, 0x80 = 1.0).
        for (layer, list) in triangles {
            for t in list {
                let blend = Blend::of(t.blend);
                let batch = self
                    .batches
                    .entry(BatchKey {
                        texture: None,
                        blend,
                        repeat: false,
                        layer,
                    })
                    .or_default();
                for i in 0..3 {
                    batch.positions.push(to_scene(t.corners[i]));
                    batch.uvs.push([0.; 2]);
                    batch
                        .colors
                        .push(grade(t.colours[i].map(|v| v as f32 / 128.)));
                }
            }
        }
        for (dpd, mask, layer, list) in draws {
            for d in list {
                self.model(&dpd, &mask, &d, layer, &to_scene);
            }
        }
    }

    /// An OMD model draw (pppDrawMdl3), batched as the test room does.
    fn model(
        &mut self,
        dpd: &Arc<Dpd>,
        mask: &[u8; 16],
        d: &ModelDraw,
        layer: i8,
        to_scene: &impl Fn([f32; 3]) -> [f32; 3],
    ) {
        // A depth-only draw writes no colour.
        if d.depth_only {
            return;
        }
        let Self {
            models,
            batches,
            missing,
            common,
            ..
        } = self;
        let cached = models
            .entry((Arc::as_ptr(dpd) as usize, d.model))
            .or_insert_with(|| {
                let m = dpd.models.get(&d.model)?;
                let header = object_effect::omd_header(&dpd.bytes, m.hdr).ok()?;
                let meshes = object_effect::omd_meshes(&dpd.bytes, m.hdr).ok()?;
                Some((header, meshes))
            });
        let Some((header, meshes)) = cached.as_ref() else {
            return;
        };
        let vertex = |i: u16| -> Option<[f32; 3]> {
            let v = match &d.vertices {
                Some(o) => o.get(i as usize).copied(),
                None => dpd.vertex(d.model, i),
            }?;
            let p = ::effect::math::apply(&d.a, [v[0] as f32, v[1] as f32, v[2] as f32, 1.]);
            Some(to_scene([p[0], p[1], p[2]]))
        };
        let blend = Blend::of(model_alpha(header.alpha, d.mode));
        let repeat = header.flags & 4 != 0;
        let part = d.rgba.map(|c| c as f32 / 128.);
        for mesh in meshes {
            let texture = if mesh.textured {
                let Some(t) = TexKey::pick(dpd, mask, common.as_ref(), mesh.tex0) else {
                    let at = Arc::as_ptr(dpd) as usize;
                    report_missing(missing, at, mesh.tex0, "world map model");
                    continue;
                };
                Some(t)
            } else {
                None
            };
            let shift = texture.map_or(4, |t| t.tw as u32 + 4).min(31);
            // The mesh's triangles follow the batch's earlier ones, as they
            // did when each mesh made its own batch first.
            let batch = batches
                .entry(BatchKey {
                    texture,
                    blend,
                    repeat,
                    layer,
                })
                .or_default();
            for t in &mesh.triangles {
                let [Some(a), Some(b), Some(c)] = t.index.map(vertex) else {
                    continue;
                };
                for (k, point) in [a, b, c].iter().enumerate() {
                    batch.positions.push(*point);
                    let (u, v) = (t.uv[k][0] as i32, t.uv[k][1] as i32);
                    let su = d.scroll[0] >> shift;
                    let sv = d.scroll[1] >> (texture.map_or(4, |t| t.th as u32 + 4).min(31));
                    batch.uvs.push([
                        u.wrapping_add(su) as f32 / 4096.,
                        v.wrapping_add(sv) as f32 / 4096.,
                    ]);
                    let c = t.colour[k];
                    let o: [f32; 4] = std::array::from_fn(|i| {
                        ((c[i] as f32 / 255.) * part[i]).min(1.) * (255. / 128.)
                    });
                    batch.colors.push(o);
                }
            }
        }
    }

    fn image(&mut self, key: TexKey, repeat: bool, images: &mut Assets<Image>) -> Handle<Image> {
        let dpd = self
            .dpds
            .iter()
            .chain(self.common.as_ref())
            .find(|d| Arc::as_ptr(d) as usize == key.dpd)
            .cloned();
        self.images.image(key, repeat, images, || dpd.as_deref())
    }
}

/// Puts this tick's batches on their meshes under `parent` (kept between
/// ticks, see [`EffectMeshes`]).
pub fn present(
    commands: &mut Commands,
    fx: &mut Effects,
    parent: Option<Entity>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<EffectMaterial>,
    images: &mut Assets<Image>,
    seen: &mut Query<&mut Visibility, With<EffectMesh>>,
) {
    if !fx.dirty {
        return;
    }
    fx.dirty = false;
    fx.meshes.begin();
    let batches = std::mem::take(&mut fx.batches);
    for (key, batch) in &batches {
        if batch.is_empty() || fx.meshes.show(key, batch, meshes, seen) {
            continue;
        }
        let material = match fx.materials.get(key) {
            Some(m) => m.clone(),
            None => {
                let texture = key.texture.map(|t| fx.image(t, key.repeat, images));
                let m = materials.add(EffectMaterial::new(
                    key.blend,
                    texture,
                    key.layer as f32 * 500.,
                    true,
                ));
                fx.materials.insert(*key, m.clone());
                m
            }
        };
        fx.meshes
            .spawn(*key, batch, material, parent, commands, meshes);
    }
    fx.batches = batches;
    fx.meshes.finish(commands, seen);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(flags: u32, t: [f32; 3], s: [f32; 3]) -> Bind {
        Bind {
            actor: 0,
            bone: 2,
            t,
            r: [0.; 3],
            s,
            flags,
            wait: 0.,
        }
    }

    #[test]
    fn a_bound_element_rides_its_bone() {
        // A bone 100 up and turned a quarter about Y, scaled by 2.
        let bone = ::effect::instance_matrix(
            [0., 100., 0.],
            [0., std::f32::consts::FRAC_PI_2, 0.],
            [2.; 3],
        );
        // The offset goes through the bone (turned and scaled).
        let w = bound_world(&bone, &bind(1, [10., 0., 0.], [1.; 3]));
        let at = [w[3][0], w[3][1], w[3][2]];
        assert!(
            (Vec3::from_array(at) - Vec3::new(0., 100., -20.)).length() < 1e-3
                || (Vec3::from_array(at) - Vec3::new(0., 100., 20.)).length() < 1e-3,
            "{at:?}"
        );
        // Without flag 0x100 the bone's scale is dropped from the axes.
        let len = Vec3::new(w[0][0], w[0][1], w[0][2]).length();
        assert!((len - 1.).abs() < 1e-4, "{len}");
        // Flag 0x100 keeps it.
        let w = bound_world(&bone, &bind(0x101, [0.; 3], [1.; 3]));
        let len = Vec3::new(w[0][0], w[0][1], w[0][2]).length();
        assert!((len - 2.).abs() < 1e-4, "{len}");
        // Flag 4 takes only the position: the element's own axes.
        let w = bound_world(&bone, &bind(5, [0.; 3], [3.; 3]));
        assert!((w[0][0] - 3.).abs() < 1e-4 && w[0][2].abs() < 1e-4, "{w:?}");
    }

    #[test]
    fn motion_ends_follow_the_flags() {
        let element = |flags: u32, fade: u8| object_effect::Element {
            effect_number: 0,
            id: 0,
            group: 0,
            fadeout_frame: fade,
            bone: 0,
            category: 0,
            flags,
            start_wait: 0.,
            sound: -1,
            translation: [0.; 3],
            rotation: [0.; 3],
            scale: [1.; 3],
            bone_pos: Default::default(),
        };
        assert_eq!(MotionEnd::of(&element(0xa1, 0)), MotionEnd::Release);
        assert_eq!(MotionEnd::of(&element(0x61, 16)), MotionEnd::Fade(16.));
        assert_eq!(MotionEnd::of(&element(0x21, 0)), MotionEnd::Stay);
    }
}
