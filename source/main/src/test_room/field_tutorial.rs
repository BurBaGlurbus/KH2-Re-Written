//! Tutorial windows during play (field-tutorial research).
//!
//! The callers are an area's ARD world scripts named `tutorial-*` (BAR type
//! 3), run from their UNIT_MAIN (trigger 3) as the area starts [I: how the
//! area starts them was not traced; the rewrite starts every `tutorial-*`
//! script of the area's ARD once on entry]. Each checks its save flag
//! (0:59), opens the window with native 1:296 (FUN_1404316e0) and sets the
//! flag (0:57), so a seen tutorial is skipped by the script itself. The
//! flags are the save's u32 words at 0x2400 (DAT_1409abcb0).
//!
//! 1:296 makes a YS::WINDOW_SYSTEM_TUTORIAL (FUN_1403bb600) inside a
//! WINDOW_OBJ2D at sprite priority 25000: the message (`id & 0x7fff` in the
//! world's table, then sys.bar, FUN_1403ad9a0) in the window box type 4 with
//! 03system `ftst` colour 6. It pages on decide or cancel (trigger & 0x40c)
//! with se000 #24 and closes itself after the last page. While it exists
//! native 1:301 reports true (DAT_142a16328): scripts that poll it wait,
//! and eh18's waits between its two tutorials. The exe does not queue
//! windows; a second open replaces the first. The field keeps running, but
//! the play clock stands still (the ctor sets DAT_140abb854 bit 3, which
//! FUN_1401570f0 checks) and Start opens the bare pause definition 0xc the
//! ctor pushes (FUN_1403ad610(0xc), see `tutorial_pause`).
//!
//! The text's button icons (code 0x09) are drawn from the font image's
//! `icon` plane, resolved for the device used last (FUN_1403af9e0 /
//! FUN_1403af840).
use super::camp_menu::CampRes;
use super::room_area::AreaRes;
use super::room_state::Game;
use super::{enemy_gallery, enemy_script};
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use std::sync::Arc;
use visual::dialogue::TalkWindow;

/// DAT_1409abcb0 − the save structure's base: the flag words 0:57 / 0:59
/// address by `flag >> 5`.
pub const SAVE_FLAGS: usize = 0x2400;
/// [I] The words kept: the shipped tutorials use flags 33..43, and the
/// puzzle words start at 0x24a0.
const SAVE_FLAG_WORDS: usize = 8;
/// FUN_1403bb2d0's colour id for the tutorial windows (`ftst` 6).
const COLOUR_ID: u32 = 6;
/// FUN_1403bb270's: YS::WINDOW_BALLOON asks FUN_1403bb2d0 for colour 5.
const BALLOON_COLOUR_ID: u32 = 5;
/// sys.bar's message for an id no table has (FUN_1403ad9a0).
const MISSING: u32 = 0xadc;
/// FUN_1403bc150 / FUN_1403bc170, every YS window's vt+0x38 (its close:
/// state 4): FUN_1403aabe0(0x22, the window's message, +0xb0). Missions
/// wait for it (TT07_MS101 ends when tutorial 0x3d7d closes).
pub const WINDOW_CLOSED: i32 = 0x22;

/// The window's art for one world: the window SEQD and box image, the
/// event font, the text colour and palette, and the messages.
pub struct Art {
    pub sheet: visual::hud::Sheet,
    pub font: visual::hud::SystemFont,
    /// The font image's `icon` plane (code 0x09).
    pub icons: Option<visual::hud::SystemFont>,
    colour: u32,
    balloon_colour: u32,
    palette: visual::dialogue::Palette,
    world_table: Option<(&'static str, usize, [u8; 16])>,
    sys_table: Option<(&'static str, usize, [u8; 16])>,
}

impl Art {
    fn load(source: &ProbeSource, world: u8) -> Result<Self, String> {
        let library = data::path_lookup::Library::open(source).map_err(|e| e.to_string())?;
        let locate = |name: &str| {
            library
                .find(name)
                .map(|f| (f.index, f.ordinal, f.name_hash))
        };
        let code = crate::area::world_code(world).ok_or("world without a code")?;
        let messages = locate(&format!("msg/us/{code}.bar"));
        let sys_table = locate("msg/us/sys.bar");
        let info = locate("msg/us/fontinfo.bar").ok_or("fontinfo.bar absent")?;
        let image = locate("msg/us/fontimage.bar").ok_or("fontimage.bar absent")?;
        let sheet = visual::hud::load_window_sheet(
            source,
            info,
            messages.or(sys_table).ok_or("no message archive")?,
        )
        .map_err(|e| e.to_string())?;
        // Both planes from one read of the font archives.
        let mut fonts =
            visual::hud::load_fonts(source, image, info, &[b"evt\0", b"icon"]).into_iter();
        let font = fonts
            .next()
            .expect("two planes asked for")
            .map_err(|e| e.to_string())?;
        let icons = fonts.next().and_then(Result::ok);
        let mut library = library;
        let system = library.read("03system.bin").map_err(|e| e.to_string())?;
        let colour =
            visual::hud::ftst_colour(&system, COLOUR_ID, world as usize).unwrap_or(0x80f0_f0f0);
        let balloon_colour =
            visual::hud::ftst_colour(&system, BALLOON_COLOUR_ID, world as usize).unwrap_or(colour);
        let palette =
            visual::hud::ftst_palette(&system, world as usize).unwrap_or_else(|_| Arc::from([]));
        Ok(Self {
            sheet,
            font,
            icons,
            colour,
            balloon_colour,
            palette,
            world_table: messages,
            sys_table,
        })
    }

    /// FUN_1403ad9a0.
    fn message(&self, source: &ProbeSource, id: u32) -> Vec<u8> {
        let find = |table: Option<(&'static str, usize, [u8; 16])>, id: u32| {
            let (i, o, h) = table?;
            visual::hud::load_messages_optional(source, i, o, h, &[id & 0x7fff])
                .ok()?
                .into_iter()
                .next()?
        };
        find(self.world_table, id)
            .or_else(|| find(self.sys_table, id))
            .or_else(|| find(self.sys_table, MISSING))
            .unwrap_or_default()
    }
}

/// The area's tutorial scripts, the window up and its art.
#[derive(Resource, Default)]
pub struct FieldTutorial {
    area: Option<(u8, u8)>,
    scripts: Vec<(String, enemy_script::ScriptBrain)>,
    art: Option<(u8, Arc<Art>)>,
    /// The window, its art and its message.
    window: Option<(TalkWindow, Arc<Art>, u32)>,
    /// The scripts' message balloons (1:32 / 1:33) by handle, with their
    /// messages.
    balloons: Vec<(u32, TalkWindow, Arc<Art>, u32)>,
}

impl FieldTutorial {
    /// The window and its art, for the HUD's draw.
    pub fn window(&self) -> Option<(&TalkWindow, &Art)> {
        self.window.as_ref().map(|(w, a, _)| (w, a.as_ref()))
    }

    /// The scripts' balloons, for the HUD's draw.
    pub fn balloons(&self) -> impl Iterator<Item = (&TalkWindow, &Art)> {
        self.balloons.iter().map(|(_, w, a, _)| (w, a.as_ref()))
    }

    /// The area's window art, loaded once per world.
    fn art_for(&mut self, source: &ProbeSource, world: u8) -> Option<Arc<Art>> {
        match &self.art {
            Some((w, a)) if *w == world => Some(a.clone()),
            _ => match Art::load(source, world) {
                Ok(a) => {
                    let a = Arc::new(a);
                    self.art = Some((world, a.clone()));
                    Some(a)
                }
                Err(e) => {
                    eprintln!("Message window art unavailable: {e}");
                    None
                }
            },
        }
    }

    /// Native 1:301's answer (DAT_142a16328).
    pub fn open(&self) -> bool {
        self.window.is_some()
    }
}

/// An ARD's `tutorial-*` world scripts: (program name, payload).
pub fn tutorial_scripts(ard: &[u8]) -> Vec<(String, Vec<u8>)> {
    let Ok(table) = data::bar::read_bar(ard) else {
        return Vec::new();
    };
    table
        .entries
        .iter()
        .filter(|e| e.entry_type == 3)
        .filter_map(|e| ard.get(e.offset as usize..e.offset as usize + e.size as usize))
        .filter(|p| p.starts_with(b"tutorial-"))
        .map(|p| {
            let end = p.iter().position(|&b| b == 0).unwrap_or(p.len()).min(32);
            (String::from_utf8_lossy(&p[..end]).into_owned(), p.to_vec())
        })
        .collect()
}

fn read_flags(game: &Game) -> Vec<u32> {
    let d = &game.save.base;
    if d.bytes().len() < SAVE_FLAGS + SAVE_FLAG_WORDS * 4 {
        return vec![0; SAVE_FLAG_WORDS];
    }
    (0..SAVE_FLAG_WORDS)
        .map(|i| d.u32_at(SAVE_FLAGS + i * 4))
        .collect()
}

fn write_flags(game: &mut Game, flags: &[u32]) {
    let d = &mut game.save.base;
    if d.bytes().len() < SAVE_FLAGS + SAVE_FLAG_WORDS * 4 {
        return;
    }
    for (i, &w) in flags.iter().take(SAVE_FLAG_WORDS).enumerate() {
        d.set_u32(SAVE_FLAGS + i * 4, w);
    }
}

/// Each field tick: a new area starts its tutorial scripts; the scripts
/// run with 1:301 answered; a 1:296 opens the window; the window pages on
/// decide or cancel and goes when closed.
pub fn tick(
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    tutorial: Option<ResMut<FieldTutorial>>,
    camp: Option<Res<CampRes>>,
    mut commands: Commands,
) {
    let Some(mut t) = tutorial else {
        commands.insert_resource(FieldTutorial::default());
        return;
    };
    let tick = game.tick;
    if let Some(a) = area.as_ref() {
        let key = (a.current.world, a.current.area);
        if t.area != Some(key) {
            t.area = Some(key);
            t.scripts.clear();
            let ard = crate::area::world_code(key.0).and_then(|code| {
                let mut library = data::path_lookup::Library::open(&gallery.source).ok()?;
                library
                    .read(&format!("ard/us/{code}{:02}.ard", key.1))
                    .or_else(|_| library.read(&format!("ard/{code}{:02}.ard", key.1)))
                    .ok()
            });
            for (name, payload) in ard.as_deref().map(tutorial_scripts).unwrap_or_default() {
                match enemy_script::ScriptBrain::mission(payload) {
                    Ok(brain) => {
                        game.event(serde_json::json!({"event":"tutorial_script","tick":tick,
                            "world":key.0,"area":key.1,"program":name}));
                        t.scripts.push((name, brain));
                    }
                    Err(e) => eprintln!("{name}: {e}"),
                }
            }
        }
    }
    // The scripts run with the save's flags and 1:301's answer.
    let open = t.open();
    // The mission script's 1:296 calls (boss::mission_tick) come first.
    let mut asked = std::mem::take(&mut game.world_signals.tutorials);
    if !t.scripts.is_empty() {
        let mut rng = game
            .enemy
            .as_mut()
            .map_or_else(Default::default, |e| std::mem::take(&mut e.rng));
        let player = game.sora.player.position;
        let mut flags = read_flags(&game);
        for (_, brain) in &mut t.scripts {
            brain.facts.tutorial_open = open;
            *brain.save_flags_mut() = flags.clone();
            brain.mission_tick(&game.world, player, &mut rng);
            flags.clone_from(brain.save_flags_mut());
            asked.append(&mut brain.tutorials);
        }
        if let Some(e) = game.enemy.as_mut() {
            e.rng = rng;
        }
        write_flags(&mut game, &flags);
    }
    // FUN_1404316e0: the window (a second replaces the first).
    if let Some(&id) = asked.last()
        && let Some((world, _)) = t.area
    {
        let art = t.art_for(&gallery.source, world);
        if let Some(art) = art {
            let text = art.message(&gallery.source, id);
            let w = TalkWindow::tutorial(
                &art.sheet.sequence,
                text,
                art.colour,
                &art.font.widths,
                true,
            )
            .with_palette(art.palette.clone());
            t.window = Some((w, art, id));
            game.event(serde_json::json!({"event":"tutorial_open","tick":tick,"message":id}));
        }
    }
    // The scripts' balloons (1:32 FUN_14042e5c0 -> YS::WINDOW_BALLOON,
    // FUN_1403bb270: the message from the world's table, then sys.bar, in
    // the balloon at the top (0x100, 0x30), `ftst` colour 5; 1:33 closes it
    // by its handle, vt+0x38). [I] They page on decide like the tutorial's
    // window; a read balloon waits for its close.
    if let Some((at, id, close)) = tour_balloon() {
        if tick == at {
            game.world_signals.balloons.push((TOUR_BALLOON, Some(id)));
            game.world_signals.balloon_states.push((TOUR_BALLOON, 0));
        }
        if close == Some(tick) {
            game.world_signals.balloons.push((TOUR_BALLOON, None));
        }
    }
    for (handle, message) in std::mem::take(&mut game.world_signals.balloons) {
        match message {
            Some(id) => {
                let world = t.area.map(|a| a.0);
                if let Some(art) = world.and_then(|w| t.art_for(&gallery.source, w)) {
                    let text = art.message(&gallery.source, id);
                    let w = TalkWindow::balloon(
                        &art.sheet.sequence,
                        text,
                        art.balloon_colour,
                        &art.font.widths,
                    )
                    .with_palette(art.palette.clone());
                    t.balloons.retain(|(h, ..)| *h != handle);
                    let size = w.size();
                    t.balloons.push((handle, w, art, id));
                    game.event(serde_json::json!({"event":"balloon_open","tick":tick,
                        "message":id,"handle":handle,"size":size}));
                }
            }
            None => {
                for (h, w, _, message) in &mut t.balloons {
                    if *h == handle {
                        let before = w.state;
                        w.dismiss();
                        if before < 4 && w.state >= 4 {
                            game.world_signals
                                .mission_signals
                                .push((WINDOW_CLOSED, *message as i32));
                        }
                    }
                }
                game.event(serde_json::json!({"event":"balloon_close","tick":tick,
                    "handle":handle}));
            }
        }
    }
    {
        let waiting = t.balloons.iter().any(|(_, w, _, _)| w.state == 2);
        let advance = waiting
            && (std::mem::take(&mut game.input_queues.advance_queued)
                || (game.unattended.autoplay.is_some() && tick.is_multiple_of(120)));
        let mut sounds = Vec::new();
        for (_, w, _, message) in &mut t.balloons {
            let read = advance && w.state == 2;
            let before = w.state;
            sounds.extend(w.step(read));
            if before < 4 && w.state >= 4 {
                game.world_signals
                    .mission_signals
                    .push((WINDOW_CLOSED, *message as i32));
            }
        }
        for s in sounds {
            game.sound_requests.sound_queue.push((s, "balloon_window"));
        }
        t.balloons.retain(|(_, w, _, _)| !w.deleted());
        game.world_signals.balloon_states = t
            .balloons
            .iter()
            .map(|(h, w, _, _)| (*h, w.state))
            .collect();
    }
    // FUN_1401570f0: the play clock stands still while the window exists.
    if t.window.is_some() {
        game.save.clock_held += 1;
    }
    // FUN_1403af840: the prompts follow the device used last (the camp's
    // glyph set: 0 the keyboard, 1..3 a pad's family).
    let pad = camp.as_ref().map_or(1, |c| c.glyph.min(3) as u8);
    // FUN_1403bce30: decide or cancel pages on (and closes after the last).
    let waiting = t.window.as_ref().is_some_and(|(w, _, _)| w.state == 2);
    let advance = waiting
        && (std::mem::take(&mut game.input_queues.advance_queued)
            || (game.unattended.autoplay.is_some() && tick.is_multiple_of(120)));
    if let Some((w, _, message)) = t.window.as_mut() {
        w.set_pad(pad);
        let before = w.state;
        for s in w.step(advance) {
            game.sound_requests.sound_queue.push((s, "tutorial_window"));
        }
        // FUN_1403bcb90 -> vt+0x38 (FUN_1403bc170) after the last page.
        if before < 4 && w.state >= 4 {
            let message = *message;
            game.world_signals
                .mission_signals
                .push((WINDOW_CLOSED, message as i32));
            game.event(serde_json::json!({"event":"tutorial_closing","tick":tick,
                "message":message}));
        }
        if w.deleted() {
            t.window = None;
            game.event(serde_json::json!({"event":"tutorial_close","tick":tick}));
        }
    }
    game.world_signals.tutorial_open = t.open();
}

/// The handle the tour aid's balloon uses (outside the scripts' range).
const TOUR_BALLOON: u32 = 0xffff_0001;

/// `KH2RW_TOUR_BALLOON=<tick>,<message>[,<close tick>]` [Tour aid]: opens a
/// script balloon (1:32's window) with that message on that tick, and closes
/// it (1:33) on the third, so a run shows the window without a script that
/// reaches its call.
fn tour_balloon() -> Option<(u64, u32, Option<u64>)> {
    let v = visual::env::var("KH2RW_TOUR_BALLOON")?;
    let mut parts = v.split(',').map(str::trim);
    let at = parts.next()?.parse().ok()?;
    let id = parts.next()?.parse().ok()?;
    let close = parts.next().and_then(|c| c.parse().ok());
    Some((at, id, close))
}
