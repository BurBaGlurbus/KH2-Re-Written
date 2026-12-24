//! Sora's game over (task `FUN_1403fc7a0`, mode 0, created by Sora's death
//! handler `FUN_140404d60`). The sequence it runs:
//!
//! 1. The death event `re_gameover-0a` (00battle.bin, first type-22 entry):
//!    a camera pushing in on Sora, a radial blur for 21 event frames, a game
//!    speed of 0.1 from event frame 4 to 20 and a white fade of layer A that
//!    starts at frame 11 and lasts 50 event frames. The task waits (state 2,
//!    `FUN_1403fcec0`) until the event is over and the fade holds opaque.
//! 2. The field is cleared and `obj/GAMEOVER.mset` loads. The mode-8 list
//!    (pause definition 1: Continue, Load Game) opens over the `pause.2ld`
//!    backdrop group 3 (white to black in 16 frames), with Sora's model
//!    playing the set's motion for his weapon joint (`0010` for joint 1) at
//!    the menu model slot (translation z -100).
//! 3. Continue (result 2, `FUN_1403fcbe0`) fades to black over 30 ticks
//!    (`FUN_140152990` type 1), restores the party's HP and reloads the room
//!    at the last entrance (`FUN_1403a0660`'s record, `FUN_1403a5650`).
//!
//! A failed mission calls the same task in mode 1 (`FUN_1403fcb10`,
//! `boss::fail_over`): sound 0x33, no death event (the mission's own failure
//! overlay has left the white-out holding) and no roll for Mickey.
//!
//! With Mickey's roll passed (FUN_1403fc7a0 task byte +0x14) the task
//! opens pause definition 10 over the field instead (its callback
//! FUN_1403fcc50): result 9 brings Mickey (state 7, FUN_1404158c0), result 8
//! goes on to the ordinary list above (GAMEOVER.mset, state 8).
//!
//! What this does not reproduce is listed in the task record.
use super::menu_models::MenuModel;
use super::room_area::AreaRes;
use super::room_camera::camera_input;
use super::room_spawn::SoraRig;
use super::room_state::{CameraOnly, CameraRig, Game};
use super::{Stage, enemy_gallery, summon};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use data::path_lookup::Library;
use data::pause_definition::{self, Definition};
use data::probe_source::ProbeSource;
use data::{bar, motion};
use event::{Timeline, event_camera};
use player::follow_camera::FollowCamera;
use std::fs::OpenOptions;
use visual::fade::Fade;
use visual::fade::State as FadeState;
use visual::hud::SystemFont;
use visual::menu_screen::Menu2ld;
use visual::overlay::Ui2dFrame;
use visual::pause_definition::{self as list, Menu as List};
use visual::sprite_player::Sheet as SpriteSheet;
use visual::{field_command_menu, hud, menu_screen, pause_menu};

/// se000 sound 0x13 (`FUN_1401dd170(0x13)`) at the task's creation.
pub const GAME_OVER_SOUND: u32 = 0x13;
/// Mode 1's.
const MISSION_SOUND: u32 = 0x33;
/// The death event's game-speed ops (`SeqGameSpeed` 0x20): from event frame
/// 4 the speed is 0.1, from 20 it is 1.
const SLOW: (f32, f32) = (4., 0.1);
const NORMAL: (f32, f32) = (20., 1.);
/// The event's `EndFrame`.
const EVENT_FRAMES: f32 = 21.;
/// An event frame is 2 dt units (the player's `DAT_140b64f84 / 2.0`).
const UNITS_PER_FRAME: f32 = 2.;
/// The radial blur weight (`SeqBlur` alpha 56 of 128) while the event runs.
const BLUR_WEIGHT: f32 = 56. / 128.;
/// Ticks between the white-out holding and the list opening: the task's
/// states 3 to 5 wait one frame each [inferred].
const LOAD_TICKS: u32 = 3;
/// The prompt FUN_1403fc7a0 opens when Mickey may come, and its results
/// (FUN_1403fcc50).
pub const MICKEY_DEFINITION: u16 = 10;
pub const MICKEY_COMES: u16 = 9;
pub const MICKEY_REFUSED: u16 = 8;
/// Continue's fade (`FUN_140156ce0(…, 0xf)`): n = 15, so 30 ticks.
const LEAVE_FADE: u32 = 15;

/// The unattended `--game-over-tour`: Sora is knocked out at tick 90 and the
/// list's Continue is pressed after 150 ticks on screen.
pub const TOUR_DEFEAT: u64 = 90;
/// The room's own capture list stays empty: the field's tick stands still
/// while the screen is up, so the tour captures by ticks since the fall.
pub const CAPTURES: [u64; 0] = [];
pub const END: u64 = 240;
const SNAPS: [u32; 20] = [
    1, 30, 80, 130, 180, 230, 280, 330, 370, 390, 400, 412, 420, 440, 480, 520, 560, 600, 640, 700,
];

/// With another player on his feet in the room a fallen Sora has no game
/// over: he lies there and stands up again after this many ticks of battle,
/// eight times sooner outside one, with half his HP (a fallen party member's
/// way, `player::party_hit`, whose 45 to 60 seconds are too long to sit out).
/// The game over comes when nobody stands. [rewrite design]
const DOWN_TICKS: u32 = 600;
const DOWN_QUICK: u32 = 8;
/// Ticks nothing hurts a Sora who has just got up in a party: he stands among
/// the enemies that felled him, with half his HP. (A guard's is 80.)
/// [rewrite design]
const UP_SAFE: f32 = 120.;

/// Everything read from the install.
pub struct Source {
    event: Timeline,
    /// The set's motion for Sora's weapon joint.
    motion: motion::SelectedMotion,
    /// Its length in 60 Hz ticks (the motion loops on it).
    length: f32,
    pause: Menu2ld,
    definition: Definition,
    texts: Vec<Vec<u8>>,
    /// Definition 10 and its messages, when the table has it.
    mickey: Option<(Definition, Vec<Vec<u8>>)>,
    font: SystemFont,
}

fn locate(
    library: &Library,
    name: &str,
) -> Result<data::path_lookup::Found, Box<dyn std::error::Error>> {
    library
        .find(name)
        .ok_or_else(|| format!("{name} absent").into())
}

impl Source {
    /// `joint` is Sora's objentry weapon joint (`FUN_1403fd2b0` formats it as
    /// `%03d0`; the motion is the third entry of that name in the set's
    /// first collection).
    pub fn load(
        source: &ProbeSource,
        library: &mut Library,
        joint: u8,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        // The death event: 00battle.bin's first type-22 entry
        // (FUN_1403f4b10(0)).
        let battle = library.read("00battle.bin")?;
        let table = bar::read_bar(&battle)?;
        let entry = table
            .entries
            .iter()
            .find(|e| e.entry_type == 22 && e.size > 0)
            .ok_or("death event absent")?;
        let script = battle
            .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
            .ok_or("death event exceeds 00battle.bin")?;
        let event = Timeline::new(&data::event_script::read(script)?);

        // GAMEOVER.mset entry 0xfc (mode 0).
        let mset = library.read("obj/GAMEOVER.mset")?;
        let table = bar::read_bar(&mset)?;
        let collection = table.entries.get(0xfc).ok_or("GAMEOVER set short")?;
        let bytes = mset
            .get(collection.offset as usize..collection.offset as usize + collection.size as usize)
            .ok_or("GAMEOVER collection exceeds its set")?;
        let wanted = <[u8; 4]>::try_from(format!("{joint:03}0").as_bytes())?;
        let motion_entry = bar::read_bar(bytes)?
            .entries
            .into_iter()
            .filter(|e| e.name_bytes == wanted)
            .nth(2)
            .filter(|e| e.size > 0)
            .ok_or("GAMEOVER motion for this joint absent")?;
        let anb = bytes
            .get(
                motion_entry.offset as usize
                    ..motion_entry.offset as usize + motion_entry.size as usize,
            )
            .ok_or("GAMEOVER motion exceeds its collection")?;
        let motion = motion::read_anb(anb, 0xfc)?;
        let (start, end, fps, _) = motion.motion.frame_window()?;
        let length = ((end - start) * 60. / fps).round();

        // pause.2ld, the definition and its messages, the system font.
        let pause = locate(library, "menu/us/pause.2ld")?;
        let pause = menu_screen::load(source, pause.index, pause.ordinal, pause.name_hash)?;
        let missions = library.read("14mission.bar")?;
        let table = bar::read_bar(&missions)?;
        let slct = table
            .entries
            .iter()
            .find(|e| e.entry_type == 2)
            .ok_or("definition table absent")?;
        let definitions = pause_definition::read(
            missions
                .get(slct.offset as usize..slct.offset as usize + slct.size as usize)
                .ok_or("definition table exceeds its file")?,
        )?;
        let definition = pause_definition::find(&definitions, 1)
            .ok_or("game-over definition absent")?
            .clone();
        let sys = locate(library, "msg/us/sys.bar")?;
        let ids: Vec<u32> = definition.items.iter().map(|i| i.message as u32).collect();
        let texts = hud::load_messages(source, sys.index, sys.ordinal, sys.name_hash, &ids)?;
        let mickey = pause_definition::find(&definitions, MICKEY_DEFINITION)
            .cloned()
            .and_then(|d| {
                let ids: Vec<u32> = d.items.iter().map(|i| i.message as u32).collect();
                hud::load_messages(source, sys.index, sys.ordinal, sys.name_hash, &ids)
                    .ok()
                    .map(|t| (d, t))
            });
        let image = locate(library, "msg/us/fontimage.bar")?;
        let info = locate(library, "msg/us/fontinfo.bar")?;
        let font = hud::load_system_font(
            source,
            (image.index, image.ordinal, image.name_hash),
            (info.index, info.ordinal, info.name_hash),
        )?;
        Ok(Self {
            event,
            motion,
            length,
            pause,
            definition,
            texts,
            mickey,
            font,
        })
    }

    /// The `SeqGameSpeed` speed at event frame `frame`.
    fn speed_at(frame: f32) -> f32 {
        let mut speed = 1.;
        for (at, value) in [SLOW, NORMAL] {
            if frame >= at {
                speed = value;
            }
        }
        speed
    }

    /// The camera at event frame `frame` in Sora's local space.
    fn view(&self, frame: f32) -> Option<event_camera::View> {
        let cut = self.event.cut_at(frame)?;
        let data = self.event.camera(cut.camera)?;
        let seconds = (frame - cut.start as f32).min((cut.end - cut.start) as f32) / 30.;
        Some(event_camera::view(data, seconds))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The death event runs (white-out included).
    Event,
    /// The white-out holds while the set loads (states 3 to 5).
    Load,
    /// Tinker Bell stands Sora up (FUN_1403fcec0 state 2); no list.
    Reraise,
    /// The list is open.
    Screen,
    /// Continue chosen: the black fade-out.
    Leave,
    /// The room is back; the fade in plays.
    Reload,
}

/// One game over from Sora's death to the reload.
pub struct Rt {
    pub phase: Phase,
    /// Event time in dt units (2 per event frame), advanced by the speed.
    clock: f32,
    accumulator: f32,
    /// Layer A: the white fade of the event.
    pub white: Fade,
    white_started: bool,
    wait: u32,
    pub menu: Option<List>,
    /// Ticks the list has been open (the model motion's clock).
    pub screen_ticks: u32,
    pub black: Fade,
    /// Where Sora stood when he fell (scene position and yaw).
    pub fell_at: ([f32; 3], f32),
    /// Whether the field steps this tick (the speed's accumulator).
    pub steps: bool,
    /// Mickey's roll passed: the list is definition 10's prompt.
    pub mickey: bool,
    /// A failed mission's: nobody fell.
    failed: bool,
    /// The room's ambient bed, silenced at the fall and started again when
    /// the game over ends.
    ambient: Option<u32>,
}

impl Rt {
    pub fn new(fell_at: ([f32; 3], f32)) -> Self {
        Self {
            phase: Phase::Event,
            clock: 0.,
            accumulator: 0.,
            white: Fade::default(),
            white_started: false,
            wait: 0,
            menu: None,
            screen_ticks: 0,
            black: Fade::default(),
            fell_at,
            steps: true,
            mickey: false,
            failed: false,
            ambient: None,
        }
    }

    /// A failed mission's: nothing but the load is left to wait for.
    fn mission(fell_at: ([f32; 3], f32), white: Fade) -> Self {
        Self {
            phase: Phase::Load,
            white,
            wait: LOAD_TICKS,
            steps: false,
            failed: true,
            ..Self::new(fell_at)
        }
    }

    /// The event frame (30 per second at speed 1).
    pub fn frame(&self) -> f32 {
        self.clock / UNITS_PER_FRAME
    }

    /// Whether the death event still plays.
    pub fn event_running(&self) -> bool {
        self.phase == Phase::Event && self.frame() < EVENT_FRAMES
    }

    /// One tick of the death event. `fade` is the event's first fade
    /// (frame, duration).
    pub fn event_tick(&mut self, fade: Option<(f32, u32)>) {
        let speed = Source::speed_at(self.frame());
        self.accumulator += speed;
        self.steps = self.accumulator >= 1.;
        if self.steps {
            self.accumulator -= 1.;
        }
        if self.event_running() {
            self.clock += speed;
        }
        if !self.white_started
            && let Some((frame, duration)) = fade
            && self.frame() >= frame
        {
            self.white.fade_out(duration, true);
            self.white_started = true;
        }
        // The fade object steps with the unscaled frame (DAT_140717484).
        self.white.update(1.);
        if !self.event_running() && self.white.state == FadeState::Held {
            self.phase = Phase::Load;
            self.wait = LOAD_TICKS;
            self.steps = false;
        }
    }

    /// The radial blur weight while the event runs.
    pub fn blur(&self) -> Option<f32> {
        self.event_running().then_some(BLUR_WEIGHT)
    }

    pub fn load_tick(&mut self) {
        self.wait = self.wait.saturating_sub(1);
        if self.wait == 0 {
            // Opening the list clears the white layer; the backdrop's own
            // white to black takes over.
            self.white = Fade::default();
            self.phase = Phase::Screen;
        }
    }

    pub fn start_leaving(&mut self) {
        self.black.fade_out(LEAVE_FADE, false);
        self.phase = Phase::Leave;
    }

    pub fn leave_tick(&mut self) -> bool {
        self.black.update(1.);
        self.black.state == FadeState::Held
    }

    pub fn start_reload(&mut self) {
        self.phase = Phase::Reload;
        self.black.fade_in(1, false);
    }

    pub fn reload_tick(&mut self) -> bool {
        self.black.update(1.);
        self.black.state == FadeState::Idle
    }
}

/// The resource the systems share.
#[derive(Resource)]
pub struct GameOverRes {
    src: Source,
    art: usize,
    font: usize,
    /// A white texel for the fades.
    fill: usize,
    pub rt: Option<Rt>,
    /// The row the list last had (the exe's `DAT_140744cf0`).
    last: Option<usize>,
    /// Sora's start; arena rooms put him back there on Continue.
    start: ([f32; 3], f32),
    /// An unattended run presses Continue by itself.
    tour: bool,
    /// Ticks since the fall (the unattended capture clock) and the capture
    /// due this tick.
    real: u32,
    snap: Option<usize>,
    /// How long he has lain there while another player fights on.
    down: u32,
}

impl GameOverRes {
    pub fn new(src: Source, start: ([f32; 3], f32), tour: bool) -> Self {
        Self {
            src,
            art: 0,
            font: 0,
            fill: 0,
            rt: None,
            last: None,
            start,
            tour,
            real: 0,
            snap: None,
            down: 0,
        }
    }

    /// The field's own tick runs unless the game over holds the screen or
    /// the speed skips it.
    pub fn field_runs(&self) -> bool {
        self.rt.as_ref().is_none_or(|r| r.steps)
    }

    /// The HUD and the camp stay away from the death event on.
    pub fn hides_hud(&self) -> bool {
        self.rt.is_some()
    }

    /// The list screen is up (it owns the pad).
    pub fn menu_up(&self) -> bool {
        self.rt.as_ref().is_some_and(|r| r.phase == Phase::Screen)
    }

    pub fn blur(&self) -> Option<f32> {
        self.rt.as_ref().and_then(Rt::blur)
    }

    /// The model's motion time in ticks while the list is up.
    pub fn model_time(&self) -> Option<f32> {
        // The prompt has no model: the set loads on result 8 (FUN_1403fcc50).
        let r = self
            .rt
            .as_ref()
            .filter(|r| r.phase == Phase::Screen && !r.mickey)?;
        let length = self.src.length.max(1.);
        // t += dt each frame, wrapping on the motion's length.
        let t = r.screen_ticks as f32 % length;
        Some(if t == 0. { length } else { t })
    }
}

/// Uploads the art and the font as 2D sheets.
pub fn setup(
    res: Option<ResMut<GameOverRes>>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut res) = res else { return };
    let res = &mut *res;
    if let Some((t, scale)) = res.src.pause.texture_for(0, 0) {
        let (rgba, size) = (t.rgba.clone(), t.size);
        res.art = frame.add_sheet(&mut images, rgba, size, scale);
    }
    res.fill = frame.add_sheet(&mut images, vec![255; 16], [2, 2], 1.);
    res.font = frame.add_sheet(
        &mut images,
        std::mem::take(&mut res.src.font.rgba),
        res.src.font.size,
        res.src.font.texel_scale as f32,
    );
}

/// Another player stands: this game over goes no further. Before its list it
/// is taken back (he lies there instead); on the list the other chose
/// Continue, which brings everybody back. (A failed mission's is not about
/// who stands: it goes on to its list.)
fn another_stands(rt: &mut Option<Rt>, game: &mut Game) {
    match rt.as_mut() {
        Some(r) if r.failed => {}
        Some(r) if matches!(r.phase, Phase::Event | Phase::Load) => end(rt, game),
        Some(r) if r.phase == Phase::Screen => r.start_leaving(),
        _ => {}
    }
}

/// A fallen Sora of a party gets up with `hp`: `room_enemy::combat_tick` ends
/// his DEAD motion, and for a moment nothing hurts him (`UP_SAFE`).
/// [rewrite design]
pub(super) fn stand(v: &mut super::fighter::Vitals, hp: i32) {
    v.hp = hp.clamp(1, v.target.max_hp.max(1));
    v.ko_ticks = 0;
    v.invulnerable = v.invulnerable.max(UP_SAFE);
}

/// A tick of lying there (`DOWN_TICKS`).
fn lie(game: &mut Game, gallery: &enemy_gallery::EnemyGallery, down: &mut u32) {
    let tick = game.tick;
    // The room's own refill (`room_enemy`) waits.
    game.sora.vitals.ko_ticks = 0;
    if *down == 0 {
        game.event(serde_json::json!({"event":"party_down","tick":tick}));
        // Tinker Bell stands him up at once, as she does before a list.
        if summon::tink_ready(game)
            && let Err(e) = summon::start_reraise(game, gallery)
        {
            game.event(serde_json::json!({"event":"sora_reraise_failed","error":e}));
        }
    }
    *down += if super::second_deck::battle(game) {
        1
    } else {
        DOWN_QUICK
    };
    if *down >= DOWN_TICKS {
        *down = 0;
        let v = &mut game.sora.vitals;
        let half = v.target.max_hp / 2;
        stand(v, half);
        let hp = v.hp;
        game.event(serde_json::json!({"event":"party_up","tick":tick,"hp":hp}));
    }
}

/// One fixed tick: starts the game over when Sora falls, runs its phases
/// and ends it with the reload.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    res: Option<ResMut<GameOverRes>>,
    mut game: ResMut<Game>,
    mut area: Option<ResMut<AreaRes>>,
    mut rig: ResMut<CameraRig>,
    mut gallery: ResMut<enemy_gallery::EnemyGallery>,
) {
    let Some(mut res) = res else { return };
    // With another player there is no game over: a knocked-out Sora stands up
    // again.
    if game.versus {
        return;
    }
    let res = &mut *res;
    let party = super::other_players::here(&game);
    // (Or one stands in the room the party goes on to: he goes there too,
    // and lies here until then.)
    let stands = super::other_players::standing(&game) || code_mods::players::fall_waits();
    if stands {
        another_stands(&mut res.rt, &mut game);
    }
    // Healed before the list came (a menu that was open over the fall wrote
    // its HP back): he is not down any more.
    if party
        && game.enemy.is_some()
        && game.sora.vitals.hp > 0
        && let Some(Phase::Event | Phase::Load) =
            res.rt.as_ref().filter(|r| !r.failed).map(|r| r.phase)
    {
        end(&mut res.rt, &mut game);
    }
    // The death event (FUN_1403fc7a0 -> FUN_1403ad2d0, kind 0xf) is the
    // current event while it plays (current_event.rs).
    game.current_event.game_over = res.rt.as_ref().is_some_and(Rt::event_running);
    // The capture clock runs from the fall on, past the reload.
    if res.rt.is_some() || res.real > 0 {
        res.real += 1;
        if res.tour
            && let Some(i) = SNAPS.iter().position(|&t| t == res.real)
        {
            res.snap = Some(i);
        }
    }
    let res_real = res.real;
    // `KH2RW_TOUR_DEFEAT=<tick>`: Sora falls then, in a tour of another kind.
    // `KH2RW_TOUR_FALL=<tick>[,<tick>..]` the same, without the first one's
    // cheat and its defeat of the enemies (`area_enemies`), and with nobody
    // topping him up (`enemy_battle_tour`).
    let now = |name| {
        visual::env::var(name)
            .is_some_and(|t| t.split(',').any(|t| t.trim().parse() == Ok(game.tick)))
    };
    if now("KH2RW_TOUR_DEFEAT") || now("KH2RW_TOUR_FALL") {
        let Game { sora, clips, .. } = &mut *game;
        sora.vitals.hp = 0;
        sora.player.die(clips);
    }
    if res.tour && game.tour_defeat_due() {
        let Game {
            sora, clips, enemy, ..
        } = &mut *game;
        if enemy.is_some() {
            sora.vitals.hp = 0;
            sora.player.die(clips);
        }
    }
    let failed = std::mem::take(&mut game.mission_state.game_over_wanted);
    if res.rt.is_none() && failed {
        // FUN_1403a3910: the mission is torn down first.
        let white = game
            .mission
            .take()
            .map_or_else(Fade::default, |m| m.fail_fade());
        let mut r = Rt::mission((game.sora.player.position, game.sora.player.yaw), white);
        r.ambient = game.sound_state.ambient.take();
        res.rt = Some(r);
        let tick = game.tick;
        game.event(serde_json::json!({"event":"game_over_start","tick":tick,"mission":true}));
        crate::mods::code::note(code_mods::frame::event::GAME_OVER, 0, 0);
        game.sound_requests
            .sound_queue
            .push((MISSION_SOUND, "game_over"));
        return;
    }
    if res.rt.is_none() {
        // Sora's HP is 0, his DEAD motion plays and no Drive form catches
        // the fall (a form's KO is a different task, FUN_14040caa0).
        let hp = game.enemy.as_ref().map(|_| game.sora.vitals.hp);
        let in_form = game.drive.as_ref().is_some_and(|d| d.shown != 0);
        let fallen = hp == Some(0) && game.sora.player.dead() && !in_form;
        // (In a mission as well: it goes on while another player stands.)
        if fallen && stands {
            lie(&mut game, &gallery, &mut res.down);
            return;
        }
        res.down = 0;
        if fallen && game.mission_state.no_gameover {
            // FUN_140403300: with no game over the fall raises 0x5a (a
            // Coliseum round's mission fails on it).
            if !game.mission_state.no_gameover_raised {
                game.mission_state.no_gameover_raised = true;
                game.world_signals.mission_signals.push((0x5a, 0));
                let tick = game.tick;
                game.event(serde_json::json!({"event":"no_gameover_fall","tick":tick}));
            }
            return;
        }
        if fallen {
            // FUN_1403fc7a0 mode 0: the roll for Mickey (mickey.rs); with it
            // the list is his prompt.
            // (He comes for one Sora, not for a party's.)
            let mickey = !party
                && res.src.mickey.is_some()
                && super::mickey::roll(&mut game, area.as_deref());
            let mut r = Rt::new((game.sora.player.position, game.sora.player.yaw));
            r.mickey = mickey;
            // FUN_140155800 -> FUN_140155750: the ambient bed fades out over
            // 0x1e0 units, 2 s (room_sound's bed change). The music fades in
            // room_music (DEATH_FADE).
            r.ambient = game.sound_state.ambient.take();
            res.rt = Some(r);
            let tick = game.tick;
            game.event(serde_json::json!({"event":"game_over_start","tick":tick}));
            crate::mods::code::note(code_mods::frame::event::GAME_OVER, 0, 0);
            super::story_drive::fell();
            game.sound_requests
                .sound_queue
                .push((GAME_OVER_SOUND, "game_over"));
        }
        return;
    }
    // The room's own KO refill and revive must not stand Sora up.
    if game.enemy.is_some() {
        game.sora.vitals.ko_ticks = 0;
    }
    let GameOverRes {
        src,
        rt,
        last,
        start,
        tour,
        ..
    } = res;
    let Some(r) = rt.as_mut() else { return };
    let phase_before = r.phase;
    // [Tour aid] `KH2RW_TOUR_MICKEY=1`: Mickey's prompt takes its first row.
    let mickey_tour = r.mickey && visual::env::var("KH2RW_TOUR_MICKEY").is_some_and(|v| v == "1");
    // (The story drive answers it as a player retries: Continue.)
    let pad = if *tour || mickey_tour || super::story_drive::enabled() {
        // Unattended: Continue once the list has been up for two seconds.
        (u64::from(r.screen_ticks == 150) * 0x4, 0)
    } else {
        (game.input_queues.pad.pressed, game.input_queues.pad.repeat)
    };
    match r.phase {
        Phase::Event => {
            let fade = src
                .event
                .fades
                .first()
                .map(|f| (f.frame as f32, f.duration as u32));
            r.event_tick(fade);
        }
        Phase::Load => {
            r.load_tick();
            // FUN_140404d60 chose the summon's revive at the fall.
            // (He has not fallen in a failed mission.)
            if r.phase == Phase::Screen && game.sora.vitals.hp <= 0 && summon::tink_ready(&game) {
                r.phase = Phase::Reraise;
                // [I] FUN_140155790 isn't read: the white comes off here.
                r.white = Fade::default();
                if let Err(e) = summon::start_reraise(&mut game, &gallery) {
                    game.event(serde_json::json!({"event":"sora_reraise_failed","error":e}));
                    r.phase = Phase::Screen;
                }
            }
        }
        Phase::Reraise => {
            r.steps = true;
            if game.sora.vitals.hp > 0 {
                end(rt, &mut game);
                return;
            }
        }
        Phase::Screen => {
            let seq = &src.pause.layout.sequences[0];
            let prompt = src.mickey.as_ref().filter(|_| r.mickey);
            let menu = r.menu.get_or_insert_with(|| match prompt {
                Some((d, t)) => List::new(d, t.clone(), 0, false, None),
                None => List::new(&src.definition, src.texts.clone(), 0, true, *last),
            });
            r.screen_ticks += 1;
            menu.update_sprites(seq);
            let out = menu.frame(seq, pad.0, pad.1);
            if !r.mickey {
                *last = Some(menu.cursor());
            }
            for sound in out.sounds {
                game.sound_requests
                    .sound_queue
                    .push((sound, "game_over_menu"));
            }
            // Result 2 is Continue (FUN_1403fcbe0); result 1 is Load Game,
            // which needs the save screens (issue #32).
            if r.mickey {
                match out.picked {
                    // Result 9 (state 7): Mickey comes and the game over ends.
                    Some(MICKEY_COMES) => {
                        let tick = game.tick;
                        game.event(serde_json::json!({"event":"mickey_prompt",
                            "tick":tick,"result":MICKEY_COMES}));
                        if super::mickey::arrive(&mut game, area.as_deref()) {
                            end(rt, &mut game);
                            return;
                        }
                        r.mickey = false;
                        r.menu = None;
                    }
                    // Result 8 (state 8): the ordinary list.
                    Some(MICKEY_REFUSED) => {
                        let tick = game.tick;
                        game.event(serde_json::json!({"event":"mickey_prompt",
                            "tick":tick,"result":MICKEY_REFUSED}));
                        r.mickey = false;
                        r.menu = None;
                        r.screen_ticks = 0;
                    }
                    _ => {}
                }
            } else if out.picked == Some(2) {
                r.start_leaving();
            }
        }
        Phase::Leave => {
            if r.leave_tick() {
                let (position, yaw) = area.as_ref().map_or(*start, |a| {
                    (a.current.player.0.to_array(), a.current.player.1)
                });
                continue_reload(&mut game, &mut rig, &mut gallery, (position, yaw));
                // A mission's room loads again (FUN_1403fcbe0 ->
                // FUN_140152990 with its last entrance, arrival mode 1), and
                // its mission with it.
                if let Some(a) = area.as_mut()
                    && !a.current.state.setup.missions.is_empty()
                {
                    load_again(a);
                    end(rt, &mut game);
                    return;
                }
                r.start_reload();
            }
        }
        Phase::Reload => {
            if r.reload_tick() {
                end(rt, &mut game);
            }
        }
    }
    if let Some(r) = rt.as_ref()
        && r.phase != phase_before
    {
        let (real, frame) = (res_real, r.frame());
        game.event(serde_json::json!({"event":"game_over_phase","phase":format!("{:?}",r.phase),"real":real,"event_frame":frame}));
    }
}

/// The game over is over: the room's ambient bed starts again
/// (FUN_140155790 -> FUN_140155380; a Continue's reload starts it the same
/// way).
fn end(rt: &mut Option<Rt>, game: &mut Game) {
    if let Some(r) = rt.take()
        && game.sound_state.ambient.is_none()
    {
        game.sound_state.ambient = r.ambient;
    }
    let tick = game.tick;
    game.event(serde_json::json!({"event":"game_over_end","tick":tick}));
}

/// The room Sora is in, loaded again at the entrance he came by under the
/// programs it runs; the screen is black already.
fn load_again(area: &mut AreaRes) {
    let c = &area.current;
    let (target, programs) = ((c.world, c.area, c.state.entrance), c.programs);
    super::debug_menu::warp_with(area, target, programs);
    if let Some(t) = area.transition.as_mut() {
        t.stage = Stage::Black;
        t.arrival = Some(1);
        t.fade.fade_out(1, false);
        while t.fade.state == FadeState::Out {
            t.fade.update(1.);
        }
    }
}

/// Continue: `FUN_1403a5650` restores every member's HP and the room loads
/// again at the last entrance.
fn continue_reload(
    game: &mut Game,
    rig: &mut CameraRig,
    gallery: &mut enemy_gallery::EnemyGallery,
    (position, yaw): ([f32; 3], f32),
) {
    crate::mods::code::note(code_mods::frame::event::GAME_OVER, 1, 0);
    if let Some(rt) = game.enemy.as_mut() {
        let v = &mut game.sora.vitals;
        v.hp = v.target.max_hp;
        v.ko_ticks = 0;
        rt.enemy.respawn();
    }
    gallery.respawn_all();
    // He stands at the entrance with the abilities, MP and Drive he had.
    game.sora.player.revive();
    game.sora.player.position = position;
    game.sora.player.yaw = yaw;
    // The same room, so the camera keeps its row and its mode 5 or 8
    // (FUN_1403aa850 runs again as the player is made).
    let (row, special) = (rig.camera.mode, rig.camera.special);
    rig.camera = FollowCamera::new(
        row,
        &camera_input(
            &game.sora.player,
            game.sora.player.position,
            game.params.run_speed,
        ),
    );
    rig.camera.special = match special {
        player::follow_camera::Special::Hub { .. } => player::follow_camera::Special::Hub {
            overview: false,
            fade: 0.,
        },
        // FUN_140164c60 puts a new player's camera in mode 0 first.
        player::follow_camera::Special::Hang { .. } => player::follow_camera::Special::None,
        s => s,
    };
    rig.previous_position = game.sora.player.position;
    game.hit_state.action_started = game.tick;
    let tick = game.tick;
    game.event(serde_json::json!({"event":"game_over_continue","tick":tick}));
}

/// The death event's camera over the field: its keys are in Sora's local
/// space (`FUN_140406a90` copies his matrix into the event), the scene's
/// x mirrored against the game's.
pub fn camera(
    res: Option<Res<GameOverRes>>,
    mut camera: Query<(&mut Transform, &mut Projection), CameraOnly>,
) {
    let Some(res) = res else { return };
    let Some(r) = res.rt.as_ref().filter(|r| r.event_running()) else {
        return;
    };
    let Some(view) = res.src.view(r.frame()) else {
        return;
    };
    let (at, yaw) = r.fell_at;
    let turn = Quat::from_rotation_y(yaw);
    let local = |p: [f32; 3]| Vec3::from_array(at) + turn * Vec3::new(-p[0], p[1], p[2]);
    if let Ok((mut transform, mut projection)) = camera.single_mut() {
        *transform =
            Transform::from_translation(local(view.eye)).looking_at(local(view.target), Vec3::Y);
        transform.rotate_local_z(view.roll.to_radians());
        if let Projection::Perspective(p) = projection.as_mut() {
            p.fov = view.fov.to_radians();
        }
    }
}

/// An additive white fade quad over the whole screen.
fn white_quad(alpha: f32) -> data::sprite_sequence::Quad {
    let (l, r) = (
        256. - visual::overlay::WIDE_WIDTH,
        256. + visual::overlay::WIDE_WIDTH,
    );
    let h = visual::overlay::HEIGHT;
    data::sprite_sequence::Quad {
        corners: [[l, -h], [r, -h], [l, 2. * h], [r, 2. * h]],
        uv: [0, 0, 1, 1],
        colors: [[255. / 128., 255. / 128., 255. / 128., alpha]; 4],
        blend: 1,
    }
}

/// Draws the game over's layers over the HUD-less scene: the white layer,
/// then the list's backdrop, Sora's model, the list, and Continue's fade.
pub fn present(
    res: Option<Res<GameOverRes>>,
    model: Option<Res<MenuModel>>,
    mut frame: ResMut<Ui2dFrame>,
) {
    let Some(res) = res else { return };
    let Some(r) = res.rt.as_ref() else { return };
    let white = res.fill;
    if r.white.state != FadeState::Idle {
        frame
            .draws
            .push((white, vec![white_quad(r.white.alpha as f32 / 128.)]));
    }
    if matches!(r.phase, Phase::Screen | Phase::Leave | Phase::Reload)
        && let Some(menu) = r.menu.as_ref()
    {
        let seq = &res.src.pause.layout.sequences[0];
        let font = field_command_menu::Font {
            widths: &res.src.font.widths,
            pad: 1,
        };
        let draws = menu.draw(seq, &font);
        let slot = |sheet: SpriteSheet| match sheet {
            SpriteSheet::Art(_) => Some(res.art),
            SpriteSheet::Font => Some(res.font),
            SpriteSheet::Icon => None,
        };
        for (sheet, quads) in draws.below {
            if let Some(s) = slot(sheet) {
                frame.draws.push((s, quads));
            }
        }
        if let Some(m) = model.as_ref() {
            let mut quads = list::model_quad(MODEL_OFFSET, pause_menu::MODEL_TINT, 1.);
            let [w, h] = frame.sheets[m.sheet].size;
            for q in &mut quads {
                q.uv = [0, 0, w as i32, h as i32];
            }
            frame.draws.push((m.sheet, quads));
        }
        for (sheet, quads) in draws.above {
            if let Some(s) = slot(sheet) {
                frame.draws.push((s, quads));
            }
        }
    }
    if r.black.state != FadeState::Idle {
        frame.fill(white, [0., 0., 0., r.black.alpha as f32 / 128.]);
    }
}

/// Sora's model at the menu slot, posed on the game-over motion at `time`
/// ticks (called from the menu model's presenter).
pub fn pose(res: &GameOverRes, rig: &SoraRig, time: f32) -> Option<Vec<[f32; 3]>> {
    let (pose, _) = rig
        .skinning
        .sample_evaluated(&res.src.motion.motion, time)
        .ok()?;
    Some(
        pose.position_bits
            .iter()
            .map(|p| p.map(f32::from_bits))
            .collect(),
    )
}

/// `pose`'s bone matrices, for Sora skinned on the GPU.
pub fn bones(res: &GameOverRes, rig: &SoraRig, time: f32) -> Option<Vec<Mat4>> {
    let (matrices, _) = rig
        .skinning
        .evaluated_matrices(&res.src.motion.motion, time)
        .ok()?;
    Some(matrices.iter().map(Mat4::from_cols_array_2d).collect())
}

/// The placeholder sprite sits at its base (0, 0), so the model lands at the
/// projection centre.
const MODEL_OFFSET: [f32; 2] = [0., 0.];

/// The unattended tour's captures by ticks since the fall.
pub fn snap(mut commands: Commands, res: Option<ResMut<GameOverRes>>, game: Res<Game>) {
    let Some(mut res) = res else { return };
    let (Some(i), Some(dir)) = (res.snap.take(), game.unattended.autoplay.clone()) else {
        return;
    };
    let path = dir.join(format!("game-over-{i:02}.png"));
    commands.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>| {
            let image = captured
                .image
                .clone()
                .try_into_dynamic()
                .expect("game over capture");
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .expect("new private capture");
            image
                .write_to(&mut file, image::ImageFormat::Png)
                .expect("capture encode");
        },
    );
}

#[cfg(test)]
mod tests {
    use super::super::fighter::Vitals;
    use super::*;

    #[test]
    fn who_gets_up_has_hp_and_a_moment_nothing_hurts_him() {
        let fallen = |max_hp, invulnerable| {
            let mut v = Vitals {
                ko_ticks: 50,
                invulnerable,
                ..Default::default()
            };
            v.target.max_hp = max_hp;
            v
        };
        let up = |max_hp, hp| {
            let mut v = fallen(max_hp, 0.);
            stand(&mut v, hp);
            assert_eq!((v.ko_ticks, v.invulnerable), (0, UP_SAFE));
            v.hp
        };
        assert_eq!(up(100, 50), 50);
        assert_eq!(up(100, 500), 100, "no more than he can have");
        assert_eq!(up(100, 0), 1, "never none");
        assert_eq!(up(0, 0), 1);
        // A longer one already running is kept.
        let mut v = fallen(100, 300.);
        stand(&mut v, 50);
        assert_eq!(v.invulnerable, 300.);
    }
}
