//! KH2's own skateboard (issue #173), translated from the
//! Steam exe's physics modes `Ts::ACTION_SKATEBOARD` (0x30),
//! `Ts::ACTION_SKATEBOARDJUMP` (0x31), `Ts::ACTION_SKATEBOARDEDGE` (0x33,
//! the grind) and `Ts::ACTION_SKATEBOARDRIDEEDGE` (0x3d, the hop onto a
//! rail), and the object-script natives the board's script calls.
//! It is not the optional Skate 3 board in `source/extras/skateboard`.
//!
//! std only. Every vector is in the executable's space (Y-DOWN: a negative
//! y is up), so the arithmetic matches the routines line for line; convert
//! at the host's edge. One tick is one 60 Hz frame (`DT`).
//!
//! What the host owns and this module does not model: the motion player
//! (it plays the [`Event::Motion`] requests and reports the motion-range
//! word `+0x18c` back in [`Frame::ranges`]), the take-off frame event,
//! map collision (through [`Ground`]), the path walker (through [`Rail`],
//! meant to wrap `enemy::route::Route`), the reaction-command manager (it
//! receives [`Event::OfferGrind`]) and the command menu
//! ([`Event::CommandMenu`]).

pub type V3 = [f32; 3];

/// Constants, each with the address it was read from.
pub mod k {
    /// DAT_140717480: frame time (1.0 per 60 Hz frame).
    pub const DT: f32 = 1.0;
    /// DAT_1405b18ec: the velocity routine runs every 2 frames with dt 2;
    /// FUN_1403b9f70 also multiplies the turn rate by it.
    pub const PHYSICS_STEP: f32 = 2.0;
    /// DAT_1405ce184: gravity.
    pub const G: f32 = 0.408_163_28;
    /// DAT_140623c60.
    pub const FALL_K: f32 = -2.0;
    /// DAT_140601280: every skateboard jump (ollie, rail jump) is 385 high.
    pub const OLLIE_HEIGHT: f32 = 385.0;
    /// FUN_14053d430 writes 0x43c08000 to +0x130 (the jump parameter).
    pub const RIDE_JUMP_PARAM: f32 = 385.0;
    /// FUN_14053c040: slow ride (motion 0xfd): +0x128/+0x12c and the turn
    /// rate DAT_140787ca8 (6 degrees).
    pub const SLOW_SPEED: f32 = 16.0;
    pub const SLOW_TURN: f32 = 0.104_719_76;
    /// FUN_14053bf30: fast ride (motion 0xfe): 20 and DAT_140787cac (7.5 deg).
    pub const FAST_SPEED: f32 = 20.0;
    pub const FAST_TURN: f32 = 0.130_899_7;
    /// FUN_14053d580: the air speeds (0x41a00000).
    pub const AIR_SPEED: f32 = 20.0;
    /// FUN_14053c4e0 thresholds (DAT_140623b18, DAT_140623bac, DAT_140623bc4).
    pub const STOP_BELOW: f32 = 2.0;
    pub const FAST_FROM: f32 = 8.0;
    pub const PUSH_RESET_BELOW: f32 = 16.0;
    /// FUN_14053c4e0: lean motion when the heading lags the stick by more
    /// than FAST_TURN * 0.6 (DAT_1405b137c / DAT_1405fbef8).
    pub const LEAN_SHARE: f32 = 0.6;
    /// FUN_14053c0d0: velocity routine.
    pub const RIDE_PULL: f32 = 0.4; // DAT_1405b1d8c
    pub const SKID_COS_ANGLE: f32 = 0.349_065_84; // DAT_1405b22ec (20 deg)
    pub const SKID_LOSS: f32 = 0.1; // DAT_1406239f8
    pub const ROLL_LOSS: f32 = 0.015; // DAT_140601274
    /// FUN_14053c300 -> FUN_1403cb100: air inertia DAT_1405aaa40 and drag
    /// DAT_140601278.
    pub const AIR_PULL: f32 = 0.9;
    pub const AIR_DRAG: f32 = 0.985;
    /// FUN_1403cb680 copy in FUN_14053ca30 (DAT_140623b9c, DAT_140623b98).
    pub const CUT_AFTER: f32 = 6.0;
    pub const FALL_LEAD: f32 = 5.0;
    /// FUN_14053ca30: a wall push (+0xa78, horizontal) above 5 ends the combo.
    pub const WALL_STOP: f32 = 5.0;
    /// FUN_14053b9b0: the Grind offer radius (DAT_140623bf8).
    pub const GRIND_OFFER: f32 = 300.0;
    /// The Grind command (0x20b) offered through manager record 1.
    pub const CMD_GRIND: u16 = 523;
    /// FUN_14053c880: grind speed / look-ahead (DAT_14060127c) and blend
    /// (DAT_140623a4c); the rail end within sqrt(40000) jumps (DAT_1405b59f8).
    pub const GRIND_SPEED: f32 = 24.0;
    pub const GRIND_BLEND: f32 = 0.5;
    pub const GRIND_END_SQ: f32 = 40_000.0;
    /// FUN_14053d4f0 / FUN_14053c880: a new rail scores 20 at once
    /// (0x14), then 1 every 12 frames (DAT_140623bbc) of motion 0x10d.
    pub const NEW_RAIL_POINTS: i32 = 20;
    pub const GRIND_TICK: f32 = 12.0;
    /// FUN_14053cbd0 / FUN_14053c340: the hop onto the rail (DAT_140623bb4,
    /// DAT_140623bcc, DAT_140601284, DAT_140623b78, DAT_140623ad0 (double)).
    pub const HOP_TIME: f32 = 10.0;
    pub const HOP_Y_WINDOW: f32 = 30.0;
    pub const HOP_SNAP_SQ: f32 = 2_500.0;
    pub const HOP_PHASE: f64 = 1.75;
    /// Combo window (DAT_140623bd4) and its floor (DAT_140623a80).
    pub const COMBO_TIME: f32 = 60.0;
    pub const COMBO_MIN: f32 = 1.0;
    /// Signals posted through FUN_1403aabe0.
    pub const SIGNAL_SCORE: u32 = 0x8c;
    pub const SIGNAL_COMBO_END: u32 = 0x97;
}

/// Rider (Sora) motion ids; the board plays `id - BOARD_OFFSET`.
pub mod motion {
    pub const BOARD_OFFSET: i32 = 0x65;
    pub const STAND: i32 = 0xfc; // board 0x97
    pub const PUSH: i32 = 0xfd; // board 0x98
    pub const ROLL: i32 = 0xfe; // board 0x99
    pub const OLLIE: i32 = 0xff; // board 0x9a
    pub const AIR: i32 = 0x100; // board 0x9b
    pub const LAND: i32 = 0x101; // board 0x9c
    pub const LEAN_RIGHT: i32 = 0x105; // board 0xa0
    pub const LEAN_LEFT: i32 = 0x106; // board 0xa1
    pub const GRIND: i32 = 0x10d; // board 0xa8
    /// Tricks the board's script plays (trap_skateboard_trick).
    pub const HIGH_CLIMB: i32 = 263;
    pub const DELIVER: i32 = 264;
    pub const METHOD_GRAB: i32 = 265;
    pub const HEELFLIP: i32 = 266;
    pub const SPIN: i32 = 267;
    pub const AIR_WALK: i32 = 268;
    pub const HANDSTAND: i32 = 270;
    /// FUN_14053bc70: the ordinary fall / land motions it leaves armed.
    pub const BASE_FALL: i32 = 4;
    pub const BASE_LAND: i32 = 5;
}

/// The command menu while skating (FUN_1404064d0: DAT_1405cc498 /
/// DAT_1405cc4a8 / DAT_1405cc4b8, three u16 commands each).
pub const MENU_RIDE: [u16; 3] = [454, 330, 509]; // Jump, Get Off, Heelflip
pub const MENU_AIR: [u16; 3] = [514, 513, 512]; // Air Walk, Method Grab, Spin
pub const MENU_GRIND: [u16; 3] = [510, 515, 512]; // Pop-Jump, Handstand, Spin

/// Physics mode ids (FUN_140409d20 table 0x140750d30).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Not on the board (mode 0 ground or 1 air of the ordinary player).
    Off {
        airborne: bool,
    },
    Ride,
    Jump,
    Edge,
    RideEdge,
}

impl Mode {
    pub fn id(self) -> u32 {
        match self {
            Mode::Off { airborne } => airborne as u32,
            Mode::Ride => 0x30,
            Mode::Jump => 0x31,
            Mode::Edge => 0x33,
            Mode::RideEdge => 0x3d,
        }
    }
    /// The mode object's +0xc word bit 0 (0x100 / 0x101 / 0x101 / 0x2101).
    pub fn air(self) -> bool {
        match self {
            Mode::Off { airborne } => airborne,
            Mode::Ride => false,
            _ => true,
        }
    }
}

/// +0x128..+0x134 (and +0x138 the fall cap the air routine reads).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub walk: f32,
    pub run: f32,
    pub jump: f32,
    pub turn: f32,
    pub fall_max: f32,
}

/// The jump arc +0xf0..+0xfc (Y-down), as FUN_1403cbb00 / FUN_1403cbc30
/// arm it and FUN_1403cbd30 rebases it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arc {
    pub t: f32,
    pub rise: f32,
    pub base: f32,
    pub span: f32,
}

impl Arc {
    /// FUN_1403cbc30 / the y lane of FUN_1403cbb00 (`h` >= 0 rises by h).
    pub fn arm(h: f32) -> Arc {
        if h < 0.0 {
            Arc {
                t: ((h * k::FALL_K) / k::G).abs().sqrt(),
                rise: 0.0,
                base: h,
                span: 0.0,
            }
        } else {
            Arc {
                t: 0.0,
                rise: ((h + h) / k::G).abs().sqrt(), // FUN_1403b73f0
                base: 0.0,
                span: -h,
            }
        }
    }
    /// FUN_1403cb100's target height (Y-down) at `t`.
    fn target(&self) -> f32 {
        if self.rise <= self.t {
            let d = self.t - self.rise;
            self.span + self.base + k::G * d * d * 0.5
        } else {
            let u = if self.rise != 0.0 {
                self.t / self.rise
            } else {
                self.t
            };
            let pi = std::f32::consts::PI;
            let s = (u * pi * 0.5).sin();
            (s * pi * 0.5).sin() * self.span + self.base
        }
    }
}

/// What the host reports for this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// +0x18c, the rider's motion-range word (bits 1, 2, 4, 14 and the
    /// change window `& 0x1c` are read here).
    pub ranges: u32,
    /// The board is attached to the rider (board +0x6a0, FUN_1403da520).
    pub board_attached: bool,
    /// The playing motion fired its take-off frame event (frame event 0)
    /// this tick.
    pub takeoff: bool,
    /// +0x120 bit 22: the head hit a ceiling.
    pub head_bump: bool,
    /// +0xa78: the wall push of the last move (horizontal length read).
    pub wall_push: V3,
}

impl Frame {
    fn window(&self) -> bool {
        self.ranges & 0x1c != 0
    }
    fn bit(&self, n: u32) -> bool {
        self.ranges >> n & 1 != 0
    }
}

/// Controller input, already in world space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// Stick direction on x/z with magnitude 0..1.
    pub stick: [f32; 2],
    /// Jump pressed this tick (the Jump command, 454, or the button).
    pub jump: bool,
    /// Jump still held (the variable-height bit).
    pub jump_held: bool,
}

/// The floor under a point (Y-down: the floor's y), if any.
pub trait Ground {
    fn floor(&self, x: f32, z: f32, y: f32) -> Option<f32>;
    /// The body move of FUN_1403b9090 from `from` to `to`: where the feet
    /// end (walls stop the move, steps carry it) and whether they stand on
    /// a floor. The default stands in with the floor alone: a floor within
    /// 1 + the move's drop holds the body.
    fn settle(&self, from: V3, to: V3, airborne: bool) -> (V3, bool) {
        let drop = (to[1] - from[1]).abs();
        match self.floor(to[0], to[2], to[1]) {
            Some(f) if !airborne && (f - to[1]).abs() <= 1.0 + drop => ([to[0], f, to[2]], true),
            Some(f) if airborne && f <= to[1] => ([to[0], f, to[2]], true),
            _ => (to, false),
        }
    }
}

/// The rail the rider can grind: the path walker of +0x630 (the rewrite's
/// `enemy::route::Route` has every routine named here).
pub trait Rail {
    /// route+0xa0, the identity FUN_14054f390 compares.
    fn id(&self) -> u64;
    /// FUN_140550d80.
    fn reset_to(&mut self, p: V3);
    /// FUN_14054f720.
    fn position(&self) -> V3;
    /// FUN_14054f6c0 (unit).
    fn direction(&self) -> V3;
    /// FUN_14054f470 / FUN_140550c00.
    fn first_point(&self) -> V3;
    fn last_point(&self) -> V3;
    /// FUN_140551850.
    fn set_forward(&mut self, forward: bool);
    /// FUN_14054f7c0 (look-ahead capped at 50).
    fn follow_direction(&mut self, position: V3, facing: V3, ahead: f32, blend: f32) -> V3;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Play (or queue behind the current one) a rider motion and its board
    /// counterpart (`rider - 0x65`). `capture` false = the rider's own set.
    Motion {
        rider: i32,
        board: Option<i32>,
        blend: f32,
        queued: bool,
        capture: bool,
    },
    /// FUN_1403aabe0(code, arg): 0x8c = points (arg), 0x97 = combo over.
    Signal {
        code: u32,
        arg: i32,
    },
    /// FUN_1403b2850(mgr, 1, 523, board, 1, 100).
    OfferGrind,
    /// The command menu rows (FUN_1403b19b0 with three entries).
    CommandMenu([u16; 3]),
    ModeChanged(Mode),
    /// FUN_1403b64d0: the rider is put on the rail point.
    Snap(V3),
}

/// The per-rider state plus the exe's file-scope skateboard globals.
#[derive(Clone, Debug)]
pub struct Rider {
    pub mode: Mode,
    pub position: V3,
    /// +0x68c.
    pub yaw: f32,
    /// +0x20.
    pub velocity: V3,
    /// +0x10 / +0x1c: the move request.
    pub request_dir: V3,
    pub request_speed: f32,
    pub params: Params,
    /// The PRTY record (+0x148) the exits restore.
    pub record: Params,
    pub arc: Arc,
    /// +0xe0 / +0xec: take-off horizontal velocity.
    takeoff_velocity: Option<V3>,
    /// +0x118 / +0x11c.
    pub fall_motion: i32,
    pub land_motion: i32,
    /// +0x180 (the host should keep it in step with what it plays).
    pub motion: i32,
    /// +0x124 bit 0: fall motion armed.
    fall_armed: bool,
    /// +0x120 bits 16..18.
    variable: bool,
    held: bool,
    released: bool,
    /// +0x648 = 8: a skateboard take-off waits for frame event 0.
    pending_takeoff: bool,
    /// +0xe14.
    pub skate_state: u32,
    /// +0xa38: last tick's displacement (the "speed" the ride reads).
    pub moved: V3,
    sampler_timer: f32,
    sampler_velocity: V3,
    // ---- globals ----
    /// DAT_142b5944c.
    push_count: i32,
    /// DAT_142b59460 / DAT_142b59455 / DAT_142b59458.
    last_rail: u64,
    new_rail: bool,
    grind_tick: f32,
    /// DAT_142b5945c / DAT_140787cc8 / DAT_140787cb8.
    hop_timer: f32,
    hop_start: V3,
    rail_end: V3,
    /// DAT_142b59448: the height a released jump is relaunched with.
    pub cut_height: f32,
    /// *DAT_142b59628 (FUN_140540730 allocates it on mount).
    pub combo: Option<f32>,
    events: Vec<Event>,
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[1] * b[1] + a[0] * b[0] + a[2] * b[2]
}
fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
fn flat(a: V3) -> V3 {
    [a[0], 0.0, a[2]]
}
/// FUN_140142080: normalise in place, return the length.
fn normalize(a: &mut V3) -> f32 {
    let l = len(*a);
    if l > 0.0 {
        let r = 1.0 / l;
        *a = scale(*a, r);
    }
    l
}
/// FUN_1403b6f20.
fn wrap(a: f32) -> f32 {
    let pi = std::f32::consts::PI;
    let tau = 2.0 * pi;
    if 0.0 < a {
        (a + pi) % tau - pi
    } else {
        pi - (pi - a) % tau
    }
}

impl Rider {
    pub fn new(position: V3, yaw: f32, record: Params) -> Rider {
        Rider {
            mode: Mode::Off { airborne: false },
            position,
            yaw,
            velocity: [0.0; 3],
            request_dir: [0.0; 3],
            request_speed: 0.0,
            params: record,
            record,
            arc: Arc::default(),
            takeoff_velocity: None,
            fall_motion: motion::BASE_FALL,
            land_motion: motion::BASE_LAND,
            motion: 0,
            fall_armed: false,
            variable: false,
            held: false,
            released: false,
            pending_takeoff: false,
            skate_state: 0,
            moved: [0.0; 3],
            sampler_timer: 0.0,
            sampler_velocity: [0.0; 3],
            push_count: 0,
            last_rail: 0,
            new_rail: false,
            grind_tick: 0.0,
            hop_timer: 0.0,
            hop_start: [0.0; 3],
            rail_end: [0.0; 3],
            cut_height: 0.0,
            combo: None,
            events: Vec::new(),
        }
    }

    /// FUN_1403b56e0 (not attached): the facing vector.
    pub fn facing(&self) -> V3 {
        [self.yaw.sin(), 0.0, self.yaw.cos()]
    }

    fn play(&mut self, rider: i32, blend: f32) {
        // FUN_1403c7190 (capture) + FUN_1403c86a0 on the board.
        self.motion = rider;
        self.events.push(Event::Motion {
            rider,
            board: Some(rider - motion::BOARD_OFFSET),
            blend,
            queued: false,
            capture: true,
        });
    }

    fn queue(&mut self, rider: i32, blend: f32) {
        // FUN_1403c7140 + FUN_1403c8310.
        self.events.push(Event::Motion {
            rider,
            board: Some(rider - motion::BOARD_OFFSET),
            blend,
            queued: true,
            capture: true,
        });
    }

    fn signal(&mut self, code: u32, arg: i32) {
        self.events.push(Event::Signal { code, arg });
    }

    /// FUN_140540780 / the native 6:48 (FUN_14053e820).
    pub fn add_points(&mut self, count: i32, time: f32) {
        self.signal(k::SIGNAL_SCORE, count);
        if let Some(t) = self.combo.as_mut() {
            let mut v = *t;
            if v < time {
                v = time;
            }
            if v <= k::COMBO_MIN {
                v = k::COMBO_MIN;
            }
            *t = v;
        }
    }

    /// FUN_1405407f0.
    fn combo_off(&mut self) {
        if let Some(t) = self.combo
            && 0.0 < t
        {
            self.combo = Some(0.0);
            self.signal(k::SIGNAL_COMBO_END, 0);
        }
    }

    /// LAB_1405406f0, the per-frame task FUN_140540730 registers.
    fn combo_tick(&mut self) {
        if let Some(t) = self.combo
            && 0.0 < t
        {
            let n = t - k::DT;
            self.combo = Some(n);
            if n <= 0.0 {
                self.signal(k::SIGNAL_COMBO_END, 0);
            }
        }
    }

    /// FUN_1403b4da0: leave the current mode (vt+0x10), enter the next (vt+0x08).
    fn set_mode(&mut self, next: Mode, frame: &Frame) {
        match self.mode {
            // FUN_14053cd20
            Mode::Ride => self.params = self.record,
            // FUN_14053cd60 (FUN_1403cb8a0 + walk/run/turn only)
            Mode::Jump => {
                self.variable = false;
                self.held = false;
                self.released = false;
                self.params.walk = self.record.walk;
                self.params.run = self.record.run;
                self.params.turn = self.record.turn;
            }
            Mode::Edge | Mode::RideEdge | Mode::Off { .. } => {}
        }
        self.mode = next;
        self.sampler_timer = 0.0;
        self.events.push(Event::ModeChanged(next));
        match next {
            Mode::Ride => self.enter_ride(frame),
            Mode::Jump => self.enter_jump(),
            Mode::Edge => {} // entered through enter_edge (needs the rail)
            Mode::RideEdge => {}
            Mode::Off { .. } => {}
        }
    }

    /// FUN_14053d430 (ACTION_SKATEBOARD vt+0x08).
    fn enter_ride(&mut self, frame: &Frame) {
        self.params.jump = k::RIDE_JUMP_PARAM;
        self.last_rail = 0;
        self.skate_state = 1;
        let speed = len(flat(self.moved));
        if k::FAST_FROM <= speed {
            self.fast(frame);
        } else if 0.0 < speed {
            self.slow(frame);
        }
    }

    /// FUN_14053bf30.
    fn fast(&mut self, frame: &Frame) {
        self.params.turn = k::FAST_TURN;
        self.params.walk = k::FAST_SPEED;
        self.params.run = k::FAST_SPEED;
        if frame.ranges & 0x14 != 0 && self.motion != motion::ROLL {
            self.play(motion::ROLL, 4.0);
        }
    }

    /// FUN_14053c040.
    fn slow(&mut self, frame: &Frame) {
        self.params.turn = k::SLOW_TURN;
        self.params.walk = k::SLOW_SPEED;
        self.params.run = k::SLOW_SPEED;
        if frame.ranges & 0x14 != 0 && self.motion != motion::PUSH {
            self.play(motion::PUSH, 8.0);
        }
    }

    /// FUN_14053d580 (ACTION_SKATEBOARDJUMP vt+0x08) with FUN_1403cbd30.
    fn enter_jump(&mut self) {
        self.params.walk = k::AIR_SPEED;
        self.params.run = k::AIR_SPEED;
        self.params.turn = self.record.turn;
        self.skate_state = 2;
        // FUN_1403cbd30
        self.held = self.variable;
        self.variable = false;
        self.arc.base += self.position[1];
        if let Some(v) = self.takeoff_velocity.take() {
            self.velocity = v;
        }
        self.fall_armed = true;
    }

    /// FUN_14053bc70 (native 6:32 `skateboard_ride`, board first, rider second).
    pub fn mount(&mut self, frame: &Frame) -> Vec<Event> {
        self.velocity = [0.0; 3];
        self.fall_motion = motion::BASE_FALL;
        self.land_motion = motion::BASE_LAND;
        self.new_rail = false;
        self.last_rail = 0;
        if self.combo.is_none() {
            self.combo = Some(0.0); // FUN_140540730
        }
        // FUN_1403db140(board, 2): the board's 'comd' data drives the
        // command manager (host side).
        self.set_mode(Mode::Ride, frame);
        self.push_count = 0;
        if frame.window() && self.motion != motion::STAND {
            self.play(motion::STAND, 0.0);
        }
        std::mem::take(&mut self.events)
    }

    /// Native 6:33 `skateboard_trick` (FUN_14053be50).
    pub fn trick(&mut self, rider_motion: i32, blend: f32) -> Vec<Event> {
        if -1 < rider_motion {
            self.play(rider_motion, blend);
        }
        if self.mode == Mode::Jump {
            self.fall_armed = false;
        }
        std::mem::take(&mut self.events)
    }

    /// Native 6:34 `skateboard_trick_motion_push` (FUN_14053bec0).
    pub fn trick_push(&mut self, rider_motion: i32, blend: f32) -> Vec<Event> {
        self.queue(rider_motion, blend);
        std::mem::take(&mut self.events)
    }

    /// Native 6:41 `skateboard_edge_jump` (FUN_14053e790 -> FUN_14053bc00):
    /// NaN lanes become 0, then a jump (FUN_1403cbb00) whose take-off waits
    /// for frame event 0, `rider_motion` now and its next two as fall / land.
    pub fn edge_jump(&mut self, mut v: [f32; 4], rider_motion: i32) -> Vec<Event> {
        for c in v.iter_mut() {
            if c.is_nan() {
                *c = 0.0;
            }
        }
        self.arm_jump(v);
        if -1 < rider_motion {
            self.play(rider_motion, 0.0);
        }
        self.fall_motion = rider_motion + 1;
        self.land_motion = rider_motion + 2;
        std::mem::take(&mut self.events)
    }

    /// Native 6:39 `skateboard_ride_edge` (FUN_14053bd50).
    pub fn ride_edge(&mut self, rail: &mut dyn Rail, frame: &Frame) -> Vec<Event> {
        rail.reset_to(self.position);
        let d = flat(rail.direction());
        let forward = 0.0 <= dot(d, self.facing());
        let end = if forward {
            rail.last_point()
        } else {
            rail.first_point()
        };
        rail.set_forward(forward);
        self.rail_end = end;
        self.set_mode(Mode::RideEdge, frame);
        // FUN_14053d5f0
        self.play(motion::GRIND, 0.0);
        self.hop_timer = 0.0;
        self.hop_start = self.position;
        std::mem::take(&mut self.events)
    }

    /// Native 1:302 `obj_set_skateboard_mode` (FUN_14042bf00 -> FUN_140405a50).
    pub fn set_skateboard_mode(&mut self, state: u32) {
        self.skate_state = state;
    }

    /// FUN_1403cbb00 + `+0x648 = 8` (the skateboard's take-off kind).
    fn arm_jump(&mut self, v: [f32; 4]) {
        self.arc = Arc::arm(v[1]);
        let mut h = [v[0], 0.0, v[2]];
        normalize(&mut h);
        self.takeoff_velocity = Some(scale(h, v[3]));
        self.fall_motion = -1;
        self.land_motion = 5;
        self.pending_takeoff = true;
        self.fall_armed = false;
    }

    /// FUN_1403cbc30 (no take-off wait).
    fn arm_height(&mut self, h: f32) {
        self.arc = Arc::arm(h);
        self.takeoff_velocity = None;
        self.fall_motion = -1;
        self.land_motion = 5;
        self.fall_armed = false;
    }

    /// Slot vt+0x18 of modes 0x30 / 0x31 / 0x33 / 0x3d (FUN_14053ce90,
    /// FUN_14053cf10, FUN_14053ced0, FUN_14053cf50): a jump along `v`
    /// (xz the direction, y the height, w the speed) into mode 0x31 with
    /// fall / land 0x100 / 0x101. `obj_jump_direct` (1:227) on the rider
    /// runs it [I: the native's own body is not traced].
    pub fn jump_direct(&mut self, mut v: [f32; 4], frame: &Frame) -> Vec<Event> {
        for c in v.iter_mut() {
            if c.is_nan() {
                *c = 0.0;
            }
        }
        self.arm_jump(v);
        self.fall_motion = motion::AIR;
        self.land_motion = motion::LAND;
        self.set_mode(Mode::Jump, frame);
        std::mem::take(&mut self.events)
    }

    /// Slot vt+0x20 of modes 0x30 / 0x31 / 0x33 / 0x3d (FUN_14053cf90,
    /// FUN_14053d010, FUN_14053cfd0, FUN_14053d050): a jump of height `h`
    /// from here into mode 0x31 with fall / land 0x100 / 0x101.
    fn jump_height(&mut self, h: f32, frame: &Frame) {
        self.arm_height(h);
        self.fall_motion = motion::AIR;
        self.land_motion = motion::LAND;
        self.set_mode(Mode::Jump, frame);
    }

    /// Slot vt+0x48 of mode 0x30 (FUN_14053d230) and 0x33 (FUN_14053d340):
    /// the ollie. `points` is 0x30's call of FUN_140540780(timer, 1, 60).
    fn ollie(&mut self, variable: bool, frame: &Frame, points: bool) {
        let mut v = self.velocity;
        let l = normalize(&mut v);
        if self.request_speed < l {
            self.request_dir = v;
            self.request_speed = l;
        }
        if points {
            self.add_points(1, k::COMBO_TIME);
        }
        // FUN_1404222e0: the request as the jump vector; y = 385 always.
        if variable {
            self.variable = true;
        }
        let jv = [
            self.request_dir[0],
            k::OLLIE_HEIGHT,
            self.request_dir[2],
            self.request_speed,
        ];
        self.arm_jump(jv);
        let gate = !points || frame.window();
        if gate && (self.motion != motion::OLLIE || !points) {
            self.play(motion::OLLIE, 0.0);
        }
        self.fall_motion = motion::AIR;
        self.land_motion = motion::LAND;
    }

    /// FUN_14053b920: the ride goes on only while range bit 14 holds and the
    /// board is attached; otherwise idle (if bit 14) and mode 1 / mode 0.
    fn ended(&mut self, frame: &Frame) -> bool {
        if frame.bit(14) && frame.board_attached {
            return false;
        }
        if frame.bit(14) {
            self.motion = 0;
            self.events.push(Event::Motion {
                rider: 0,
                board: None,
                blend: 0.0,
                queued: false,
                capture: false,
            });
        }
        let air = self.mode.air() || frame.ranges & 0x100_0020 != 0;
        if air {
            self.arm_height(0.0);
        }
        self.set_mode(Mode::Off { airborne: air }, frame);
        // +0xe14 stays as it is: the board's script clears it (1:302).
        true
    }

    /// FUN_14053b9b0: offer Grind while within 300 of a rail whose end ahead
    /// is farther than 300 (not while already on a rail).
    fn grind_offer(&mut self, rail: Option<&mut (dyn Rail + '_)>) {
        if matches!(self.mode, Mode::Edge | Mode::RideEdge) {
            return;
        }
        let Some(rail) = rail else { return };
        rail.reset_to(self.position);
        let here = len(sub(rail.position(), self.position));
        let d = flat(rail.direction());
        let end = if 0.0 <= dot(d, self.facing()) {
            rail.last_point()
        } else {
            rail.first_point()
        };
        let far = len(sub(end, self.position));
        if here < k::GRIND_OFFER && k::GRIND_OFFER < far {
            self.events.push(Event::OfferGrind);
        }
    }

    /// One tick. `rail` is the path FUN_1403fe2d0(+0xddc) names, if any.
    pub fn step(
        &mut self,
        input: &Input,
        frame: &Frame,
        ground: &dyn Ground,
        mut rail: Option<&mut dyn Rail>,
    ) -> Vec<Event> {
        if matches!(self.mode, Mode::Off { .. }) {
            return std::mem::take(&mut self.events);
        }
        // The move request (FUN_1403a8fa0 [I]: run speed from 0.8 up).
        let m = (input.stick[0] * input.stick[0] + input.stick[1] * input.stick[1]).sqrt();
        if m > 0.0 {
            self.request_dir = [input.stick[0] / m, 0.0, input.stick[1] / m];
            self.request_speed = if 0.8 <= m {
                self.params.run
            } else {
                self.params.walk
            };
        } else {
            self.request_speed = 0.0;
        }
        if !input.jump_held && self.held {
            self.released = true;
        }
        // Take-off: FUN_14040dd70 frame event 0, +0x648 case 8 -> FUN_1403b4da0(obj, 0x31).
        if self.pending_takeoff && frame.takeoff {
            self.pending_takeoff = false;
            self.set_mode(Mode::Jump, frame);
        }
        // Jump press: the mode's vt+0x48.
        if input.jump && !self.pending_takeoff {
            match self.mode {
                Mode::Ride => self.ollie(input.jump_held, frame, true),
                Mode::Edge => self.ollie(input.jump_held, frame, false),
                _ => {}
            }
        }
        // vt+0x38: the state routine.
        match self.mode {
            Mode::Ride => self.update_ride(frame, rail.as_deref_mut()),
            Mode::Jump => self.update_jump(frame, rail.as_deref_mut()),
            Mode::Edge => self.update_edge(frame, rail.as_deref_mut()),
            Mode::RideEdge => self.update_ride_edge(frame, rail.as_deref_mut()),
            Mode::Off { .. } => {}
        }
        if !matches!(self.mode, Mode::Off { .. }) {
            self.physics(frame, ground, rail);
        }
        self.combo_tick();
        if frame.bit(14) {
            let menu = match self.skate_state {
                1 => Some(MENU_RIDE),
                2 => Some(MENU_AIR),
                3 => Some(MENU_GRIND),
                _ => None,
            };
            if let Some(menu) = menu {
                self.events.push(Event::CommandMenu(menu));
            }
        }
        std::mem::take(&mut self.events)
    }

    /// FUN_14053c4e0 (ACTION_SKATEBOARD vt+0x38).
    fn update_ride(&mut self, frame: &Frame, rail: Option<&mut (dyn Rail + '_)>) {
        self.grind_offer(rail);
        if self.ended(frame) {
            return;
        }
        let speed = len(flat(self.moved));
        let window = frame.window();
        if self.request_speed != 0.0 || k::STOP_BELOW <= speed {
            let m = self.motion;
            if self.request_speed == 0.0 {
                if (m - motion::STAND) as u32 <= 1 || frame.bit(1) {
                    if window && m != motion::ROLL {
                        self.play(motion::ROLL, 8.0);
                    }
                    if speed < k::PUSH_RESET_BELOW {
                        self.push_count = 0;
                    }
                } else if (m - motion::LEAN_RIGHT) as u32 <= 1 && window && m != motion::ROLL {
                    self.play(motion::ROLL, 16.0);
                }
                return;
            }
            if m != motion::STAND {
                if m == motion::PUSH {
                    if !frame.bit(1) {
                        return;
                    }
                    self.push_count += 1;
                    if self.push_count < 1 || speed < k::FAST_FROM {
                        return;
                    }
                    self.fast(frame);
                    return;
                }
                if 0 < self.push_count {
                    let a = self.velocity[0].atan2(self.velocity[2]);
                    let b = self.request_dir[0].atan2(self.request_dir[2]);
                    let d = wrap(a - b);
                    let id = if k::FAST_TURN * k::LEAN_SHARE < d {
                        motion::LEAN_RIGHT
                    } else if d < k::FAST_TURN * -k::LEAN_SHARE {
                        motion::LEAN_LEFT
                    } else {
                        motion::ROLL
                    };
                    if window && m != id {
                        self.play(id, 16.0);
                    }
                    return;
                }
            }
            self.slow(frame);
        } else {
            self.push_count = 0;
            if frame.bit(2) && self.motion != motion::STAND {
                self.play(motion::STAND, 8.0);
            }
            self.velocity = [0.0; 3];
        }
    }

    /// FUN_14053ca30 (ACTION_SKATEBOARDJUMP vt+0x38), FUN_1403cb680 without
    /// its glide block and with DAT_142b59448 as the cut height.
    fn update_jump(&mut self, frame: &Frame, rail: Option<&mut (dyn Rail + '_)>) {
        self.grind_offer(rail);
        if self.ended(frame) {
            return;
        }
        let t = self.arc.t;
        if k::CUT_AFTER < t && t < self.arc.rise && frame.head_bump {
            self.fall_now(frame);
            self.jump_height(0.0, frame);
            self.held = false;
            self.released = false;
        }
        let t = self.arc.t;
        if !(self.released && k::CUT_AFTER < t && t < self.arc.rise - k::FALL_LEAD) {
            if self.fall_armed && 0 <= self.fall_motion && self.arc.rise <= t + k::FALL_LEAD {
                self.fall_now(frame);
                self.variable = false;
            }
        } else {
            self.fall_now(frame);
            let h = self.cut_height;
            self.jump_height(h, frame);
            self.released = false;
        }
        if k::WALL_STOP < len(flat(frame.wall_push)) {
            self.combo_off();
        }
    }

    /// FUN_14053cdf0 (mode 0x31 vt+0x28): the fall motion over 8.
    fn fall_now(&mut self, frame: &Frame) {
        let f = self.fall_motion;
        if frame.window() && self.motion != f && -1 < f {
            self.play(f, 8.0);
        }
        self.fall_armed = false;
    }

    /// FUN_14053c880 (ACTION_SKATEBOARDEDGE vt+0x38).
    fn update_edge(&mut self, frame: &Frame, rail: Option<&mut (dyn Rail + '_)>) {
        if self.ended(frame) {
            return;
        }
        let Some(rail) = rail else { return };
        let mut dir =
            rail.follow_direction(self.position, self.facing(), k::GRIND_SPEED, k::GRIND_BLEND);
        normalize(&mut dir);
        self.request_dir = dir;
        self.request_speed = k::GRIND_SPEED;
        // FUN_1403b6420: face along it at once.
        self.yaw = dir[0].atan2(dir[2]);
        if self.new_rail {
            if 0.0 <= self.grind_tick || self.motion != motion::GRIND {
                self.grind_tick -= k::DT;
            } else {
                self.add_points(1, k::COMBO_TIME);
                self.grind_tick = k::GRIND_TICK;
            }
        }
        let d = flat(sub(self.rail_end, self.position));
        if dot(d, d) < k::GRIND_END_SQ {
            self.ollie(false, frame, false);
        }
    }

    /// FUN_14053d4f0 (ACTION_SKATEBOARDEDGE vt+0x08).
    fn enter_edge(&mut self, rail_id: u64) {
        self.skate_state = 3;
        let same = rail_id == self.last_rail;
        self.new_rail = !same;
        self.last_rail = rail_id;
        if !same {
            self.add_points(k::NEW_RAIL_POINTS, k::COMBO_TIME);
        } else {
            self.combo_off();
        }
        self.grind_tick = k::GRIND_TICK;
    }

    /// FUN_14053cbd0 (ACTION_SKATEBOARDRIDEEDGE vt+0x38).
    fn update_ride_edge(&mut self, frame: &Frame, rail: Option<&mut (dyn Rail + '_)>) {
        if self.ended(frame) {
            return;
        }
        let Some(rail) = rail else { return };
        self.hop_timer += k::DT;
        let p = rail.position();
        let snap = k::HOP_TIME < self.hop_timer || {
            let y = self.position[1];
            let near = flat(sub(self.position, p));
            y - k::HOP_Y_WINDOW < p[1]
                && p[1] < y + k::HOP_Y_WINDOW
                && dot(near, near) < k::HOP_SNAP_SQ
        };
        if snap {
            self.position = p;
            self.events.push(Event::Snap(p));
            let id = rail.id();
            self.set_mode(Mode::Edge, frame);
            self.enter_edge(id);
        }
    }

    /// FUN_1403b89a0's sampling of vt+0x40, then the ground transitions
    /// FUN_1403b9090 makes [I: simplified to a floor query].
    fn physics(&mut self, frame: &Frame, ground: &dyn Ground, rail: Option<&mut (dyn Rail + '_)>) {
        self.sampler_timer -= k::DT;
        if self.sampler_timer < 0.0 {
            let dt = k::PHYSICS_STEP;
            let out = match self.mode {
                Mode::Ride => self.velocity_ride(dt),
                Mode::Jump => self.velocity_jump(dt),
                Mode::Edge => self.steer(dt, 0.0, 0.0),
                Mode::RideEdge => self.velocity_ride_edge(rail),
                Mode::Off { .. } => [0.0; 3],
            };
            self.sampler_velocity = scale(out, 1.0 / k::PHYSICS_STEP);
            self.sampler_timer += k::PHYSICS_STEP;
        }
        let d = scale(self.sampler_velocity, k::DT);
        let from = self.position;
        let airborne = self.mode.air();
        let (feet, on_floor) = ground.settle(from, add(from, d), airborne);
        self.moved = sub(feet, from);
        self.position = feet;
        match self.mode {
            Mode::Ride => {
                if !on_floor {
                    // FUN_14053cdb0 (vt+0x28): vt+0x20 with 0, bit 26.
                    self.jump_height(0.0, frame);
                }
            }
            Mode::Jump | Mode::Edge if on_floor && 0.0 <= d[1] => {
                if self.mode == Mode::Jump {
                    self.land_jump(frame);
                } else if frame.window() && self.motion != motion::GRIND {
                    // FUN_14053d0e0
                    self.play(motion::GRIND, 0.0);
                }
            }
            _ => {}
        }
    }

    /// FUN_14053d160 (mode 0x31 vt+0x30).
    fn land_jump(&mut self, frame: &Frame) {
        let l = self.land_motion;
        if -1 < l {
            self.play(l, 0.0);
        }
        self.queue(motion::STAND, 0.0);
        self.velocity[1] = 0.0;
        self.set_mode(Mode::Ride, frame);
        self.combo_off();
    }

    /// FUN_1403b7ad0: toward the request keeping `pull` of the velocity, or
    /// (no request) the velocity times `drag`; returns velocity * dt.
    fn steer(&mut self, dt: f32, pull: f32, drag: f32) -> V3 {
        if self.request_speed <= 0.0 {
            self.velocity = scale(self.velocity, drag);
        } else {
            let target = scale(self.request_dir, self.request_speed);
            // FUN_140141ae0(out, vel, target, pull) = target*(1-pull) + vel*pull
            self.velocity = add(scale(target, 1.0 - pull), scale(self.velocity, pull));
        }
        scale(self.velocity, dt)
    }

    /// FUN_14053c0d0 (ACTION_SKATEBOARD vt+0x40).
    fn velocity_ride(&mut self, dt: f32) -> V3 {
        let cos_skid = k::SKID_COS_ANGLE.cos();
        if 0.0 < self.request_speed {
            // FUN_1403b9f70: turn by at most turn * 2.
            let limit = self.params.turn * k::PHYSICS_STEP;
            let want = self.request_dir[0].atan2(self.request_dir[2]);
            let diff = wrap(want - self.yaw);
            self.yaw = if limit < diff {
                wrap(self.yaw + limit)
            } else if diff < -limit {
                wrap(self.yaw - limit)
            } else {
                want
            };
            let f = self.facing();
            let l = len(self.velocity);
            self.velocity = scale(f, l);
            self.request_dir = f;
        }
        let mut d = self.velocity;
        normalize(&mut d);
        let c = dot(d, self.facing());
        let loss = if c.abs() < cos_skid {
            k::SKID_LOSS
        } else {
            k::ROLL_LOSS
        };
        self.steer(dt, k::RIDE_PULL, 1.0 - loss)
    }

    /// FUN_14053c300 -> FUN_1403cb100 with 0.9 / 0.985.
    fn velocity_jump(&mut self, dt: f32) -> V3 {
        self.velocity[1] = 0.0;
        self.arc.t += dt;
        let mut out = self.steer(dt, k::AIR_PULL, k::AIR_DRAG);
        let target = self.arc.target();
        let dy = (target - self.position[1]).min(dt * self.params.fall_max);
        out[1] = dy;
        out
    }

    /// FUN_14053c340 (ACTION_SKATEBOARDRIDEEDGE vt+0x40): the point
    /// `start + (rail - start) * sin(s * pi * 1.75)`, s = timer / 10, less
    /// the position.
    fn velocity_ride_edge(&mut self, rail: Option<&mut (dyn Rail + '_)>) -> V3 {
        let Some(rail) = rail else { return [0.0; 3] };
        let s = self.hop_timer / k::HOP_TIME;
        let h = (((s * std::f32::consts::PI) as f64) * k::HOP_PHASE) as f32;
        let h = h.sin();
        let to = sub(rail.position(), self.hop_start);
        let at = add(self.hop_start, scale(to, h));
        sub(at, self.position)
    }
}

/// The board script's trick table (F_TT010*.bdx trigger 11 -> its command
/// switch): command, trick motion (None: none), queued motion, points, and
/// the extra the script's thread adds every `every` frames while the trick
/// motion keeps playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trick {
    pub command: u16,
    pub motion: Option<i32>,
    pub blend: f32,
    pub then: Option<i32>,
    pub points: i32,
    pub hold: Option<(i32, f32)>,
}

pub const TRICKS: [Trick; 9] = [
    Trick {
        command: 343,
        motion: Some(263),
        blend: 0.0,
        then: None,
        points: 20,
        hold: None,
    },
    Trick {
        command: 509,
        motion: Some(266),
        blend: 0.0,
        then: Some(252),
        points: 10,
        hold: None,
    },
    Trick {
        command: 510,
        motion: Some(255),
        blend: 0.0,
        then: None,
        points: 40,
        hold: None,
    },
    Trick {
        command: 512,
        motion: Some(267),
        blend: 0.0,
        then: Some(256),
        points: 30,
        hold: None,
    },
    Trick {
        command: 513,
        motion: Some(265),
        blend: 0.0,
        then: None,
        points: 50,
        hold: Some((20, 12.0)),
    },
    Trick {
        command: 514,
        motion: Some(268),
        blend: 0.0,
        then: Some(256),
        points: 40,
        hold: None,
    },
    Trick {
        command: 515,
        motion: Some(270),
        blend: 8.0,
        then: None,
        points: 0,
        hold: Some((5, 6.0)),
    },
    Trick {
        command: 450,
        motion: Some(264),
        blend: 0.0,
        then: Some(252),
        points: 40,
        hold: None,
    },
    Trick {
        command: 523,
        motion: None,
        blend: 0.0,
        then: None,
        points: 0,
        hold: None,
    },
];

/// Spin (512) scores 200 instead of 30 out of the grind (269) or the
/// handstand (270).
pub fn spin_points(current_motion: i32) -> i32 {
    if current_motion == 269 || current_motion == 270 {
        200
    } else {
        30
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat(f32);
    impl Ground for Flat {
        fn floor(&self, _: f32, _: f32, _: f32) -> Option<f32> {
            Some(self.0)
        }
    }

    /// A straight rail along +z at height `y`.
    struct Line {
        y: f32,
        z0: f32,
        z1: f32,
        at: f32,
        forward: bool,
    }
    impl Rail for Line {
        fn id(&self) -> u64 {
            7
        }
        fn reset_to(&mut self, p: V3) {
            self.at = p[2].clamp(self.z0, self.z1);
        }
        fn position(&self) -> V3 {
            [0.0, self.y, self.at]
        }
        fn direction(&self) -> V3 {
            [0.0, 0.0, 1.0]
        }
        fn first_point(&self) -> V3 {
            [0.0, self.y, self.z0]
        }
        fn last_point(&self) -> V3 {
            [0.0, self.y, self.z1]
        }
        fn set_forward(&mut self, f: bool) {
            self.forward = f;
        }
        fn follow_direction(&mut self, p: V3, _: V3, ahead: f32, _: f32) -> V3 {
            self.reset_to(p);
            let s = if self.forward { 1.0 } else { -1.0 };
            let mut d = sub([0.0, self.y, self.at + s * ahead], p);
            normalize(&mut d);
            d
        }
    }

    fn record() -> Params {
        Params {
            walk: 4.0,
            run: 8.0,
            jump: 40.0,
            turn: 0.2,
            fall_max: 30.0,
        }
    }

    fn riding() -> Frame {
        Frame {
            ranges: (1 << 14) | 0x1c | 0x2,
            board_attached: true,
            ..Frame::default()
        }
    }

    #[test]
    fn mounting_enters_ride_and_stands() {
        let mut r = Rider::new([0.0; 3], 0.0, record());
        let e = r.mount(&riding());
        assert_eq!(r.mode, Mode::Ride);
        assert_eq!(r.skate_state, 1);
        assert_eq!(r.params.jump, 385.0);
        assert!(e.contains(&Event::Motion {
            rider: 0xfc,
            board: Some(0x97),
            blend: 0.0,
            queued: false,
            capture: true
        }));
    }

    #[test]
    fn pushing_reaches_slow_then_fast_speed() {
        let mut r = Rider::new([0.0; 3], 0.0, record());
        let f = riding();
        r.mount(&f);
        let input = Input {
            stick: [0.0, 1.0],
            ..Input::default()
        };
        for _ in 0..40 {
            r.step(&input, &f, &Flat(0.0), None);
        }
        assert_eq!(r.params.run, k::FAST_SPEED);
        assert_eq!(r.motion, motion::ROLL);
        // Converges on 20 per tick along +z.
        assert!((r.velocity[2] - 20.0).abs() < 0.01, "{:?}", r.velocity);
    }

    #[test]
    fn coasting_loses_one_and_a_half_percent_per_step() {
        let mut r = Rider::new([0.0; 3], 0.0, record());
        let f = riding();
        r.mount(&f);
        r.velocity = [0.0, 0.0, 10.0];
        r.moved = [0.0, 0.0, 10.0];
        r.motion = motion::ROLL;
        let out = r.velocity_ride(2.0);
        assert!((r.velocity[2] - 9.85).abs() < 1e-4);
        assert!((out[2] - 19.7).abs() < 1e-3);
        // Sideways it skids at 10 %.
        r.velocity = [10.0, 0.0, 0.0];
        r.velocity_ride(2.0);
        assert!((r.velocity[0] - 9.0).abs() < 1e-4);
    }

    #[test]
    fn ollie_waits_for_takeoff_and_rises_385() {
        let mut r = Rider::new([0.0; 3], 0.0, record());
        let f = riding();
        r.mount(&f);
        // The ollie motion's own ranges: a window (bit 4), not bit 2.
        let air = Frame {
            ranges: (1 << 14) | 0x10,
            ..f
        };
        let e = r.step(
            &Input {
                jump: true,
                ..Input::default()
            },
            &air,
            &Flat(0.0),
            None,
        );
        assert!(e.contains(&Event::Signal { code: 0x8c, arg: 1 }));
        assert_eq!(r.motion, motion::OLLIE);
        assert_eq!(r.mode, Mode::Ride);
        let t = Frame {
            takeoff: true,
            ..air
        };
        r.step(&Input::default(), &t, &Flat(0.0), None);
        assert_eq!(r.mode, Mode::Jump);
        assert_eq!(r.skate_state, 2);
        let mut top = 0.0f32;
        for _ in 0..200 {
            r.step(&Input::default(), &air, &Flat(0.0), None);
            top = top.min(r.position[1]);
            if r.mode == Mode::Ride {
                break;
            }
        }
        assert!((top + 385.0).abs() < 2.0, "apex {top}");
        assert_eq!(r.mode, Mode::Ride);
    }

    #[test]
    fn combo_window_ends_with_signal_0x97() {
        let mut r = Rider::new([0.0; 3], 0.0, record());
        r.mount(&riding());
        r.add_points(10, 3.0);
        assert_eq!(r.combo, Some(3.0));
        r.combo_tick();
        r.combo_tick();
        r.combo_tick();
        assert!(r.events.contains(&Event::Signal { code: 0x97, arg: 0 }));
    }

    #[test]
    fn grind_offer_hop_snap_and_new_rail_points() {
        let mut r = Rider::new([100.0, 0.0, 0.0], 0.0, record());
        let f = riding();
        r.mount(&f);
        let mut line = Line {
            y: -50.0,
            z0: -100.0,
            z1: 2000.0,
            at: 0.0,
            forward: true,
        };
        let e = r.step(&Input::default(), &f, &Flat(0.0), Some(&mut line));
        assert!(e.contains(&Event::OfferGrind));
        r.ride_edge(&mut line, &f);
        assert_eq!(r.mode, Mode::RideEdge);
        let mut snapped = false;
        for _ in 0..12 {
            let e = r.step(&Input::default(), &f, &Flat(0.0), Some(&mut line));
            if e.contains(&Event::Signal {
                code: 0x8c,
                arg: 20,
            }) {
                snapped = true;
                break;
            }
        }
        assert!(snapped);
        assert_eq!(r.mode, Mode::Edge);
        assert_eq!(r.skate_state, 3);
        // Grinds at 24 per tick along the rail.
        for _ in 0..4 {
            r.step(&Input::default(), &f, &Flat(0.0), Some(&mut line));
        }
        assert!((len(r.velocity) - 24.0).abs() < 1e-3);
    }

    #[test]
    fn losing_range_14_ends_the_ride() {
        let mut r = Rider::new([0.0; 3], 0.0, record());
        r.mount(&riding());
        let f = Frame {
            ranges: 0x1c,
            board_attached: true,
            ..Frame::default()
        };
        r.step(&Input::default(), &f, &Flat(0.0), None);
        assert_eq!(r.mode, Mode::Off { airborne: false });
        assert_eq!(r.params, record());
    }

    #[test]
    fn edge_jump_cleans_nan_and_sets_follow_motions() {
        let mut r = Rider::new([0.0; 3], 0.0, record());
        r.mount(&riding());
        r.edge_jump([f32::NAN, 200.0, 1.0, 5.0], 255);
        assert_eq!((r.fall_motion, r.land_motion), (256, 257));
        assert!(r.pending_takeoff);
        assert_eq!(r.takeoff_velocity, Some([0.0, 0.0, 5.0]));
    }

    #[test]
    fn spin_scores_200_out_of_a_grind() {
        assert_eq!(spin_points(269), 200);
        assert_eq!(spin_points(255), 30);
    }
}
