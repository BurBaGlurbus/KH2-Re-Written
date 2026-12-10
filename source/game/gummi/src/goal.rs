//! The clear sequence's first half: gb::GOAL_EVENT (object 0x14072bfe0,
//! update FUN_140210730), from the battle phase 0xe that FUN_1402104b0
//! starts when the stage reaches its goal (FUN_1401e8c80), up to the
//! result screen (state 4), which the world map's result panel plays here.
//!
//! - State 0: the goal's effect (element 0x33 of the battle container,
//!   FUN_1402c6b30) starts 3000 units ahead of the rail; the goal sound
//!   (se997 #39, 0xf36af) plays.
//! - States 1..3 carry the effect along the rail's frame each tick
//!   (FUN_140210d30): its place is (0, 0, `ahead`) in the frame, its turn the
//!   frame's, its scale 0.5; `ahead` falls by 20 a tick.
//! - State 1, after 60 ticks: the ship takes its goal state (FUN_1401ffc00:
//!   state 3) and the goal's task starts (FUN_140231aa0, [`GoalTask`]).
//! - State 2, when the timer passes 120 (it is not restarted on leaving
//!   state 1, so 60 ticks after the ship's goal): the screen fades out over
//!   60 ticks (FUN_14020f580).
//! - State 3, after 30 ticks: the result screen's set-up (FUN_140210f20, the
//!   field reset) and state 4.
//!
//! The timer (+0x18) counts `dt` and restarts at 0 on each change of state
//! but the first.

/// DAT_140623bd4, DAT_1405b5330, DAT_140623bcc: the waits of states 1, 2, 3.
const SHIP_WAIT: f32 = 60.;
const FADE_WAIT: f32 = 120.;
const RESULT_WAIT: f32 = 30.;
/// 0x453b8000: where the effect starts along the rail.
pub const EFFECT_AHEAD: f32 = 3000.;
/// DAT_1405b541c: its fall per tick; DAT_140623a4c its scale.
const EFFECT_STEP: f32 = -20.;
pub const EFFECT_SCALE: f32 = 0.5;
/// The goal's element in the battle container.
pub const EFFECT_ELEMENT: u16 = 0x33;
/// FUN_140212650(0xf36af).
pub const SOUND: u32 = 997_039;
/// FUN_14020f580(DAT_140623bd4, 0, 1): the fade-out's ticks.
pub const FADE_TICKS: f32 = 60.;

/// What a tick of the sequence asks of the flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// State 0: start the effect and play the sound.
    Start,
    /// States 1..3: the effect's place along the rail frame (before this
    /// tick's fall).
    Carry { ahead: f32 },
    /// State 1 done: the ship's goal state and the goal HUD.
    ShipGoal,
    /// State 2 done: fade the screen out over [`FADE_TICKS`].
    FadeOut,
    /// State 3 done: the result screen takes over.
    Result,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GoalEvent {
    /// +0x1c.
    pub state: u8,
    /// +0x18.
    pub timer: f32,
    /// +0x10: the effect's distance ahead along the rail.
    pub ahead: f32,
}

impl GoalEvent {
    /// One update (FUN_140210730), states 0..3.
    pub fn tick(&mut self, dt: f32) -> Vec<Step> {
        let mut steps = Vec::new();
        let changed = match self.state {
            0 => {
                self.ahead = EFFECT_AHEAD;
                self.state = 1;
                steps.push(Step::Start);
                true
            }
            1..=3 => {
                steps.push(Step::Carry { ahead: self.ahead });
                self.ahead += dt * EFFECT_STEP;
                let (wait, next, step) = match self.state {
                    1 => (SHIP_WAIT, 2, Step::ShipGoal),
                    2 => (FADE_WAIT, 3, Step::FadeOut),
                    _ => (RESULT_WAIT, 4, Step::Result),
                };
                // Each moves on once the timer is past its wait. State 1's
                // change keeps the timer running (it leaves through the
                // default branch), so state 2 waits until 120 overall.
                if wait < self.timer {
                    self.state = next;
                    steps.push(step);
                    next != 2
                } else {
                    false
                }
            }
            _ => false,
        };
        if changed {
            self.timer = 0.;
        }
        self.timer += dt;
        steps
    }

    /// The result screen has taken over (state 4).
    pub fn done(&self) -> bool {
        self.state >= 4
    }
}

/// FUN_140231c20's waits: the white flash's fade-out (DAT_140623bb4) and the
/// fade back in (DAT_140623bd4).
pub const FLASH_OUT_TICKS: f32 = 10.;
pub const FLASH_IN_TICKS: f32 = 60.;

/// What a tick of the goal's task asks of the flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TaskStep {
    /// The screen fades out to white over [`FLASH_OUT_TICKS`].
    FlashOut,
    /// The enemies' shots (FUN_1401f6050) and every enemy (FUN_140212ee0(0))
    /// are removed, and the screen fades back in over [`FLASH_IN_TICKS`].
    Clear,
    /// The task has ended (its flag DAT_140af95e0 is cleared).
    End,
}

/// The goal's task (FUN_140231aa0 starts FUN_140231c20 once; DAT_140af95e0
/// keeps a second from starting): a white flash that hides the enemies'
/// removal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GoalTask {
    stage: u8,
    timer: f32,
}

impl GoalTask {
    /// One run of the task, `dt` ticks after the last.
    pub fn tick(&mut self, dt: f32) -> Option<TaskStep> {
        let step = match self.stage {
            0 => {
                self.stage = 1;
                return Some(TaskStep::FlashOut);
            }
            1 if self.timer + dt >= FLASH_OUT_TICKS => TaskStep::Clear,
            2 if self.timer + dt >= FLASH_IN_TICKS => TaskStep::End,
            1 | 2 => {
                self.timer += dt;
                return None;
            }
            _ => return None,
        };
        self.stage += 1;
        self.timer = 0.;
        Some(step)
    }

    pub fn done(&self) -> bool {
        self.stage >= 3
    }
}

/// The flight's screen fader: entry 0 of the set FUN_14020f3b0 updates
/// (DAT_140af73c0: its length, ticks so far and in/out flags). Each start
/// (FUN_14020f4f0 in, FUN_14020f580 out; both white) restarts it from 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fader {
    pub length: f32,
    pub t: f32,
    /// Flag 1: fading in (the cover goes); otherwise flag 2, out.
    pub fading_in: bool,
}

impl Fader {
    pub fn white_out(length: f32) -> Self {
        Fader {
            length,
            t: 0.,
            fading_in: false,
        }
    }

    pub fn white_in(length: f32) -> Self {
        Fader {
            length,
            t: 0.,
            fading_in: true,
        }
    }

    /// One update: the time moves on (held at the length) and the cover's
    /// opacity is `1 - cos(t / length * π/2)` (DAT_140623ab0), turned over
    /// when fading in. The cover is drawn at that × 128 (DAT_140585c80) of
    /// the PS2's alpha, so 1 is opaque.
    pub fn tick(&mut self, dt: f32) -> f32 {
        self.t = (self.t + dt).min(self.length);
        let v = 1. - (self.t / self.length * std::f32::consts::FRAC_PI_2).cos();
        if self.fading_in { 1. - v } else { v }
    }
}

/// The ship's destruction's waits (FUN_140211160): DAT_140623bd4 twice, then
/// DAT_1405b5720.
pub const FAIL_HOLD: f32 = 60.;
pub const FAIL_END_WAIT: f32 = 70.;

/// What a tick of the destruction's sequence asks of the flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailStep {
    /// State 0 (FUN_1401e26c0): the camera's orbit (mode 4, [`crate::rail::Orbit`]).
    Orbit,
    /// State 1 done: the music fades (FUN_140212020(DAT_140623b9c), 6), the
    /// route's sound fades over 0x1e0 / 240 s (FUN_140212450 -> FUN_1401de500)
    /// and the screen fades out to white over [`FAIL_HOLD`] ticks
    /// (FUN_14020f580).
    FadeOut,
    /// The sequence has ended: the game-over list (mode 0x34) takes over.
    Menu,
}

/// The flight after the ship is destroyed: FUN_1401e1ba0's battle phases 10
/// and 0xb, which close the HUD (FUN_140211820) and run FUN_140211160 until it
/// returns 0, then hand over to mode 0x34 (FUN_1401e2210).
///
/// Its timer (DAT_14072c080) counts `dt` after each run and restarts at 0 on
/// the changes out of states 0, 1 and 2. State 2's end also starts fader
/// entry 1 with length 0 and colour 0 (FUN_14020f220(0, 1, 1)); its opacity
/// is 0 / 0, which draws nothing, so it is not modelled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Failure {
    /// DAT_14072c084.
    pub state: u8,
    pub timer: f32,
}

impl Failure {
    /// One run of FUN_140211160, `dt` ticks after the last.
    pub fn tick(&mut self, dt: f32) -> Option<FailStep> {
        let mut step = None;
        match self.state {
            0 => {
                self.state = 1;
                self.timer = 0.;
                step = Some(FailStep::Orbit);
            }
            1 if FAIL_HOLD < self.timer => {
                self.state = 2;
                self.timer = 0.;
                step = Some(FailStep::FadeOut);
            }
            2 if FAIL_HOLD < self.timer => {
                self.state = 3;
                self.timer = 0.;
            }
            // State 3 moves on without restarting the timer; state 4 returns
            // 0 at once.
            3 if FAIL_END_WAIT < self.timer => self.state = 4,
            4 => {
                self.state = 5;
                return Some(FailStep::Menu);
            }
            5.. => return None,
            _ => {}
        }
        self.timer += dt;
        step
    }

    pub fn done(&self) -> bool {
        self.state >= 5
    }
}

/// The opening's waits (FUN_14020ff40): DAT_1405b5330 before the launch,
/// DAT_1405b5578 after it, DAT_1405b53a4 for the fade out and
/// DAT_140623bd4 for the fade in.
pub const OPENING_LOOK: f32 = 120.;
pub const OPENING_LAUNCH: f32 = 150.;
pub const OPENING_FADE_OUT: f32 = 40.;
pub const OPENING_FADE_IN: f32 = 60.;
/// FUN_1401e1ba0's phase 6: DAT_140623bcc ticks after the opening, the HUD
/// opens (FUN_140211b80) and the flight plays (phase 8).
pub const HUD_WAIT: f32 = 30.;
/// The opening's sounds: FUN_140212650(0xf36ae) as it starts (kept, and faded
/// over DAT_140623bcc ticks at the launch, FUN_1402124d0), and
/// FUN_140212650(0xf36b0) at the launch.
pub const OPENING_SOUND: u32 = 997_038;
pub const LAUNCH_SOUND: u32 = 997_040;
pub const OPENING_SOUND_FADE: f32 = 30.;
/// The opening's effect on the ship (FUN_1402c6b30(container, 0x32)).
pub const OPENING_ELEMENT: u16 = 0x32;
/// The lines FUN_140217c60 picks from at the launch, by a draw of the shared
/// generator (DAT_140783ca0) over 0x2aaaaaab: lines 0, 1, 7, 8, 13 and 14 of
/// the voice bank FUN_140212380 loads.
const PARTY_VOICES: [u32; 6] = [0, 1, 7, 8, 13, 14];

/// FUN_140217c60's pick for a draw of the shared generator: the line it
/// plays from the flight's voice bank (FUN_140212420).
pub fn party_voice(draw: u32) -> u32 {
    PARTY_VOICES[(draw / 0x2aaa_aaab) as usize]
}

/// What a tick of the opening asks of the flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningStep {
    /// State 0: the camera's approach (mode 2, [`crate::rail::Approach`]),
    /// the effect [`OPENING_ELEMENT`] on the ship and [`OPENING_SOUND`].
    Start,
    /// State 1 ends ([`OPENING_LOOK`], or Decide): the mission window opens
    /// (FUN_140211b70: gb::MENU_RESULT state 1, which shows it while the
    /// ship idles). Launch and Skipped close it (FUN_140211b50: state 9).
    Window,
    /// State 1 ends with an advice notice picked at state 0 (FUN_140233a40,
    /// opened by FUN_140211670): it shows (FUN_140211680) and state 3 waits
    /// for Decide; the timer runs on.
    Notice,
    /// State 3's Decide: the notice closes (FUN_140211650), its advice is
    /// marked seen (FUN_1402c7e70) and the mission window opens as at
    /// [`OpeningStep::Window`].
    NoticeClosed,
    /// State 2, [`OPENING_LOOK`] after state 1's own: the first sound fades,
    /// [`LAUNCH_SOUND`] plays, a party voice is picked ([`party_voice`]) and
    /// the effect is released (FUN_1402be8e0).
    Launch,
    /// State 2 skipped by Decide: the party voice only.
    Skipped,
    /// State 6: the screen fades out to white over [`OPENING_FADE_OUT`]
    /// (FUN_14020f580), the first sound fades, the route's sound
    /// (FUN_140212460) and the music (FUN_140212060) start.
    FadeOut,
    /// State 7's end: the camera's rail mode (FUN_1401e2700), the effect is
    /// freed (FUN_1402be8a0) and the screen fades in over
    /// [`OPENING_FADE_IN`] (FUN_14020f4f0). The flight starts: the stage
    /// (FUN_1401e8130) and the ship (FUN_140200b50).
    Play,
}

/// The flight's opening: FUN_1401e1ba0's battle phases 4 and 5 run
/// FUN_14020ff40 until it returns 0.
///
/// Its timer (+8) counts `dt` after each run and restarts at 0 on each
/// change but 6's and 1's to 3. Decide skips the waits of states 1, 2 and
/// 5 (bit 4 of FUN_14039b780(0)), and closes state 3's notice: at once while
/// there is no notice, else once the run's whole time (+0xc) reaches
/// [`crate::advice::NOTICE_HOLD`]. [Not built] The start banner
/// (DAT_14072c5e8: shown by state 1's end, closed at the launch) is taken as
/// never busy.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Opening {
    /// +0x10.
    pub state: u8,
    pub timer: f32,
    /// The Treasure List is up (FUN_140211b30, the window's +0x169): state 2
    /// waits for Decide instead of launching.
    pub held: bool,
    /// An advice notice was picked at state 0 (+0x20).
    pub notice: bool,
    /// +0xc: every run's time, never restarted.
    pub total: f32,
}

impl Opening {
    /// One run of FUN_14020ff40, `dt` ticks after the last.
    pub fn tick(&mut self, dt: f32, skip: bool) -> Option<OpeningStep> {
        let skip = skip && (!self.notice || crate::advice::NOTICE_HOLD <= self.total);
        let mut step = None;
        let mut restart = true;
        match self.state {
            0 => {
                self.state = 1;
                step = Some(OpeningStep::Start);
            }
            1 if (OPENING_LOOK < self.timer || skip) && self.notice => {
                self.state = 3;
                restart = false;
                step = Some(OpeningStep::Notice);
            }
            1 if OPENING_LOOK < self.timer || skip => {
                self.state = 2;
                step = Some(OpeningStep::Window);
            }
            3 if skip => {
                self.state = 2;
                step = Some(OpeningStep::NoticeClosed);
            }
            2 if OPENING_LOOK < self.timer && !self.held => {
                self.state = 5;
                step = Some(OpeningStep::Launch);
            }
            2 if skip => {
                self.state = 6;
                step = Some(OpeningStep::Skipped);
            }
            5 if OPENING_LAUNCH < self.timer || skip => self.state = 6,
            // State 6 runs on into 7 in the same run, timer kept.
            6 => {
                self.state = 7;
                restart = false;
                step = Some(OpeningStep::FadeOut);
            }
            7 if OPENING_FADE_OUT < self.timer => {
                self.state = 8;
                step = Some(OpeningStep::Play);
            }
            8.. => return None,
            _ => restart = false,
        }
        if restart {
            self.timer = 0.;
        }
        self.timer += dt;
        self.total += dt;
        step
    }

    pub fn done(&self) -> bool {
        self.state >= 8
    }
}
