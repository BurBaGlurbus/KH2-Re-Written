//! The "ppp" particle VM of the PC exe, translated: an effect instance runs
//! one PDATA program block. Each entry is a part type whose programs
//! (keyframed adds, integrators, matrix builders, emitters and draws) act
//! on a per-part work block at the byte offsets the data names.
//!
//! Stepping follows FUN_1402c28e0 / FUN_1404b0fd0 / FUN_1404b09e0: an
//! update pass every game frame, programs gated to even part frames, and a
//! draw pass that advances part frames and instance time by 0x1000 every
//! second game frame (one VM tick = 2.0 frame units, 30 Hz at 60 fps).
mod extra;
pub mod lens;
pub mod math;
mod mega_birth;
mod mega_model;
mod model_filter;
mod models;
pub mod occlusion;
pub mod prize;
mod programs;
mod refraction;
pub use refraction::{FrameSource, Refraction, RefractionOrder, RefractionVertex};
mod ribbon;
mod shipoly;
mod tail;
mod tail2;
mod thunder;
mod user_ctrl;
pub use user_ctrl::{PLAIN as USER_PLAIN, UserLists, UserPoint, UserSegment};

use data::object_effect::{Dpd, Program, i32_at, u32_at};
use math::{IDENTITY, Mat, Vec4};
use std::sync::Arc;

/// The exe's default view→screen scale (`ede0` = the camera's
/// view-screen matrix, FUN_14019dc50 / FUN_14019d050): scrz =
/// (512 / 0.8) · 0.5 / tan(0.75) (DAT_1405b1390, DAT_140585c7c,
/// DAT_140623a68), times ax = 0.8 and ay = 0.8667 (DAT_1405b1380). The
/// camera may change scrz at run time.
pub const DEFAULT_SCREEN_SCALE: [f32; 2] = [274.797_1, 297.696_9];

/// Frame value parts saturate at (FUN_1404b09e0).
const FRAME_CAP: u32 = 0x6fff_f000;
const NO_LOOP: i32 = 0x7000_0000;

/// The CRT `rand()` the exe draws from (MSVC LCG). The game's own seed
/// and call history are not reproducible, so sequences differ in detail.
#[derive(Debug, Clone)]
pub struct Rng(pub u32);

impl Default for Rng {
    fn default() -> Self {
        Rng(1)
    }
}

impl Rng {
    pub fn rand(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.0 >> 16) & 0x7fff
    }

    /// FUN_1404dc710: three rand() low bytes as a 24-bit fraction.
    pub fn unit(&mut self) -> f32 {
        let a = self.rand() & 0xff;
        let b = self.rand() & 0xff;
        let c = self.rand() & 0xff;
        ((a << 16) | (b << 8) | c) as f32 * (1. / 16_777_216.)
    }
}

/// One drawn sprite quad. Corners are in the draw space of the effect
/// (view space: x right, y down, z forward, after the identity "ede0").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    pub corners: [[f32; 3]; 4],
    /// Texel coordinates in the TEX0 page (2^TW × 2^TH texels).
    pub uv: [[f32; 2]; 4],
    /// Sprite colour Ã— part colour, 1.0 = PS2 0x80.
    pub colour: [f32; 4],
    /// GS ALPHA register byte: 0x48 additive, 0x44 alpha blend.
    pub blend: u8,
    /// Per-corner colours (same scale as `colour`) when the quad fades
    /// along itself, as the swing trail does.
    pub corner_colours: Option<[[f32; 4]; 4]>,
    /// Texture base pointer from the frame's TEX0 (selects the atlas).
    pub tbp: u16,
    /// The frame's full TEX0 register (TBP, CBP, size, format).
    pub tex0: u64,
}

/// One OMD model draw (pppDrawMdl3 / pppDrawMdlTs3): the model of the
/// instance's DPD through draw matrix `a` (view space: position = aÂ·v).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelDraw {
    /// DPD-local model id.
    pub model: i16,
    /// Morphed vertices (pppVtMime) replacing the model's own array.
    pub vertices: Option<Arc<Vec<[i16; 3]>>>,
    pub a: Mat,
    /// The "Z correct" matrix of the exe's depth output (only depth).
    pub b: Option<Mat>,
    /// Part colour bytes, 0x80 = 1.0.
    pub rgba: [u8; 4],
    /// UV scroll ints (texels Ã— 65536, as the exe's cvttss2si gives them).
    pub scroll: [i32; 2],
    /// The draw-mode word a program hands FUN_1404dc760 in place of the
    /// model's own (header +0x16): pppDrawMdlSemi3's key +8, pppDrawMdlLoopZ's
    /// key +0x20. `None` = the model's own. FUN_1404b6860 takes its low
    /// byte as the GS ALPHA register and its high byte as FIX.
    pub mode: Option<u16>,
    /// pppDrawMdl3's key byte +0xd (descriptor +0x80) on a direct draw (key
    /// byte +8 bit 1, descriptor flag 4): FUN_1404dc760 draws the model with
    /// GS TEST 0x72001 (alpha test NEVER, fail = Z-buffer only), so it
    /// writes depth and no colour.
    pub depth_only: bool,
}

/// One untextured gouraud triangle (pppKeTh's GS fans and strips, as
/// FUN_1404dfb20 hands them to the PC renderer). Corners are in the effect's
/// draw space like [`Quad`]; colours are the GS vertex bytes (RGB 0..255,
/// alpha 0x80 = 1.0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    pub corners: [[f32; 3]; 3],
    pub colours: [[u8; 4]; 3],
    /// GS ALPHA register byte: 0x48 additive, 0x42 subtractive, 0xa8 replace.
    pub blend: u8,
}

pub(crate) struct Part {
    pub frame: u32,
    pub cur: Mat,
    pub draw: Mat,
    pub just_created: bool,
    /// Work variables from header +0xa0.
    pub vars: Vec<u8>,
    /// Current keyframe position per program (absolute in the DPD).
    pub cursors: Vec<usize>,
    /// pppRyjMegaBirth sub-particle pools by work offset u0.
    pub mega: std::collections::HashMap<usize, mega_birth::Pool>,
    /// pppRyjMegaBirthModel pools by work offset.
    pub mega_model: std::collections::HashMap<usize, mega_model::Pool>,
    pub model_filter: std::collections::HashMap<usize, model_filter::Pool>,
    /// Work +0x90 vertex handle: the array pppVtMime morphed this frame.
    pub vertex_override: Option<Arc<Vec<[i16; 3]>>>,
    /// pppEiDrawShipoly ribbon state by work offset u3.
    pub ribbons: std::collections::HashMap<usize, ribbon::Ribbon>,
    /// pppRyjDrawShipolyBone swing trails by program use-value offset.
    pub shipoly: std::collections::HashMap<usize, shipoly::Trail>,
    /// pppKeTh bolt pools by KeThRes work offset.
    pub thunder: std::collections::HashMap<usize, thunder::Pool>,
    /// Handle serial (the exe's generational handles, FUN_1404ad240).
    pub serial: u64,
    /// Work +4: the part that birthed this one, if it is still alive.
    pub parent: Option<(usize, u64)>,
    /// Work +0x9d: set when a loop range restarted the part (never
    /// cleared; programs skip their frame-0 set-up after it).
    pub restarted: bool,
    /// Work +0x9e: a loop restart with loop start 0 asks the next even
    /// update to restart the part once more (FUN_1404b0fd0/FUN_1404b09e0).
    pub restart_pending: bool,
}

impl Part {
    pub fn f32(&self, o: usize) -> f32 {
        self.vars
            .get(o..o + 4)
            .map_or(0., |w| f32::from_le_bytes(w.try_into().unwrap()))
    }
    pub fn set_f32(&mut self, o: usize, v: f32) {
        if let Some(w) = self.vars.get_mut(o..o + 4) {
            w.copy_from_slice(&v.to_le_bytes());
        }
    }
    pub fn i32(&self, o: usize) -> i32 {
        self.f32(o).to_bits() as i32
    }
    pub fn set_i32(&mut self, o: usize, v: i32) {
        self.set_f32(o, f32::from_bits(v as u32));
    }
    pub fn i16(&self, o: usize) -> i16 {
        self.vars
            .get(o..o + 2)
            .map_or(0, |w| i16::from_le_bytes([w[0], w[1]]))
    }
    pub fn set_i16(&mut self, o: usize, v: i16) {
        if let Some(w) = self.vars.get_mut(o..o + 2) {
            w.copy_from_slice(&v.to_le_bytes());
        }
    }
    pub fn u8(&self, o: usize) -> u8 {
        self.vars.get(o).copied().unwrap_or(0)
    }
    pub fn set_u8(&mut self, o: usize, v: u8) {
        if let Some(b) = self.vars.get_mut(o) {
            *b = v;
        }
    }
    pub fn vec4(&self, o: usize) -> Vec4 {
        std::array::from_fn(|i| self.f32(o + 4 * i))
    }
    pub fn set_vec4(&mut self, o: usize, v: Vec4) {
        for (i, x) in v.into_iter().enumerate() {
            self.set_f32(o + 4 * i, x);
        }
    }
    pub fn zero(&mut self, o: usize, n: usize) {
        if let Some(w) = self.vars.get_mut(o..o + n) {
            w.fill(0);
        }
    }
}

struct Group {
    entry: usize,
    start: i32,
    parts: Vec<usize>,
}

/// Matrices the exe keeps in globals while an instance runs.
pub(crate) struct Ctx<'a> {
    pub dpd: &'a Dpd,
    /// ec20 instance world, ec60 view, ed60 = viewÂ·world, ede0 draw space.
    pub world: Mat,
    pub view: Mat,
    pub ed60: Mat,
    pub ede0: Mat,
    /// f010..f018: lengths of the instance world axes.
    pub scales: [f32; 3],
    /// DAT_142b0ec50 / eff0: the instance position (the translation the
    /// instance was given, before the PDATA header's local transform).
    pub origin: Vec4,
    pub colour: Vec4,
    /// The current part's parent `cur` matrix (work +4 handle; +0x10).
    pub parent_cur: Option<Mat>,
    /// Instance skip flag (+0xc4): odd half of a VM tick.
    pub skip: bool,
    pub rng: &'a mut Rng,
    pub quads: &'a mut Vec<Quad>,
    pub model_draws: &'a mut Vec<ModelDraw>,
    pub triangles: &'a mut Vec<Triangle>,
    pub refractions: &'a mut Vec<Refraction>,
    /// Screen units per view unit at depth 1 (x, y) of the exe's
    /// view→screen matrix: pppKeTh widths are screen offsets.
    pub screen: [f32; 2],
    /// Work variables of each entry's first part (pppKeTh targets), filled
    /// before a pppKeTh update.
    pub heads: Vec<Vec<u8>>,
    pub births: Vec<programs::Birth>,
    pub unsupported: &'a mut Vec<u32>,
    /// `DAT_142b0efe4`: set while a loop restart catches the part up to the
    /// loop start (some programs skip their effects then).
    pub catch_up: bool,
    /// Instance flag bytes set by pppRyjMngFlag: draw layer (+0xc0),
    /// pause (+0xc1), camera offset (+0xc2).
    pub flags: &'a mut [u8; 3],
    /// The trail's two world points of this frame (see [`Instance::trail`]).
    pub trail: Option<[[f32; 3]; 2]>,
    /// The lists the owner gave the instance (see [`Instance::user`]).
    pub user: &'a mut UserLists,
}

/// A running effect.
pub struct Instance {
    dpd: Arc<Dpd>,
    pdata: usize,
    groups: Vec<Group>,
    parts: Vec<Option<Part>>,
    time: i32,
    end: i32,
    looping: bool,
    wait: f32,
    acc: f32,
    pub world: Mat,
    pub colour: Vec4,
    finished: bool,
    /// Program types met that this translation does not run.
    pub unsupported: Vec<u32>,
    /// Model draws of the last [`Instance::frame`].
    pub model_draws: Vec<ModelDraw>,
    /// Untextured gouraud triangles of the last [`Instance::frame`].
    pub triangles: Vec<Triangle>,
    /// Frame-buffer redraws (pppKeShpDtt / pppKeMdlDtt) of the last
    /// [`Instance::frame`].
    pub refractions: Vec<Refraction>,
    /// Screen units per view unit at depth 1 (x, y) for screen-space
    /// widths ([`DEFAULT_SCREEN_SCALE`] unless the camera says otherwise).
    pub screen_scale: [f32; 2],
    /// The two world-space points a swing trail (pppRyjDrawShipolyBone)
    /// follows this frame: the element's BonePos pair on its bone. The
    /// host sets it before [`Instance::frame`].
    pub trail: Option<[[f32; 3]; 2]>,
    /// The point and segment lists an object hands the instance
    /// (FUN_1402bebe0 / FUN_1402bebd0), read and stepped by the UserCtrl
    /// programs. The host sets them before [`Instance::frame`] and reads the
    /// stepped looks back after it.
    pub user: UserLists,
    /// pppRyjMngFlag bytes: draw layer, pause, camera offset.
    flags: [u8; 3],
    next_serial: u64,
    /// A group's part ids as a pass began (the pass walks this snapshot:
    /// births add parts to the group meanwhile); kept for its capacity.
    snapshot: Vec<usize>,
    /// The surviving ids `lifetime` builds; kept for its capacity.
    kept: Vec<usize>,
    /// SeqEffect EndType 2: a looping effect ends when its parts are gone.
    released: bool,
    /// The bytes of the exe's shared particle heap (0x80000 at start-up,
    /// FUN_1402bdb50 / FUN_1402c2480) this instance may hold; None: no
    /// limit. Parts past it are not made, as FUN_1404af240 refuses them.
    pub heap_limit: Option<usize>,
    /// SeqEffect EndType 3: remaining alpha and its per-frame step.
    fade: Option<(f32, f32)>,
    /// FUN_1401702c0's answer for this frame, set by the host before
    /// [`Instance::frame`]: the bounding box ([`Instance::bounds`]) is off
    /// screen or behind an occluder ([`occlusion`]).
    pub occluded: bool,
    /// +0xc1 (FUN_1402c3590), set by the host before [`Instance::frame`]:
    /// the element's object is stopped (FUN_1402bd190: element +0xc bit
    /// 22, among others). It holds the start wait (FUN_1402c28e0) and the
    /// alpha ramp of a fade (FUN_1402bd190); an instance already running
    /// keeps stepping its frames.
    pub held: bool,
    /// `effect_pause` (FUN_1402bed00, element +0xc bit 21): FUN_1402bd190
    /// sets +0xc1 for it too, so it holds the start wait, but not a fade's
    /// alpha ramp (that is held only by the stop bits).
    pub paused: bool,
}

impl Instance {
    /// Starts PDATA `pdata` of `dpd` with world matrix `world` (FUN_1404b1600
    /// and FUN_1404b1280 composed by the caller) after `wait` frames.
    pub fn new(dpd: Arc<Dpd>, pdata: usize, world: Mat, wait: f32) -> Option<Self> {
        let data = dpd.pdata.get(pdata)?;
        let groups = data
            .entries
            .iter()
            .enumerate()
            .map(|(entry, e)| Group {
                entry,
                start: e.start_frame,
                parts: Vec::new(),
            })
            .collect();
        let (end, looping) = (data.end_time, data.looping);
        Some(Instance {
            dpd,
            pdata,
            groups,
            parts: Vec::new(),
            time: 0,
            end,
            looping,
            wait,
            acc: 0.,
            world,
            colour: [1.; 4],
            finished: false,
            unsupported: Vec::new(),
            model_draws: Vec::new(),
            triangles: Vec::new(),
            refractions: Vec::new(),
            screen_scale: DEFAULT_SCREEN_SCALE,
            trail: None,
            user: UserLists::default(),
            flags: [0; 3],
            next_serial: 1,
            snapshot: Vec::new(),
            kept: Vec::new(),
            released: false,
            heap_limit: None,
            fade: None,
            occluded: false,
            held: false,
            paused: false,
        })
    }

    /// The PDATA header's viewClipStop byte (+0xf8): FUN_1402c28e0 holds an
    /// occluded instance still.
    pub fn view_clip_stop(&self) -> bool {
        self.dpd.pdata[self.pdata].view_clip_stop != 0
    }

    /// FUN_1402c1fc0: the PDATA bounding box's eight corners through the
    /// instance matrix (DAT_142b0ec20: the world matrix and the PDATA's own
    /// transform, as [`Instance::frame`] composes them).
    pub fn bounds(&self) -> [[f32; 3]; 8] {
        let world = mul_world(&self.world, &self.local_matrix());
        let corners = self.dpd.pdata[self.pdata].bounds;
        std::array::from_fn(|i| {
            let p = math::apply(&world, corners[i]);
            [p[0], p[1], p[2]]
        })
    }

    /// The DPD this instance reads its models, shapes and textures from.
    pub fn dpd(&self) -> &Arc<Dpd> {
        &self.dpd
    }

    /// The PDATA header's texture mask (+0xb0): bit n = DPD texture n is
    /// registered for this effect's draws (FUN_1402c2ae0).
    pub fn use_texture(&self) -> [u8; 16] {
        self.dpd.pdata[self.pdata].use_texture
    }

    /// The draw layer pppRyjMngFlag set: odd values draw behind the
    /// depth-sorted effects, even values in front, 0 sorts by depth.
    pub fn layer(&self) -> u8 {
        self.flags[0]
    }

    /// The PDATA header's loop flag (a looping effect runs until stopped).
    pub fn looping(&self) -> bool {
        self.looping
    }

    /// SeqEffect EndType 2 (FUN_1402be8f0): a looping effect now ends as
    /// soon as its parts are gone.
    pub fn release(&mut self) {
        self.released = true;
    }

    /// SeqEffect EndType 3 (FUN_1402be6a0): the colour alpha falls to zero
    /// over `frames` event frames (two game frames each), then the effect
    /// ends.
    pub fn fade_out(&mut self, frames: f32) {
        if frames > 0. {
            self.fade = Some((1., 1. / (frames * 2.)));
        } else {
            self.finished = true;
        }
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    /// An end was requested (`release`, FUN_1402c2830 sets +0x91).
    pub fn is_released(&self) -> bool {
        self.released
    }

    pub fn live_parts(&self) -> usize {
        self.parts.iter().flatten().count()
    }

    /// The PDATA header's own transform (offset, angle, scale), which
    /// FUN_1404b1280 applies after the element/instance transform.
    pub fn local_matrix(&self) -> Mat {
        let d = &self.dpd.pdata[self.pdata];
        let mut m = math::rot_xyz([d.angle[0], d.angle[1], d.angle[2]]);
        for (c, s) in d.scale.iter().take(3).enumerate() {
            m[c] = math::scale(m[c], *s);
        }
        m[3] = [d.offset[0], d.offset[1], d.offset[2], 1.];
        m
    }

    /// One game frame: the update pass, then the draw pass (which advances
    /// time every second frame). Returns the quads drawn this frame.
    pub fn frame(&mut self, view: &Mat, rng: &mut Rng) -> Vec<Quad> {
        let mut quads = Vec::new();
        self.model_draws.clear();
        self.triangles.clear();
        self.refractions.clear();
        if self.finished {
            return quads;
        }
        // FUN_1402bd190: the element's alpha ramp (+0x38 by +0x3c a frame,
        // the end at zero with bit 0x20000) does not run while its object
        // is stopped (+0xc bit 22); the level stays where it was.
        if let Some((level, step)) = self.fade.filter(|_| !self.held) {
            let level = level - step;
            if level <= 0. {
                self.finished = true;
                self.parts.clear();
                for g in &mut self.groups {
                    g.parts.clear();
                }
                return quads;
            }
            self.fade = Some((level, step));
            self.colour[3] = level;
        }
        if self.wait > 0. {
            if !self.held && !self.paused {
                self.wait -= 1.;
            }
            if self.wait > 0. {
                return quads;
            }
        }
        // FUN_1402c28e0: once the instance has run (time +0x58 is not 0), an
        // occluded one with viewClipStop is neither stepped nor drawn.
        if self.time != 0 && self.occluded && self.view_clip_stop() {
            return quads;
        }
        self.acc += 1.;
        let skip = self.acc < 2.;
        if !skip {
            self.acc -= 2.;
        }
        let world = mul_world(&self.world, &self.local_matrix());
        let dpd = self.dpd.clone();
        let scales = std::array::from_fn(|c| {
            let a = world[c];
            (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
        });
        let mut unsupported = std::mem::take(&mut self.unsupported);
        // Last frame's lists (cleared above) keep their capacity.
        let mut model_draws = std::mem::take(&mut self.model_draws);
        let mut triangles = std::mem::take(&mut self.triangles);
        let mut refractions = std::mem::take(&mut self.refractions);
        let mut flags = self.flags;
        let mut user = std::mem::take(&mut self.user);
        let mut ctx = Ctx {
            dpd: &dpd,
            world,
            view: *view,
            ed60: math::mul(view, &world),
            ede0: IDENTITY,
            scales,
            origin: self.world[3],
            colour: self.colour,
            parent_cur: None,
            skip,
            rng,
            quads: &mut quads,
            model_draws: &mut model_draws,
            triangles: &mut triangles,
            refractions: &mut refractions,
            screen: self.screen_scale,
            heads: Vec::new(),
            births: Vec::new(),
            unsupported: &mut unsupported,
            catch_up: false,
            flags: &mut flags,
            trail: self.trail,
            user: &mut user,
        };
        self.update_pass(&mut ctx);
        self.draw_pass(&mut ctx, true);
        self.user = user;
        self.unsupported = unsupported;
        self.model_draws = model_draws;
        self.triangles = triangles;
        self.refractions = refractions;
        self.flags = flags;
        // FUN_1404b08e0: time stands still while the instance is paused.
        if !skip && flags[1] == 0 {
            self.time += 0x1000;
            let drained = self.released && self.looping && self.parts.iter().all(Option::is_none);
            if (!self.looping && self.end <= self.time) || drained {
                self.finished = true;
                self.parts.clear();
                for g in &mut self.groups {
                    g.parts.clear();
                }
            }
        }
        quads
    }

    /// The bytes the live parts hold in the exe's particle heap.
    pub fn heap_used(&self) -> usize {
        let entries = &self.dpd.pdata[self.pdata].entries;
        self.groups
            .iter()
            .map(|g| {
                let live = g
                    .parts
                    .iter()
                    .filter(|&&id| self.parts[id].is_some())
                    .count();
                live * part_bytes(&entries[g.entry])
            })
            .sum()
    }

    /// FUN_1404b02f0 / FUN_1404aff20: a new part of `group` at frame 0,
    /// cursors on the first keyframes, create hooks run. A spawned part is
    /// inserted after the group's first part. With a heap limit, a part the
    /// heap cannot hold is not made (FUN_1404af240 returns null).
    fn create(&mut self, group: usize, ctx: &mut Ctx, parent: Option<usize>) -> Option<usize> {
        let entry = &ctx.dpd.pdata[self.pdata].entries[self.groups[group].entry];
        if let Some(limit) = self.heap_limit
            && self.heap_used() + part_bytes(entry) > limit
        {
            return None;
        }
        let serial = self.next_serial;
        self.next_serial += 1;
        let parent = parent.and_then(|id| {
            self.parts
                .get(id)
                .and_then(Option::as_ref)
                .map(|p| (id, p.serial))
        });
        let mut part = Part {
            frame: 0,
            cur: IDENTITY,
            draw: IDENTITY,
            just_created: true,
            vars: vec![0; entry.work_size.saturating_sub(0xa0)],
            cursors: entry.programs.iter().map(|p| p.params).collect(),
            mega: Default::default(),
            mega_model: Default::default(),
            model_filter: Default::default(),
            vertex_override: None,
            ribbons: Default::default(),
            shipoly: Default::default(),
            thunder: Default::default(),
            serial,
            parent,
            restarted: false,
            restart_pending: false,
        };
        for p in &entry.programs {
            programs::create(p, &mut part, ctx);
        }
        let id = match self.parts.iter().position(Option::is_none) {
            Some(free) => {
                self.parts[free] = Some(part);
                free
            }
            None => {
                self.parts.push(Some(part));
                self.parts.len() - 1
            }
        };
        let list = &mut self.groups[group].parts;
        let at = list.len().min(1);
        list.insert(at, id);
        Some(id)
    }

    fn spawn_groups(&mut self, ctx: &mut Ctx) {
        for g in 0..self.groups.len() {
            if self.groups[g].start <= self.time {
                self.groups[g].start = i32::MAX;
                let Some(id) = self.create(g, ctx, None) else {
                    continue;
                };
                if let Some(p) = self.parts[id].as_mut() {
                    p.just_created = false;
                }
            }
        }
    }

    /// Births queued by the program that just ran on part `emitter`: the
    /// children keep the emitter as their parent handle (work +4).
    fn births(&mut self, ctx: &mut Ctx, emitter: usize) {
        for b in std::mem::take(&mut ctx.births) {
            if b.entry >= self.groups.len() {
                continue;
            }
            let Some(id) = self.create(b.entry, ctx, Some(emitter)) else {
                continue;
            };
            if let Some(p) = self.parts[id].as_mut() {
                for (i, v) in b.position.iter().take(b.position_len).enumerate() {
                    p.set_f32(b.position_var + 4 * i, *v);
                }
                if let Some(var) = b.velocity_var {
                    p.set_vec4(var, b.velocity);
                }
                for (offset, value) in b.ints {
                    p.set_i32(offset, value);
                }
            }
        }
    }

    /// Each entry's first part's work variables (empty when it has none).
    fn heads(&self) -> Vec<Vec<u8>> {
        self.groups
            .iter()
            .map(|g| {
                g.parts
                    .first()
                    .and_then(|&id| self.parts[id].as_ref())
                    .map_or_else(Vec::new, |p| p.vars.clone())
            })
            .collect()
    }

    /// The `cur` matrix of part `id`'s parent while that part is alive.
    fn parent_matrix(&self, id: usize) -> Option<Mat> {
        let (pid, serial) = self.parts.get(id)?.as_ref()?.parent?;
        self.parts
            .get(pid)?
            .as_ref()
            .filter(|p| p.serial == serial)
            .map(|p| p.cur)
    }

    /// Cursor advance: when the next keyframe's time word equals the part
    /// frame, it becomes current (the word may lie past the keyframes, as
    /// in the exe).
    fn advance(dpd: &Dpd, part: &mut Part, j: usize, p: &Program) {
        let next = part.cursors[j] + p.param_size;
        if u32_at(&dpd.bytes, next).is_ok_and(|t| t == part.frame) {
            part.cursors[j] = next;
        }
    }

    /// FUN_1404b0fd0: spawn due groups, then run every update-only program
    /// over each group's parts.
    fn update_pass(&mut self, ctx: &mut Ctx) {
        self.spawn_groups(ctx);
        // The programs are read from the effect's own description, which the
        // passes do not change (`ctx.dpd` is the instance's `dpd`).
        let dpd = ctx.dpd;
        for g in 0..self.groups.len() {
            let programs = &dpd.pdata[self.pdata].entries[self.groups[g].entry].programs;
            for (j, p) in programs.iter().enumerate() {
                if !programs::has_update(p.kind) || programs::has_draw(p.kind) {
                    continue;
                }
                let mut snapshot = std::mem::take(&mut self.snapshot);
                snapshot.clear();
                snapshot.extend_from_slice(&self.groups[g].parts);
                for &id in &snapshot {
                    let parent_cur = self.parent_matrix(id);
                    let Some(part) = self.parts[id].as_mut() else {
                        continue;
                    };
                    if part.just_created {
                        continue;
                    }
                    if ctx.flags[1] == 0 && part.frame & 1 == 0 && part.restart_pending {
                        Self::restart(part, programs, ctx);
                    }
                    Self::advance(ctx.dpd, part, j, p);
                    let cursor = part.cursors[j];
                    ctx.parent_cur = parent_cur;
                    if ctx.flags[1] == 0 || p.kind == programs::MNG_FLAG {
                        programs::update(p, cursor, part, ctx);
                    }
                    self.births(ctx, id);
                }
                self.snapshot = snapshot;
            }
        }
    }

    /// FUN_1404b09e0: programs with a draw function (updating first when
    /// they have one), then the frame advance and lifetime check.
    fn draw_pass(&mut self, ctx: &mut Ctx, draw: bool) {
        let dpd = ctx.dpd;
        for g in 0..self.groups.len() {
            if self.groups[g].parts.is_empty() {
                continue;
            }
            let programs = &dpd.pdata[self.pdata].entries[self.groups[g].entry].programs;
            for (j, p) in programs.iter().enumerate() {
                if !programs::has_draw(p.kind) {
                    continue;
                }
                let mut snapshot = std::mem::take(&mut self.snapshot);
                snapshot.clear();
                snapshot.extend_from_slice(&self.groups[g].parts);
                for &id in &snapshot {
                    let parent_cur = self.parent_matrix(id);
                    if p.kind == thunder::KIND {
                        ctx.heads = self.heads();
                    }
                    let Some(part) = self.parts[id].as_mut() else {
                        continue;
                    };
                    if part.just_created {
                        continue;
                    }
                    let update = programs::has_update(p.kind);
                    if update && ctx.flags[1] == 0 && part.frame & 1 == 0 && part.restart_pending {
                        Self::restart(part, programs, ctx);
                    }
                    Self::advance(ctx.dpd, part, j, p);
                    let cursor = part.cursors[j];
                    ctx.parent_cur = parent_cur;
                    if update && ctx.flags[1] == 0 {
                        programs::update(p, cursor, part, ctx);
                    }
                    if draw {
                        programs::draw(p, cursor, part, ctx);
                    }
                }
                self.snapshot = snapshot;
            }
            let paused = ctx.flags[1] != 0;
            for &id in &self.groups[g].parts {
                let Some(part) = self.parts[id].as_mut() else {
                    continue;
                };
                if !ctx.skip && !paused {
                    if part.just_created {
                        part.just_created = false;
                    } else {
                        part.frame = next_frame(part.frame);
                    }
                } else if ctx.skip && !paused && !part.just_created {
                    part.frame |= 1;
                }
            }
        }
        if ctx.skip || ctx.flags[1] != 0 {
            return;
        }
        self.lifetime(ctx);
    }

    /// The tail of FUN_1404b09e0: a part at its entry's loop end restarts
    /// (and is caught up to the loop start); any other part at or past the
    /// entry's total frame is destroyed. A released looping instance whose
    /// parts all live forever loses them at once.
    fn lifetime(&mut self, ctx: &mut Ctx) {
        let mut totals = 0u32;
        let dpd = ctx.dpd;
        for g in 0..self.groups.len() {
            let entry = &dpd.pdata[self.pdata].entries[self.groups[g].entry];
            let total = entry.total_frame as u32;
            let (loop_start, loop_end) = (entry.loop_start, entry.loop_end);
            let looped = loop_start < NO_LOOP && loop_end < NO_LOOP;
            let programs = &entry.programs;
            let mut keep = std::mem::take(&mut self.kept);
            keep.clear();
            let mut snapshot = std::mem::take(&mut self.snapshot);
            snapshot.clear();
            snapshot.extend_from_slice(&self.groups[g].parts);
            for &id in &snapshot {
                let Some(part) = self.parts[id].as_mut() else {
                    continue;
                };
                if !self.released && looped && loop_end <= part.frame as i32 {
                    Self::restart(part, programs, ctx);
                    ctx.catch_up = true;
                    if loop_start == 0 {
                        // FUN_1404b0550: one update at frame 0, then the
                        // next even update restarts the part again.
                        self.catch_up_tick(id, programs, ctx);
                        ctx.catch_up = false;
                        if let Some(part) = self.parts[id].as_mut() {
                            part.restart_pending = true;
                        }
                    } else {
                        while self.parts[id]
                            .as_ref()
                            .is_some_and(|p| (p.frame as i32) < loop_start)
                        {
                            self.catch_up_tick(id, programs, ctx);
                        }
                        ctx.catch_up = false;
                    }
                    keep.push(id);
                    continue;
                }
                totals |= total;
                if total <= part.frame && !part.just_created {
                    if let Some(mut part) = self.parts[id].take() {
                        for p in programs {
                            programs::destroy(p, &mut part, ctx);
                        }
                    }
                } else {
                    keep.push(id);
                }
            }
            self.snapshot = snapshot;
            self.kept = std::mem::replace(&mut self.groups[g].parts, keep);
        }
        if self.looping && self.released && totals == NO_LOOP as u32 {
            for g in 0..self.groups.len() {
                let entry = &ctx.dpd.pdata[self.pdata].entries[self.groups[g].entry];
                let programs = entry.programs.clone();
                for id in std::mem::take(&mut self.groups[g].parts) {
                    if let Some(mut part) = self.parts[id].take() {
                        for p in &programs {
                            programs::destroy(p, &mut part, ctx);
                        }
                    }
                }
            }
        }
    }

    /// FUN_1404b0120: frame 0, cursors back on the first keyframes, the
    /// programs' restart hooks (table +0x40) run.
    fn restart(part: &mut Part, programs: &[Program], ctx: &mut Ctx) {
        part.frame = 0;
        part.restarted = true;
        part.restart_pending = false;
        for (j, p) in programs.iter().enumerate() {
            part.cursors[j] = p.params;
            programs::restart(p, part, ctx);
        }
    }

    /// FUN_1404b0550 (and the catch-up loop of FUN_1404b09e0): every
    /// program's update once (except those listed at PTR_FUN_140779990),
    /// then the frame advance.
    fn catch_up_tick(&mut self, id: usize, programs: &[Program], ctx: &mut Ctx) {
        let parent_cur = self.parent_matrix(id);
        for (j, p) in programs.iter().enumerate() {
            let Some(part) = self.parts[id].as_mut() else {
                return;
            };
            Self::advance(ctx.dpd, part, j, p);
            if programs::has_update(p.kind) && !programs::skips_catch_up(p.kind) {
                if p.kind == thunder::KIND {
                    let heads = self.heads();
                    ctx.heads = heads;
                }
                let Some(part) = self.parts[id].as_mut() else {
                    return;
                };
                let cursor = part.cursors[j];
                ctx.parent_cur = parent_cur;
                programs::update(p, cursor, part, ctx);
                self.births(ctx, id);
            }
        }
        if let Some(part) = self.parts[id].as_mut() {
            part.frame = next_frame(part.frame);
        }
    }
}

/// A part's block in the particle heap (FUN_1404b02f0's FUN_1404af240
/// request: the work block and one cursor word pair per program, rounded
/// to 16 bytes, plus the block header).
fn part_bytes(entry: &data::object_effect::Entry) -> usize {
    ((entry.work_size + 8 * entry.programs.len() + 0xf) & !0xf) + 0x10
}

/// A part frame one tick on, saturating at [`FRAME_CAP`].
fn next_frame(frame: u32) -> u32 {
    ((frame + 0x1000) & 0xffff_f000).min(FRAME_CAP)
}

/// ec20 composed with the PDATA local transform (FUN_1404b1280 order).
fn mul_world(world: &Mat, local: &Mat) -> Mat {
    math::mul(world, local)
}

/// The families of programs a tool sorting effects by look can tell
/// apart: lightning bolts (pppKeThunder), trails (the tails, the swing's
/// polygon trail, ribbons) and particle emitters (the mega births).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Lightning,
    Trail,
    Emitter,
}

/// The family of a program kind, when it is one of those.
pub fn family(kind: u32) -> Option<Family> {
    if kind == thunder::KIND {
        Some(Family::Lightning)
    } else if [
        tail::KIND,
        tail2::TAIL_X,
        tail2::TAIL_2,
        tail2::TAIL_2X,
        shipoly::KIND,
        ribbon::KIND,
    ]
    .contains(&kind)
    {
        Some(Family::Trail)
    } else if kind == programs::MEGA_BIRTH || kind == programs::MEGA_BIRTH_MODEL {
        Some(Family::Emitter)
    } else {
        None
    }
}

/// The instance world matrix for translation `t`, radians `r` and scale
/// `s` (FUN_1404b1280: identity â†’ RotX â†’ RotY â†’ RotZ, axes scaled).
pub fn instance_matrix(t: [f32; 3], r: [f32; 3], s: [f32; 3]) -> Mat {
    let mut m = math::rot_radians(&IDENTITY, r);
    for c in 0..3 {
        m[c] = math::scale(m[c], s[c]);
    }
    m[3] = [t[0], t[1], t[2], 1.];
    m
}

pub(crate) fn key_i32(dpd: &Dpd, at: usize) -> i32 {
    i32_at(&dpd.bytes, at).unwrap_or(0)
}
