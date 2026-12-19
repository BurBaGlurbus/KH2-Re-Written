//! A gummi enemy's object script (its model archive's type-3 entry) on the
//! field's interpreter (`enemy::script`): the gummi object makes its
//! instance with the field's FUN_1403e1730 (FUN_1401e4220, obj+0x3a0), runs
//! OBJ_INIT once with the object and OBJ_MAIN every frame. Scripts reach the
//! object through their work area: the wrappers of call table 3 read the
//! object's handle at the work area's +4 (OBJ_INIT puts it there).
//!
//! Table 3 here is the calls G_EX200 makes; a program that makes others is
//! not run (`BUILT`).
use enemy::script::{self, Exit, Fault, Host, Instance, Memory, Slot, TAG_FLT, TAG_INT, Thread};

use crate::enemy::Enemy;

/// The handle the script is given for its object, and the first of its
/// weapons' handles.
const OBJECT: u32 = 0x6000_0100;
/// The player's ship as 3:44 hands it (FUN_1401fd150). Like every gummi
/// object it holds its own handle at +4, so it can stand where a work area
/// does.
const SHIP: u32 = 0x6000_0200;
const WEAPONS: u32 = 0x6000_1000;
/// The instruction budget of one run (a runaway loop stops there).
const BUDGET: u64 = 200_000;

/// The calls carried out: (table, index, flags as the table holds them:
/// low bits the argument count, bit 30 a result).
pub const BUILT: [(u16, u16, u32); 92] = [
    (0, 3, 0x4000_0000),
    (0, 4, 0x4000_0002),
    (0, 5, 0x4000_0002),
    (0, 7, 0x4000_0001),
    (0, 23, 0x4000_0001),
    (0, 43, 0x4000_0001),
    (0, 78, 0x4000_0003),
    (0, 83, 0x4000_0003),
    (0, 84, 0x4000_0002),
    (3, 1, 0x4000_0003),
    (3, 27, 0x1),
    (3, 30, 0x1),
    (3, 38, 0x4000_0001),
    (3, 2, 0x1),
    (3, 29, 0x4000_0001),
    (3, 34, 0x1),
    (0, 16, 0x4000_0001),
    (0, 17, 0x4000_0001),
    (0, 18, 0x4000_0002),
    (3, 6, 0x4000_0007),
    (3, 11, 0x2),
    (3, 18, 0x4000_0002),
    (3, 25, 0x2),
    (3, 43, 0x2),
    (3, 44, 0x4000_0000),
    (3, 45, 0x1),
    (3, 53, 0x4000_0004),
    (3, 60, 0x2),
    (3, 61, 0x2),
    (3, 63, 0x2),
    (3, 66, 0x4000_0001),
    (3, 67, 0x4000_0001),
    (3, 86, 0x4000_0001),
    (3, 87, 0x1),
    (3, 88, 0x1),
    (3, 89, 0x1),
    (3, 90, 0x4000_0001),
    (3, 93, 0x4),
    (3, 94, 0x4),
    (3, 95, 0x4000_0001),
    (3, 98, 0x4000_0001),
    (3, 106, 0x2),
    (3, 113, 0x2),
    (3, 114, 0x1),
    (3, 135, 0x1),
    (3, 166, 0x1),
    (3, 167, 0x4000_0001),
    (3, 119, 0x4000_0001),
    (3, 123, 0x4000_0001),
    (3, 126, 0x3),
    (3, 127, 0x4000_0001),
    (3, 128, 0x4),
    (3, 130, 0x4000_0001),
    (3, 131, 0x4000_0002),
    (3, 132, 0x4000_0002),
    (3, 162, 0x1),
    (3, 163, 0x1),
    (3, 172, 0x2),
    (3, 69, 0x4000_0001),
    (3, 80, 0x4000_0001),
    (3, 96, 0x1),
    (3, 129, 0x4),
    (3, 4, 0x4000_0002),
    (3, 5, 0x4000_0001),
    (3, 7, 0x4000_0005),
    (3, 8, 0x2),
    (3, 9, 0x4000_0002),
    (3, 10, 0x1),
    (3, 17, 0x1),
    (3, 23, 0x3),
    (3, 24, 0x1),
    (3, 32, 0x3),
    (3, 35, 0x3),
    (3, 37, 0x3),
    (3, 39, 0x4000_0001),
    (3, 73, 0x4000_0001),
    (3, 74, 0x4000_0001),
    (3, 75, 0x4000_0001),
    (3, 76, 0x4000_0001),
    (3, 77, 0x4000_0001),
    (3, 78, 0x4000_0001),
    (3, 79, 0x4000_0001),
    (0, 6, 0x4000_0001),
    (0, 13, 0x4000_0002),
    (0, 36, 0x4000_0002),
    (0, 82, 0x4000_0002),
    (3, 52, 0x4000_0005),
    (3, 57, 0x2),
    (3, 85, 0x4000_0003),
    (3, 124, 0x2),
    (3, 125, 0x4000_0001),
    (3, 175, 0x1),
];

fn flags(table: u16, index: u16) -> Option<u32> {
    BUILT
        .iter()
        .find(|b| b.0 == table && b.1 == index)
        .map(|b| b.2)
}

/// A weapon (0xa8 bytes, FUN_1401f07c0) made by call 3:7 (FUN_140215450 ->
/// FUN_1401f2380), in the script's frame (+Y down).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weapon {
    /// +0x92: the kind (FUN_1401f0340's missile record).
    pub kind: i32,
    /// +8, +0x18: where on the object it sits and where it points.
    pub offset: [f32; 4],
    pub direction: [f32; 4],
    /// The fifth argument (FUN_1401f0340's record takes it at +8).
    pub speed: f32,
    /// +0x90: the group call 3:8 fires.
    pub group: u8,
    /// +0x9c: 1 fire asked, 4 bursts, 8 spreads.
    pub flags: u32,
    /// 3:24: +0x6c, the missile record's +0x1c (its copy at +0x50): the
    /// shots live in the rail's space.
    pub rail_local: bool,
    /// 3:23: +0x80 and +0x93.
    pub burst: (f32, u8),
    /// 3:32: +0x95 and +0x96 (count, degrees apart).
    pub spread: (u8, u8),
    /// +0x94: reset by a fire while bursting.
    pub burst_count: u8,
    /// +0x84: the burst timer.
    pub burst_timer: f32,
    /// 3:43 (FUN_1401f2680): +0x88 the reload, +0x8c its timer.
    pub reload: f32,
    pub reload_left: f32,
    /// 3:6: the joint it sits on (+0x40, +0x44).
    pub joint: Option<(i32, i32)>,
    /// 3:25: +0x97 (flag 0x10).
    pub option: u8,
}

/// One shot a weapon fired (FUN_1401f1110 -> FUN_1401f0c50): its weapon,
/// the missile record it takes (FUN_1401f0340: kind 0x21..0x25 are records
/// 0..4) with the weapon's speed, and its turn about the object's up axis
/// (radians) for a spread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volley {
    pub weapon: usize,
    pub record: Option<i32>,
    pub speed: f32,
    pub turn: f32,
}

impl Weapon {
    /// FUN_1401f1110: the shots of one fire, one per spread entry.
    fn fire(&self, weapon: usize, out: &mut Vec<Volley>) {
        let record = (0x21..=0x25)
            .contains(&self.kind)
            .then_some(self.kind - 0x21);
        let shot = |turn: f32| Volley {
            weapon,
            record,
            speed: self.speed,
            turn: turn.to_radians(),
        };
        if self.flags & 8 == 0 {
            out.push(shot(0.));
            return;
        }
        let (count, apart) = (u32::from(self.spread.0), f32::from(self.spread.1));
        for k in 0..count {
            let turn = if count & 1 == 0 {
                // An even spread: half a step off the middle, both ways
                // (DAT_140623c48 = -1 on the even ones).
                let t = (k / 2) as f32 * apart + apart * 0.5;
                if k & 1 == 0 { -t } else { t }
            } else if k == 0 {
                0.
            } else {
                let n = k.div_ceil(2) as f32;
                if k & 1 == 0 { -n * apart } else { n * apart }
            };
            out.push(shot(turn));
        }
    }

    /// FUN_1401f0f00 for a frame (no reload: FUN_1401f2380 zeroes it):
    /// a request fires once, or for a burst gun its burst, one each
    /// `burst.0` frames.
    fn tick(&mut self, weapon: usize, dt: f32, out: &mut Vec<Volley>) {
        // The reload: counted down while a fire is asked, set again when
        // none is (FUN_1401f0f00's tail), and it holds the fire.
        let asked = self.flags & 1 != 0;
        let ready = self.reload_left <= 0.;
        self.reload_left = if asked {
            (self.reload_left - dt).max(0.)
        } else {
            self.reload
        };
        if !asked || !ready {
            return;
        }
        if self.flags & 4 == 0 {
            self.flags &= !1;
            self.fire(weapon, out);
            return;
        }
        self.burst_timer -= dt;
        if self.burst_timer > 0. {
            return;
        }
        loop {
            if self.burst.1 <= self.burst_count {
                self.burst_count = 0;
                self.burst_timer = 0.;
                self.flags &= !1;
                break;
            }
            self.fire(weapon, out);
            self.burst_count += 1;
            self.burst_timer = self.burst.0;
            if self.burst.0 > 0. {
                break;
            }
        }
    }
}

/// What the script did to its object.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// obj+0xd0 (the motion player at +0xb8, its +0x18): the motion asked.
    pub motion: i32,
    /// The motion player's queue (FUN_140216ab0: four entries).
    pub queued: Vec<(i32, f32)>,
    /// obj+0x28: the facing 3:10 turns to the ship.
    pub facing: [f32; 3],
    pub weapons: Vec<Weapon>,
    /// Fire requests made (3:8 reaching a weapon of its group).
    pub fired: u32,
    /// 3:96: obj+0x48 zeroed.
    pub stopped: bool,
    /// obj+0x48: 3:18's direction and value.
    pub velocity: [f32; 4],
    /// obj+0x1f8 bits 3:34 sets ([U] what they change is not traced); bit
    /// 1 is 3:45's: the object's place is kept in the rail's frame.
    pub flags_1f8: u32,
    /// obj+0x470 bits 3:30 sets ([U] the same).
    pub flags_470: u32,
    /// obj+0x3dc: 3:113's `-1 / v` (DAT_140623c48 = -1). [U] What reads it
    /// is not traced.
    pub rate_3dc: f32,
    /// obj+0x18: the place at the start of the last update (FUN_1401e7880
    /// copies obj+8 there), for 3:127.
    pub last_place: Option<[f32; 3]>,
    /// 3:126's gb::CAPTURE_BONE records (FUN_140206ba0): the bone and the
    /// offset. [U] Their reader is not traced.
    pub capture_bones: Vec<(i32, [f32; 4])>,
    /// 3:93 / 3:94's records on the list DAT_140aee728 (64 at most,
    /// FUN_1401f6890): the kind (1 / 0), a value, a place, a value.
    /// [U] Their reader is not traced.
    pub marks: Vec<(u8, u32, [f32; 4], u32)>,
    /// obj+0x58 (w obj+0x64), which 3:124 sets with w 0 and 3:125 reads
    /// (FUN_1401e76c0 / FUN_1401e6ca0). [U] What else reads it is not traced.
    pub vector_58: [f32; 4],
}

/// What one run did, for the flight's log.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Weapon {
        kind: i32,
    },
    Fire {
        weapons: u32,
    },
    Leave,
    /// 3:172: a sound (`bank * 1000 + id`) at the object's place.
    Sound {
        id: i32,
        position: [f32; 3],
    },
    /// 3:106: the ship is knocked back along a way (FUN_1401fd7e0), in the
    /// rail's frame.
    ShipKnock {
        direction: [f32; 3],
    },
    /// 3:114: the enemy's score and the ship's share of it (FUN_1402144f0).
    Reward,
    /// 3:175 (FUN_140229220): the map's draw group off: DAT_140abcbd8's bit
    /// cleared, the map objects of the group hidden (FUN_14016ecb0 sets their
    /// +0x180 bit 2) and its effects stopped (FUN_1402c65a0).
    MapGroupOff {
        group: u8,
    },
    /// 3:135: prize drops, by kind (0 and 2) and count (FUN_140214570).
    Prizes {
        kind0: u8,
        kind2: u8,
    },
    /// 3:166: a carried treasure (obj+0x21c) drops: the treasure, or the
    /// prizes of 3:135 when the save has it (FUN_1402146a0).
    Treasure {
        carried: u32,
        kind0: u8,
        kind2: u8,
    },
}

/// One enemy's running script.
#[derive(Clone, Debug)]
pub struct Scripted {
    instance: Instance,
    main: Option<Thread>,
    pub state: State,
    pub fault: Option<Fault>,
}

/// The world a call sees.
pub struct Frame<'a> {
    pub enemy: &'a mut Enemy,
    /// The ship's place (stage space).
    pub ship: [f32; 3],
    /// `DAT_140717480`.
    pub frame_time: f32,
    /// Script table 2.
    pub paths: &'a [crate::path::Path],
    /// The rail's frame to the stage's (a path with flags bit 0), and back.
    pub on_rail: &'a dyn Fn([f32; 3]) -> [f32; 3],
    pub to_rail: &'a dyn Fn([f32; 3]) -> [f32; 3],
    /// The rail's frame of the frame before (its +0x5c, which
    /// FUN_1401e8a30 copies from +0x1c before it moves) to the stage's.
    pub on_rail_before: &'a dyn Fn([f32; 3]) -> [f32; 3],
    /// The scripts' shared random generator (DAT_1407535c0).
    pub rng: &'a mut enemy::world::Lcg,
    /// The motion player (obj+0xb8): frames since the current motion
    /// started, and its length when the object's model is loaded.
    pub motion_frame: f32,
    pub motion_length: Option<f32>,
    /// obj+0x448: the object's `gumibattle/enemyparam.bin` record.
    pub record: Option<[u8; 64]>,
}

/// What a call's object handle names.
enum Target {
    Object,
    Ship,
}

struct Calls<'a, 'b> {
    frame: &'a mut Frame<'b>,
    state: &'a mut State,
    events: Vec<Event>,
    /// DAT_14072fe50: the 16-byte cell 3:66 answers with.
    cell: [[f32; 4]; 8],
}

/// Where the script reads `cell`: one 16-byte cell for the place calls
/// (DAT_14072fe50), then 0:4's and 0:5's own.
const CELL: u32 = 0x6000_2000;

/// DAT_1405b4d30: 2^-32.
const RANDOM_SCALE: f32 = 2.328_306_4e-10;

impl Scripted {
    /// obj+0x1f8 bit 1 (3:45): the object's place lives in the rail's
    /// frame (FUN_1401e7580), so it travels with the rail.
    pub fn on_rail(&self) -> bool {
        self.state.flags_1f8 & 2 != 0
    }

    /// OBJ_INIT with the object, then OBJ_MAIN made for the next frames.
    /// `None` when the payload is no program.
    pub fn start(payload: &[u8], frame: &mut Frame<'_>) -> Option<(Self, Vec<Event>)> {
        let mut instance = Instance::new(1, payload)?;
        let mut me = Scripted {
            main: None,
            state: State::default(),
            fault: None,
            instance: Instance::placeholder(),
        };
        let mut calls = Calls {
            frame,
            state: &mut me.state,
            events: Vec::new(),
            cell: [[0.; 4]; 8],
        };
        let init = instance.trigger(enemy::object::INIT);
        if init > 0 {
            let mut t = Thread::new(&instance, 2, init, &[Slot::address(OBJECT)]);
            if let Exit::Fault(f) = script::run(&mut instance, &mut t, &mut calls, BUDGET) {
                me.fault = Some(f);
            }
        }
        let events = calls.events;
        let main = instance.trigger(enemy::object::MAIN);
        if main > 0 && me.fault.is_none() {
            me.main = Some(Thread::new(&instance, 0, main, &[]));
        }
        me.instance = instance;
        Some((me, events))
    }

    /// OBJ_MAIN for one frame.
    pub fn tick(&mut self, frame: &mut Frame<'_>) -> Vec<Event> {
        let Some(main) = self.main.as_mut() else {
            return Vec::new();
        };
        let mut calls = Calls {
            frame,
            state: &mut self.state,
            events: Vec::new(),
            cell: [[0.; 4]; 8],
        };
        let exit = script::tick_tree(&mut self.instance, main, &mut calls, BUDGET);
        let events = calls.events;
        // FUN_1401e7880 copies obj+8 to obj+0x18 after the script's turn.
        self.state.last_place = Some(frame.enemy.position);
        match exit {
            Exit::Halt => {}
            Exit::Fault(f) => {
                self.fault = Some(f);
                self.main = None;
            }
            _ => {
                if main.finished() {
                    self.main = None;
                }
            }
        }
        events
    }

    /// The object's weapons for a frame (their gb::GUN updates): the shots
    /// they fire.
    pub fn guns(&mut self, dt: f32) -> Vec<Volley> {
        let mut out = Vec::new();
        for (k, w) in self.state.weapons.iter_mut().enumerate() {
            w.tick(k, dt, &mut out);
        }
        out
    }

    pub fn running(&self) -> bool {
        self.main.is_some()
    }
}

impl Calls<'_, '_> {
    /// The wrappers' `FUN_1404ad270(*(work + 4))`: the object.
    fn object(&self, m: &Memory<'_>, work: Slot) -> Result<(), Fault> {
        match self.target(m, work)? {
            Target::Object => Ok(()),
            Target::Ship => Err(Fault::Memory(work.value)),
        }
    }

    /// The object a call names: this script's own, or the ship (3:44).
    fn target(&self, m: &Memory<'_>, work: Slot) -> Result<Target, Fault> {
        let at = work.value.wrapping_add(4);
        match m.read_u32(at) {
            Some(OBJECT) => Ok(Target::Object),
            Some(SHIP) => Ok(Target::Ship),
            _ => Err(Fault::Memory(at)),
        }
    }

    fn weapon(&mut self, handle: u32) -> Result<&mut Weapon, Fault> {
        handle
            .checked_sub(WEAPONS)
            .and_then(|k| self.state.weapons.get_mut(k as usize))
            .ok_or(Fault::Memory(handle))
    }

    fn param_byte(&self, at: usize) -> Slot {
        Slot::int(i32::from(self.frame.enemy.params[at]))
    }

    fn param_float(&self, at: usize) -> Slot {
        let b = &self.frame.enemy.params;
        Slot::float(f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]))
    }
}

/// A vector with its NaN lanes zeroed (`read_sanitized`).
fn sanitized(m: &Memory<'_>, handle: u32) -> Result<[f32; 4], Fault> {
    Ok(vector(m, handle)?.map(|c| if c.is_nan() { 0. } else { c }))
}

fn vector(m: &Memory<'_>, handle: u32) -> Result<[f32; 4], Fault> {
    let mut v = [0f32; 4];
    for (k, lane) in v.iter_mut().enumerate() {
        let at = handle.wrapping_add(4 * k as u32);
        *lane = m.read_f32(at).ok_or(Fault::Memory(at))?;
    }
    Ok(v)
}

fn int(s: Slot) -> i32 {
    if s.tag == TAG_FLT {
        s.as_float() as i32
    } else {
        s.as_int()
    }
}

fn float(s: Slot) -> f32 {
    if s.tag == TAG_INT {
        s.as_int() as f32
    } else {
        s.as_float()
    }
}

impl Host for Calls<'_, '_> {
    fn frame_time(&self) -> f32 {
        self.frame.frame_time
    }

    fn peek(&self, address: u32) -> Option<u32> {
        if address == SHIP + 4 {
            return Some(SHIP);
        }
        let k = address.checked_sub(CELL)? as usize;
        k.is_multiple_of(4)
            .then(|| self.cell.get(k / 16).map(|c| c[(k % 16) / 4].to_bits()))
            .flatten()
    }

    fn trap_flags(&self, table: u16, index: u16) -> Option<u32> {
        flags(table, index)
    }

    fn trap(
        &mut self,
        m: &mut Memory<'_>,
        table: u16,
        index: u16,
        args: &mut [Slot; 16],
    ) -> Result<(), Fault> {
        match (table, index) {
            // trap_frametime.
            (0, 3) => args[0] = Slot::float(self.frame.frame_time),
            // trap_vector_add / trap_vector_sub (FUN_14013fce0 /
            // FUN_14013fd20), into their own cells.
            (0, 4) | (0, 5) => {
                let a = sanitized(m, args[0].value)?;
                let b = sanitized(m, args[1].value)?;
                let k = usize::from(index - 3);
                self.cell[k] =
                    std::array::from_fn(|i| if index == 4 { b[i] + a[i] } else { a[i] - b[i] });
                args[0] = Slot::address(CELL + 16 * k as u32);
            }
            // trap_vector_normalize: in place, the length in w, answered.
            (0, 7) => {
                let h = args[0].value;
                let v = vector(m, h)?;
                let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                if len != 0. {
                    for (k, lane) in v.iter().take(3).enumerate() {
                        m.write_f32(h + 4 * k as u32, lane / len);
                    }
                }
                m.write_f32(h + 12, len);
                args[0] = Slot::float(len);
            }
            // trap_absf.
            (0, 23) => args[0] = Slot::float(float(args[0]).abs()),
            // trap_fixrad (FUN_14041e5e0): the angle wrapped (FUN_1403b6f20),
            // 0 when not finite.
            (0, 43) => {
                let a = float(args[0]);
                args[0] = Slot::float(if a.is_finite() {
                    enemy::traps::math::wrap_angle(a)
                } else {
                    0.
                });
            }
            // trap_vector_inter (FUN_14041d490 -> FUN_140140230): the
            // second vector times 1 - t plus the first times t, into its
            // own cell, as the field's.
            (0, 78) => {
                let a = sanitized(m, args[0].value)?;
                let b = sanitized(m, args[1].value)?;
                let t = float(args[2]);
                self.cell[4] = std::array::from_fn(|k| b[k] * (1. - t) + a[k] * t);
                args[0] = Slot::address(CELL + 64);
            }
            // trap_vector_angle (FUN_1403b7510): the angle between two unit
            // vectors, as the field's.
            (0, 84) => {
                let a = sanitized(m, args[0].value)?;
                let b = sanitized(m, args[1].value)?;
                let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                args[0] = Slot::float(if dot >= 1. {
                    0.
                } else if dot <= -1. {
                    std::f32::consts::PI
                } else {
                    dot.acos()
                });
            }
            // trap_vector_rot, as the field's 0:83 (`enemy::traps::homing`),
            // into its own cell.
            (0, 83) => {
                let v = sanitized(m, args[0].value)?;
                let axis = sanitized(m, args[1].value)?;
                self.cell[3] = enemy::traps::homing::rotate(v, axis, float(args[2]));
                args[0] = Slot::address(CELL + 48);
            }
            // trap_random_get (FUN_14041dbf0): `state / ((2^32 + n - 1) / n)`.
            (0, 16) => {
                let n = args[0].value;
                if n == 0 {
                    return Err(Fault::DivideByZero);
                }
                let state = self.frame.rng.step();
                let step = (u64::from(n - 1) + 0x1_0000_0000) / u64::from(n);
                args[0] = Slot::int((u64::from(state) / step) as u32 as i32);
            }
            // trap_random_getf (FUN_14041dc40).
            (0, 17) => {
                let state = self.frame.rng.step();
                args[0] = Slot::float(state as f32 * RANDOM_SCALE * float(args[0]));
            }
            // trap_random_range (FUN_14041dc80).
            (0, 18) => {
                let (a, b) = (float(args[0]), float(args[1]));
                let state = self.frame.rng.step();
                args[0] = Slot::float((b - a) * state as f32 * RANDOM_SCALE + a);
            }
            // trap_vector_len (FUN_14041cf70).
            (0, 6) => {
                let v = vector(m, args[0].value)?;
                args[0] = Slot::float((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
            }
            // trap_vector_roty (FUN_14041cfe0 -> FUN_1403b7680), as the
            // field's, into its own cell.
            (0, 13) => {
                let v = sanitized(m, args[0].value)?;
                self.cell[5] = enemy::traps::math::rotate_y(&v, float(args[1]));
                args[0] = Slot::address(CELL + 80);
            }
            // trap_vector_mul (FUN_14041cd50): all four lanes times the
            // scalar, into its own cell.
            (0, 36) => {
                let v = sanitized(m, args[0].value)?;
                let k = float(args[1]);
                self.cell[6] = v.map(|c| c * k);
                args[0] = Slot::address(CELL + 96);
            }
            // trap_vector_outer_product (FUN_14041d570 -> FUN_140142120):
            // a x b, w 0, into its own cell.
            (0, 82) => {
                let a = sanitized(m, args[0].value)?;
                let b = sanitized(m, args[1].value)?;
                self.cell[7] = [
                    b[2] * a[1] - b[1] * a[2],
                    b[0] * a[2] - a[0] * b[2],
                    a[0] * b[1] - b[0] * a[1],
                    0.,
                ];
                args[0] = Slot::address(CELL + 112);
            }
            (3, _) => self.gummi(m, index, args)?,
            _ => return Err(Fault::Trap { table, index }),
        }
        Ok(())
    }
}

impl Calls<'_, '_> {
    fn gummi(
        &mut self,
        m: &mut Memory<'_>,
        index: u16,
        args: &mut [Slot; 16],
    ) -> Result<(), Fault> {
        // The calls on a weapon take its handle; 3:44 none; the place calls
        // may name the ship; the others the work area.
        if !matches!(
            index,
            23 | 24 | 25 | 27 | 32 | 43 | 44 | 57 | 66 | 69 | 98 | 106 | 119 | 123 | 175
        ) {
            self.object(m, args[0])?;
        }
        match index {
            // FUN_140227cd0 -> FUN_140215180 / FUN_140227ef0 ->
            // FUN_1402158e0: a frame along the path at obj+0x460 at the
            // given speed; 0 at its end. 3:4 takes the mean of the old and
            // new places (frame time under 2) and faces along the path; 3:9
            // takes the new place and leaves the facing. With no path both
            // answer 0 ([U] the second's answer is then a stack byte, and
            // scripts ask 3:5 first).
            4 | 9 => {
                let speed = float(args[1]);
                let paths = self.frame.paths;
                let on_rail = self.frame.on_rail;
                let e = &mut *self.frame.enemy;
                let going = match e.follower.as_mut() {
                    Some(f) => match paths.get(f.path) {
                        Some(path) => match f.step(path, speed) {
                            Some((at, dir, _up)) => {
                                let at = if path.flags & 1 != 0 { on_rail(at) } else { at };
                                if index == 4 {
                                    e.position =
                                        std::array::from_fn(|k| (e.position[k] + at[k]) * 0.5);
                                    self.state.facing = dir;
                                } else {
                                    e.position = at;
                                }
                                true
                            }
                            None => false,
                        },
                        None => false,
                    },
                    None => false,
                };
                args[0] = Slot::int(going as i32);
            }
            // FUN_140214d10: obj+0x460, the group's path (FUN_140215770 at
            // the spawn).
            5 => args[0] = Slot::int(self.frame.enemy.follower.is_some() as i32),
            // FUN_140215450: a weapon on the object's list (+0x478).
            // FUN_140227d60 -> FUN_140215580: as 3:7 on a joint (+0x40 /
            // +0x44, FUN_1401f22d0); [U] the joint's place is not read, the
            // weapon sits at its offset from the object.
            7 | 6 => {
                let offset = vector(m, args[1].value)?;
                let direction = vector(m, args[2].value)?;
                let (kind, speed) = if index == 7 { (3, 4) } else { (5, 6) };
                let w = Weapon {
                    kind: int(args[kind]),
                    offset,
                    direction,
                    speed: float(args[speed]),
                    joint: (index == 6).then(|| (int(args[3]), int(args[4]))),
                    ..Weapon::default()
                };
                self.state.weapons.push(w);
                self.events.push(Event::Weapon { kind: w.kind });
                args[0] = Slot::address(WEAPONS + self.state.weapons.len() as u32 - 1);
            }
            // FUN_140215830 -> FUN_1401f26a0 on each weapon.
            8 => {
                let group = int(args[1]) as u32;
                let mut n = 0;
                for w in &mut self.state.weapons {
                    if u32::from(w.group) == group {
                        let was = w.flags;
                        w.flags |= 1;
                        if was & 4 != 0 {
                            w.burst_count = 0;
                        }
                        n += 1;
                    }
                }
                self.state.fired += n;
                self.events.push(Event::Fire { weapons: n });
            }
            // FUN_140215ac0: face the ship (FUN_1401fd150).
            10 => {
                let e = self.frame.enemy.position;
                let d: [f32; 3] = std::array::from_fn(|k| self.frame.ship[k] - e[k]);
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if len > 0. {
                    self.state.facing = d.map(|c| c / len);
                }
            }
            // FUN_1401e7040: obj+0x1fc bit 1, the fade at obj+0x3dc.
            17 => {
                if !self.frame.enemy.gone {
                    self.frame.enemy.gone = true;
                    self.events.push(Event::Leave);
                }
            }
            // FUN_1401f2620.
            23 => {
                let (a, b) = (float(args[1]), int(args[2]) as u8);
                let w = self.weapon(args[0].value)?;
                w.flags |= 4;
                w.burst = (a, b);
            }
            // FUN_1402268c0 -> the object's table +0x28; for gb::ENEMY
            // FUN_1402128d0 -> FUN_1401e53b0: obj+0x1fc bit 0, the object
            // goes at once ([U] its bit 5 branch FUN_1401e5a10 is not
            // traced).
            2 => {
                if !self.frame.enemy.gone {
                    self.frame.enemy.gone = true;
                    self.events.push(Event::Leave);
                }
            }
            // FUN_140228010 -> FUN_140213810: the angle (degrees,
            // DAT_1405b4a18) between the facing and the way to the ship
            // (FUN_1403b7510). [U] The joint's facing (obj+0x1fc bit 5) is
            // not read.
            29 => {
                let e = self.frame.enemy.position;
                let d: [f32; 3] = std::array::from_fn(|k| self.frame.ship[k] - e[k]);
                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let f = self.state.facing;
                let dot = if l > 0. {
                    (f[0] * d[0] + f[1] * d[1] + f[2] * d[2]) / l
                } else {
                    1.
                };
                let a = if dot >= 1. {
                    0.
                } else if dot <= -1. {
                    std::f32::consts::PI
                } else {
                    dot.acos()
                };
                args[0] = Slot::float(a * 57.295_776);
            }
            // FUN_140226ab0 -> FUN_1401e55f0: obj+0x1f8 bit 2, and bit 4
            // unless the model is G_EB100 / G_EB110 (objects 1216 / 1217 in
            // `50gumientry.bin`).
            34 => {
                self.state.flags_1f8 |= 4;
                if !matches!(self.frame.enemy.object, 1216 | 1217) {
                    self.state.flags_1f8 |= 0x10;
                }
            }
            // FUN_1401f2610: flag 0x10, +0x97 (0..=255).
            25 => {
                let v = int(args[1]).clamp(0, 255) as u8;
                let w = self.weapon(args[0].value)?;
                w.flags |= 0x10;
                w.option = v;
            }
            // FUN_140215d20: the facing turned toward the ship by a share
            // (0..=1) of the way.
            11 => {
                let t = float(args[1]).clamp(0., 1.);
                let e = self.frame.enemy.position;
                let d: [f32; 3] = std::array::from_fn(|k| self.frame.ship[k] - e[k]);
                let unit = |v: [f32; 3]| {
                    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                    if l != 0. { v.map(|c| c / l) } else { v }
                };
                let d = unit(d);
                let f = self.state.facing;
                self.state.facing = unit(std::array::from_fn(|k| f[k] + (d[k] - f[k]) * t));
            }
            // FUN_1401f2600.
            24 => self.weapon(args[0].value)?.rail_local = true,
            // FUN_1401f2530.
            32 => {
                let (a, b) = (int(args[1]) as u8, int(args[2]) as u8);
                let w = self.weapon(args[0].value)?;
                w.flags |= 8;
                w.spread = (a, b);
            }
            // FUN_140216dc0 on the motion player (obj+0xb8): its +0x18.
            35 => self.state.motion = int(args[1]),
            // FUN_140227740 -> FUN_140216dc0 with its two blend arguments:
            // the queue is emptied (+0x38, the linked entries) and motion
            // `id` starts (+0x18). [U] The blend arguments are not used:
            // the flight draws no blends.
            128 => {
                self.state.queued.clear();
                self.state.motion = int(args[1]);
            }
            // FUN_140216ab0: the player's queue of four.
            37 => {
                if self.state.queued.len() == 4 {
                    self.state.queued.remove(0);
                }
                self.state.queued.push((int(args[1]), float(args[2])));
            }
            // FUN_1402289c0: the player's ship (FUN_1401fd150).
            44 => args[0] = Slot::address(SHIP),
            // FUN_140228eb0 -> FUN_1401f2680: the weapon's reload (+0x88,
            // its timer +0x8c).
            43 => {
                let v = float(args[1]);
                let w = self.weapon(args[0].value)?;
                w.reload = v;
                w.reload_left = v;
            }
            // FUN_140226c70 -> FUN_1401e7580: the object goes on the rail's
            // frame (obj+0x1f8 bit 1): from then on its place is kept in the
            // rail's frame, so it travels with the rail (the flight carries
            // it each tick, `State::on_rail`).
            45 => self.state.flags_1f8 |= 2,
            // FUN_140226db0 -> FUN_1401e77c0: an effect on the object's list
            // (+0x1c8, FUN_1402c6b30). [U] Effects are not built in the
            // flight: answered as an object with no list does, 0.
            53 => args[0] = Slot::address(0),
            // FUN_140226d20 -> FUN_1401e7800: an effect of the object's own
            // list (+0x1c8, FUN_1402c6b30) placed at a vector. [U] As 3:53:
            // answered as an object with no list does, 0, and nothing placed.
            52 => args[0] = Slot::address(0),
            // FUN_140228f20 -> FUN_1401f2670: the weapon's group (+0x90),
            // which 3:8 fires.
            57 => {
                let group = args[1].value as u8;
                self.weapon(args[0].value)?.group = group;
            }
            // FUN_140228160 -> FUN_1402152a0: a frame along the path at
            // obj+0x460 (FUN_140214e90) at the given speed; the place is the
            // new one (FUN_1401e7150, no mean as 3:4 takes) and the facing
            // (+0x28) moves the rate's share toward the path's way, then is
            // normalised, w 0. 0 at its end or with no path. [U] The same
            // share turns +0x38 toward the path's up; +0x38 is not kept here.
            85 => {
                let (speed, rate) = (float(args[1]), float(args[2]));
                let paths = self.frame.paths;
                let on_rail = self.frame.on_rail;
                let e = &mut *self.frame.enemy;
                let step = e
                    .follower
                    .as_mut()
                    .and_then(|f| paths.get(f.path).map(|p| (f, p)))
                    .and_then(|(f, path)| {
                        let (at, dir, _up) = f.step(path, speed)?;
                        Some((if path.flags & 1 != 0 { on_rail(at) } else { at }, dir))
                    });
                if let Some((at, dir)) = step {
                    e.position = at;
                    let f = self.state.facing;
                    let v: [f32; 3] = std::array::from_fn(|k| f[k] + (dir[k] - f[k]) * rate);
                    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                    if len != 0. {
                        self.state.facing = v.map(|c| c / len);
                    }
                }
                args[0] = Slot::int(step.is_some() as i32);
            }
            // FUN_1402275c0 -> FUN_1401e76c0: obj+0x58 from a vector, w 0.
            124 => {
                let v = vector(m, args[1].value)?;
                self.state.vector_58 = [v[0], v[1], v[2], 0.];
            }
            // FUN_140227600 -> FUN_1401e6ca0: obj+0x58 into the place cell
            // (DAT_14072fe50).
            125 => {
                self.cell[0] = self.state.vector_58;
                args[0] = Slot::address(CELL);
            }
            // FUN_140229220: the map's draw group off.
            175 => self.events.push(Event::MapGroupOff {
                group: args[0].value as u8,
            }),
            // FUN_140227090 -> FUN_1401e6ba0: the object's place (obj+8;
            // [I] a rail-relative object's is not turned, FUN_1401e8140), or
            // the ship's.
            66 => {
                let p = match self.target(m, args[0])? {
                    Target::Object => self.frame.enemy.position,
                    Target::Ship => self.frame.ship,
                };
                self.cell[0] = [p[0], p[1], p[2], 1.];
                args[0] = Slot::address(CELL);
            }
            // FUN_140226f10 -> FUN_1401e7510: the place (obj+8, w 1), given
            // in the stage's frame (a rail-relative object turns it into
            // the rail's, FUN_1401e8300(·, 0); places here stay in the
            // stage's).
            60 => {
                let v = vector(m, args[1].value)?;
                self.frame.enemy.position = [v[0], v[1], v[2]];
            }
            // FUN_140226fd0 -> FUN_1401e7640: the place given in the rail's
            // frame (an object not on it turns it into the stage's,
            // FUN_1401e8140(·, 0)).
            63 => {
                let v = vector(m, args[1].value)?;
                self.frame.enemy.position = (self.frame.on_rail)([v[0], v[1], v[2]]);
            }
            // FUN_140226f50 -> FUN_1401e73d0: the facing (obj+0x28, w 0) in
            // the stage's frame.
            61 => {
                let v = vector(m, args[1].value)?;
                self.state.facing = [v[0], v[1], v[2]];
            }
            // FUN_1402270e0 -> FUN_1401e6790: the facing, in the stage's
            // frame, into the place cell (DAT_14072fe50).
            67 => {
                let f = self.state.facing;
                self.cell[0] = [f[0], f[1], f[2], 0.];
                args[0] = Slot::address(CELL);
            }
            // FUN_1402281c0 -> FUN_140214d40: obj+0x470 bit 5.
            86 => args[0] = Slot::int(((self.state.flags_470 >> 5) & 1) as i32),
            // FUN_140228260 -> FUN_140214d50: obj+0x470 bit 0.
            90 => args[0] = Slot::int((self.state.flags_470 & 1) as i32),
            // FUN_140228220 -> FUN_140215730: obj+0x470 bit 4.
            88 => self.state.flags_470 |= 0x10,
            // FUN_140228240 -> FUN_140215440: obj+0x470 bit 9.
            89 => self.state.flags_470 |= 0x200,
            // FUN_140228200 -> FUN_140215890 -> FUN_1401f26d0 on each
            // weapon: the fire asked is taken back (+0x9c bit 0).
            87 => {
                for w in &mut self.state.weapons {
                    w.flags &= !1;
                }
            }
            // FUN_140229030 / FUN_1402290d0 -> FUN_1401e8220(·, 0 / 1): a
            // place (w 1) or a way (w 0) in the frame before's rail frame
            // (DAT_14072979c) to the stage's, into the place cell.
            119 | 123 => {
                let v = vector(m, args[0].value)?;
                let p = [v[0], v[1], v[2]];
                let at = (self.frame.on_rail_before)(p);
                let out = if index == 119 {
                    [at[0], at[1], at[2], 1.]
                } else {
                    let o = (self.frame.on_rail_before)([0.; 3]);
                    [at[0] - o[0], at[1] - o[1], at[2] - o[2], 0.]
                };
                self.cell[0] = out;
                args[0] = Slot::address(CELL);
            }
            // FUN_140228820 / FUN_140228840 -> FUN_140215420 / FUN_140214e50:
            // obj+0x470 bit 1 set / cleared.
            162 => self.state.flags_470 |= 2,
            163 => self.state.flags_470 &= !2,
            // FUN_140227650 -> FUN_140206ba0: a gb::CAPTURE_BONE record (the
            // object, a bone, an offset) on the global list DAT_140af3080.
            126 => {
                let v = vector(m, args[2].value)?;
                self.state.capture_bones.push((int(args[1]), v));
            }
            // FUN_1402276a0: how far the object is from its place at the
            // start of the last update (obj+8 - obj+0x18, FUN_140140f50).
            127 => {
                let p = self.frame.enemy.position;
                let q = self.state.last_place.unwrap_or(p);
                let d: [f32; 3] = std::array::from_fn(|k| p[k] - q[k]);
                args[0] = Slot::float((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
            }
            // FUN_1402277f0 -> FUN_140216a20 on the motion player: the motion
            // has reached its end (its time at or past +0x28, with +0x20 bit
            // 7 clear and +0x2c not positive). [U] With no model loaded the
            // length is not known: answered 0.
            130 => {
                let ended = self
                    .frame
                    .motion_length
                    .is_some_and(|n| self.frame.motion_frame >= (n - 1.).max(0.));
                args[0] = Slot::int(i32::from(ended));
            }
            // FUN_140227830 -> FUN_140216810: a motion other than the one
            // playing starts (a negative id changes nothing). [U] The
            // wrapper answers whatever the routine left in its return
            // register: 0 here.
            131 => {
                let id = int(args[1]);
                if id >= 0 && id != self.state.motion {
                    self.state.motion = id;
                }
                args[0] = Slot::float(0.);
            }
            // FUN_140227880 -> FUN_140216870: the playing motion's time
            // (its vt+0x30).
            132 => args[0] = Slot::float(self.frame.motion_frame),
            // FUN_140227c00 -> FUN_140216b30: a sound (`bank * 1000 + id`,
            // FUN_1401de150) at the object's place; its handle goes to the
            // motion player's +0x34.
            172 => {
                let id = int(args[1]);
                if id > 0 {
                    self.events.push(Event::Sound {
                        id,
                        position: self.frame.enemy.position,
                    });
                }
            }
            // FUN_140228320 / FUN_140228390 -> FUN_1401f6890(obj, 1 / 0,
            // a, place, b): a record on the list DAT_140aee728 (64 at most).
            93 | 94 => {
                let v = vector(m, args[2].value)?;
                if self.state.marks.len() < 64 {
                    let kind = u8::from(index == 93);
                    self.state
                        .marks
                        .push((kind, args[1].value, v, args[3].value));
                }
            }
            // FUN_140228400 -> FUN_140214cc0: the enemyparam record's +6.
            95 => {
                let v = self.frame.record.map_or(0, |r| i32::from(r[6]));
                args[0] = Slot::int(v);
            }
            // FUN_140228a30 -> FUN_1401ffdb0: the ship's +0x140c bit 1.
            // [U] What sets it is not traced: answered 0.
            98 => {
                self.target(m, args[0])?;
                args[0] = Slot::int(0);
            }
            // FUN_140228c60 -> FUN_1401fd7e0: the ship (the work area 3:44
            // gave) is knocked back along a way, turned into the rail's
            // frame (FUN_1401e9f80); the flight moves it (`Ship::knock`).
            106 => {
                if let Target::Ship = self.target(m, args[0])? {
                    let v = vector(m, args[1].value)?;
                    let a = (self.frame.to_rail)([v[0], v[1], v[2]]);
                    let o = (self.frame.to_rail)([0.; 3]);
                    self.events.push(Event::ShipKnock {
                        direction: [a[0] - o[0], a[1] - o[1], a[2] - o[2]],
                    });
                }
            }
            // FUN_140228570 -> FUN_1402144f0: unless obj+0x470 bit 11, the
            // enemy's score goes to the result (DAT_140af7140) and the ship.
            114 => {
                if self.state.flags_470 & 0x800 == 0 && self.frame.record.is_some() {
                    self.events.push(Event::Reward);
                }
            }
            // FUN_140228670 -> FUN_140214570: unless obj+0x470 bit 11, the
            // record's +0xd prizes of kind 0 and +0xe of kind 2
            // (FUN_14020d560); the ship's share and low HP change them where
            // they are made (`ship::AbilityNumbers::prizes`).
            135 => {
                if self.state.flags_470 & 0x800 == 0
                    && let Some(r) = self.frame.record
                {
                    self.events.push(Event::Prizes {
                        kind0: r[0xd],
                        kind2: r[0xe],
                    });
                }
            }
            // FUN_1402288a0 -> FUN_1402146a0: unless obj+0x470 bit 11, a
            // carried treasure (obj+0x21c, the spawn block's +0x1c) drops:
            // its treasure.bin row's (FUN_140208240), or 3:135's prizes when
            // the save has it. Nothing without one.
            166 => {
                let carried = crate::treasure::carried(&self.frame.enemy.params);
                if self.state.flags_470 & 0x800 == 0 && carried != 0 {
                    let (kind0, kind2) = self.frame.record.map_or((0, 0), |r| (r[0xd], r[0xe]));
                    self.events.push(Event::Treasure {
                        carried,
                        kind0,
                        kind2,
                    });
                }
            }
            // FUN_1402288c0 -> FUN_140214d20: obj+0x21c != 0.
            167 => {
                let carried = crate::treasure::carried(&self.frame.enemy.params);
                args[0] = Slot::int(i32::from(carried != 0));
            }
            // FUN_140227520 -> FUN_1401e63c0: obj+0x3dc = -1 / v.
            113 => self.state.rate_3dc = -1. / float(args[1]),
            // FUN_1401e7240: obj+0x48 scaled by 0.
            96 => {
                self.state.stopped = true;
                self.state.velocity = [0.; 4];
            }
            // FUN_140226860 -> FUN_1401e71b0: obj+0x48 = the way from the
            // object to the given place, normalised; +0x54 the value,
            // which it answers. [U] As with 3:18, the object does not move
            // by it here.
            1 => {
                let to = vector(m, args[1].value)?;
                let v = float(args[2]);
                let p = self.frame.enemy.position;
                let d: [f32; 3] = std::array::from_fn(|k| to[k] - p[k]);
                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let d = if l > 0. { d.map(|c| c / l) } else { d };
                self.state.velocity = [d[0], d[1], d[2], v];
                self.state.stopped = false;
                args[0] = Slot::float(v);
            }
            // FUN_140228e30 -> FUN_1401f0c40: the weapon's flag 0x40.
            27 => self.weapon(args[0].value)?.flags |= 0x40,
            // FUN_140228050 -> FUN_140215810: obj+0x470 bit 3.
            30 => self.state.flags_470 |= 8,
            // FUN_140226ba0: the motion player's +0x20 bit 1 (obj+0xd8).
            // [U] Who sets it is not traced and motions are not played:
            // answered 0.
            38 => args[0] = Slot::int(0),
            // FUN_1401e7110: obj+0x48 = the facing (obj+0x28), its +0x54
            // (the fourth lane) the given value, which it answers.
            // [U] What the object's update does with obj+0x48 is not traced:
            // the object does not move by it.
            18 => {
                let v = float(args[1]);
                let f = self.state.facing;
                self.state.velocity = [f[0], f[1], f[2], v];
                self.state.stopped = false;
                args[0] = Slot::float(v);
            }
            // FUN_140227180 -> FUN_1401e6c20: the place in the rail's frame
            // (FUN_1401e8300(·, 0) for an object not on it).
            69 => {
                let at = match self.target(m, args[0])? {
                    Target::Object => self.frame.enemy.position,
                    Target::Ship => self.frame.ship,
                };
                let p = (self.frame.to_rail)(at);
                self.cell[0] = [p[0], p[1], p[2], 1.];
                args[0] = Slot::address(CELL);
            }
            // FUN_140227430: the spawn block's +0x14.
            80 => args[0] = self.param_float(0x14),
            // FUN_140227790 -> FUN_140216ab0 (id, then the third and second
            // arguments).
            129 => {
                if self.state.queued.len() == 4 {
                    self.state.queued.remove(0);
                }
                self.state.queued.push((int(args[1]), float(args[3])));
            }
            // obj+0xd0.
            39 => args[0] = Slot::int(self.state.motion),
            // FUN_1401e6af0 (obj+0x200): the spawn slot's block.
            73 => args[0] = self.param_byte(0),
            74 => args[0] = self.param_float(4),
            75 => args[0] = self.param_byte(1),
            76 => args[0] = self.param_byte(2),
            77 => args[0] = self.param_float(8),
            78 => args[0] = self.param_float(0xc),
            79 => args[0] = self.param_float(0x10),
            _ => return Err(Fault::Trap { table: 3, index }),
        }
        Ok(())
    }
}
