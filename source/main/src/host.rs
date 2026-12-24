//! One window and one process for every part of the game.
//!
//! The launcher, the title, the world map, a field and an event were once
//! programs of their own: a hand-over closed the window and the launcher
//! started the next one in a new process. Here they are parts of one app.
//! A part brings its resources and its systems (`PartApp`); leaving it takes
//! them out again, with the entities it made, and the next part decodes on
//! a worker thread while the loading screen shows (`loading_screen`). The
//! window, the GPU device and the pipelines already built stay for the whole
//! run; each part still binds and verifies the selected source itself.
//!
//! The original loads the next program into its own running process too
//! (FUN_140152990 loads the world map or the next world in place).
use bevy::{
    app::AppExit,
    ecs::{
        resource::IsResource,
        schedule::{ScheduleCleanupPolicy, ScheduleConfigs, ScheduleLabel},
        system::{ScheduleSystem, SystemIdMarker},
    },
    input::gamepad::Gamepad,
    prelude::*,
    window::{
        CursorGrabMode, CursorOptions, ExitCondition, Monitor, PrimaryWindow, WindowCloseRequested,
    },
    winit::WinitSettings,
};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

mod request;
pub use request::{Request, RoomKind};

type Install = Box<dyn FnOnce(&mut PartApp) + Send>;

/// What the host is doing, for the loading screen.
#[derive(Resource, Default)]
pub struct HostView {
    /// The next part is decoding: the screen is held black.
    pub loading: bool,
    /// The part loading or running (`launcher`, `title`, `room`, ...).
    pub program: String,
}

/// A decoded part, ready to go into the app.
pub struct Part {
    pub title: String,
    /// (Behind a lock only so a part can wait in a resource.)
    install: Mutex<Install>,
}

impl Part {
    pub fn new(
        title: impl Into<String>,
        install: impl FnOnce(&mut PartApp) + Send + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            install: Mutex::new(Box::new(install)),
        }
    }
}

impl Part {
    /// A part with nothing to show (a load-only check): it exits at once.
    pub fn finished() -> Self {
        Self::new("Kingdom Hearts II Re:Written", |app| {
            app.world_mut().write_message(AppExit::Success);
        })
    }
}

pub type Prepared = Result<Part, String>;

/// Decodes the part a request names (on a worker thread, or before the app
/// for a part started with an extension).
pub type Prepare = fn(Request) -> Prepared;

/// Every system a part adds: removed together when the part ends.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PartSystems;

/// A part's `Startup` systems, run once when it goes in.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct PartStartup;

/// Runs after `Last`: parts change here, between frames.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct HostSwap;

/// What a part's install sees: the app's world, with `App`'s words.
pub struct PartApp<'w> {
    world: &'w mut World,
}

impl PartApp<'_> {
    pub fn add_systems<M>(
        &mut self,
        schedule: impl ScheduleLabel,
        systems: impl IntoScheduleConfigs<ScheduleSystem, M>,
    ) -> &mut Self {
        let systems: ScheduleConfigs<ScheduleSystem> = systems.in_set(PartSystems);
        let mut schedules = self.world.resource_mut::<Schedules>();
        if schedule.intern() == Startup.intern() {
            schedules.add_systems(PartStartup, systems);
        } else {
            schedules.add_systems(schedule, systems);
        }
        self
    }

    pub fn configure_sets<M>(
        &mut self,
        schedule: impl ScheduleLabel,
        sets: impl IntoScheduleConfigs<bevy::ecs::schedule::InternedSystemSet, M>,
    ) -> &mut Self {
        self.world
            .resource_mut::<Schedules>()
            .configure_sets(schedule, sets);
        self
    }

    pub fn insert_resource<R: Resource>(&mut self, resource: R) -> &mut Self {
        self.world.insert_resource(resource);
        self
    }

    pub fn init_resource<R: Resource + FromWorld>(&mut self) -> &mut Self {
        self.world.init_resource::<R>();
        self
    }

    pub fn world_mut(&mut self) -> &mut World {
        self.world
    }
}

/// The window's title for the whole run.
const GAME_TITLE: &str = "Kingdom Hearts II Re:Written";

/// Set while the host runs (a hand-over then stays in this process).
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The part asked for next, and whether it starts at once (otherwise when
/// the current part exits).
static NEXT: Mutex<Option<(Request, bool)>> = Mutex::new(None);
/// What a hand-over action (the title's Continue, the save point's Title
/// Screen) starts in the game: set by the launcher.
type Flow = Box<dyn Fn(&str) -> Option<Request> + Send>;
static FLOW: Mutex<Option<Flow>> = Mutex::new(None);

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// A part was asked for next (a hand-over is waiting for this one to exit).
pub fn next_pending() -> bool {
    NEXT.lock().is_ok_and(|n| n.is_some())
}

/// A part the running one expects to hand over to soon (`decode_ahead`).
static AHEAD: Mutex<Option<Request>> = Mutex::new(None);

/// A part asked for ahead is waiting or decoding (`ahead_busy`).
static AHEAD_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a part asked for with `decode_ahead` is still waiting or
/// decoding: a part asking for another one ahead waits for it (one decoded
/// part ahead at a time keeps the memory to one part's).
pub fn ahead_busy() -> bool {
    AHEAD_BUSY.load(std::sync::atomic::Ordering::Relaxed)
}

/// Starts decoding `next` while the current part runs, as the title's
/// Continue does for the world map (`likely_next`): the hand-over takes it
/// when it asks for the same part with the same arguments, and drops it
/// otherwise. A field's save point menu asks this for the world map.
pub fn decode_ahead(next: Request) {
    if let Ok(mut a) = AHEAD.lock() {
        *a = Some(with_chain(next));
        AHEAD_BUSY.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The next part, started when the current one exits (`AppExit::Success`).
pub fn request(next: Request) {
    ask(next, false);
}

/// The next part, started at the end of this frame.
pub fn switch(next: Request) {
    ask(next, true);
}

/// A chain test's additions for the next run of that program (read as a
/// command line: they come from the environment).
fn with_chain(mut next: Request) -> Request {
    let extra: Vec<PathBuf> = crate::save_files::chain_args(next.program())
        .into_iter()
        .map(PathBuf::from)
        .collect();
    if let Err(e) = next.add_args(&extra) {
        eprintln!(
            "The chain test's arguments for {} were not taken: {e}",
            next.program()
        );
    }
    next
}

fn ask(next: Request, now: bool) {
    crate::load_timer::trace(&format!("handoff {}", next.program()));
    let next = with_chain(next);
    if let Ok(mut n) = NEXT.lock() {
        *n = Some((next, now));
    }
}

/// The game's hand-over actions (see `FLOW`).
pub fn set_flow(flow: impl Fn(&str) -> Option<Request> + Send + 'static) {
    if let Ok(mut f) = FLOW.lock() {
        *f = Some(Box::new(flow));
    }
}

/// The part a hand-over action starts in the game, if any.
fn flow(action: &str) -> Option<Request> {
    FLOW.lock()
        .ok()
        .and_then(|f| f.as_ref().and_then(|f| f(action)))
        // [Test aid] A story chain test started on a room has no flow.
        .or_else(|| crate::save_files::chain_flow(action))
}

/// The action a part that could not load hands over, then its reason.
pub const FAILED: &str = "Failed ";

/// A part's hand-over action; true when the game goes on in this process.
pub fn handoff(action: &str) -> bool {
    match flow(action) {
        Some(next) => {
            request(next);
            true
        }
        None => false,
    }
}

/// `handoff` with the part it starts changed by `then` first (the
/// Theater's rows for the title after a scene).
pub fn handoff_then(action: &str, then: impl FnOnce(&mut Request)) -> bool {
    match flow(action) {
        Some(mut next) => {
            then(&mut next);
            request(next);
            true
        }
        None => false,
    }
}

/// How the window opens.
pub struct Boot {
    pub visible: bool,
    /// An unattended run: behind the owner's windows, without the keyboard.
    pub unattended: bool,
    pub prepare: Prepare,
}

enum Stage {
    Loading {
        program: String,
        job: Option<JoinHandle<Prepared>>,
        started: Instant,
    },
    Running {
        program: String,
        /// When the load that led here began, for its first frame's time.
        started: Instant,
        first_frame: bool,
    },
}

#[derive(Resource)]
struct Host {
    stage: Stage,
    prepare: Prepare,
    /// What was in the world before the part went in (kept when it ends).
    kept_entities: HashSet<Entity>,
    kept_resources: HashSet<bevy::ecs::component::ComponentId>,
    /// The part asked for next, taken from the part this frame.
    handing_over: Option<Request>,
    /// The part asked for next while the screen fades out over the one
    /// leaving (`LEAVE_FADE`), and the frames faded so far.
    leaving: Option<(Request, f32)>,
    /// The part most likely next, decoding while this one runs.
    prefetch: Option<(Request, JoinHandle<Prepared>)>,
}

/// Runs the parts from `first` until one exits without a next part.
pub fn run(first: Request, boot: Boot) -> AppExit {
    run_with(first, boot, None)
}

/// `run`, with `--perf <new-dir>`'s folder when the command line gave one
/// (`run_command_line`).
#[cfg_attr(not(feature = "perf-diag"), allow(unused_variables))]
fn run_with(first: Request, boot: Boot, perf_dir: Option<PathBuf>) -> AppExit {
    // Before the mods, which may ask for it as they start, and before any
    // thread of the load (starting it changes the process's environment).
    #[cfg(feature = "steam")]
    let steam = crate::steam::start(boot.unattended);
    // The player's enabled mods, before the first part reads a file.
    crate::mods::apply_at_start(boot.unattended, matches!(first, Request::Launcher(_)));
    let saved = crate::early_renderer::saved_settings(
        first.program(),
        first.config_path(),
        boot.unattended,
    );
    let program = first.program().to_owned();
    let job = start_job(boot.prepare, first);
    let mut app = app(&boot, saved);
    #[cfg(feature = "steam")]
    crate::steam::keep(&mut app, steam);
    #[cfg(feature = "perf-diag")]
    app.add_plugins(crate::perf::PerfPlugin { dir: perf_dir });
    app.insert_resource(Host {
        stage: Stage::Loading {
            program,
            job: Some(job),
            started: Instant::now(),
        },
        prepare: boot.prepare,
        kept_entities: HashSet::new(),
        kept_resources: HashSet::new(),
        handing_over: None,
        leaving: None,
        prefetch: None,
    });
    run_to_the_end(app)
}

/// Runs the app, and ends the mods wherever it was closed: the field does so
/// itself (`mod_hooks`), the title and the world map do not. (Once: the
/// second is nothing.)
fn run_to_the_end(mut app: App) -> AppExit {
    let exit = app.run();
    crate::mods::code::stop();
    exit
}

/// Runs `part`, decoded already, with `extra` added to the app first (an
/// extension's own plugins and systems).
pub fn run_prepared(
    part: Part,
    program: &str,
    boot: Boot,
    extra: impl FnOnce(&mut App),
) -> AppExit {
    #[cfg(feature = "steam")]
    let steam = crate::steam::start(boot.unattended);
    let saved = crate::early_renderer::saved_settings(program, None, boot.unattended);
    let mut app = app(&boot, saved);
    #[cfg(feature = "steam")]
    crate::steam::keep(&mut app, steam);
    extra(&mut app);
    app.insert_resource(Host {
        stage: Stage::Loading {
            program: program.to_owned(),
            job: None,
            started: Instant::now(),
        },
        prepare: boot.prepare,
        kept_entities: HashSet::new(),
        kept_resources: HashSet::new(),
        handing_over: None,
        leaving: None,
        prefetch: None,
    });
    app.insert_resource(Ready(Some(part)));
    run_to_the_end(app)
}

/// A part decoded before the app (`run_prepared`).
#[derive(Resource)]
struct Ready(Option<Part>);

fn start_job(prepare: Prepare, request: Request) -> JoinHandle<Prepared> {
    std::thread::Builder::new()
        .name("part load".into())
        .spawn(move || {
            let program = request.program();
            let source = request.source_paths();
            let part = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| prepare(request)))
                .unwrap_or_else(|_| Err(format!("{program}: the load panicked")));
            crate::load_timer::trace(&format!("prepared {program} ok={}", part.is_ok()));
            // The loading heart, once, from the first part with a source,
            // read beside the game rather than in this load's time.
            if let Some((root, manifest)) = source.filter(|_| part.is_ok()) {
                std::thread::spawn(move || crate::loading_screen::read_heart(&root, &manifest));
            }
            part
        })
        .expect("part load thread")
}

/// [Rewrite: engine fault] The engine links a window to the entity of the
/// monitor it is on (`OnMonitor`) and despawns the entity of a monitor
/// Windows no longer lists. The link is a linked spawn, so the window was
/// despawned with it: the game closed with no error whenever a display
/// switched off, went to sleep or was unplugged. Nothing reads the link, so
/// it comes off as the engine puts it on (`KH2RW_TEST_MONITOR_LINK` keeps
/// it, to show the fault).
fn unlink_window_monitor(link: On<Insert, bevy::window::OnMonitor>, mut commands: Commands) {
    if visual::env::is_set("KH2RW_TEST_MONITOR_LINK") {
        return;
    }
    commands
        .entity(link.entity)
        .remove::<bevy::window::OnMonitor>();
}

/// [Test aid] `KH2RW_TEST_DROP_MONITOR=<seconds>`: every monitor's entity
/// is despawned once after that long, as the engine does for a display
/// that went away (`unlink_window_monitor`).
fn drop_monitors_test(
    mut commands: Commands,
    monitors: Query<Entity, With<Monitor>>,
    time: Res<Time<Real>>,
    mut done: Local<bool>,
) {
    let at = visual::env::var("KH2RW_TEST_DROP_MONITOR").and_then(|v| v.parse::<f32>().ok());
    if *done || at.is_none_or(|at| time.elapsed_secs() < at) {
        return;
    }
    *done = true;
    for monitor in &monitors {
        eprintln!("Test: monitor {monitor} despawned.");
        commands.entity(monitor).despawn();
    }
}

/// The player's saved settings for the window, put on it once it is up
/// (`boot_window`).
#[derive(Resource)]
struct BootWindow {
    settings: Option<visual::settings::Settings>,
    unattended: bool,
}

/// The window opens at the player's size and Screen Mode, once (a size in
/// pixels needs the monitor's scale, known when the window is up): the
/// parts then find it as the player set it and leave it be, so a hand-over
/// never resizes or re-modes the window.
fn boot_window(
    mut boot: ResMut<BootWindow>,
    mut windows: Query<&mut Window, (With<PrimaryWindow>, With<bevy::window::RawHandleWrapper>)>,
    monitors: Query<&Monitor, With<bevy::window::PrimaryMonitor>>,
) {
    let Some(s) = boot.settings.as_ref() else {
        return;
    };
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    use crate::test_room::settings_room;
    if s.display == 0 {
        let [width, height] = settings_room::windowed_size(s);
        window.resolution.set_physical_resolution(width, height);
    }
    // An unattended run keeps its window (as the title's overlay does).
    let mode = settings_room::window_mode(s, monitors.single().ok());
    if !boot.unattended && window.mode != mode {
        window.mode = mode;
    }
    settings_room::note_window(s);
    boot.settings = None;
}

/// The app every part runs in: the window, the renderer (on the saved
/// Graphics API) and the plugins any part uses (each built once).
fn app(boot: &Boot, saved: Option<visual::settings::Settings>) -> App {
    let api = saved.as_ref().map_or(0, |s| s.graphics_api);
    ACTIVE.store(true, Ordering::Relaxed);
    let early_renderer = crate::early_renderer::EarlyRenderer::start(api);
    let mut app = App::new();
    // [Rewrite] Code mods tick off the field too (host API 1.3); the field
    // part ticks them itself while it runs.
    {
        use crate::test_room::mod_hooks as mods;
        app.init_resource::<mods::OutsideMods>()
            .add_systems(FixedUpdate, mods::outside_tick.run_if(mods::off_field))
            .add_systems(Update, mods::outside_mouse.run_if(mods::off_field))
            .add_systems(Update, mods::present_outside);
    }
    // [Rewrite] Shift+R reads the mods folder again and applies what can
    // change live, with a notice over everything (`mods::hot_reload`).
    {
        use crate::mods::hot_reload as reload;
        app.init_resource::<reload::Notice>()
            .add_systems(Update, (reload::hotkey, reload::field_room).chain())
            // A save of the original game dropped on the window
            // (`crate::save_import`) says what came in on the same notice.
            .add_systems(Update, crate::save_import::dropped)
            .add_systems(
                PostUpdate,
                reload::present.before(visual::overlay::Ui2dPresent),
            );
    }
    app.insert_resource(Time::<Fixed>::from_hz(60.))
        .insert_resource(ClearColor(Color::BLACK))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: GAME_TITLE.into(),
                        resolution: (1280, 720).into(),
                        visible: boot.visible,
                        focused: !boot.unattended,
                        present_mode: if audio::test_pace::on() {
                            bevy::window::PresentMode::AutoNoVsync
                        } else {
                            default()
                        },
                        window_level: if boot.unattended {
                            bevy::window::WindowLevel::AlwaysOnBottom
                        } else {
                            bevy::window::WindowLevel::Normal
                        },
                        ..default()
                    }),
                    // A part's own finish system answers a close (its exit code
                    // and log); the loading screen answers it here.
                    exit_condition: ExitCondition::DontExit,
                    close_when_requested: false,
                    ..default()
                })
                .set(early_renderer.plugin())
                .set(visual::low_cost::task_pools()),
        )
        .insert_resource(visual::frame_limit::FrameLimit::new(
            visual::frame_limit::ORIGINAL_FPS,
        ))
        .add_plugins(crate::early_renderer::MinimizedSwapchainPlugin)
        .add_observer(unlink_window_monitor)
        .add_systems(
            Update,
            drop_monitors_test.run_if(|| visual::env::is_set("KH2RW_TEST_DROP_MONITOR")),
        )
        .add_plugins(visual::frame_limit::FrameLimitPlugin)
        .add_plugins(visual::test_draw::TestDrawPlugin)
        .add_plugins(visual::gpu_passes::GpuPassesPlugin)
        .add_plugins(visual::low_cost::LowCostPlugin)
        .add_plugins(visual::mesh_upload::MeshUploadPlugin)
        .add_plugins(visual::skin::SkinPlugin)
        .add_plugins(visual::actor_alpha::ActorAlphaPlugin)
        .add_plugins(visual::pipelines::PipelinesPlugin)
        .add_plugins(visual::area_fog::FogPlugin)
        .add_plugins(visual::hud_canvas::HudCanvasPlugin)
        .add_plugins(visual::smoothing::SmoothingPlugin)
        .add_plugins(visual::effect_draw::EffectPlugin)
        .add_plugins(visual::glow::GlowPlugin)
        .add_plugins(visual::texture_limit::TextureLimitPlugin)
        .add_plugins(visual::focus::FocusPlugin)
        .add_plugins(visual::screen_filter::ScreenFilterPlugin)
        .add_plugins(visual::overlay::Ui2dPlugin {
            order: 0,
            overlay: false,
        })
        .add_plugins(crate::loading_screen::LoadingScreenPlugin);
    #[cfg(target_os = "android")]
    app.add_plugins(crate::android::AndroidPlugin);
    if crate::touch_controls::available() {
        app.add_plugins(crate::touch_controls::TouchControlsPlugin);
    }
    app.world_mut()
        .resource_mut::<bevy::app::MainScheduleOrder>()
        .insert_after(Last, HostSwap);
    app.init_resource::<HostView>();
    app.insert_resource(BootWindow {
        settings: saved,
        unattended: boot.unattended,
    })
    .add_systems(Update, boot_window);
    app.add_systems(HostSwap, swap)
        .add_systems(Update, close_while_loading)
        .add_systems(Last, first_frame)
        .add_systems(Last, catch_exit.before(bevy::window::ExitSystems));
    app
}

/// The loading screen's own answer to the window's close button.
fn close_while_loading(
    host: Res<Host>,
    mut closed: MessageReader<WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    if matches!(host.stage, Stage::Loading { .. }) && closed.read().count() > 0 {
        exit.write(AppExit::Success);
    }
}

/// The first frame a part draws: its load time, from the hand-over.
fn first_frame(mut host: ResMut<Host>) {
    if let Stage::Running {
        program,
        started,
        first_frame,
    } = &mut host.stage
        && !*first_frame
    {
        *first_frame = true;
        crate::load_timer::trace(&format!("first_frame {program}"));
        eprintln!(
            "{program}: first frame {:.0} ms after the hand-over.",
            started.elapsed().as_secs_f64() * 1e3
        );
    }
}

/// Is the current part loading (the loading screen shows)?
pub fn loading(world: &World) -> bool {
    world
        .get_resource::<Host>()
        .is_some_and(|h| matches!(h.stage, Stage::Loading { .. }))
}

fn swap(world: &mut World) {
    swap_parts(world);
    let (loading, program) = match &world.resource::<Host>().stage {
        Stage::Loading { program, .. } => (true, program.clone()),
        Stage::Running { program, .. } => (false, program.clone()),
    };
    visual::frame_limit::hold_real(loading || crate::loading_screen::held());
    world.insert_resource(HostView { loading, program });
}

fn swap_parts(world: &mut World) {
    let loading = matches!(world.resource::<Host>().stage, Stage::Loading { .. });
    if loading {
        finish_loading(world);
        return;
    }
    // A part asked for ahead starts decoding (unless it already is).
    if let Some(next) = AHEAD.lock().ok().and_then(|mut a| a.take()) {
        let decoding = world
            .resource::<Host>()
            .prefetch
            .as_ref()
            .is_some_and(|(r, _)| *r == next);
        if !decoding {
            crate::load_timer::trace(&format!("ahead {}", next.program()));
            let job = start_job(world.resource::<Host>().prepare, next.clone());
            world.resource_mut::<Host>().prefetch = Some((next, job));
        }
    }
    let decoding = world
        .resource::<Host>()
        .prefetch
        .as_ref()
        .is_some_and(|(_, job)| !job.is_finished());
    let asked = AHEAD.lock().is_ok_and(|a| a.is_some());
    AHEAD_BUSY.store(decoding || asked, std::sync::atomic::Ordering::Relaxed);
    fade_out(world);
    if let Some(next) = world.resource_mut::<Host>().handing_over.take() {
        leave(world);
        crate::test_room::story_checkpoint::keep(&next);
        // The part decoded ahead, when it is the one asked for.
        let ahead = world.resource_mut::<Host>().prefetch.take();
        let job = match ahead {
            Some((r, job)) if r == next => {
                crate::load_timer::trace(&format!("prefetched {}", next.program()));
                job
            }
            _ => start_job(world.resource::<Host>().prepare, next.clone()),
        };
        world.resource_mut::<Host>().stage = Stage::Loading {
            program: next.program().to_owned(),
            job: Some(job),
            started: Instant::now(),
        };
    }
}

/// Frames the screen fades to black over before a part is left: a
/// world-level jump's fade (FUN_140152990 mode 1, 30 frames before the load
/// [loading-20261106 spec]). Every hand-over in the game takes it, so no part
/// is cut away mid-picture; one whose screen is already black
/// (`loading_screen::held`) is left at once.
const LEAVE_FADE: f32 = 30.;

/// The fade-out before a hand-over, one frame: the leaving part stands
/// still (its clock paused) under the black, then goes.
fn fade_out(world: &mut World) {
    let Some((next, frames)) = world.resource_mut::<Host>().leaving.take() else {
        return;
    };
    // (Two frames at most per frame drawn: a slow frame does not skip it.)
    let step = world.resource::<Time<Real>>().delta_secs() * 60.;
    let frames = frames + step.min(2.);
    if frames >= LEAVE_FADE || crate::loading_screen::held() {
        crate::loading_screen::set_leaving(1.);
        world.resource_mut::<Host>().handing_over = Some(next);
    } else {
        crate::loading_screen::set_leaving(frames / LEAVE_FADE);
        world.resource_mut::<Host>().leaving = Some((next, frames));
    }
}

/// A part that asked for the next one has handed over: at once, or with its
/// exit. Its exit message is taken here, before the window backend sees it
/// (`bevy_winit`'s `despawn_windows` closes every window on an `AppExit`),
/// and the part changes at the end of the frame (`swap`). Any other exit
/// goes on to the runner.
pub(crate) fn catch_exit(world: &mut World) {
    if matches!(world.resource::<Host>().stage, Stage::Loading { .. }) {
        return;
    }
    let exiting: Vec<AppExit> = world.resource_mut::<Messages<AppExit>>().drain().collect();
    // Fading out to a part already chosen: the leaving part's exits are
    // that hand-over's.
    if world.resource::<Host>().leaving.is_some() {
        return;
    }
    let next = NEXT.lock().ok().and_then(|mut n| {
        let ready = n.as_ref().is_some_and(|(_, now)| {
            *now || (!exiting.is_empty() && exiting.iter().all(AppExit::is_success))
        });
        if ready { n.take() } else { None }
    });
    match next {
        Some((next, _)) if crate::loading_screen::held() => {
            world.resource_mut::<Host>().handing_over = Some(next);
        }
        // The screen fades out first (`fade_out`), the part standing still;
        // the next part already decodes.
        Some((next, _)) => {
            world.resource_mut::<Time<Virtual>>().pause();
            start_ahead(world, &next);
            world.resource_mut::<Host>().leaving = Some((next, 0.));
        }
        None => {
            let mut messages = world.resource_mut::<Messages<AppExit>>();
            for e in exiting {
                messages.write(e);
            }
        }
    }
}

/// Starts decoding `next` (unless it already is) for the hand-over to take.
fn start_ahead(world: &mut World, next: &Request) {
    let decoding = world
        .resource::<Host>()
        .prefetch
        .as_ref()
        .is_some_and(|(r, _)| r == next);
    if !decoding {
        let job = start_job(world.resource::<Host>().prepare, next.clone());
        world.resource_mut::<Host>().prefetch = Some((next.clone(), job));
    }
}

/// The decoded part goes in once its worker is done.
fn finish_loading(world: &mut World) {
    let ready = world
        .get_resource_mut::<Ready>()
        .and_then(|mut r| r.0.take());
    let (program, started, result) = {
        let mut host = world.resource_mut::<Host>();
        let Stage::Loading {
            program,
            job,
            started,
        } = &mut host.stage
        else {
            return;
        };
        let result = match ready {
            Some(part) => Ok(part),
            None => match job.take() {
                Some(j) if j.is_finished() => {
                    crate::load_timer::trace(&format!("decoded {program}"));
                    j.join()
                        .unwrap_or_else(|_| Err("the part load thread panicked".into()))
                }
                Some(j) => {
                    *job = Some(j);
                    return;
                }
                None => Err("no part to load".into()),
            },
        };
        (program.clone(), *started, result)
    };
    world.remove_resource::<Ready>();
    match result {
        Ok(part) => enter(world, part, program, started),
        Err(e) => {
            eprintln!("{} rejected: {e}", part_name(&program));
            // In the game the launcher comes back with the reason.
            match flow(&format!("{FAILED}{e}")).filter(|_| program != "launcher") {
                Some(next) => {
                    let program = next.program().to_owned();
                    let job = start_job(world.resource::<Host>().prepare, next);
                    world.resource_mut::<Host>().stage = Stage::Loading {
                        program,
                        job: Some(job),
                        started: Instant::now(),
                    };
                }
                None => {
                    world.write_message(AppExit::error());
                }
            }
        }
    }
}

fn part_name(program: &str) -> &str {
    match program {
        "title" => "Title",
        "wm" => "World map",
        "gummi" => "Gummi flight",
        "event" => "Event",
        "ending" => "Ending",
        "launcher" => "Launcher",
        _ => "Test room",
    }
}

/// Puts a decoded part in: its resources and systems, then its startup.
fn enter(world: &mut World, part: Part, program: String, started: Instant) {
    let decoded = started.elapsed();
    let kept_entities: HashSet<Entity> = world
        .query_filtered::<Entity, Without<IsResource>>()
        .iter(world)
        .collect();
    let kept_resources = world.iter_resources().map(|(info, _)| info.id()).collect();
    {
        let mut host = world.resource_mut::<Host>();
        host.kept_entities = kept_entities;
        host.kept_resources = kept_resources;
    }
    // One game, one window title: the game's own parts keep the window's
    // (a title per part read as a new program starting); a part from an
    // extension (its own name) still names the window.
    if let Ok(mut window) = world
        .query_filtered::<&mut Window, With<PrimaryWindow>>()
        .single_mut(world)
    {
        let title = if part.title.starts_with(GAME_TITLE) {
            GAME_TITLE
        } else {
            part.title.as_str()
        };
        if window.title != title {
            window.title = title.to_owned();
        }
    }
    let install = part
        .install
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    install(&mut PartApp { world });
    // The part's new schedules run on one thread too (low_cost.rs).
    visual::low_cost::single_threaded(&mut world.resource_mut::<Schedules>());
    crate::load_timer::trace(&format!("installed {program}"));
    let _ = world.try_run_schedule(PartStartup);
    world.resource_mut::<Schedules>().remove(PartStartup);
    if let Some(mut trim) = world.get_resource_mut::<visual::low_cost::WorkingSetTrim>() {
        trim.after_load();
    }
    crate::load_timer::trace(&format!("part_ready {program}"));
    eprintln!(
        "{program}: decoded {:.0} ms, in {:.0} ms after the hand-over.",
        decoded.as_secs_f64() * 1e3,
        started.elapsed().as_secs_f64() * 1e3
    );
    // The likely next part starts decoding now (`likely_next`).
    let ahead = likely_next(&program)
        .and_then(flow)
        .map(with_chain)
        .map(|r| (r.clone(), start_job(world.resource::<Host>().prepare, r)));
    let mut host = world.resource_mut::<Host>();
    host.prefetch = ahead;
    host.stage = Stage::Running {
        program,
        started,
        first_frame: false,
    };
}

/// The hand-over a part most likely makes in the game: the title's one row,
/// Continue, opens the world map (`crate::sandbox`). Decoding it while the
/// title shows makes Continue start at once; another choice decodes its
/// own part as usual and the early one is dropped.
fn likely_next(program: &str) -> Option<&'static str> {
    (program == "title" && crate::sandbox::on()).then_some("Continue")
}

/// A resource of the engine itself (Bevy's crates and those under it).
fn engine_owned(type_name: &str) -> bool {
    ["bevy", "wgpu", "gilrs", "winit"]
        .iter()
        .any(|c| type_name.starts_with(c))
}

/// Takes the current part out: its systems, the entities it made and the
/// resources it brought; what it changed in the shared ones is put back.
fn leave(world: &mut World) {
    // A part asked for while this one faded out came too late.
    if let Ok(mut n) = NEXT.lock() {
        *n = None;
    }
    world.resource_scope(|world, mut schedules: Mut<Schedules>| {
        for (_, schedule) in schedules.iter_mut() {
            let _ = schedule.remove_systems_in_set(
                PartSystems,
                world,
                ScheduleCleanupPolicy::RemoveSystemsOnly,
            );
        }
    });
    let kept = std::mem::take(&mut world.resource_mut::<Host>().kept_entities);
    let made: Vec<Entity> = world
        .query_filtered::<Entity, (
            Without<IsResource>,
            Without<Window>,
            Without<Monitor>,
            Without<Gamepad>,
            Without<Observer>,
            Without<SystemIdMarker>,
            // A screenshot asked for this frame is taken after it.
            Without<bevy::render::view::screenshot::Screenshot>,
        )>()
        .iter(world)
        .filter(|e| !kept.contains(e))
        .collect();
    let despawned = made.len();
    for e in made {
        let _ = world.try_despawn(e);
    }
    // The engine's own resources stay: some are made the first time they
    // are needed (`AssetChanges<T>`), not when the part went in.
    let kept = std::mem::take(&mut world.resource_mut::<Host>().kept_resources);
    let brought: Vec<_> = world
        .iter_resources()
        .filter(|(info, _)| !kept.contains(&info.id()) && !engine_owned(&info.name()))
        .map(|(info, _)| info.id())
        .collect();
    let names: Vec<String> = brought
        .iter()
        .filter_map(|&id| world.components().get_info(id))
        .map(|info| info.name().to_string())
        .collect();
    crate::load_timer::trace(&format!(
        "left: {despawned} entities, resources {}",
        names.join(", ")
    ));
    for id in brought {
        world.remove_resource_by_id(id);
    }
    // The 2D sheets the part added go too: the list is the overlay
    // plugin's, so it kept every part's images (a chained story run from New
    // Game ran the GPU out of memory on Day 6).
    let sheets = world
        .get_resource_mut::<visual::overlay::Ui2dFrame>()
        .map_or(0, |mut f| f.clear_sheets());
    crate::load_timer::trace(&format!(
        "left: {sheets} sheets, {} images remain",
        world.resource::<Assets<Image>>().len()
    ));
    // The shared state a part may have changed.
    world.insert_resource(Time::<Fixed>::from_hz(60.));
    world.insert_resource(ClearColor(Color::BLACK));
    world.insert_resource(if audio::test_pace::on() {
        WinitSettings::continuous()
    } else {
        WinitSettings::game()
    });
    {
        let mut time = world.resource_mut::<Time<Virtual>>();
        time.unpause();
        time.set_relative_speed(1.);
        time.set_max_delta(Duration::from_millis(250));
    }
    if let Ok((mut window, mut cursor)) = world
        .query_filtered::<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>()
        .single_mut(world)
    {
        window.visible = true;
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }
    visual::overlay::configure_camera(world, 0, false);
    crate::loading_screen::hold(false);
    crate::loading_screen::set_leaving(0.);
}

/// The part a request names, decoded.
pub fn prepare(request: Request) -> Prepared {
    crash_report::set_detail("Part last loaded", format!("{request:?}"));
    let text = |e: Box<dyn std::error::Error>| e.to_string();
    match request {
        Request::Title(o) => crate::title::prepare(o).map_err(text),
        Request::WorldMap(o) => crate::world_map::prepare(o).map_err(text),
        Request::Event(o) => crate::cutscene::prepare(o).map_err(text),
        Request::Ending(o) => crate::ending::prepare(o).map_err(text),
        Request::Gummi(o) => crate::gummi_flight::prepare(o).map_err(text),
        Request::Launcher(o) => crate::launcher::prepare(o).map_err(text),
        Request::Room(kind, o) => crate::test_room::prepare(kind, o).map_err(text),
    }
}

/// An unattended run's command line (captures, tours): its window stays
/// behind the owner's and leaves the keyboard alone. (A request says so
/// itself: `Request::unattended`.)
pub fn unattended(args: &[PathBuf]) -> bool {
    args.iter().filter_map(|a| a.to_str()).any(|a| {
        a.starts_with("--autoplay")
            || (a.starts_with("--") && a.ends_with("-tour"))
            || matches!(a, "--soak" | "--room-survey")
    })
}

/// Runs the part a command line names as the first part (`kh2fm
/// <program> <args>`): the process's own arguments, read once here.
/// `--perf <new-dir>` is the host's own (the per-frame record of the whole
/// run, perf.rs), taken out before the part's options are read.
pub fn run_command_line(program: &str, mut args: Vec<PathBuf>) -> Result<AppExit, String> {
    let perf_dir = args
        .iter()
        .position(|a| a == "--perf")
        .filter(|&i| cfg!(feature = "perf-diag") && i + 1 < args.len())
        .map(|i| {
            args.remove(i);
            args.remove(i)
        });
    let first = Request::from_command_line(program, args)?;
    let boot = Boot {
        visible: true,
        unattended: first.unattended(),
        prepare,
    };
    Ok(run_with(first, boot, perf_dir))
}

/// Runs `program` as the first part, as `kh2fm <program>` does.
pub fn run_program(program: &str, args: Vec<PathBuf>) -> std::process::ExitCode {
    match run_command_line(program, args) {
        Ok(exit) => exit_code(exit),
        Err(e) => {
            eprintln!("{} rejected: {e}", part_name(program));
            std::process::ExitCode::FAILURE
        }
    }
}

pub fn exit_code(exit: AppExit) -> std::process::ExitCode {
    match exit {
        AppExit::Success => std::process::ExitCode::SUCCESS,
        AppExit::Error(code) => std::process::ExitCode::from(code.get()),
    }
}
