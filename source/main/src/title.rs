//! The KH2FM title screen from the selected Steam installation:
//! `menu/us/title.2ld` played by the translated layout player and title
//! task (`visual::title`), drawn on the GPU in the original's 2D
//! space, with the system sounds from se000 and the exe's pad/keyboard
//! mapping (pad mode 7).
//!
//! Every launch checks the selected source (executable and indexes rehashed,
//! each package byte read verified against the full-scan record). Esc or
//! the pad's Square opens the PC Game Settings overlay while the menu's
//! rows take input (`game_settings::title_host`), and a first run (no
//! settings file yet) asks the keyboard layout before the title plays;
//! elsewhere Esc quits [rewrite]. The sandbox title's MODS row opens the
//! Mods screen over the rows (`crate::mods::screen`) [rewrite].
use crate::save_files;
use bevy::{
    app::AppExit,
    input::mouse::MouseWheel,
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use data::probe_source::ProbeSource;
use data::sprite_sequence::Quad;
use serde::Deserialize;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use visual::controller::{self, Pad};
use visual::fade::{self, Fade};
use visual::field_command_menu::Font;
use visual::hud::{self, SystemFont};
use visual::input;
use visual::menu_screen::{self, Menu2ld};
use visual::new_game::{self, NewGame, Texts};
use visual::overlay::Ui2dFrame;
use visual::sound::{self, Banks, Music};
use visual::sprite_player::Sheet;
use visual::title::{Action, Event, State, Title};
use visual::title_banner;

#[derive(Deserialize, Clone)]
struct Locator {
    index: String,
    ordinal: usize,
    name_hash: [u8; 16],
}

#[derive(Deserialize)]
struct Config {
    schema_version: u32,
    source_content_identity: String,
    /// menu/us/title.2ld.
    title: Locator,
    /// se/se000.win32.scd (system sounds).
    #[serde(default)]
    system_sounds: Option<Locator>,
    /// Play the first-boot splash (scene 8: Disney, Square Enix, copyright)
    /// before the title. The exe plays it on every process start
    /// (FUN_14014ed40 → FUN_140150870, boot-01), so it defaults on.
    #[serde(default = "yes")]
    first_boot: bool,
    /// msg/us/sys.bar, msg/us/fontimage.bar and msg/us/fontinfo.bar for the
    /// New Game dialog.
    messages: Locator,
    font_image: Locator,
    font_info: Locator,
    /// vagstream/Title.win32.scd.
    #[serde(default)]
    music: Option<Locator>,
}

fn yes() -> bool {
    true
}

/// Mixer key of the title stream (FUN_140537420's single AxaSoundStream).
const BGM_KEY: u32 = 9_999_000;

/// The dialog's art: title.2ld image 0.
const DIALOG_IMAGE: usize = 0;
/// The fade quad at 16:9 (FUN_140156940: margin 85).
const FADE_RECT: [f32; 4] = [-86., -1., 598., 417.];

/// Title image 8's device-glyph alternates (FUN_1402b40d0): replacement N
/// for keyboard, Xbox, PlayStation and other pads.
const GLYPH_IMAGE: usize = 8;
const GLYPHS: [usize; 4] = [8, 9, 10, 11];

/// Unattended plan: presses by tick, captures by tick. Rows down and up,
/// New Game, Proud, vibration ON, back out of the confirm page, confirm.
const AUTOPLAY_PRESSES: &[(u64, u64)] = &[
    (700, pad_bits::DOWN),
    (740, pad_bits::UP),
    (780, pad_bits::DECIDE),
    (840, pad_bits::DOWN),
    (880, pad_bits::DECIDE),
    (940, pad_bits::DECIDE),
    (1000, pad_bits::CANCEL),
    (1060, pad_bits::DECIDE),
    (1120, pad_bits::DECIDE),
];
const AUTOPLAY_CAPTURES: &[u64] = &[
    60, 240, 450, 690, 750, 790, 800, 830, 845, 900, 970, 1010, 1080, 1125, 1135, 1200, 1300,
];
const AUTOPLAY_END: u64 = 1450;

/// The idle demo's event: es01's program 56 plays event 994 (`lop`).
const DEMO_EVENT: &str = "es:1:994";

/// Unattended plan for the Theater (`--autoplay-theater`, the row shown
/// with `KH2RW_THEATER=1` when no file has cleared the game): down twice
/// to THEATER, open it, down a chapter, page down, open the first chapter,
/// down to its first scene, back out to the title.
const THEATER_PRESSES: &[(u64, u64)] = &[
    (700, pad_bits::DOWN),
    (740, pad_bits::DOWN),
    (780, pad_bits::DECIDE),
    (860, pad_bits::DOWN),
    (900, 0x4000),
    (940, 0x8000),
    (980, pad_bits::UP),
    (1020, pad_bits::DECIDE),
    (1060, pad_bits::DOWN),
    (1140, pad_bits::CANCEL),
    (1200, pad_bits::CANCEL),
];
const THEATER_CAPTURES: &[u64] = &[830, 920, 1000, 1080, 1180, 1240];
/// `--autoplay-theater-play`: into the first chapter and play its second
/// scene (the event part starts with `KH2RW_CHAIN=1`).
const THEATER_PLAY_PRESSES: &[(u64, u64)] = &[
    (700, pad_bits::DOWN),
    (740, pad_bits::DOWN),
    (780, pad_bits::DECIDE),
    (860, pad_bits::DECIDE),
    (900, pad_bits::DOWN),
    (920, pad_bits::DOWN),
    (960, pad_bits::DECIDE),
];
const THEATER_PLAY_CAPTURES: &[u64] = &[830, 900, 940];
/// `--autoplay-look`: no presses, captures only (a title coming back
/// from a Theater scene).
const LOOK_CAPTURES: &[u64] = &[120, 400];
const LOOK_END: u64 = 480;

/// `--autoplay-settings`: the title presses `KH2RW_TITLE_PRESSES` lists
/// (`<tick>:<up|down|left|right|decide|cancel|square|triangle>,...`; none by default: the Game
/// Settings overlay's own script, `KH2RW_GAME_SETTINGS`, and the Mods
/// screen's, `KH2RW_MODS_SCREEN`, drive those); captures at the ticks
/// `KH2RW_TITLE_CAPTURES` lists, the run ending 30 ticks after the last.
fn settings_presses() -> &'static [(u64, u64)] {
    static PRESSES: std::sync::OnceLock<Vec<(u64, u64)>> = std::sync::OnceLock::new();
    PRESSES.get_or_init(|| {
        std::env::var("KH2RW_TITLE_PRESSES")
            .unwrap_or_default()
            .split(',')
            .filter_map(|p| {
                let (tick, what) = p.split_once(':')?;
                let bits = match what.trim() {
                    "up" => pad_bits::UP,
                    "down" => pad_bits::DOWN,
                    "decide" => pad_bits::DECIDE,
                    "cancel" => pad_bits::CANCEL,
                    // The pad mode's Square and Triangle (Import save,
                    // Delete file).
                    "square" => 0x800,
                    "left" => 0x40,
                    "right" => 0x80,
                    "triangle" => 0x1000,
                    _ => return None,
                };
                Some((tick.trim().parse().ok()?, bits))
            })
            .collect()
    })
}

fn settings_captures() -> &'static [u64] {
    static TICKS: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();
    TICKS.get_or_init(|| {
        let mut t: Vec<u64> = std::env::var("KH2RW_TITLE_CAPTURES")
            .unwrap_or_default()
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        t.sort_unstable();
        t
    })
}
const THEATER_END: u64 = 1300;

/// Unattended plan for the Load menu (`--autoplay-files`): down to Load,
/// open it, move, page, ask to delete, back out of the question, load a slot.
const FILES_PRESSES: &[(u64, u64)] = &[
    (700, pad_bits::DOWN),
    (760, pad_bits::DECIDE),
    (900, 0x1000),
    (1000, pad_bits::CANCEL),
    (1060, pad_bits::DECIDE),
];
const FILES_CAPTURES: &[u64] = &[700, 880, 940, 1040, 1075, 1200];
const FILES_END: u64 = 1250;

/// Unattended plan for loading a file (`--autoplay-load`, a story chain
/// test's title after the ending's Save): down to Load, open it, load the
/// slot under the cursor (the one written last); the presses go by what
/// the title shows (`Session::load_press`). The run goes on in the loaded
/// file's room.
const LOAD_CAPTURES: &[u64] = &[690, 1100];
const LOAD_END: u64 = 3000;
/// The Load row of the title's rows.
const LOAD_ROW: usize = 1;

/// Unattended plan for the save point menu (`--autoplay-savepoint`): the menu
/// opens at tick 720 as at a world point; down to World Map and its question,
/// back, Save, the list, the overwrite question, back out to the rows.
const SAVEPOINT_PRESSES: &[(u64, u64)] = &[
    (850, pad_bits::DOWN),
    (950, pad_bits::DECIDE),
    (1050, pad_bits::CANCEL),
    (1100, pad_bits::UP),
    (1150, pad_bits::DECIDE),
    (1300, pad_bits::DECIDE),
    (1400, pad_bits::CANCEL),
    (1450, pad_bits::CANCEL),
];
const SAVEPOINT_CAPTURES: &[u64] = &[800, 900, 1010, 1250, 1350, 1500];
const SAVEPOINT_END: u64 = 1550;
const AUTOPLAY_WARMUP_FRAMES: u64 = 30;

mod pad_bits {
    pub use visual::title::bits::*;
}

#[derive(Resource)]
struct Session {
    menu: Menu2ld,
    first_boot: bool,
    title: Option<Title>,
    dialog: Option<NewGame>,
    music_rx: Option<sound::MusicSlot>,
    music: Option<Music>,
    /// The title asked for its stream (FUN_140537420) and it has started.
    bgm_wanted: bool,
    bgm_started: bool,
    texts: Texts,
    font: SystemFont,
    font_sheet: usize,
    /// The font image's icon plane (0x09 icons).
    icons: SystemFont,
    icon_sheet: usize,
    /// This frame's 2D draw (taken before the title task's logic, as the
    /// sprite draw task runs before it).
    snapshot: Vec<(usize, Vec<Quad>)>,
    fade: Fade,
    fade_drawn: bool,
    pad: Pad,
    wheel: f32,
    keyboard_last: bool,
    glyph: usize,
    /// Sheet slot per layout image (image 8 follows the device).
    image_sheets: Vec<usize>,
    glyph_sheets: [Option<usize>; 4],
    white: usize,
    banks: Banks,
    output: Option<audio::Output>,
    handoff: Option<Action>,
    tick: u64,
    rendered_frames: u64,
    log: Option<File>,
    limit: Option<u64>,
    autoplay: Option<PathBuf>,
    captures_taken: usize,
    capture_pending: bool,
    exit_code: Option<u8>,
    /// The Load menu's art and state; None when `save.2ld` is missing.
    files: Option<save_files::Files>,
    files_plan: bool,
    savepoint_plan: bool,
    /// `--autoplay-load`: the Load list, the last file loaded.
    load_plan: bool,
    loaded_slot: Option<usize>,
    /// The chosen slot's image, for the room the launcher starts next.
    loaded_image: Option<Box<save::data::SaveData>>,
    /// The Theater (FUN_1402b9a20), when its files are installed.
    theater: Option<crate::theater::Screen>,
    /// The event part a Theater pick starts.
    theater_request: Option<crate::host::Request>,
    /// `--autoplay-theater`.
    theater_plan: bool,
    /// `--autoplay-theater-play`: the plan picks a scene.
    theater_play: bool,
    /// `--autoplay-look`: captures only.
    look_plan: bool,
    /// `--autoplay-settings`: captures only, the overlay's script presses.
    settings_plan: bool,
    /// The Steam root and manifest, for the event a pick starts.
    root_manifest: (PathBuf, PathBuf),
    /// This title's config, for the title after an event.
    title_config: PathBuf,
    /// The source, for a pick's lookups.
    source: Option<std::sync::Arc<ProbeSource>>,
    /// The volumes last given to the mixer (the settings' music and effect
    /// gains).
    gains: Option<(f32, f32, f32)>,
    /// The Load list's "Import save" (file picker open, or the list of
    /// the chosen file's saves) [rewrite design].
    importing: Option<Importing>,
    /// Where "Import save" was drawn last frame (layout units).
    import_prompt: Option<[f32; 4]>,
    /// This frame's left click landed on "Import save".
    import_click: bool,
    /// Host API 1.5: a code mod's title row (its slot) and the sandbox
    /// title's row words with it (`continue_row::words`).
    mod_row: Option<(usize, Vec<visual::title::continue_row::Word>)>,
    /// After the picker: presses wait until every button is let go, so
    /// the one that closed it does not reach the menu.
    hold_presses: bool,
}

enum Importing {
    Picking(crate::save_import::Picker),
    List(crate::save_import::ImportList),
}

impl Session {
    fn presses(&self) -> &'static [(u64, u64)] {
        if self.settings_plan {
            settings_presses()
        } else if self.look_plan {
            &[]
        } else if self.theater_plan && self.theater_play {
            THEATER_PLAY_PRESSES
        } else if self.theater_plan {
            THEATER_PRESSES
        } else if self.savepoint_plan {
            SAVEPOINT_PRESSES
        } else if self.load_plan {
            &[]
        } else if self.files_plan {
            FILES_PRESSES
        } else {
            AUTOPLAY_PRESSES
        }
    }

    /// `--autoplay-load`'s press at `tick`: one every 40 ticks from 600, by
    /// what shows (the rows come up once the music is decoded, not at a set
    /// tick). On the rows, Down until the cursor is on Load, then Decide;
    /// on the file list, Decide on the slot under the cursor.
    fn load_press(&self, tick: u64) -> u64 {
        if !self.load_plan || tick < 600 || !tick.is_multiple_of(40) {
            return 0;
        }
        if self.files.as_ref().is_some_and(|f| f.ui.is_some()) {
            return pad_bits::DECIDE;
        }
        match self.title.as_ref() {
            Some(t) if t.state == visual::title::State::Menu && !t.leaving => {
                if t.cursor == LOAD_ROW {
                    pad_bits::DECIDE
                } else {
                    pad_bits::DOWN
                }
            }
            _ => 0,
        }
    }

    fn captures(&self) -> &'static [u64] {
        if self.settings_plan {
            settings_captures()
        } else if self.look_plan {
            LOOK_CAPTURES
        } else if self.theater_plan && self.theater_play {
            THEATER_PLAY_CAPTURES
        } else if self.theater_plan {
            THEATER_CAPTURES
        } else if self.savepoint_plan {
            SAVEPOINT_CAPTURES
        } else if self.load_plan {
            LOAD_CAPTURES
        } else if self.files_plan {
            FILES_CAPTURES
        } else {
            AUTOPLAY_CAPTURES
        }
    }

    fn end(&self) -> u64 {
        if self.settings_plan {
            settings_captures().last().map_or(60, |t| t + 30)
        } else if self.look_plan {
            LOOK_END
        } else if self.theater_plan {
            THEATER_END
        } else if self.savepoint_plan {
            SAVEPOINT_END
        } else if self.load_plan {
            LOAD_END
        } else if self.files_plan {
            FILES_END
        } else {
            AUTOPLAY_END
        }
    }

    fn event(&mut self, value: serde_json::Value) {
        crate::event_log::write_to(&mut self.log, &value);
    }

    fn play(&mut self, se: u32, cause: &str) {
        let resolved = self.banks.request(se).unwrap_or_else(|e| {
            eprintln!("Sound {se} failed to decode: {e}");
            None
        });
        let tick = self.tick;
        self.event(
            serde_json::json!({"event":"sound","tick":tick,"id":se,"cause":cause,
            "layers":resolved.as_ref().map(|r| r.layers.len())}),
        );
        if let (Some(output), Some(r)) = (self.output.as_ref(), resolved)
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, se, r.volume, 1.);
            }
        }
    }
}

fn read_limited(path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(1_048_577).read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err("selection exceeds 1 MiB".into());
    }
    Ok(bytes)
}

fn setup(
    mut session: ResMut<Session>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let s = &mut *session;
    let count = s.menu.image_sizes.len();
    for k in 0..count {
        let t = s.menu.replacements[k].take().expect("checked at load");
        s.image_sheets
            .push(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
    }
    for (slot, n) in GLYPHS.into_iter().enumerate() {
        if n == GLYPH_IMAGE {
            s.glyph_sheets[slot] = Some(s.image_sheets[GLYPH_IMAGE]);
        } else if let Some((t, scale)) = s.menu.texture_for(GLYPH_IMAGE, n) {
            let (rgba, size) = (t.rgba.clone(), t.size);
            s.glyph_sheets[slot] = Some(frame.add_sheet(&mut images, rgba, size, scale));
        }
    }
    if let Some(f) = s.files.as_mut() {
        let own = f.made_icon_pictures();
        for k in 0..f.menu.image_sizes.len() {
            if let Some(t) = f.menu.replacements[k].take() {
                f.sheets
                    .push(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
            }
        }
        // (Made worlds' own card icons, after the menu's pictures.)
        for (world, origin, picture, scale) in own {
            let sheet = f.sheets.len();
            f.sheets
                .push(frame.add_sheet(&mut images, picture.rgba, picture.size, scale));
            f.made_icons.push(visual::file_menu::MadeIcon {
                world,
                sheet,
                origin,
            });
        }
    }
    s.white = frame.add_sheet(&mut images, vec![255; 4], [1, 1], 1.);
    if let Some(th) = s.theater.as_mut() {
        for k in 0..th.menu.image_sizes.len() {
            let slot = th.menu.replacements[k]
                .take()
                .map(|t| frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
            th.sheets.push(slot);
        }
        // The mods' chapters' own pictures, after the layout's images.
        for (chapter, scene, picture) in std::mem::take(&mut th.pictures) {
            let image = picture.map(|(rgba, size)| {
                th.sheets
                    .push(Some(frame.add_sheet(&mut images, rgba, size, 1.)));
                th.sheets.len() - 1
            });
            th.own.push(visual::theater::OwnPicture {
                chapter,
                scene,
                image,
            });
        }
    }
    s.font_sheet = frame.add_sheet(
        &mut images,
        std::mem::take(&mut s.font.rgba),
        s.font.size,
        s.font.texel_scale as f32,
    );
    s.icon_sheet = frame.add_sheet(
        &mut images,
        std::mem::take(&mut s.icons.rgba),
        s.icons.size,
        s.icons.texel_scale as f32,
    );
    // FUN_1402b4c60: fade.out(0), near-instant black; the task then fades
    // in over 0x3c.
    s.fade.fade_out(0, false);
    while s.fade.state != fade::State::Held {
        s.fade.update(1.);
    }
    s.fade.fade_in(0x3c, false);
}

fn collect_wheel(mut wheel: MessageReader<MouseWheel>, mut session: ResMut<Session>) {
    for w in wheel.read() {
        session.wheel += w.y;
    }
}

/// The settings' volumes on the title's mixer, when they changed.
fn apply_gains(s: &mut Session, settings: Option<&crate::test_room::settings_room::SettingsRes>) {
    // The settings' volumes on the title's mixer.
    if let Some(set) = &settings {
        let gains = (
            set.current.music_gain(),
            set.current.effects_gain(),
            set.current.voices_gain(),
        );
        if s.gains != Some(gains)
            && let Some(o) = &s.output
            && let Ok(mut m) = o.mixer.lock()
        {
            m.set_gains(gains.0, gains.1, gains.2, &[BGM_KEY]);
            s.gains = Some(gains);
        }
    }
}

/// The frame's presses (or the autoplay's) into the pad, the device's
/// button pictures, and what the title rows take: `(file menu open,
/// pressed)`.
fn read_input(
    s: &mut Session,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    pads: &Query<(&Gamepad, Option<&Name>)>,
    controls: Option<&input::Controls>,
) -> (bool, u64) {
    let tick = s.tick;
    let default = input::Controls::default();
    let controls = controls.unwrap_or(&default);
    let (data, keyboard, pad_glyph) = input::read_devices(keys, mouse, s.wheel, pads, controls);
    let pad_glyph = pad_glyph.map(usize::from);
    s.wheel = 0.;
    let mut logical = controller::logical(controller::raw(&data), controller::MODE_TITLE);
    if s.autoplay.is_some() {
        logical = s
            .presses()
            .iter()
            .filter(|(at, _)| *at == tick)
            .fold(0, |acc, (_, b)| acc | b)
            | s.load_press(tick);
    }
    s.pad.update(logical, 1.);
    let file_open = s.files.as_ref().is_some_and(|f| f.ui.is_some());
    let trig = if file_open { 0 } else { s.pad.pressed };
    if s.pad.pressed != 0 {
        s.event(serde_json::json!({"event":"input","tick":tick,"trig":trig}));
    }
    // FUN_1402b40d0: keyboard activity selects the keyboard sheet.
    if keyboard {
        s.keyboard_last = true;
    } else if pad_glyph.is_some() {
        s.keyboard_last = false;
    }
    let glyph = if s.keyboard_last {
        0
    } else {
        pad_glyph.unwrap_or(s.glyph)
    };
    if glyph != s.glyph && s.glyph_sheets[glyph].is_some() {
        s.glyph = glyph;
        s.event(
            serde_json::json!({"event":"device_glyph","tick":tick,"replacement":GLYPHS[glyph]}),
        );
    }
    s.image_sheets[GLYPH_IMAGE] = s.glyph_sheets[s.glyph].expect("glyph sheet");
    (file_open, trig)
}

/// The layouts advance and the frame's sprites are gathered: title rows,
/// the Load menu, the New Game dialog and the Theater list.
fn layouts_and_draw(s: &mut Session, view_width: f32) {
    // Sprite and layout tasks (priority ~0x7532) run first, then the 2D
    // draw (103000), then the title task (300000), then the fade (330000).
    if let Some(t) = s.title.as_mut() {
        t.update_layouts(&s.menu.layout, 1.);
    }
    let dialog_seq = &s.menu.layout.sequences[0];
    if let Some(d) = s.dialog.as_mut() {
        d.update_sprites(dialog_seq);
    }
    s.snapshot.clear();
    if let Some(t) = &s.title {
        use visual::title::continue_row::{self, Rows};
        let main = menu_screen::draw(&s.menu, &t.main, [0, 0]);
        let cursor = t
            .cursor_layout
            .as_ref()
            .map(|c| menu_screen::draw(&s.menu, c, [0, 0]))
            .unwrap_or_default();
        // The sandbox title's five rows are the cursor layout's four,
        // respelled, a fifth made from their own pieces, all packed to fit
        // (`continue_row::Rows`), measured each frame off its labels.
        let rows = t
            .continue_only
            .then(|| {
                let labels: Vec<_> = cursor
                    .iter()
                    .filter(|b| b.image == continue_row::IMAGE)
                    .flat_map(|b| b.quads.iter().copied())
                    .collect();
                Rows::measure(&labels)
            })
            .flatten();
        for (is_cursor, mut b) in main
            .into_iter()
            .map(|b| (false, b))
            .chain(cursor.into_iter().map(|b| (true, b)))
        {
            if t.continue_only && b.image == continue_row::IMAGE {
                match (rows.filter(|_| is_cursor), &s.mod_row) {
                    (Some(rows), Some((_, words))) => {
                        rows.compose_rows(&mut b.quads, t.cursor, words)
                    }
                    (Some(rows), None) => rows.compose(&mut b.quads, t.cursor),
                    (None, _) => continue_row::apply(&mut b.quads, false),
                }
                if !is_cursor && let Some((_, words)) = &s.mod_row {
                    continue_row::lift_credit(&mut b.quads, words.len());
                }
            }
            if b.image == continue_row::IMAGE {
                continue_row::fit_to_view(&mut b.quads, view_width);
            }
            s.snapshot.push((s.image_sheets[b.image], b.quads));
        }
    }
    if let Some(f) = &s.files
        && let Some(ui) = &f.ui
    {
        let font = Font {
            widths: &s.font.widths,
            pad: 1,
        };
        let d = ui.draw_made(&f.menu, &font, &f.made_icons);
        s.import_prompt = d.import_prompt;
        for (image, quads) in d.art {
            s.snapshot.push((f.sheets[image], quads));
        }
        for (sheet, quads) in d.sheets {
            let slot = match sheet {
                Sheet::Art(image) => f.sheets[image],
                Sheet::Font => s.font_sheet,
                Sheet::Icon => s.icon_sheet,
            };
            s.snapshot.push((slot, quads));
        }
    }
    if let Some(d) = &s.dialog {
        let font = Font {
            widths: &s.font.widths,
            pad: 1,
        };
        for (sheet, quads) in d.sprites.draw(dialog_seq, &font) {
            let slot = match sheet {
                Sheet::Art(image) => s.image_sheets[image],
                Sheet::Font => s.font_sheet,
                Sheet::Icon => s.icon_sheet,
            };
            s.snapshot.push((slot, quads));
        }
    }

    if let (Some(th), Some(t)) = (s.theater.as_ref(), s.title.as_ref())
        && t.state == State::Theater
        && let Some(ui) = th.ui.as_ref()
    {
        let seqs = &th.menu.layout.sequences;
        if let (Some(pictures), Some(ui_seq)) = (seqs.first(), seqs.get(1)) {
            let font = Font {
                widths: &s.font.widths,
                pad: 1,
            };
            let mut draws = ui.draw(pictures, ui_seq, &font);
            // The logo layout over the backdrop and picture, under the rows.
            if let Some(task) = th.task.as_ref() {
                let logo = menu_screen::draw(&th.menu, task, [0, 0])
                    .into_iter()
                    .map(|b| (visual::theater::Sheet::Image(b.image), b.quads));
                let at = draws.len().min(2);
                draws.splice(at..at, logo);
            }
            for (sheet, quads) in draws {
                let slot = match sheet {
                    visual::theater::Sheet::Image(k) => th.sheets.get(k).copied().flatten(),
                    visual::theater::Sheet::Ui => th.sheets.get(50).copied().flatten(),
                    visual::theater::Sheet::Font => Some(s.font_sheet),
                    visual::theater::Sheet::White => Some(s.white),
                };
                if let Some(slot) = slot {
                    s.snapshot.push((slot, quads));
                }
            }
        }
    }
}

/// The title music: its background decode collected, its stream started.
fn music(s: &mut Session) {
    let tick = s.tick;
    // Music: collect the background decode, then start the stream the
    // frame after the title asked for it (only when nothing plays).
    if let Some(slot) = &s.music_rx
        && let Some(result) = slot.lock().ok().and_then(|mut r| r.take())
    {
        s.music_rx = None;
        match result {
            Ok(m) => {
                let stats = m.stats.clone();
                s.music = Some(m);
                s.event(serde_json::json!({"event":"music_decoded","tick":tick,"stats":stats}));
            }
            Err(e) => s.event(serde_json::json!({"event":"music_failed","tick":tick,"error":e})),
        }
    }
    let mut started = false;
    if s.bgm_wanted
        && !s.bgm_started
        && let (Some(m), Some(o)) = (&s.music, &s.output)
        && let Ok(mut mixer) = o.mixer.lock()
    {
        mixer.play(m.clip.clone(), BGM_KEY, m.volume, 1.);
        started = true;
    }
    if started {
        s.bgm_started = true;
        s.event(serde_json::json!({"event":"bgm_start","tick":tick}));
    }
}

/// The title task once the opening fade-in and the music decode are done.
fn start_title(s: &mut Session) {
    let tick = s.tick;
    // FUN_1402b4590: the layouts start once the opening fade-in is done.
    // The decode runs during the opening black; the title waits for it so
    // the stream starts with the layouts [rebuild: the exe streams].
    let music_pending = s.music_rx.is_some();
    if s.title.is_none()
        && s.handoff.is_none()
        && s.fade.state == fade::State::Idle
        && !music_pending
    {
        // The sandbox title has four rows (New Game, Sandbox, Cutscenes,
        // Mods) on the Theater title's layout; its Theater is the Cutscenes
        // screen's.
        let sandbox = crate::sandbox::on();
        let unlocked = s.theater.as_ref().is_some_and(|t| t.unlocked) && !sandbox;
        let mut t = Title::new(&s.menu.layout, s.first_boot, unlocked || sandbox);
        // Back from a Theater scene (FUN_1402b4590 with the theater bit):
        // the list opens again on the same rows (the third row in both).
        if s.theater.as_ref().is_some_and(|t| t.resume.is_some()) {
            t.state = State::Theater;
            t.cursor = 2;
        }
        t.continue_only = sandbox;
        // A code mod's row after LOAD (host API 1.5), when its label is
        // in the title's letters.
        s.mod_row = sandbox
            .then(crate::mods::code::title_entry)
            .flatten()
            .and_then(|(slot, label)| {
                let word = visual::title::continue_row::mod_word(&label);
                if word.is_none() {
                    eprintln!(
                        "A code mod's title row \"{label}\" was left out: its letters must be \
                         ones the title's own labels have (no F, J or Z)."
                    );
                }
                Some((slot, visual::title::continue_row::words(Some(&word?))))
            });
        t.mod_row = s.mod_row.is_some();
        // Rows after the mod's stand one lower.
        if t.mod_row && t.cursor >= 2 {
            t.cursor += 1;
        }
        let scene = t.main.scene;
        s.title = Some(t);
        s.event(
            serde_json::json!({"event":"title_start","tick":tick,"scene":scene,
            "theater":unlocked}),
        );
        // The stream starts one yield after the main layout (FUN_1402b4590).
        s.bgm_wanted = true;
    }
}

/// A frame of the New Game dialog while the title waits on it.
fn new_game_dialog(s: &mut Session, t: &mut Title, events: &mut Vec<Event>) {
    let tick = s.tick;
    // FUN_1402b7420 runs inside the title task: the menu frame
    // pauses until the dialog returns.
    match s.dialog.as_mut() {
        None => {
            // The modal starts the frame after the decide.
            let mode = 1;
            let mut d = NewGame::new(s.texts.clone(), DIALOG_IMAGE, mode, true);
            let seq = &s.menu.layout.sequences[0];
            for n in d.frame(seq, s.pad.pressed, s.pad.repeat) {
                events.push(Event::Sound(n));
            }
            s.dialog = Some(d);
        }
        Some(d) => {
            let seq = &s.menu.layout.sequences[0];
            for n in d.frame(seq, s.pad.pressed, s.pad.repeat) {
                events.push(Event::Sound(n));
            }
            if d.finished {
                let (confirmed, values) = (d.confirmed, d.values);
                s.dialog = None;
                s.event(serde_json::json!({"event":"new_game_dialog","tick":tick,
                    "confirmed":confirmed,"mode":values[0],"vibration_on":values[1] == 0}));
                if confirmed {
                    // Story mode: the fresh image the room starts
                    // from, and story events on (crate::story). The
                    // sandbox title's New Game leaves the sandbox.
                    crate::sandbox::disable();
                    // For code mods (host API 1.15): a new game holds none
                    // of their own data, and each is told it began.
                    code_mods::save_data::replace(Default::default());
                    crate::mods::code::tell_all(code_mods::frame::event::NEW_GAME, 0, 0, 0);
                    s.loaded_image = Some(Box::new(crate::story::new_game(crate::story::Choice {
                        difficulty: values[0] as u8,
                        vibration: values[1] == 0,
                    })));
                    crate::story::enable();
                }
                events.extend(t.new_game_result(confirmed));
            }
        }
    }
}

/// What the Cutscenes screen chose: the Theater opens in its place, or a
/// movie's event starts in the event player (its pause list has Continue
/// and Skip Scene), and the title opens the screen again on that movie
/// afterwards.
fn cutscenes_choice(s: &mut Session, c: &mut crate::cutscene_menu::CutscenesMenu) {
    let tick = s.tick;
    if std::mem::take(&mut c.open_theater) {
        match s.title.as_mut() {
            Some(t) if s.theater.is_some() => {
                t.state = State::Theater;
                t.timer = 0.;
            }
            _ => {
                eprintln!("The Theater's files are not installed.");
                s.play(visual::theater::SOUND_LOCKED, "cutscenes");
            }
        }
    }
    let Some(row) = c.play.take() else {
        return;
    };
    let Some(video) = crate::cutscene_menu::VIDEOS.get(row) else {
        return;
    };
    let Some(t) = s.title.as_mut() else {
        return;
    };
    s.theater_request = Some(crate::host::Request::Event(crate::cutscene::EventOptions {
        event: Some(video.event.to_owned()),
        cutscenes: Some(row),
        then_title: Some(s.title_config.clone()),
        ..crate::cutscene::EventOptions::new(s.root_manifest.0.clone(), s.root_manifest.1.clone())
    }));
    // As a Theater pick: 15 frames to black, the BGM to silence.
    t.action = Some(Action::Theater);
    s.handoff = Some(Action::Theater);
    s.fade.fade_out(15, false);
    if let Some(o) = &s.output
        && let Ok(mut m) = o.mixer.lock()
    {
        m.fade(BGM_KEY, 0., 0., audio::FadeEnd::Stop);
    }
    s.bgm_wanted = false;
    s.event(serde_json::json!({"event":"cutscenes_play","tick":tick,
        "movie":video.file,"scene":video.event}));
}

/// A frame of the Theater list; a picked scene becomes the event hand-off.
fn theater_frame(s: &mut Session, t: &mut Title, events: &mut Vec<Event>) {
    let tick = s.tick;
    let mut logged = Vec::new();
    if let Some(th) = s.theater.as_mut() {
        let resume = th.resume.take();
        if th.task.is_none() {
            let scene = usize::from(resume.is_some());
            let mut task = data::menu_layout::LayoutTask::new(&th.menu.layout, scene);
            task.next = Some(1);
            th.task = Some(task);
        }
        if let Some(task) = th.task.as_mut() {
            task.update(&th.menu.layout, 1.);
        }
        let (views, texts) = (th.views.clone(), th.texts.clone());
        let own = th.own.clone();
        let ui = th.ui.get_or_insert_with(|| {
            let mut ui = visual::theater::Theater::new(views, texts, resume);
            ui.set_pictures(own);
            ui
        });
        let outs = if s.handoff.is_some() {
            Vec::new()
        } else {
            ui.frame(s.pad.pressed, s.pad.repeat)
        };
        let cursors = ui.cursors();
        for out in outs {
            match out {
                visual::theater::Out::Sound(n) => events.push(Event::Sound(n)),
                visual::theater::Out::Leave => {
                    th.ui = None;
                    th.task = None;
                    t.state = State::Menu;
                    t.timer = 0.;
                }
                visual::theater::Out::Play { chapter, scene } => {
                    let picked = s
                        .source
                        .as_ref()
                        .ok_or_else(|| "no source".to_owned())
                        .and_then(|src| th.queue(src, chapter, scene).map_err(|e| e.to_string()));
                    match picked {
                        Ok(queue) => {
                            use crate::cutscene::EventOptions;
                            s.theater_request = Some(crate::host::Request::Event(EventOptions {
                                event: Some(queue[0].clone()),
                                theater: Some(cursors),
                                then_title: Some(s.title_config.clone()),
                                theater_queue: queue[1..].to_vec(),
                                ..EventOptions::new(
                                    s.root_manifest.0.clone(),
                                    s.root_manifest.1.clone(),
                                )
                            }));
                            // FUN_1402b9a20 play: fade out 15
                            // frames black, the BGM to silence.
                            events.push(Event::FadeOut(15));
                            events.push(Event::FadeBgm(0));
                            t.action = Some(Action::Theater);
                            s.handoff = Some(Action::Theater);
                            logged.push(serde_json::json!({"event":"theater_play",
                                "tick":tick,"chapter":chapter,"scene":scene,"queue":queue}));
                        }
                        Err(e) => {
                            eprintln!("Theater scene unavailable: {e}");
                            events.push(Event::Sound(visual::theater::SOUND_LOCKED));
                        }
                    }
                }
            }
        }
    } else {
        t.state = State::Menu;
    }
    for l in logged {
        s.event(l);
    }
}

/// A frame of the Load menu (or the save-point plan's); a loaded file
/// leaves the title.
fn file_menu_frame(
    s: &mut Session,
    t: &mut Title,
    events: &mut Vec<Event>,
    widths: &[u8],
    notice: &mut Option<ResMut<crate::mods::hot_reload::Notice>>,
) {
    let tick = s.tick;
    let mut loaded = None;
    if s.savepoint_plan
        && tick == 720
        && let Some(f) = s.files.as_mut()
        && f.ui.is_none()
    {
        f.backend.refresh();
        let menu = save::menu::Menu::new(
            save::menu::Kind::SavePoint { world_map: true },
            &f.backend,
            f.last_slot,
        );
        f.ui = Some(visual::file_menu::FileMenu::new(
            menu,
            f.texts.clone(),
            &f.menu.layout,
            widths.to_vec(),
        ));
    }
    let mut file_sounds = Vec::new();
    let mut import_events = Vec::new();
    let mut picker_opened = false;
    // The picker's answer: the chosen file's saves listed, or nothing.
    if let Some(Importing::Picking(p)) = &s.importing
        && let Some(answer) = p.take()
    {
        s.importing = None;
        s.hold_presses = true;
        if let Some(file) = answer {
            open_import_list(s, file, widths, notice);
        }
    }
    let picking = matches!(s.importing, Some(Importing::Picking(_)));
    if s.hold_presses && s.pad.held == 0 {
        s.hold_presses = false;
    }
    if let Some(f) = s.files.as_mut()
        && let Some(ui) = f.ui.as_mut()
    {
        // While the picker is open the game takes no presses (a pad's
        // would still reach it).
        let mut pressed = if picking || s.hold_presses {
            Vec::new()
        } else {
            save_files::inputs(s.pad.pressed, s.pad.repeat)
        };
        if s.import_click && !picking {
            // The click is "Import save", not the Decide its button is.
            pressed.retain(|&i| i != save::menu::Input::Decide);
            pressed.push(save::menu::Input::Import);
        }
        let layout = &f.menu.layout;
        let backend: &mut dyn save::menu::Backend = match s.importing.as_mut() {
            Some(Importing::List(list)) => list,
            _ => &mut f.backend,
        };
        for e in ui.frame(layout, backend, &pressed) {
            match e {
                save::menu::Event::Sound(n) => file_sounds.push(n as u32),
                save::menu::Event::Loaded { slot, data } => {
                    f.last_slot = Some(slot);
                    loaded = Some((slot, data));
                }
                save::menu::Event::Closed if ui.menu.kind() == save::menu::Kind::Import => {
                    import_events.push(None);
                }
                save::menu::Event::Closed => ui.close(layout),
                save::menu::Event::OpenImport => {
                    if crate::save_import::PICKER {
                        s.importing = Some(Importing::Picking(crate::save_import::Picker::open()));
                        picker_opened = true;
                    }
                }
                save::menu::Event::Import { slots } => import_events.push(Some(slots)),
                _ => {}
            }
        }
        if ui.is_finished() {
            f.ui = None;
        }
    }
    s.import_click = false;
    if picker_opened {
        s.event(serde_json::json!({"event":"import_picker","tick":tick}));
    }
    for slots in import_events {
        finish_import(s, slots, widths, notice);
    }
    for n in file_sounds {
        s.play(n, "file menu");
    }
    if let Some((slot, data)) = loaded {
        s.event(serde_json::json!({"event":"file_loaded","tick":tick,"slot":slot}));
        s.loaded_slot = Some(slot);
        s.loaded_image = Some(data);
        t.action = Some(Action::Load);
        t.leave(events);
    }
}

/// A file menu over `backend`: the title's Load list offers "Import
/// save", the import list dates its saves.
fn file_ui(
    f: &save_files::Files,
    kind: save::menu::Kind,
    backend: &dyn save::menu::Backend,
    last_slot: Option<usize>,
    widths: &[u8],
) -> visual::file_menu::FileMenu {
    let menu = save::menu::Menu::new(kind, backend, last_slot);
    let mut ui =
        visual::file_menu::FileMenu::new(menu, f.texts.clone(), &f.menu.layout, widths.to_vec());
    ui.import_offer = crate::save_import::PICKER;
    ui.utc_offset = crash_report::utc_offset_seconds();
    ui
}

/// The picker chose `file`: its saves in the import list, in place of the
/// Load list; a file that holds none says so and the Load list stays.
fn open_import_list(
    s: &mut Session,
    file: PathBuf,
    widths: &[u8],
    notice: &mut Option<ResMut<crate::mods::hot_reload::Notice>>,
) {
    let tick = s.tick;
    let found = crate::save_import::read_saves(&file);
    s.event(serde_json::json!({"event":"import_file","tick":tick,
        "saves":found.as_ref().map(|f| f.iter().map(|s| s.slot).collect::<Vec<_>>()).ok(),
        "error":found.as_ref().err()}));
    let found = match found {
        Ok(found) => found,
        Err(e) => {
            eprintln!("Save import from {}: {e}", file.display());
            if let Some(n) = notice.as_mut() {
                n.show(vec![format!("Save import: {e}")]);
            }
            s.play(4, "import refused");
            return;
        }
    };
    let list = crate::save_import::ImportList::new(file, found);
    if let Some(f) = s.files.as_mut() {
        f.ui = Some(file_ui(f, save::menu::Kind::Import, &list, None, widths));
        s.importing = Some(Importing::List(list));
    }
}

/// The import list closed: with `slots`, those saves are written as
/// `KH2RW_NN` files (a notice says what was written); either way the Load
/// list comes back, read again, on the first save imported.
fn finish_import(
    s: &mut Session,
    slots: Option<Vec<usize>>,
    widths: &[u8],
    notice: &mut Option<ResMut<crate::mods::hot_reload::Notice>>,
) {
    let tick = s.tick;
    let Some(Importing::List(list)) = s.importing.take() else {
        return;
    };
    let mut cursor = None;
    if let Some(slots) = slots {
        let dir = save_files::save_folder();
        let result = crate::save_import::import_slots(&list.file, &list.found, &slots, &dir);
        match &result {
            Ok(out) => {
                eprintln!(
                    "Save import from {}: written {}, kept {:?}, same {}",
                    list.file.display(),
                    save_files::slot_numbers(&out.written),
                    out.backed_up,
                    save_files::slot_numbers(&out.same)
                );
                if !out.written.is_empty() {
                    save_files::note_folder_changed();
                }
                cursor = slots.iter().min().copied();
            }
            Err(e) => eprintln!("Save import from {} failed: {e}", list.file.display()),
        }
        s.event(
            serde_json::json!({"event":"import_done","tick":tick,"picked":slots,
            "written":result.as_ref().map(|o| o.written.clone()).ok()}),
        );
        if let Some(n) = notice.as_mut() {
            n.show(crate::save_import::notice_lines(&list.file, &result));
        }
    }
    if let Some(f) = s.files.as_mut() {
        f.backend.refresh();
        let last = cursor.or(f.last_slot);
        f.ui = Some(file_ui(
            f,
            save::menu::Kind::Title,
            &f.backend,
            last,
            widths,
        ));
    }
}

/// What the title task asked for this frame: menus, sounds, fades, leaving.
fn title_events(
    s: &mut Session,
    events: Vec<Event>,
    mut mods: Option<&mut crate::mods::screen::ModsMenu>,
    mut cutscenes: Option<&mut crate::cutscene_menu::CutscenesMenu>,
    widths: &[u8],
) {
    let tick = s.tick;
    for e in events {
        match e {
            Event::OpenFileMenu => {
                if let Some(f) = s.files.as_mut()
                    && f.ui.is_none()
                {
                    // Saves dropped on the window since the title opened.
                    f.backend.refresh();
                    f.ui = Some(file_ui(
                        f,
                        save::menu::Kind::Title,
                        &f.backend,
                        f.last_slot,
                        widths,
                    ));
                    // Menu::new queues its own Open sound on the first frame.
                }
            }
            Event::OpenMods => {
                if let Some(m) = mods.as_mut() {
                    m.request = true;
                }
                s.event(serde_json::json!({"event":"mods_row","tick":tick}));
            }
            Event::OpenCutscenes => {
                if let Some(c) = cutscenes.as_mut() {
                    c.request = true;
                }
                s.event(serde_json::json!({"event":"cutscenes_row","tick":tick}));
            }
            Event::OpenModRow => {
                // The mod's menu holds the title until it gives it back; a
                // folder it needs and the game cannot find is asked for
                // first (File Explorer's picker; not in unattended runs).
                let ask = s.autoplay.is_none();
                let game = PathBuf::from(&s.root_manifest.0);
                let held = s.mod_row.as_ref().is_some_and(|(slot, _)| {
                    crate::mods::code::choose_title_row(*slot, Some(&game), ask)
                });
                s.event(serde_json::json!({"event":"mod_row","tick":tick,"held":held}));
            }
            Event::Sound(n) => s.play(n, "title"),
            Event::FadeOut(n) => s.fade.fade_out(n, false),
            Event::FadeBgm(units) => {
                // FUN_1405373e0(720) [inferred: milliseconds].
                if let Some(o) = &s.output
                    && let Ok(mut m) = o.mixer.lock()
                {
                    m.fade(BGM_KEY, 0., units as f32 / 1000., audio::FadeEnd::Stop);
                }
                s.bgm_wanted = false;
                s.event(serde_json::json!({"event":"bgm_fade","tick":tick,"units":units}));
            }
            Event::Leave(a) => {
                s.handoff = Some(a);
                s.event(serde_json::json!({"event":"leave","tick":tick,"action":format!("{a:?}")}));
            }
            other => s.event(
                serde_json::json!({"event":"title_event","tick":tick,"what":format!("{other:?}")}),
            ),
        }
    }
}

/// One 60 Hz title frame: input, the title task, layouts and fade.
#[allow(clippy::too_many_arguments)]
fn tick(
    frame: Res<Ui2dFrame>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    controls: Option<Res<input::Controls>>,
    mut session: ResMut<Session>,
    overlay: Option<ResMut<crate::game_settings::title_host::TitleHost>>,
    settings: Option<Res<crate::test_room::settings_room::SettingsRes>>,
    mods: Option<ResMut<crate::mods::screen::ModsMenu>>,
    cutscenes: Option<ResMut<crate::cutscene_menu::CutscenesMenu>>,
    notice: Option<ResMut<crate::mods::hot_reload::Notice>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let s = &mut *session;
    s.tick += 1;
    let mut notice = notice;
    let tick = s.tick;
    apply_gains(s, settings.as_deref());
    // The Game Settings overlay runs in place of the title's frame.
    let mut overlay = overlay;
    if let Some(o) = overlay.as_mut() {
        o.tick = tick;
        if o.up {
            o.allowed = false;
            s.wheel = 0.;
            return;
        }
    }
    // So does the Mods screen, from the frame its row is decided.
    let mut mods = mods;
    if mods.as_ref().is_some_and(|m| m.up || m.request) {
        if let Some(o) = overlay.as_mut() {
            o.allowed = false;
        }
        s.wheel = 0.;
        return;
    }
    // And the Cutscenes screen; what it chose is taken up here.
    let mut cutscenes = cutscenes;
    if cutscenes.as_ref().is_some_and(|c| c.up || c.request) {
        if let Some(o) = overlay.as_mut() {
            o.allowed = false;
        }
        s.wheel = 0.;
        return;
    }
    // A code mod holding the title starts the sandbox's Continue (the world
    // map; host API 1.6 `title_continue`), as the row does. The ask is
    // taken every tick, so one made by a mod that does not hold the title
    // is dropped here and cannot fire later, when another mod's row is
    // chosen.
    let asked = code_mods::session::take_title_continue();
    if asked
        && crate::mods::code::title_held()
        && crate::sandbox::on()
        && s.handoff.is_none()
        && let Some(t) = s.title.as_mut()
        && !t.leaving
    {
        crate::mods::code::release_title();
        t.action = Some(Action::Continue);
        let mut ev = vec![Event::Sound(visual::title::SOUND_DECIDE)];
        t.leave(&mut ev);
        s.event(serde_json::json!({"event":"mod_title_continue","tick":tick}));
        title_events(s, ev, None, None, &[]);
    }
    // And a code mod's menu from its title row (host API 1.5).
    if crate::mods::code::title_held() {
        if let Some(o) = overlay.as_mut() {
            o.allowed = false;
        }
        s.wheel = 0.;
        return;
    }
    if let Some(c) = cutscenes.as_mut() {
        cutscenes_choice(s, c);
    }
    let (file_open, trig) = read_input(s, &keys, &mouse, &pads, controls.as_deref());
    // A left click on "Import save" chooses it.
    s.import_click = mouse.just_pressed(MouseButton::Left)
        && s.import_prompt.is_some_and(|[x0, y0, x1, y1]| {
            windows
                .single()
                .ok()
                .and_then(|w| crate::touch_controls::to_layout(w, w.cursor_position()?))
                .is_some_and(|p| p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1)
        });

    layouts_and_draw(s, frame.view_width());
    music(s);
    start_title(s);
    if let Some(mut t) = s.title.take() {
        let before = (
            t.main.scene,
            t.cursor_layout.as_ref().map(|c| c.scene),
            t.state,
        );
        let mut events = Vec::new();
        if t.state == State::NewGameDialog {
            new_game_dialog(s, &mut t, &mut events);
        } else if t.state == State::Theater {
            theater_frame(s, &mut t, &mut events);
        } else {
            events = t.frame(&s.menu.layout, trig, 1.);
        }
        if file_open {
            // The Load menu holds the title: its idle timer does not run.
            t.timer = 0.;
        }
        let widths = s.font.widths.clone();
        file_menu_frame(s, &mut t, &mut events, &widths, &mut notice);
        title_events(
            s,
            events,
            mods.as_deref_mut(),
            cutscenes.as_deref_mut(),
            &widths,
        );
        let after = (
            t.main.scene,
            t.cursor_layout.as_ref().map(|c| c.scene),
            t.state,
        );
        if after != before {
            s.event(
                serde_json::json!({"event":"scene","tick":tick,"main":after.0,"cursor":after.1,
                "state":format!("{:?}",after.2),"cursor_row":t.cursor}),
            );
        }
        // Back (state 3) waits for black, then returns to the launcher.
        let black = s.fade.state == fade::State::Held;
        let back_done = t.state == State::Back && black;
        let left = match s.handoff {
            Some(Action::Demo | Action::Theater) => black,
            Some(_) => t.main.dead,
            None => false,
        };
        if back_done || left {
            let a = s.handoff.unwrap_or(Action::Back);
            s.event(serde_json::json!({"event":"handoff","tick":tick,"action":format!("{a:?}")}));
            s.handoff = Some(a);
        } else {
            s.title = Some(t);
        }
    }
    s.fade_drawn = s.fade.update(1.);
    // FUN_1402b35a0: the overlay is allowed while the rows take input.
    if let Some(o) = overlay.as_mut() {
        let file_open = s.files.as_ref().is_some_and(|f| f.ui.is_some());
        o.allowed = s
            .title
            .as_ref()
            .is_some_and(|t| t.state == State::Menu && t.cursor_layout.is_some() && !t.leaving)
            && !file_open
            && s.dialog.is_none()
            && s.handoff.is_none()
            && !mods.as_ref().is_some_and(|m| m.up || m.request)
            && !cutscenes.as_ref().is_some_and(|c| c.up || c.request);
    }
}

/// Touch on the title (T724, `crate::touch_controls`): while its rows take
/// input, only the menu buttons are shown and a swipe moves the cursor; a
/// tap on a row moves the cursor there, and on the cursor's row decides.
/// The rows are found from last frame's row labels (image
/// `continue_row::IMAGE`), grouped by height.
fn touch(
    touch: Option<ResMut<crate::touch_controls::TouchControls>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut session: ResMut<Session>,
    mods: Option<Res<crate::mods::screen::ModsMenu>>,
    cutscenes: Option<Res<crate::cutscene_menu::CutscenesMenu>>,
) {
    let (Some(mut touch), Ok(window)) = (touch, windows.single()) else {
        return;
    };
    let s = &mut *session;
    if !touch.shown || s.autoplay.is_some() {
        return;
    }
    let files_open = s.files.as_ref().is_some_and(|f| f.ui.is_some());
    let Some(t) = s.title.as_mut() else { return };
    let rows_up = t.state == State::Menu && t.cursor_layout.is_some() && !t.leaving;
    if !(rows_up || files_open || s.dialog.is_some()) {
        return;
    }
    touch.hold_menu();
    // A tap on the Load list's "Import save" presses Square, its button.
    if files_open
        && let Some([x0, y0, x1, y1]) = s.import_prompt
        && let Some(r) = crate::touch_controls::from_layout(window, Rect::new(x0, y0, x1, y1))
    {
        touch.zone(r);
        if touch.take_tap(r).is_some() {
            touch.press(GamepadButton::West);
        }
    }
    // The Mods screen over the rows takes the menu buttons, not row taps.
    let mods_up =
        mods.is_some_and(|m| m.up || m.request) || cutscenes.is_some_and(|c| c.up || c.request);
    if !rows_up || files_open || s.dialog.is_some() || mods_up {
        return;
    }
    let Some(tap) = touch.take_any_tap() else {
        return;
    };
    let Some(p) = crate::touch_controls::to_layout(window, tap) else {
        return;
    };
    let label = s
        .image_sheets
        .get(visual::title::continue_row::IMAGE)
        .copied();
    // Each label quad's box, then boxes grouped into rows top to bottom.
    let mut boxes: Vec<Rect> = s
        .snapshot
        .iter()
        .filter(|(sheet, _)| Some(*sheet) == label)
        .flat_map(|(_, quads)| quads.iter())
        .map(|q| {
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for c in q.corners {
                lo = lo.min(Vec2::from(c));
                hi = hi.max(Vec2::from(c));
            }
            Rect::from_corners(lo, hi)
        })
        .collect();
    boxes.sort_by(|a, b| a.center().y.total_cmp(&b.center().y));
    let mut rows: Vec<Rect> = Vec::new();
    for b in boxes {
        match rows.last_mut() {
            Some(r) if b.center().y - r.center().y < 10. => *r = r.union(b),
            _ => rows.push(b),
        }
    }
    let Some(i) = rows.iter().position(|r| r.inflate(6.).contains(p)) else {
        return;
    };
    // Rows that cannot be matched to the cursor's are left to the swipe
    // and OK.
    if rows.len() != t.count() {
        return;
    }
    if i != t.cursor {
        t.cursor = i;
    } else {
        touch.press(GamepadButton::South);
    }
}

/// This frame's layouts and dialog, then the fade on top.
fn draw(session: Res<Session>, mut frame: ResMut<Ui2dFrame>) {
    let rows = session.image_sheets.get(GLYPH_IMAGE);
    let panels = session.files.as_ref().and_then(|f| f.sheets.first());
    for (sheet, quads) in &session.snapshot {
        if Some(sheet) == rows {
            frame.push_fitted(*sheet, quads.clone());
        } else if Some(sheet) == panels {
            frame.push_menu(*sheet, quads.clone());
        } else {
            frame.draws.push((*sheet, quads.clone()));
        }
    }
    if session.fade_drawn {
        let ([r, g, b, a], additive) = session.fade.colour();
        let [x0, y0, x1, y1] = FADE_RECT;
        frame.draws.push((
            session.white,
            vec![Quad {
                corners: [[x0, y0], [x1, y0], [x0, y1], [x1, y1]],
                uv: [0, 0, 1, 1],
                colors: [[r, g, b, a]; 4],
                blend: additive as i32,
            }],
        ));
    }
}
#[allow(clippy::too_many_arguments)]
fn finish(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<Session>,
    mut time: ResMut<Time<Virtual>>,
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
    overlay: Option<ResMut<crate::game_settings::title_host::TitleHost>>,
    mods: Option<Res<crate::mods::screen::ModsMenu>>,
    cutscenes: Option<Res<crate::cutscene_menu::CutscenesMenu>>,
) {
    // The overlay's log lines go to the title's log.
    let mut overlay = overlay;
    let (esc_taken, quit) = match overlay.as_mut() {
        Some(o) => {
            for e in o.take_events() {
                session.event(e);
            }
            (o.esc_taken, o.quit)
        }
        None => (false, false),
    };
    // Esc on the Mods screen backs out of it; a restart it started leaves.
    let esc_taken = esc_taken
        || mods.as_ref().is_some_and(|m| m.esc_taken || m.up)
        || cutscenes.as_ref().is_some_and(|c| c.esc_taken || c.up)
        || crate::mods::code::title_held();
    let quit = quit || mods.as_ref().is_some_and(|m| m.quit);
    session.rendered_frames += 1;
    if session.autoplay.is_some()
        && time.is_paused()
        && !session.capture_pending
        && session.rendered_frames >= AUTOPLAY_WARMUP_FRAMES
    {
        time.unpause();
    }
    if let Some(dir) = session.autoplay.clone()
        && !session.capture_pending
        && let Some(&at) = session.captures().get(session.captures_taken)
        && session.tick >= at
    {
        session.capture_pending = true;
        time.pause();
        let index = session.captures_taken;
        let path = dir.join(format!("title-{index:02}.png"));
        let tick = session.tick;
        commands.spawn(Screenshot::primary_window()).observe(
            move |event: On<ScreenshotCaptured>,
                  mut session: ResMut<Session>,
                  mut time: ResMut<Time<Virtual>>| {
                let image = event
                    .image
                    .clone()
                    .try_into_dynamic()
                    .expect("title capture");
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .expect("new private capture");
                image
                    .write_to(&mut file, image::ImageFormat::Png)
                    .expect("capture encode");
                file.sync_all().expect("capture flush");
                session.capture_pending = false;
                session.captures_taken += 1;
                time.unpause();
                session.event(serde_json::json!({"event":"capture","index":index,"tick":tick}));
            },
        );
    }
    let autoplay_done = session.autoplay.is_some()
        && session.tick >= session.end()
        && session.captures_taken == session.captures().len();
    let window_closed = closed.read().count() > 0;
    let handed_off = session.handoff.is_some()
        && session.title.is_none()
        && (session.autoplay.is_none() || crate::save_files::chain_test());
    // Esc quits where it does not open the overlay; Quit Game quits.
    if (keys.just_pressed(KeyCode::Escape) && !esc_taken)
        || quit
        || window_closed
        || autoplay_done
        || handed_off
        || session.limit.is_some_and(|n| session.tick >= n)
    {
        let code = u8::from(session.autoplay.is_some() && !autoplay_done && !handed_off);
        if session.exit_code.is_none() {
            session.exit_code = Some(code);
            let tick = session.tick;
            session.event(serde_json::json!({"event":"exit","tick":tick,"code":code}));
            // For the launcher: New Game continues in the test room, Load in
            // the room with the slot's image.
            if handed_off && let Some(a) = session.handoff {
                if let Some(image) = &session.loaded_image
                    && let Err(e) = crate::save_files::write_handoff(image)
                {
                    eprintln!("Loaded file rejected: {e}");
                }
                // In the game the next part loads in this window; a title
                // the developer list started asks the launcher instead.
                let theater = a == Action::Theater
                    && session
                        .theater_request
                        .take()
                        .is_some_and(crate::save_files::start_part);
                // The idle demo (FUN_1402b4590 action 3): es01 program 56
                // plays event 994, the `lop` movie, then the title again.
                let demo = a == Action::Demo
                    && !crate::sandbox::on()
                    && crate::save_files::start_part(crate::host::Request::Event(
                        crate::cutscene::EventOptions {
                            event: Some(DEMO_EVENT.to_owned()),
                            demo: true,
                            then_title: Some(session.title_config.clone()),
                            ..crate::cutscene::EventOptions::new(
                                session.root_manifest.0.clone(),
                                session.root_manifest.1.clone(),
                            )
                        },
                    ));
                if !theater && !demo && !crate::host::handoff(&format!("{a:?}")) {
                    crate::load_timer::trace(&format!("handoff title {a:?}"));
                    println!("kh2fm-handoff {a:?}");
                }
            }
            exit.write(if code == 0 {
                AppExit::Success
            } else {
                AppExit::Error(std::num::NonZeroU8::new(code).unwrap())
            });
        }
    }
}

fn pause_for_autoplay(session: Res<Session>, mut time: ResMut<Time<Virtual>>) {
    if session.autoplay.is_some() {
        time.pause();
    }
}

fn launch_file_args() -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    #[derive(Deserialize)]
    struct Launch {
        steam_root: PathBuf,
        manifest: PathBuf,
        config: PathBuf,
        #[serde(default)]
        options: Vec<String>,
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        for up in exe.ancestors().skip(1).take(4) {
            candidates.push(up.join(".local/test-room/launch-title.json"));
        }
    }
    if let Some(local) = validation::host::local_data_root() {
        candidates.push(local.join("KH2FinalRewrite/test-room-launch-title.json"));
    }
    let path = candidates
        .iter()
        .find(|p| p.is_file())
        .ok_or("no arguments and no launch-title.json launch file")?;
    let launch: Launch = serde_json::from_slice(&read_limited(path)?)?;
    let mut args = vec![launch.steam_root, launch.manifest, launch.config];
    args.extend(launch.options.into_iter().map(PathBuf::from));
    Ok(args)
}

/// The unattended run a title plays (`--autoplay` and its kinds).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitlePlan {
    /// `--autoplay`: the rows as they come.
    #[default]
    Plain,
    /// `--autoplay-files`: the file menu.
    Files,
    /// `--autoplay-savepoint`: the file menu from a save point.
    SavePoint,
    /// `--autoplay-load`: the file menu, the last file loaded.
    Load,
    /// `--autoplay-settings`: the Game Settings overlay.
    Settings,
    /// `--autoplay-look`: the title's look.
    Look,
    /// `--autoplay-theater`: the Theater list.
    Theater,
    /// `--autoplay-theater-play`: the Theater list, a scene played.
    TheaterPlay,
}

/// What starts the title.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TitleOptions {
    /// Steam root, manifest and title config. None: the private launch file
    /// (`launch-title.json`), read as the title decodes.
    pub paths: Option<[PathBuf; 3]>,
    /// `--log <new.jsonl>`.
    pub log: Option<PathBuf>,
    /// `--frames <n>`: the run stops after that many.
    pub frames: Option<u64>,
    /// An unattended run and its new, empty capture folder.
    pub autoplay: Option<(TitlePlan, PathBuf)>,
    /// `--theater-resume`: back from a Theater scene, its list's cursors.
    pub theater_resume: Option<visual::theater::Cursors>,
    /// `--cutscenes-resume`: back from a movie the Cutscenes screen started,
    /// its row.
    pub cutscenes_resume: Option<usize>,
}

impl TitleOptions {
    /// The title of this source and title config.
    pub fn new(root: PathBuf, manifest: PathBuf, config: PathBuf) -> Self {
        Self {
            paths: Some([root, manifest, config]),
            ..Self::default()
        }
    }

    /// `title`'s command line: `<Steam-root> <manifest> <title-config>`
    /// and options, or nothing (the launch file).
    pub fn from_args(args: &[PathBuf]) -> Result<Self, String> {
        if args.is_empty() {
            return Ok(Self::default());
        }
        let [root, manifest, config, flags @ ..] = args else {
            return Err("usage: title <Steam-root> <manifest> <title-config> [--log new.jsonl] [--frames N] [--autoplay <new-capture-dir>]".into());
        };
        let mut o = Self::new(root.clone(), manifest.clone(), config.clone());
        o.add_flags(flags)?;
        Ok(o)
    }

    /// The options after the three paths; an unknown or repeated one is an
    /// error.
    pub fn add_flags(&mut self, flags: &[PathBuf]) -> Result<(), String> {
        let mut options = flags.iter();
        while let Some(option) = options.next() {
            let plan = match option.to_str() {
                Some("--autoplay") => Some(TitlePlan::Plain),
                Some("--autoplay-savepoint") => Some(TitlePlan::SavePoint),
                Some("--autoplay-settings") => Some(TitlePlan::Settings),
                Some("--autoplay-look") => Some(TitlePlan::Look),
                Some("--autoplay-theater-play") => Some(TitlePlan::TheaterPlay),
                Some("--autoplay-theater") => Some(TitlePlan::Theater),
                Some("--autoplay-files") => Some(TitlePlan::Files),
                Some("--autoplay-load") => Some(TitlePlan::Load),
                _ => None,
            };
            match option.to_str() {
                Some(_) if plan.is_some() && self.autoplay.is_none() => {
                    // (A plan with no folder after it is no plan, as before.)
                    self.autoplay = plan.zip(options.next().cloned());
                }
                Some("--log") if self.log.is_none() => self.log = options.next().cloned(),
                Some("--frames") if self.frames.is_none() => {
                    self.frames = Some(
                        options
                            .next()
                            .and_then(|v| v.to_str())
                            .ok_or("frame limit absent")?
                            .parse::<u64>()
                            .map_err(|e| e.to_string())?,
                    )
                }
                Some("--theater-resume") => {
                    self.theater_resume = options
                        .next()
                        .and_then(|v| v.to_str())
                        .and_then(crate::theater::parse_cursors);
                }
                // Back from a movie the Cutscenes screen started: its row.
                Some("--cutscenes-resume") => {
                    self.cutscenes_resume = options
                        .next()
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse::<usize>().ok());
                }
                _ => return Err("unknown/duplicate title option".into()),
            }
        }
        Ok(())
    }

    /// Unattended (captures): the window stays behind the owner's.
    pub fn unattended(&self) -> bool {
        self.autoplay.is_some()
    }

    /// With no paths, the launch file's (its options under any given here).
    fn or_launch_file(self) -> Result<Self, Box<dyn std::error::Error>> {
        if self.paths.is_some() {
            return Ok(self);
        }
        let file = Self::from_args(&launch_file_args()?)?;
        Ok(Self {
            paths: file.paths,
            log: self.log.or(file.log),
            frames: self.frames.or(file.frames),
            autoplay: self.autoplay.or(file.autoplay),
            theater_resume: self.theater_resume.or(file.theater_resume),
            cutscenes_resume: self.cutscenes_resume.or(file.cutscenes_resume),
        })
    }
}

/// Decodes the title for the host (`crate::host`), which shows the loading
/// screen meanwhile.
pub fn prepare(options: TitleOptions) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    // A New Game left the sandbox (`crate::sandbox::disable`); the title
    // the story returns to is the sandbox's again, and story mode waits
    // for the next New Game.
    crate::sandbox::restore();
    crate::story::disable();
    let TitleOptions {
        paths,
        log: log_path,
        frames: limit,
        autoplay,
        theater_resume,
        cutscenes_resume,
    } = options.or_launch_file()?;
    let Some(args) = paths else {
        return Err("the title's launch file names no paths".into());
    };
    let plan = autoplay.as_ref().map(|(plan, _)| *plan);
    let files_plan = matches!(plan, Some(TitlePlan::Files | TitlePlan::SavePoint));
    let savepoint_plan = plan == Some(TitlePlan::SavePoint);
    let load_plan = plan == Some(TitlePlan::Load);
    let theater_plan = matches!(plan, Some(TitlePlan::Theater | TitlePlan::TheaterPlay));
    let theater_play = plan == Some(TitlePlan::TheaterPlay);
    let look_plan = plan == Some(TitlePlan::Look);
    let settings_plan = plan == Some(TitlePlan::Settings);
    let autoplay = autoplay.map(|(_, dir)| dir);
    let source = std::sync::Arc::new(ProbeSource::bind_session(&args[0], &args[1])?);
    let log_path = match log_path {
        Some(path) => {
            let path = source.output_path(&path)?;
            if path.exists() {
                return Err("title log must be new".into());
            }
            Some(path)
        }
        None => None,
    };
    if let Some(dir) = &autoplay {
        source.output_path(&dir.join("title-00.png"))?;
        if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
            return Err("autoplay capture directory must exist and be empty".into());
        }
    }
    eprintln!("Validating the selected KH2FM source, then decoding the title...");
    let config: Config = serde_json::from_slice(&read_limited(&args[2])?)?;
    if config.schema_version != 1 || config.source_content_identity != source.content_identity() {
        return Err("title config does not match the selected source".into());
    }
    source.verify_session()?;
    let l = &config.title;
    let mut menu = menu_screen::load(&source, &l.index, l.ordinal, l.name_hash)?;
    // The owner's edits [rebuild addition]: a shorter copyright hold, the
    // "Final Re:WRITE" banner and the owner's Sora and Roxas art.
    let copyright_cut = title_banner::shorten_copyright(&mut menu.layout);
    let banner = match menu.replacements.get_mut(title_banner::LOGO_IMAGE) {
        Some(Some(t)) => title_banner::final_rewrite_banner(t)?,
        _ => false,
    };
    let art = match menu.replacements.get_mut(title_banner::ART_IMAGE) {
        Some(Some(t)) => title_banner::sunset_crab_art(t)?,
        _ => false,
    };
    if !copyright_cut || !banner || !art {
        eprintln!(
            "Title edits not applied: copyright cut {copyright_cut}, banner {banner}, art {art}."
        );
    }
    let mut banks = Banks::default();
    if let Some(l) = &config.system_sounds {
        banks.insert(sound::load_bank(
            &source,
            &l.index,
            l.ordinal,
            l.name_hash,
            None,
        )?)?;
    }
    let m = &config.messages;
    let texts = Texts::from_messages(hud::load_messages(
        &source,
        &m.index,
        m.ordinal,
        m.name_hash,
        &new_game::message_ids(),
    )?);
    let mut backend = if autoplay.is_some() {
        save_files::unattended_backend(Path::new(&args[0]))?
    } else {
        save_files::FileBackend::open(&crate::launcher::data_dir(), Path::new(&args[0]))?
    };
    // The Theater: its list, the saved files' flags and the title row.
    // In the sandbox it is the Cutscenes screen's in-engine list, with every
    // scene there [rewrite design].
    let theater = {
        let images: Vec<save::data::SaveData> = (0..save::menu::Backend::slots(&backend).len())
            .filter_map(|i| save::menu::Backend::load(&mut backend, i))
            .collect();
        match crate::theater::Screen::load(&source, &images, theater_resume, crate::sandbox::on()) {
            Ok(t) => Some(t),
            Err(e) => {
                eprintln!("Theater unavailable: {e}");
                None
            }
        }
    };
    let files = match save_files::Files::load(
        &source,
        (&m.index, m.ordinal, m.name_hash),
        backend,
        1, // Load and the unattended world-point plan both use the red layout.
    ) {
        Ok(f) => Some(f),
        Err(e) => {
            eprintln!("Load menu unavailable: {e}");
            None
        }
    };
    let (fi, fo) = (&config.font_image, &config.font_info);
    // Both planes from one read of the font archives.
    let mut fonts = hud::load_fonts(
        &source,
        (&fi.index, fi.ordinal, fi.name_hash),
        (&fo.index, fo.ordinal, fo.name_hash),
        &[b"sys\0", b"icon"],
    )
    .into_iter();
    let font = fonts.next().expect("two planes asked for")?;
    let icons = fonts.next().expect("two planes asked for")?;
    let music_rx = match &config.music {
        Some(l) => {
            let bytes = sound::load_bank(&source, &l.index, l.ordinal, l.name_hash, None)?;
            Some(sound::decode_music_in_background(bytes))
        }
        None => None,
    };
    let mut log = match log_path {
        Some(path) => Some(OpenOptions::new().write(true).create_new(true).open(path)?),
        None => None,
    };
    if let Some(log) = &mut log {
        let summary = serde_json::json!({"event":"loaded","props":menu.layout.props.len(),
            "scenes":menu.layout.scenes.len(),"sequences":menu.layout.sequences.len(),
            "images":menu.image_sizes,"replacements":menu.replacements.iter()
                .map(|r| r.as_ref().map(|t| t.size)).collect::<Vec<_>>(),
            "banks":banks.numbers(),"copyright_cut":copyright_cut,"banner":banner});
        serde_json::to_writer(&mut *log, &summary)?;
        writeln!(log)?;
    }
    let output = match audio::Output::open() {
        Ok(o) => Some(o),
        Err(e) => {
            eprintln!("Sound output unavailable: {e}");
            None
        }
    };
    // Unattended plans press at fixed ticks from the scene-17 start, so they
    // skip the boot splash.
    let first_boot = config.first_boot && autoplay.is_none();
    // The Game Settings overlay: the settings beside the configuration (as
    // the room keeps them); unattended runs keep the defaults unless
    // `KH2RW_SETTINGS_FILE` names a file.
    let settings_path = autoplay
        .is_none()
        .then(|| {
            args[2]
                .parent()
                .unwrap_or(Path::new("."))
                .join("kh2fm-settings.json")
        })
        .or_else(|| std::env::var_os("KH2RW_SETTINGS_FILE").map(PathBuf::from));
    let overlay = crate::game_settings::title_host::TitleOverlay::new(
        source.clone(),
        settings_path,
        args[0].clone(),
        autoplay.is_some(),
    )?;
    // The Mods screen, with the installed files' names so it can point out
    // a mod file that matches none.
    let mods_menu =
        crate::mods::screen::ModsMenu::new(autoplay.is_some(), crate::mods::known_files(&source));
    let cutscenes_menu =
        crate::cutscene_menu::CutscenesMenu::new(&source, autoplay.is_some(), cutscenes_resume);
    let session = Session {
        menu,
        first_boot,
        title: None,
        dialog: None,
        music_rx,
        music: None,
        bgm_wanted: false,
        bgm_started: false,
        texts,
        font,
        font_sheet: 0,
        icons,
        icon_sheet: 0,
        snapshot: Vec::new(),
        fade: Fade::default(),
        fade_drawn: false,
        pad: Pad::default(),
        wheel: 0.,
        keyboard_last: true,
        glyph: 0,
        image_sheets: Vec::new(),
        glyph_sheets: [None; 4],
        white: 0,
        banks,
        output,
        handoff: None,
        tick: 0,
        rendered_frames: 0,
        log,
        limit,
        autoplay,
        captures_taken: 0,
        capture_pending: false,
        exit_code: None,
        files,
        files_plan,
        savepoint_plan,
        load_plan,
        loaded_slot: None,
        loaded_image: None,
        theater,
        theater_request: None,
        theater_plan,
        theater_play,
        look_plan,
        settings_plan,
        root_manifest: (args[0].clone(), args[1].clone()),
        title_config: args[2].clone(),
        source: Some(source.clone()),
        gains: None,
        importing: None,
        import_prompt: None,
        import_click: false,
        mod_row: None,
        hold_presses: false,
    };
    eprintln!(
        "Title ready. Arrows/W/S or the D-pad move, Enter/left-click/A decides, Space/Backspace/B backs out, Enter/Space/A/Start (any confirm) skips the splash and intro to the rows, Esc quits."
    );
    Ok(crate::host::Part::new(
        "Kingdom Hearts II Re:Written (title; quarantined source)",
        move |app| {
            overlay.insert(app);
            app.insert_resource(mods_menu);
            app.insert_resource(cutscenes_menu);
            app.insert_resource(session)
                .insert_resource(Time::<Fixed>::from_hz(60.))
                .insert_resource(ClearColor(Color::BLACK))
                .insert_resource(visual::frame_limit::FrameLimit::new(
                    visual::frame_limit::ORIGINAL_FPS,
                ))
                .add_systems(Startup, (setup, pause_for_autoplay))
                .add_systems(PreUpdate, collect_wheel.after(bevy::input::InputSystems))
                .add_systems(FixedUpdate, tick)
                .add_systems(Update, touch.run_if(crate::touch_controls::available))
                .add_systems(
                    Update,
                    (
                        crate::game_settings::title_host::tick,
                        crate::mods::screen::tick,
                        crate::cutscene_menu::tick,
                        draw,
                        // Over the title and its fade.
                        crate::game_settings::draw,
                        crate::mods::screen::draw,
                        crate::cutscene_menu::draw,
                        // Code mods still starting, over everything.
                        crate::mods::preload_panel::title_draw,
                        finish,
                    )
                        .chain(),
                );
        },
    ))
}

/// Runs this program with its arguments; `interactive` = started from the
/// launcher menu (keep the console open on an error).
pub fn main(args: Vec<PathBuf>, _interactive: bool) -> std::process::ExitCode {
    crate::host::run_program("title", args)
}
