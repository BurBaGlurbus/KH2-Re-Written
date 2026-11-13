//! KINGDOM HEARTS HD 1.5+2.5 ReMIX's own launcher menus, read from the
//! chosen install once its folder has been checked, and drawn as the
//! collection launcher draws them: `Image/SettingMenu.hed/.pkg`'s settings
//! menu (`<lang>/l2d/setting_1525.l2d`), its first-run menu
//! (`<lang>/l2d/initialsetting.l2d`), its menu font (`<lang>/font/menufont`)
//! and its menu sounds (`sound/se7777.win32.scd`). Nothing is kept on
//! disk; without them (no folder yet, or a package that differs) the
//! launcher draws its plain look instead.
//!
//! [Ghidra trace of `KINGDOM HEARTS HD 1.5+2.5 Launcher.exe`, private spec
//! launcher-menu-20261107] The packages' records are keyed by the MD5 of
//! their path; the layouts are L2D files (`data::l2d`, played by
//! `data::l2d_play`) addressed by layout, node and sequence id; the
//! settings and first-run menus play bank 7777 (`SslSePlay` 0x140184650):
//! 1 CLICK on every cursor move (0x140164710), 2 OK on decide, 3 OPEN for a
//! window, 4 Cancel on back and "No", 5 Beep when refused.
use super::paint::{self, Paint};
use bevy::prelude::*;
use data::l2d::L2d;
use data::l2d_play::{self, Block, Clock, DrawText, Drawn, NodeLook};
use data::menu_font::MenuFont;
use data::sprite_sequence::Quad;
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex};
use visual::overlay::Ui2dFrame;

const PACKAGE: &str = "Image/SettingMenu";
const SOUND_BANK: &str = "sound/se7777.win32.scd";
const READ_LIMIT: u32 = 80 << 20;

/// The first-run panel (initialsetting pack 0, parts 20-22): its columns
/// (logical x from the left, texel u) and the texel rows where its header,
/// gradient and foot meet [installed-build observation: the sprite strip
/// v 94..796, separators at v 202 and 591].
const PANEL_COLUMNS: [([f32; 2], [i32; 2]); 3] = [
    ([0., 18.], [30, 66]),
    ([18., 313.], [68, 70]),
    ([313., 388.], [76, 226]),
];
const PANEL_V: [i32; 4] = [94, 202, 591, 796];
/// The panel's width in logical units.
pub const PANEL_WIDTH: f32 = 388.;

/// Sequence keys from here on outlive a screen change (`new_screen`).
pub const KEEP: u32 = 10_000;

/// Logical screen of the layouts: 960x540, origin at the centre.
pub const LOGICAL: [f32; 2] = [960., 540.];

/// Menu sounds: bank 7777's sound numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Cursor = 1,
    Decide = 2,
    Open = 3,
    Back = 4,
    Refused = 5,
}

/// `KH2RW_MENU_SOUND_LOG`: each menu sound played and the output's peak.
fn sound_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("KH2RW_MENU_SOUND_LOG").is_some())
}

/// Which layout file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// `setting_1525.l2d`: the settings menu.
    Settings,
    /// `initialsetting.l2d`: the first-run menu.
    Initial,
    /// `win_count.l2d`: the Game Settings overlay's countdown question
    /// (CResolutionConfirmMenu), read with the extras.
    Count,
}

/// A sheet that was not read: no layouts, so nothing is drawn from it.
static NO_SHEET: L2d = L2d {
    packs: Vec::new(),
    layouts: Vec::new(),
    nodes: Vec::new(),
    texts: Vec::new(),
};

/// The package's language folder for the game's language (`us` text uses
/// the English `uk` menus).
pub fn language_folder(language: Option<&str>) -> &'static str {
    match language.map(str::to_ascii_lowercase).as_deref() {
        Some("fr") => "fr",
        Some("gr" | "de") => "gr",
        Some("it") => "it",
        Some("sp" | "es") => "sp",
        Some("jp" | "ja") => "jp",
        _ => "uk",
    }
}

/// A texture page cropped to what its sprites use (the UVs stay valid).
struct Page {
    rgba: Vec<u8>,
    size: [u32; 2],
}

/// What the loader thread read.
struct Loaded {
    settings: L2d,
    initial: L2d,
    count: Option<L2d>,
    pages: Vec<((Sheet, usize), Page)>,
    font: MenuFont,
    font_page: Page,
    sounds: Vec<Option<(audio::Clip, f32)>>,
    /// The icon font (`<lang>/font/FontIcon.inf`, `Icon.tm2`), read with
    /// the extras.
    icons: Option<(HashMap<u16, [u16; 4]>, Page)>,
    /// The menus' text (`<lang>/ctd/ct00100.ctd`), read with the extras.
    text: Option<data::ctd::Ctd>,
}

/// Where the loader thread leaves what it read.
type Slot = Arc<Mutex<Option<Result<Loaded, String>>>>;

/// The art, uploaded.
pub struct Art {
    pub settings: L2d,
    pub initial: L2d,
    pub count: Option<L2d>,
    sheets: HashMap<(Sheet, usize), usize>,
    font: MenuFont,
    font_sheet: usize,
    /// Icon glyphs by code (texels x0, y0, x1, y1) and their page.
    icons: HashMap<u16, [u16; 4]>,
    icon_sheet: Option<usize>,
    /// The menus' text, by message id (read with the extras).
    pub text: Option<data::ctd::Ctd>,
}

/// A sequence the menu plays, by the caller's key.
struct Running {
    sheet: Sheet,
    pack: usize,
    seq: usize,
    clock: Clock,
    /// Drawn since the last step (unused ones are dropped).
    used: bool,
}

#[derive(Default)]
pub struct CollectionMenu {
    job: Option<Slot>,
    pending: Option<Loaded>,
    pub art: Option<Art>,
    sounds: Vec<Option<(audio::Clip, f32)>>,
    output: Option<audio::Output>,
    running: HashMap<u32, Running>,
    /// Fractional frames not yet stepped.
    frames: f32,
    /// The light cursor's glide: from, to, frames into it.
    glide: Option<([f32; 2], [f32; 2], f32)>,
    /// A read is under way (the screen waits for it rather than flashing
    /// the plain look first).
    waiting: bool,
    /// Also read the settings menu's full-screen pictures (packs 2 and 3)
    /// and the icon font: the in-game Game Settings pages draw them.
    pub extras: bool,
}

impl CollectionMenu {
    /// Starts reading from the checked game folder `root` (once).
    pub fn load(&mut self, root: &Path, language: Option<&str>) {
        if self.job.is_some() || self.art.is_some() {
            return;
        }
        let slot = Arc::new(Mutex::new(None));
        self.job = Some(slot.clone());
        self.waiting = true;
        let (root, lang) = (root.to_path_buf(), language_folder(language));
        let extras = self.extras;
        std::thread::spawn(move || {
            let got = read(&root, lang, extras);
            if let Ok(mut s) = slot.lock() {
                *s = Some(got);
            }
        });
    }

    /// Takes a finished read and uploads it; true while there is art.
    pub fn ready(&mut self, images: &mut Assets<Image>, frame: &mut Ui2dFrame) -> bool {
        if let Some(slot) = &self.job
            && let Some(got) = slot.lock().ok().and_then(|mut s| s.take())
        {
            self.waiting = false;
            match got {
                Ok(loaded) => self.pending = Some(loaded),
                Err(why) => eprintln!("The 1.5+2.5 menus' look is not available: {why}"),
            }
        }
        if let Some(mut loaded) = self.pending.take() {
            let mut sheets = HashMap::new();
            for (key, page) in loaded.pages.drain(..) {
                sheets.insert(key, frame.add_sheet(images, page.rgba, page.size, 1.));
            }
            let font_sheet =
                frame.add_sheet(images, loaded.font_page.rgba, loaded.font_page.size, 1.);
            let (icons, icon_sheet) = match loaded.icons.take() {
                Some((glyphs, page)) => (
                    glyphs,
                    Some(frame.add_sheet(images, page.rgba, page.size, 1.)),
                ),
                None => (HashMap::new(), None),
            };
            self.sounds = std::mem::take(&mut loaded.sounds);
            let cues = [Cue::Cursor, Cue::Decide, Cue::Open, Cue::Back, Cue::Refused];
            let ready = cues
                .iter()
                .filter(|c| matches!(self.sounds.get(**c as usize), Some(Some(_))))
                .count();
            eprintln!("Menu sounds: {ready} of {} from {SOUND_BANK}", cues.len());
            if self.output.is_none() {
                self.output = audio::Output::open()
                    .inspect_err(|e| eprintln!("Menu sounds unavailable: {e}"))
                    .ok();
            }
            self.art = Some(Art {
                settings: loaded.settings,
                initial: loaded.initial,
                count: loaded.count.take(),
                sheets,
                font: loaded.font,
                font_sheet,
                icons,
                icon_sheet,
                text: loaded.text.take(),
            });
        }
        self.art.is_some()
    }

    /// Whether the install's art is still being read.
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    pub fn play(&self, cue: Cue) {
        let (Some(out), Some(Some((clip, volume)))) = (&self.output, self.sounds.get(cue as usize))
        else {
            if sound_log() {
                eprintln!("menu sound {cue:?}: not loaded");
            }
            return;
        };
        if sound_log() {
            let peak = clip.samples.iter().map(|s| s.unsigned_abs()).max();
            eprintln!(
                "menu sound {cue:?}: bank 7777 no {}, {} samples, peak {}, volume {volume}",
                cue as usize,
                clip.samples.len(),
                peak.unwrap_or(0)
            );
        }
        if let Ok(mut m) = out.mixer.lock() {
            m.play(clip.clone(), cue as u32, *volume, 1.);
        }
    }

    /// Steps every playing sequence by `dt` seconds of 60 updates each.
    pub fn advance(&mut self, dt: f32) {
        // `KH2RW_MENU_SOUND_LOG`: what reached the sound device.
        if sound_log()
            && let Some(out) = &self.output
            && let Ok(mut m) = out.mixer.lock()
        {
            let peak = m.take_peak();
            if peak > 0 {
                eprintln!("menu sound output: peak {peak}");
            }
        }
        self.frames += dt * 60.;
        let steps = self.frames.floor();
        self.frames -= steps;
        let Some(art) = &self.art else { return };
        self.running.retain(|_, r| std::mem::take(&mut r.used));
        for r in self.running.values_mut() {
            let file = art.file(r.sheet);
            if let Some(anim) = file
                .packs
                .get(r.pack)
                .and_then(|p| p.anim(r.seq, r.clock.anim))
            {
                for _ in 0..steps as u32 {
                    r.clock.step(anim);
                }
            }
        }
        if let Some((_, _, t)) = &mut self.glide {
            *t += steps;
        }
    }

    /// The clock of the sequence the caller calls `key`, restarted when its
    /// anim changes.
    pub fn clock(
        &mut self,
        key: u32,
        sheet: Sheet,
        seq_id: u16,
        anim: usize,
    ) -> Option<(usize, usize, Clock)> {
        let art = self.art.as_ref()?;
        let file = art.file(sheet);
        // The menus' own sequences are in the art pack (the last that holds
        // the id: pack 0 is the background's).
        let (pack, seq) = file
            .packs
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, p)| p.sequence(seq_id).map(|s| (i, s)))?;
        self.clock_of(key, sheet, pack, seq, anim)
    }

    fn clock_of(
        &mut self,
        key: u32,
        sheet: Sheet,
        pack: usize,
        seq: usize,
        anim: usize,
    ) -> Option<(usize, usize, Clock)> {
        let art = self.art.as_ref()?;
        let file = art.file(sheet);
        let a = file.packs[pack].anim(seq, anim);
        let r = self.running.entry(key).or_insert_with(|| Running {
            sheet,
            pack,
            seq,
            clock: Clock::start(anim, a),
            used: true,
        });
        if r.clock.anim != anim || r.seq != seq || r.sheet != sheet {
            *r = Running {
                sheet,
                pack,
                seq,
                clock: Clock::start(anim, a),
                used: true,
            };
        }
        r.used = true;
        Some((pack, seq, r.clock))
    }

    /// Draws sequence `seq_id` (the caller's `key`) in `anim` at the
    /// logical point `at` under `parent` (a node's block, or the screen);
    /// its text anchors.
    #[allow(clippy::too_many_arguments)]
    pub fn sequence(
        &mut self,
        f: &mut Ui2dFrame,
        key: u32,
        sheet: Sheet,
        seq_id: u16,
        anim: usize,
        at: [f32; 2],
        parent: Option<Block>,
        color: [f32; 4],
    ) -> (Vec<DrawText>, Option<Block>) {
        self.sequence_at(f, key, sheet, seq_id, (anim, None), at, parent, color)
    }

    /// `sequence` held at `frame` when one is given (a node's speed set to
    /// a frame, CD2SeqCtrl 0x1404fd090: the menu code picks a look that
    /// way, e.g. a slider's place).
    #[allow(clippy::too_many_arguments)]
    pub fn sequence_at(
        &mut self,
        f: &mut Ui2dFrame,
        key: u32,
        sheet: Sheet,
        seq_id: u16,
        (anim, frame): (usize, Option<f32>),
        at: [f32; 2],
        parent: Option<Block>,
        color: [f32; 4],
    ) -> (Vec<DrawText>, Option<Block>) {
        let Some((pack, seq, mut clock)) = self.clock(key, sheet, seq_id, anim) else {
            return (Vec::new(), None);
        };
        if let Some(t) = frame {
            clock.time = t;
        }
        let Some(art) = &self.art else {
            return (Vec::new(), None);
        };
        let mut out = Drawn::default();
        let look = NodeLook {
            color,
            ..NodeLook::default()
        };
        let block = l2d_play::draw_sequence(
            art.file(sheet),
            pack,
            seq,
            at,
            &parent.unwrap_or(Block::at(0., 0.)),
            &look,
            &clock,
            None,
            &mut out,
        );
        art.push(f, sheet, &out);
        (out.texts, block)
    }

    /// The first-run menu's window (node 10's three-column panel, group
    /// 19) cut to fit what it holds: its dark header and its blue foot as
    /// drawn, its gradient middle `middle` units tall; top left at `at`
    /// under `parent`. Returns the tops of the middle and the foot.
    pub fn quick_window(
        &self,
        f: &mut Ui2dFrame,
        parent: &Block,
        at: [f32; 2],
        middle: f32,
    ) -> [f32; 2] {
        let header = (PANEL_V[1] - PANEL_V[0]) as f32 / 2.;
        let foot = (PANEL_V[3] - PANEL_V[2]) as f32 / 2.;
        let tops = [at[1] + header, at[1] + header + middle];
        let Some(art) = &self.art else { return tops };
        let rows = [
            (at[1], header, [PANEL_V[0], PANEL_V[1]]),
            (tops[0], middle, [PANEL_V[1], PANEL_V[2]]),
            (tops[1], foot, [PANEL_V[2], PANEL_V[3]]),
        ];
        let mut out = Drawn::default();
        let c = parent.c.map(|v| v.clamp(0., 1.));
        for (y, h, [v0, v1]) in rows {
            for ([x0, x1], [u0, u1]) in PANEL_COLUMNS {
                let corners = [[x0, y], [x1, y], [x0, y + h], [x1, y + h]]
                    .map(|[x, yy]| parent.apply([at[0] + x, yy]));
                out.quads.push(l2d_play::DrawQuad {
                    pack: 0,
                    corners,
                    uv: [u0, v0, u1, v1],
                    colors: [c; 4],
                    blend: 0,
                });
            }
        }
        art.push(f, Sheet::Initial, &out);
        tops
    }

    /// Draws node `node_id` of layout `layout_id` in `anim` (the caller's
    /// `key`) under its parent's block (`under`, as the parent was drawn
    /// this frame; else its parents' still states); its text anchors and
    /// its block for its children.
    pub fn node(
        &mut self,
        f: &mut Ui2dFrame,
        key: u32,
        sheet: Sheet,
        (layout_id, node_id): (u16, u16),
        anim: usize,
        under: Option<Block>,
    ) -> (Vec<DrawText>, Option<Block>) {
        self.node_at(f, key, sheet, (layout_id, node_id), (anim, None), under)
    }

    /// `node` held at `frame` when one is given (as `sequence_at`).
    pub fn node_at(
        &mut self,
        f: &mut Ui2dFrame,
        key: u32,
        sheet: Sheet,
        (layout_id, node_id): (u16, u16),
        (anim, frame): (usize, Option<f32>),
        under: Option<Block>,
    ) -> (Vec<DrawText>, Option<Block>) {
        let none = (Vec::new(), None);
        let Some(art) = &self.art else {
            return none;
        };
        let file = art.file(sheet);
        let Some(layout) = file.layout(layout_id).copied() else {
            return none;
        };
        let Some((index, node)) = file.node(layout_id, node_id) else {
            return none;
        };
        let node = *node;
        let parent = under.unwrap_or_else(|| {
            usize::try_from(node.parent).map_or_else(
                |_| Block::at(f32::from(layout.x), f32::from(layout.y)),
                |p| l2d_play::node_block(file, &layout, p),
            )
        });
        let (Ok(pack), Ok(seq)) = (usize::try_from(node.pack), usize::try_from(node.sequence))
        else {
            return none;
        };
        let Some((_, _, mut clock)) = self.clock_of(key, sheet, pack, seq, anim) else {
            return none;
        };
        if let Some(t) = frame {
            clock.time = t;
        }
        let Some(art) = &self.art else {
            return none;
        };
        let file = art.file(sheet);
        let mut out = Drawn::default();
        let block = l2d_play::draw_node(
            file,
            &layout,
            index,
            &parent,
            &NodeLook::default(),
            &clock,
            &mut out,
        );
        art.push(f, sheet, &out);
        (out.texts, block)
    }

    /// The light cursor (sequence 101) gliding to `to` over 30 updates with
    /// `1 - (1 - t/30)^2.5` (CLightCursor 0x140163dc0 / 0x140164060).
    pub fn light_cursor(&mut self, f: &mut Ui2dFrame, key: u32, to: [f32; 2]) {
        self.light_cursor_of(f, key, (Sheet::Settings, 101), to);
    }

    /// `light_cursor` with another file's light (the first-run menu's is
    /// `initialsetting` sequence 111).
    pub fn light_cursor_of(
        &mut self,
        f: &mut Ui2dFrame,
        key: u32,
        (sheet, seq): (Sheet, u16),
        to: [f32; 2],
    ) {
        const GLIDE: f32 = 30.;
        let at = match &mut self.glide {
            Some((from, target, t)) => {
                if *target != to {
                    let k = 1. - (1. - (*t / GLIDE).min(1.)).powf(2.5);
                    let now = [
                        from[0] + (target[0] - from[0]) * k,
                        from[1] + (target[1] - from[1]) * k,
                    ];
                    (*from, *target, *t) = (now, to, 0.);
                }
                let k = 1. - (1. - (*t / GLIDE).min(1.)).powf(2.5);
                [
                    from[0] + (target[0] - from[0]) * k,
                    from[1] + (target[1] - from[1]) * k,
                ]
            }
            None => {
                self.glide = Some((to, to, GLIDE));
                to
            }
        };
        self.sequence(f, key, sheet, seq, 0, at, None, [1.; 4]);
    }

    /// The next light cursor starts where it is drawn (a new cursor, no
    /// glide from the last one).
    pub fn cursor_at_rest(&mut self) {
        self.glide = None;
    }

    /// A new screen: the light cursor starts on its row and the screen's
    /// own sequences (keys below `KEEP`) start again (their appear
    /// animation); the background's keep playing.
    pub fn new_screen(&mut self) {
        self.glide = None;
        self.running.retain(|k, _| *k >= KEEP);
    }
}

impl Art {
    pub fn file(&self, sheet: Sheet) -> &L2d {
        match sheet {
            Sheet::Settings => &self.settings,
            Sheet::Initial => &self.initial,
            Sheet::Count => self.count.as_ref().unwrap_or(&NO_SHEET),
        }
    }

    /// Message `key` of the menus' text (FUN_1404f1810), or `fallback`
    /// when the text was not read.
    pub fn message<'a>(&'a self, key: u32, fallback: &'a str) -> &'a str {
        self.text
            .as_ref()
            .and_then(|t| t.text(key))
            .unwrap_or(fallback)
    }

    /// The quads of `drawn`, in order, onto their texture pages.
    pub fn push(&self, f: &mut Ui2dFrame, sheet: Sheet, drawn: &Drawn) {
        for q in &drawn.quads {
            let Some(&page) = self.sheets.get(&(sheet, q.pack)) else {
                continue;
            };
            let quad = Quad {
                corners: q.corners.map(|[x, y]| to_layout([x, y])),
                uv: q.uv,
                colors: q.colors,
                blend: i32::from(q.blend),
            };
            match f.draws.last_mut() {
                Some((s, list)) if *s == page => list.push(quad),
                _ => f.draws.push((page, vec![quad])),
            }
        }
    }

    /// The width of `text` in the menu font at `size` (logical units).
    pub fn measure(&self, text: &str, size: f32) -> f32 {
        self.font
            .layout(&self.printable(text), size, LETTER_SPACING, LINE_GAP)
            .1
    }

    /// A line's height in the menu font at `size` (0x140146d20).
    pub fn line_height(&self, size: f32) -> f32 {
        self.font.line_height(size)
    }

    /// `text` as the menu font can show it: its code 0x5C is the yen sign
    /// (a Japanese code page), so a path's backslash becomes the full-width
    /// one, or a slash where the font has none.
    fn printable(&self, text: &str) -> String {
        let backslash = if self.font.glyphs.contains_key(&'\u{ff3c}') {
            '\u{ff3c}'
        } else {
            '/'
        };
        text.replace('\\', &backslash.to_string())
    }

    /// Text in the menu font at logical point `at` (0x140143f30): `align`
    /// as the layouts' align byte; colour factors (0x80 = 1.0 already
    /// applied); `edge` 1 draws an outline pass first.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &self,
        f: &mut Ui2dFrame,
        text: &str,
        at: [f32; 2],
        size: f32,
        align: u8,
        color: [f32; 4],
        edge: u8,
    ) {
        let text = &self.printable(text);
        let (glyphs, width) = self.font.layout(text, size, LETTER_SPACING, LINE_GAP);
        let lines = text.split('\n').count() as f32;
        let height = lines * self.font.line_height(size) + (lines - 1.) * LINE_GAP;
        let (h, v) = l2d_play::alignment(align);
        let x0 = at[0] - width * f32::from(h) / 2.;
        let y0 = at[1] - height * f32::from(v) / 2.;
        let color = color.map(|c| c.clamp(0., 1.));
        let mut passes: Vec<([f32; 2], [f32; 4])> = Vec::new();
        if edge == 1 {
            // The outline pass's offsets are not traced [inference: one
            // logical unit down and right, in black].
            passes.push(([0.5, 0.5], [0., 0., 0., color[3] * 0.8]));
        }
        passes.push(([0., 0.], color));
        for (shift, c) in passes {
            let quads = glyphs
                .iter()
                .map(|g| {
                    let (x, y) = (
                        (x0 + g.at[0] + shift[0]).round(),
                        (y0 + g.at[1] + shift[1]).round(),
                    );
                    let [w, hh] = g.size;
                    Quad {
                        corners: [
                            to_layout([x, y]),
                            to_layout([x + w, y]),
                            to_layout([x, y + hh]),
                            to_layout([x + w, y + hh]),
                        ],
                        uv: g.uv.map(|u| u as i32),
                        colors: [c; 4],
                        blend: 0,
                    }
                })
                .collect();
            f.draws.push((self.font_sheet, quads));
        }
    }

    /// One icon-font glyph (`code`, e.g. a key cap 0xE4xx) where a text
    /// slot would put a glyph of `size`: the cell scaled to the line height
    /// and raised by an eighth of it, tinted 0x404040 (x2) times `color`
    /// [launcher spec §4; the icon's advance taken as the line height:
    /// inference]. False when the font or the code is missing.
    pub fn icon(
        &self,
        f: &mut Ui2dFrame,
        code: u16,
        at: [f32; 2],
        size: f32,
        align: u8,
        color: [f32; 4],
    ) -> bool {
        let (Some(sheet), Some(&[x0, y0, x1, y1])) = (self.icon_sheet, self.icons.get(&code))
        else {
            return false;
        };
        let h = self.font.line_height(size);
        let (ha, va) = l2d_play::alignment(align);
        let x = (at[0] - h * f32::from(ha) / 2.).round();
        let y = (at[1] - h * f32::from(va) / 2. - h / 8.).round();
        let c = color.map(|c| c.clamp(0., 1.));
        let quad = Quad {
            corners: [
                to_layout([x, y]),
                to_layout([x + h, y]),
                to_layout([x, y + h]),
                to_layout([x + h, y + h]),
            ],
            uv: [x0, y0, x1, y1].map(i32::from),
            colors: [c; 4],
            blend: 0,
        };
        f.draws.push((sheet, vec![quad]));
        true
    }

    /// `text` wrapped to `width` logical units.
    pub fn wrap(&self, text: &str, size: f32, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split_whitespace() {
                let next = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if !line.is_empty() && self.measure(&next, size) > width {
                    lines.push(std::mem::replace(&mut line, word.to_owned()));
                } else {
                    line = next;
                }
            }
            lines.push(line);
        }
        lines
    }

    /// A plain rectangle (a progress bar) in logical units, from the
    /// launcher's white texel.
    pub fn rect(&self, p: &Paint, f: &mut Ui2dFrame, [x, y, w, h]: [f32; 4], color: [f32; 4]) {
        let [dx, dy] = to_design([x, y]);
        let s = paint::W / LOGICAL[0];
        p.rect(f, [dx, dy, w * s, h * s], [color; 4], false);
    }
}

/// Letter and line spacing of the menus' text slots (0x140140a00).
const LETTER_SPACING: f32 = 1.;
const LINE_GAP: f32 = 6.;

/// A logical point in the launcher's 1280x720 design space.
pub fn to_design([x, y]: [f32; 2]) -> [f32; 2] {
    let s = paint::W / LOGICAL[0];
    [(x + LOGICAL[0] / 2.) * s, (y + LOGICAL[1] / 2.) * s]
}

/// The design point of `logical` in layout space.
fn to_layout(logical: [f32; 2]) -> [f32; 2] {
    let [x, y] = to_design(logical);
    paint::to_layout(x, y)
}

/// PS2-style bytes (0x80 = 1.0) widened to 0..255, as the menus' sprite and
/// font draws scale them [the font's own scale: inference].
fn widen(rgba: &mut [u8], colour_too: bool) {
    let from = if colour_too { 0 } else { 3 };
    for p in rgba.as_chunks_mut::<4>().0 {
        for c in &mut p[from..] {
            *c = (u16::from(*c) * 2).min(255) as u8;
        }
    }
}

/// The part of a page its sprites use, from the top left.
fn crop(picture: data::tim2::Picture, used: [u32; 2]) -> Page {
    let w = used[0].clamp(1, picture.width);
    let h = used[1].clamp(1, picture.height);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h as usize {
        let start = row * picture.width as usize * 4;
        rgba.extend_from_slice(&picture.rgba[start..start + w as usize * 4]);
    }
    Page { rgba, size: [w, h] }
}

fn read(root: &Path, lang: &str, extras: bool) -> Result<Loaded, String> {
    let hed = std::fs::read(root.join(format!("{PACKAGE}.hed"))).map_err(|e| e.to_string())?;
    let mut pkg = File::open(root.join(format!("{PACKAGE}.pkg"))).map_err(|e| e.to_string())?;
    let len = pkg.metadata().map_err(|e| e.to_string())?.len();
    let inventory = data::read_hed(&hed, len).map_err(|e| e.to_string())?;
    let mut payload = |name: &str| {
        let hash = data::name_hash::of_path(name);
        let entry = inventory
            .entries
            .iter()
            .find(|e| e.name_hash == hash)
            .ok_or_else(|| format!("{name} is not in the settings menu package"))?;
        data::original_payload::read_original_limited(&mut pkg, entry, READ_LIMIT)
            .map(|d| d.bytes)
            .map_err(|e| format!("{name}: {e}"))
    };
    let mut pages = Vec::new();
    let mut layout = |name: &str, sheet: Sheet, packs: &[usize]| -> Result<L2d, String> {
        let bytes = payload(&format!("{lang}/l2d/{name}"))?;
        let file = data::l2d::read(&bytes).map_err(|e| format!("{name}: {e}"))?;
        for &p in packs {
            let pack = file.packs.get(p).ok_or(format!("{name}: no pack {p}"))?;
            let mut picture =
                data::tim2::read(&bytes, pack.texture_at).map_err(|e| format!("{name}: {e}"))?;
            widen(&mut picture.rgba, false);
            let used = pack.sprites.iter().fold([1, 1], |m, s| {
                [
                    m[0].max(u32::from(s.uv[0].max(s.uv[2]))),
                    m[1].max(u32::from(s.uv[1].max(s.uv[3]))),
                ]
            });
            pages.push(((sheet, p), crop(picture, used)));
        }
        Ok(file)
    };
    // The settings menu's background and art (packs 0 and 1; 2 and 3 are
    // the brightness and colour pages' full-screen pictures, read only with
    // the extras) and the first-run menu's one pack.
    let packs: &[usize] = if extras { &[0, 1, 2, 3] } else { &[0, 1] };
    let settings = layout("setting_1525.l2d", Sheet::Settings, packs)?;
    let initial = layout("initialsetting.l2d", Sheet::Initial, &[0])?;
    // The overlay's countdown question (CResolutionConfirmMenu's
    // `win_count.l2d`, FUN_1404ed690), with the extras.
    let count = if extras {
        layout("win_count.l2d", Sheet::Count, &[0])
            .inspect_err(|e| eprintln!("Settings menu countdown unavailable: {e}"))
            .ok()
    } else {
        None
    };
    let inf = payload(&format!("{lang}/font/menufont.inf"))?;
    let cod = payload(&format!("{lang}/font/menufont.cod"))?;
    let font = data::menu_font::read(&inf, &cod).map_err(|e| format!("menufont: {e}"))?;
    let tm2 = payload(&format!("{lang}/font/menufont.tm2"))?;
    let mut picture = data::tim2::read(&tm2, 0).map_err(|e| format!("menufont: {e}"))?;
    widen(&mut picture.rgba, true);
    let used = font.glyphs.values().fold([1, 1], |m, g| {
        [
            m[0].max(u32::from(g.x) + u32::from(font.cell[0])),
            m[1].max(u32::from(g.y) + u32::from(font.cell[1])),
        ]
    });
    let font_page = crop(picture, used);
    let bank_bytes = payload(SOUND_BANK)?;
    let sounds = match data::scd::read(&bank_bytes) {
        Ok(bank) => (0..bank.sound_count().min(16))
            .map(|i| {
                let sound = bank.sound(i).ok()??;
                let audio = *sound.audio.first()? as usize;
                let pcm = match bank.decode(audio) {
                    Ok(pcm) => pcm?,
                    Err(e) => {
                        eprintln!("Menu sound {i} not decoded: {e}");
                        return None;
                    }
                };
                Some((
                    audio::Clip {
                        channels: pcm.channels,
                        rate: pcm.rate,
                        samples: pcm.samples.into(),
                        loop_frames: None,
                    },
                    sound.volume,
                ))
            })
            .collect(),
        Err(e) => {
            eprintln!("Menu sounds unreadable: {e}");
            Vec::new()
        }
    };
    let icons = if extras {
        let inf = payload(&format!("{lang}/font/FontIcon.inf"))?;
        let tm2 = payload(&format!("{lang}/font/Icon.tm2"))?;
        let mut picture = data::tim2::read(&tm2, 0).map_err(|e| format!("Icon.tm2: {e}"))?;
        widen(&mut picture.rgba, false);
        let glyphs = icon_glyphs(&inf);
        let used = glyphs.values().fold([1, 1], |m, g| {
            [m[0].max(u32::from(g[2])), m[1].max(u32::from(g[3]))]
        });
        Some((glyphs, crop(picture, used)))
    } else {
        None
    };
    // The overlay's text (FUN_1404f1280 finds it among the loaded ".ctd"
    // files by message range); a page without it uses its own words.
    let text = if extras {
        payload(&format!("{lang}/ctd/ct00100.ctd"))
            .and_then(|b| data::ctd::read(&b).map_err(|e| e.to_string()))
            .inspect_err(|e| eprintln!("Settings menu text unavailable: {e}"))
            .ok()
    } else {
        None
    };
    Ok(Loaded {
        settings,
        initial,
        count,
        pages,
        font,
        font_page,
        sounds,
        icons,
        text,
    })
}

/// FontIcon.inf: u16 width, u16 height, u32 count, 8 bytes, then 16-byte
/// entries (u16 code, u16 x0, y0, x1, y1, 6 bytes) [launcher spec §4].
fn icon_glyphs(inf: &[u8]) -> HashMap<u16, [u16; 4]> {
    let count = inf
        .get(4..8)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) as usize;
    inf.get(16..)
        .unwrap_or(&[])
        .as_chunks::<16>()
        .0
        .iter()
        .take(count)
        .map(|e| {
            let w = |o: usize| u16::from_le_bytes([e[o], e[o + 1]]);
            (w(0), [w(2), w(4), w(6), w(8)])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_language_picks_the_menus_folder() {
        assert_eq!(language_folder(Some("us")), "uk");
        assert_eq!(language_folder(None), "uk");
        assert_eq!(language_folder(Some("FR")), "fr");
        assert_eq!(language_folder(Some("gr")), "gr");
    }

    #[test]
    fn ps2_bytes_widen_alpha_or_everything() {
        let mut a = vec![0x40, 0x80, 0xff, 0x80];
        widen(&mut a, false);
        assert_eq!(a, [0x40, 0x80, 0xff, 0xff]);
        let mut b = vec![0x40, 0x80, 0x10, 0x40];
        widen(&mut b, true);
        assert_eq!(b, [0x80, 0xff, 0x20, 0x80]);
    }

    #[test]
    fn the_logical_screen_fills_the_design_space() {
        assert_eq!(to_design([-480., -270.]), [0., 0.]);
        assert_eq!(to_design([480., 270.]), [paint::W, paint::H]);
    }

    #[test]
    fn icon_entries_are_read_by_code() {
        let mut inf = vec![0u8; 16];
        inf[4] = 2;
        for (code, x) in [(0xe474u16, 449u16), (0xe476, 417)] {
            let mut e = [0u8; 16];
            e[0..2].copy_from_slice(&code.to_le_bytes());
            e[2..4].copy_from_slice(&x.to_le_bytes());
            e[4..6].copy_from_slice(&321u16.to_le_bytes());
            e[6..8].copy_from_slice(&(x + 30).to_le_bytes());
            e[8..10].copy_from_slice(&351u16.to_le_bytes());
            inf.extend_from_slice(&e);
        }
        // A third entry past the count is not read.
        inf.extend_from_slice(&[0x29, 0xe1, 1, 0, 1, 0, 2, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
        let g = icon_glyphs(&inf);
        assert_eq!(g.len(), 2);
        assert_eq!(g[&0xe474], [449, 321, 479, 351]);
        assert!(!g.contains_key(&0xe129));
    }

    #[test]
    fn a_page_is_cropped_from_its_corner() {
        let picture = data::tim2::Picture {
            width: 2,
            height: 2,
            rgba: (0..16).collect(),
        };
        let page = crop(picture, [1, 2]);
        assert_eq!(page.size, [1, 2]);
        assert_eq!(page.rgba, [0, 1, 2, 3, 8, 9, 10, 11]);
    }
}
