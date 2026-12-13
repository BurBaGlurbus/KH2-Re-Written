//! [Rewrite debug] The debug menu's views drawn over the field on the HUD
//! canvas: attack volumes (hitboxes) and the bodies they can strike
//! (hurtboxes), the area's trigger zones, damage numbers, enemy HP and a
//! frame-time graph. Shapes are kept in scene space as the frame builds
//! them and projected through the room's 3D camera when the HUD draws, so
//! they sit on the field under the free camera too. Not part of the game.
//!
//! The battle code hands its volumes and hits over through the statics
//! below, only while the matching view is on.
use bevy::prelude::*;
use data::sprite_sequence::Quad;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use visual::field_command_menu;
use visual::gauge::Draw;

/// How far above Sora's feet his damage numbers start (scene units).
pub const SORA_LABEL_HEIGHT: f32 = 150.;
/// A damage number rises this far over its life, in seconds.
const POP_RISE: f32 = 70.;
const POP_SECONDS: f32 = 1.1;
/// Frames the graph keeps.
const GRAPH_FRAMES: usize = 150;
/// Most damage numbers waiting at once.
const MAX_PENDING: usize = 96;

static HITS: AtomicBool = AtomicBool::new(false);
static DAMAGE: AtomicBool = AtomicBool::new(false);

/// The last battle tick's volumes: the player side's attacks, the enemies'
/// live attack shapes (centre, radius, height) and Sora's body.
struct HitFrame {
    attacks: Vec<(Vec3, f32)>,
    enemy: Vec<(Vec3, f32, f32)>,
    body: Vec<(Vec3, f32)>,
}

static FRAME: Mutex<HitFrame> = Mutex::new(HitFrame {
    attacks: Vec::new(),
    enemy: Vec::new(),
    body: Vec::new(),
});
static PENDING: Mutex<Vec<(Vec3, i32, bool)>> = Mutex::new(Vec::new());

pub fn hits_wanted() -> bool {
    HITS.load(Relaxed)
}

/// A battle tick starts: its player-side volumes and Sora's body.
pub fn begin_hits(
    attacks: impl Iterator<Item = (Vec3, f32)>,
    body: impl Iterator<Item = (Vec3, f32)>,
) {
    if let Ok(mut f) = FRAME.lock() {
        f.attacks = attacks.collect();
        f.body = body.collect();
        f.enemy.clear();
    }
}

/// An enemy's live attack shapes this tick.
pub fn note_enemy_attacks(shapes: impl Iterator<Item = (Vec3, f32, f32)>) {
    if let Ok(mut f) = FRAME.lock() {
        f.enemy.extend(shapes);
    }
}

/// A counted hit's damage at `at` (scene space); `to_sora` for his own.
pub fn note_damage(at: Vec3, amount: i32, to_sora: bool) {
    if !DAMAGE.load(Relaxed) {
        return;
    }
    if let Ok(mut p) = PENDING.lock()
        && p.len() < MAX_PENDING
    {
        p.push((at, amount, to_sora));
    }
}

/// Which views are on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Views {
    pub hitboxes: bool,
    pub zones: bool,
    pub damage: bool,
    pub enemy_hp: bool,
    pub graph: bool,
}

impl Views {
    pub fn any(self) -> bool {
        self.hitboxes || self.zones || self.damage || self.enemy_hp || self.graph
    }
}

/// A shape in scene space.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Sphere {
        centre: Vec3,
        radius: f32,
    },
    /// Upright, from `centre.y - half` to `centre.y + half`.
    Cylinder {
        centre: Vec3,
        radius: f32,
        half: f32,
    },
    /// Turned `yaw` about Y.
    Box {
        centre: Vec3,
        half: Vec3,
        yaw: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub rgba: [f32; 4],
}

/// Text at a place in scene space, centred.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub at: Vec3,
    pub text: Vec<u8>,
    pub rgba: [f32; 4],
    pub size: f32,
}

/// What the HUD draws this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub shapes: Vec<Mark>,
    pub labels: Vec<Label>,
    /// Frame times in milliseconds, oldest first.
    pub graph: Option<Vec<f32>>,
}

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.labels.is_empty() && self.graph.is_none()
    }
}

struct Pop {
    at: Vec3,
    text: Vec<u8>,
    age: f32,
    to_sora: bool,
}

/// The views' running state.
#[derive(Default)]
pub struct State {
    pops: Vec<Pop>,
    frames: VecDeque<f32>,
}

const ATTACK: [f32; 4] = [1.0, 0.55, 0.15, 0.95];
const ENEMY_ATTACK: [f32; 4] = [1.0, 0.18, 0.18, 0.95];
const SORA_BODY: [f32; 4] = [0.30, 0.85, 1.0, 0.85];
const ENEMY_BODY: [f32; 4] = [1.0, 0.90, 0.25, 0.80];
const ZONE: [f32; 4] = [0.35, 1.0, 0.45, 0.80];
/// Font colours (its sheet is dim and is brightened).
const DAMAGE_TEXT: [f32; 4] = [1.80, 1.70, 1.20, 1.];
const SORA_DAMAGE_TEXT: [f32; 4] = [1.90, 0.55, 0.50, 1.];
const HP_TEXT: [f32; 4] = [1.40, 1.40, 1.40, 1.];

/// Builds this frame's marks from the views that are on; `dt` in real
/// seconds.
pub fn build(
    views: Views,
    state: &mut State,
    area: Option<&super::AreaRes>,
    gallery: &super::enemy_gallery::EnemyGallery,
    dt: f32,
) -> Marks {
    HITS.store(views.hitboxes, Relaxed);
    DAMAGE.store(views.damage, Relaxed);
    let mut marks = Marks::default();
    if views.hitboxes {
        if let Ok(f) = FRAME.lock() {
            for &(centre, radius) in &f.attacks {
                marks.shapes.push(Mark {
                    shape: Shape::Sphere { centre, radius },
                    rgba: ATTACK,
                });
            }
            for &(centre, radius, height) in &f.enemy {
                marks.shapes.push(Mark {
                    shape: upright(centre, radius, height),
                    rgba: ENEMY_ATTACK,
                });
            }
            for &(centre, radius) in &f.body {
                marks.shapes.push(Mark {
                    shape: Shape::Sphere { centre, radius },
                    rgba: SORA_BODY,
                });
            }
        }
        for actor in &gallery.actors {
            let Some(b) = actor.battle.as_ref().filter(|b| b.brain.alive()) else {
                continue;
            };
            for t in &b.pose.targets {
                marks.shapes.push(Mark {
                    shape: upright(t.centre, t.radius, t.height),
                    rgba: ENEMY_BODY,
                });
            }
        }
    } else if let Ok(mut f) = FRAME.lock() {
        f.attacks.clear();
        f.enemy.clear();
        f.body.clear();
    }
    if views.zones
        && let Some(a) = area
    {
        for object in &a.current.state.objects {
            for z in &object.zones {
                // Zones are in the game's space (Y down): (x, -y, -z).
                let centre = crate::test_room::room_area::from_world(z.center);
                let half = Vec3::new(z.half[0].abs(), z.half[1].abs(), z.half[2].abs());
                let shape = match z.shape {
                    ::area::zone::Shape::Cylinder => Shape::Cylinder {
                        centre,
                        radius: half.x,
                        half: half.y,
                    },
                    ::area::zone::Shape::Infinity => Shape::Box {
                        centre,
                        half: Vec3::new(half.x, 2000., half.z),
                        yaw: -z.rot_y,
                    },
                    ::area::zone::Shape::Box => Shape::Box {
                        centre,
                        half,
                        yaw: -z.rot_y,
                    },
                };
                marks.shapes.push(Mark { shape, rgba: ZONE });
            }
        }
    }
    if views.damage {
        if let Ok(mut p) = PENDING.lock() {
            for (at, amount, to_sora) in p.drain(..) {
                state.pops.push(Pop {
                    at,
                    text: super::text(&amount.to_string()),
                    age: 0.,
                    to_sora,
                });
            }
        }
        for pop in &mut state.pops {
            pop.age += dt;
        }
        state.pops.retain(|p| p.age < POP_SECONDS);
        for pop in &state.pops {
            let t = pop.age / POP_SECONDS;
            let fade = ((1. - t) / 0.3).min(1.);
            let base = if pop.to_sora {
                SORA_DAMAGE_TEXT
            } else {
                DAMAGE_TEXT
            };
            // A quick swell as it appears, then it rises and fades.
            let swell = 1. + 0.35 * (1. - (pop.age / 0.12).min(1.));
            marks.labels.push(Label {
                at: pop.at + Vec3::Y * (POP_RISE * (1. - (1. - t) * (1. - t))),
                text: pop.text.clone(),
                rgba: [base[0], base[1], base[2], fade],
                size: 15. * swell,
            });
        }
    } else {
        state.pops.clear();
        if let Ok(mut p) = PENDING.lock() {
            p.clear();
        }
    }
    if views.enemy_hp {
        for actor in &gallery.actors {
            let Some(b) = actor.battle.as_ref().filter(|b| b.brain.alive()) else {
                continue;
            };
            let top = b
                .pose
                .targets
                .iter()
                .map(|t| t.centre.y + t.radius.max(t.height * 0.5))
                .fold(None, |m: Option<f32>, y| Some(m.map_or(y, |m| m.max(y))))
                .unwrap_or(actor.position.y + 120.);
            let at = Vec3::new(actor.position.x, top + 25., actor.position.z);
            marks.labels.push(Label {
                at,
                text: super::text(&format!(
                    "HP {} / {}",
                    b.brain.hp().max(0),
                    b.assets.stats.max_hp
                )),
                rgba: HP_TEXT,
                size: 11.,
            });
        }
    }
    if views.graph {
        state.frames.push_back(dt * 1000.);
        while state.frames.len() > GRAPH_FRAMES {
            state.frames.pop_front();
        }
        marks.graph = Some(state.frames.iter().copied().collect());
    } else {
        state.frames.clear();
    }
    marks
}

/// A target or attack shape: a sphere when it has no height, else upright.
fn upright(centre: Vec3, radius: f32, height: f32) -> Shape {
    if height <= 0. {
        Shape::Sphere { centre, radius }
    } else {
        Shape::Cylinder {
            centre,
            radius,
            half: height * 0.5,
        }
    }
}

/// The room's camera, for projecting scene points onto the HUD canvas.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub view: Mat4,
    /// 1 / tan(half the vertical field of view).
    pub focal: f32,
    pub near: f32,
    /// Window width over height.
    pub aspect: f32,
}

impl Eye {
    pub fn new(camera: &GlobalTransform, projection: &Projection, aspect: f32) -> Option<Self> {
        let Projection::Perspective(p) = projection else {
            return None;
        };
        Some(Self {
            view: camera.to_matrix().inverse(),
            focal: 1. / (p.fov * 0.5).tan(),
            near: p.near.max(0.01),
            aspect: aspect.max(0.1),
        })
    }

    /// A scene point on the canvas (layout units: 416 high, x 0..512 the
    /// 4:3 middle), or none behind the camera.
    fn project(&self, p: Vec3) -> Option<[f32; 2]> {
        let v = self.view.transform_point3(p);
        if v.z > -self.near {
            return None;
        }
        let x = self.focal / self.aspect * v.x / -v.z;
        let y = self.focal * v.y / -v.z;
        Some([256. + x * 208. * self.aspect, 208. - y * 208.])
    }
}

fn quad(corners: [[f32; 2]; 4], colors: [[f32; 4]; 4]) -> Quad {
    Quad {
        corners,
        uv: [0, 0, 1, 1],
        colors,
        blend: 0,
    }
}

fn rect(r: [f32; 4], rgba: [f32; 4]) -> Quad {
    let [x0, y0, x1, y1] = r;
    quad([[x0, y0], [x1, y0], [x0, y1], [x1, y1]], [rgba; 4])
}

fn stroke(a: [f32; 2], b: [f32; 2], w: f32, rgba: [f32; 4]) -> Quad {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len * w / 2., dx / len * w / 2.);
    quad(
        [
            [a[0] + nx, a[1] + ny],
            [b[0] + nx, b[1] + ny],
            [a[0] - nx, a[1] - ny],
            [b[0] - nx, b[1] - ny],
        ],
        [rgba; 4],
    )
}

/// Segments of a shape in scene space.
fn segments(shape: &Shape) -> Vec<(Vec3, Vec3)> {
    const SIDES: usize = 20;
    let ring = |centre: Vec3, radius: f32, axes: (Vec3, Vec3)| {
        (0..SIDES)
            .map(move |k| {
                let a = |k: usize| {
                    let t = k as f32 / SIDES as f32 * std::f32::consts::TAU;
                    centre + (axes.0 * t.cos() + axes.1 * t.sin()) * radius
                };
                (a(k), a(k + 1))
            })
            .collect::<Vec<_>>()
    };
    match *shape {
        Shape::Sphere { centre, radius } => {
            let mut s = ring(centre, radius, (Vec3::X, Vec3::Z));
            s.extend(ring(centre, radius, (Vec3::X, Vec3::Y)));
            s.extend(ring(centre, radius, (Vec3::Z, Vec3::Y)));
            s
        }
        Shape::Cylinder {
            centre,
            radius,
            half,
        } => {
            let (lo, hi) = (centre - Vec3::Y * half, centre + Vec3::Y * half);
            let mut s = ring(lo, radius, (Vec3::X, Vec3::Z));
            s.extend(ring(hi, radius, (Vec3::X, Vec3::Z)));
            for k in 0..4 {
                let t = k as f32 * std::f32::consts::FRAC_PI_2;
                let d = Vec3::new(t.cos(), 0., t.sin()) * radius;
                s.push((lo + d, hi + d));
            }
            s
        }
        Shape::Box { centre, half, yaw } => {
            let turn = Quat::from_rotation_y(yaw);
            let corner = |x: f32, y: f32, z: f32| centre + turn * (half * Vec3::new(x, y, z));
            let mut s = Vec::new();
            for &(a, b) in &[
                ((-1., -1., -1.), (1., -1., -1.)),
                ((1., -1., -1.), (1., -1., 1.)),
                ((1., -1., 1.), (-1., -1., 1.)),
                ((-1., -1., 1.), (-1., -1., -1.)),
                ((-1., 1., -1.), (1., 1., -1.)),
                ((1., 1., -1.), (1., 1., 1.)),
                ((1., 1., 1.), (-1., 1., 1.)),
                ((-1., 1., 1.), (-1., 1., -1.)),
                ((-1., -1., -1.), (-1., 1., -1.)),
                ((1., -1., -1.), (1., 1., -1.)),
                ((1., -1., 1.), (1., 1., 1.)),
                ((-1., -1., 1.), (-1., 1., 1.)),
            ] {
                s.push((corner(a.0, a.1, a.2), corner(b.0, b.1, b.2)));
            }
            s
        }
    }
}

/// The marks' draws: lines and the graph on `white`, labels on the system
/// font sheet. `eye` none draws only the graph.
pub fn draws(
    marks: &Marks,
    eye: Option<&Eye>,
    white: usize,
    font_sheet: usize,
    widths: &[u8],
) -> Vec<Draw> {
    let font = field_command_menu::Font { widths, pad: 1 };
    let mut shapes = Vec::new();
    let mut glyphs = Vec::new();
    if let Some(eye) = eye {
        for mark in &marks.shapes {
            for (a, b) in segments(&mark.shape) {
                if let (Some(a), Some(b)) = (eye.project(a), eye.project(b)) {
                    shapes.push(stroke(a, b, 1.1, mark.rgba));
                }
            }
        }
        for label in &marks.labels {
            let Some([x, y]) = eye.project(label.at) else {
                continue;
            };
            let w = field_command_menu::text_width(&label.text, &font, label.size);
            let h = 24. * label.size / 18.;
            // A dark copy one unit down and right keeps it readable.
            let shadow = [0., 0., 0., label.rgba[3] * 0.8];
            glyphs.extend(field_command_menu::text_quads_sized(
                &label.text,
                [x - w / 2. + 1., y - h / 2. + 1.],
                shadow,
                &font,
                label.size,
            ));
            glyphs.extend(field_command_menu::text_quads_sized(
                &label.text,
                [x - w / 2., y - h / 2.],
                label.rgba,
                &font,
                label.size,
            ));
        }
    }
    if let Some(frames) = &marks.graph {
        graph(frames, &font, &mut shapes, &mut glyphs);
    }
    vec![
        Draw::Quads {
            quads: shapes,
            z: 0,
            sheet: white,
        },
        Draw::Quads {
            quads: glyphs,
            z: 0,
            sheet: font_sheet,
        },
    ]
}

/// The frame-time graph at the top right, clear of the menu's first place: a
/// bar per frame (green up to 60 FPS, yellow to 30, red past it), lines at
/// 16.7 and 33.3 ms and the average.
fn graph(
    frames: &[f32],
    font: &field_command_menu::Font,
    shapes: &mut Vec<Quad>,
    glyphs: &mut Vec<Quad>,
) {
    const W: f32 = 150.;
    const H: f32 = 44.;
    const TOP_MS: f32 = 50.;
    let x0 = 512. + visual::gauge::CANVAS_PAD - 8. - W;
    let y0 = 8.;
    shapes.push(rect([x0, y0, x0 + W, y0 + H], [0.02, 0.03, 0.08, 0.72]));
    let bar = W / GRAPH_FRAMES as f32;
    let start = GRAPH_FRAMES.saturating_sub(frames.len());
    for (i, &ms) in frames.iter().enumerate() {
        let h = (ms / TOP_MS).min(1.) * H;
        let x = x0 + (start + i) as f32 * bar;
        let colour = if ms <= 17.5 {
            [0.35, 0.95, 0.45, 0.9]
        } else if ms <= 34. {
            [1.0, 0.85, 0.25, 0.9]
        } else {
            [1.0, 0.30, 0.25, 0.9]
        };
        shapes.push(rect([x, y0 + H - h, x + bar.max(0.6), y0 + H], colour));
    }
    for ms in [1000. / 60., 1000. / 30.] {
        let y = y0 + H - ms / TOP_MS * H;
        shapes.push(rect([x0, y, x0 + W, y + 0.6], [1., 1., 1., 0.35]));
    }
    let recent = &frames[frames.len().saturating_sub(30)..];
    if !recent.is_empty() {
        let avg = recent.iter().sum::<f32>() / recent.len() as f32;
        let label = super::text(&format!("{:.0} FPS  {:.1} ms", 1000. / avg.max(0.01), avg));
        glyphs.extend(field_command_menu::text_quads_sized(
            &label,
            [x0 + 3., y0 + 1.],
            [1.4, 1.4, 1.4, 1.],
            font,
            9.,
        ));
    }
}
