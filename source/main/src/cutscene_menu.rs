//! The Cutscenes screen the sandbox title's THEATER row opens (named
//! CUTSCENES until T1344; the screen's heading reads THEATER): a choice
//! of the in-engine cutscenes (the game's own Theater list, with every
//! chapter and scene there) or the video cutscenes (the installed
//! pre-rendered movies). A movie plays in the event player through the
//! event that plays it in the game, so it has the event's pause list
//! (Continue / Skip Scene); then the title opens this screen again on the
//! same movie.
//! [rewrite design: the original has no such screen]
//!
//! Drawn like the Mods screen (`crate::mods::screen`): the Game Settings
//! overlay's background, list frame, rows, light cursor, menu font and
//! sounds, with the title standing still under it.
use crate::game_settings::title_host::TitleHost;
use crate::game_settings::{self, GameSettings, Host, Press};
use crate::launcher::collection_menu::{self, CollectionMenu, Cue, Sheet};
use crate::launcher::paint::Paint;
use crate::test_room::settings_room::SettingsRes;
use bevy::prelude::*;
use data::l2d_play::{Block, DrawText};
use data::probe_source::ProbeSource;
use visual::input::Controls;
use visual::overlay::Ui2dFrame;

/// Sequence keys of this screen (apart from the Mods screen's).
const KEY_FRAME: u32 = 7500;
const KEY_ROW: u32 = 7600;
const KEY_CURSOR: u32 = 7900;
/// Rows shown at once, the list's first two row anchors (layout 150), the
/// light beside a row and the pane beside the list (as the Mods screen).
const VISIBLE: usize = 10;
const ANCHORS: [u16; 2] = [161, 162];
const LIGHT: [f32; 2] = [196., -10.];
const PANE: [f32; 4] = [-188., -158., 440., 96.];

const WHITE: [f32; 4] = [1.; 4];
const GOLD: [f32; 4] = [0.86, 0.62, 0.12, 1.];
const DIM: [f32; 4] = [0.55, 0.55, 0.55, 1.];
const BAND: [f32; 3] = [0.74, 0.53, 0.02];

/// An installed movie and the event that plays it in the game
/// (`zmovie/en/<file>.mp4`, a 0x44 RunMovie record of that event).
pub struct Video {
    pub file: &'static str,
    pub title: &'static str,
    /// `<world>:<area>:<event>` for the event player.
    pub event: &'static str,
}

/// The installed movies, each with the event whose movie record plays it
/// (`event_census --list 44`: 13 records for the 12 files; `hca` is also
/// hb02's 409j), in event order within each world. The titles name where
/// a movie plays [rewrite design].
pub const VIDEOS: &[Video] = &[
    Video {
        file: "opn",
        title: "Opening",
        event: "tt:01:100",
    },
    Video {
        file: "me2",
        title: "Twilight Town 1",
        event: "tt:01:200",
    },
    Video {
        file: "me3",
        title: "Twilight Town 2",
        event: "tt:21:300",
    },
    Video {
        file: "me4",
        title: "Twilight Town 3",
        event: "tt:01:400",
    },
    Video {
        file: "me6",
        title: "Twilight Town 4",
        event: "tt:01:600",
    },
    Video {
        file: "hca",
        title: "Hollow Bastion 1",
        event: "hb:08:409",
    },
    Video {
        file: "hcb",
        title: "Hollow Bastion 2",
        event: "hb:02:416",
    },
    Video {
        file: "mea",
        title: "Hollow Bastion 3",
        event: "hb:05:421",
    },
    Video {
        file: "ena",
        title: "Ending",
        event: "es:00:998",
    },
    Video {
        file: "sec",
        title: "Secret ending",
        event: "es:00:999",
    },
    Video {
        file: "sec2",
        title: "Secret ending 2",
        event: "es:00:993",
    },
    Video {
        file: "lop",
        title: "Title demo",
        event: "es:01:994",
    },
];

/// The screen's pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Kinds,
    Videos,
}

/// The two kinds on the first page.
const KINDS: [(&str, &str); 2] = [
    (
        "In-engine cutscenes",
        "The game's own scenes, played in the engine, chapter by chapter.",
    ),
    (
        "Video cutscenes",
        "The pre-rendered movies. Press Esc while one plays to pause it or skip it.",
    ),
];

#[derive(Resource)]
pub struct CutscenesMenu {
    /// The title's THEATER row was decided: the screen opens.
    pub request: bool,
    /// The screen holds the title.
    pub up: bool,
    /// Esc went to the screen this frame (the title does not quit on it).
    pub esc_taken: bool,
    /// In-engine cutscenes were chosen: the title opens the Theater.
    pub open_theater: bool,
    /// A movie was chosen: its row in `VIDEOS` (the title starts its event).
    pub play: Option<usize>,
    page: Page,
    kind_cursor: usize,
    cursor: usize,
    scroll: usize,
    /// Which of `VIDEOS` are installed.
    installed: Vec<bool>,
    unattended: bool,
    script_next: usize,
    repeat: game_settings::Repeat,
}

impl CutscenesMenu {
    /// The screen over `source`'s movies; `resume` reopens it on a movie's
    /// row (`--cutscenes-resume`, back from that movie).
    pub fn new(source: &ProbeSource, unattended: bool, resume: Option<usize>) -> Self {
        let installed = VIDEOS
            .iter()
            .map(|v| {
                source
                    .movie_path(crate::movie_player::LANGUAGE, v.file)
                    .is_ok()
            })
            .collect();
        let resume = resume.filter(|&r| r < VIDEOS.len());
        Self {
            request: resume.is_some(),
            up: false,
            esc_taken: false,
            open_theater: false,
            play: None,
            page: if resume.is_some() {
                Page::Videos
            } else {
                Page::Kinds
            },
            kind_cursor: usize::from(resume.is_some()),
            cursor: resume.unwrap_or(0),
            scroll: 0,
            installed,
            unattended,
            script_next: 0,
            repeat: Default::default(),
        }
    }

    fn rows(&self) -> usize {
        match self.page {
            Page::Kinds => KINDS.len(),
            Page::Videos => VIDEOS.len(),
        }
    }

    fn cursor(&self) -> usize {
        match self.page {
            Page::Kinds => self.kind_cursor,
            Page::Videos => self.cursor,
        }
    }
}

/// `KH2RW_CUTSCENES_SCREEN=<tick>:<press>,...` (presses as
/// `KH2RW_MODS_SCREEN`): an unattended run's presses on the title's tick.
fn scripted(tick: u64, next: &mut usize) -> Press {
    static SCRIPT: std::sync::OnceLock<Vec<(u64, String)>> = std::sync::OnceLock::new();
    let script = SCRIPT.get_or_init(|| {
        game_settings::parse_script(&std::env::var("KH2RW_CUTSCENES_SCREEN").unwrap_or_default())
    });
    let Some(what) = script.get(*next).filter(|(t, _)| *t <= tick) else {
        return Press::default();
    };
    *next += 1;
    game_settings::press_named(&what.1).unwrap_or_default()
}

/// One frame of the screen: opens when the title asked, then the two pages.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut menu_state: ResMut<CutscenesMenu>,
    mut gs: ResMut<GameSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    controls: Res<Controls>,
    settings: Res<SettingsRes>,
    mut host: ResMut<TitleHost>,
) {
    let m = &mut *menu_state;
    m.esc_taken = false;
    let tick = host.tick();
    if m.request && !m.up {
        m.request = false;
        m.up = true;
        let (menu, _) = gs.look(&settings, &*host);
        menu.new_screen();
        menu.play(Cue::Open);
        host.event(serde_json::json!({"event":"cutscenes_open","tick":tick,
            "page":format!("{:?}", m.page),"videos":m.installed.iter().filter(|&&i| i).count()}));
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
    let rows = m.rows();
    if (p.up || p.down) && rows > 1 {
        let c = m.cursor();
        let c = if p.down {
            (c + 1) % rows
        } else {
            (c + rows - 1) % rows
        };
        match m.page {
            Page::Kinds => m.kind_cursor = c,
            Page::Videos => m.cursor = c,
        }
        menu.play(Cue::Cursor);
    } else if p.decide {
        match m.page {
            Page::Kinds if m.kind_cursor == 0 => {
                // The Theater opens in the screen's place.
                m.up = false;
                m.open_theater = true;
                menu.play(Cue::Decide);
                host.event(serde_json::json!({"event":"cutscenes_theater","tick":tick}));
            }
            Page::Kinds => {
                m.page = Page::Videos;
                menu.new_screen();
                menu.play(Cue::Decide);
            }
            Page::Videos if m.installed.get(m.cursor).copied().unwrap_or(false) => {
                m.up = false;
                m.play = Some(m.cursor);
                menu.play(Cue::Decide);
                host.event(serde_json::json!({"event":"cutscenes_movie","tick":tick,
                    "movie":VIDEOS[m.cursor].file,"scene":VIDEOS[m.cursor].event}));
            }
            Page::Videos => menu.play(Cue::Refused),
        }
    } else if p.back {
        menu.play(Cue::Back);
        match m.page {
            Page::Videos => {
                m.page = Page::Kinds;
                menu.new_screen();
            }
            Page::Kinds => {
                m.up = false;
                host.event(serde_json::json!({"event":"cutscenes_close","tick":tick}));
            }
        }
    }
    // The list follows the cursor.
    let c = m.cursor();
    if c < m.scroll {
        m.scroll = c;
    } else if c >= m.scroll + VISIBLE {
        m.scroll = c + 1 - VISIBLE;
    }
    m.scroll = m.scroll.min(rows.saturating_sub(VISIBLE));
}

/// A text slot's text in its own style, in `color`.
fn slot_text(
    art: &collection_menu::Art,
    f: &mut Ui2dFrame,
    t: &DrawText,
    text: &str,
    color: [f32; 4],
) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Settings).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((0, 0), |s| (s.align, s.edge));
    let tint = std::array::from_fn(|i| t.color[i] * color[i]);
    art.text(f, text, t.at, size, align, tint, edge);
}

/// Lines of `text` at `size` from `y` down inside the pane; the next
/// line's top.
fn paragraph(
    art: &collection_menu::Art,
    f: &mut Ui2dFrame,
    text: &str,
    size: f32,
    color: [f32; 4],
    mut y: f32,
) -> f32 {
    let step = art.line_height(size) + 4.;
    for line in art.wrap(text, size, PANE[2] - PANE[0]) {
        if y + step > PANE[3] {
            break;
        }
        art.text(f, &line, [PANE[0], y], size, 0, color, 1);
        y += step;
    }
    y
}

/// The screen: the overlay's background and list frame, the rows, the
/// chosen row's words beside them, the help line and the key help.
pub fn draw(
    mut menu_state: ResMut<CutscenesMenu>,
    mut gs: ResMut<GameSettings>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
    settings: Res<SettingsRes>,
    host: Res<TitleHost>,
    time: Res<Time>,
) {
    let m = &mut *menu_state;
    if !m.up {
        return;
    }
    let f = &mut *frame;
    let (menu, paint) = gs.look(&settings, &*host);
    if paint.is_none() {
        match Paint::new(&mut images, f) {
            Ok(p) => *paint = Some(p),
            Err(e) => {
                eprintln!("The Cutscenes screen cannot be drawn: {e}");
                m.up = false;
                return;
            }
        }
    }
    if !menu.ready(&mut images, f) {
        if !menu.waiting() {
            eprintln!(
                "The Cutscenes screen needs the collection's menu art, which could not be read."
            );
            m.up = false;
        }
        return;
    }
    menu.advance(time.delta_secs().min(0.1));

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
    let cursor = m.cursor();
    let mut light = None;
    let mut labels: Vec<(usize, Vec<DrawText>)> = Vec::new();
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
            let on = row == cursor;
            let key = KEY_ROW + slot as u32 * 2;
            let (texts, _) = menu.node(f, key, sheet, (700, 701), if on { 4 } else { 0 }, Some(at));
            labels.push((row, texts));
            if on {
                light = Some([at.p[0] + LIGHT[0], at.p[1] + LIGHT[1]]);
            }
        }
    }
    let Some(art) = &menu.art else {
        return;
    };
    for (row, texts) in &labels {
        let Some(t) = texts.first() else { continue };
        let (words, colour) = match m.page {
            Page::Kinds => (KINDS[*row].0, WHITE),
            Page::Videos => (
                VIDEOS[*row].title,
                if m.installed[*row] { WHITE } else { DIM },
            ),
        };
        slot_text(art, f, t, words, colour);
    }
    if m.scroll > 0 {
        art.text(f, "...", [PANE[0] - 40., PANE[1] - 14.], 12., 6, GOLD, 0);
    }
    if m.scroll + VISIBLE < rows {
        art.text(f, "...", [PANE[0] - 40., PANE[3] + 78.], 12., 6, GOLD, 0);
    }
    art.text(
        f,
        "THEATER",
        [-432., -197.],
        24.,
        1,
        [0.05, 0.04, 0.02, 1.],
        0,
    );

    // Beside the list: what the row is.
    let [left, top, ..] = PANE;
    let help = match m.page {
        Page::Kinds => {
            let (name, about) = KINDS[cursor];
            art.text(f, name, [left, top], 22., 0, WHITE, 1);
            paragraph(art, f, about, 14., WHITE, top + 40.);
            if cursor == 0 {
                "See every scene of the Theater."
            } else {
                "See the movies."
            }
        }
        Page::Videos => {
            let v = &VIDEOS[cursor];
            art.text(f, v.title, [left, top], 22., 0, WHITE, 1);
            art.text(
                f,
                &format!("{}.mp4      event {}", v.file, v.event),
                [left, top + 34.],
                13.,
                0,
                GOLD,
                1,
            );
            if m.installed[cursor] {
                paragraph(
                    art,
                    f,
                    "Press Esc while it plays to pause it. The pause list has Continue and Skip Scene.",
                    14.,
                    WHITE,
                    top + 70.,
                );
                "Play this movie."
            } else {
                paragraph(art, f, "This movie is not installed.", 14., DIM, top + 70.);
                "Not installed."
            }
        }
    };
    if let Some(t) = description.first() {
        slot_text(art, f, t, help, WHITE);
    }
    let hints = match m.page {
        Page::Kinds => "Enter  Decide      Esc  Back",
        Page::Videos => "Enter  Play      Esc  Back",
    };
    art.text(f, hints, [470., 208.], 12., 6, WHITE, 1);
    if let Some(at) = light {
        menu.light_cursor(f, KEY_CURSOR, at);
    }
    if let Some(p) = paint.as_mut() {
        p.flush(&mut images, f);
    }
}
