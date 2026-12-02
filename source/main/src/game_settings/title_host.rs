//! The Game Settings overlay over the title. The exe allows it while the
//! title menu takes input (FUN_1402b35a0 calls FUN_140101f60(1) each frame
//! its rows are up, and clears it as the title decides, idles into the
//! demo or leaves), and its first run opens it by itself at boot, before
//! the title plays (the widget's first-run flag, FUN_14014eb70).
//!
//! The title part gets what the overlay needs from the room: the rewrite's
//! settings file (beside the title's configuration, as the room keeps it
//! beside its own), the PC key bindings, and a small host that carries the
//! title's tick, its log lines and whether the menu allows the overlay.
//! While the overlay is up the title's own frame does not run (the exe runs
//! the overlay's loop in place of the game's frame).
use super::{GameSettings, Host, Input, keys_opened, run};
use crate::test_room::settings_room::{self, SettingsRes};
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use std::path::PathBuf;
use std::sync::Arc;
use visual::input::{self, Controls};
use visual::screen_filter::ScreenFilterSettings;

/// What the title tells the overlay and the overlay tells the title.
#[derive(Resource)]
pub struct TitleHost {
    /// The title's 60 Hz tick.
    pub tick: u64,
    pub unattended: bool,
    root: PathBuf,
    events: Vec<serde_json::Value>,
    /// The title menu takes input (DAT_14079cee0 set by FUN_1402b35a0).
    pub allowed: bool,
    /// The overlay holds the screen: the title's frame waits.
    pub up: bool,
    /// Esc went to the overlay this frame (the title does not quit on it).
    pub esc_taken: bool,
    /// Quit Game was confirmed.
    pub quit: bool,
    /// The first run was looked for (once, at the part's start).
    started: bool,
}

impl Host for TitleHost {
    fn tick(&self) -> u64 {
        self.tick
    }

    fn unattended(&self) -> bool {
        self.unattended
    }

    fn root(&self) -> Option<PathBuf> {
        Some(self.root.clone())
    }

    fn event(&mut self, value: serde_json::Value) {
        self.events.push(value);
    }
}

impl TitleHost {
    /// The overlay's log lines since the last call, for the title's log.
    pub fn take_events(&mut self) -> Vec<serde_json::Value> {
        std::mem::take(&mut self.events)
    }
}

/// The overlay's resources for the title part.
pub struct TitleOverlay {
    settings: SettingsRes,
    controls: Controls,
    host: TitleHost,
}

impl TitleOverlay {
    /// The settings at `path` (None: an unattended run that keeps the
    /// defaults and saves nothing), and the PC bindings as the room reads
    /// them; unattended runs keep the exe's defaults and read no device.
    pub fn new(
        source: Arc<ProbeSource>,
        path: Option<PathBuf>,
        root: PathBuf,
        unattended: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let settings = SettingsRes::new(source, path, None)?;
        let assign = if unattended {
            input::Assign::Fixed(input::Devices::None)
        } else {
            input::Assign::Auto
        };
        let mut controls = crate::pc_controls::load(assign, unattended);
        if !unattended && let Some(keys) = &settings.current.keys {
            keys.apply(&mut controls.bindings);
        }
        Ok(Self {
            settings,
            controls,
            host: TitleHost {
                tick: 0,
                unattended,
                root,
                events: Vec::new(),
                allowed: false,
                up: false,
                esc_taken: false,
                quit: false,
                started: false,
            },
        })
    }

    pub fn insert(self, app: &mut crate::host::PartApp) {
        app.init_resource::<GameSettings>()
            .insert_resource(self.settings)
            .insert_resource(self.controls)
            .insert_resource(self.host);
    }
}

/// One frame of the overlay over the title: the first run at the start,
/// Esc or Square on the title menu, the pages; the window follows the
/// settings.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut gs: ResMut<GameSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    mut settings: ResMut<SettingsRes>,
    mut controls: ResMut<Controls>,
    mut filter: ResMut<ScreenFilterSettings>,
    mut host: ResMut<TitleHost>,
    mut windows: Query<&mut Window>,
) {
    let host = &mut *host;
    if !host.started {
        host.started = true;
        if settings.first_run() {
            gs.first_run(&settings, host);
        }
    }
    let was_up = gs.up();
    let input = Input {
        keys: &keys,
        mouse: &mouse,
        pads: pads.iter().map(|(g, _)| g).collect(),
        pad_names: pads
            .iter()
            .map(|(_, n)| n.map(|n| n.as_str().to_owned()).unwrap_or_default())
            .collect(),
    };
    let allowed = host.allowed;
    run(
        &mut gs,
        &input,
        &mut settings,
        &mut controls,
        &mut filter,
        host,
        allowed,
    );
    keys_opened(&mut gs, &controls, host);
    host.up = gs.up();
    host.quit |= gs.quit;
    host.esc_taken = keys.just_pressed(KeyCode::Escape) && (allowed || was_up || host.up);
    // The window's mode and V-Sync, as the room applies them. An
    // unattended run keeps its window (a scripted Screen Mode must not
    // cover the desktop it runs on).
    if let Ok(mut w) = windows.single_mut() {
        let (mode, present) = settings_room::window_look(&settings.current);
        if w.mode != mode && !host.unattended {
            w.mode = mode;
        }
        if w.present_mode != present {
            w.present_mode = present;
        }
    }
}
