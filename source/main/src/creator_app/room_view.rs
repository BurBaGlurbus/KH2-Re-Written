//! A project's own view: the game's test room in 3D, as Play starts it
//! (the arena the room builds, Sora, Donald and Goofy beside him and the
//! Shadow in front), drawn with the game's own models read from the
//! install and rendered off-screen like the step pages' preview. The
//! camera flies: drag to look around, W A S D to move, Q and E down and
//! up, Shift faster, the wheel moves ahead. A panel on the right says what
//! is in the room when testing begins; Donald and Goofy can be left out,
//! kept in the project's `mod.json` (`test_room`) and given to the game as
//! its `KH2RW_PARTY` list when Play starts it. [rewrite design: the
//! original has no editor]
use super::theme::{self, Btn, Ctx, Icon};
use super::{Kit, Place, Rect, Seg, Tool, Ui, inside, pages};
use crate::launcher::paint::Face;
use crate::test_room::{AddFogged, FogMaterial, spawn_model};
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::NoIndirectDrawing;
use data::model_inspection::InspectionModel;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use visual::overlay::Ui2dFrame;

/// Free of the game's layers and the preview's (12).
const LAYER: usize = 13;
/// The test room's arena, as its config builds it (`half_size`,
/// `wall_height`, `tile`).
const ARENA: [f32; 3] = [4500., 800., 300.];
/// The camera's vertical field of view.
const FOV: f32 = 50.;
/// How fast the camera flies (units a second; Shift: times `FAST`).
const SPEED: f32 = 700.;
const FAST: f32 = 2.6;
/// The largest picture rendered (past it the picture is scaled up).
const MOST: [u32; 2] = [1920, 1200];

/// Who is in the test room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Sora,
    Donald,
    Goofy,
    Shadow,
}

impl Who {
    pub const ALL: [Who; 4] = [Who::Sora, Who::Donald, Who::Goofy, Who::Shadow];

    pub fn name(self) -> &'static str {
        match self {
            Who::Sora => "Sora",
            Who::Donald => "Donald",
            Who::Goofy => "Goofy",
            Who::Shadow => "Shadow",
        }
    }

    /// The object model (`obj/NAME.mdlx`).
    fn model(self) -> &'static str {
        match self {
            Who::Sora => "P_EX100",
            Who::Donald => "P_EX020",
            Who::Goofy => "P_EX030",
            Who::Shadow => "M_EX020",
        }
    }

    /// Where it stands (the room's spawn and the Shadow 250 ahead) and
    /// which way it faces.
    fn place(self) -> (Vec3, f32) {
        use std::f32::consts::PI;
        match self {
            Who::Sora => (Vec3::new(0., 0., 600.), PI),
            Who::Donald => (Vec3::new(-140., 0., 700.), PI),
            Who::Goofy => (Vec3::new(140., 0., 700.), PI),
            Who::Shadow => (Vec3::new(0., 0., 350.), 0.),
        }
    }

    /// How tall it stands, for its name tag.
    fn height(self) -> f32 {
        match self {
            Who::Shadow => 78.,
            Who::Donald => 86.,
            _ => 165.,
        }
    }

    /// The party place it takes (Donald 0, Goofy 1).
    fn member(self) -> Option<usize> {
        match self {
            Who::Donald => Some(0),
            Who::Goofy => Some(1),
            _ => None,
        }
    }

    fn note(self) -> &'static str {
        match self {
            Who::Sora => "You play as Sora",
            Who::Donald | Who::Goofy => "In the party",
            Who::Shadow => "Endless HP, to try moves on",
        }
    }
}

/// The view's state the Studio keeps.
pub struct View {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// The pasted picture, and its size.
    pub sheet: Option<usize>,
    pub size: [u32; 2],
    /// A drag on the picture: where the mouse was, and whether it moved.
    look: Option<([f32; 2], bool)>,
    /// The camera moves (keys held, a drag): draw every frame.
    pub moving: bool,
    pub selected: Option<Who>,
    /// The open project's party (Donald, Goofy), and when it was read.
    party: Option<(PathBuf, [bool; 2], f32)>,
    /// What is being read, or why it cannot be shown.
    pub status: String,
    /// The characters are in.
    pub ready: bool,
    /// The panel on the right is closed (a small button opens it).
    pub panel_hidden: bool,
}

impl View {
    pub fn new() -> Self {
        let mut v = Self {
            eye: Vec3::ZERO,
            yaw: 0.,
            pitch: 0.,
            sheet: None,
            size: [1280, 720],
            look: None,
            moving: false,
            selected: None,
            party: None,
            status: String::new(),
            ready: false,
            panel_hidden: false,
        };
        v.home();
        v
    }

    /// Behind Sora and a little above, the room ahead.
    pub fn home(&mut self) {
        self.look_from(Vec3::new(-430., 330., 1180.), Vec3::new(20., 60., 470.));
    }

    fn look_from(&mut self, eye: Vec3, at: Vec3) {
        let d = (at - eye).normalize_or(Vec3::NEG_Z);
        self.eye = eye;
        self.pitch = d.y.clamp(-1., 1.).asin();
        self.yaw = (-d.x).atan2(-d.z);
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::new(
            -self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
    }
}

/// Set when the page draws the view this frame, with its size in window
/// pixels: the next frame renders it only then, at that size.
static SHOWN: AtomicBool = AtomicBool::new(false);
static SHOWN_SIZE: [AtomicU32; 2] = [AtomicU32::new(1280), AtomicU32::new(720)];

/// The project's party: whether Donald and Goofy are in the test room.
pub fn party(folder: &Path) -> [bool; 2] {
    let m = pages::load(&folder.join("mod.json"));
    let on = |who: &str| {
        m.get("test_room")
            .and_then(|t| t.get(who))
            .and_then(Value::as_bool)
            .unwrap_or(true)
    };
    [on("donald"), on("goofy")]
}

/// The game's party list for the project's test room (`KH2RW_PARTY`);
/// None when both are in (the game's own default).
pub fn party_env(folder: &Path) -> Option<String> {
    match party(folder) {
        [true, true] => None,
        [donald, goofy] => {
            let names: Vec<&str> = [(donald, Who::Donald), (goofy, Who::Goofy)]
                .into_iter()
                .filter(|(on, _)| *on)
                .map(|(_, w)| w.model())
                .collect();
            // (A list of nothing: the game's reader keeps no names.)
            Some(if names.is_empty() {
                ",".into()
            } else {
                names.join(",")
            })
        }
    }
}

/// The open project's party, read again once a second (Undo may change
/// it).
fn party_now(k: &mut Kit) -> [bool; 2] {
    let Some(folder) = super::current_project(k) else {
        return [true, true];
    };
    match &k.room.party {
        Some((f, p, at)) if *f == folder && k.now - at < 1. => *p,
        _ => {
            let p = party(&folder);
            k.room.party = Some((folder, p, k.now));
            p
        }
    }
}

/// Donald (0) or Goofy (1) in or out of the open project's test room.
pub fn toggle(k: &mut Kit, member: usize) {
    let Some(folder) = super::current_project(k) else {
        return;
    };
    let mut p = party(&folder);
    let Some(on) = p.get_mut(member) else {
        return;
    };
    *on = !*on;
    let file = folder.join("mod.json");
    super::remember(&file);
    let mut m = pages::load(&file);
    let key = if member == 0 { "donald" } else { "goofy" };
    pages::set(
        &mut m,
        &[Seg::Key("test_room"), Seg::Key(key)],
        Some(json!(p[member])),
    );
    if let Err(why) = pages::save(&file, &m) {
        super::actions::fail(k, "The test room could not be saved.", why, None);
        return;
    }
    k.room.party = Some((folder, p, k.now));
    let who = if member == 0 { "Donald" } else { "Goofy" };
    super::actions::toast(
        k,
        if p[member] {
            format!("{who} joins when testing begins.")
        } else {
            format!("{who} stays out of the test room.")
        },
        Some(super::Undo::Studio),
    );
}

/// The view is the centre of the window now (a project open, nothing of
/// it open on a step page).
pub fn showing(k: &Kit) -> bool {
    k.place == Place::Studio
        && k.tool == Tool::Project
        && !k.store.classic
        && k.flow.is_none()
        && !k.picker
        && !k.things_open
        && super::current_project(k).is_some()
}

/// The view's rectangle.
pub fn rect(k: &Kit) -> Rect {
    super::Layout::of(k).center
}

/// The panel over the view's right side.
fn panel_rect(r: Rect) -> Rect {
    let w = 286f32.min(r[2] * 0.42);
    [r[0] + r[2] - w - 14., r[1] + 14., w, (r[3] - 28.).min(470.)]
}

/// Where a point of the room is on the picture `r` (none: behind the
/// camera).
fn on_screen(v: &View, r: Rect, p: Vec3) -> Option<[f32; 2]> {
    let aspect = r[2] / r[3].max(1.);
    let proj = Mat4::perspective_rh(FOV.to_radians(), aspect, 1., 100_000.);
    let view = Mat4::look_to_rh(v.eye, v.forward(), Vec3::Y);
    let clip = proj * view * p.extend(1.);
    if clip.w <= 1. {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    Some([
        r[0] + (ndc.x * 0.5 + 0.5) * r[2],
        r[1] + (0.5 - ndc.y * 0.5) * r[3],
    ])
}

/// The names over the heads shown now: who, and where the tag points.
fn tags(k: &Kit, r: Rect, party: [bool; 2]) -> Vec<(Who, [f32; 2])> {
    Who::ALL
        .into_iter()
        .filter(|w| w.member().is_none_or(|i| party[i]))
        .filter_map(|w| {
            let (at, _) = w.place();
            on_screen(&k.room, r, at + Vec3::Y * (w.height() + 18.)).map(|s| (w, s))
        })
        .filter(|(_, s)| inside(r, *s))
        .collect()
}

/// The mouse and keys on the view; true when the mouse was taken.
pub fn input(
    k: &mut Kit,
    keys: &ButtonInput<KeyCode>,
    buttons: &ButtonInput<MouseButton>,
    m: super::Mouse,
) -> bool {
    k.room.moving = false;
    if !showing(k) || super::covered(k) {
        k.room.look = None;
        return false;
    }
    let party = party_now(k);
    let r = rect(k);
    let dt = k.dt;
    // Flying.
    let v = &mut k.room;
    let held = |code: KeyCode| keys.pressed(code);
    let fwd = v.forward();
    let right = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
    let mut go = Vec3::ZERO;
    if held(KeyCode::KeyW) {
        go += fwd;
    }
    if held(KeyCode::KeyS) {
        go -= fwd;
    }
    if held(KeyCode::KeyD) {
        go += right;
    }
    if held(KeyCode::KeyA) {
        go -= right;
    }
    if held(KeyCode::KeyE) {
        go += Vec3::Y;
    }
    if held(KeyCode::KeyQ) {
        go -= Vec3::Y;
    }
    let fast = if m.shift { FAST } else { 1. };
    if go != Vec3::ZERO && !m.ctrl {
        v.eye += go.normalize() * SPEED * fast * dt;
        v.moving = true;
    }
    let Some(at) = m.at else {
        clamp(v);
        return false;
    };
    // What floats over the view (its panel, a note, the game's card) keeps
    // its own clicks.
    let over = inside(r, at)
        && (v.panel_hidden || !inside(panel_rect(r), at))
        && !k.regions.iter().any(|(region, _)| inside(*region, at));
    if over && m.wheel != 0. {
        v.eye += fwd * m.wheel * 160. * fast;
    }
    let right_down = buttons.pressed(MouseButton::Right);
    if over && (m.pressed || buttons.just_pressed(MouseButton::Right)) {
        v.look = Some((at, false));
    }
    let mut took = over && (m.pressed || m.right || m.wheel != 0.);
    if let Some((from, moved)) = v.look {
        if m.down || right_down {
            let (dx, dy) = (at[0] - from[0], at[1] - from[1]);
            if dx != 0. || dy != 0. {
                v.yaw -= dx * 0.006;
                v.pitch = (v.pitch - dy * 0.006).clamp(-1.45, 1.45);
                let moved = moved || dx.abs() + dy.abs() > 2.;
                v.look = Some((at, moved));
                v.moving = true;
            }
            took = true;
        } else {
            v.look = None;
            // A click without a drag picks who is under it.
            if !moved {
                let picked = tags(k, r, party)
                    .into_iter()
                    .map(|(w, s)| (w, (s[0] - at[0]).hypot(s[1] - at[1] + 40.)))
                    .filter(|(_, d)| *d < 70.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(w, _)| w);
                k.room.selected = picked;
            }
            took = true;
        }
    }
    clamp(&mut k.room);
    took
}

fn clamp(v: &mut View) {
    let s = ARENA[0] - 80.;
    v.eye.x = v.eye.x.clamp(-s, s);
    v.eye.z = v.eye.z.clamp(-s, s);
    v.eye.y = v.eye.y.clamp(15., 3000.);
}

pub fn draw(k: &Kit, c: &mut Ctx, m: Rect, folder: &Path) {
    c.fill(m, theme::BG_LOW, 1.);
    let v = &k.room;
    let party = k
        .room
        .party
        .as_ref()
        .filter(|(f, ..)| f == folder)
        .map_or_else(|| party(folder), |p| p.1);
    match v.sheet {
        Some(sheet) if v.status.is_empty() || v.ready => {
            c.picture(m, sheet, v.size);
            SHOWN.store(true, Relaxed);
            let size = |w: f32, most: u32| ((w * c.px).round().max(16.) as u32).min(most);
            SHOWN_SIZE[0].store(size(m[2], MOST[0]), Relaxed);
            SHOWN_SIZE[1].store(size(m[3], MOST[1]), Relaxed);
        }
        _ => {
            // The first frame asks for the view; the next has a picture.
            SHOWN.store(true, Relaxed);
            let words = if v.status.is_empty() {
                "Setting up the test room..."
            } else {
                v.status.as_str()
            };
            c.write(
                Face::Plain,
                14.,
                [m[0] + m[2] / 2., m[1] + m[3] / 2. - 8.],
                0.5,
                words,
                theme::SOFT,
                1.,
            );
        }
    }
    // The names over their heads.
    for (who, s) in tags(k, m, party) {
        let on = v.selected == Some(who);
        let words = who.name();
        let w = c.measure(Face::Body, 12.5, words) + 18.;
        let t = [s[0] - w / 2., s[1] - 22., w, 22.];
        c.round(t, 11., if on { theme::ACCENT } else { 0x0b0d12 }, 0.82);
        let ty = c.mid(t[1], t[3], 12.5);
        c.write(
            Face::Body,
            12.5,
            [s[0], ty],
            0.5,
            words,
            if on { theme::ACCENT_INK } else { theme::INK },
            1.,
        );
    }
    if !v.status.is_empty() && v.ready {
        c.write(
            Face::Plain,
            12.5,
            [m[0] + 16., m[1] + 14.],
            0.,
            &v.status,
            theme::WARN,
            1.,
        );
    } else if !v.ready && v.sheet.is_some() && v.status.is_empty() {
        c.write(
            Face::Plain,
            12.5,
            [m[0] + 16., m[1] + 14.],
            0.,
            "Bringing in Sora, Donald, Goofy and the Shadow...",
            theme::SOFT,
            1.,
        );
    }
    hint(c, m);
    panel(k, c, m, party);
}

/// How to move, along the bottom left.
fn hint(c: &mut Ctx, m: Rect) {
    let words = "Drag to look around  ·  W A S D to fly  ·  Q / E down and up  ·  Shift faster";
    let w = c.measure(Face::Plain, 12.5, words) + 24.;
    if w > m[2] - 330. {
        return;
    }
    let r = [m[0] + 14., m[1] + m[3] - 40., w, 26.];
    c.round(r, 13., 0x0b0d12, 0.7);
    let ty = c.mid(r[1], r[3], 12.5);
    c.write(
        Face::Plain,
        12.5,
        [r[0] + 12., ty],
        0.,
        words,
        theme::SOFT,
        1.,
    );
}

/// The panel on the right: who is in the room when testing begins, Add
/// and Play.
fn panel(k: &Kit, c: &mut Ctx, m: Rect, party: [bool; 2]) {
    let shown = c.presence("room-panel", !k.room.panel_hidden, 0.26, 0.15);
    if shown <= 0.01 {
        // Closed: a small button opens it again.
        let b = [m[0] + m[2] - 118., m[1] + 14., 104., 28.];
        c.button(
            b,
            "Test room",
            Some(Icon::List),
            Btn::Plain,
            Some(Ui::RoomPanel),
        );
        return;
    }
    let r0 = panel_rect(m);
    let r = [r0[0] + (1. - shown) * 24., r0[1], r0[2], r0[3]];
    c.floating_alpha(r, shown);
    let (x, w) = (r[0] + 16., r[2] - 32.);
    let mut y = r[1] + 16.;
    c.write(Face::Bold, 16., [x, y], 0., "Test room", theme::INK, shown);
    let close = [r[0] + r[2] - 34., r[1] + 12., 24., 24.];
    c.icon_button(close, Icon::Close, "Close", false, Some(Ui::RoomPanel));
    y += 24.;
    c.para(
        Face::Plain,
        12.5,
        [x, y],
        w,
        "Who is here when testing begins. Click someone in the room, or here.",
        theme::SOFT,
        2,
    );
    y += 44.;
    for who in Who::ALL {
        let row = [r[0] + 6., y, r[2] - 12., 46.];
        let on = k.room.selected == Some(who);
        let (hot, _) = c.hit(row, Ui::RoomSelect(who), 8.);
        let lift = c.ease(
            &format!("room-row{}", who.name()),
            if hot { 1. } else { 0. },
        );
        if on {
            c.round(row, 8., theme::SELECT, 1.);
        } else if lift > 0. {
            c.round(row, 8., theme::PANEL, lift);
        }
        let here = who.member().is_none_or(|i| party[i]);
        c.round(
            [x + 2., y + 18., 10., 10.],
            5.,
            if !here {
                theme::FAINT
            } else if who == Who::Shadow {
                theme::BAD
            } else {
                theme::GOOD
            },
            1.,
        );
        c.write(
            Face::Body,
            14.,
            [x + 22., y + 6.],
            0.,
            who.name(),
            if here { theme::INK } else { theme::SOFT },
            1.,
        );
        let note = if here { who.note() } else { "Left out" };
        let note = c.fit(Face::Plain, 12., note, w - 90.);
        c.write(
            Face::Plain,
            12.,
            [x + 22., y + 25.],
            0.,
            &note,
            theme::FAINT,
            1.,
        );
        if let Some(i) = who.member() {
            c.toggle(
                [r[0] + r[2] - 62., y + 12., 44., 22.],
                party[i],
                Ui::RoomParty(i),
                &format!("room-party{i}"),
            );
        }
        y += 50.;
    }
    // What the selected one is.
    if let Some(who) = k.room.selected {
        let words = match who {
            Who::Sora => "Sora is always here. A new move or spell you add is his to try.",
            Who::Donald | Who::Goofy => {
                "Switch them off to test alone. Play starts the test room without them."
            }
            Who::Shadow => {
                "The test room's Shadow. Its HP fills again when it runs out, so it is never defeated."
            }
        };
        y += 4.;
        y += c.para(Face::Plain, 12.5, [x, y], w, words, theme::SOFT, 3) + 8.;
    }
    let by = (r[1] + r[3] - 104.).max(y + 6.);
    c.button(
        [x, by, w, 40.],
        "Play in the test room",
        Some(Icon::Play),
        Btn::Primary,
        k.run.is_none().then_some(Ui::Play),
    );
    c.button(
        [x, by + 48., w, 36.],
        "Add to the project",
        Some(Icon::Plus),
        Btn::Plain,
        Some(Ui::AddMenu),
    );
}

/// The view's camera, the room and the people in it.
#[derive(Resource, Default)]
pub struct Scene {
    camera: Option<Entity>,
    target: Handle<Image>,
    roots: Vec<(Who, Entity)>,
    job: Option<Mutex<Receiver<Read>>>,
    asked_size: ([u32; 2], f32),
    /// What the last picture showed (eye, yaw, pitch, party, selection),
    /// and how long to keep rendering after a change (textures arriving).
    last: Option<(Vec3, f32, f32, [bool; 2])>,
    settle_until: f32,
}

#[derive(Component)]
pub struct RoomCamera;

/// What the reader answers: each one's model and standing pose.
type Read = Vec<(Who, Result<(InspectionModel, Vec<Vec3>), String>)>;

/// A model of the game standing as its first motion starts.
fn read_standing(
    game: &creator::game::Game,
    who: Who,
) -> Result<(InspectionModel, Vec<Vec3>), String> {
    let name = who.model();
    let model = super::preview::read_model(game, &format!("obj/{name}.mdlx"))?;
    let posed = super::preview::read_motion(game, &format!("obj/{name}.mset"), 0)
        .ok()
        .and_then(|(m, start, _)| model.skinning.sample_evaluated(&m.motion, start).ok())
        .map(|(pose, _)| {
            pose.position_bits
                .iter()
                .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                .collect()
        });
    let positions = posed
        .or_else(|| {
            model.poses.first().map(|pose| {
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                    .collect()
            })
        })
        .ok_or_else(|| format!("{} has no pose", who.name()))?;
    Ok((model, positions))
}

/// One frame: the camera and room once, the people when read, the camera
/// placed, and a picture rendered when something changed.
#[allow(clippy::too_many_arguments)]
pub fn system(
    mut k: ResMut<Kit>,
    mut s: ResMut<Scene>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
    mut cameras: Query<(&mut Camera, &mut Transform), With<RoomCamera>>,
) {
    let k = &mut *k;
    let shown = SHOWN.swap(false, Relaxed);
    // Nothing is made until the view is first shown.
    if s.camera.is_none() && !shown {
        return;
    }
    let layer = RenderLayers::layer(LAYER);
    if s.camera.is_none() {
        let target = images.add(visual::room::render_target(
            k.room.size[0],
            k.room.size[1],
            TextureFormat::Rgba8UnormSrgb,
        ));
        let camera = commands
            .spawn((
                Camera3d::default(),
                bevy::light::cluster::ClusterConfig::None,
                Camera {
                    order: -4,
                    is_active: false,
                    clear_color: ClearColorConfig::Custom(Color::srgb_u8(0x12, 0x16, 0x22)),
                    ..default()
                },
                bevy::camera::RenderTarget::Image(target.clone().into()),
                Projection::Perspective(PerspectiveProjection {
                    fov: FOV.to_radians(),
                    near: 1.,
                    far: 100_000.,
                    ..default()
                }),
                Transform::default(),
                Msaa::Off,
                Tonemapping::None,
                DebandDither::Disabled,
                NoIndirectDrawing,
                layer.clone(),
                RoomCamera,
            ))
            .id();
        s.camera = Some(camera);
        s.target = target.clone();
        k.room.sheet = Some(frame.add_image(target, k.room.size, true));
        // The arena, as the test room builds it.
        let (_, arena) = visual::room::arena(ARENA[0], ARENA[1], ARENA[2]);
        let (w, h, rgba) = arena.texture;
        let texture = visual::room::rgba_image(w, h, rgba, &mut images);
        commands.spawn((
            Mesh3d(meshes.add(visual::room::mesh(arena.positions, arena.uvs, arena.colors))),
            MeshMaterial3d(materials.add_fogged(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(texture),
                unlit: true,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            Visibility::default(),
            layer.clone(),
        ));
        // The people, read in the background.
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new()
            .name("mythril studio test room".into())
            .spawn(move || {
                let answer = match creator::game::Game::find() {
                    Ok(game) => Who::ALL
                        .into_iter()
                        .map(|w| (w, read_standing(&game, w)))
                        .collect(),
                    Err(why) => Who::ALL
                        .into_iter()
                        .map(|w| (w, Err(why.clone())))
                        .collect(),
                };
                let _ = tx.send(answer);
            });
        s.job = Some(Mutex::new(rx));
        s.settle_until = k.now + 1.;
    }
    // The people, once read.
    let read = s
        .job
        .as_ref()
        .and_then(|j| j.lock().ok().and_then(|r| r.try_recv().ok()));
    if let Some(read) = read {
        s.job = None;
        let mut missing = Vec::new();
        for (who, found) in read {
            let (at, facing) = who.place();
            let root = commands
                .spawn((
                    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(facing)),
                    Visibility::default(),
                    layer.clone(),
                ))
                .id();
            match found {
                Ok((model, pose)) => {
                    for (_, entity) in spawn_model(
                        &mut commands,
                        &model,
                        &pose,
                        root,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                    ) {
                        if let Some(entity) = entity {
                            commands.entity(entity).insert(layer.clone());
                        }
                    }
                }
                Err(why) => missing.push(format!("{}: {why}", who.name())),
            }
            s.roots.push((who, root));
        }
        k.room.ready = true;
        k.room.status = if missing.is_empty() {
            String::new()
        } else {
            format!("Not shown: {}", missing.join("; "))
        };
        s.settle_until = k.now + 1.5;
        s.last = None;
    }
    // (A scripted run does not come by `input`: the party is read here.)
    let party = if showing(k) {
        party_now(k)
    } else {
        k.room.party.as_ref().map_or([true, true], |(_, p, _)| *p)
    };
    for (who, root) in &s.roots {
        let here = who.member().is_none_or(|i| party[i]);
        commands.entity(*root).insert(if here {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    // The picture follows the page's size once it holds still a moment.
    let wanted = SHOWN_SIZE.each_ref().map(|v| v.load(Relaxed));
    if shown && wanted != k.room.size {
        if s.asked_size.0 != wanted {
            s.asked_size = (wanted, k.now);
        } else if k.now - s.asked_size.1 > 0.15
            && let Some(mut image) = images.get_mut(&s.target)
        {
            image.resize(bevy::render::render_resource::Extent3d {
                width: wanted[0],
                height: wanted[1],
                depth_or_array_layers: 1,
            });
            if let Some(slot) = k.room.sheet {
                frame.rebind(
                    slot,
                    visual::overlay::Sheet {
                        image: s.target.clone(),
                        size: wanted,
                        texel_scale: 1.,
                        srgb_source: true,
                    },
                );
            }
            k.room.size = wanted;
            s.last = None;
        }
    }
    let v = &k.room;
    let now = (v.eye, v.yaw, v.pitch, party);
    let changed = s.last != Some(now);
    let render = shown && (changed || k.now < s.settle_until);
    if let Some(camera) = s.camera
        && let Ok((mut cam, mut t)) = cameras.get_mut(camera)
    {
        if cam.is_active != render {
            cam.is_active = render;
        }
        let placed = Transform::from_translation(v.eye).looking_to(v.forward(), Vec3::Y);
        if *t != placed {
            *t = placed;
        }
    }
    if render {
        s.last = Some(now);
    }
}

/// The view moves on its own now (keys held, a drag, textures arriving).
pub fn moving(k: &Kit) -> bool {
    showing(k)
        && (k.room.moving || k.room.look.is_some() || (!k.room.ready && k.room.sheet.is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic project: the party list given to the game follows the
    /// test room's switches (nothing given while both are in; a list the
    /// game's reader keeps no name of when both are out), and the camera
    /// looks where it is pointed.
    #[test]
    fn the_party_list_follows_the_test_room() {
        let dir = std::env::temp_dir().join(format!("mythril-room-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write = |text: &str| std::fs::write(dir.join("mod.json"), text).unwrap();
        write(r#"{"name": "A"}"#);
        assert_eq!(party(&dir), [true, true]);
        assert_eq!(party_env(&dir), None);
        write(r#"{"name": "A", "test_room": {"donald": false}}"#);
        assert_eq!(party(&dir), [false, true]);
        assert_eq!(party_env(&dir).as_deref(), Some("P_EX030"));
        write(r#"{"name": "A", "test_room": {"goofy": false}}"#);
        assert_eq!(party_env(&dir).as_deref(), Some("P_EX020"));
        write(r#"{"name": "A", "test_room": {"donald": false, "goofy": false}}"#);
        let none = party_env(&dir).unwrap();
        // (As `test_room::party_names` reads it.)
        assert_eq!(
            none.split(',')
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .count(),
            0
        );
        assert!(!none.is_empty());
        let _ = std::fs::remove_dir_all(&dir);

        let mut v = View::new();
        v.look_from(Vec3::new(0., 100., 500.), Vec3::new(0., 100., 0.));
        assert!((v.forward() - Vec3::NEG_Z).length() < 1e-4);
        v.look_from(Vec3::ZERO, Vec3::new(300., 300., 0.));
        let want = Vec3::new(1., 1., 0.).normalize();
        assert!((v.forward() - want).length() < 1e-4);
        // A point ahead of the camera lands in the middle of the picture.
        let r = [100., 50., 800., 600.];
        let at = on_screen(&v, r, v.eye + v.forward() * 400.).unwrap();
        assert!((at[0] - 500.).abs() < 0.5 && (at[1] - 350.).abs() < 0.5);
        assert!(on_screen(&v, r, v.eye - v.forward() * 400.).is_none());
    }
}
