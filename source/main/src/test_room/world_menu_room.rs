//! The world screens' host side (FUN_1402e4570 → FUN_1402e4b20 → the camp's
//! pause path → FUN_14031a810): a signal from a reaction command or a talk
//! opens the screen over the paused field; when it is gone FUN_1402f5e50
//! raises its answer, which the area's event entries turn into a jump as a
//! gate's signal does.
use super::camp_menu::{ArtSheets, CampRes};
use super::room_area::AreaRes;
use super::room_sound::Audio;
use super::room_state::Game;
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use std::collections::BTreeMap;
use visual::overlay::Ui2dFrame;
use visual::pause_menu::journal::{Curtain, Journal};
use visual::world_menu::{self, Kind, Screen};
use visual::{field_command_menu, hud, menu_screen};

/// save+0x49d8: the screens' NEW bits.
const SEEN: usize = 0x49d8;
/// save+0x3db4: the minigame records, 8 bytes each (FUN_1403e6690).
const RECORDS: usize = 0x3db4;

/// Menu flags a closed screen set (Atlantica's Yes), for `open`'s next run
/// to write to the save: the camp's tick holds no area.
static FLAGS_SET: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());

/// A row screen left for the journal (its Triangle): its signal and the
/// cursor the menu queue keeps (FUN_1402e4ec0), for the screen to come back
/// when the journal closes.
static RESUME: std::sync::Mutex<Option<(i32, usize)>> = std::sync::Mutex::new(None);

/// The journal kind a terminal's Triangle opens (FUN_1402e4930(3)).
const JOURNAL_KIND: u8 = 3;

/// A screen up: its 2LD and its image sheets.
pub struct WorldMenuUp {
    pub menu: std::sync::Arc<menu_screen::Menu2ld>,
    pub sheets: Vec<Option<usize>>,
    pub screen: Screen,
    pub signal: i32,
    /// The world the screen was opened in (DAT_140717008), for the journal.
    pub world: i32,
    /// The screen's frames so far (`tour_keys`).
    pub frames: u64,
}

/// The 2LD, its image sheets and the world bar's texts.
type Loaded = (
    std::sync::Arc<menu_screen::Menu2ld>,
    Vec<Option<usize>>,
    BTreeMap<u16, Vec<u8>>,
);

/// `KH2RW_TOUR_WORLD_MENU=<tick>:<signal hex>`: a world screen opens then.
fn tour_request(tick: u64) -> Option<i32> {
    let v = visual::env::var("KH2RW_TOUR_WORLD_MENU")?;
    let (at, signal) = v.split_once(':')?;
    (at.parse::<u64>().ok()? == tick)
        .then(|| i32::from_str_radix(signal.trim_start_matches("0x"), 16).ok())
        .flatten()
}

#[allow(clippy::too_many_arguments)]
fn load(
    source: &ProbeSource,
    file: &str,
    bar: &str,
    ids: &[u16],
    sys: &[u16],
    art: &mut ArtSheets,
    frame: &mut Ui2dFrame,
    images: &mut Assets<Image>,
) -> Result<Loaded, String> {
    let library = data::path_lookup::Library::open(source).map_err(|e| e.to_string())?;
    let (menu, sheets) = match art.screens.get(file) {
        Some(art) => art.clone(),
        None => {
            let path = format!("file/us/{file}");
            let found = library
                .find(&path)
                .ok_or(format!("{path} is not in the installed packages"))?;
            let mut menu = menu_screen::load(source, found.index, found.ordinal, found.name_hash)
                .map_err(|e| e.to_string())?;
            let mut sheets = Vec::new();
            for k in 0..menu.image_sizes.len() {
                let scale = menu.texture_for(k, k).map(|(_, s)| s);
                let sheet = match (menu.replacements.get_mut(k).and_then(Option::take), scale) {
                    (Some(t), Some(scale)) => Some(frame.add_sheet(images, t.rgba, t.size, scale)),
                    _ => None,
                };
                sheets.push(sheet);
            }
            let read = (std::sync::Arc::new(menu), sheets);
            art.screens.insert(file.to_owned(), read.clone());
            read
        }
    };
    let bar_path = format!("msg/us/{bar}.bar");
    let msgs = library
        .find(&bar_path)
        .ok_or(format!("{bar_path} is not in the installed packages"))?;
    // A screen may name lines its world's file does not have: the job
    // board's third description lines (0xb51, 0xb54, 0xb57 in the US
    // tt.bar). [I] Such a line is drawn empty.
    let texts = hud::load_messages_optional(
        source,
        msgs.index,
        msgs.ordinal,
        msgs.name_hash,
        &ids.iter().map(|&i| u32::from(i)).collect::<Vec<_>>(),
    )
    .map_err(|e| e.to_string())?
    .into_iter()
    .map(Option::unwrap_or_default)
    .collect::<Vec<_>>();
    let mut texts: BTreeMap<u16, Vec<u8>> = ids.iter().copied().zip(texts).collect();
    // sys.bar texts (FUN_1403ad9a0 with the high bit set) under their full
    // ids.
    if !sys.is_empty() {
        let found = library
            .find("msg/us/sys.bar")
            .ok_or("msg/us/sys.bar is not in the installed packages")?;
        let got = hud::load_messages_optional(
            source,
            found.index,
            found.ordinal,
            found.name_hash,
            &sys.iter().map(|&i| u32::from(i)).collect::<Vec<_>>(),
        )
        .map_err(|e| e.to_string())?;
        for (&id, t) in sys.iter().zip(got) {
            texts.insert(id, t.unwrap_or_default());
        }
    }
    Ok((menu, sheets, texts))
}

/// `KH2RW_TOUR_RECORDS=<index>:<state>:<value>,...`: minigame records the
/// screen and the journal it opens see, for a tour with no save behind them.
fn tour_records(records: &mut [(u8, u32)]) {
    let Some(v) = visual::env::var("KH2RW_TOUR_RECORDS") else {
        return;
    };
    for r in v.split(',') {
        let mut p = r.split(':').map(|x| x.trim().parse::<u32>().ok());
        if let (Some(Some(i)), Some(Some(st)), Some(Some(val))) = (p.next(), p.next(), p.next())
            && let Some(slot) = records.get_mut(i as usize)
        {
            *slot = (st as u8, val);
        }
    }
}

/// The row screen for a name; the job board follows the area.
pub(super) fn row_spec(name: &str, area: Option<&AreaRes>) -> Option<&'static world_menu::Spec> {
    if name == "tt_pt" {
        return Some(world_menu::job_board(area.map_or(6, |a| a.current.area)));
    }
    world_menu::spec(name)
}

/// FUN_1402e4570 with a screen built: opens it when no menu is up.
#[allow(clippy::too_many_arguments)]
pub fn open(
    camp: Option<ResMut<CampRes>>,
    mut game: ResMut<Game>,
    mut area: Option<ResMut<AreaRes>>,
    mut audio: ResMut<Audio>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    if let Some(a) = area.as_mut()
        && let Ok(mut set) = FLAGS_SET.lock()
        && !set.is_empty()
    {
        for f in set.drain(..) {
            a.source.progress_mut().set_menu_flag(f.into());
        }
    }
    let Some(mut c) = camp else { return };
    let c = &mut *c;
    if let Some(signal) = tour_request(game.tick) {
        game.world_signals.world_menu_wanted = Some(signal);
    }
    let Some(signal) = game.world_signals.world_menu_wanted else {
        return;
    };
    // FUN_1401515c0: nothing opens over another menu. Back from the
    // journal, the screen opens under the lifting curtain (FUN_14030ff30's
    // menu-queue branch).
    let resuming = RESUME
        .lock()
        .is_ok_and(|r| r.is_some_and(|(s, _)| s == signal));
    let only_curtain =
        c.open.is_none() && c.shop.is_none() && c.world_menu.is_none() && c.journal.is_none();
    if c.menu_up() && !(resuming && only_curtain) {
        return;
    }
    game.world_signals.world_menu_wanted = None;
    let Some(kind) = world_menu::for_signal(signal) else {
        return;
    };
    let Some(source) = c.picture_source.clone() else {
        return;
    };
    let progress = area.as_deref().map(|a| a.source.progress());
    let mut state = world_menu::State {
        menu_flags: (0..0xe0)
            .map(|f| progress.is_some_and(|p| p.world.menu_flag(f)))
            .collect(),
        story_flags: [0x4040u32, 0x4042, 0x4043, 0x4049, world_menu::SHOW_ALL]
            .into_iter()
            .filter(|&f| progress.is_some_and(|p| p.test(f)))
            .collect(),
        ..Default::default()
    };
    // `KH2RW_TOUR_MENU_FLAGS=<hex>,...`: menu flags the screen sees set, for a
    // tour that opens it without the story behind it.
    if let Some(v) = visual::env::var("KH2RW_TOUR_MENU_FLAGS") {
        for f in v.split(',') {
            if let Ok(f) = usize::from_str_radix(f.trim().trim_start_matches("0x"), 16)
                && let Some(m) = state.menu_flags.get_mut(f)
            {
                *m = true;
            }
        }
    }
    for (k, b) in state.seen.iter_mut().enumerate() {
        *b = game.save.base.u8_at(SEEN + k);
    }
    if resuming && let Ok(mut r) = RESUME.lock() {
        state.resume_cursor = r.take().map(|(_, cursor)| cursor);
    }
    state.records = (0..16)
        .map(|i| {
            let at = RECORDS + 8 * i;
            (game.save.base.u8_at(at), game.save.base.u32_at(at + 4))
        })
        .collect();
    tour_records(&mut state.records);
    let (file, bar, ids, sys) = match kind {
        Kind::Rows(name) => {
            let Some(spec) = row_spec(name, area.as_deref()) else {
                return;
            };
            (
                spec.file,
                spec.bar,
                world_menu::messages(spec),
                world_menu::sys_messages(spec),
            )
        }
        Kind::Ship => ("ca_na.2ld", "ca", world_menu::ship_messages(), Vec::new()),
        Kind::Pages => ("al_ca.2ld", "al", world_menu::pages_messages(), Vec::new()),
        Kind::Wonders => (
            "tt_my.2ld",
            "tt",
            world_menu::wonders_messages(),
            Vec::new(),
        ),
    };
    let world = area.as_deref().map_or(2, |a| i32::from(a.current.world));
    let loaded = load(
        &source,
        file,
        bar,
        &ids,
        &sys,
        &mut c.art_sheets,
        &mut frame,
        &mut images,
    );
    let (menu, sheets, texts) = match loaded {
        Ok(v) => v,
        Err(e) => {
            game.event(serde_json::json!({"event":"world_menu_refused","signal":signal,"error":e}));
            return;
        }
    };
    let (screen, sounds) = match kind {
        Kind::Rows(name) => {
            let spec = row_spec(name, area.as_deref()).expect("spec");
            let (m, s) = world_menu::RowMenu::open(&menu.layout, spec, state, texts);
            (Screen::Rows(Box::new(m)), s)
        }
        Kind::Ship => {
            let (m, s) = world_menu::ShipMenu::open(&menu.layout, state, texts);
            (Screen::Ship(Box::new(m)), s)
        }
        Kind::Pages => {
            let (m, s) = world_menu::PagesMenu::open(&menu.layout, state, texts);
            (Screen::Pages(Box::new(m)), s)
        }
        Kind::Wonders => {
            let (m, s) = world_menu::WondersMenu::open(&menu.layout, state, texts);
            (Screen::Wonders(Box::new(m)), s)
        }
    };
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"world_menu_open","tick":tick,"signal":signal,"file":file,
            "resumed":resuming}),
    );
    play(&mut audio, &mut game, &sounds);
    c.world_menu = Some(WorldMenuUp {
        menu,
        sheets,
        screen,
        signal,
        world,
        frames: 0,
    });
}

/// The journal a screen opened has closed: the screen is wanted again
/// (FUN_14030ff30 on the menu queue's return). False when no screen left
/// for it.
pub fn journal_closed(game: &mut Game) -> bool {
    let Some((signal, _)) = RESUME.lock().ok().and_then(|r| *r) else {
        return false;
    };
    game.world_signals.world_menu_wanted = Some(signal);
    true
}

/// A row screen's Triangle (FUN_14030ecd0's -6): the curtain comes down
/// over the screen (FUN_14031adc0); once it holds black the screen's
/// sprites go (FUN_14030fad0) and the journal opens as kind 3 on its
/// Minigames page.
fn to_journal(c: &mut CampRes, game: &mut Game, audio: &mut Audio, cursor: usize) {
    let tick = game.tick;
    let Some(j) = c.journal_source.as_ref() else {
        if let Some(up) = c.world_menu.as_mut() {
            up.screen.journal_refused();
        }
        game.event(serde_json::json!({"event":"world_menu_journal_refused","tick":tick}));
        return;
    };
    match &c.curtain {
        None => {
            c.curtain = Some(Curtain::cover(&j.curtain.layout));
            return;
        }
        Some(cur) if !cur.covered() => return,
        Some(_) => {}
    }
    let Some(up) = c.world_menu.take() else {
        return;
    };
    for (k, &b) in up.screen.state().seen.iter().enumerate() {
        game.save.base.set_u8(SEEN + k, b);
    }
    if let Ok(mut r) = RESUME.lock() {
        *r = Some((up.signal, cursor));
    }
    let j = c.journal_source.as_ref().expect("journal source");
    let mut data = super::camp_menu::journal_data(c, j, JOURNAL_KIND, up.world, game.tours.journal);
    if visual::env::var("KH2RW_TOUR_RECORDS").is_some() && data.minigame_records.len() < 16 {
        data.minigame_records.resize(16, (0, 0));
    }
    tour_records(&mut data.minigame_records);
    let (opened, sounds) = Journal::open(&j.book.layout, data);
    game.event(serde_json::json!({"event":"journal_open","tick":tick,
        "kind":JOURNAL_KIND,"state":opened.state,"from_signal":up.signal,"cursor":cursor}));
    c.journal = Some(opened);
    play(audio, game, &sounds);
}

fn play(audio: &mut Audio, game: &mut Game, sounds: &[u32]) {
    let tick = game.tick;
    for &n in sounds {
        game.event(serde_json::json!({"event":"sound","tick":tick,"id":n,"cause":"world_menu"}));
        let Audio { output, banks, .. } = audio;
        if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, n, r.volume, 1.);
            }
        }
    }
}

/// `KH2RW_TOUR_WORLD_MENU_KEYS=<frame>:<bits>,...` [Tour aid]: presses on
/// the screen's own frames (0 as it opens), for an unattended run to choose
/// a row (a terminal's world screen on a story step).
fn tour_keys(frame: u64) -> u64 {
    let Some(v) = visual::env::var("KH2RW_TOUR_WORLD_MENU_KEYS") else {
        return 0;
    };
    v.split(',')
        .filter_map(|k| {
            let (at, bits) = k.split_once(':')?;
            (at.parse::<u64>().ok()? == frame).then(|| bits.parse::<u64>().ok())?
        })
        .fold(0, |acc, b| acc | b)
}

/// [Test aid] The story drive on a world screen, every 30 frames from
/// frame 60 unless the tour's own keys choose. On the screen it opened for
/// a step's signal it chooses the row that answers with that signal and
/// says Yes (`RowMenu::press_toward`). It backs out of any other with
/// Cancel (0x8): a talk to Port Royal's helmsman opens the sailing screen
/// (`ca_na`, signal 118) and held the chain there.
fn drive_keys(screen: &mut world_menu::Screen, frame: u64) -> u64 {
    let on = super::story_drive::enabled()
        && visual::env::var("KH2RW_TOUR_WORLD_MENU_KEYS").is_none()
        && frame >= 60
        && frame.is_multiple_of(30);
    if !on {
        return 0;
    }
    super::story_drive::row()
        .and_then(|answer| screen.rows_mut()?.press_toward(answer))
        .unwrap_or(0x8)
}

/// The screen's frame while it's up. Returns true while it holds the pad.
pub fn tick(c: &mut CampRes, game: &mut Game, audio: &mut Audio) -> bool {
    let Some(up) = c.world_menu.as_mut() else {
        return false;
    };
    // Under the curtain (to the journal, or lifting on the way back) the
    // list takes no press (DAT_140beef98).
    let (pressed, repeat) = if c.curtain.is_some() {
        (0, 0)
    } else {
        let tour = tour_keys(up.frames) | drive_keys(&mut up.screen, up.frames);
        (c.pad.pressed | tour, c.pad.repeat | tour)
    };
    up.frames += 1;
    let sounds = up.screen.frame(&up.menu.layout, pressed, repeat);
    // The field is paused: the screen's frame keeps the clock (as the shop's).
    super::other_players::count_held_tick(game);
    play(audio, game, &sounds);
    // The camp's tick, which runs the curtain, stops here while a screen is up.
    if let (Some(cur), Some(j)) = (c.curtain.as_mut(), c.journal_source.as_ref()) {
        cur.update(&j.curtain.layout);
        if cur.dead {
            c.curtain = None;
        }
    }
    if let Some(cursor) = up.screen.journal_wanted() {
        to_journal(c, game, audio, cursor);
        return true;
    }
    if up.screen.done() {
        let Some(up) = c.world_menu.take() else {
            return false;
        };
        let state = up.screen.state();
        for (k, &b) in state.seen.iter().enumerate() {
            game.save.base.set_u8(SEEN + k, b);
        }
        if let Ok(mut set) = FLAGS_SET.lock() {
            set.extend(&state.flags_set);
        }
        // FUN_1402f5e50: the answer is raised once the screen is gone.
        let answer = state.answer;
        if answer != 0 {
            game.world_signals.answer_signal = Some(answer);
        }
        game.world_signals.answer_jump = state.jump;
        // FUN_1403e68f0 after the cup's jump: the world work's score (+4),
        // best combo (+0xc) and +0x14..+0x1b start again, and reset kind
        // 0xc heals the party and ends a form (FUN_1403a5650). The kill
        // count (+0x10) is left as it was.
        if state.jump.is_some() {
            if let Ok(mut t) = super::enemy_script::fighters_teamwork().lock() {
                for word in [1, 3, 5, 6] {
                    t.world_work[word] = 0;
                }
            }
            super::area_reset::apply(game, 0xc);
        }
        let tick = game.tick;
        game.event(serde_json::json!({"event":"world_menu_close","tick":tick,
            "signal":up.signal,"answer":answer,"jump":state.jump,"flags_set":state.flags_set}));
    }
    true
}

pub fn present(c: &CampRes, frame: &mut Ui2dFrame, font: &field_command_menu::Font) {
    let Some(up) = c.world_menu.as_ref() else {
        return;
    };
    for (sheet, quads) in up.screen.draw(&up.menu.layout, font) {
        let slot = match sheet {
            world_menu::Sheet::Image(k) => up.sheets.get(k).copied().flatten(),
            world_menu::Sheet::Font => Some(c.font_sheet),
            world_menu::Sheet::Icon => Some(c.icon_sheet),
            world_menu::Sheet::Model => c.journal_sheets.model,
        };
        if let Some(slot) = slot {
            frame.draws.push((slot, quads));
        }
    }
}
