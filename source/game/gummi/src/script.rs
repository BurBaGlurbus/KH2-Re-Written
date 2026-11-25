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
const WEAPONS: u32 = 0x6000_1000;
/// The instruction budget of one run (a runaway loop stops there).
const BUDGET: u64 = 200_000;

/// The calls carried out: (table, index, flags as the table holds them:
/// low bits the argument count, bit 30 a result).
pub const BUILT: [(u16, u16, u32); 21] = [
    (0, 3, 0x4000_0000),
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
    /// 3:24 (+0x6c).
    pub armed: bool,
    /// 3:23: +0x80 and +0x93.
    pub burst: (f32, u8),
    /// 3:32: +0x95 and +0x96.
    pub spread: (u8, u8),
    /// +0x94: reset by a fire while bursting.
    pub burst_count: u8,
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
}

/// What one run did, for the flight's log.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Weapon { kind: i32 },
    Fire { weapons: u32 },
    Leave,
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
}

struct Calls<'a, 'b> {
    frame: &'a mut Frame<'b>,
    state: &'a mut State,
    events: Vec<Event>,
}

impl Scripted {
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
        };
        match script::tick_tree(&mut self.instance, main, &mut calls, BUDGET) {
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
        calls.events
    }

    pub fn running(&self) -> bool {
        self.main.is_some()
    }
}

impl Calls<'_, '_> {
    /// The wrappers' `FUN_1404ad270(*(work + 4))`: the object.
    fn object(&self, m: &Memory<'_>, work: Slot) -> Result<(), Fault> {
        let at = work.value.wrapping_add(4);
        match m.read_u32(at) {
            Some(OBJECT) => Ok(()),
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
        // The calls on a weapon take its handle; the others the work area.
        if !matches!(index, 23 | 24 | 32) {
            self.object(m, args[0])?;
        }
        match index {
            // FUN_140227cd0 -> FUN_140215180 / FUN_140227ef0 ->
            // FUN_1402158e0: follow the path at obj+0x460; with none the
            // first answers 0 ([U] the second's answer is then a stack
            // byte, and scripts ask 3:5 first).
            4 | 9 => args[0] = Slot::int(0),
            // FUN_140214d10: obj+0x460, the group's path (FUN_140215770 at
            // the spawn). [U] Paths are not read: none.
            5 => args[0] = Slot::int(0),
            // FUN_140215450: a weapon on the object's list (+0x478).
            7 => {
                let offset = vector(m, args[1].value)?;
                let direction = vector(m, args[2].value)?;
                let w = Weapon {
                    kind: int(args[3]),
                    offset,
                    direction,
                    speed: float(args[4]),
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
            // FUN_1401f2600.
            24 => self.weapon(args[0].value)?.armed = true,
            // FUN_1401f2530.
            32 => {
                let (a, b) = (int(args[1]) as u8, int(args[2]) as u8);
                let w = self.weapon(args[0].value)?;
                w.flags |= 8;
                w.spread = (a, b);
            }
            // FUN_140216dc0 on the motion player (obj+0xb8): its +0x18.
            35 => self.state.motion = int(args[1]),
            // FUN_140216ab0: the player's queue of four.
            37 => {
                if self.state.queued.len() == 4 {
                    self.state.queued.remove(0);
                }
                self.state.queued.push((int(args[1]), float(args[2])));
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
