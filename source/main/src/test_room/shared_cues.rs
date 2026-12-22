//! What a party's enemies are heard and seen to do beside moving: the sounds,
//! voice lines and effects their scripts start. The game that runs the enemies
//! plays them for its own player as it always did and says them to the others'
//! (`shared_enemies::Message::cues`), whose games play each once, on the enemy
//! as they draw it, at the tick it belongs to. (The sounds of the enemies'
//! motions need no word: each game finds them in the motion it shows,
//! `enemy_motion_fx::drawn`.) [rewrite design: the original has one player]

use super::duel_hits::{Reader, Writer};
use super::motion_sound::{Link, Owner};
use super::room_state::Game;
use super::{shared_fight, spell_fx};
use data::object_effect::Pax;
use player::magic::{Anchor, Fx};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Ticks a cue is said for at most, and the messages it goes in: a sound or
/// an effect's start, and an effect's place, which the next one replaces.
const KEPT: u64 = 20;
const SENDS: u8 = 6;
const SENDS_MOVING: u8 = 3;
/// Cues waiting to go, and serials heard remembered, at most.
const WAITING: usize = 256;
const TAKEN: usize = 1024;
/// A sound that comes this many ticks after its own is not played any more.
const TOO_LATE: f64 = 30.;
/// The bit that tells the keys of another game's effects from this one's (the
/// top one of the actor's id in them).
const THEIRS: u64 = 1 << 55;

/// What an enemy did.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// `obj_play_se`, and `obj_play_se_loop` under the script's handle until
    /// `obj_fadeout_se` over so many units.
    Sound {
        id: u32,
        at: [f32; 3],
    },
    Loop {
        handle: u32,
        id: u32,
        at: [f32; 3],
    },
    LoopEnd {
        handle: u32,
        units: i32,
    },
    /// `obj_voice`: a line of the object's own bank, and its priority.
    Voice {
        object: u32,
        line: u32,
        priority: i32,
    },
    /// An effect call on object entry `entry`'s effects. (`owned`: started on
    /// another object of the script's, it ends with the enemy all the same.)
    Effect {
        entry: u32,
        owned: bool,
        fx: Fx,
    },
}

/// One of them: its serial, the running game's actor id (low bits) and how
/// many ticks before the message it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub serial: u32,
    pub actor: u32,
    pub age: u8,
    pub say: Say,
}

/// An effect call's key, its kind, and whether the next of that kind replaces
/// it.
fn kind(fx: &Fx) -> (u64, u8, bool) {
    match *fx {
        Fx::Start { key, .. } => (key, 0, false),
        Fx::Pos(key, _) => (key, 1, true),
        Fx::Dir(key, _) => (key, 2, true),
        Fx::Scale(key, _) => (key, 3, true),
        Fx::Rot(key, _) => (key, 4, true),
        Fx::Fade(key, _) => (key, 5, false),
        Fx::Kill(key) => (key, 6, false),
        Fx::Pause(key, _) => (key, 7, true),
        Fx::Colour(key, _) => (key, 8, true),
        Fx::LoopEnd(key) => (key, 9, false),
        Fx::Unbind(key) => (key, 10, false),
    }
}

/// The key as this game keeps it for another game's effect.
fn theirs(mut fx: Fx) -> Fx {
    match &mut fx {
        Fx::Start { key, .. }
        | Fx::Pos(key, _)
        | Fx::Dir(key, _)
        | Fx::Scale(key, _)
        | Fx::Rot(key, _)
        | Fx::Fade(key, _)
        | Fx::Kill(key)
        | Fx::Pause(key, _)
        | Fx::Colour(key, _)
        | Fx::LoopEnd(key)
        | Fx::Unbind(key) => *key |= THEIRS,
    }
    fx
}

fn put_v3(w: &mut Writer, v: [f32; 3]) {
    v.into_iter().for_each(|c| w.f32(c));
}

fn put_fx(w: &mut Writer, fx: &Fx) {
    let (key, kind, _) = kind(fx);
    w.u8(kind);
    w.u32(key as u32);
    w.u32((key >> 32) as u32);
    match *fx {
        Fx::Start { id, bound, at, .. } => {
            w.u16(id);
            // (A script binds an effect to its own enemy only.)
            w.u8(u8::from(bound.is_some()) | u8::from(at.is_some()) << 1);
            if let Some(at) = at {
                put_v3(w, at);
            }
        }
        Fx::Pos(_, v) | Fx::Dir(_, v) | Fx::Scale(_, v) | Fx::Rot(_, v) => put_v3(w, v),
        Fx::Fade(_, frames) => w.f32(frames),
        Fx::Pause(_, on) => w.u8(on.into()),
        Fx::Colour(_, c) => c.into_iter().for_each(|c| w.f32(c)),
        Fx::Kill(_) | Fx::LoopEnd(_) | Fx::Unbind(_) => {}
    }
}

fn get_fx(r: &mut Reader) -> Option<Fx> {
    let kind = r.u8()?;
    let key = u64::from(r.u32()?) | u64::from(r.u32()?) << 32;
    Some(match kind {
        0 => {
            let id = r.u16()?;
            let bits = r.u8()?;
            Fx::Start {
                key,
                id,
                bound: (bits & 1 != 0).then_some(Anchor::Actor(0)),
                at: if bits & 2 != 0 { Some(r.v3()?) } else { None },
            }
        }
        1 => Fx::Pos(key, r.v3()?),
        2 => Fx::Dir(key, r.v3()?),
        3 => Fx::Scale(key, r.v3()?),
        4 => Fx::Rot(key, r.v3()?),
        5 => Fx::Fade(key, r.f32()?),
        6 => Fx::Kill(key),
        7 => Fx::Pause(key, r.u8()? != 0),
        8 => Fx::Colour(key, [r.f32()?, r.f32()?, r.f32()?, r.f32()?]),
        9 => Fx::LoopEnd(key),
        10 => Fx::Unbind(key),
        _ => return None,
    })
}

impl Cue {
    pub(super) fn put(&self, w: &mut Writer) {
        w.u32(self.serial);
        w.u32(self.actor);
        w.u8(self.age);
        match &self.say {
            Say::Sound { id, at } => {
                w.u8(0);
                w.u32(*id);
                put_v3(w, *at);
            }
            Say::Loop { handle, id, at } => {
                w.u8(1);
                w.u32(*handle);
                w.u32(*id);
                put_v3(w, *at);
            }
            Say::LoopEnd { handle, units } => {
                w.u8(2);
                w.u32(*handle);
                w.i32(*units);
            }
            Say::Voice {
                object,
                line,
                priority,
            } => {
                w.u8(3);
                w.u32(*object);
                w.u32(*line);
                w.i32(*priority);
            }
            Say::Effect { entry, owned, fx } => {
                w.u8(4 + u8::from(*owned));
                w.u32(*entry);
                put_fx(w, fx);
            }
        }
    }

    pub(super) fn get(r: &mut Reader) -> Option<Cue> {
        Some(Cue {
            serial: r.u32()?,
            actor: r.u32()?,
            age: r.u8()?,
            say: match r.u8()? {
                0 => Say::Sound {
                    id: r.u32()?,
                    at: r.v3()?,
                },
                1 => Say::Loop {
                    handle: r.u32()?,
                    id: r.u32()?,
                    at: r.v3()?,
                },
                2 => Say::LoopEnd {
                    handle: r.u32()?,
                    units: r.i32()?,
                },
                3 => Say::Voice {
                    object: r.u32()?,
                    line: r.u32()?,
                    priority: r.i32()?,
                },
                n @ (4 | 5) => Say::Effect {
                    entry: r.u32()?,
                    owned: n == 5,
                    fx: get_fx(r)?,
                },
                _ => return None,
            },
        })
    }
}

// The game that runs the enemies.

/// Another player is here to hear them.
static HEARD: AtomicBool = AtomicBool::new(false);
/// What there is to say: the messages it went in, when it was, and it.
static OUT: Mutex<VecDeque<(u8, u64, Cue)>> = Mutex::new(VecDeque::new());

fn out() -> std::sync::MutexGuard<'static, VecDeque<(u8, u64, Cue)>> {
    OUT.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_heard(on: bool) {
    if HEARD.swap(on, Ordering::Relaxed) && !on {
        out().clear();
    }
}

/// Somebody hears what [`note`] is told.
pub fn heard() -> bool {
    HEARD.load(Ordering::Relaxed)
}

/// Actor `actor` did this on `tick`.
pub fn note(tick: u64, actor: u64, say: Say) {
    if heard() {
        add(&mut out(), tick, actor as u32, say);
    }
}

fn add(q: &mut VecDeque<(u8, u64, Cue)>, tick: u64, actor: u32, say: Say) {
    if let Say::Effect { fx, .. } = &say {
        let (key, n, replaces) = kind(fx);
        let same = |c: &Cue| matches!(&c.say, Say::Effect { fx, .. } if kind(fx).0 == key && kind(fx).1 == n);
        if replaces {
            q.retain(|(_, _, c)| !same(c));
        }
    }
    let serial = shared_fight::next_serial();
    q.push_back((
        0,
        tick,
        Cue {
            serial,
            actor,
            age: 0,
            say,
        },
    ));
    while q.len() > WAITING {
        q.pop_front();
    }
}

/// The cues of a message sent on `tick`, in at most `room` bytes: those that
/// went least first.
pub fn due(tick: u64, room: usize) -> Vec<Cue> {
    take_due(&mut out(), tick, room)
}

fn take_due(q: &mut VecDeque<(u8, u64, Cue)>, tick: u64, room: usize) -> Vec<Cue> {
    q.retain(|(_, at, _)| at + KEPT > tick);
    let mut order: Vec<usize> = (0..q.len()).collect();
    order.sort_by_key(|&i| q[i].0);
    let (mut out, mut used) = (Vec::new(), 0);
    for i in order {
        let (sent, at, cue) = &mut q[i];
        cue.age = tick.saturating_sub(*at) as u8;
        let mut w = Writer::default();
        cue.put(&mut w);
        used += w.len() + 1;
        if used > room {
            break;
        }
        *sent += 1;
        out.push(cue.clone());
    }
    q.retain(|(sent, _, c)| {
        let moving = matches!(&c.say, Say::Effect { fx, .. } if kind(fx).2);
        *sent < if moving { SENDS_MOVING } else { SENDS }
    });
    out
}

// A game that shows them.

/// The other game's cues waiting for their tick, and what of them goes on.
#[derive(Default)]
pub struct Cues {
    /// By tick and serial.
    waiting: BTreeMap<(u32, u32), Cue>,
    taken: VecDeque<u32>,
    /// The newest call of each kind an effect had, by serial: one that comes
    /// after it, though it was made before, is passed over.
    calls: HashMap<(u64, u8), u32>,
    /// The effects started here, and the loops by enemy and handle.
    running: std::collections::BTreeSet<u64>,
    loops: HashMap<(u32, u32), u32>,
    paxes: HashMap<u32, Option<Arc<Pax>>>,
}

impl Cues {
    /// The cues of a message of run `run` sent on his tick `sent`.
    pub fn hear(&mut self, run: u32, sent: u32, cues: Vec<Cue>) {
        for c in cues {
            if self.taken.contains(&c.serial) {
                continue;
            }
            self.taken.push_back(c.serial);
            if self.taken.len() > TAKEN {
                self.taken.pop_front();
            }
            let tick = sent.saturating_sub(c.age.into());
            self.waiting.insert((tick, c.serial.wrapping_sub(run)), c);
        }
    }

    /// Those of his ticks up to `play`, in the order they were, and each with
    /// its number in it.
    fn due(&mut self, play: f64) -> Vec<(f64, u32, Cue)> {
        let mut out = Vec::new();
        while let Some(e) = self.waiting.first_entry() {
            let (tick, n) = *e.key();
            if f64::from(tick) > play {
                break;
            }
            out.push((play - f64::from(tick), n, e.remove()));
        }
        out
    }

    /// The call is not older than one its effect already had.
    fn newer(&mut self, fx: &Fx, n: u32) -> bool {
        let (key, kind, _) = kind(fx);
        let was = |k: u8| self.calls.get(&(key, k)).copied();
        // (An effect ended before it was heard to start does not.)
        if was(kind).is_some_and(|w| w > n) || was(6).is_some_and(|w| w > n) {
            return false;
        }
        if self.calls.len() > WAITING * 4 {
            self.calls.clear();
        }
        self.calls.insert((key, kind), n);
        true
    }

    /// Plays what is due. `drawn`: the actor here that is the other game's
    /// `id`; `load`: an object entry's effects.
    pub fn play(
        &mut self,
        game: &mut Game,
        play: f64,
        drawn: impl Fn(u32) -> Option<u64>,
        load: impl Fn(u32) -> Option<Arc<Pax>>,
    ) {
        for (late, n, c) in self.due(play) {
            let actor = drawn(c.actor);
            match c.say {
                Say::Sound { id, at } => {
                    if late <= TOO_LATE {
                        game.sound_requests
                            .sound_at
                            .push((id, "enemy_script_se", at));
                    }
                }
                Say::Loop { handle, id, at } => {
                    let Some(actor) = actor else { continue };
                    let key = game.play_owned(
                        id,
                        "enemy_script_se_loop",
                        Owner::Actor(actor),
                        Link::Placed,
                        at,
                    );
                    if let Some(old) = self.loops.insert((c.actor, handle), key) {
                        game.sound_state.sound_key_stops.push(old);
                    }
                }
                Say::LoopEnd { handle, units } => {
                    let Some(key) = self.loops.remove(&(c.actor, handle)) else {
                        continue;
                    };
                    end_loop(game, key, units);
                }
                Say::Voice {
                    object,
                    line,
                    priority,
                } => {
                    let bank = game.sound_requests.enemy_voice_banks.get(&object).copied();
                    if let (Some(actor), Some(bank), true) = (actor, bank, late <= TOO_LATE) {
                        game.sound_requests
                            .enemy_voice_slots
                            .entry(actor)
                            .or_default()
                            .request(u32::from(bank) * 1000 + line, priority);
                    }
                }
                Say::Effect { entry, owned, fx } => {
                    if !self.newer(&fx, n) {
                        continue;
                    }
                    let mut fx = theirs(fx);
                    let mut pax = None;
                    let key = kind(&fx).0;
                    if let Fx::Start { bound, .. } = &mut fx {
                        // (One on an enemy not drawn here has no place.)
                        if bound.is_some() && actor.is_none() {
                            continue;
                        }
                        *bound = bound.and(actor).map(Anchor::Actor);
                        if let Some(actor) = actor.filter(|_| owned) {
                            game.fx_state.fx_owners.push((key, Anchor::Actor(actor)));
                        }
                        pax = self
                            .paxes
                            .entry(entry)
                            .or_insert_with(|| load(entry))
                            .clone();
                        self.running.insert(key);
                        while self.running.len() > WAITING {
                            self.running.pop_first();
                        }
                    }
                    game.fx_state.fx_calls.push(spell_fx::Call { pax, fx });
                }
            }
        }
        // A loop ends with the enemy it is on.
        self.loops.retain(|&(actor, _), key| {
            let there = drawn(actor).is_some();
            if !there {
                game.sound_state.sound_key_stops.push(*key);
            }
            there
        });
    }

    /// The other game's enemies are shown here no more: what they started ends.
    pub fn stop(&mut self, game: &mut Game) {
        for &key in &self.running {
            game.fx_state.fx_calls.push(spell_fx::Call {
                pax: None,
                fx: Fx::Kill(key),
            });
        }
        let keys = self.loops.values();
        game.sound_state.sound_key_stops.extend(keys);
        let paxes = std::mem::take(&mut self.paxes);
        *self = Cues {
            paxes,
            ..Default::default()
        };
    }
}

/// `obj_fadeout_se` of the loop playing under `key`, as `enemy_battle::tick`
/// ends one.
fn end_loop(game: &mut Game, key: u32, units: i32) {
    if units <= 0 {
        game.sound_state.sound_key_stops.push(key);
    } else {
        let tick = game.tick;
        game.sound_state
            .move_sound_ends
            .push((key, tick, units as f32 / 240.));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn cue(serial: u32) -> Cue {
        Cue {
            serial,
            actor: 9,
            age: 2,
            say: Say::Sound {
                id: 41_003,
                at: [1., 2., -3.5],
            },
        }
    }

    fn all() -> Vec<Say> {
        let effect = |fx| Say::Effect {
            entry: 0x2a,
            owned: false,
            fx,
        };
        let v = [1., -2., 0.5];
        let key = 2 << 56 | 9 << 32 | 77;
        let mut out = vec![
            cue(1).say,
            Say::Loop {
                handle: 5,
                id: 12,
                at: v,
            },
            Say::LoopEnd {
                handle: 5,
                units: 60,
            },
            Say::Voice {
                object: 0x2a,
                line: 3,
                priority: -1,
            },
            Say::Effect {
                entry: 0x2b,
                owned: true,
                fx: Fx::Start {
                    key,
                    id: 4,
                    bound: None,
                    at: Some(v),
                },
            },
        ];
        out.extend(
            [
                Fx::Start {
                    key,
                    id: 3,
                    bound: Some(Anchor::Actor(0)),
                    at: None,
                },
                Fx::Pos(key, v),
                Fx::Dir(key, v),
                Fx::Scale(key, v),
                Fx::Rot(key, v),
                Fx::Fade(key, 12.),
                Fx::Pause(key, true),
                Fx::Colour(key, [1., 0.5, 0., 1.]),
                Fx::LoopEnd(key),
                Fx::Unbind(key),
                Fx::Kill(key),
            ]
            .map(effect),
        );
        out
    }

    #[test]
    fn every_cue_survives_its_bytes() {
        for say in all() {
            let c = Cue { say, ..cue(8) };
            let mut w = Writer::default();
            c.put(&mut w);
            let b = w.into_bytes();
            let mut r = Reader::new(&b);
            assert_eq!(Cue::get(&mut r), Some(c));
            assert!(r.done());
            assert_eq!(Cue::get(&mut Reader::new(&b[..b.len() - 1])), None);
        }
    }

    /// Said over a line that loses a third of its messages and mixes the rest
    /// up, each is played once, in its order, and an effect never goes back.
    #[test]
    fn each_is_played_once_in_its_order_over_a_bad_line() {
        let mut dice = super::super::shared_clock::tests::Dice(77);
        let (mut q, mut on_way) = (VecDeque::new(), Vec::new());
        let mut cues = Cues::default();
        let (mut said, mut played) = (Vec::new(), Vec::new());
        let mut places = Vec::new();
        for tick in 0..600u64 {
            if tick < 500 {
                if tick % 7 == 0 {
                    let id = tick as u32;
                    said.push(id);
                    add(&mut q, tick, 9, Say::Sound { id, at: [0.; 3] });
                }
                let fx = Fx::Pos(5, [tick as f32, 0., 0.]);
                add(
                    &mut q,
                    tick,
                    9,
                    Say::Effect {
                        entry: 1,
                        owned: false,
                        fx,
                    },
                );
            }
            let message = take_due(&mut q, tick, 400);
            if !dice.next().is_multiple_of(3) {
                on_way.push((tick + 1 + u64::from(dice.next() % 6), tick as u32, message));
            }
            let (now, later) = on_way.into_iter().partition(|m| m.0 <= tick);
            on_way = later;
            for (_, sent, m) in now {
                cues.hear(shared_fight::run(), sent, m);
            }
            for (_, n, c) in cues.due(tick as f64 - 8.) {
                match c.say {
                    Say::Sound { id, .. } => played.push(id),
                    Say::Effect { fx, .. } => {
                        if cues.newer(&fx, n)
                            && let Fx::Pos(_, p) = fx
                        {
                            places.push(p[0]);
                        }
                    }
                    _ => {}
                }
            }
        }
        // (Six sends, a third lost: one in seven hundred never comes.)
        assert!(
            said.len() - played.len() <= 1,
            "{} of {}",
            played.len(),
            said.len()
        );
        assert!(played.is_sorted() && places.is_sorted());
        assert!(played.windows(2).all(|w| w[0] != w[1]));
        // (A place goes in fewer messages: the next one says more.)
        assert!(places.last().is_some_and(|&p| p > 494.));
    }

    #[test]
    fn an_effect_ended_before_it_is_heard_of_does_not_start() {
        let mut c = Cues::default();
        let start = |id| Fx::Start {
            key: 5,
            id,
            bound: None,
            at: None,
        };
        assert!(c.newer(&Fx::Kill(5), 10));
        assert!(!c.newer(&start(1), 9));
        assert!(!c.newer(&Fx::Pos(5, [0.; 3]), 9));
        // The same handle, started again after it.
        assert!(c.newer(&start(1), 11));
        assert!(c.newer(&Fx::Pos(5, [0.; 3]), 12));
    }
}
