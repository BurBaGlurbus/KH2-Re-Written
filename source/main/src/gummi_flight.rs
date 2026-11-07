//! The Gummi Ship flight, as far as it is built: the stage map and the
//! stage moving along its rail with the flight camera, from the start to
//! the goal (`gummi::rail`). The ship, shooting, the enemies, the HUD and
//! the goal event are not built yet [Not built]; at the goal the flight
//! hands its result back to the world map, whose result panel and
//! after-clear menu already run.
//!
//! The battle mode loads `gumibattle/gm<route><level>.gbx` (FUN_1401f6f70)
//! and the stage map it names (FUN_1401e7d10), an ordinary map BAR drawn by
//! the field's room renderer.
use crate::test_room::spawn_room;
use bevy::{
    app::AppExit,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::view::{
        NoIndirectDrawing,
        screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use data::{path_lookup::Library, probe_source::ProbeSource};
use gummi::rail::{Camera, Point, Rail};
use std::{fs::OpenOptions, path::PathBuf};
use visual::area_fog::FogMaterial;

/// The flight's 60 Hz tick (the frame time is 1.0 at this rate).
const TICK_HZ: f64 = 60.;
const NEAR: f32 = 5.;
/// The stage's sky (SK0) spans 5,000,000 each way.
const FAR: f32 = 12_000_000.;

/// The running flight.
#[derive(Resource)]
struct Flight {
    route: u8,
    level: u8,
    ex: bool,
    rail: Rail,
    camera: Camera,
    /// The stage's progress along its rail (stage +0x14).
    progress: f32,
    /// The latest camera, in the engine's space.
    view: Option<gummi::rail::View>,
    tick: u64,
    finished: bool,
    /// `--wm <arg>`...: the world map's own arguments, handed back with the
    /// result when the flight ends.
    back: Vec<String>,
    root: PathBuf,
    manifest: PathBuf,
    autoplay: Option<PathBuf>,
    captures: Vec<u64>,
    captures_taken: usize,
    capture_pending: bool,
    log: Vec<serde_json::Value>,
}

#[derive(Resource)]
struct StartupRes(Option<visual::room::LoadedRoom>);

#[derive(Component)]
struct FlightCamera;

/// The engine's space (Y down) as the scene's.
fn to_scene(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], -p[2])
}

fn horizontal_to_vertical(fov: f32) -> f32 {
    let focal = 320. / (fov * 0.5).tan();
    2. * (240. / focal).atan()
}

fn setup(
    mut commands: Commands,
    mut startup: ResMut<StartupRes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(room) = startup.0.take() else { return };
    let world = commands
        .spawn((Transform::default(), Visibility::default()))
        .id();
    spawn_room(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &room,
        world,
        false,
        u64::MAX,
    );
    commands.spawn((
        Projection::Perspective(PerspectiveProjection {
            fov: horizontal_to_vertical(gummi::rail::FOV),
            near: NEAR,
            far: FAR,
            ..default()
        }),
        Transform::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        NoIndirectDrawing,
        visual::effect_draw::scene_compositing(),
        // The map's glow is off for the flight [U: not traced].
        visual::glow::camera(false, None),
        FlightCamera,
    ));
}

/// The stage and its camera for one 60 Hz tick (FUN_1401e8a30, then
/// FUN_1401e2c40).
fn tick(mut flight: ResMut<Flight>) {
    if flight.finished {
        return;
    }
    let f = &mut *flight;
    f.tick += 1;
    let Some(frame) = f.rail.at(f.progress) else {
        f.finished = true;
        return;
    };
    f.view = Some(f.camera.update(&f.rail, &frame, 1.));
    if f.rail.at_goal(f.progress) {
        let (tick, progress) = (f.tick, f.progress);
        f.log
            .push(serde_json::json!({"event":"gummi_goal","tick":tick,"progress":progress}));
        f.finished = true;
        return;
    }
    // The stage plays (state 2): one unit a frame.
    f.progress += 1.;
    if f.tick.is_multiple_of(600) {
        let (tick, progress, eye) = (f.tick, f.progress, f.view.map(|v| v.eye));
        f.log.push(
            serde_json::json!({"event":"gummi_rail","tick":tick,"progress":progress,"eye":eye}),
        );
    }
}

fn present(flight: Res<Flight>, mut cameras: Query<&mut Transform, With<FlightCamera>>) {
    let (Some(view), Ok(mut transform)) = (flight.view, cameras.single_mut()) else {
        return;
    };
    *transform = Transform::from_translation(to_scene(view.eye))
        .looking_at(to_scene(view.look), to_scene(view.up));
}

fn finish(
    mut commands: Commands,
    mut flight: ResMut<Flight>,
    mut time: ResMut<Time<Virtual>>,
    mut exit: MessageWriter<AppExit>,
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
) {
    if let Some(dir) = flight.autoplay.clone()
        && !flight.capture_pending
        && let Some(&at) = flight.captures.get(flight.captures_taken)
        && flight.tick >= at
    {
        flight.capture_pending = true;
        time.pause();
        let index = flight.captures_taken;
        let path = dir.join(format!("gummi-{index:02}.png"));
        let tick = flight.tick;
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>,
                  mut flight: ResMut<Flight>,
                  mut time: ResMut<Time<Virtual>>| {
                let image = captured
                    .image
                    .clone()
                    .try_into_dynamic()
                    .expect("flight capture");
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .expect("new private capture");
                image
                    .write_to(&mut file, image::ImageFormat::Png)
                    .expect("capture encode");
                flight.capture_pending = false;
                flight.captures_taken += 1;
                flight
                    .log
                    .push(serde_json::json!({"event":"capture","index":index,"tick":tick}));
                time.unpause();
            },
        );
    }
    let window_closed = closed.read().count() > 0;
    let captures_done = flight.captures_taken >= flight.captures.len();
    if !(window_closed || (flight.finished && (flight.autoplay.is_none() || captures_done))) {
        return;
    }
    for line in flight.log.drain(..) {
        println!("{line}");
    }
    // [Not built] The flight's own numbers: no ship, no score yet.
    if !window_closed && flight.autoplay.is_none() && !flight.back.is_empty() {
        let mut args = vec![
            "wm".to_owned(),
            flight.root.to_string_lossy().into_owned(),
            flight.manifest.to_string_lossy().into_owned(),
        ];
        args.extend(flight.back.iter().cloned());
        args.push("--gummi-result".into());
        args.push(format!(
            "{}:{}:{}:0:0:0:0",
            flight.route,
            flight.level,
            u8::from(flight.ex)
        ));
        crate::save_files::start_next(args);
    }
    exit.write(AppExit::Success);
}

/// Decodes a flight for the host (`crate::host`): `kh2fm gummi <Steam-root>
/// <manifest> --route <1..9> --level <1..3> [--ex] [--wm <arg>]...
/// [--autoplay <new-capture-dir> [--captures t1,t2,...]]`.
pub fn prepare(args: Vec<PathBuf>) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    if args.len() < 2 {
        return Err("usage: kh2fm gummi <Steam-root> <manifest> --route <1..9> --level <1..3> [--ex] [--wm <arg>]... [--autoplay <new-capture-dir> [--captures t1,t2,...]]".into());
    }
    let (mut route, mut level, mut ex) = (1u8, 1u8, false);
    let mut back = Vec::new();
    let mut autoplay = None;
    let mut captures = vec![60, 600, 1800, 3600, 6000];
    let mut options = args[2..].iter();
    while let Some(option) = options.next() {
        let mut value = || -> Result<String, Box<dyn std::error::Error>> {
            Ok(options
                .next()
                .and_then(|v| v.to_str())
                .ok_or("option value absent")?
                .to_owned())
        };
        match option.to_str() {
            Some("--route") => route = value()?.parse()?,
            Some("--level") => level = value()?.parse()?,
            Some("--ex") => ex = true,
            Some("--wm") => back.push(value()?),
            Some("--autoplay") => autoplay = Some(PathBuf::from(value()?)),
            Some("--captures") => {
                captures = value()?
                    .split(',')
                    .map(|v| v.trim().parse::<u64>())
                    .collect::<Result<_, _>>()?;
            }
            _ => return Err("unknown gummi option".into()),
        }
    }
    if !(1..=9).contains(&route) || !(1..=3).contains(&level) {
        return Err("--route is 1..9 and --level 1..3".into());
    }
    let source = ProbeSource::bind_session(&args[0], &args[1])?;
    if let Some(dir) = &autoplay {
        source.output_path(&dir.join("gummi-00.png"))?;
        if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
            return Err("autoplay capture directory must exist and be empty".into());
        }
    }
    source.verify_session()?;
    let mut library = Library::open(&source)?;
    // The stage file's route is 0-based ("gm00a" is route 1, level 1).
    let path = data::gummi_stage::path(route - 1, level);
    let stage = data::gummi_stage::read(&library.read(&path)?)?;
    let map = library.read(&stage.map)?;
    let replacements = library
        .read_map_replacements(&stage.map)
        .unwrap_or_default();
    let room = visual::room::load_room_archive(&map, None, &replacements)?;
    // The models' bounds (engine space), for the run log.
    let bounds: Vec<_> = room
        .rooms
        .iter()
        .map(|r| {
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for v in r.model.chunks.iter().flat_map(|c| &c.vertices) {
                for k in 0..3 {
                    lo[k] = lo[k].min(f32::from_bits(v.position_bits[k]));
                    hi[k] = hi[k].max(f32::from_bits(v.position_bits[k]));
                }
            }
            serde_json::json!([String::from_utf8_lossy(&r.name), lo, hi])
        })
        .collect();
    let rail = Rail {
        points: stage
            .rail
            .iter()
            .map(|p| Point {
                position: p.position,
                rotation: p.rotation,
                distance: p.distance,
            })
            .collect(),
    };
    eprintln!(
        "Gummi flight {path}: map {}, {} rail points. [Not built] the ship, enemies and HUD.",
        stage.map,
        rail.points.len()
    );
    let start = serde_json::json!({"event":"gummi_flight","stage":path,"map":stage.map,
        "rail":rail.points.len(),"route":route,"level":level,"ex":ex,"bounds":bounds,
        "rail_first":rail.points.first().map(|p| p.position),"rail_last":rail.points.last().map(|p| p.position)});
    let autoplaying = autoplay.is_some();
    let (root, manifest) = (args[0].clone(), args[1].clone());
    Ok(crate::host::Part::new(
        "Kingdom Hearts II Re:Written (Gummi flight; rewrite)",
        move |app| {
            app.insert_resource(Flight {
                route,
                level,
                ex,
                rail,
                camera: Camera::default(),
                progress: 0.,
                view: None,
                tick: 0,
                finished: false,
                back,
                root,
                manifest,
                autoplay,
                captures,
                captures_taken: 0,
                capture_pending: false,
                log: vec![start],
            })
            .insert_resource(StartupRes(Some(room)))
            .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
            .insert_resource(ClearColor(Color::BLACK))
            .insert_resource(visual::frame_limit::FrameLimit::new(
                visual::frame_limit::ORIGINAL_FPS,
            ))
            .add_systems(Startup, setup)
            .add_systems(FixedUpdate, tick)
            .add_systems(Update, (present, finish).chain());
            // The 2D layer (nothing yet) over the 3D scene, not clearing it.
            visual::overlay::configure_camera(app.world_mut(), 1, true);
            if autoplaying {
                app.add_systems(Startup, |mut time: ResMut<Time<Virtual>>| time.pause());
                app.add_systems(Update, unpause_after_warmup);
            }
        },
    ))
}

/// Unattended runs hold the clock for the first frames so the first
/// capture isn't a blank one.
fn unpause_after_warmup(
    mut frames: Local<u32>,
    flight: Res<Flight>,
    mut time: ResMut<Time<Virtual>>,
) {
    *frames += 1;
    if *frames == 30 && !flight.capture_pending {
        time.unpause();
    }
}

/// Runs this program with its arguments; `interactive` = started from the
/// launcher menu.
pub fn main(args: Vec<PathBuf>, _interactive: bool) -> std::process::ExitCode {
    crate::host::run_program("gummi", args)
}
