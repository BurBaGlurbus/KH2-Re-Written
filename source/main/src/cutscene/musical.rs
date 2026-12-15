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
use visual::circle_mask::SweepMask;
use visual::controller::button;
use visual::sprite_player::{Id, Sprites, Text};

mod score_hud;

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
/// The pieces FUN_1402ddd10 adds to a prompt, by its type (op 0x33's kind
/// through FUN_1402da0b0: kind 2 → 0, 5 → 1, 0 → 2, 1 → 3, 3 → 4).
struct Parts {
    /// +0x1560's group.
    mark: usize,
    /// +0x1758, the SpriteMessage: its group, glyph (FUN_1402ebe70 of the
    /// note's pad bit, or 0xda), text size (+0x20c) and offset (+0x200).
    button: usize,
    glyph: u8,
    size: f32,
    offset: [f32; 2],
    /// +0x1978 (types 0 and 1 only).
    extra: Option<usize>,
    /// The countdown ring at +0x618 (depth 100).
    ring: usize,
}

fn prompt_parts(kind: u16) -> Option<Parts> {
    // FUN_1402ebe70(0x8000) and (0x1000): the Square and Triangle glyphs.
    const SQUARE: u8 = 0xde;
    const TRIANGLE: u8 = visual::field_command_menu::TRIANGLE_GLYPH;
    let small = |mark, button, ring| Parts {
        mark,
        button,
        glyph: SQUARE,
        size: 23.,
        offset: [-6., -12.],
        extra: None,
        ring,
    };
    let big = |mark, button, glyph, ring| Parts {
        mark,
        button,
        glyph,
        size: 40.,
        offset: [-20., -20.],
        extra: Some(0xbe),
        ring,
    };
    Some(match kind {
        2 => big(0x7f, 0xb1, 0xda, 0x5a),
        5 => big(0x82, 0xb4, TRIANGLE, 0x5b),
        0 | 3 => small(0x61, 0xad, 0x5c),
        1 => small(0x62, 0xae, 0x5d),
        _ => return None,
    })
}

/// The rings at depths 500 and 700 (FUN_1402ddd10).
const RING_GOOD: usize = 0x65;
const RING_PERFECT: usize = 0x66;

/// A prompt's rings, each under one `sa::CIRCLE_MASK_INPUT`: the countdown
/// ring under mask 3 (depth 200), the 0x65 ring under mask 2 (600), the
/// 0x66 ring under mask 1 (800). The masks are drawn each before its ring
/// (the order FUN_1402ddd10 adds them in), and the rings test GREATER
/// (flags 0x70000), so each ring is hidden by its own mask only. [I] The
/// draw order at one priority is taken as the order the pieces were added.
struct Rings {
    prompt: Id,
    ids: [Id; 3],
}

impl Rings {
    /// What each mask leaves of a full turn (FUN_1402df280's p over the
    /// window, FUN_1402deb20's feeds): the countdown left, max(0, window −
    /// (t − A)); the Good stretch, T − (T − W − 1); the same less 3 frames.
    fn shares(note: &Note, t: i32, beat: u16) -> [f32; 3] {
        let target = note.target(beat);
        let lead = i32::from(note.lead);
        let window = target - lead;
        if window <= 0 {
            return [1.; 3];
        }
        let left = (window - (t - lead).max(0)).max(0);
        let good = i32::from(note.half) + 1;
        [left, good, good - 3].map(|p| p as f32 / window as f32)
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
    /// Each prompt's three rings (FUN_14017ed10 at +0x618, +0x418, +0x218).
    rings: Vec<Rings>,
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
    /// The song's score HUD (FUN_1402d9d50).
    hud: Option<score_hud::ScoreHud>,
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
        let song = Song::new((number - 900) as u8, beat?);
        let mut sprites = Sprites::default();
        // Built once the event's head program has run: here, at its start.
        let hud = layout
            .as_ref()
            .and_then(|l| l.layout.sequences.get(SEQ))
            .and_then(|seq| score_hud::ScoreHud::new(&mut sprites, seq, &song));
        Some(Self {
            layout,
            art_sheet: None,
            song,
            pending,
            live: Vec::new(),
            rings: Vec::new(),
            seeks,
            judge_at,
            raise_at,
            ended: false,
            result: None,
            sprites,
            last_frame: -1,
            pressed: [false; 3],
            held: 0,
            hud,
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
            if let Some(hud) = self.hud.as_mut() {
                hud.update(&mut self.sprites, seq, &self.song);
            }
        }
        (sounds, jump)
    }

    /// FUN_1402ddd10's pieces on a prompt: its mark, the button (a
    /// SpriteMessage holding `09 glyph`) and, on the Decide and Triangle
    /// prompts, group 0xbe; each hung on the prompt (FUN_140159650).
    fn add_parts(&mut self, seq: &data::sprite_sequence::Sequence, prompt: Id, parts: &Parts) {
        // The rings first: the GAUGE_ONE pieces, hung on the prompt (its
        // +0x1e0) with no alpha of its own [I].
        let ring = |sprites: &mut Sprites, group: usize| {
            let c = sprites.create(seq, PRIO_POPUP, IMAGE, group, None, None);
            sprites.get_mut(c).parent = Some(prompt);
            sprites.get_mut(c).die_with_parent = true;
            c
        };
        let ids = [
            ring(&mut self.sprites, parts.ring),
            ring(&mut self.sprites, RING_GOOD),
            ring(&mut self.sprites, RING_PERFECT),
        ];
        self.rings.retain(|r| self.sprites.alive(r.prompt));
        self.rings.push(Rings { prompt, ids });
        let child = |sprites: &mut Sprites, group: usize, text: Option<Text>| {
            let c = sprites.create(seq, PRIO_POPUP, IMAGE, group, None, text);
            sprites.attach(c, prompt);
            sprites.get_mut(c).die_with_parent = true;
            // [I] Hung on the prompt for its place only: with the prompt's
            // own alpha (~0.3) the button would be nearly unseen.
            sprites.get_mut(c).inherit_alpha = false;
        };
        child(&mut self.sprites, parts.mark, None);
        let mut text = Text::new(vec![0x09, parts.glyph], parts.size);
        // FUN_140166ba0 clears flag 0x10: no group position.
        text.group_position = false;
        text.align = 2;
        text.offset = parts.offset;
        child(&mut self.sprites, parts.button, Some(text));
        if let Some(g) = parts.extra {
            child(&mut self.sprites, g, None);
        }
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
                    if let Some(parts) = prompt_parts(n.kind) {
                        self.add_parts(seq, id, &parts);
                    }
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
    /// The prompts' quads by sheet: the layout's art, the system font and
    /// its icon plane (the buttons).
    pub(super) fn draw(
        &self,
        widths: &[u8],
    ) -> Vec<(
        SpriteSheet,
        Vec<data::sprite_sequence::Quad>,
        Option<SweepMask>,
    )> {
        let Some(seq) = self.seq() else {
            return Vec::new();
        };
        let font = field_command_menu::Font { widths, pad: 1 };
        let mut masks: Vec<(Id, SweepMask)> = Vec::new();
        for r in &self.rings {
            let Some((live, _, _)) = self.live.iter().find(|l| l.1 == r.prompt) else {
                continue;
            };
            let centre = self.sprites.context(r.prompt);
            let shares = Rings::shares(&live.note, live.t, self.song.beat);
            for (k, &id) in r.ids.iter().enumerate() {
                masks.push((
                    id,
                    SweepMask {
                        centre,
                        share: shares[k],
                    },
                ));
            }
        }
        self.sprites
            .draw_with_ids(seq, &font)
            .into_iter()
            .map(|(id, sheet, quads)| {
                let mask = masks.iter().find(|m| m.0 == id).map(|m| m.1);
                (sheet, quads, mask)
            })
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
pub(super) fn compose(
    musical: Option<Res<Musical>>,
    overlay: Res<Overlay>,
    balloons: Res<stage::Balloons>,
    mut frame: ResMut<Ui2dFrame>,
) {
    let Some(m) = musical else { return };
    let Some(art) = m.art_sheet else { return };
    for (sheet, quads, mask) in m.draw(&overlay.font.widths) {
        let slot = match sheet {
            SpriteSheet::Art(_) => Some(art),
            SpriteSheet::Font => overlay.font_sheet,
            SpriteSheet::Icon => balloons.icons,
        };
        match (slot, mask) {
            (Some(slot), Some(mask)) => frame.push_masked(slot, quads, mask),
            (Some(slot), None) => frame.draws.push((slot, quads)),
            _ => {}
        }
    }
}
