//! [Rewrite] The field's side of what host API 1.15 gave code mods: the
//! game's talk window and choice rows with a mod's own text, lines on the
//! information bar and in the "Obtained" window, Triangle prompts on
//! points a mod places, enemy-side attack volumes (struck in
//! `room_enemy::combat_tick`) and cutscenes played from code. `mod_hooks`
//! hands each mod's asks over (`ModUi::take`); the field's own systems
//! carry them out where they do the game's (`field_npcs::talk_tick`,
//! `room_hud`, `reaction_command`), and each mod is told the outcome
//! alone (`mods::code::tell`).
//! [rewrite design: the original has no mods]

use super::camp_menu::CampRes;
use super::field_npcs::Talk;
use super::room_area::AreaRes;
use super::room_state::Game;
use super::second_deck::mod_text;
use super::{game_save, story_events};
use crate::mods::code;
use bevy::prelude::*;
use code_mods::frame::{self as f, can, event};
use save::slots::field;
use std::collections::HashMap;
use visual::dialogue::TalkWindow;

/// Owner keys of the mods' prompts in the reaction search
/// (`reaction_command`): this, plus a number kept for each prompt while
/// it stands.
pub const MOD_POINT: u32 = 0xffff_1000;
const MOD_POINTS: u32 = 0x1000;

/// A mod's Triangle prompt as it stands this tick.
pub struct Placed {
    pub slot: usize,
    pub key: u32,
    pub owner: u32,
    /// The label in the game's text encoding.
    pub label: Vec<u8>,
    pub centre: Vec3,
    pub radius: f32,
    pub height: f32,
}

/// A mod's talk window while it is up.
pub struct ModWindow {
    pub slot: usize,
    pub id: u32,
    pub window: TalkWindow,
    /// The choice row decided, when the window has rows.
    answer: Option<i32>,
    /// The mod closed it (`talk_close`).
    drop: bool,
}

#[derive(Default)]
pub struct ModUi {
    /// The room's first mod tick has run.
    started: bool,
    /// The field HUD's information bar is there to show a line
    /// (`room_hud`, last tick).
    pub bar: bool,
    pub talk_asks: Vec<(usize, f::TalkAsk)>,
    pub talk_closes: Vec<usize>,
    pub infos: Vec<(usize, f::InfoAsk)>,
    /// The mod's line the information bar shows: slot, number, bytes.
    pub info_shown: Option<(usize, u32, Vec<u8>)>,
    pub prompts: Vec<Placed>,
    /// Each standing prompt's owner key, by (slot, key).
    owners: HashMap<(usize, u32), u32>,
    next_owner: u32,
    /// Enemy-side volumes of this tick (`room_enemy::combat_tick`).
    pub enemy_attacks: Vec<(usize, f::EnemyAttack)>,
    /// The cutscene asked for this tick.
    pub cutscene: Option<(usize, f::CutsceneAsk)>,
    /// Cutscene asks that cannot start, told once the mods' tick is over
    /// (the mods' runtime is held while `take` runs): slot, number, scene.
    refused: Vec<(usize, u32, code::SceneName)>,
    /// What the mods ask of Sora and the battle (host API 1.16).
    pub acts: super::mod_acts::ModActs,
    /// What the mods ask of the game's progress (host API 1.17).
    pub progress: super::mod_progress::ModProgress,
    /// What the mods hold in the room (host API 1.18).
    pub room: super::mod_room::ModRoom,
    /// The mods' effects, shakes and map marks (host API 1.19).
    pub fx: super::mod_fx::ModFx,
    /// The mods' entries in the camp menu and the page open (host API
    /// 1.20).
    pub camp: ModCamp,
}

/// Host API 1.20 (`camp_entry`, `camp_page_state`, `camp_page_close`):
/// the mods' entries on the camp menu's top level, and the mod whose page
/// is open over it. While a page is open the camp gets no presses: the
/// mod draws its page on the top layer and reads the actions itself.
#[derive(Default)]
pub struct ModCamp {
    /// This tick's entries while the mods run; `entries` the last whole
    /// tick's: each its mod, label and help line.
    next: Vec<(usize, String, String)>,
    entries: Vec<(usize, String, String)>,
    /// The mods of the entries the open camp shows, in their order.
    shown: Vec<usize>,
    open: Option<usize>,
    /// Opened (true) or closed since the mods were last told.
    told: Vec<(usize, bool)>,
}

/// The most mods' entries the camp menu shows.
pub const CAMP_ENTRIES: usize = 4;

impl ModCamp {
    fn take(&mut self, slot: usize, r: &mut f::Requests) {
        if let Some((label, help)) = &r.camp_entry {
            self.next.push((slot, label.clone(), help.clone()));
        }
        if std::mem::take(&mut r.camp_close) && self.open == Some(slot) {
            self.close();
        }
    }

    /// The mods' tick is over; `dropped` are the mods that stopped.
    pub fn end(&mut self, dropped: &[usize]) {
        self.entries = std::mem::take(&mut self.next);
        if self.open.is_some_and(|s| dropped.contains(&s)) {
            self.close();
        }
    }

    /// The entries for a camp that opens now (label and help, in the
    /// mods' order); what it shows is remembered for `pick`.
    pub fn opening(&mut self) -> Vec<(String, String)> {
        self.shown.clear();
        let mut out = Vec::new();
        for (slot, label, help) in self.entries.iter().take(CAMP_ENTRIES) {
            self.shown.push(*slot);
            out.push((label.clone(), help.clone()));
        }
        out
    }

    /// The player decided the entry at `index` of `opening`'s list.
    pub fn pick(&mut self, index: usize) {
        if let Some(&slot) = self.shown.get(index) {
            self.open = Some(slot);
            self.told.push((slot, true));
        }
    }

    /// The open page is over (the mod closed it, the mod stopped, or the
    /// camp went away).
    pub fn close(&mut self) {
        if let Some(slot) = self.open.take() {
            self.told.push((slot, false));
        }
    }

    /// The mod whose page is open.
    pub fn open(&self) -> Option<usize> {
        self.open
    }

    /// What the mods are to be told (not under the mods' runtime).
    pub fn tell(&mut self) {
        for (slot, opened) in self.told.drain(..) {
            code::tell(slot, event::CAMP_PAGE, i32::from(opened), 0, 0);
        }
    }
}

impl ModUi {
    /// The mods' tick begins. A room's first: the cutscene that played
    /// before it has ended, and a talk window the room before left up is
    /// gone.
    pub fn begin(&mut self) {
        if !std::mem::replace(&mut self.started, true) {
            code::scene_ended();
            code::talk_lost();
        }
        self.prompts.clear();
        self.enemy_attacks.clear();
        self.acts.begin();
        self.progress.begin();
    }

    /// One mod's asks of this tick. `running`: the field runs (no menu,
    /// no area change). Called with the mods' runtime held: nothing here
    /// may tell a mod (`mods::code::tell` takes the runtime too).
    pub fn take(&mut self, slot: usize, r: &mut f::Requests, running: bool) {
        self.acts.take(slot, r);
        self.progress.take(slot, r);
        self.room.take(slot, r);
        self.fx.take(slot, r);
        self.camp.take(slot, r);
        if let Some(t) = r.talk.take() {
            self.talk_asks.push((slot, t));
        }
        if std::mem::take(&mut r.talk_close) {
            self.talk_closes.push(slot);
        }
        self.infos
            .extend(std::mem::take(&mut r.infos).into_iter().map(|i| (slot, i)));
        for p in &r.prompts {
            let owner = match self.owners.get(&(slot, p.key)) {
                Some(&o) => o,
                None => {
                    self.next_owner = (self.next_owner + 1) % MOD_POINTS;
                    let o = MOD_POINT + self.next_owner;
                    self.owners.insert((slot, p.key), o);
                    o
                }
            };
            if running {
                self.prompts.push(Placed {
                    slot,
                    key: p.key,
                    owner,
                    label: mod_text(&p.label),
                    centre: Vec3::from_array(p.centre),
                    radius: p.radius,
                    height: if p.height > 0. { p.height } else { p.radius },
                });
            }
        }
        if running {
            self.enemy_attacks
                .extend(r.enemy_attacks.iter().map(|a| (slot, *a)));
        }
        if let Some(ask) = r.cutscene.take() {
            let (id, scene) = scene_of(&ask);
            if running && self.cutscene.is_none() {
                self.cutscene = Some((slot, ask));
            } else {
                self.refused.push((slot, id, scene));
            }
        }
    }

    /// The mods' tick is over: prompts no mod keeps any more give their
    /// owner keys back.
    pub fn end(&mut self, kept: impl Fn(usize, u32) -> bool) {
        self.owners.retain(|&(slot, key), _| kept(slot, key));
        for (slot, id, scene) in self.refused.drain(..) {
            code::scene_refused(slot, id, scene);
        }
    }

    /// The prompt a reaction shape's owner names.
    pub fn prompt(&self, owner: u32) -> Option<&Placed> {
        self.prompts.iter().find(|p| p.owner == owner)
    }
}

/// An ask's number and its scene as the `CUTSCENE` event names them.
fn scene_of(ask: &f::CutsceneAsk) -> (u32, code::SceneName) {
    match ask {
        f::CutsceneAsk::Game {
            id,
            world,
            area,
            event,
        } => (*id, code::SceneName::game(*world, *area, event)),
        f::CutsceneAsk::Made { id, .. } => (*id, code::SceneName::MADE),
    }
}

/// What the room can do for the mods now (`frame::can`), for the mods'
/// snapshot. `talk_art`: the room has the talk window's art; `hud`: the
/// field HUD is up; `scenes`: the room can hand the game to the event
/// player and take it back; `scene`: a talk or an event holds the field.
pub fn can(game: &Game, talk_art: bool, hud: bool, scenes: bool, running: bool, scene: i32) -> u32 {
    let free = running && scene == 0 && !game.versus;
    let prompts = game
        .reaction_commands
        .as_ref()
        .is_some_and(|c| c.rows.contains_key(&super::reaction_command::TALK_COMMAND));
    (if talk_art && free { can::TALK } else { 0 })
        | (if hud { can::INFO } else { 0 })
        | (if prompts && !game.versus {
            can::PROMPT
        } else {
            0
        })
        | (if game.enemy.is_some() {
            can::ENEMY_ATTACK
        } else {
            0
        })
        | (if scenes && free { can::CUTSCENE } else { 0 })
        | (if free && !game.sora.player.dead() {
            can::ACT
        } else {
            0
        })
}

/// A talk window's message from a mod's text: its lines (a form feed
/// starts a new page), then one choice row a line (code 0x15 with the
/// row's number as its signal).
fn talk_bytes(ask: &f::TalkAsk) -> Vec<u8> {
    let mut out = Vec::new();
    for (p, page) in ask.text.split('\u{c}').enumerate() {
        if p > 0 {
            out.push(0x10);
        }
        for (k, line) in page.split('\n').enumerate() {
            if k > 0 {
                out.push(0x02);
            }
            out.extend(mod_text(line));
        }
    }
    for (k, row) in ask.rows.iter().enumerate() {
        out.push(0x02);
        out.push(0x15);
        out.extend((k as i16).to_le_bytes());
        out.extend(mod_text(row));
    }
    out.push(0);
    out
}

/// One tick of the mods' talk window, from `talk_tick` with the window's
/// own presses: a new ask opens it with the room's window art and holds
/// the field as a talk does; the last page read, a row decided or the
/// mod's `talk_close` closes it, and its mod is told (`TALK_CLOSED`).
pub fn talk_step(
    game: &mut Game,
    talk: &mut Talk,
    advance: bool,
    [up, down, decide]: [bool; 3],
    sounds: &mut Vec<u32>,
) {
    let tick = game.tick;
    for (slot, ask) in std::mem::take(&mut game.mod_ui.talk_asks) {
        if talk.mod_window.is_some() || talk.active.is_some() || game.talking || game.versus {
            code::tell(slot, event::TALK_CLOSED, ask.id as i32, -2, 0);
            continue;
        }
        let window = TalkWindow::new(
            &talk.sheet.sequence,
            talk_bytes(&ask),
            talk.colour,
            &talk.font.widths,
        )
        .with_palette(talk.palette.clone())
        .with_event_font();
        game.talking = true;
        code::set_talk_open(Some((slot, ask.id)));
        game.event(
            serde_json::json!({"event":"mod_talk","tick":tick,"slot":slot,
            "window":ask.id,"rows":ask.rows.len(),"size":window.size()}),
        );
        talk.mod_window = Some(ModWindow {
            slot,
            id: ask.id,
            window,
            answer: None,
            drop: false,
        });
    }
    for slot in std::mem::take(&mut game.mod_ui.talk_closes) {
        if let Some(m) = talk.mod_window.as_mut().filter(|m| m.slot == slot) {
            m.drop = true;
        }
    }
    let Some(mut m) = talk.mod_window.take() else {
        return;
    };
    let w = &mut m.window;
    if w.choosing() {
        w.set_choice_input(up, down, decide);
    }
    sounds.extend(w.step(advance));
    if game.unattended.autoplay.is_some() && w.choosing() {
        // [Test] The unattended run decides `KH2RW_TALK_CHOICE`'s row (else
        // the first), as `talk_tick` does for the game's own rows.
        let row = visual::env::var("KH2RW_TALK_CHOICE")
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0);
        let at = w.choice_row().unwrap_or(0);
        let q = &mut game.input_queues;
        q.menu_up_queued |= at > row;
        q.menu_down_queued |= at < row;
        q.attack_queued |= at == row && tick.is_multiple_of(30);
    }
    if let Some(row) = w.take_chosen() {
        m.answer = Some(row);
    }
    // Read to its end (state 3, FUN_1403bc170), or closed by its mod once
    // the box has opened.
    let read = w.state == 3;
    let dropped = m.drop && (1..3).contains(&w.state);
    if !read && !dropped {
        talk.mod_window = Some(m);
        return;
    }
    if read {
        w.close();
    } else {
        w.state = 4;
    }
    let answer = if read { m.answer.unwrap_or(-1) } else { -2 };
    talk.closing.push(m.window);
    game.talking = false;
    code::set_talk_open(None);
    code::tell(m.slot, event::TALK_CLOSED, m.id as i32, answer, 0);
    game.event(
        serde_json::json!({"event":"mod_talk_closed","tick":tick,"slot":m.slot,
        "window":m.id,"answer":answer}),
    );
}

/// The mods' lines for the "Obtained" window (kind 1), handed to the
/// room's own queue; the information bar's (kind 0) stay for the HUD
/// (`room_hud`).
pub fn obtained(game: &mut Game) {
    let asks = std::mem::take(&mut game.mod_ui.infos);
    for (slot, ask) in asks {
        if ask.kind != 1 {
            game.mod_ui.infos.push((slot, ask));
            continue;
        }
        // FUN_1403c4330's line: `09 icon name`.
        let mut text = Vec::new();
        if ask.icon != 0 {
            text.extend([0x09, ask.icon]);
        }
        text.extend(mod_text(&ask.text));
        game.treasure.treasure_texts.push(text);
    }
}

/// The information bar's part: `show` puts a mod's line on the bar and
/// gives what the line before it was, when that was a mod's too.
pub fn info_shown(game: &mut Game, slot: usize, id: u32, text: Vec<u8>) {
    if let Some((before, line, _)) = game.mod_ui.info_shown.replace((slot, id, text)) {
        code::tell(before, event::INFO_CLOSED, line as i32, 1, 0);
    }
}

/// After the bar's update: the mod's line it showed has scrolled away
/// (`text` none) or another line took its place.
pub fn info_after(game: &mut Game, text: Option<&[u8]>) {
    if let Some((slot, id, shown)) = game.mod_ui.info_shown.as_ref()
        && text != Some(shown.as_slice())
    {
        code::tell(
            *slot,
            event::INFO_CLOSED,
            *id as i32,
            text.is_some() as i32,
            0,
        );
        game.mod_ui.info_shown = None;
    }
}

/// A mod's cutscene (`cutscene_play`, `cutscene_play_made`): the event
/// player starts with it on the room's hand-off save and gives the room
/// back in place when it ends, Sora where he stood, as a made scene's own
/// start does (`made_scenes`). Every mod is told it began; the asking mod
/// alone that it could not start.
pub fn cutscene(mut game: ResMut<Game>, area: Option<ResMut<AreaRes>>, camp: Option<Res<CampRes>>) {
    let Some((slot, ask)) = game.mod_ui.cutscene.take() else {
        return;
    };
    let (id, scene) = scene_of(&ask);
    let started = match (area, camp) {
        (Some(mut a), Some(c)) => start_scene(&mut game, &mut a, &c, slot, &ask),
        _ => false,
    };
    if started {
        code::scene_began(Some((slot, id)), scene);
    } else {
        code::scene_refused(slot, id, scene);
    }
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"mod_cutscene","tick":tick,"slot":slot,
        "ask":id,"scene":format!("{ask:?}"),"started":started}),
    );
}

fn start_scene(
    game: &mut Game,
    a: &mut AreaRes,
    camp: &CampRes,
    slot: usize,
    ask: &f::CutsceneAsk,
) -> bool {
    if a.transition.is_some() || a.pending.is_some() {
        return false;
    }
    // Which: one of the game's, when the room it names has it, or one the
    // asking mod made.
    let (event, made) = match ask {
        f::CutsceneAsk::Game {
            world, area, event, ..
        } => {
            let Some(code) = ::area::progress::world_code(*world) else {
                return false;
            };
            let name = event.clone();
            let names = a.source.event_names(*world, *area);
            if !names.contains(&name) {
                // (For the mod's maker: what the room does have.)
                eprintln!(
                    "A mod asked for event {name} of {code}{area:02}, which has {}.",
                    if names.is_empty() {
                        "no events".to_owned()
                    } else {
                        format!("these: {}", names.join(", "))
                    }
                );
                return false;
            }
            let spec = format!("{code}:{area}:{name}");
            (Some(story_events::with_field_track(&spec, a)), None)
        }
        f::CutsceneAsk::Made { name, .. } => {
            let key =
                code::with(|rt| rt.slots.get(slot).map(|s| format!("{}/{name}", s.id))).flatten();
            match key.filter(|k| crate::mods::scenes::find(k).is_some()) {
                Some(key) => (None, Some(key)),
                None => return false,
            }
        }
    };
    let (world, number) = (a.current.world, a.current.area);
    let entrance = a.current.state.entrance;
    let mut image = game_save::capture(game, camp, Some(&*a));
    image.set_u8(field::WORLD, world);
    image.set_u8(field::AREA, number);
    image.set_u8(field::ENTRANCE, entrance);
    image.seal();
    let args = game.save.args.clone();
    let config = ::area::progress::world_code(world)
        .zip(args.get(2))
        .and_then(|(code, arena)| {
            crate::launcher::landing_room_config(
                arena,
                code,
                number,
                entrance,
                Some(a.current.programs),
                &[],
            )
            .map_err(|e| eprintln!("The room could not be given back after the scene: {e}"))
            .ok()
        });
    let resume = (game.sora.player.position, game.sora.player.yaw, false);
    // An unattended run stops at the hand-over, as the story's events do.
    let started = (game.unattended.autoplay.is_none() || crate::save_files::chain_test())
        && crate::save_files::write_handoff(&image).is_ok()
        && match (args.first(), args.get(1), &config) {
            (Some(root), Some(manifest), Some(config)) => {
                use crate::cutscene::EventOptions;
                // (The room's own programs for an event in this room, as
                // the story's own start gives them.)
                let here = matches!(ask, f::CutsceneAsk::Game { world: w, area: n, .. }
                    if (*w, *n) == (world, number));
                crate::save_files::start_part(crate::host::Request::Event(EventOptions {
                    event,
                    made,
                    party_save: true,
                    programs: here.then_some(a.current.programs),
                    then_room: Some(config.clone()),
                    resume: Some(resume),
                    ..EventOptions::new(root.clone(), manifest.clone())
                }))
            }
            _ => false,
        };
    if started {
        game.limits.limit = Some(game.tick);
    }
    started
}

/// Whether the room can hand the game to the event player and take it
/// back (`can::CUTSCENE`).
pub fn scenes_possible(game: &Game, area: bool, camp: bool) -> bool {
    area && camp
        && game.save.args.len() >= 3
        && (game.unattended.autoplay.is_none() || crate::save_files::chain_test())
        && crate::host::active()
}
