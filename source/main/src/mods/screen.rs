//! The Mods screen the title's MODS row opens: the mods folder's contents
//! (`.kh2mod` files, and mods kept as folders) as a list, each mod On or
//! Off, and beside it the chosen mod's logo, name, author, version,
//! description and anything wrong with it.
//! [rewrite design: the original has no such screen]
//!
//! Drawn in the Game Settings overlay's look (`crate::game_settings`): the
//! collection's own `setting_1525.l2d` background, list frame, rows, light
//! cursor, question window, menu font and sounds, with the title standing
//! still under it. The folder is read again each time the screen opens and
//! while it is up, so a mod dropped in shows without a restart of the game.
//!
//! Decide turns the chosen mod on or off (saved at once). The enabled mods
//! were applied as the game started, so leaving after a change asks to
//! restart; without one the change waits for the next start. Insert (the
//! pad's Start) on a mod kept as a folder packs it into a `.kh2mod` in the
//! mods folder's `exported` folder, on a thread, and shows it. A code mod
//! (docs/modding) also shows its license and source as written, the groups
//! it uses, its limits, whether it runs, and the files it needs; Right picks
//! the next of those files.
use super::{Entry, Mod, State};
use crate::game_settings::title_host::TitleHost;
use crate::game_settings::{self, GameSettings, Host, Press};
use crate::launcher::collection_menu::{self, Art, CollectionMenu, Cue, LOGICAL, Sheet};
use crate::launcher::paint::{self, Paint};
use crate::test_room::settings_room::SettingsRes;
use bevy::prelude::*;
use data::l2d_play::{self, Block, DrawText};
use data::mod_files::Source;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use visual::input::Controls;
use visual::overlay::Ui2dFrame;

/// Sequence keys of this screen (below `collection_menu::KEEP`, apart from
/// the overlay's own).
const KEY_FRAME: u32 = 6500;
const KEY_ROW: u32 = 6600;
const KEY_CURSOR: u32 = 6900;
/// Rows the list shows at once, and the first six rows' anchors (layout
/// 150); the rest follow at the same pitch [rewrite: the art has six].
const VISIBLE: usize = 10;
const ANCHORS: [u16; 2] = [161, 162];
/// The list's light beside a row (as the overlay's main list).
const LIGHT: [f32; 2] = [196., -10.];
/// A row's inner width for its words (measured from a capture of the
/// overlay's main list, in logical units).
const ROW_WIDTH: f32 = 176.;
/// The details beside the list: left edge, top, right edge, bottom.
const PANE: [f32; 4] = [-188., -158., 440., 96.];
/// The logo's box (logical units a side) and the picture kept for it.
const LOGO: f32 = 112.;
const LOGO_TEXELS: u32 = 256;
const LOGO_FILE_LIMIT: u64 = 8 << 20;
const LOGO_SIDE_LIMIT: u32 = 8192;
/// Frames between looks at the folder while the screen is up.
const WATCH: u32 = 45;

const WHITE: [f32; 4] = [1.; 4];
const GOLD: [f32; 4] = [0.86, 0.62, 0.12, 1.];
const DIM: [f32; 4] = [0.55, 0.55, 0.55, 1.];
const WARN: [f32; 4] = [1., 0.58, 0.36, 1.];
/// The title band's gold.
const BAND: [f32; 3] = [0.74, 0.53, 0.02];

const RESTART: &str = "Restart the game now to apply your changes?";

/// A mod's logo: its sheet and size, or why there is none to draw.
type Logo = Result<(usize, [u32; 2]), String>;

/// An export under way: the mod's name and where its thread leaves the
/// `.kh2mod`'s path, or why there is none.
struct Export {
    name: String,
    done: Arc<Mutex<Option<Result<PathBuf, String>>>>,
}

/// The screen's state.
#[derive(Resource)]
pub struct ModsMenu {
    /// The title's MODS row was decided: the screen opens.
    pub request: bool,
    /// The screen holds the title.
    pub up: bool,
    /// Esc went to the screen this frame (the title does not quit on it).
    pub esc_taken: bool,
    /// A restart was confirmed and the next copy is starting: the game
    /// leaves.
    pub quit: bool,
    unattended: bool,
    dir: PathBuf,
    data_dir: PathBuf,
    /// Every path digest of the installed packages (to point out files
    /// that match nothing).
    known: Option<Arc<HashSet<[u8; 16]>>>,
    entries: Vec<Entry>,
    state: State,
    /// Mods that lose files to one above them: its name and how many.
    lost: HashMap<String, (String, usize)>,
    /// The folder's names when it was last read.
    listing: Vec<String>,
    watch: u32,
    cursor: usize,
    scroll: usize,
    /// The restart question, and whether Yes is chosen.
    ask: Option<bool>,
    logos: HashMap<String, Logo>,
    /// Something to say in the help line's place, and whether it is a
    /// problem (the folder would not open, the choice would not save) or
    /// news (an export is running, or done).
    note: Option<(String, bool)>,
    export: Option<Export>,
    /// A code mod's need being chosen: the mod, the need and the picker.
    picking: Option<(String, String, crate::launcher::folder_dialog::Picker)>,
    /// A need was chosen this time the screen was up (applies at the next
    /// start).
    needs_changed: bool,
    script_next: usize,
    repeat: game_settings::Repeat,
}

impl ModsMenu {
    /// The screen over the mods folder; `known` from `known_files`.
    pub fn new(unattended: bool, known: Option<HashSet<[u8; 16]>>) -> Self {
        Self {
            request: false,
            up: false,
            esc_taken: false,
            quit: false,
            unattended,
            dir: super::mods_dir(),
            data_dir: super::state_dir(),
            known: known.map(Arc::new),
            entries: Vec::new(),
            state: State::default(),
            lost: HashMap::new(),
            listing: Vec::new(),
            watch: 0,
            cursor: 0,
            scroll: 0,
            ask: None,
            logos: HashMap::new(),
            note: None,
            export: None,
            picking: None,
            needs_changed: false,
            script_next: 0,
            repeat: Default::default(),
        }
    }

    /// Whether the folder can be shown in the system's file manager.
    fn can_open_folder() -> bool {
        !cfg!(target_os = "android")
    }

    /// The list's rows: the mods, then Open mods folder.
    fn rows(&self) -> usize {
        self.entries.len() + usize::from(Self::can_open_folder())
    }

    /// Reads the folder again, keeping the cursor on the same mod.
    fn read(&mut self) {
        let chosen = self.entries.get(self.cursor).map(|e| e.id().to_owned());
        let on_folder_row = self.cursor >= self.entries.len() && !self.entries.is_empty();
        // The folder is there for the player to find.
        let _ = std::fs::create_dir_all(&self.dir);
        self.listing = listing(&self.dir);
        self.entries = super::scan(&self.dir);
        if let Some(known) = &self.known {
            super::check_against(&mut self.entries, known);
        }
        self.state = super::load_state(&self.data_dir);
        self.lost = super::active_files(&self.entries, &self.state).1;
        self.cursor = match chosen.and_then(|id| self.entries.iter().position(|e| e.id() == id)) {
            Some(i) => i,
            None if on_folder_row => self.entries.len(),
            None => self.cursor.min(self.rows().saturating_sub(1)),
        };
        // A logo is read again when its mod is (a changed picture shows).
        self.logos.retain(|_, l| l.is_ok());
    }

    /// The enabled mods differ from the ones this run started with.
    fn changed(&self) -> bool {
        let mut now: Vec<&str> = self
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Mod(m) if self.state.on(m) => Some(m.id.as_str()),
                _ => None,
            })
            .collect();
        now.sort_unstable();
        let mut then: Vec<&str> = super::applied().iter().map(|(id, _)| id.as_str()).collect();
        then.sort_unstable();
        now != then || self.needs_changed
    }
}

/// The need Right picks next for a code mod: the first not chosen yet,
/// else the first.
fn next_need<'a>(m: &ModsMenu, e: &'a Mod) -> Option<&'a code_mods::Need> {
    let needs = &e.code.as_ref()?.spec.needs;
    let chosen = m.state.needs.get(&e.id);
    needs
        .iter()
        .find(|n| chosen.is_none_or(|c| !c.contains_key(&n.id)))
        .or(needs.first())
}

/// The names in the mods folder, sorted (a cheap look for changes).
fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// `KH2RW_MODS_SCREEN=<tick>:<press>,...` (presses `up`, `down`, `decide`,
/// `back`, `left`, `right`): an unattended run's presses on the title's
/// tick, as `KH2RW_GAME_SETTINGS` scripts the overlay.
fn scripted(tick: u64, next: &mut usize) -> Press {
    static SCRIPT: std::sync::OnceLock<Vec<(u64, String)>> = std::sync::OnceLock::new();
    let script = SCRIPT.get_or_init(|| {
        game_settings::parse_script(&std::env::var("KH2RW_MODS_SCREEN").unwrap_or_default())
    });
    let Some(what) = script.get(*next).filter(|(t, _)| *t <= tick) else {
        return Press::default();
    };
    *next += 1;
    game_settings::press_named(&what.1).unwrap_or_default()
}

/// Shows `dir` in the system's file manager.
fn open_folder(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(windows)]
    let child = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(target_os = "macos")]
    let child = std::process::Command::new("open").arg(dir).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let child = std::process::Command::new("xdg-open").arg(dir).spawn();
    child.map(|_| ())
}

/// Starts this program again with the same arguments (the copy running
/// leaves once it has).
fn start_again() -> std::io::Result<()> {
    let mut command = std::process::Command::new(std::env::current_exe()?);
    command.args(std::env::args_os().skip(1));
    crate::sandbox::mark(&mut command);
    command.spawn().map(|_| ())
}

/// One frame of the screen: opens when the title asked, then the list, a
/// toggle, the folder row, and the restart question on the way out.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut mods: ResMut<ModsMenu>,
    mut gs: ResMut<GameSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    controls: Res<Controls>,
    settings: Res<SettingsRes>,
    mut host: ResMut<TitleHost>,
) {
    let m = &mut *mods;
    m.esc_taken = false;
    let tick = host.tick();
    if m.request && !m.up {
        m.request = false;
        m.up = true;
        m.ask = None;
        m.note = None;
        m.watch = 0;
        m.read();
        m.cursor = m.cursor.min(m.rows().saturating_sub(1));
        let (menu, _) = gs.look(&settings, &*host);
        menu.new_screen();
        menu.play(Cue::Open);
        let (found, broken) = m.entries.iter().fold((0, 0), |(f, b), e| match e {
            Entry::Mod(_) => (f + 1, b),
            Entry::Broken { .. } => (f, b + 1),
        });
        host.event(serde_json::json!({"event":"mods_open","tick":tick,
            "mods":found,"left_out":broken}));
        return;
    }
    if !m.up {
        return;
    }
    let p = if m.unattended {
        scripted(tick, &mut m.script_next)
    } else {
        let pads: Vec<&Gamepad> = pads.iter().collect();
        game_settings::presses(&keys, &mouse, &pads, &controls, &mut m.repeat)
    };
    m.esc_taken = keys.just_pressed(KeyCode::Escape);
    let (menu, _) = gs.look(&settings, &*host);

    // The restart question takes the presses first.
    if let Some(yes) = m.ask {
        if p.left || p.right || p.up || p.down {
            m.ask = Some(!yes);
            menu.play(Cue::Cursor);
        } else if p.back {
            m.ask = None;
            menu.play(Cue::Back);
        } else if p.decide {
            m.ask = None;
            m.up = false;
            menu.play(Cue::Decide);
            let mut restarted = false;
            if yes && !m.unattended {
                match start_again() {
                    Ok(()) => {
                        restarted = true;
                        m.quit = true;
                    }
                    Err(e) => eprintln!("The game could not start itself again: {e}"),
                }
            }
            host.event(serde_json::json!({"event":"mods_close","tick":tick,
                "restart":yes,"restarted":restarted}));
        }
        return;
    }

    // A mod dropped in (or taken out) while the screen is up.
    m.watch += 1;
    if m.watch >= WATCH {
        m.watch = 0;
        if listing(&m.dir) != m.listing {
            m.read();
        }
    }

    // An export that has finished: say where it is, and show it.
    if let Some(export) = &m.export
        && let Some(result) = export.done.lock().ok().and_then(|mut d| d.take())
    {
        let name = export.name.clone();
        m.export = None;
        match result {
            Ok(file) => {
                host.event(serde_json::json!({"event":"mod_exported","tick":tick,
                    "name":name,"file":file.file_name().map(|n| n.to_string_lossy())}));
                if !m.unattended
                    && let Some(folder) = file.parent()
                {
                    let _ = open_folder(folder);
                }
                let name = file
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                m.note = Some((
                    format!(
                        "Exported {name} to the mods folder's \"{}\" folder.",
                        super::EXPORTED
                    ),
                    false,
                ));
            }
            Err(e) => {
                host.event(serde_json::json!({"event":"mod_export_failed","tick":tick,
                    "name":name,"error":e}));
                m.note = Some((format!("{name} could not be exported: {e}."), true));
            }
        }
    }

    // A need's file chosen (or the picker closed).
    if let Some((id, need, picker)) = &m.picking
        && let Some(answer) = picker.take()
    {
        let (id, need) = (id.clone(), need.clone());
        m.picking = None;
        if let Some(path) = answer {
            m.state
                .needs
                .entry(id.clone())
                .or_default()
                .insert(need.clone(), path.clone());
            m.needs_changed = true;
            m.note = Some(match super::save_state(&m.data_dir, &m.state) {
                Ok(()) => (
                    format!(
                        "Chosen: {}. The mod reads it from the next start.",
                        path.file_name()
                            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                    ),
                    false,
                ),
                Err(e) => (format!("Your choice could not be saved: {e}."), true),
            });
            host.event(serde_json::json!({"event":"mod_need_chosen","tick":tick,
                "mod":id,"need":need}));
        }
    }

    let rows = m.rows();
    if p.right
        && m.picking.is_none()
        && let Some(Entry::Mod(chosen)) = m.entries.get(m.cursor)
        && let Some(need) = next_need(m, chosen)
    {
        use crate::launcher::folder_dialog;
        if folder_dialog::AVAILABLE && !m.unattended {
            let title = format!("{}: {}", chosen.name, need.title);
            let picker = if need.folder {
                folder_dialog::open(&title, None)
            } else {
                folder_dialog::open_file_named(&title, None, "All files", &["*"])
            };
            m.picking = Some((chosen.id.clone(), need.id.clone(), picker));
            menu.play(Cue::Decide);
        } else {
            m.note = Some((
                format!(
                    "Write the path of \"{}\" into mods.json (docs/modding/tutorial.md says how).",
                    need.title
                ),
                true,
            ));
            menu.play(Cue::Refused);
        }
    } else if (p.up || p.down) && rows > 1 {
        m.cursor = if p.down {
            (m.cursor + 1) % rows
        } else {
            (m.cursor + rows - 1) % rows
        };
        if m.export.is_none() {
            m.note = None;
        }
        menu.play(Cue::Cursor);
    } else if p.insert {
        // A folder mod packed into the `.kh2mod` players are given.
        match m.entries.get(m.cursor) {
            Some(Entry::Mod(chosen)) if !chosen.packed && m.export.is_none() => {
                let done = Arc::new(Mutex::new(None));
                let (place, id, out) = (
                    chosen.place.clone(),
                    chosen.id.clone(),
                    m.dir.join(super::EXPORTED),
                );
                let slot = done.clone();
                std::thread::spawn(move || {
                    let result = super::export(&place, &id, &out);
                    if let Ok(mut d) = slot.lock() {
                        *d = Some(result);
                    }
                });
                m.note = Some((format!("Exporting {}...", chosen.name), false));
                m.export = Some(Export {
                    name: chosen.name.clone(),
                    done,
                });
                menu.play(Cue::Decide);
            }
            _ => menu.play(Cue::Refused),
        }
    } else if p.decide {
        match m.entries.get(m.cursor) {
            Some(Entry::Mod(chosen)) => {
                let on = !m.state.on(chosen);
                let (id, name) = (chosen.id.clone(), chosen.name.clone());
                m.state.enabled.insert(id.clone(), on);
                m.note = super::save_state(&m.data_dir, &m.state)
                    .err()
                    .map(|e| (format!("Your choice could not be saved: {e}."), true));
                m.lost = super::active_files(&m.entries, &m.state).1;
                menu.play(Cue::Decide);
                host.event(serde_json::json!({"event":"mod_set","tick":tick,
                    "mod":id,"name":name,"on":on,"saved":m.note.is_none()}));
            }
            Some(Entry::Broken { .. }) => menu.play(Cue::Refused),
            None if rows > 0 => {
                // Open mods folder.
                menu.play(Cue::Decide);
                m.note = if m.unattended {
                    None
                } else {
                    open_folder(&m.dir)
                        .err()
                        .map(|e| (format!("The folder could not be opened: {e}."), true))
                };
            }
            None => {}
        }
    } else if p.back {
        // Android cannot start itself again; the change waits for the
        // next start there.
        if m.changed() && !cfg!(target_os = "android") {
            m.ask = Some(true);
            menu.play(Cue::Decide);
        } else {
            m.up = false;
            menu.play(Cue::Back);
            host.event(serde_json::json!({"event":"mods_close","tick":tick,"restart":false}));
        }
    }
    // The list follows the cursor.
    if m.cursor < m.scroll {
        m.scroll = m.cursor;
    } else if m.cursor >= m.scroll + VISIBLE {
        m.scroll = m.cursor + 1 - VISIBLE;
    }
    m.scroll = m.scroll.min(rows.saturating_sub(VISIBLE));
}

/// A mod's logo as a sheet: the PNG read within limits and scaled down to
/// `LOGO_TEXELS` a side.
fn load_logo(logo: &Source, images: &mut Assets<Image>, f: &mut Ui2dFrame) -> Logo {
    let bytes = logo.read(LOGO_FILE_LIMIT).map_err(|e| e.to_string())?;
    let reader =
        || image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Png);
    let (w, h) = reader()
        .into_dimensions()
        .map_err(|_| "it is not a PNG picture".to_owned())?;
    if w == 0 || h == 0 || w > LOGO_SIDE_LIMIT || h > LOGO_SIDE_LIMIT {
        return Err(format!(
            "it is {w} x {h} (the limit is {LOGO_SIDE_LIMIT} a side)"
        ));
    }
    let mut picture = reader()
        .decode()
        .map_err(|e| format!("it could not be read as a PNG ({e})"))?
        .into_rgba8();
    if w > LOGO_TEXELS || h > LOGO_TEXELS {
        let scale = LOGO_TEXELS as f32 / w.max(h) as f32;
        let (nw, nh) = (
            ((w as f32 * scale).round() as u32).max(1),
            ((h as f32 * scale).round() as u32).max(1),
        );
        picture = image::imageops::resize(&picture, nw, nh, image::imageops::FilterType::Triangle);
    }
    let size = [picture.width(), picture.height()];
    Ok((f.add_sheet(images, picture.into_raw(), size, 1.), size))
}

/// A quad over the logical rectangle `[x, y, w, h]`.
fn logical_quad(
    [x, y, w, h]: [f32; 4],
    uv: [i32; 4],
    color: [f32; 4],
) -> data::sprite_sequence::Quad {
    let [dx, dy] = collection_menu::to_design([x, y]);
    let s = paint::W / LOGICAL[0];
    paint::quad([dx, dy, w * s, h * s], uv, [color; 4], 0)
}

/// A text slot's text in its own style, in `color`.
fn slot_text(art: &Art, f: &mut Ui2dFrame, t: &DrawText, text: &str, color: [f32; 4]) -> (f32, u8) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Settings).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((0, 0), |s| (s.align, s.edge));
    let tint = std::array::from_fn(|i| t.color[i] * color[i]);
    art.text(f, text, t.at, size, align, tint, edge);
    (size, align)
}

/// `text` cut with "..." to fit `width` in the menu font.
fn fit(art: &Art, text: &str, size: f32, width: f32) -> String {
    if art.measure(text, size) <= width {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.len() > 1 {
        chars.pop();
        let cut: String = chars.iter().collect::<String>().trim_end().to_owned() + "...";
        if art.measure(&cut, size) <= width {
            return cut;
        }
    }
    "...".into()
}

/// What the list's row `row` says: its words, their colour, and its state
/// word with its colour.
fn row_words(m: &ModsMenu, row: usize) -> (String, [f32; 4], &'static str, [f32; 4]) {
    match m.entries.get(row) {
        Some(Entry::Mod(e)) if m.state.on(e) => (e.name.clone(), WHITE, "On", GOLD),
        Some(Entry::Mod(e)) => (e.name.clone(), DIM, "Off", DIM),
        Some(Entry::Broken { id, .. }) => (id.clone(), WARN, "!", WARN),
        None => ("Open mods folder".into(), WHITE, "", WHITE),
    }
}

/// The help line for the cursor's row.
fn help(m: &ModsMenu) -> String {
    if let Some((note, _)) = &m.note {
        return note.clone();
    }
    let pending = if m.changed() {
        " Changes apply the next time the game starts."
    } else {
        ""
    };
    match m.entries.get(m.cursor) {
        Some(Entry::Mod(e)) if m.state.on(e) => format!("Turn this mod off.{pending}"),
        Some(Entry::Mod(_)) => format!("Turn this mod on.{pending}"),
        Some(Entry::Broken { .. }) => "This is not a mod the game can use.".into(),
        None => format!("Show the folder mods go in.{pending}"),
    }
}

/// Lines of `text` at `size` from `y` down inside the pane, stopping at its
/// bottom; the next line's top.
fn paragraph(
    art: &Art,
    f: &mut Ui2dFrame,
    text: &str,
    size: f32,
    color: [f32; 4],
    x: f32,
    mut y: f32,
) -> f32 {
    let step = art.line_height(size) + 4.;
    for line in art.wrap(text, size, PANE[2] - x) {
        if y + step > PANE[3] {
            break;
        }
        art.text(f, &line, [x, y], size, 0, color, 1);
        y += step;
    }
    y
}

/// The chosen mod beside the list.
fn details(
    m: &ModsMenu,
    e: &Mod,
    logo: Option<&Logo>,
    art: &Art,
    paint: &Paint,
    f: &mut Ui2dFrame,
) {
    let [left, top, right, _] = PANE;
    // The logo, in a dark box its own shape is centred in.
    art.rect(
        paint,
        f,
        [left - 1., top - 1., LOGO + 2., LOGO + 2.],
        [GOLD[0], GOLD[1], GOLD[2], 0.55],
    );
    art.rect(paint, f, [left, top, LOGO, LOGO], [0.03, 0.03, 0.03, 1.]);
    match logo {
        Some(Ok((sheet, [w, h]))) => {
            let scale = LOGO / (*w).max(*h) as f32;
            let (dw, dh) = (*w as f32 * scale, *h as f32 * scale);
            let rect = [left + (LOGO - dw) / 2., top + (LOGO - dh) / 2., dw, dh];
            f.draws.push((
                *sheet,
                vec![logical_quad(rect, [0, 0, *w as i32, *h as i32], WHITE)],
            ));
        }
        _ => art.text(
            f,
            "No logo",
            [left + LOGO / 2., top + LOGO / 2.],
            11.,
            4,
            DIM,
            0,
        ),
    }
    let x = left + LOGO + 16.;
    let on = m.state.on(e);
    art.text(
        f,
        &fit(art, &e.name, 22., right - x),
        [x, top],
        22.,
        0,
        WHITE,
        1,
    );
    let mut by = Vec::new();
    if !e.author.is_empty() {
        by.push(format!("By {}", e.author));
    }
    if !e.version.is_empty() {
        by.push(format!("Version {}", e.version));
    }
    if !by.is_empty() {
        art.text(
            f,
            &fit(art, &by.join("      "), 13., right - x),
            [x, top + 34.],
            13.,
            0,
            GOLD,
            1,
        );
    }
    let mut files = match e.files.len() + e.edits.len() {
        0 => "Changes no files".to_owned(),
        1 => "Changes 1 file".to_owned(),
        n => format!("Changes {n} files"),
    };
    if e.openkh {
        files.push_str("      OpenKH mod");
    }
    if e.code.is_some() {
        files.push_str("      Code mod");
    }
    if !e.packed {
        files.push_str("      Folder");
    }
    let (state, colour) = if on { ("On", GOLD) } else { ("Off", DIM) };
    art.text(f, state, [x, top + 58.], 15., 0, colour, 1);
    art.text(f, &files, [x + 44., top + 60.], 12., 0, DIM, 1);

    let mut y = top + LOGO + 16.;
    if !e.description.is_empty() {
        y = paragraph(art, f, &e.description, 14., WHITE, left, y) + 6.;
    }
    let mut warnings = e.warnings.clone();
    if let Some(code) = &e.code {
        y = code_details(m, e, code, art, f, left, y);
        warnings.extend(
            code.spec
                .problems
                .iter()
                .map(|p| format!("Its code is not run: {p}")),
        );
    }
    if let Some(Err(why)) = logo {
        warnings.push(format!("The logo could not be shown: {why}."));
    }
    if e.files.is_empty() && e.edits.is_empty() && e.code.is_none() {
        warnings.push(if e.openkh {
            "Nothing of it can be applied here, so it changes nothing.".to_owned()
        } else {
            format!(
                "There is nothing in its \"{}\" folder, so it changes nothing.",
                super::FILES
            )
        });
    }
    if let Some((winner, n)) = m.lost.get(&e.id).filter(|_| on) {
        warnings.push(format!(
            "{n} of its files {} also replaced by \"{winner}\", which is higher in the list and wins.",
            if *n == 1 { "is" } else { "are" }
        ));
    }
    for w in warnings {
        y = paragraph(art, f, &w, 12., WARN, left, y) + 2.;
    }
}

/// A code mod's lines: license and source as written, what it uses, its
/// limits, the files it needs and whether it runs. The next line's top.
fn code_details(
    m: &ModsMenu,
    e: &Mod,
    code: &super::code::CodeMod,
    art: &Art,
    f: &mut Ui2dFrame,
    left: f32,
    mut y: f32,
) -> f32 {
    let s = &code.spec;
    if !s.license.is_empty() {
        y = paragraph(
            art,
            f,
            &format!("License: {}", s.license),
            12.,
            DIM,
            left,
            y,
        ) + 2.;
    }
    if !s.source.is_empty() {
        y = paragraph(art, f, &format!("Source: {}", s.source), 12., DIM, left, y) + 2.;
    }
    let uses: Vec<&str> = s.groups().map(|g| g.meaning()).collect();
    if !uses.is_empty() {
        y = paragraph(
            art,
            f,
            &format!("It may {}.", uses.join(", ")),
            12.,
            WHITE,
            left,
            y,
        ) + 2.;
    }
    // [Rewrite] A mod that may change the game's progress (host API 1.3's
    // `save` group) is named as such, in the warning colour.
    if s.allows(code_mods::Group::Save) {
        y = paragraph(
            art,
            f,
            "Warning: it can change your munny, items, abilities, Drive gauge and story              progress. A save made while it runs keeps what it changed: keep a copy of your              saves.",
            12.,
            WARN,
            left,
            y,
        ) + 2.;
    }
    let l = s.limits;
    if l != code_mods::Limits::DEFAULT {
        let line = format!(
            "Limits: {} MB memory, {} ms a tick, {} MB cache.",
            l.memory_mb, l.tick_ms, l.cache_mb
        );
        y = paragraph(art, f, &line, 12., DIM, left, y) + 2.;
    }
    let chosen = m.state.needs.get(&e.id);
    for n in &s.needs {
        let line = match chosen.and_then(|c| c.get(&n.id)) {
            Some(p) => format!(
                "Needs {}: {}",
                n.title,
                p.file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            ),
            None => format!(
                "Needs {} (your own copy): press Right to choose it. {}",
                n.title, n.why
            ),
        };
        let colour = if chosen.is_some_and(|c| c.contains_key(&n.id)) {
            WHITE
        } else {
            WARN
        };
        y = paragraph(art, f, &line, 12., colour, left, y) + 2.;
    }
    let status = super::code::statuses()
        .into_iter()
        .find(|(id, _)| *id == e.id)
        .map(|(_, s)| s);
    let (line, colour) = match status {
        Some(code_mods::Status::Starting) => ("Starting...".to_owned(), DIM),
        Some(code_mods::Status::Running { mean_ms, worst_ms }) if worst_ms > 0. => {
            (format!("Running ({mean_ms:.1} ms a tick)."), GOLD)
        }
        Some(code_mods::Status::Running { .. }) => {
            ("Ready: it runs in the field.".to_owned(), GOLD)
        }
        Some(code_mods::Status::Off(why)) => (format!("Turned off: {why}"), WARN),
        None if m.state.on(e) && s.problems.is_empty() => {
            ("Runs from the next start.".to_owned(), DIM)
        }
        None => (String::new(), DIM),
    };
    if !line.is_empty() {
        y = paragraph(art, f, &line, 12., colour, left, y) + 2.;
    }
    y
}

/// The screen: the overlay's background and list frame, the mods as rows,
/// the chosen one's details, the help line and the key help.
pub fn draw(
    mut mods: ResMut<ModsMenu>,
    mut gs: ResMut<GameSettings>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
    settings: Res<SettingsRes>,
    host: Res<TitleHost>,
    time: Res<Time>,
) {
    let m = &mut *mods;
    if !m.up {
        return;
    }
    let f = &mut *frame;
    let (menu, paint) = gs.look(&settings, &*host);
    if paint.is_none() {
        match Paint::new(&mut images, f) {
            Ok(p) => *paint = Some(p),
            Err(e) => {
                eprintln!("The Mods screen cannot be drawn: {e}");
                m.up = false;
                return;
            }
        }
    }
    if !menu.ready(&mut images, f) {
        // No art (the read failed): nothing to draw the screen with.
        if !menu.waiting() {
            eprintln!("The Mods screen needs the collection's menu art, which could not be read.");
            m.up = false;
        }
        return;
    }
    menu.advance(time.delta_secs().min(0.1));
    // The logo of the mod under the cursor, read when first shown.
    if let Some(Entry::Mod(e)) = m.entries.get(m.cursor)
        && let Some(source) = &e.logo
        && !m.logos.contains_key(&e.id)
    {
        let logo = load_logo(source, &mut images, f);
        m.logos.insert(e.id.clone(), logo);
    }

    // The overlay's background, kept playing across screens. Its title
    // band (node 102) has GAME SETTINGS drawn into it, so this screen's
    // band and rules are plain shapes in the same places and colour
    // (measured from a capture of the overlay).
    let sheet = Sheet::Settings;
    menu.node(f, collection_menu::KEEP + 101, sheet, (100, 101), 1, None);
    if let Some(brush) = paint.as_ref() {
        let band = [BAND[0], BAND[1], BAND[2], 1.];
        let rule = [BAND[0], BAND[1], BAND[2], 0.9];
        brush.plate(f, [-40., 82., 555., 31.], 15.5, 0., [band; 4], false);
        brush.rect(f, [515., 96., 765., 1.5], [rule; 4], false);
        brush.rect(f, [0., 625.5, 1280., 1.5], [rule; 4], false);
    }
    let (_, list) = menu.node(f, KEY_FRAME + 151, sheet, (150, 151), 1, None);
    let (_, panel) = menu.node(f, KEY_FRAME + 152, sheet, (150, 152), 1, None);
    menu.node(f, KEY_FRAME + 181, sheet, (150, 181), 0, panel);
    let (description, _) = menu.node(f, KEY_FRAME + 182, sheet, (150, 182), 0, panel);

    // The rows: the art's first anchor, the rest at its pitch.
    let anchor = |menu: &mut CollectionMenu, f: &mut Ui2dFrame, k: usize| {
        menu.node(
            f,
            KEY_FRAME + u32::from(ANCHORS[k]),
            sheet,
            (150, ANCHORS[k]),
            1,
            list,
        )
        .1
    };
    let first = anchor(menu, f, 0);
    let second = anchor(menu, f, 1);
    let rows = m.rows();
    let mut light = None;
    let mut labels: Vec<(usize, Vec<DrawText>)> = Vec::new();
    // Where the rows' words start (the cursor's row is drawn shifted; its
    // state word stays in line with the others').
    let mut words_left = f32::MAX;
    if let (Some(first), Some(second)) = (first, second) {
        let pitch = [second.p[0] - first.p[0], second.p[1] - first.p[1]];
        for slot in 0..VISIBLE.min(rows.saturating_sub(m.scroll)) {
            let row = m.scroll + slot;
            let at = Block {
                p: [
                    first.p[0] + pitch[0] * slot as f32,
                    first.p[1] + pitch[1] * slot as f32,
                ],
                ..first
            };
            let on = row == m.cursor;
            let anim = if on { 4 } else { 0 };
            let key = KEY_ROW + slot as u32 * 2;
            let (texts, _) = menu.node(f, key, sheet, (700, 701), anim, Some(at));
            if let Some(t) = texts.first() {
                words_left = words_left.min(t.at[0]);
            }
            labels.push((row, texts));
            if on {
                light = Some([at.p[0] + LIGHT[0], at.p[1] + LIGHT[1]]);
            }
        }
    }

    let (Some(art), Some(brush)) = (&menu.art, paint.as_ref()) else {
        return;
    };
    for (row, texts) in &labels {
        let Some(t) = texts.first() else { continue };
        let (words, colour, state, state_colour) = row_words(m, *row);
        let slot = t.slot.and_then(|i| art.file(sheet).texts.get(i));
        let size = slot.map_or(15., |s| f32::from(s.size));
        let state_width = if state.is_empty() {
            0.
        } else {
            art.measure(state, size) + 10.
        };
        // The cursor's row is drawn shifted right: its words get that much
        // less room before the state word.
        let room = ROW_WIDTH - state_width - (t.at[0] - words_left).max(0.);
        let (_, align) = slot_text(art, f, t, &fit(art, &words, size, room), colour);
        if !state.is_empty() {
            // The state word at the row's right edge, on the label's line.
            let (_, v) = l2d_play::alignment(align);
            let tint = std::array::from_fn(|i| t.color[i] * state_colour[i]);
            art.text(
                f,
                state,
                [words_left + ROW_WIDTH, t.at[1]],
                size,
                6 + v,
                tint,
                0,
            );
        }
    }
    // More rows above or below the ones shown.
    if m.scroll > 0 {
        art.text(f, "...", [PANE[0] - 40., PANE[1] - 14.], 12., 6, GOLD, 0);
    }
    if m.scroll + VISIBLE < rows {
        art.text(f, "...", [PANE[0] - 40., PANE[3] + 78.], 12., 6, GOLD, 0);
    }

    art.text(f, "MODS", [-432., -197.], 24., 1, [0.05, 0.04, 0.02, 1.], 0);

    match m.entries.get(m.cursor) {
        Some(Entry::Mod(e)) => details(m, e, m.logos.get(&e.id), art, brush, f),
        Some(Entry::Broken { id, why }) => {
            let [left, top, right, _] = PANE;
            art.text(
                f,
                &fit(art, id, 22., right - left),
                [left, top],
                22.,
                0,
                WARN,
                1,
            );
            let y = paragraph(art, f, "This was left out.", 14., WHITE, left, top + 40.);
            paragraph(art, f, why, 14., WARN, left, y + 4.);
        }
        None => {
            let [left, top, ..] = PANE;
            let mut y = top;
            if m.entries.is_empty() {
                art.text(f, "No mods yet", [left, y], 22., 0, WHITE, 1);
                y += 40.;
            }
            y = paragraph(
                art,
                f,
                "To add a mod, put its .kh2mod file in:",
                14.,
                WHITE,
                left,
                y,
            );
            y = paragraph(
                art,
                f,
                &m.dir.display().to_string(),
                13.,
                GOLD,
                left,
                y + 2.,
            ) + 10.;
            paragraph(
                art,
                f,
                "It shows up in this list right away. There is nothing to unpack.",
                14.,
                WHITE,
                left,
                y,
            );
        }
    }
    if let Some(t) = description.first() {
        let colour = match &m.note {
            Some((_, true)) => WARN,
            Some((_, false)) => GOLD,
            None => WHITE,
        };
        slot_text(art, f, t, &help(m), colour);
    }
    let hints = match (m.ask.is_some(), m.entries.get(m.cursor)) {
        (true, _) => "Enter  Decide      Esc  Back",
        (_, Some(Entry::Mod(e)))
            if e.code.as_ref().is_some_and(|c| !c.spec.needs.is_empty()) && !e.packed =>
        {
            "Enter  On / Off      Right  Choose file      Insert  Export      Esc  Back"
        }
        (_, Some(Entry::Mod(e))) if e.code.as_ref().is_some_and(|c| !c.spec.needs.is_empty()) => {
            "Enter  On / Off      Right  Choose file      Esc  Back"
        }
        (_, Some(Entry::Mod(e))) if !e.packed => {
            "Enter  On / Off      Insert  Export .kh2mod      Esc  Back"
        }
        (_, Some(Entry::Mod(_))) => "Enter  On / Off      Esc  Back",
        (_, Some(Entry::Broken { .. })) => "Esc  Back",
        (_, None) => "Enter  Open      Esc  Back",
    };
    art.text(f, hints, [470., 208.], 12., 6, WHITE, 1);

    match m.ask {
        Some(yes) => game_settings::ask_window(menu, f, RESTART, yes),
        None => {
            if let Some(at) = light {
                menu.light_cursor(f, KEY_CURSOR, at);
            }
        }
    }
    if let Some(p) = paint.as_mut() {
        p.flush(&mut images, f);
    }
}
