//! Party mode's blows between a guest's Sora and the host's enemies
//! (`shared_enemies.rs`). The host's game runs the enemies; whether a blow
//! lands is each player's own game's to say, at once, on what he sees, as in
//! the game with one Sora:
//!
//! - an enemy's attack goes to the guests' games as it is this tick, its
//!   shapes and its owner's numbers ([`Aimed`]), whichever player the enemy is
//!   after: it hits everyone it touches. Each game tests it against its
//!   own Sora, guards and hit record, and he takes it by the rules this
//!   game's Sora takes his own room's by (`enemy_battle_hits`). What came of
//!   it goes back ([`Report`]) for the enemy to hear;
//! - a guest's blow is tested in his game against the enemies as drawn there
//!   ([`DrawnFight`]), with its spark, sound, combo and Drive at once, and
//!   goes to the host's game ([`Blow`]), whose enemy takes it with his
//!   numbers.
//!
//! What a guest's game has to say rides on the end of his Sora's state
//! (`other_players::State`), again for a few ticks, as one may be lost; the
//! host's game takes each once. A duel's blows go the same way between two
//! Soras (`duel_hits.rs`). [rewrite design: the original has one player]

use super::duel_hits::{Reader, Writer, get_stats, put_stats};
use super::enemy_battle::HitGate;
use super::enemy_combat::WorldShape;
use super::shared_commands::{self, Press};
use super::shared_taking::Taking;
use bevy::math::Vec3;
use player::combat::{self, StrikeFrom};
use player::magic;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// Host ticks an attack's last shapes stay in the messages: one may be lost,
/// or passed over for a newer one, and an attack may last a single tick.
const AIMED_KEPT: u32 = 3;
/// Ticks a guest's game keeps an attack it no longer hears of, so one that
/// comes back is still the one that hit him.
const ATTACK_KEPT: u64 = 30;
/// Shapes one attack carries, and attacks kept, at most.
const MAX_REACH: usize = 32;
const MAX_AIMED: usize = 64;
/// Blows, reports and held spells one state carries at most, and the states
/// each blow and report goes in.
const MAX_BLOWS: usize = 12;
const MAX_REPORTS: usize = 6;
const MAX_HOLDS: usize = 2;
const MAX_PRESSES: usize = 4;
const SENDS: u8 = 12;
/// The most bytes of [`outgoing`]: whose enemies it is about, a blow's 106, a
/// report's 37, a held spell's 16 and a command's each.
#[cfg(test)]
pub const MAX_OUT: usize = 4
    + 4
    + MAX_BLOWS * 106
    + MAX_REPORTS * 37
    + MAX_HOLDS * 16
    + MAX_PRESSES * shared_commands::PRESS;
/// Serials remembered, so what is said again is taken once.
const TAKEN_KEPT: usize = 256;
/// Blows and reports waiting for the host's room to tick, at most.
const WAITING: usize = 128;
/// A report's kind byte when his guard turned the attack (below it, the bits
/// of one that reached him).
const TURNED: u8 = 4;
/// [`Aimed::seat`] of an attack that hits any player it touches.
pub const EVERYONE: u8 = u8::MAX;
/// No script attack slot.
const NO_SLOT: u16 = u16::MAX;
/// Spell volume keys of the guests' spells that hold the host's enemies.
const HOLD_KEY: u64 = 1 << 60;

/// One shape of an attack (`player::body_push`'s kinds), and where the attack
/// itself says the sweep to it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub kind: u8,
    pub ordinal: u8,
    pub centre: [f32; 3],
    pub radius: f32,
    pub height: f32,
    pub before: Option<[f32; 3]>,
}

/// One of the host's enemies' attacks, as it is this tick.
#[derive(Clone, Debug, PartialEq)]
pub struct Aimed {
    /// The attack's hit id in the host's game, told apart from the id's
    /// earlier attacks ([`instance`]).
    pub instance: u32,
    /// The host's actor id (low bits), its objentry id, where it stands and
    /// faces, and its numbers.
    pub actor: u32,
    pub object: u32,
    pub from: [f32; 3],
    pub yaw: f32,
    pub attacker: combat::AttackerStats,
    /// The guest a script strikes directly (the host's slot for him), or
    /// [`EVERYONE`].
    pub seat: u8,
    /// The host's tick these shapes are of.
    pub tick: u32,
    pub atkp: u16,
    pub sub: u8,
    pub group: i32,
    /// The script's attack object (None: a motion window).
    pub slot: Option<u16>,
    /// A strike the script applies to him without a shape.
    pub direct: bool,
    /// Its direction rule (None: a motion window's).
    pub strike: Option<StrikeFrom>,
    pub shapes: Vec<Reach>,
}

/// What came of an attack on this game's Sora, for its owner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Met {
    /// It reached him: whether it counted, whether the script applied it
    /// itself (no hit callback runs), the ATKP row, his struck shape (from
    /// where he stood) and the blow's direction.
    Reached {
        counted: bool,
        direct: bool,
        row: u8,
        body: [f32; 3],
        radius: f32,
        direction: [f32; 2],
    },
    /// His guard turned it: the guard's ATKP and the system spark it lit.
    Turned { guard: (u16, u8), element: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    pub serial: u32,
    pub instance: u32,
    pub actor: u32,
    pub atkp: u16,
    pub sub: u8,
    pub slot: Option<u16>,
    /// Where they met, from where he stood.
    pub at: [f32; 3],
    pub met: Met,
}

/// A blow this game's Sora (or his side) landed on one of the host's enemies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub serial: u32,
    /// The host's actor id (low bits).
    pub actor: u32,
    pub atkp: u16,
    pub sub: u8,
    /// The ATKP row his record of the enemy chose.
    pub row: u8,
    /// The struck shape is a high one, and the HP pool it names.
    pub high: bool,
    pub parts: u8,
    /// A party member of his struck it, not his Sora.
    pub member: bool,
    /// The striker's container (`Struck::container`).
    pub container: u8,
    pub direction: [f32; 3],
    /// The contact, from where the enemy stands.
    pub contact: [f32; 3],
    pub attacker: combat::AttackerStats,
    /// A spell that holds what it hits (Magnet): its key and centre.
    pub hold: Option<(u32, [f32; 3])>,
}

/// A guest's drawn enemy as his blows meet it (`GalleryActor::drawn_fight`):
/// the host's shapes and gate on it from his newest message, and this game's
/// own record of what struck it.
pub struct DrawnFight {
    /// The host's actor id (low bits), its objentry id and class.
    pub host: u32,
    pub object: u32,
    pub class: u32,
    pub shapes: Vec<WorldShape>,
    pub targetable: bool,
    /// It holds the battle state from anywhere, or while this Sora is near
    /// (`Brain::keeps_battle`).
    pub battle: [bool; 2],
    pub gate: HitGate,
    pub record: combat::HitRecord,
    pub previous: HashMap<(u64, usize), Vec3>,
    /// How it takes a blow (None: only the host's game can tell), its HP and
    /// most HP in the host's newest message, and his game's difficulty and
    /// battle scale.
    pub taking: Option<Taking>,
    pub hp: (i32, i32),
    pub scale: (combat::Difficulty, i32),
    /// This game's blows the host has not answered yet.
    pub unanswered: Vec<Unanswered>,
    /// The motion it takes the last of them with here.
    pub flinch: Option<Flinch>,
    /// The motion slot of each row of its motion list that can be shown.
    pub motions: Vec<Option<usize>>,
    /// The commands it offers this Sora.
    pub reactions: shared_commands::Drawn,
}

/// A blow of this game's on a drawn enemy that the host's game has yet to
/// say of: its serial, when it landed and the damage shown for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unanswered {
    pub blow: u32,
    pub tick: u64,
    pub damage: i32,
    pub pool: u8,
}

/// A drawn enemy takes a blow in this motion, begun as it landed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flinch {
    pub blow: u32,
    pub tick: u64,
    /// The motion list row and where it turned to.
    pub choice: u16,
    pub yaw: f32,
    /// Ticks into it.
    pub at: f32,
    /// When the host's game answered the blow, and whether it was seen in
    /// this motion since.
    pub answered: Option<u64>,
    pub joined: bool,
}

/// Ticks a blow may stay unanswered (the host's enemy may be gone or out of
/// reach by the time it is there).
const ANSWER_WAIT: u64 = 60;
/// Ticks after the answer for the host's enemy to be in the motion.
const JOIN_WAIT: u64 = 4;
/// The pace of a motion that waits for the host's, which began later.
const WAIT_PACE: f32 = 0.8;

impl Flinch {
    /// A tick on, with the host's enemy in motion `choice` at source key
    /// `key`, and a motion of `fps` keys a second from key `start`: the key to
    /// show, or None when the host's own motion takes over.
    pub fn step(
        &mut self,
        tick: u64,
        (choice, key): (u16, f32),
        (start, fps): (f32, f32),
    ) -> Option<f32> {
        let same = choice == self.choice;
        let mut pace = 1.;
        match self.answered {
            None if tick > self.tick + ANSWER_WAIT => return None,
            None => {}
            Some(_) if same => {
                self.joined = true;
                pace = WAIT_PACE;
            }
            Some(at) if self.joined || tick > at + JOIN_WAIT => return None,
            Some(_) => {}
        }
        let now = start + self.at * fps / 60.;
        if self.joined && key >= now {
            return None;
        }
        self.at += pace;
        Some(now)
    }
}

impl DrawnFight {
    /// The HP it has here: the host's less what this game's unanswered blows
    /// took.
    pub fn hp_left(&self) -> i32 {
        let taken: i32 = self
            .unanswered
            .iter()
            .filter(|u| u.pool == 0)
            .map(|u| u.damage)
            .sum();
        let (hp, max) = self.hp;
        if max == 0 {
            return hp;
        }
        (hp - taken).clamp(0, max)
    }

    /// The host's game answered these blows; the ones it did are returned.
    pub fn answer(&mut self, blows: &[u32], tick: u64) -> Vec<u32> {
        let mut answered = Vec::new();
        self.unanswered.retain(|u| {
            let now = blows.contains(&u.blow);
            if now {
                answered.push(u.blow);
            }
            !now && tick <= u.tick + ANSWER_WAIT
        });
        if let Some(f) = &mut self.flinch
            && f.answered.is_none()
            && blows.contains(&f.blow)
        {
            f.answered = Some(tick);
        }
        answered
    }

    /// `Brain::keeps_battle` for this Sora, of an enemy drawn at `at`.
    pub fn keeps_battle(&self, at: Vec3, sora: [f32; 3], range: f32) -> bool {
        self.battle[0] || self.battle[1] && (at.x - sora[0]).hypot(at.z - sora[2]) < range
    }
}

impl Default for DrawnFight {
    fn default() -> Self {
        DrawnFight {
            host: 0,
            object: 0,
            class: 0,
            shapes: Vec::new(),
            targetable: false,
            battle: [false; 2],
            gate: HitGate::OPEN,
            record: combat::HitRecord::new(false),
            previous: HashMap::new(),
            taking: None,
            hp: (0, 0),
            scale: (combat::Difficulty::Standard, 1),
            unanswered: Vec::new(),
            flinch: None,
            motions: Vec::new(),
            reactions: shared_commands::Drawn::default(),
        }
    }
}

fn small(v: f32) -> i16 {
    v.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16
}

fn put_small(w: &mut Writer, v: [f32; 3]) {
    for c in v {
        w.i16(small(c));
    }
}

fn get_small(r: &mut Reader) -> Option<[f32; 3]> {
    Some([r.i16()?.into(), r.i16()?.into(), r.i16()?.into()])
}

fn put_v3(w: &mut Writer, v: [f32; 3]) {
    for c in v {
        w.f32(c);
    }
}

fn flag(b: u8) -> Option<bool> {
    match b {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

impl Aimed {
    pub fn put(&self, w: &mut Writer) {
        w.u32(self.instance);
        w.u32(self.actor);
        w.u32(self.object);
        put_v3(w, self.from);
        w.f32(self.yaw);
        // (An enemy has the plain numbers, no abilities.)
        let a = &self.attacker;
        for v in [a.strength, a.magic, a.max, a.min] {
            w.i32(v);
        }
        w.u8(self.seat);
        w.u32(self.tick);
        w.u16(self.atkp);
        w.u8(self.sub);
        w.i32(self.group);
        w.u16(self.slot.unwrap_or(NO_SLOT));
        w.u8(u8::from(self.direct));
        match self.strike {
            None => w.u8(0),
            Some(StrikeFrom::Object { source, owner }) => {
                w.u8(1 + u8::from(source.is_some()));
                put_v3(w, owner);
                if let Some(s) = source {
                    put_v3(w, s);
                }
            }
            Some(StrikeFrom::Magic {
                line,
                motion,
                centre,
            }) => {
                w.u8(3 + u8::from(motion.is_some()) + 2 * u8::from(line));
                put_v3(w, centre);
                if let Some(m) = motion {
                    put_v3(w, m);
                }
            }
        }
        let shapes = &self.shapes[..self.shapes.len().min(MAX_REACH)];
        w.u8(shapes.len() as u8);
        for s in shapes {
            w.u8(s.kind);
            w.u8(s.ordinal);
            put_v3(w, s.centre);
            w.f32(s.radius);
            w.f32(s.height);
            w.u8(u8::from(s.before.is_some()));
            if let Some(b) = s.before {
                put_v3(w, b);
            }
        }
    }

    pub fn get(r: &mut Reader) -> Option<Aimed> {
        Some(Aimed {
            instance: r.u32()?,
            actor: r.u32()?,
            object: r.u32()?,
            from: r.v3()?,
            yaw: r.f32()?,
            attacker: combat::AttackerStats {
                strength: r.i32()?,
                magic: r.i32()?,
                max: r.i32()?,
                min: r.i32()?,
                ..Default::default()
            },
            seat: r.u8()?,
            tick: r.u32()?,
            atkp: r.u16()?,
            sub: r.u8()?,
            group: r.i32()?,
            slot: Some(r.u16()?).filter(|&s| s != NO_SLOT),
            direct: flag(r.u8()?)?,
            strike: match r.u8()? {
                0 => None,
                kind @ 1..=2 => Some(StrikeFrom::Object {
                    owner: r.v3()?,
                    source: if kind == 2 { Some(r.v3()?) } else { None },
                }),
                kind @ 3..=6 => Some(StrikeFrom::Magic {
                    line: kind >= 5,
                    centre: r.v3()?,
                    motion: if kind % 2 == 0 { Some(r.v3()?) } else { None },
                }),
                _ => return None,
            },
            shapes: {
                let n = usize::from(r.u8()?);
                if n > MAX_REACH {
                    return None;
                }
                (0..n)
                    .map(|_| {
                        Some(Reach {
                            kind: r.u8()?,
                            ordinal: r.u8()?,
                            centre: r.v3()?,
                            radius: r.f32()?,
                            height: r.f32()?,
                            before: if flag(r.u8()?)? { Some(r.v3()?) } else { None },
                        })
                    })
                    .collect::<Option<Vec<_>>>()?
            },
        })
    }
}

impl Report {
    fn put(&self, w: &mut Writer) {
        w.u32(self.serial);
        w.u32(self.instance);
        w.u32(self.actor);
        w.u16(self.atkp);
        w.u8(self.sub);
        w.u16(self.slot.unwrap_or(NO_SLOT));
        put_small(w, self.at);
        match self.met {
            Met::Reached {
                counted,
                direct,
                row,
                body,
                radius,
                direction,
            } => {
                w.u8(u8::from(counted) | u8::from(direct) << 1);
                w.u8(row);
                put_small(w, body);
                w.u16(radius.round().clamp(0., 65535.) as u16);
                // (A unit vector's two parts, in 1/32767s.)
                for v in direction {
                    w.i16(small(v * 32767.));
                }
            }
            Met::Turned { guard, element } => {
                w.u8(TURNED);
                w.u16(guard.0);
                w.u8(guard.1);
                w.u8(element);
            }
        }
    }

    fn get(r: &mut Reader) -> Option<Report> {
        Some(Report {
            serial: r.u32()?,
            instance: r.u32()?,
            actor: r.u32()?,
            atkp: r.u16()?,
            sub: r.u8()?,
            slot: Some(r.u16()?).filter(|&s| s != NO_SLOT),
            at: get_small(r)?,
            met: match r.u8()? {
                TURNED => Met::Turned {
                    guard: (r.u16()?, r.u8()?),
                    element: r.u8()?,
                },
                bits => Met::Reached {
                    counted: (bits < TURNED).then_some(bits & 1 != 0)?,
                    direct: bits & 2 != 0,
                    row: r.u8()?,
                    body: get_small(r)?,
                    radius: r.u16()?.into(),
                    direction: [f32::from(r.i16()?) / 32767., f32::from(r.i16()?) / 32767.],
                },
            },
        })
    }
}

impl Blow {
    fn put(&self, w: &mut Writer) {
        w.u32(self.serial);
        w.u32(self.actor);
        w.u16(self.atkp);
        w.u8(self.sub);
        w.u8(self.row);
        w.u8(u8::from(self.high) | u8::from(self.hold.is_some()) << 1 | u8::from(self.member) << 2);
        w.u8(self.parts);
        w.u8(self.container);
        put_v3(w, self.direction);
        put_small(w, self.contact);
        put_stats(w, &self.attacker);
        if let Some((key, centre)) = self.hold {
            w.u32(key);
            put_v3(w, centre);
        }
    }

    fn get(r: &mut Reader) -> Option<Blow> {
        let (serial, actor, atkp, sub, row) = (r.u32()?, r.u32()?, r.u16()?, r.u8()?, r.u8()?);
        let bits = r.u8()?;
        Some(Blow {
            serial,
            actor,
            atkp,
            sub,
            row,
            high: bits & 1 != 0,
            member: bits & 4 != 0,
            parts: r.u8()?,
            container: Some(r.u8()?).filter(|&c| c <= 2)?,
            direction: r.v3()?,
            contact: get_small(r)?,
            attacker: get_stats(r)?,
            hold: if bits & 2 != 0 {
                Some((r.u32()?, r.v3()?))
            } else {
                None
            },
        })
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The game whose enemies this one shows (its [`run`]): what this Sora does to
/// them is for that game alone, also when another takes the room over while
/// it is on its way.
static FOLLOWED: AtomicU32 = AtomicU32::new(0);

/// The next serial of a hit, a blow or a report. A game started again counts
/// from elsewhere, so the other games do not take its first ones for its last
/// run's.
pub fn next_serial() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    run().wrapping_add(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// This run of the game: another number than any other game's of the party,
/// or this one's before it was started again.
pub fn run() -> u32 {
    static RUN: OnceLock<u32> = OnceLock::new();
    *RUN.get_or_init(|| {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        // (Two games on one PC may start in one clock step.)
        let mixed = (now ^ u64::from(std::process::id()) << 40).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        (mixed >> 32) as u32
    })
}

// The host's game.

/// How many attacks have held each hit id before the one that does.
static GENERATION: [AtomicU32; 256] = [const { AtomicU32::new(0) }; 256];
static AIMED: Mutex<VecDeque<Aimed>> = Mutex::new(VecDeque::new());

/// The attack hit id `aid` stands for now, in a number of its own.
pub fn instance(aid: u8) -> u32 {
    GENERATION[usize::from(aid)].load(Ordering::Relaxed) << 8 | u32::from(aid)
}

/// The attack that held this id ended (`enemy_battle_hits::retire`).
pub fn retired(aid: u8) {
    GENERATION[usize::from(aid)].fetch_add(1, Ordering::Relaxed);
}

fn live(n: u32) -> bool {
    instance(n as u8) == n
}

/// One of the enemies' attacks for the other players, as it is this tick.
pub fn note_attack(a: Aimed) {
    let mut q = lock(&AIMED);
    q.retain(|b| b.tick + AIMED_KEPT > a.tick && (b.seat, b.instance) != (a.seat, a.instance));
    if q.len() < MAX_AIMED {
        q.push_back(a);
    }
}

/// The attacks a message sent after `tick` carries, the newest first.
pub fn attacks(tick: u32) -> Vec<Aimed> {
    let mut q = lock(&AIMED);
    q.retain(|a| a.tick + AIMED_KEPT > tick);
    q.iter().rev().cloned().collect()
}

/// What the guests' games said and the room has not taken yet.
struct Heard {
    taken: VecDeque<(u8, u32)>,
    blows: Vec<(u8, Blow)>,
    reports: Vec<(u8, Report)>,
    holds: Vec<(u8, u32, [f32; 3])>,
    presses: Vec<(u8, Press)>,
}

static HEARD: Mutex<Heard> = Mutex::new(Heard {
    taken: VecDeque::new(),
    blows: Vec::new(),
    reports: Vec::new(),
    holds: Vec::new(),
    presses: Vec::new(),
});

type Said = (Vec<Blow>, Vec<Report>, Vec<(u32, [f32; 3])>, Vec<Press>);

/// (None: not about the enemies of `run`'s game.)
fn read(b: &[u8], run: u32) -> Option<Said> {
    let mut r = Reader::new(b);
    if r.u32()? != run {
        return None;
    }
    let n = usize::from(r.u8()?);
    let blows = (0..n).map(|_| Blow::get(&mut r)).collect::<Option<_>>()?;
    let n = usize::from(r.u8()?);
    let reports = (0..n).map(|_| Report::get(&mut r)).collect::<Option<_>>()?;
    let n = usize::from(r.u8()?);
    let holds = (0..n)
        .map(|_| Some((r.u32()?, r.v3()?)))
        .collect::<Option<_>>()?;
    let n = usize::from(r.u8()?);
    let presses = (0..n).map(|_| Press::get(&mut r)).collect::<Option<_>>()?;
    r.done().then_some((blows, reports, holds, presses))
}

/// What another player's state carried after his Sora ([`outgoing`]): taken
/// as it is heard, not when his Sora is shown at it. (`late`: it was long on
/// its way, and a command he took is no longer there to take.)
pub fn hear(slot: u8, bytes: &[u8], late: bool) {
    if super::shared_enemies::following() {
        return;
    }
    let (blows, reports, holds, presses) = read(bytes, run()).unwrap_or_default();
    let mut h = lock(&HEARD);
    let h = &mut *h;
    let mut first = |serial: u32| {
        let new = !h.taken.contains(&(slot, serial));
        if new {
            h.taken.push_back((slot, serial));
            if h.taken.len() > TAKEN_KEPT {
                h.taken.pop_front();
            }
        }
        new
    };
    for b in blows {
        if first(b.serial) && h.blows.len() < WAITING {
            h.blows.push((slot, b));
        }
    }
    for p in reports {
        if first(p.serial) && h.reports.len() < WAITING {
            h.reports.push((slot, p));
        }
    }
    for p in presses {
        if first(p.serial) && !late && h.presses.len() < WAITING {
            h.presses.push((slot, p));
        }
    }
    h.holds.retain(|(s, ..)| *s != slot);
    h.holds
        .extend(holds.into_iter().map(|(k, at)| (slot, k, at)));
}

/// That player's Sora left the room.
pub fn gone(slot: u8) {
    lock(&HEARD).holds.retain(|(s, ..)| *s != slot);
}

/// The guests' blows and reports, each with the host's slot for him.
type Taken = (Vec<(u8, Blow)>, Vec<(u8, Report)>);

/// The room takes the guests' blows and reports.
pub fn take_heard() -> Taken {
    let mut h = lock(&HEARD);
    (std::mem::take(&mut h.blows), std::mem::take(&mut h.reports))
}

/// The room takes the commands the other players took of its enemies.
pub fn take_presses() -> Vec<(u8, Press)> {
    std::mem::take(&mut lock(&HEARD).presses)
}

/// The key the host's enemies know a guest's holding spell by.
pub fn hold_key(slot: u8, key: u32) -> u64 {
    HOLD_KEY | u64::from(slot) << 32 | u64::from(key)
}

/// The guests' live holding spells, for the enemies they hold
/// (`Brain::follow_capture` reads the key and the centre).
pub fn holds() -> Vec<magic::Volume> {
    lock(&HEARD)
        .holds
        .iter()
        .map(|&(slot, key, centre)| magic::Volume {
            key: hold_key(slot, key),
            atkp: 0,
            sub: 0,
            centre,
            radius: 0.,
            height: 0.,
            previous: None,
            moving: None,
            role: magic::Role::Damage,
        })
        .collect()
}

/// The script attack a report is about, if it is still the one it was.
pub fn slot_of(r: &Report) -> Option<usize> {
    r.slot.filter(|_| live(r.instance)).map(usize::from)
}

// A guest's game.

/// An attack on this game's Sora as last heard.
pub struct Incoming {
    pub attack: Aimed,
    /// Its shapes are still to be tested.
    pub fresh: bool,
    heard: u64,
    /// Where each shape was when it was last tested.
    pub previous: HashMap<u8, [f32; 3]>,
}

static INCOMING: Mutex<Vec<Incoming>> = Mutex::new(Vec::new());

/// The attacks of a message heard on this game's `tick`: those that can hit
/// the Sora the host calls `me`.
pub fn hear_attacks(me: u8, attacks: Vec<Aimed>, tick: u64) {
    hear_into(&mut lock(&INCOMING), me, attacks, tick);
}

fn hear_into(q: &mut Vec<Incoming>, me: u8, attacks: Vec<Aimed>, tick: u64) {
    let mine = |a: &Aimed| a.seat == me || a.seat == EVERYONE;
    for a in attacks.into_iter().filter(mine) {
        match q.iter_mut().find(|i| i.attack.instance == a.instance) {
            Some(i) => {
                i.heard = tick;
                if a.tick > i.attack.tick {
                    (i.fresh, i.attack) = (true, a);
                }
            }
            None => q.push(Incoming {
                attack: a,
                fresh: true,
                heard: tick,
                previous: HashMap::new(),
            }),
        }
    }
    q.retain(|i| i.heard + ATTACK_KEPT > tick);
}

/// The attacks on this Sora, to test and give back ([`keep_attacks`]).
pub fn take_attacks() -> Vec<Incoming> {
    std::mem::take(&mut *lock(&INCOMING))
}

pub fn keep_attacks(v: Vec<Incoming>) {
    *lock(&INCOMING) = v;
}

/// This game stops showing the host's enemies: their attacks on it end.
pub fn forget() {
    lock(&INCOMING).clear();
}

/// The enemies shown are the game's of `run` now: nothing said of the last
/// one's is for it.
pub fn follow(run: u32) {
    FOLLOWED.store(run, Ordering::Relaxed);
    *lock(&OUT) = Out::NONE;
}

/// This game's blows, reports and holding spells to send: each with the
/// states it has gone in.
struct Out {
    blows: VecDeque<(u8, Blow)>,
    reports: VecDeque<(u8, Report)>,
    holds: Vec<(u32, [f32; 3])>,
    presses: VecDeque<(u8, Press)>,
}

impl Out {
    const NONE: Out = Out {
        blows: VecDeque::new(),
        reports: VecDeque::new(),
        holds: Vec::new(),
        presses: VecDeque::new(),
    };
}

static OUT: Mutex<Out> = Mutex::new(Out::NONE);

pub fn note_blow(mut b: Blow) -> u32 {
    b.serial = next_serial();
    lock(&OUT).blows.push_back((0, b));
    b.serial
}

pub fn note_report(mut r: Report) {
    r.serial = next_serial();
    lock(&OUT).reports.push_back((0, r));
}

/// This Sora took a command of an enemy's another player's game runs.
pub fn note_press(mut p: Press) {
    p.serial = next_serial();
    lock(&OUT).presses.push_back((0, p));
}

/// This Sora's holding spells this tick.
pub fn set_holds(v: Vec<(u32, [f32; 3])>) {
    lock(&OUT).holds = v;
}

/// The next `most` to go, those sent least first; one that went `sends` times
/// is done.
pub fn due<T: Copy>(q: &mut VecDeque<(u8, T)>, most: usize, sends: u8) -> Vec<T> {
    q.make_contiguous().sort_by_key(|(sent, _)| *sent);
    let out = q
        .iter_mut()
        .take(most)
        .map(|(sent, v)| {
            *sent += 1;
            *v
        })
        .collect();
    q.retain(|(sent, _)| *sent < sends);
    out
}

/// What goes on the end of this Sora's state: nothing but in a guest's game.
pub fn outgoing() -> Vec<u8> {
    let mut o = lock(&OUT);
    if !super::shared_enemies::following() {
        *o = Out::NONE;
        return Vec::new();
    }
    write(&mut o, FOLLOWED.load(Ordering::Relaxed))
}

fn write(o: &mut Out, run: u32) -> Vec<u8> {
    let mut w = Writer::default();
    w.u32(run);
    let blows = due(&mut o.blows, MAX_BLOWS, SENDS);
    w.u8(blows.len() as u8);
    for b in blows {
        b.put(&mut w);
    }
    let reports = due(&mut o.reports, MAX_REPORTS, SENDS);
    w.u8(reports.len() as u8);
    for r in reports {
        r.put(&mut w);
    }
    let holds = &o.holds[..o.holds.len().min(MAX_HOLDS)];
    w.u8(holds.len() as u8);
    for &(key, at) in holds {
        w.u32(key);
        put_v3(&mut w, at);
    }
    let presses = due(&mut o.presses, MAX_PRESSES, SENDS);
    w.u8(presses.len() as u8);
    for p in presses {
        p.put(&mut w);
    }
    w.into_bytes()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn aimed(instance: u32) -> Aimed {
        Aimed {
            instance,
            actor: 9,
            object: 0x2a,
            from: [10., 0., -4.5],
            yaw: 0.75,
            attacker: combat::AttackerStats {
                strength: 21,
                magic: 13,
                max: 99999,
                min: 1,
                ..Default::default()
            },
            seat: 2,
            tick: 700,
            atkp: 1234,
            sub: 1,
            group: 300,
            slot: None,
            direct: false,
            strike: None,
            shapes: vec![
                Reach {
                    kind: 3,
                    ordinal: 0,
                    centre: [1., 80.25, 3.],
                    radius: 30.,
                    height: 30.,
                    before: None,
                },
                Reach {
                    kind: 1,
                    ordinal: 4,
                    centre: [2., 90., 3.],
                    radius: 45.5,
                    height: 120.,
                    before: Some([0., 90., 3.]),
                },
            ],
        }
    }

    fn blow(serial: u32) -> Blow {
        Blow {
            serial,
            actor: 9,
            atkp: 4,
            sub: 0,
            row: 2,
            high: true,
            parts: 1,
            member: false,
            container: 1,
            direction: [0.6, 0., -0.8],
            contact: [4., 90., -12.],
            attacker: combat::AttackerStats {
                strength: 40,
                magic: 32,
                max: 99999,
                min: 1,
                mods: combat::AttackerMods {
                    player_type: true,
                    combo_step: 3,
                    air_combo_boost: 15,
                    air_combo_boost_enabled: true,
                    ..Default::default()
                },
            },
            hold: Some((77, [5., 6., 7.5])),
        }
    }

    fn press(serial: u32) -> Press {
        Press {
            serial,
            actor: 9,
            command: 40,
            group: 1,
            attack: serial.is_multiple_of(2).then_some(700),
        }
    }

    fn reached(serial: u32) -> Report {
        Report {
            serial,
            instance: 0x305,
            actor: 9,
            atkp: 1234,
            sub: 1,
            slot: Some(3),
            at: [3., 80., -2.],
            met: Met::Reached {
                counted: true,
                direct: true,
                row: 1,
                body: [0., 75., 0.],
                radius: 25.,
                direction: [1., 0.],
            },
        }
    }

    #[test]
    fn an_attack_survives_its_bytes() {
        let owner = [1., 2., 3.];
        let magic = |line, motion| StrikeFrom::Magic {
            line,
            motion,
            centre: owner,
        };
        let strikes = [
            None,
            Some(StrikeFrom::Object {
                source: None,
                owner,
            }),
            Some(StrikeFrom::Object {
                source: Some([4., 5., 6.]),
                owner,
            }),
            Some(magic(false, None)),
            Some(magic(false, Some([0., 1., 9.]))),
            Some(magic(true, None)),
            Some(magic(true, Some([0., 0., 9.]))),
        ];
        for (n, strike) in strikes.into_iter().enumerate() {
            let a = Aimed {
                strike,
                slot: (n % 2 == 0).then_some(n as u16),
                direct: n == 3,
                ..aimed(n as u32)
            };
            let mut w = Writer::default();
            a.put(&mut w);
            let b = w.into_bytes();
            let mut r = Reader::new(&b);
            assert_eq!(Aimed::get(&mut r), Some(a));
            assert!(r.done());
            assert_eq!(Aimed::get(&mut Reader::new(&b[..b.len() - 1])), None);
        }
    }

    /// Each blow and report goes in `SENDS` states; with more than a state
    /// holds, those not sent yet go before those sent again.
    #[test]
    fn blows_go_again_and_fit() {
        let mut o = Out::NONE;
        for n in 0..20 {
            o.blows.push_back((0, blow(n)));
            o.reports.push_back((0, reached(100 + n)));
            o.presses.push_back((0, press(200 + n)));
        }
        o.holds = vec![(1, [0.; 3]), (2, [1.; 3])];
        let first = write(&mut o, 77);
        assert_eq!(first.len(), MAX_OUT);
        let (blows, reports, holds, presses) = read(&first, 77).unwrap();
        assert_eq!((blows.len(), reports.len(), holds.len()), (12, 6, 2));
        assert_eq!(presses, [200, 201, 202, 203].map(press));
        assert_eq!(blows[3], blow(3));
        assert_eq!(reports[0], reached(100));
        assert!(read(&first[..first.len() - 1], 77).is_none());
        assert!(read(&first, 78).is_none(), "another game's enemies");
        let mut seen: HashMap<u32, u32> = HashMap::new();
        let mut told = HashMap::new();
        for bytes in std::iter::once(first)
            .chain(std::iter::repeat_with(|| write(&mut o, 77)))
            .take(60)
            .enumerate()
            .map(|(state, bytes)| {
                for b in read(&bytes, 77).unwrap().0 {
                    told.entry(b.serial).or_insert(state);
                }
                bytes
            })
        {
            for b in read(&bytes, 77).unwrap().0 {
                *seen.entry(b.serial).or_default() += 1;
            }
        }
        assert!((0..20).all(|n| seen[&n] == u32::from(SENDS)));
        assert!((12..20).all(|n| told[&n] == 1));
        assert!(o.blows.is_empty() && o.reports.is_empty());
        let turned = Report {
            met: Met::Turned {
                guard: (110, 0),
                element: 11,
            },
            slot: None,
            ..reached(1)
        };
        o.reports.push_back((0, turned));
        assert_eq!(read(&write(&mut o, 77), 77).unwrap().1, vec![turned]);
    }

    /// The host's side: said again, a blow is taken once; another player's
    /// with the same serial is his own.
    #[test]
    fn a_blow_said_again_is_taken_once() {
        let mut o = Out::NONE;
        o.blows.push_back((0, blow(5)));
        o.holds = vec![(8, [1., 2., 3.])];
        hear(9, &write(&mut o, run().wrapping_add(1)), false);
        assert!(take_heard().0.is_empty(), "for another game's enemies");
        let bytes = write(&mut o, run());
        for slot in [6, 6, 7] {
            hear(slot, &bytes, false);
        }
        let slots: Vec<u8> = take_heard().0.iter().map(|(s, _)| *s).collect();
        assert_eq!(slots, [6, 7]);
        assert!(take_heard().0.is_empty());
        assert!(holds().iter().any(|v| v.key == hold_key(6, 8)));
        gone(6);
        assert!(!holds().iter().any(|v| v.key == hold_key(6, 8)));
        gone(7);
    }

    /// A blow worked out here comes off the HP until its game says of it, and
    /// the motion it is taken with goes on in the host's.
    #[test]
    fn a_blow_is_taken_at_once_and_settled_once() {
        let mut f = DrawnFight {
            hp: (100, 300),
            unanswered: vec![
                Unanswered {
                    blow: 5,
                    tick: 10,
                    damage: 30,
                    pool: 0,
                },
                Unanswered {
                    blow: 6,
                    tick: 12,
                    damage: 90,
                    pool: 0,
                },
            ],
            flinch: Some(Flinch {
                blow: 6,
                tick: 12,
                choice: 4,
                yaw: 0.,
                at: 0.,
                answered: None,
                joined: false,
            }),
            ..Default::default()
        };
        assert_eq!(f.hp_left(), 0);
        f.hp.0 = 70;
        assert_eq!(f.answer(&[5, 99], 15), [5]);
        assert_eq!(f.hp_left(), 0);
        f.hp.0 = 71;
        assert!(f.flinch.is_some_and(|m| m.answered.is_none()));
        let mut m = f.flinch.unwrap();
        let clip = (2., 30.);
        // Unanswered it plays on, whatever the host's is in.
        assert_eq!(m.step(13, (9, 40.), clip), Some(2.));
        assert_eq!(m.step(14, (9, 41.), clip), Some(2.5));
        m.answered = Some(15);
        // The host's joins it behind: this one waits for it, then lets go.
        assert_eq!(m.step(16, (4, 0.), clip), Some(3.));
        assert!(m.step(17, (4, 1.), clip).is_some());
        assert_eq!(m.step(18, (4, 4.), clip), None);
        assert_eq!(f.answer(&[6], 18), [6]);
        assert_eq!(f.hp_left(), 71);
        // One never answered does not stay off for ever.
        f.unanswered.push(Unanswered {
            blow: 7,
            tick: 20,
            damage: 5,
            pool: 0,
        });
        assert!(f.answer(&[], 20 + ANSWER_WAIT + 1).is_empty());
        assert_eq!(f.hp_left(), 71);
    }

    /// A guest tests each of an attack's ticks once, and hears of one whose
    /// own message was passed over.
    #[test]
    fn an_attack_is_fresh_once_a_tick_of_its_own() {
        let mut q = Vec::new();
        let at = |tick: u32, x: f32| {
            let mut a = aimed(5000);
            a.tick = tick;
            a.shapes[0].centre[0] = x;
            let other = Aimed {
                seat: 3,
                ..aimed(5001)
            };
            vec![a, other]
        };
        hear_into(&mut q, 2, at(100, 1.), 10);
        assert_eq!(q.len(), 1, "not what strikes another player directly");
        assert!(q[0].fresh);
        q[0].fresh = false;
        // The same tick's shapes again, then a tick of its own.
        hear_into(&mut q, 2, at(100, 1.), 11);
        assert!(!q[0].fresh);
        hear_into(&mut q, 2, at(102, 2.), 12);
        assert!(q[0].fresh);
        assert_eq!(q[0].attack.shapes[0].centre[0], 2.);
        // A swing hits whoever it touches.
        let swing = Aimed {
            seat: EVERYONE,
            ..aimed(5002)
        };
        hear_into(&mut q, 2, vec![swing], 12);
        assert_eq!(q.len(), 2);
        hear_into(&mut q, 2, vec![], 12 + ATTACK_KEPT);
        assert!(q.is_empty());
    }

    #[test]
    fn a_drawn_enemy_holds_the_battle_state_as_its_own_game_s_does() {
        let mut f = DrawnFight::default();
        let at = Vec3::new(1000., 50., 0.);
        assert!(!f.keeps_battle(at, [0.; 3], 1200.));
        f.battle = [false, true];
        assert!(f.keeps_battle(at, [0.; 3], 1200.));
        assert!(!f.keeps_battle(at, [-300., 0., 0.], 1200.));
        f.battle = [true, true];
        assert!(f.keeps_battle(at, [-9000., 0., 0.], 1200.));
    }

    #[test]
    fn an_id_used_again_is_another_attack() {
        let first = instance(251);
        assert!(live(first));
        retired(251);
        assert!(!live(first));
        assert_ne!(instance(251), first);
        assert_eq!(instance(251) as u8, 251);
    }

    /// An attack stays in the messages a few ticks, the newest of it only.
    #[test]
    fn an_attack_stays_a_few_ticks() {
        let ours = |tick| -> Vec<Aimed> {
            let mut all = attacks(tick);
            all.retain(|a| a.seat == 9);
            all
        };
        let on = |tick| Aimed {
            seat: 9,
            tick,
            ..aimed(40)
        };
        note_attack(on(50));
        note_attack(on(51));
        let now = ours(52);
        assert_eq!((now.len(), now[0].tick), (1, 51));
        assert!(ours(51 + AIMED_KEPT).is_empty());
    }
}
