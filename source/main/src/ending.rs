//! `kh2fm ending`: the screen after the staff roll (menu 0x0F, mode 10:
//! FUN_14031b960 / FUN_14031be80 / FUN_14031c410). The ending writes the
//! clear: progress flags 0x4848 and 0x4849, and the place "before the last
//! battle" (eh18, entrance 99) (FUN_14039ac40). `ending.2ld` plays the
//! "The End" picture the difficulty and Jiminy's Journal pick, with the
//! BATTLE REPORT over it and `vagstream/End_Piano.win32.scd` playing.
//! Decide asks to save, back to end the game without saving.
//!
//! Save plays the wipe (0x7554, `pause.2ld`) and opens the save menu
//! (FUN_14031ad20(4, 10): mode 4, the save menu FUN_1402eaea0, then mode
//! 10, this screen again; FUN_14031aac0 moves the queue). That menu starts
//! on the Save list. A finished save goes to the title (FUN_1402e8930 answer
//! 0x18, game request 3, the queue cleared). Back from the list comes back
//! to this screen as it was under the opening wipe, the picture and the
//! report held and End_Piano still playing (FUN_14031b960 "wiped": no
//! second clear, no second stream), input held until the wipe is gone.
//! End Game's Yes goes to the title (game request 3).
//!
//! The report's texts are `ending.2ld` sequence 1 SpriteMessages playing
//! their entry groups (FUN_14031c410); the Save (OK) and End Game (No /
//! Yes) questions are sequence 0's box, rows, glove and LightCur
//! (FUN_14031b020 / FUN_14031b220 / FUN_14031be80). Not ported: the
//! pause-menu-hosted variant.
use bevy::{app::AppExit, prelude::*};
use data::{
    path_lookup::Library,
    probe_source::ProbeSource,
    sprite_sequence::{Quad, Sequence},
};
use std::path::PathBuf;
use visual::{
    field_command_menu::Font,
    menu_screen::{self, Menu2ld},
    overlay::Ui2dFrame,
    sprite_player::{Id, LightCur, Sheet, Sprites, Text},
};

const MUSIC_KEY: u32 = 8_400_000;
const MENU_KEY: u32 = 8_400_001;
/// The ending's own progress flags (FUN_14039ac40).
pub const CLEAR_FLAGS: [u32; 2] = [0x4848, 0x4849];
/// Where a clear save starts: eh18 (0x12, 0x12), entrance 99.
pub const CLEAR_PLACE: (u8, u8, u8) = (0x12, 0x12, 99);
/// Save +0x2498: difficulty, 0 Beginner .. 3 Critical.
pub const DIFFICULTY: usize = 0x2498;

/// FUN_1403e6940 and the scene triples at 0x1405bbae0: (in, hold) of the
/// picture for difficulty `diff` and a complete Journal.
pub fn picture_scenes(diff: u8, journal_complete: bool) -> (usize, usize) {
    let picture = match diff {
        0 => 0,
        1 => 1,
        2 => 2 + usize::from(journal_complete),
        _ => 4 + usize::from(journal_complete),
    };
    (3 * picture, 3 * picture + 1)
}

/// FUN_14039ac40: the clear written into the live image. Its two flags are
/// set as every story flag is (FUN_14039afc0, `Progress::set`: the flag's
/// own script and tail run), then the place. The scripts are what a clear
/// save's story stands on: with the bits alone the last fights' flags
/// stayed set and the walk through them from the clear save's place found
/// nothing to fire.
pub fn write_clear(progress: &mut ::area::progress::Progress, image: &mut save::data::SaveData) {
    crate::test_room::game_save::apply_progress(progress, image);
    let before = progress.flag_words().to_vec();
    for f in CLEAR_FLAGS {
        progress.set(f);
    }
    let cleared: u32 = before
        .iter()
        .zip(progress.flag_words())
        .map(|(b, a)| (b & !a).count_ones())
        .sum();
    eprintln!(
        "Clear written: its flags' scripts cleared {cleared} story flags; the clear flags stand {:?}.",
        CLEAR_FLAGS.map(|f| progress.test(f))
    );
    *image = crate::test_room::game_save::story_image(progress, image);
    let (w, a, e) = CLEAR_PLACE;
    image.set_u8(save::slots::field::WORLD, w);
    image.set_u8(save::slots::field::AREA, a);
    image.set_u8(save::slots::field::ENTRANCE, e);
    image.seal();
}

/// The jump the last fight's entry makes: world 1 (es), program 51.
pub const CHAIN_START: (u8, i16) = (1, 51);

/// `progress_is_secret_movie` (trap 0:101, FUN_14041dbb0 →
/// FUN_1403e6b00): flags 0x1077, 0x2449 and 0x2c3d all set.
pub fn secret_movie(flags: &[u8]) -> bool {
    [0x1077, 0x2449, 0x2c3d]
        .into_iter()
        .all(|f| crate::theater::flag_in(flags, f))
}

/// `progress_is_fm_secret_movie` (trap 0:103, FUN_1403e6a60) by
/// difficulty: Beginner never; Standard a complete Journal and Gummi
/// table; Proud a complete Journal; Critical the three items 0x251..0x253
/// each held (FUN_1403c4380(id, 100) > 0). `stock` is the image's item
/// counts, `journal` the Journal completion (FUN_140348b30).
pub fn fm_secret_movie(
    image: &save::data::SaveData,
    stock: &std::collections::BTreeMap<u16, u8>,
    journal: i32,
) -> bool {
    match image.u8_at(DIFFICULTY) {
        1 => journal == 100 && gummi_percent(image) == 100,
        2 => journal == 100,
        3 => (0x251..=0x253).all(|id| stock.get(&id).is_some_and(|&n| n > 0)),
        _ => false,
    }
}

/// FUN_1402c7690: the Gummi routes' completion, the sum of the first 27
/// mission records' +0x20 per cent over 2700, truncated.
pub fn gummi_percent(image: &save::data::SaveData) -> i32 {
    let sum: f32 = (0..27)
        .map(|k| f32::from_bits(image.u32_at(gummi::record::RECORDS + 0x40 * k + 0x20)))
        .filter(|v| v.is_finite())
        .sum();
    (sum / 2700. * 100.) as i32
}

/// The events of es00 the chain plays (es programs 51, 58, 60, 61 and the
/// world scripts es_staffroll / es_ura_movie that pick signal 7 or 8): the
/// beach, the staff roll (`ena`), then `sec` and `sec2` when earned.
pub fn chain(
    image: &save::data::SaveData,
    stock: &std::collections::BTreeMap<u16, u8>,
    journal: i32,
) -> Vec<&'static str> {
    let flags = image.slice(save::state::FLAGS, save::state::FLAG_WORDS * 4);
    let mut out = vec!["es:0:995", "es:0:998"];
    if secret_movie(flags) {
        out.push("es:0:999");
        if fm_secret_movie(image, stock, journal) {
            out.push("es:0:993");
        }
    }
    out
}

/// The event part that starts the chain after `first` (eh_event_140).
pub fn chain_request(
    root: &std::path::Path,
    manifest: &std::path::Path,
    first: &str,
    image: &save::data::SaveData,
    stock: &std::collections::BTreeMap<u16, u8>,
    journal: i32,
) -> crate::host::Request {
    crate::host::Request::Event(crate::cutscene::EventOptions {
        event: Some(first.to_owned()),
        ending: true,
        ending_queue: chain(image, stock, journal)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        journal: Some(journal),
        ..crate::cutscene::EventOptions::new(root.to_path_buf(), manifest.to_path_buf())
    })
}

/// What starts the ending screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndingOptions {
    /// The selected source: Steam root and manifest.
    pub root: PathBuf,
    pub manifest: PathBuf,
    /// `--load-image <save>`: the game as it ended (a blank save without).
    pub load_image: Option<PathBuf>,
    /// `--journal <percent>`: Jiminy's Journal completion, worked out where
    /// the chain started (the room holds the Journal's tables).
    pub journal: i32,
    /// `--then-title <config>`: the title's config when no hand-over flow
    /// is set (a part started directly).
    pub then_title: Option<PathBuf>,
    /// `--autoplay <tick>`: scripted presses from that tick, of
    /// `--autoplay-keys` (pad bits; decide when none is named).
    pub autoplay: Option<u32>,
    pub autoplay_keys: Vec<u64>,
    /// `--capture <new png> [--at <tick>]`: pictures for unattended checks
    /// (tick 600 unless `--at` follows).
    pub captures: Vec<(u32, PathBuf)>,
    /// `--quit-at <tick>`: end the run there (unattended checks).
    pub quit_at: Option<u32>,
}

impl EndingOptions {
    /// The ending of this source with nothing else set.
    pub fn new(root: PathBuf, manifest: PathBuf) -> Self {
        Self {
            root,
            manifest,
            load_image: None,
            journal: 0,
            then_title: None,
            autoplay: None,
            autoplay_keys: Vec::new(),
            captures: Vec::new(),
            quit_at: None,
        }
    }

    /// `ending`'s command line: `<Steam-root> <manifest>` and options.
    pub fn from_args(args: &[PathBuf]) -> Result<Self, String> {
        let [root, manifest, flags @ ..] = args else {
            return Err("usage: kh2fm ending <Steam-root> <manifest> [--load-image <save>] [--autoplay <ticks>]".into());
        };
        let mut o = Self::new(root.clone(), manifest.clone());
        o.add_flags(flags)?;
        Ok(o)
    }

    /// The options after the two paths.
    pub fn add_flags(&mut self, flags: &[PathBuf]) -> Result<(), String> {
        let mut options = flags.iter();
        let number = |o: Option<&PathBuf>| -> Result<u32, String> {
            o.and_then(|v| v.to_str())
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| "an ending option needs a number".into())
        };
        while let Some(o) = options.next() {
            match o.to_str() {
                Some("--load-image") => self.load_image = options.next().cloned(),
                // The picture is taken at tick 600 unless `--at` follows.
                Some("--capture") => {
                    let path = options.next().cloned().ok_or("--capture needs a path")?;
                    self.captures.push((600, path));
                }
                Some("--at") => {
                    let at = number(options.next())?;
                    self.captures.last_mut().ok_or("--at follows --capture")?.0 = at;
                }
                Some("--quit-at") => self.quit_at = Some(number(options.next())?),
                Some("--journal") => self.journal = number(options.next())? as i32,
                Some("--then-title") => {
                    self.then_title = Some(
                        options
                            .next()
                            .filter(|v| v.to_str().is_some())
                            .cloned()
                            .ok_or("--then-title needs a title config")?,
                    )
                }
                Some("--autoplay") => self.autoplay = Some(number(options.next())?),
                Some("--autoplay-keys") => {
                    let list = options
                        .next()
                        .and_then(|v| v.to_str())
                        .ok_or("--autoplay-keys needs a list")?;
                    for k in list.split(',') {
                        self.autoplay_keys.push(match k {
                            "decide" => DECIDE,
                            "back" => CANCEL,
                            "left" => LEFT,
                            "right" => RIGHT,
                            "up" => UP,
                            "down" => DOWN,
                            "none" => 0,
                            _ => return Err("unknown autoplay key".into()),
                        });
                    }
                }
                _ => return Err("unknown ending option".into()),
            }
        }
        Ok(())
    }

    /// Unattended (scripted presses): the window stays behind the owner's.
    pub fn unattended(&self) -> bool {
        self.autoplay.is_some() || !self.autoplay_keys.is_empty()
    }
}

/// The report's sys.bar ids (| 0x8000 in the exe; FUN_1403ad9a0 masks it).
const TITLE: u32 = 0x4c24;
const HINT: u32 = 0x4ebf;
const LABELS: [u32; 8] = [
    0x4c18, 0x4c19, 0x4c1a, 0x4c1b, 0x4c1c, 0x4c1d, 0x4c1e, 0x4c1f,
];
const TIMES: u32 = 0x4c20;
/// FUN_14031b020's texts: "Save game data..." (0xceca) and "return to the
/// title screen without saving...?" (0xcecb); OK 0x9fcf, No 0x9fd1, Yes
/// 0x9fd0.
const QUESTION_SAVE: u32 = 0x4eca;
const QUESTION_END: u32 = 0x4ecb;
const ANSWER_OK: u32 = 0x1fcf;
const ANSWER_NO: u32 = 0x1fd1;
const ANSWER_YES: u32 = 0x1fd0;
const DIFFICULTY_NAMES: [u32; 4] = [0x4331, 0x4332, 0x4333, 0x4e33];
const FORM_NAMES: [u32; 6] = [0x01e5, 0x01e6, 0x4e7f, 0x01e7, 0x01e8, 0x01e9];
const SUMMON_NAMES: [u32; 4] = [0x4594, 0x4592, 0x4591, 0x4593];

/// The BATTLE REPORT values (FUN_14031c410).
fn report(
    image: &save::data::SaveData,
    journal: i32,
    text: &dyn Fn(u32) -> Vec<u8>,
) -> Vec<Vec<u8>> {
    let diff = image.u8_at(DIFFICULTY).min(3) as usize;
    let count = |n: u16| {
        let mut v = visual::pause_menu::encode_number(&n.to_string());
        v.extend(text(TIMES));
        v
    };

    let forms: Vec<i16> = (0..6)
        .map(|k| image.u16_at(0x3fd6 + 2 * k) as i16)
        .collect();
    let mut best = (0usize, -1i16);
    for (k, &n) in forms.iter().enumerate() {
        if n > best.1 {
            best = (k, n);
        }
    }
    let summons: Vec<u16> = (0..4).map(|k| image.u16_at(0x3fe2 + 2 * k)).collect();
    let mut summon = (0usize, 0u16);
    for (k, &n) in summons.iter().enumerate() {
        if n > summon.1 {
            summon = (k, n);
        }
    }
    let named = |name: Vec<u8>, n: u16| {
        let mut v = name;
        v.push(0x01);
        v.extend(count(n));
        v
    };
    vec![
        text(DIFFICULTY_NAMES[diff]),
        visual::pause_menu::encode_number(&format!("{journal}%")),
        visual::pause_menu::encode_number(&format!("{}%", gummi_percent(image))),
        count(image.u16_at(0x3fd0)),
        count(image.u16_at(0x3db2)),
        named(text(FORM_NAMES[best.0]), best.1.max(0) as u16),
        count(image.u16_at(0x3fe0)),
        named(text(SUMMON_NAMES[summon.0]), summon.1),
    ]
}

/// `ending.2ld`'s sequences: 1 holds the report texts (image 1), 0 the
/// questions, their items, the glove and the LightCur (image 0)
/// (FUN_140300620 / FUN_1402eb960 / FUN_1402f6610 / FUN_1402faf40 take
/// (sequence, image) as their third and fourth arguments).
const REPORT_SEQ: usize = 1;
const REPORT_IMAGE: usize = 1;
const DIALOG_SEQ: usize = 0;
const DIALOG_IMAGE: usize = 0;
/// FUN_14031c410: title 1 → 2, hint 7 → 8, labels 4 → 5, values 10.
const TITLE_GROUPS: [usize; 2] = [1, 2];
const HINT_GROUPS: [usize; 2] = [7, 8];
const LABEL_GROUPS: [usize; 2] = [4, 5];
const VALUE_GROUP: usize = 10;
const PRIO_REPORT: u32 = 0x753b;
const PRIO_VALUE: u32 = 0x753c;
/// FUN_14031b020: the question box opens on 4, holds on 5 and closes on 6
/// (FUN_14031b220).
const BOX_GROUPS: [usize; 3] = [4, 5, 6];
const PRIO_DIALOG: u32 = 0x753d;
/// 0x1405bbad0 through FUN_1402eb960: a row appears on 1, closes on 3 and
/// rests on 2, or on 0 under the cursor.
const ROW_APPEAR: usize = 1;
const ROW_CLOSE: usize = 3;
const ROW_IDLE: usize = 2;
const ROW_SELECTED: usize = 0;
/// FUN_1402f6610(0, 0, 0, layout, 8, 8, 0): the glove.
const HAND_GROUP: usize = 8;
/// 0x1405bbad8 through FUN_1402faf40: the LightCur opens on 10 and rests
/// on 11 (12, its close, is not played: FUN_1402fb040 removes it).
const LIGHT_GROUPS: [usize; 2] = [10, 11];
const PRIO_POINTER: u32 = 0x754a;

/// Logical pad bits (FUN_14039b780).
const DECIDE: u64 = 0x4;
const CANCEL: u64 = 0x8;
const LEFT: u64 = 0x40;
const RIGHT: u64 = 0x80;
const UP: u64 = 0x10;
const DOWN: u64 = 0x20;

/// se000 sounds (FUN_1402eb740 / FUN_1402f6270 with profile 1).
const SOUND_MOVE: u32 = 1;
const SOUND_DECIDE: u32 = 2;
const SOUND_CANCEL: u32 = 4;

#[derive(Resource)]
struct Ending {
    menu: Menu2ld,
    sheets: Vec<usize>,
    task: data::menu_layout::LayoutTask,
    font: visual::hud::SystemFont,
    icons: visual::hud::SystemFont,
    font_sheet: usize,
    icon_sheet: usize,
    image: save::data::SaveData,
    output: Option<audio::Output>,
    music: Option<visual::sound::MusicSlot>,
    banks: visual::sound::Banks,
    ticks: u32,
    /// The BATTLE REPORT's SpriteMessages (sequence 1).
    report: Sprites,
    hint: Id,
    /// The questions' sprites (sequence 0).
    dialog_sprites: Sprites,
    /// The open question (FUN_14031b020), if any.
    dialog: Option<Question>,
    /// sys.bar: the two questions, OK, No, Yes.
    questions: [Vec<u8>; 2],
    answers: [Vec<u8>; 3],
    left: Option<bool>,
    /// The save menu (`save.2ld`), open after Save; None when it is missing.
    files: Option<crate::save_files::Files>,
    /// Save's steps, the wipe, and whether the menu saved.
    flow: Flow,
    wipe: Option<Wipe>,
    saved: bool,
    /// The logical pad (FUN_14039b780): presses and the menu's repeat.
    pad: visual::controller::Pad,
    /// Steam root and manifest, for the title.
    source_args: [PathBuf; 2],
    /// `--then-title <config>`: the title's config when no hand-over flow
    /// is set (a part started directly).
    then_title: Option<PathBuf>,
    autoplay: Option<Autoplay>,
    /// `--capture <new png> [--at <tick>]`: pictures for unattended checks.
    captures: Vec<(u32, PathBuf)>,
    /// `--quit-at <tick>`: end the run there (unattended checks).
    quit_at: Option<u32>,
}

/// Scripted presses for unattended runs: from `start`, one key every 40
/// ticks (the last one repeats; decide when none is named).
struct Autoplay {
    start: u32,
    keys: Vec<u64>,
}

impl Autoplay {
    fn press(&self, tick: u32) -> u64 {
        if tick < self.start || !tick.is_multiple_of(40) {
            return 0;
        }
        let k = ((tick - self.start) / 40) as usize;
        self.keys
            .get(k)
            .or(self.keys.last())
            .copied()
            .unwrap_or(DECIDE)
    }
}

fn capture_due(mut commands: Commands, mut ending: ResMut<Ending>) {
    let tick = ending.ticks;
    let due: Vec<PathBuf> = ending
        .captures
        .extract_if(.., |(at, _)| *at <= tick)
        .map(|(_, p)| p)
        .collect();
    for path in due {
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(
                move |captured: On<bevy::render::view::screenshot::ScreenshotCaptured>| {
                    if let Ok(image) = captured.image.clone().try_into_dynamic()
                        && let Err(e) = image.save(&path)
                    {
                        eprintln!("Ending capture failed: {e}");
                    }
                },
            );
    }
}

fn setup(
    mut ending: ResMut<Ending>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let e = &mut *ending;
    for k in 0..e.menu.image_sizes.len() {
        if let Some(t) = e.menu.replacements[k].take() {
            e.sheets
                .push(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
        } else {
            e.sheets
                .push(frame.add_sheet(&mut images, vec![0; 4], [1, 1], 1.));
        }
    }
    e.font_sheet = frame.add_sheet(
        &mut images,
        std::mem::take(&mut e.font.rgba),
        e.font.size,
        e.font.texel_scale as f32,
    );
    e.icon_sheet = frame.add_sheet(
        &mut images,
        std::mem::take(&mut e.icons.rgba),
        e.icons.size,
        e.icons.texel_scale as f32,
    );
    if let Some(f) = e.files.as_mut() {
        for k in 0..f.menu.image_sizes.len() {
            if let Some(t) = f.menu.replacements[k].take() {
                f.sheets
                    .push(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
            }
        }
    }
    if let Some(w) = e.wipe.as_mut() {
        for k in 0..w.menu.image_sizes.len() {
            let sheet = match w.menu.replacements[k].take() {
                Some(t) => frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale),
                None => frame.add_sheet(&mut images, vec![0; 4], [1, 1], 1.),
            };
            w.sheets.push(sheet);
        }
    }
}

/// The title after this screen: the game's hand-over flow, else the title
/// config this part was given, else (under the developer list) a line
/// asking the launcher for it.
fn to_title(e: &Ending) {
    if crate::host::handoff("Title") {
        return;
    }
    if let Some(config) = &e.then_title {
        let [root, manifest] = &e.source_args;
        crate::save_files::start_part(crate::host::Request::Title(
            crate::title::TitleOptions::new(root.clone(), manifest.clone(), config.clone()),
        ));
        return;
    }
    crate::load_timer::trace("handoff ending Title");
    println!("kh2fm-handoff Title");
}

/// Where Save stands (FUN_14031b220 phase 1 → the wipe → mode 4 → mode 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    /// The report and its questions.
    Report,
    /// The wipe covers the screen (FUN_14031adc0: group 5, then 1).
    WipeIn,
    /// The save menu over the held wipe.
    Menu,
    /// Back from the menu: the wipe opens (FUN_14031a690: group 4) and
    /// input waits until it is gone (DAT_140bef414, LAB_14031c2f0).
    WipeOut,
}

/// `pause.2ld` sequence 0 (menu file slot 0, FUN_1402e3d80(0)): the wipe's
/// groups, priority 0x7554 (FUN_14031adc0 / FUN_14031a690 /
/// FUN_14031aec0).
const WIPE_IN: usize = 5;
const WIPE_HOLD: usize = 1;
const WIPE_OUT: usize = 4;
const PRIO_WIPE: u32 = 0x7554;

/// The wipe's art (`pause.2ld`) and sprite.
struct Wipe {
    menu: Menu2ld,
    sheets: Vec<usize>,
    sprites: Sprites,
    id: Option<Id>,
}

/// Save's steps after the OK: true while they hold the screen's input.
fn save_flow(e: &mut Ending, exit: &mut MessageWriter<AppExit>) -> bool {
    if let Some(w) = e.wipe.as_mut()
        && let Some(seq) = w.menu.layout.sequences.first()
    {
        w.sprites.update(seq);
    }
    match e.flow {
        Flow::Report => false,
        Flow::WipeIn => {
            let covered = e.wipe.as_ref().is_none_or(|w| {
                w.id.is_none_or(|id| w.sprites.get(id).player.group == WIPE_HOLD)
            });
            if covered {
                open_save_menu(e);
            }
            true
        }
        Flow::Menu => {
            menu_tick(e, exit);
            true
        }
        Flow::WipeOut => {
            let gone = e
                .wipe
                .as_ref()
                .is_none_or(|w| w.id.is_none_or(|id| w.sprites.done(id)));
            if gone {
                eprintln!("Ending: the wipe has opened at tick {}.", e.ticks);
                if let Some(w) = e.wipe.as_mut() {
                    w.id = None;
                }
                e.flow = Flow::Report;
                e.left = None;
            }
            true
        }
    }
}

/// Mode 4 (FUN_1402eaea0 → FUN_1402eb150 phase 1): the Save list at once.
fn open_save_menu(e: &mut Ending) {
    let Some(f) = e.files.as_mut() else {
        e.flow = Flow::Report;
        e.left = None;
        return;
    };
    f.backend.set_snapshot(e.image.clone());
    f.backend.refresh();
    let menu = save::menu::Menu::new(save::menu::Kind::Ending, &f.backend, f.last_slot);
    f.ui = Some(visual::file_menu::FileMenu::new(
        menu,
        f.texts.clone(),
        &f.menu.layout,
        e.font.widths.clone(),
    ));
    e.flow = Flow::Menu;
    eprintln!("Ending: the save menu opens at tick {}.", e.ticks);
}

/// The save menu while it is open. A finished save goes to the title
/// (FUN_1402e8930 answers 0x18: the screen fades, the stream fades over
/// 0x3c, game request 3); back leaves it for this screen again.
fn menu_tick(e: &mut Ending, exit: &mut MessageWriter<AppExit>) {
    let Some(f) = e.files.as_mut() else {
        return;
    };
    let Some(ui) = f.ui.as_mut() else {
        return;
    };
    let pressed = crate::save_files::inputs(e.pad.pressed, e.pad.repeat);
    let layout = &f.menu.layout;
    let mut sounds = Vec::new();
    for ev in ui.frame(layout, &mut f.backend, &pressed) {
        match ev {
            save::menu::Event::Sound(n) => sounds.push(n as u32),
            save::menu::Event::Saved { slot } => {
                f.last_slot = Some(slot);
                e.saved = true;
                eprintln!(
                    "Ending: the clear saved in slot {slot} at tick {}.",
                    e.ticks
                );
                ui.close(layout);
            }
            _ => ui.close(layout),
        }
    }
    let finished = ui.is_finished();
    if finished {
        f.ui = None;
    }
    for s in sounds {
        play(e, s);
    }
    if !finished {
        return;
    }
    if e.saved {
        eprintln!("Ending: saved, to the title at tick {}.", e.ticks);
        if let Some(out) = e.output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            mixer.fade(MUSIC_KEY, 0., 1., audio::FadeEnd::Stop);
        }
        to_title(e);
        exit.write(AppExit::Success);
        return;
    }
    // Mode 10 again, wiped: the screen as it was under the opening wipe.
    eprintln!("Ending: back from the save menu at tick {}.", e.ticks);
    if let Some(w) = e.wipe.as_mut()
        && let (Some(id), Some(seq)) = (w.id, w.menu.layout.sequences.first())
    {
        w.sprites.close(seq, id, WIPE_OUT);
    }
    e.flow = Flow::WipeOut;
}

fn play(e: &mut Ending, id: u32) {
    if let Ok(Some(request)) = e.banks.request(id)
        && let Some(out) = e.output.as_ref()
        && let Ok(mut mixer) = out.mixer.lock()
    {
        for clip in request.layers {
            mixer.play(clip, MENU_KEY, request.volume, 1.);
        }
    }
}

/// A SpriteMessage's text (FUN_14016aa50 with FUN_140166ba0: no group
/// position): the creation group's TextScale, else 15. `keep_rgb` is flag
/// 8, which the report's texts clear (FUN_1401672c0) to take the
/// animation's whole colour.
fn message(seq: &Sequence, group: usize, bytes: Vec<u8>, align: u8, keep_rgb: bool) -> Text {
    let scale = seq.groups.get(group).map_or(0, |g| g.text_scale);
    let mut t = Text::new(bytes, if scale > 0 { scale as f32 } else { 15. });
    t.group_position = false;
    t.align = align;
    t.keep_rgb = keep_rgb;
    t
}

/// FUN_14031c410's texts: title, hint, then per row its label (stepped
/// down by the label group's pitch) and its value (right-aligned, a child
/// of the label at the label group's (LightPositionX, TextPositionY)).
fn build_report(
    seq: &Sequence,
    title: Vec<u8>,
    hint: Vec<u8>,
    labels: Vec<Vec<u8>>,
    values: Vec<Vec<u8>>,
) -> (Sprites, Id) {
    let mut s = Sprites::default();
    let t = message(seq, TITLE_GROUPS[0], title, 2, false);
    s.create(
        seq,
        PRIO_REPORT,
        REPORT_IMAGE,
        TITLE_GROUPS[0],
        Some(TITLE_GROUPS[1]),
        Some(t),
    );
    let t = message(seq, HINT_GROUPS[0], hint, 2, false);
    let h = s.create(
        seq,
        PRIO_REPORT,
        REPORT_IMAGE,
        HINT_GROUPS[0],
        Some(HINT_GROUPS[1]),
        Some(t),
    );
    let g = &seq.groups[LABEL_GROUPS[0]];
    let (pitch, at) = (
        g.ui_padding as f32,
        [g.light_position_x as f32, g.text_position_y as f32],
    );
    for (k, (label, value)) in labels.into_iter().zip(values).enumerate() {
        let t = message(seq, LABEL_GROUPS[0], label, 0, false);
        let l = s.create(
            seq,
            PRIO_REPORT,
            REPORT_IMAGE,
            LABEL_GROUPS[0],
            Some(LABEL_GROUPS[1]),
            Some(t),
        );
        s.get_mut(l).offset = [0., pitch * k as f32];
        let t = message(seq, VALUE_GROUP, value, 1, false);
        let v = s.create(seq, PRIO_VALUE, REPORT_IMAGE, VALUE_GROUP, None, Some(t));
        s.attach(v, l);
        s.get_mut(v).offset = at;
    }
    (s, h)
}

/// An open question (FUN_14031b020): its box, its items (one OK, or No and
/// Yes with No first and under the cursor) and the list state of
/// FUN_14031b220.
struct Question {
    /// 1 Save (OK), 2 End Game (No / Yes).
    phase: u8,
    /// 0 opening, 1 the rows have settled, 2 closing.
    sub: u8,
    /// FUN_1402f6560: 3 accepted, 0 back to the prompt.
    result: u8,
    text: Id,
    rows: Vec<Id>,
    cursor: usize,
    /// List enable mask (+0x40): 0x10 decide, 0x20 cancel, 0x1 / 0x2 the
    /// steps (RIGHT back, LEFT on: FUN_1402f8eb0(list, 0x80, 0x40)).
    mask: u32,
    /// +0xe: the rows were sent to their close group.
    closed: bool,
    hand: Option<Id>,
    light: LightCur,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    None,
    Row(usize),
    Cancel,
}

impl Question {
    /// FUN_14031b020 for `kind` 0 (one item) or 1 (two).
    fn open(
        sprites: &mut Sprites,
        seq: &Sequence,
        kind: u8,
        question: Vec<u8>,
        items: Vec<Vec<u8>>,
    ) -> Self {
        let t = message(seq, BOX_GROUPS[0], question, 2, true);
        let text = sprites.create(
            seq,
            PRIO_DIALOG,
            DIALOG_IMAGE,
            BOX_GROUPS[0],
            Some(BOX_GROUPS[1]),
            Some(t),
        );
        let g = &seq.groups[BOX_GROUPS[0]];
        let at = [g.light_position_x as f32, g.text_position_y as f32];
        let r = &seq.groups[ROW_APPEAR];
        let (pitch, dx) = (r.ui_padding as f32, r.text_position_x as f32);
        let mut rows = Vec::new();
        for (i, label) in items.into_iter().enumerate() {
            // FUN_1402f8c90(list, 0, ..): row 0 is the cursor's.
            let rest = if i == 0 { ROW_SELECTED } else { ROW_IDLE };
            let mut t = message(seq, ROW_APPEAR, label, 2, true);
            t.offset = [dx, 0.];
            let row = sprites.create(
                seq,
                PRIO_DIALOG,
                DIALOG_IMAGE,
                ROW_APPEAR,
                Some(rest),
                Some(t),
            );
            sprites.attach(row, text);
            sprites.get_mut(row).die_with_parent = true;
            sprites.get_mut(row).offset = [pitch * i as f32 + at[0], at[1]];
            rows.push(row);
        }
        // FUN_1402eb960 clears 0x43 (one item) or 0x40, then
        // FUN_14031b020 clears 0x60 or 0x40: OK only decides, No / Yes
        // steps, decides and cancels.
        let mask = if kind == 0 { 0x10 } else { 0x33 };
        Self {
            phase: kind + 1,
            sub: 0,
            result: 0,
            text,
            rows,
            cursor: 0,
            mask,
            closed: false,
            hand: None,
            light: LightCur::default(),
        }
    }

    fn rest_group(&self, row: usize) -> usize {
        if row == self.cursor {
            ROW_SELECTED
        } else {
            ROW_IDLE
        }
    }

    /// FUN_1402f9440 for this list: RIGHT steps back, LEFT on, both
    /// wrapping on a fresh press.
    fn input(&mut self, trig: u64) -> (Pick, bool) {
        let n = self.rows.len();
        let before = self.cursor;
        if trig & RIGHT != 0 && self.mask & 0x1 != 0 {
            self.cursor = if self.cursor > 0 {
                self.cursor - 1
            } else {
                n - 1
            };
        } else if trig & LEFT != 0 && self.mask & 0x2 != 0 {
            self.cursor = if self.cursor + 1 < n {
                self.cursor + 1
            } else {
                0
            };
        }
        if self.cursor != before {
            return (Pick::None, true);
        }
        let pick = if trig & DECIDE != 0 && self.mask & 0x10 != 0 {
            Pick::Row(self.cursor)
        } else if trig & CANCEL != 0 && self.mask & 0x20 != 0 {
            Pick::Cancel
        } else {
            Pick::None
        };
        (pick, false)
    }

    /// FUN_1402f93a0(list, 0): row 0 rests in its own group.
    fn settled(&self, sprites: &Sprites) -> bool {
        self.rows
            .first()
            .is_some_and(|&r| sprites.get(r).player.group == self.rest_group(0))
    }

    fn rows_alive(&self, sprites: &Sprites) -> bool {
        self.rows.iter().any(|&r| sprites.alive(r))
    }

    /// FUN_14031b220 while the question is open; returns the sounds.
    fn answer(&mut self, sprites: &mut Sprites, seq: &Sequence, trig: u64) -> Vec<u32> {
        let mut sounds = Vec::new();
        let (pick, moved) = self.input(trig);
        if (pick != Pick::None || moved) && !self.settled(sprites) {
            // A press skips the opening (FUN_14016b270(text, 5),
            // FUN_1402f81a0).
            let s = sprites.get_mut(self.text);
            s.player = data::sprite_sequence::Player::new(seq, BOX_GROUPS[1]);
            for i in 0..self.rows.len() {
                let g = self.rest_group(i);
                sprites.set(seq, self.rows[i], g, None);
            }
        }
        // FUN_1402f6270.
        match pick {
            _ if moved => sounds.push(SOUND_MOVE),
            Pick::Row(_) => sounds.push(SOUND_DECIDE),
            Pick::Cancel => sounds.push(SOUND_CANCEL),
            Pick::None => {}
        }
        if self.settled(sprites) && self.sub != 1 {
            self.sub = 1;
        }
        // Row 0 or cancel is 0, row 1 is 1.
        let mapped = match pick {
            Pick::Row(0) | Pick::Cancel => Some(0),
            Pick::Row(_) => Some(1),
            Pick::None => None,
        };
        if let Some(m) = mapped {
            self.result = if m == 1 || self.phase == 1 { 3 } else { 0 };
            sprites.close(seq, self.text, BOX_GROUPS[2]);
            if self.rows_alive(sprites) && !self.closed {
                // FUN_1402f7db0.
                for &r in &self.rows {
                    if sprites.alive(r) && sprites.get(r).player.group != ROW_CLOSE {
                        sprites.close(seq, r, ROW_CLOSE);
                    }
                }
                self.closed = true;
            }
            self.sub = 2;
        }
        sounds
    }

    /// FUN_14031be80's dialog part: once the rows settle the glove and the
    /// LightCur come to the cursor row and follow it; on close they go.
    fn pointers(&mut self, sprites: &mut Sprites, seq: &Sequence, moved: bool) {
        match self.sub {
            1 => {
                let row = self.rows[self.cursor];
                if self.hand.is_none() {
                    let h = sprites.create(seq, PRIO_POINTER, DIALOG_IMAGE, HAND_GROUP, None, None);
                    sprites.get_mut(h).parent = Some(row);
                    self.hand = Some(h);
                    if self.light.id.is_none() {
                        let l = sprites.create(
                            seq,
                            PRIO_POINTER,
                            DIALOG_IMAGE,
                            LIGHT_GROUPS[0],
                            Some(LIGHT_GROUPS[1]),
                            None,
                        );
                        self.light = LightCur::new(l);
                    }
                }
                if moved {
                    // FUN_1402f8bd0 / FUN_1402f90b0.
                    for i in 0..self.rows.len() {
                        let g = self.rest_group(i);
                        sprites.set(seq, self.rows[i], g, None);
                    }
                    if let Some(h) = self.hand {
                        sprites.get_mut(h).parent = Some(row);
                    }
                    self.light.retarget();
                }
            }
            2 => {
                // FUN_1402f6780 / FUN_1402fb040.
                if let Some(h) = self.hand.take() {
                    sprites.kill(h);
                }
                self.light.kill(sprites);
            }
            _ => {}
        }
    }

    /// The LightCur's glide toward the cursor row's light point.
    fn place_light(&mut self, sprites: &mut Sprites, seq: &Sequence) {
        if self.light.id.is_none() {
            return;
        }
        let row = self.rows[self.cursor];
        let c = sprites.context(row);
        let g = &seq.groups[sprites.get(row).player.group];
        let target = [
            c[0] + g.light_position_x as f32,
            c[1] + g.text_position_y as f32,
        ];
        self.light.place(sprites, target);
    }
}

/// [Test aid] How long the report stays up in a story chain test before
/// `chain_reload`.
const CHAIN_RELOAD_TICK: u32 = 300;

/// [Test aid] A story chain test with a title to go on to
/// (`save_files::chain_title`) saves the clear as a person does: Decide on
/// the hint, OK on the question, then in the save menu the slot under the
/// cursor, and Yes when it asks to overwrite. One press every 40 ticks from
/// `CHAIN_RELOAD_TICK`; the saved game goes to the title (`to_title`).
fn chain_press(e: &Ending) -> u64 {
    if e.autoplay.is_some()
        || e.ticks < CHAIN_RELOAD_TICK
        || !e.ticks.is_multiple_of(40)
        || crate::save_files::chain_title().is_none()
    {
        return 0;
    }
    let asking =
        e.files
            .as_ref()
            .and_then(|f| f.ui.as_ref())
            .and_then(|ui| match ui.menu.view().dialog {
                Some(save::menu::Dialog::Ask { cursor, .. }) => Some(cursor),
                _ => None,
            });
    // The question opens on No (row 0); Yes is to its left.
    if asking == Some(0) { LEFT } else { DECIDE }
}

/// [Test aid] A story chain test (`KH2RW_CHAIN` with `KH2RW_STORY_DRIVE`,
/// no autoplay) with no title to go on to does what Save and then the
/// title's Continue would: the clear is kept and the field starts on it at
/// its place, eh18 entrance 99, with the last room's config for its
/// sources. True when that started. (`chain_press` is the real way.)
fn chain_reload(e: &mut Ending) -> bool {
    if e.autoplay.is_some()
        || crate::save_files::chain_title().is_some()
        || e.left.is_some()
        || !crate::save_files::chain_test()
        || !visual::env::is_set("KH2RW_STORY_DRIVE")
    {
        return false;
    }
    let (world, area, entrance) = CLEAR_PLACE;
    let config = crate::save_files::chain_room()
        .zip(::area::progress::world_code(world))
        .and_then(|(arena, code)| {
            crate::launcher::landing_room_config(&arena, code, area, entrance, None, &[])
                .map_err(|err| eprintln!("The cleared game could not start: {err}"))
                .ok()
        });
    let Some(config) = config else {
        return false;
    };
    if let Err(err) = crate::save_files::write_handoff(&e.image) {
        eprintln!("Clear data could not be kept: {err}");
        return false;
    }
    let [root, manifest] = e.source_args.clone();
    let started = crate::save_files::start_part(crate::host::Request::Room(
        crate::host::RoomKind::Room,
        crate::test_room::RoomOptions::on_save(
            [root, manifest, config],
            crate::save_files::handoff_path(),
        ),
    ));
    if started {
        e.left = Some(true);
        eprintln!(
            "Ending: the clear is loaded again at tick {} (chain test).",
            e.ticks
        );
    }
    started
}

fn tick(
    mut ending: ResMut<Ending>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&bevy::input::gamepad::Gamepad>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::input::gamepad::GamepadButton;
    let e = &mut *ending;
    e.ticks += 1;
    if e.quit_at.is_some_and(|t| e.ticks >= t) {
        exit.write(AppExit::Success);
        return;
    }
    if e.ticks == CHAIN_RELOAD_TICK && chain_reload(e) {
        exit.write(AppExit::Success);
        return;
    }
    // The stream starts once (FUN_140537420(.., 0x3fff, ..)).
    if let Some(slot) = &e.music
        && let Some(Ok(m)) = slot.lock().ok().and_then(|mut r| r.take())
    {
        e.music = None;
        if let Some(out) = e.output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            mixer.play(m.clip, MUSIC_KEY, m.volume, 1.);
        }
    }
    let held = |k: &[KeyCode], b: GamepadButton| {
        keys.any_pressed(k.iter().copied()) || pads.iter().any(|p| p.pressed(b))
    };
    // An autoplay key is held for its one tick.
    let mut bits = e.autoplay.as_ref().map_or(0, |a| a.press(e.ticks)) | chain_press(e);
    for (bit, k, b) in [
        (
            UP,
            &[KeyCode::ArrowUp, KeyCode::KeyW][..],
            GamepadButton::DPadUp,
        ),
        (
            DOWN,
            &[KeyCode::ArrowDown, KeyCode::KeyS][..],
            GamepadButton::DPadDown,
        ),
        (
            DECIDE,
            &[KeyCode::Enter, KeyCode::Space][..],
            GamepadButton::South,
        ),
        (
            CANCEL,
            &[KeyCode::Backspace, KeyCode::Escape][..],
            GamepadButton::East,
        ),
        (
            LEFT,
            &[KeyCode::ArrowLeft, KeyCode::KeyA][..],
            GamepadButton::DPadLeft,
        ),
        (
            RIGHT,
            &[KeyCode::ArrowRight, KeyCode::KeyD][..],
            GamepadButton::DPadRight,
        ),
    ] {
        if held(k, b) {
            bits |= bit;
        }
    }
    e.pad.update(bits, 1.);
    let trig = e.pad.pressed;
    // Save's wipe and menu hold the input; the report and picture wait as
    // they were (FUN_14031b960 wiped: back in their hold groups).
    let holding = save_flow(e, &mut exit);
    if e.flow == Flow::Menu {
        return;
    }
    let layout = &e.menu.layout;
    e.task.update(layout, 1.);
    let (Some(report_seq), Some(dialog_seq)) = (
        layout.sequences.get(REPORT_SEQ),
        layout.sequences.get(DIALOG_SEQ),
    ) else {
        return;
    };
    e.report.update(report_seq);
    e.dialog_sprites.update(dialog_seq);
    if let Some(q) = e.dialog.as_mut() {
        q.place_light(&mut e.dialog_sprites, dialog_seq);
    }
    if holding || e.left.is_some() {
        return;
    }
    let mut sounds = Vec::new();
    let mut moved = false;
    let mut leave = None;
    match e.dialog.as_mut() {
        // FUN_14031be80 phase 0: only once the hint rests in its hold
        // group (sprite[1] +0x1d4 == 8). Decide asks to save (0xceca, OK),
        // back to end without saving (0xcecb, No / Yes).
        None => {
            if e.report.get(e.hint).player.group == HINT_GROUPS[1] {
                let kind = if trig & DECIDE != 0 {
                    Some(0)
                } else if trig & CANCEL != 0 {
                    Some(1)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    // se000 #2 for both (FUN_1402eb740(8, 1)).
                    sounds.push(SOUND_DECIDE);
                    let items = if kind == 0 {
                        vec![e.answers[0].clone()]
                    } else {
                        vec![e.answers[1].clone(), e.answers[2].clone()]
                    };
                    let q = e.questions[usize::from(kind)].clone();
                    e.dialog = Some(Question::open(
                        &mut e.dialog_sprites,
                        dialog_seq,
                        kind,
                        q,
                        items,
                    ));
                }
            }
        }
        Some(q) if q.sub == 2 => {
            // Once the box and its rows are gone: an accepted answer
            // leaves, a "No" (or cancel) goes back to the prompt.
            if !e.dialog_sprites.alive(q.text) && !q.rows_alive(&e.dialog_sprites) {
                if q.result != 0 {
                    leave = Some(q.phase == 1);
                }
                e.dialog = None;
            }
        }
        Some(q) => {
            let before = q.cursor;
            sounds = q.answer(&mut e.dialog_sprites, dialog_seq, trig);
            moved = q.cursor != before;
        }
    }
    if let Some(q) = e.dialog.as_mut() {
        q.pointers(&mut e.dialog_sprites, dialog_seq, moved);
    }
    for s in sounds {
        play(e, s);
    }
    if let Some(save) = leave {
        e.left = Some(save);
        if save {
            // Save: the wipe covers the screen, then the save menu, with
            // End_Piano still playing (DAT_140bef410 = 1 keeps the stream).
            if let Err(err) = crate::save_files::write_handoff(&e.image) {
                eprintln!("Clear data could not be kept: {err}");
            }
            e.flow = Flow::WipeIn;
            if let Some(w) = e.wipe.as_mut()
                && let Some(seq) = w.menu.layout.sequences.first()
            {
                w.id = Some(
                    w.sprites
                        .create(seq, PRIO_WIPE, 0, WIPE_IN, Some(WIPE_HOLD), None),
                );
            }
            eprintln!("Ending: the wipe starts at tick {}.", e.ticks);
        } else {
            // End Game, Yes: game request 3, the title with nothing saved;
            // the stream fades over 0x3c.
            if let Some(out) = e.output.as_ref()
                && let Ok(mut mixer) = out.mixer.lock()
            {
                mixer.fade(MUSIC_KEY, 0., 1., audio::FadeEnd::Stop);
            }
            eprintln!("Ending: End Game to the title at tick {}.", e.ticks);
            to_title(e);
            exit.write(AppExit::Success);
        }
    }
}

fn draw(ending: Res<Ending>, mut frame: ResMut<Ui2dFrame>) {
    let e = &*ending;
    let font = Font {
        widths: &e.font.widths,
        pad: 1,
    };
    let push = |frame: &mut Ui2dFrame, sheets: &[usize], d: Vec<(Sheet, Vec<Quad>)>| {
        for (sheet, quads) in d {
            let slot = match sheet {
                Sheet::Art(image) => sheets.get(image).copied(),
                Sheet::Font => Some(e.font_sheet),
                Sheet::Icon => Some(e.icon_sheet),
            };
            if let Some(slot) = slot {
                frame.draws.push((slot, quads));
            }
        }
    };
    // Under the held wipe the menu mode has changed: the wipe's callback
    // takes this screen's sprites out (FUN_14031bc50) and its exit frees
    // them, so only the wipe and the save menu draw.
    if e.flow != Flow::Menu {
        for b in menu_screen::draw(&e.menu, &e.task, [0, 0]) {
            if let Some(&sheet) = e.sheets.get(b.image) {
                frame.draws.push((sheet, b.quads));
            }
        }
        let seqs = &e.menu.layout.sequences;
        // The report (0x753b / 0x753c) under the question (0x753d / 0x754a).
        for (sprites, seq) in [(&e.report, REPORT_SEQ), (&e.dialog_sprites, DIALOG_SEQ)] {
            if let Some(seq) = seqs.get(seq) {
                push(&mut frame, &e.sheets, sprites.draw(seq, &font));
            }
        }
    }
    // The wipe (0x7554) over this screen, under the save menu (0x7557..).
    if let Some(w) = &e.wipe
        && w.id.is_some()
        && let Some(seq) = w.menu.layout.sequences.first()
    {
        push(&mut frame, &w.sheets, w.sprites.draw(seq, &font));
    }
    if let Some(f) = &e.files
        && let Some(ui) = &f.ui
    {
        let d = ui.draw(&f.menu, &font);
        for (image, quads) in d.art {
            if let Some(&sheet) = f.sheets.get(image) {
                frame.draws.push((sheet, quads));
            }
        }
        push(&mut frame, &f.sheets, d.sheets);
    }
}
fn locate(library: &Library, name: &str) -> Result<(&'static str, usize, [u8; 16]), String> {
    let f = library
        .find(name)
        .ok_or_else(|| format!("{name} is not installed"))?;
    Ok((f.index, f.ordinal, f.name_hash))
}

/// Builds the ending for the host: `ending <Steam-root> <manifest>
/// [--load-image <save>] [--journal <percent>] [--then-title <config>]`, and
/// for unattended checks `[--autoplay <tick> [--autoplay-keys
/// decide,back,left,right,up,down,none]]
/// [--capture <png> [--at <tick>]]... [--quit-at <tick>]`.
pub fn prepare(options: EndingOptions) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    let EndingOptions {
        root,
        manifest,
        load_image: image_path,
        journal,
        then_title,
        autoplay,
        autoplay_keys: keys,
        captures,
        quit_at,
    } = options;
    let autoplay = autoplay.map(|start| Autoplay { start, keys });
    let args = [root, manifest];
    let source = ProbeSource::bind_session(&args[0], &args[1])?;
    source.verify_session()?;
    let mut image = match image_path {
        Some(p) => save::data::SaveData::from_bytes(&std::fs::read(p)?)
            .map_err(|e| format!("save image rejected: {e:?}"))?,
        None => save::data::SaveData::blank(),
    };
    // FUN_14031b960 on the story path (not wiped): the clear is written as
    // the screen opens; End Game leaves it in memory only.
    let mut library = Library::open(&source)?;
    let mut progress = crate::area::story_progress(&mut library)?;
    write_clear(&mut progress, &mut image);
    let layout = ["menu/us/ending.2ld", "menu/ending.2ld"]
        .into_iter()
        .find_map(|n| locate(&library, n).ok())
        .ok_or("ending.2ld is not installed")?;
    let menu = menu_screen::load_with_originals(&source, layout.0, layout.1, layout.2)?;
    if [REPORT_SEQ, DIALOG_SEQ]
        .iter()
        .any(|&k| menu.layout.sequences.get(k).is_none())
    {
        return Err("ending.2ld lacks its text sequences".into());
    }
    let diff = image.u8_at(DIFFICULTY);
    let (start, hold) = picture_scenes(diff, journal == 100);
    let mut task = data::menu_layout::LayoutTask::new(&menu.layout, start);
    task.next = Some(hold);
    let (si, so, sh) = locate(&library, "msg/us/sys.bar")?;
    let mut ids = vec![TITLE, HINT, TIMES];
    ids.extend(LABELS);
    ids.extend(DIFFICULTY_NAMES);
    ids.extend(FORM_NAMES);
    ids.extend(SUMMON_NAMES);
    ids.extend([
        QUESTION_SAVE,
        QUESTION_END,
        ANSWER_OK,
        ANSWER_NO,
        ANSWER_YES,
    ]);
    let texts = visual::hud::load_messages_optional(&source, si, so, sh, &ids)?;
    let text = |id: u32| {
        ids.iter()
            .position(|&i| i == id)
            .and_then(|k| texts[k].clone())
            .unwrap_or_default()
    };
    let values = report(&image, journal, &text);
    let (report, hint) = build_report(
        &menu.layout.sequences[REPORT_SEQ],
        text(TITLE),
        text(HINT),
        LABELS.iter().map(|&i| text(i)).collect(),
        values,
    );
    let (font_image, font_info) = (
        locate(&library, "msg/us/fontimage.bar")?,
        locate(&library, "msg/us/fontinfo.bar")?,
    );
    let font = visual::hud::load_system_font(&source, font_image, font_info)?;
    let icons = visual::hud::load_font(&source, font_image, font_info, b"icon")?;
    let music = library
        .read("vagstream/End_Piano.win32.scd")
        .map(visual::sound::decode_music_in_background)
        .map_err(|e| eprintln!("End_Piano unavailable: {e}"))
        .ok();
    let mut banks = visual::sound::Banks::default();
    if let Ok(bytes) = library.read("se/se000.win32.scd") {
        banks.insert(bytes)?;
    }
    let root = std::path::Path::new(&args[0]);
    let backend = if autoplay.is_some() {
        crate::save_files::unattended_backend(root)
    } else {
        crate::save_files::FileBackend::open(&crate::launcher::data_dir(), root)
    };
    let files =
        match backend.and_then(|b| crate::save_files::Files::load(&source, (si, so, sh), b, 0)) {
            Ok(f) => Some(f),
            Err(e) => {
                eprintln!("Save menu unavailable: {e}");
                None
            }
        };
    // The wipe's file: menu file slot 0, `pause.2ld` (FUN_1402e3dc0's
    // table at 0x140742c80).
    let wipe = ["menu/us/pause.2ld", "menu/pause.2ld"]
        .into_iter()
        .find_map(|n| locate(&library, n).ok())
        .ok_or_else(|| "pause.2ld is not installed".to_string())
        .and_then(|(i, o, h)| {
            menu_screen::load_with_originals(&source, i, o, h).map_err(|e| e.to_string())
        })
        .map(|menu| Wipe {
            menu,
            sheets: Vec::new(),
            sprites: Sprites::default(),
            id: None,
        })
        .map_err(|e| eprintln!("Ending wipe unavailable: {e}"))
        .ok();
    let output = audio::Output::open().ok();
    let ending = Ending {
        menu,
        sheets: Vec::new(),
        task,
        font,
        icons,
        font_sheet: 0,
        icon_sheet: 0,
        image,
        output,
        music,
        banks,
        ticks: 0,
        report,
        hint,
        dialog_sprites: Sprites::default(),
        dialog: None,
        questions: [text(QUESTION_SAVE), text(QUESTION_END)],
        answers: [text(ANSWER_OK), text(ANSWER_NO), text(ANSWER_YES)],
        left: None,
        files,
        flow: Flow::Report,
        wipe,
        saved: false,
        pad: visual::controller::Pad::default(),
        source_args: args,
        then_title,
        autoplay,
        captures,
        quit_at,
    };
    Ok(crate::host::Part::new(
        "Kingdom Hearts II Re:Written (ending; rewrite)",
        move |app| {
            app.insert_resource(ending)
                .insert_resource(Time::<Fixed>::from_hz(60.))
                .add_systems(Startup, setup)
                .add_systems(FixedUpdate, tick)
                .add_systems(Update, (draw, capture_due));
        },
    ))
}
