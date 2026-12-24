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
//! (`other_players::State`), again for a while (`shared_said`), as one may be
//! lost; the host's game takes each once. A duel's blows go the same way between two
//! Soras (`duel_hits.rs`). [rewrite design: the original has one player]

use super::duel_hits::{Reader, Writer, get_stats, put_stats};
use super::enemy_battle::HitGate;
use super::enemy_combat::WorldShape;
use super::shared_commands::{self, Press};
use super::shared_said::{self, Queue, SAID_FOR, Said, Taken};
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
const MAX_AIMED: usize = 128;
/// Blows, reports, held spells and commands one state carries at most: so
/// many that the state goes in one packet of the network's, as any piece of a
/// longer one that is lost loses all of it.
const MAX_BLOWS: usize = 4;
const MAX_REPORTS: usize = 4;
const MAX_HOLDS: usize = 2;
const MAX_PRESSES: usize = 2;
/// Ticks a command this Sora took is said for, and may come late: after them
/// the enemy is long doing something else.
const PRESS_FOR: u64 = 30;
/// The most bytes of [`outgoing`]: whose enemies it is about, a blow's 106, a
/// report's 38, a held spell's 16 and a command's each.
#[cfg(test)]
pub const MAX_OUT: usize = 4
    + 4
    + MAX_BLOWS * 106
    + MAX_REPORTS * 38
    + MAX_HOLDS * 16
    + MAX_PRESSES * shared_commands::PRESS;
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
    /// Ticks since it was (at most 255): of an old one its owner's script
    /// hears, but it is not played or followed up any more.
    pub age: u8,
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
    /// It struck this one of the objects the enemy's script made, not itself
    /// (such an object is not held).
    pub made: Option<u32>,
}

/// An object a drawn enemy's script made, as this game's blows meet it
/// (`shared_enemies::Made`).
pub struct DrawnMade {
    pub id: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub gate: HitGate,
    pub spheres: Vec<(Vec3, f32)>,
    pub record: combat::HitRecord,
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
    /// It is on Sora's side: only what heals reaches it.
    pub ally: bool,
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
    /// What its script made that a blow can strike.
    pub made: Vec<DrawnMade>,
    /// What struck those that were there: a full room's message may leave one
    /// out for a while. (Its id, and the ticks it is away.)
    pub made_away: Vec<(u32, combat::HitRecord, u8)>,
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
/// reach by the time it is there): the answer to one of just before a second's
/// drop is still waited for.
const ANSWER_WAIT: u64 = 90;
/// Ticks its motion is shown for without an answer.
const FLINCH_WAIT: u64 = 60;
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
            None if tick > self.tick + FLINCH_WAIT => return None,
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
        let own = self.unanswered.iter().filter(|u| u.pool == 0);
        let taken = own.fold(0i32, |all, u| all.saturating_add(u.damage));
        let (hp, max) = self.hp;
        if max <= 0 {
            return hp;
        }
        hp.saturating_sub(taken).clamp(0, max)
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
            ally: false,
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
            made: Vec::new(),
            made_away: Vec::new(),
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
        w.u8(self.age);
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
            age: r.u8()?,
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
        let hold = self.hold.filter(|_| self.made.is_none());
        w.u8(u8::from(self.high)
            | u8::from(hold.is_some()) << 1
            | u8::from(self.member) << 2
            | u8::from(self.made.is_some()) << 3);
        w.u8(self.parts);
        w.u8(self.container);
        put_v3(w, self.direction);
        put_small(w, self.contact);
        put_stats(w, &self.attacker);
        if let Some((key, centre)) = hold {
            w.u32(key);
            put_v3(w, centre);
        }
        if let Some(id) = self.made {
            w.u32(id);
        }
    }

    fn get(r: &mut Reader) -> Option<Blow> {
        let (serial, actor, atkp, sub, row) = (r.u32()?, r.u32()?, r.u16()?, r.u8()?, r.u8()?);
        let bits = Some(r.u8()?).filter(|b| b & 0b1010 != 0b1010)?;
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
            made: if bits & 8 != 0 { Some(r.u32()?) } else { None },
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
/// One of them, and the tick it was last told on (0: never).
struct Telling {
    a: Aimed,
    told: u32,
}

static AIMED: Mutex<VecDeque<Telling>> = Mutex::new(VecDeque::new());

/// The attack hit id `aid` stands for now, in a number of its own.
pub fn instance(aid: u8) -> u32 {
    GENERATION[usize::from(aid)].load(Ordering::Relaxed) << 8 | u32::from(aid)
}

/// The attack that held this id ended (`enemy_battle_hits::retire`).
pub fn retired(aid: u8) {
    GENERATION[usize::from(aid)].fetch_add(1, Ordering::Relaxed);
    for heard in lock(&INCOMING).iter_mut() {
        heard.met.retain(|&m| m != aid);
    }
}

fn live(n: u32) -> bool {
    instance(n as u8) == n
}

/// One of the enemies' attacks for the other players, as it is this tick.
pub fn note_attack(a: Aimed) {
    note_into(&mut lock(&AIMED), a);
}

fn note_into(q: &mut VecDeque<Telling>, a: Aimed) {
    // (One of a tick past this one: the game's ticks began again.)
    q.retain(|b| b.a.tick <= a.tick && b.a.tick + AIMED_KEPT > a.tick);
    let same = |b: &Telling| (b.a.seat, b.a.instance) == (a.seat, a.instance);
    let was = q.iter().position(same).and_then(|i| q.remove(i));
    // (The one told last makes room.)
    if q.len() >= MAX_AIMED
        && let Some(last) = (0..q.len()).max_by_key(|&i| q[i].told)
    {
        q.remove(last);
    }
    let told = was.map_or(0, |b| b.told);
    q.push_back(Telling { a, told });
}

/// The attacks for a message sent after `tick`, in the order they are to go:
/// what a script strikes a player with directly, then those never told, then
/// those told longest ago. A message may not hold all of them; each has its
/// turn ([`told`]).
pub fn attacks(tick: u32) -> Vec<Aimed> {
    attacks_of(&mut lock(&AIMED), tick)
}

fn attacks_of(q: &mut VecDeque<Telling>, tick: u32) -> Vec<Aimed> {
    q.retain(|b| b.a.tick <= tick && b.a.tick + AIMED_KEPT > tick);
    let mut order: Vec<&Telling> = q.iter().rev().collect();
    order.sort_by_key(|b| (!b.a.direct, b.told));
    order.into_iter().map(|b| b.a.clone()).collect()
}

/// Those a message sent after `tick` had room for, by seat and instance.
pub fn told(tick: u32, went: &[(u8, u32)]) {
    told_of(&mut lock(&AIMED), tick, went);
}

fn told_of(q: &mut VecDeque<Telling>, tick: u32, went: &[(u8, u32)]) {
    for b in q.iter_mut() {
        if went.contains(&(b.a.seat, b.a.instance)) {
            b.told = tick.max(1);
        }
    }
}

/// This game's room is another one (or its ticks began again) at `tick`: the
/// last one's attacks are over.
pub fn leave_room(tick: u32) {
    lock(&AIMED).retain(|b| b.a.tick <= tick && b.a.tick + 1 >= tick);
}

/// What the guests' games said and the room has not taken yet.
struct Heard {
    from: Vec<From>,
    blows: Vec<(u8, Blow)>,
    reports: Vec<(u8, Report)>,
    holds: Vec<(u8, u32, [f32; 3])>,
    presses: Vec<(u8, Press)>,
}

/// Another player's game: its slot, the serials taken from it, and the tick
/// of the newest state its holds are of.
struct From {
    slot: u8,
    taken: Taken,
    newest: u64,
}

static HEARD: Mutex<Heard> = Mutex::new(Heard {
    from: Vec::new(),
    blows: Vec::new(),
    reports: Vec::new(),
    holds: Vec::new(),
    presses: Vec::new(),
});

type State = (Vec<Blow>, Vec<Report>, Vec<(u32, [f32; 3])>, Vec<Press>);

/// (None: not about the enemies of `run`'s game.)
fn read(b: &[u8], run: u32) -> Option<State> {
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

/// What another player's state of his tick `sent` carried after his Sora
/// ([`outgoing`]): taken as it is heard, not when his Sora is shown at it.
/// (`late`: the ticks it was longer on its way than most; a command he took is
/// after a while no longer there to take.)
pub fn hear(slot: u8, bytes: &[u8], sent: u64, late: i64) {
    if super::shared_enemies::following() {
        return;
    }
    let (blows, reports, holds, presses) = read(bytes, run()).unwrap_or_default();
    let mut h = lock(&HEARD);
    let h = &mut *h;
    if !h.from.iter().any(|f| f.slot == slot) {
        h.from.push(From {
            slot,
            taken: Taken::new(),
            newest: 0,
        });
    }
    let Some(from) = h.from.iter_mut().find(|f| f.slot == slot) else {
        return;
    };
    let taken = &mut from.taken;
    let age = |age: u8| (i64::from(age) + late.max(0)).min(255) as u8;
    // (With no room for it now, it is taken when it comes again.)
    for b in blows {
        if h.blows.len() < WAITING && taken.first(b.serial) {
            h.blows.push((slot, b));
        }
    }
    for p in reports {
        if h.reports.len() < WAITING && taken.first(p.serial) {
            let age = age(p.age);
            h.reports.push((slot, Report { age, ..p }));
        }
    }
    for p in presses {
        if h.presses.len() < WAITING && taken.first(p.serial) && u64::from(age(p.age)) <= PRESS_FOR
        {
            h.presses.push((slot, p));
        }
    }
    // (An older state does not bring back a spell that ended.)
    if sent < from.newest && from.newest - sent < super::shared_clock::RESTARTED {
        return;
    }
    from.newest = sent;
    h.holds.retain(|(s, ..)| *s != slot);
    h.holds
        .extend(holds.into_iter().map(|(k, at)| (slot, k, at)));
}

/// That player's Sora left the room.
pub fn gone(slot: u8) {
    lock(&HEARD).holds.retain(|(s, ..)| *s != slot);
}

/// The guests' blows and reports, each with the host's slot for him.
type Landed = (Vec<(u8, Blow)>, Vec<(u8, Report)>);

/// The room takes the guests' blows and reports.
pub fn take_heard() -> Landed {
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
    /// The host's tick whose shapes were tested last.
    pub tested: Option<u32>,
    heard: u64,
    /// Where each shape was when it was last tested.
    pub previous: HashMap<u8, [f32; 3]>,
    /// The swings of this Sora's it has met (their hit ids), when a script
    /// placed it (`ContactState::met`).
    pub met: Vec<u8>,
}

/// Where the sweep to a shape starts: where the attack says it was a tick
/// before (`before`), or where it was when tested last (`last`), the first
/// when none of its ticks was missed since (`skipped`: some were, in a message
/// that was lost or had no room, and the way between them is his as well).
pub fn sweep_from(
    skipped: bool,
    last: Option<[f32; 3]>,
    before: Option<[f32; 3]>,
) -> Option<[f32; 3]> {
    if skipped {
        last.or(before)
    } else {
        before.or(last)
    }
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
                tested: None,
                heard: tick,
                previous: HashMap::new(),
                met: Vec::new(),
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

/// This game's blows, reports, holding spells and commands to send.
struct Out {
    blows: Queue<Blow>,
    reports: Queue<Report>,
    holds: Vec<(u32, [f32; 3])>,
    presses: Queue<Press>,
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

pub fn note_blow(tick: u64, mut b: Blow) -> u32 {
    b.serial = next_serial();
    lock(&OUT).blows.push_back(Said::new(tick, b));
    b.serial
}

pub fn note_report(tick: u64, mut r: Report) {
    r.serial = next_serial();
    lock(&OUT).reports.push_back(Said::new(tick, r));
}

/// This Sora took a command of an enemy's another player's game runs.
pub fn note_press(tick: u64, mut p: Press) {
    p.serial = next_serial();
    lock(&OUT).presses.push_back(Said::new(tick, p));
}

/// This Sora's holding spells this tick.
pub fn set_holds(v: Vec<(u32, [f32; 3])>) {
    lock(&OUT).holds = v;
}

/// What goes on the end of this Sora's state of `tick`: nothing but in a
/// guest's game.
pub fn outgoing(tick: u64) -> Vec<u8> {
    let mut o = lock(&OUT);
    if !super::shared_enemies::following() {
        *o = Out::NONE;
        return Vec::new();
    }
    write(&mut o, FOLLOWED.load(Ordering::Relaxed), tick)
}

fn write(o: &mut Out, run: u32, tick: u64) -> Vec<u8> {
    let mut w = Writer::default();
    w.u32(run);
    let blows = shared_said::due(&mut o.blows, tick, MAX_BLOWS, SAID_FOR);
    w.u8(blows.len() as u8);
    for (_, b) in blows {
        b.put(&mut w);
    }
    let reports = shared_said::due(&mut o.reports, tick, MAX_REPORTS, SAID_FOR);
    w.u8(reports.len() as u8);
    for (age, r) in reports {
        Report { age, ..r }.put(&mut w);
    }
    let holds = &o.holds[..o.holds.len().min(MAX_HOLDS)];
    w.u8(holds.len() as u8);
    for &(key, at) in holds {
        w.u32(key);
        put_v3(&mut w, at);
    }
    let presses = shared_said::due(&mut o.presses, tick, MAX_PRESSES, PRESS_FOR);
    w.u8(presses.len() as u8);
    for (age, p) in presses {
        Press { age, ..p }.put(&mut w);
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
            made: None,
        }
    }

    fn press(serial: u32) -> Press {
        Press {
            serial,
            age: 0,
            actor: 9,
            command: 40,
            group: 1,
            attack: serial.is_multiple_of(2).then_some(700),
        }
    }

    fn reached(serial: u32) -> Report {
        Report {
            serial,
            age: 0,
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

    /// With more than a state holds, those not said yet go before those said
    /// again; a state never outgrows a packet; what a second's drop swallowed
    /// comes after it; and then each is done.
    #[test]
    fn blows_go_again_and_fit() {
        let mut o = Out::NONE;
        for n in 0..20 {
            o.blows.push_back(Said::new(100, blow(n)));
            o.reports.push_back(Said::new(100, reached(100 + n)));
            o.presses.push_back(Said::new(100, press(200 + n)));
        }
        o.holds = vec![(1, [0.; 3]), (2, [1.; 3])];
        let first = write(&mut o, 77, 100);
        assert_eq!(first.len(), MAX_OUT);
        // (A Sora's own part and what the mod puts before it take less than
        // 450.)
        const { assert!(MAX_OUT + 450 <= 1152) };
        let (blows, reports, holds, presses) = read(&first, 77).unwrap();
        assert_eq!((blows.len(), reports.len(), holds.len()), (4, 4, 2));
        assert_eq!(presses, [200, 201].map(press));
        assert_eq!(blows[3], blow(3));
        assert_eq!(reports[0], reached(100));
        assert!(read(&first[..first.len() - 1], 77).is_none());
        assert!(read(&first, 78).is_none(), "another game's enemies");
        let mut told: HashMap<u32, Vec<u64>> = HashMap::new();
        for tick in 101..180 {
            let (blows, reports, _, presses) = read(&write(&mut o, 77, tick), 77).unwrap();
            for b in blows {
                told.entry(b.serial).or_default().push(tick);
            }
            assert!(reports.iter().all(|r| u64::from(r.age) == tick - 100));
            assert!(presses.is_empty() || tick < 100 + PRESS_FOR);
        }
        assert!((4..20).all(|n| told[&n][0] < 105));
        assert!((0..20).all(|n| told[&n].iter().any(|&t| t >= 160)));
        write(&mut o, 77, 180);
        assert!(o.blows.is_empty() && o.reports.is_empty());
        let turned = Report {
            met: Met::Turned {
                guard: (110, 0),
                element: 11,
            },
            slot: None,
            ..reached(1)
        };
        o.reports.push_back(Said::new(200, turned));
        assert_eq!(read(&write(&mut o, 77, 200), 77).unwrap().1, vec![turned]);
    }

    /// One on an object an enemy's script made says which, in no more room.
    #[test]
    fn a_blow_on_a_made_object_names_it() {
        let made = Blow {
            made: Some(900),
            hold: None,
            ..blow(1)
        };
        let bytes = |b: &Blow| {
            let mut w = Writer::default();
            b.put(&mut w);
            w.into_bytes()
        };
        let b = bytes(&made);
        assert!(b.len() <= bytes(&blow(1)).len());
        assert_eq!(Blow::get(&mut Reader::new(&b)), Some(made));
        // (It is not held.)
        let held = Blow {
            made: Some(900),
            ..blow(1)
        };
        assert_eq!(Blow::get(&mut Reader::new(&bytes(&held))), Some(made));
        let mut both = b;
        both[12] |= 2;
        assert_eq!(Blow::get(&mut Reader::new(&both)), None);
    }

    /// The host's side: said again, a blow is taken once; another player's
    /// with the same serial is his own.
    #[test]
    fn a_blow_said_again_is_taken_once() {
        let mut o = Out::NONE;
        o.blows.push_back(Said::new(50, blow(5)));
        o.reports.push_back(Said::new(50, reached(6)));
        o.holds = vec![(8, [1., 2., 3.])];
        hear(9, &write(&mut o, run().wrapping_add(1), 50), 50, 0);
        assert!(take_heard().0.is_empty(), "for another game's enemies");
        let bytes = write(&mut o, run(), 51);
        for slot in [6, 6, 7] {
            hear(slot, &bytes, 51, 7);
        }
        let (blows, reports) = take_heard();
        let slots: Vec<u8> = blows.iter().map(|(s, _)| *s).collect();
        assert_eq!(slots, [6, 7]);
        assert_eq!(reports[0].1.age, 8, "a tick when sent, and it came late");
        assert!(take_heard().0.is_empty());
        let held = |slot| holds().iter().any(|v| v.key == hold_key(slot, 8));
        assert!(held(6));
        // The spell ends; a state of before that comes after does not bring it
        // back.
        o.holds.clear();
        let over = write(&mut o, run(), 52);
        hear(6, &over, 52, 0);
        hear(6, &bytes, 51, 1);
        assert!(!held(6) && held(7));
        gone(7);
        assert!(!held(7));
        // A command taken too long ago is not.
        for (serial, age, late) in [(900, 25, 5), (901, 25, 6), (902, 30, -4)] {
            o.presses = VecDeque::from([Said::new(100, press(serial))]);
            hear(6, &write(&mut o, run(), 100 + age), 60, late);
        }
        let taken: Vec<u32> = take_presses().iter().map(|(_, p)| p.serial).collect();
        assert_eq!(taken, [900]);
    }

    /// With more attacks on than a message holds, each has its turn before it
    /// is forgotten; a new one and a direct strike go at once.
    #[test]
    fn every_attack_has_its_turn() {
        let mut q = VecDeque::new();
        let mut last: HashMap<u32, u32> = HashMap::new();
        for tick in 100..140u32 {
            let on = |n: u32| Aimed {
                tick,
                direct: n == 90,
                ..aimed(n)
            };
            (0..40).for_each(|n| note_into(&mut q, on(n)));
            if tick >= 110 {
                note_into(&mut q, on(50));
            }
            if tick == 120 {
                note_into(&mut q, on(90));
            }
            let all = attacks_of(&mut q, tick);
            let went: Vec<(u8, u32)> = all[..9].iter().map(|a| (a.seat, a.instance)).collect();
            if tick == 110 {
                assert_eq!(went[0].1, 50, "the new one");
            }
            if (120..120 + AIMED_KEPT).contains(&tick) {
                assert_eq!(went[0].1, 90, "the direct one");
            }
            told_of(&mut q, tick, &went);
            for (_, n) in went {
                let was = last.insert(n, tick).unwrap_or(tick);
                assert!(
                    u64::from(tick - was) <= ATTACK_KEPT / 4,
                    "{n}: {was} {tick}"
                );
            }
        }
        assert!((0..40).all(|n| last[&n] >= 133));
        // More than are kept: the newest is among them.
        for n in 0..=MAX_AIMED as u32 {
            note_into(
                &mut q,
                Aimed {
                    tick: 140,
                    ..aimed(1000 + n)
                },
            );
        }
        assert_eq!(q.len(), MAX_AIMED);
        assert_eq!(
            q.back().map(|b| b.a.instance),
            Some(1000 + MAX_AIMED as u32)
        );
        // The ticks began again.
        note_into(
            &mut q,
            Aimed {
                tick: 1,
                ..aimed(7)
            },
        );
        assert_eq!(attacks_of(&mut q, 1).len(), 1);
    }

    #[test]
    fn a_shape_is_swept_from_where_it_was_tested_last_when_ticks_are_missed() {
        let (last, before) = (Some([1.; 3]), Some([2.; 3]));
        assert_eq!(sweep_from(false, last, before), before);
        assert_eq!(sweep_from(true, last, before), last);
        assert_eq!(sweep_from(true, None, before), before);
        assert_eq!(sweep_from(false, last, None), last);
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
