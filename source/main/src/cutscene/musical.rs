//! Atlantica's musicals in the event player: `event::musical`'s rules over
//! the event's own ops (0x32 the beat, 0x33 the notes, 0x34 the jumps, 0x51
//! signal 100 the judgement), the pad, and `file/<lang>/mg_lm_mu.2ld`'s
//! prompts, judgement popups and result (FUN_1402ddd10, FUN_1402dc2e0,
//! FUN_1402e0340 / FUN_1402e0400).
//!
//! A musical is an event 900..905 (FUN_1402d9ae0 takes the song from the
//! event's name). The notes run on the event's frames. Each note's prompt
//! and its judgement popup sit on its singer: the note task (FUN_1402deb20)
//! takes op 0x33's actor (+0x12, FUN_1402cb300) and bone (+0x14) through
//! FUN_1403b54f0 (the bone's length along it) every frame, and the popup
//! takes that point (FUN_14016b320). The point is projected through the
//! event camera onto the layout's 512 × 416 screen. [I] SeqFollowPlayer's
//! ride of the camera is left out of the projection.
//!
//! What leaves the musical is a field signal (FUN_1403aabe0): op 0x51
//! signal 101 raises 0x87, and once the event has run to its end
//! (FUN_1402cc0b0 sets +0xd8d) its teardown's task FUN_1402d9a40 raises
//! 0x12 when cleared, else 99. They go to the field the event returns to
//! (`story_events::raise_after_event`). [I] The exe raises 0x87 while the
//! area is still under the event; here the field has them on its return.
use super::*;
use event::musical::{self as rules, Button, Live, Note, Outcome, Song};
use visual::controller::button;
use visual::sprite_player::{Id, Sprites};

/// The layout's sequence and image.
const SEQ: usize = 0;
const IMAGE: usize = 0;
/// The note prompt's base group by kind (FUN_1402ddd10's table).
fn base_group(kind: u16) -> usize {
    match kind {
        0 | 3 => 0x69,
        1 => 0x6a,
        2 => 0x67,
        5 => 0x68,
        _ => 0x6f,
    }
}
/// Where the prompts and popups sit when the singer's bone is not posed
/// (PS2 512 × 416 screen) [I].
const PROMPT: [f32; 2] = [256., 250.];
/// The popups' priority (0x9c4) and the result's (3000).
const PRIO_POPUP: u32 = 0x9c4;
const PRIO_RESULT: u32 = 3000;

/// The musical's state while the event plays.
#[derive(Resource)]
pub(super) struct Musical {
    layout: Option<visual::menu_screen::Menu2ld>,
    pub art_sheet: Option<usize>,
    song: Song,
    /// Notes not yet spawned, by spawn frame, with their singer (actor,
    /// bone).
    pending: Vec<(Note, Anchor)>,
    live: Vec<(Live, Id, Anchor)>,
    /// Op 0x34 records: (frame, default) not yet passed.
    seeks: Vec<(u16, u16)>,
    /// Op 0x51 signal 100's frame.
    judge_at: Option<u16>,
    /// Op 0x51 signal 101's frame, until it has raised 0x87.
    raise_at: Option<u16>,
    /// The end's signal has been raised.
    ended: bool,
    pub result: Option<bool>,
    sprites: Sprites,
    /// The last whole event frame the notes stepped on.
    last_frame: i32,
    /// New presses since the last note step: Square, Triangle, decide.
    pressed: [bool; 3],
    held: u16,
}

impl Musical {
    /// The musical of event `name` from its script's ops; None for other
    /// events.
    pub(super) fn new(
        name: &str,
        timeline: &Timeline,
        layout: Option<visual::menu_screen::Menu2ld>,
    ) -> Option<Self> {
        let number: u16 = name.parse().ok()?;
        if !(900..=905).contains(&number) {
            return None;
        }
        use data::event_script::Command;
        let mut beat = None;
        let mut pending = Vec::new();
        let mut seeks = Vec::new();
        let mut judge_at = None;
        let mut raise_at = None;
        for c in &timeline.other {
            match *c {
                Command::MusicalHeader { beat: b, .. } => beat = Some(b as u16),
                Command::MusicalInput {
                    frame,
                    kind,
                    beats,
                    offset,
                    window,
                    value,
                    jump,
                    actor,
                    bone,
                } => pending.push((
                    Note {
                        spawn: frame as u16,
                        kind: kind as u16,
                        beats: beats as u16,
                        lead: offset as u16,
                        half: window as u16,
                        value,
                        jump: jump as u16,
                    },
                    (actor, bone),
                )),
                Command::Seek { frame, target } => seeks.push((frame as u16, target as u16)),
                Command::Tag {
                    frame, tag: 100, ..
                } => judge_at = Some(frame as u16),
                Command::Tag {
                    frame, tag: 101, ..
                } => raise_at = Some(frame as u16),
                _ => {}
            }
        }
        pending.sort_by_key(|n| n.0.spawn);
        seeks.sort();
        Some(Self {
            layout,
            art_sheet: None,
            song: Song::new((number - 900) as u8, beat?),
            pending,
            live: Vec::new(),
            seeks,
            judge_at,
            raise_at,
            ended: false,
            result: None,
            sprites: Sprites::default(),
            last_frame: -1,
            pressed: [false; 3],
            held: 0,
        })
    }

    fn seq(&self) -> Option<&data::sprite_sequence::Sequence> {
        self.layout.as_ref()?.layout.sequences.get(SEQ)
    }

    /// One tick: the pad's new presses, then a note step on each new whole
    /// event frame. `at` places a singer's bone on the screen. Returns the
    /// sound ids to play and a frame to jump to.
    pub(super) fn tick(
        &mut self,
        frame: f32,
        buttons: u16,
        at: &At<'_>,
    ) -> (Vec<u32>, Option<f32>) {
        let new = buttons & !self.held;
        self.held = buttons;
        for (k, b) in [button::SQUARE, button::TRIANGLE, button::CROSS]
            .into_iter()
            .enumerate()
        {
            self.pressed[k] |= new & b != 0;
        }
        let mut sounds = Vec::new();
        let mut jump = None;
        let whole = frame as i32;
        while self.last_frame < whole {
            self.last_frame += 1;
            let f = self.last_frame;
            let pressed = std::mem::take(&mut self.pressed);
            self.step(f, pressed, &mut sounds, at);
            // Op 0x34: on its frame, the last hit's jump frame or the
            // default.
            if let Some(&(at, default)) = self.seeks.first()
                && i32::from(at) <= f
            {
                self.seeks.remove(0);
                let to = self.song.seek(default);
                if i32::from(to) != f + 1 {
                    jump = Some(f32::from(to));
                    self.last_frame = i32::from(to) - 1;
                    self.seeks.retain(|s| s.0 >= to);
                    // The skipped stretch's notes never spawn.
                    self.pending.retain(|n| n.0.spawn >= to);
                }
                break;
            }
        }
        // The prompts follow their singers.
        for &(_, id, anchor) in &self.live {
            if id.0 != usize::MAX {
                self.sprites.get_mut(id).base = at(anchor).unwrap_or(PROMPT);
            }
        }
        if let Some(seq) = self
            .layout
            .as_ref()
            .and_then(|l| l.layout.sequences.get(SEQ))
        {
            self.sprites.update(seq);
        }
        (sounds, jump)
    }

    fn step(&mut self, f: i32, pressed: [bool; 3], sounds: &mut Vec<u32>, at: &At<'_>) {
        let layout = self.layout.take();
        self.step_with(
            f,
            pressed,
            sounds,
            layout.as_ref().and_then(|l| l.layout.sequences.get(SEQ)),
            at,
        );
        self.layout = layout;
    }

    fn step_with(
        &mut self,
        f: i32,
        pressed: [bool; 3],
        sounds: &mut Vec<u32>,
        seq: Option<&data::sprite_sequence::Sequence>,
        at: &At<'_>,
    ) {
        // Spawns.
        while let Some((n, anchor)) = self.pending.first().copied()
            && i32::from(n.spawn) <= f
        {
            self.pending.remove(0);
            let id = match seq {
                Some(seq) => {
                    let id = self.sprites.create(
                        seq,
                        PRIO_POPUP - 1,
                        IMAGE,
                        base_group(n.kind),
                        None,
                        None,
                    );
                    self.sprites.get_mut(id).base = at(anchor).unwrap_or(PROMPT);
                    id
                }
                None => Id(usize::MAX),
            };
            self.live.push((Live::new(n), id, anchor));
        }
        // Each note.
        let mut keep = Vec::new();
        for (mut live, id, anchor) in std::mem::take(&mut self.live) {
            let press = match live.note.button() {
                Button::Square => pressed[0],
                Button::Triangle => pressed[1],
                Button::Decide => pressed[2],
            };
            let out = live.tick(&mut self.song, press, f as u32);
            let popup = match out {
                Outcome::Judged(_, g) => Some(g),
                Outcome::Expired(g) => g,
                Outcome::Waiting => None,
            };
            if let Some(g) = popup {
                sounds.push(match g {
                    rules::group::PERFECT => rules::sound::PERFECT,
                    rules::group::GOOD => rules::sound::GOOD,
                    _ => rules::sound::BAD,
                });
                if let Some(seq) = seq {
                    let p = self
                        .sprites
                        .create(seq, PRIO_POPUP, IMAGE, usize::from(g), None, None);
                    self.sprites.get_mut(p).base = at(anchor).unwrap_or(PROMPT);
                    self.sprites.get_mut(p).die_when_done = true;
                }
            }
            if matches!(out, Outcome::Expired(_)) {
                if id.0 != usize::MAX {
                    self.sprites.kill(id);
                }
            } else {
                keep.push((live, id, anchor));
            }
        }
        self.live = keep;
        self.song.frame();
        // Signal 100: the judgement and the result.
        if self.result.is_none() && self.judge_at.is_some_and(|at| i32::from(at) <= f) {
            let cleared = self.song.cleared();
            self.result = Some(cleared);
            sounds.push(if cleared {
                rules::sound::CLEAR
            } else {
                rules::sound::FAILED
            });
            if let Some(seq) = seq {
                let g = if cleared {
                    rules::group::CLEAR
                } else {
                    rules::group::FAILED
                };
                self.sprites
                    .create(seq, PRIO_RESULT, IMAGE, usize::from(g), None, None);
            }
        }
    }

    /// The prompts, popups and result as quads on the art sheet.
    pub(super) fn draw(&self) -> Vec<Vec<data::sprite_sequence::Quad>> {
        let (Some(seq), Some(layout)) = (self.seq(), self.layout.as_ref()) else {
            return Vec::new();
        };
        let _ = layout;
        let font = field_command_menu::Font {
            widths: &[],
            pad: 1,
        };
        self.sprites
            .draw(seq, &font)
            .into_iter()
            .filter(|(s, _)| matches!(s, SpriteSheet::Art(_)))
            .map(|(_, q)| q)
            .collect()
    }

    /// For the log: score, combo, max combo, counter, result.
    pub(super) fn summary(&self) -> serde_json::Value {
        serde_json::json!({"mode":self.song.mode,"score":self.song.score,
            "combo":self.song.combo,"max_combo":self.song.max_combo,
            "counter":self.song.counter,"live":self.live.len(),
            "pending":self.pending.len(),"result":self.result})
    }
}

/// `file/us/mg_lm_mu.2ld` (FUN_1402dbe60).
pub(super) fn load_layout(source: &ProbeSource) -> Option<visual::menu_screen::Menu2ld> {
    let library = data::path_lookup::Library::open(source).ok()?;
    let f = library.find("file/us/mg_lm_mu.2ld")?;
    match visual::menu_screen::load(source, f.index, f.ordinal, f.name_hash) {
        Ok(l) => Some(l),
        Err(e) => {
            eprintln!("mg_lm_mu.2ld did not load: {e}");
            None
        }
    }
}

/// The musical's art sheet, once the window's frame exists.
pub(super) fn setup(
    musical: Option<ResMut<Musical>>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut m) = musical else { return };
    if let Some((t, scale)) = m.layout.as_ref().and_then(|l| l.texture_for(IMAGE, 0)) {
        let (rgba, size) = (t.rgba.clone(), t.size);
        m.art_sheet = Some(frame.add_sheet(&mut images, rgba, size, scale));
    }
}

/// One fixed tick after the event's: the pad, the notes, the sounds and
/// op 0x34's jumps.
#[allow(clippy::too_many_arguments)]
pub(super) fn tick(
    musical: Option<ResMut<Musical>>,
    mut event: ResMut<Event>,
    mut audio: ResMut<Audio>,
    pause: Res<Pause>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    controls: Option<Res<visual::input::Controls>>,
) {
    let Some(mut m) = musical else { return };
    if event.finished {
        // FUN_1402d9a40: 0x12 for a clear (+0xd8e), else 99.
        if !m.ended {
            m.ended = true;
            let code = if m.result == Some(true) {
                CLEARED
            } else {
                FAILED
            };
            raise(&mut event, code);
        }
        return;
    }
    if pause.menu.is_some() {
        return;
    }
    let default = visual::input::Controls::default();
    let controls = controls.as_deref().unwrap_or(&default);
    let buttons = if event.autoplay.is_some() {
        // [Test] The unattended run presses each note's button on its
        // Perfect frames.
        autoplay_buttons(&m, event.frame)
    } else {
        visual::input::read_devices(&keys, &mouse, 0., &pads, controls)
            .0
            .buttons
    };
    let before = m.result;
    let ev = &*event;
    let camera = super::fx::camera_pose(&ev.timeline, ev.frame);
    let at = |(actor, bone): Anchor| {
        let (view, fov) = camera?;
        let p = super::fx::bone_point(&ev.actors, &ev.timeline, actor, bone, ev.frame, 1.)?;
        screen_point(&view, fov, p)
    };
    let (sounds, jump) = m.tick(event.frame, buttons, &at);
    for id in sounds {
        let audio = &mut *audio;
        if let Ok(Some(request)) = audio.banks.request(id)
            && let Some(out) = audio.output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            for clip in request.layers {
                mixer.play(clip, SE_KEY, request.volume, 1.);
            }
        }
    }
    if m.raise_at.is_some_and(|f| event.frame >= f32::from(f)) {
        m.raise_at = None;
        raise(&mut event, SIGNAL_101);
    }
    let tick = event.tick;
    if let Some(to) = jump {
        let from = event.frame;
        event.frame = to;
        event
            .log
            .push(serde_json::json!({"event":"musical_jump","tick":tick,"from":from,"to":to}));
    }
    if before.is_none() && m.result.is_some() || (tick > 0 && tick.is_multiple_of(600)) {
        let s = m.summary();
        event
            .log
            .push(serde_json::json!({"event":"musical","tick":tick,"state":s}));
    }
}

/// A note's singer: op 0x33's actor and bone.
type Anchor = (i16, i16);
/// A singer's bone on the layout's screen, or none when it is not posed or
/// is behind the camera.
type At<'a> = dyn Fn(Anchor) -> Option<[f32; 2]> + 'a;

/// A scene point through the event camera (`fov` vertical, as the event's
/// own projection takes it) onto the 512 × 416 layout screen, whose
/// height spans the view.
fn screen_point(view: &Transform, fov: f32, p: Vec3) -> Option<[f32; 2]> {
    let v = view.to_matrix().inverse().transform_point3(p);
    if v.z > -1. {
        return None;
    }
    let k = 208. / (fov * 0.5).tan();
    Some([256. + v.x / -v.z * k, 208. - v.y / -v.z * k])
}

/// The field signals the musical raises (FUN_1402d9a40, op 0x51 signal 101).
const CLEARED: i32 = 0x12;
const FAILED: i32 = 99;
const SIGNAL_101: i32 = 0x87;

/// FUN_1403aabe0 for the field the event returns to.
fn raise(event: &mut Event, code: i32) {
    crate::test_room::story_events::raise_after_event(code);
    let tick = event.tick;
    event
        .log
        .push(serde_json::json!({"event":"musical_signal","tick":tick,"code":code}));
}

/// [Test] Presses for an unattended run: each live note's button on the
/// frame before its target (inside the Perfect zone).
fn autoplay_buttons(m: &Musical, frame: f32) -> u16 {
    let f = frame as i32;
    let mut b = 0;
    for (live, _, _) in &m.live {
        let n = live.note;
        let target = i32::from(n.spawn) + n.target(m.song.beat);
        let hit = if n.kind == 6 {
            f >= i32::from(n.spawn) + i32::from(n.lead) && f <= target && f % 2 == 0
        } else {
            n.kind != 1 && f == target - 1
        };
        if hit {
            b |= match n.button() {
                Button::Square => button::SQUARE,
                Button::Triangle => button::TRIANGLE,
                Button::Decide => button::CROSS,
            };
        }
    }
    b
}

/// Draws the musical over the event, under the curtain.
pub(super) fn compose(musical: Option<Res<Musical>>, mut frame: ResMut<Ui2dFrame>) {
    let Some(m) = musical else { return };
    let Some(sheet) = m.art_sheet else { return };
    for quads in m.draw() {
        frame.draws.push((sheet, quads));
    }
}
