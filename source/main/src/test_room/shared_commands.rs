//! Reaction commands between a party's games: an enemy another player's game
//! runs (`shared_enemies`) offers its commands to this game's Sora, a command
//! he takes goes to that game ([`Press`], with `shared_fight`'s blows) for
//! the enemy's script, and what the script then asks of him comes back
//! ([`Ask`]) and is done by his own game, as `boss::requests` does it for the
//! Sora of the game that runs the enemy. While one player is in such a
//! command the enemy is his ([`engaged`]). [rewrite design: the original has
//! one player]

use super::duel_hits::{Reader, Writer};
use super::enemy_gallery::GalleryActor;
use super::room_state::Game;
use super::shared_said::{self, Queue, SAID_FOR, Said};
use bevy::math::Vec3;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

/// Ticks an enemy stays with the player who took its command (or whom its
/// script caught) after the last sign of it.
pub const HOLD: u64 = 40;
/// Ticks a script's capture is taken to play on another player's Sora before
/// his game shows him in it.
const CAPTURE_WAIT: u64 = 60;
/// The most asks kept to be said again.
const KEPT: usize = 128;
/// Ticks a step a script moves him by may come late: with more it is a jump.
const STEP_LATE: u64 = 12;
/// Ticks a motion or a jump may, unless it is what ends the captured one he is
/// still in; and what is for the moment alone.
const MOTION_LATE: u64 = 30;
/// Motions one capture carries at most.
const MOTIONS: usize = 8;
/// Commands one enemy offers at most.
pub const MAX_OFFERS: usize = 4;

/// Whose an enemy is ([`Reactions::engaged`]).
pub const FREE: u8 = u8::MAX;
pub const RUNNER: u8 = u8::MAX - 1;

/// A command of an enemy's as the other players' games are given it, its
/// centre from where the enemy stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub command: u16,
    pub group: u8,
    pub offset: [i16; 3],
    pub radius: u16,
    pub height: u16,
    /// The script attack that offers it, by its serial (None: a shape).
    pub attack: Option<u32>,
}

/// Beside the count of [`Reactions::offers`]: they are off.
const OFF: u8 = 0x80;

/// What an enemy offers now.
#[derive(Clone, Debug, PartialEq)]
pub struct Reactions {
    /// The seat of the player it is engaged with ([`RUNNER`]: of the game
    /// that runs it; [`FREE`]: none, so any may take a command).
    pub engaged: u8,
    pub offers: Vec<Offer>,
    /// The commands its script put on his menu's records, for that player.
    pub records: [Option<u16>; 8],
    /// Its script or its motion keeps its commands off now
    /// (`Brain::reaction_active`).
    pub off: bool,
}

impl Default for Reactions {
    fn default() -> Self {
        Reactions {
            engaged: FREE,
            offers: Vec::new(),
            records: [None; 8],
            off: false,
        }
    }
}

impl Reactions {
    pub(super) fn put(&self, w: &mut Writer) {
        w.u8(self.engaged);
        let offers = &self.offers[..self.offers.len().min(MAX_OFFERS)];
        w.u8(offers.len() as u8 | if self.off { OFF } else { 0 });
        for o in offers {
            w.u16(o.command);
            w.u8(o.group);
            o.offset.iter().for_each(|&v| w.i16(v));
            w.u16(o.radius);
            w.u16(o.height);
            w.u8(u8::from(o.attack.is_some()));
            if let Some(a) = o.attack {
                w.u32(a);
            }
        }
        let on = |n: usize| u8::from(self.records[n].is_some()) << n;
        w.u8((0..8).fold(0, |bits, n| bits | on(n)));
        self.records.iter().flatten().for_each(|&c| w.u16(c));
    }

    pub(super) fn get(r: &mut Reader) -> Option<Reactions> {
        let engaged = r.u8()?;
        let bits = r.u8()?;
        let (n, off) = (usize::from(bits & !OFF), bits & OFF != 0);
        if n > MAX_OFFERS {
            return None;
        }
        let offers = (0..n)
            .map(|_| {
                Some(Offer {
                    command: r.u16()?,
                    group: r.u8()?,
                    offset: [r.i16()?, r.i16()?, r.i16()?],
                    radius: r.u16()?,
                    height: r.u16()?,
                    attack: match r.u8()? {
                        0 => None,
                        1 => Some(r.u32()?),
                        _ => return None,
                    },
                })
            })
            .collect::<Option<_>>()?;
        let bits = r.u8()?;
        let mut records = [None; 8];
        for (n, c) in records.iter_mut().enumerate() {
            if bits >> n & 1 != 0 {
                *c = Some(r.u16()?);
            }
        }
        Some(Reactions {
            engaged,
            offers,
            records,
            off,
        })
    }

    /// The Sora in `seat` may take its commands.
    pub fn open_to(&self, seat: u8) -> bool {
        self.engaged == FREE || self.engaged == seat
    }
}

/// What a drawn enemy offers this game's Sora, where it is drawn
/// (`DrawnFight::reactions`).
#[derive(Clone, Debug, Default)]
pub struct Drawn {
    pub offers: Vec<(Offer, Vec3)>,
    pub records: [Option<u16>; 8],
    pub off: bool,
}

impl Drawn {
    pub fn of(r: &Reactions, me: u8, at: Vec3) -> Drawn {
        if !r.open_to(me) {
            return Drawn::default();
        }
        let place = |o: &Offer| (*o, at + Vec3::from_array(o.offset.map(f32::from)));
        Drawn {
            offers: r.offers.iter().map(place).collect(),
            records: if r.engaged == me {
                r.records
            } else {
                [None; 8]
            },
            off: r.off,
        }
    }
}

/// A command of an enemy's that this game's Sora took.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    pub serial: u32,
    /// Ticks since he took it.
    pub age: u8,
    /// The running game's actor id (low bits).
    pub actor: u32,
    pub command: u16,
    pub group: u8,
    pub attack: Option<u32>,
}

/// Bytes of a [`Press`].
#[cfg(test)]
pub const PRESS: usize = 17;

impl Press {
    pub(super) fn put(&self, w: &mut Writer) {
        w.u32(self.serial);
        w.u8(self.age);
        w.u32(self.actor);
        w.u16(self.command);
        w.u8(self.group);
        w.u8(u8::from(self.attack.is_some()));
        w.u32(self.attack.unwrap_or(0));
    }

    pub(super) fn get(r: &mut Reader) -> Option<Press> {
        let (serial, age, actor) = (r.u32()?, r.u8()?, r.u32()?);
        let (command, group, from) = (r.u16()?, r.u8()?, r.u8()?);
        let attack = r.u32()?;
        let attack = (from == 1).then_some(attack);
        (from <= 1).then_some(Press {
            serial,
            age,
            actor,
            command,
            group,
            attack,
        })
    }
}

/// The menu switches a script makes (`reaction_command::switch_menu`), by
/// their number on the wire.
pub const MENU: [&str; 5] = [
    "event_layer_off",
    "event_layer_on",
    "command_enable",
    "command_enable_item",
    "command_set_side_b",
];
/// The presentation calls that are the player's own: his camera, his screen
/// and his Sora's invulnerability. The others are the room's.
pub const SHOW: [&str; 7] = [
    "camera_watch",
    "func_screen_whiteout",
    "func_screen_whitein",
    "screen_fadeout",
    "screen_fadein",
    "camera_warp",
    "obj_star",
];

/// Whom a presentation call names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    None,
    Sora,
    Object,
}

/// One thing an enemy's script asks of the Sora it is after, in the order
/// `boss::requests` does them.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The command menu wears the object's art.
    Image(bool),
    Deck(Option<u8>),
    Menu(u8),
    Group(bool, u32),
    /// This tick's move request.
    Move([f32; 3]),
    /// His held command is cleared.
    LetGo,
    /// Captured motions of an object's set (its slot and blend), and his own
    /// behind them.
    Capture {
        object: u32,
        slots: Vec<(i32, f32)>,
        then: Vec<(u16, f32)>,
    },
    Motion(u16, f32),
    Face(f32),
    Place([f32; 3]),
    Jump([f32; 3], f32, f32),
    Steer([f32; 3], f32),
    Rise(f32),
    Hp(i32),
    Fall(i32, i32),
    Charge(f32),
    Show(u8, On, [u32; 2]),
}

fn put_v3(w: &mut Writer, v: [f32; 3]) {
    v.iter().for_each(|&c| w.f32(c));
}

fn flag(b: u8) -> Option<bool> {
    match b {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

impl Ask {
    pub(super) fn put(&self, w: &mut Writer) {
        match self {
            Ask::Image(on) => {
                w.u8(0);
                w.u8(u8::from(*on));
            }
            Ask::Deck(mode) => {
                w.u8(1);
                w.u8(u8::from(mode.is_some()));
                w.u8(mode.unwrap_or(0));
            }
            Ask::Menu(n) => {
                w.u8(2);
                w.u8(*n);
            }
            Ask::Group(lock, group) => {
                w.u8(3);
                w.u8(u8::from(*lock));
                w.u32(*group);
            }
            Ask::Move(v) => {
                w.u8(4);
                put_v3(w, *v);
            }
            Ask::LetGo => w.u8(5),
            Ask::Capture {
                object,
                slots,
                then,
            } => {
                w.u8(6);
                w.u32(*object);
                let slots = &slots[..slots.len().min(MOTIONS)];
                let then = &then[..then.len().min(MOTIONS)];
                w.u8((slots.len() | then.len() << 4) as u8);
                for &(slot, blend) in slots {
                    w.i32(slot);
                    w.f32(blend);
                }
                for &(slot, blend) in then {
                    w.u16(slot);
                    w.f32(blend);
                }
            }
            Ask::Motion(slot, blend) => {
                w.u8(7);
                w.u16(*slot);
                w.f32(*blend);
            }
            Ask::Face(yaw) => {
                w.u8(8);
                w.f32(*yaw);
            }
            Ask::Place(at) => {
                w.u8(9);
                put_v3(w, *at);
            }
            Ask::Jump(d, height, speed) => {
                w.u8(10);
                put_v3(w, *d);
                w.f32(*height);
                w.f32(*speed);
            }
            Ask::Steer(d, speed) => {
                w.u8(11);
                put_v3(w, *d);
                w.f32(*speed);
            }
            Ask::Rise(up) => {
                w.u8(12);
                w.f32(*up);
            }
            Ask::Hp(delta) => {
                w.u8(13);
                w.i32(*delta);
            }
            Ask::Fall(fall, land) => {
                w.u8(14);
                w.i32(*fall);
                w.i32(*land);
            }
            Ask::Charge(f) => {
                w.u8(15);
                w.f32(*f);
            }
            Ask::Show(name, on, words) => {
                w.u8(16);
                w.u8(*name);
                w.u8(*on as u8);
                words.iter().for_each(|&v| w.u32(v));
            }
        }
    }

    pub(super) fn get(r: &mut Reader) -> Option<Ask> {
        Some(match r.u8()? {
            0 => Ask::Image(flag(r.u8()?)?),
            1 => {
                let on = flag(r.u8()?)?;
                let mode = r.u8()?;
                Ask::Deck(on.then_some(mode))
            }
            2 => Ask::Menu(Some(r.u8()?).filter(|&n| usize::from(n) < MENU.len())?),
            3 => Ask::Group(flag(r.u8()?)?, r.u32()?),
            4 => Ask::Move(step(r.v3()?)),
            5 => Ask::LetGo,
            6 => {
                let object = r.u32()?;
                let n = usize::from(r.u8()?);
                let (slots, then) = (n & 15, n >> 4);
                if slots > MOTIONS || then > MOTIONS {
                    return None;
                }
                Ask::Capture {
                    object,
                    slots: (0..slots)
                        .map(|_| Some((r.i32()?, r.f32()?)))
                        .collect::<Option<_>>()?,
                    then: (0..then)
                        .map(|_| Some((r.u16()?, r.f32()?)))
                        .collect::<Option<_>>()?,
                }
            }
            7 => Ask::Motion(r.u16()?, r.f32()?),
            8 => Ask::Face(r.f32()?),
            9 => Ask::Place(r.v3()?.map(|c| within(c, WORLD))),
            10 => Ask::Jump(r.v3()?, within(r.f32()?, WORLD), within(r.f32()?, FURTHEST)),
            11 => Ask::Steer(r.v3()?, within(r.f32()?, FURTHEST)),
            12 => Ask::Rise(within(r.f32()?, FURTHEST)),
            13 => Ask::Hp(r.i32()?),
            14 => Ask::Fall(r.i32()?, r.i32()?),
            15 => Ask::Charge(r.f32()?),
            16 => Ask::Show(
                Some(r.u8()?).filter(|&n| usize::from(n) < SHOW.len())?,
                match r.u8()? {
                    0 => On::None,
                    1 => On::Sora,
                    2 => On::Object,
                    _ => return None,
                },
                [r.u32()?, r.u32()?],
            ),
            _ => return None,
        })
    }
}

/// An ask on its way: the player it is for (his seat), and the enemy whose
/// script asks (the running game's actor id and its objentry id).
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub serial: u32,
    /// Ticks since it was asked (at most 255).
    pub age: u8,
    pub seat: u8,
    pub actor: u32,
    pub object: u32,
    pub ask: Ask,
}

impl Asked {
    pub(super) fn put(&self, w: &mut Writer) {
        w.u32(self.serial);
        w.u8(self.age);
        w.u8(self.seat);
        w.u32(self.actor);
        w.u32(self.object);
        self.ask.put(w);
    }

    pub(super) fn get(r: &mut Reader) -> Option<Asked> {
        Some(Asked {
            serial: r.u32()?,
            age: r.u8()?,
            seat: r.u8()?,
            actor: r.u32()?,
            object: r.u32()?,
            ask: Ask::get(r)?,
        })
    }
}

struct Out {
    asks: Queue<Asked>,
    /// Captures asked of a player that his game does not show yet: his seat,
    /// the captor's slot and when.
    captures: Vec<(u8, usize, u64)>,
}

static OUT: Mutex<Out> = Mutex::new(Out {
    asks: VecDeque::new(),
    captures: Vec::new(),
});

/// The scripts' move requests on this game's Sora that came from the other
/// game, for this tick's move.
static MOVE: Mutex<[f32; 3]> = Mutex::new([0.; 3]);
/// The furthest another game moves this Sora in a tick, and the furthest from
/// the middle of a room it puts him: the walls are swept in steps of his own
/// width, so a length from a broken or made-up message would take for ever.
const FURTHEST: f32 = 1000.;
const WORLD: f32 = 100_000.;

fn within(v: f32, most: f32) -> f32 {
    v.clamp(-most, most)
}

/// A tick's move, no longer than [`FURTHEST`].
pub fn step(v: [f32; 3]) -> [f32; 3] {
    let len = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if len <= FURTHEST {
        v
    } else if len.is_finite() {
        v.map(|c| c * (FURTHEST / len))
    } else {
        [0.; 3]
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// An enemy's script asks this of the player in `seat`.
pub fn send(tick: u64, seat: u8, (actor, object): (u64, u32), ask: Ask) {
    let mut o = lock(&OUT);
    if let Ask::Capture { slots, .. } = &ask
        && let Some(slot) = slots.last().and_then(|s| usize::try_from(s.0).ok())
    {
        o.captures.retain(|(s, ..)| *s != seat);
        o.captures.push((seat, slot, tick));
    }
    let asked = Asked {
        serial: super::shared_fight::next_serial(),
        age: 0,
        seat,
        actor: actor as u32,
        object,
        ask,
    };
    add(&mut o.asks, tick, asked);
}

fn add(q: &mut Queue<Asked>, tick: u64, asked: Asked) {
    // Where he stands and faces: the newest is all there is to say.
    if matches!(asked.ask, Ask::Place(_) | Ask::Face(_)) {
        let kind = std::mem::discriminant(&asked.ask);
        q.retain(|s| {
            (s.what.seat, s.what.actor) != (asked.seat, asked.actor)
                || std::mem::discriminant(&s.what.ask) != kind
        });
    }
    q.push_back(Said::new(tick, asked));
    while q.len() > KEPT {
        q.pop_front();
    }
}

/// Ticks an ask is said for: no longer than it is of use to him.
fn said_for(ask: &Ask) -> u64 {
    match ask {
        Ask::Move(_) | Ask::Steer(..) => STEP_LATE,
        Ask::Capture { .. } => CAPTURE_WAIT,
        _ => SAID_FOR,
    }
}

/// The asks a message sent at `tick` carries, the oldest first.
pub fn sent(tick: u64) -> Vec<Asked> {
    sent_of(
        &mut lock(&OUT).asks,
        tick,
        super::shared_enemies::ASK_BYTES,
        super::shared_fight::run(),
    )
}

fn sent_of(q: &mut Queue<Asked>, tick: u64, room: usize, run: u32) -> Vec<Asked> {
    q.retain(|s| s.stands(tick, said_for(&s.what.ask)));
    let mut order: Vec<usize> = (0..q.len()).filter(|&i| q[i].turn(tick)).collect();
    // (Where he is to be this tick goes before all else.)
    let now = |a: &Ask| {
        matches!(
            a,
            Ask::Place(_) | Ask::Face(_) | Ask::Move(_) | Ask::Steer(..)
        )
    };
    order.sort_by_key(|&i| (!now(&q[i].what.ask), q[i].rank()));
    let (mut out, mut used) = (Vec::new(), 0);
    for i in order {
        let age = q[i].age(tick);
        let one = Asked {
            age,
            ..q[i].what.clone()
        };
        let mut w = Writer::default();
        one.put(&mut w);
        used += w.len() + 1;
        if used > room {
            break;
        }
        q[i].went(tick);
        out.push(one);
    }
    out.sort_by_key(|a| a.serial.wrapping_sub(run));
    out
}

/// This game's room is another one at `tick` (`shared_said::leave_room`).
pub fn leave_room(tick: u64) {
    let mut o = lock(&OUT);
    shared_said::leave_room(&mut o.asks, tick, |_| false);
    o.captures
        .retain(|&(.., at)| at <= tick + 1 && at + 1 >= tick);
}

/// This game shows another's enemies now: its own ask nothing more.
pub fn forget() {
    let mut o = lock(&OUT);
    o.asks.clear();
    o.captures.clear();
}

/// An ask that comes `late` ticks after its script asked is still to be done.
/// (`caught`: he is in a captured motion of that script's object.)
pub fn in_time(ask: &Ask, late: u64, caught: bool) -> bool {
    match ask {
        Ask::Move(_) | Ask::Steer(..) => late <= STEP_LATE,
        Ask::Capture { .. } => late <= CAPTURE_WAIT,
        Ask::Motion(..) | Ask::Jump(..) | Ask::Rise(_) | Ask::Fall(..) => {
            late <= MOTION_LATE || caught
        }
        Ask::Show(n, ..) if matches!(SHOW[usize::from(*n)], "camera_warp" | "obj_star") => {
            late <= MOTION_LATE
        }
        _ => true,
    }
}

/// What an ask changes: of two for the same thing the newer one stands, in
/// whatever order they come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Lane {
    /// The motion he is in.
    Body,
    Place,
    Face,
    Image,
    Deck,
    /// The menu's layers and its input.
    Layers,
    Group(u32),
    Watch,
    Fade,
}

impl Ask {
    fn lane(&self) -> Option<Lane> {
        Some(match self {
            Ask::LetGo
            | Ask::Capture { .. }
            | Ask::Motion(..)
            | Ask::Jump(..)
            | Ask::Rise(_)
            | Ask::Fall(..) => Lane::Body,
            Ask::Place(_) => Lane::Place,
            Ask::Face(_) => Lane::Face,
            Ask::Image(_) => Lane::Image,
            Ask::Deck(_) => Lane::Deck,
            Ask::Menu(0..=2) => Lane::Layers,
            Ask::Group(_, g) => Lane::Group(g & 0x1f),
            Ask::Show(0, ..) => Lane::Watch,
            Ask::Show(1..=4, ..) => Lane::Fade,
            Ask::Menu(_)
            | Ask::Move(_)
            | Ask::Steer(..)
            | Ask::Hp(_)
            | Ask::Charge(_)
            | Ask::Show(..) => return None,
        })
    }
}

/// What the asks of one enemy left switched on for the player they were for,
/// until its script takes them back. When it cannot any more (its game is
/// gone, the enemy is, or it turned to another player), [`LeftOn::undo`] does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeftOn {
    /// The menu's layers are off (and its input with them).
    menu: bool,
    /// The command groups that are locked, a bit each.
    groups: u32,
    image: bool,
    deck: bool,
    /// The screen is out: white, or black.
    fade: Option<bool>,
    /// The camera watches his own Sora for it.
    watch: bool,
    /// The object whose captured motion he was put in last.
    pub caught: Option<u32>,
}

impl LeftOn {
    pub fn note(&mut self, ask: &Ask) {
        match ask {
            Ask::Menu(0) => self.menu = true,
            Ask::Menu(1) => self.menu = false,
            Ask::Group(true, g) => self.groups |= 1 << (g & 0x1f),
            // (`lock_group`: 0 unlocks them all.)
            Ask::Group(false, 0) => self.groups = 0,
            Ask::Group(false, g) => self.groups &= !(1 << (g & 0x1f)),
            Ask::Image(on) => self.image = *on,
            Ask::Deck(mode) => self.deck = mode.is_some(),
            Ask::Capture { object, slots, .. } if !slots.is_empty() => {
                self.caught = Some(*object);
            }
            Ask::Motion(..) | Ask::Fall(..) => self.caught = None,
            Ask::Show(0, on, _) => self.watch = *on == On::Sora,
            Ask::Show(n @ (1 | 3), ..) => self.fade = Some(*n == 1),
            Ask::Show(2 | 4, ..) => self.fade = None,
            _ => {}
        }
    }

    /// The asks that take it all back but the capture (`boss::release`).
    pub fn undo(&self) -> Vec<Ask> {
        let mut out = Vec::new();
        if self.watch {
            out.push(Ask::Show(0, On::None, [0; 2]));
        }
        if self.menu {
            out.push(Ask::Menu(1));
        }
        if self.groups & 1 != 0 {
            out.push(Ask::Group(false, 0));
        } else {
            let locked = (1..32).filter(|g| self.groups >> g & 1 != 0);
            out.extend(locked.map(|g| Ask::Group(false, g)));
        }
        if self.image {
            out.push(Ask::Image(false));
        }
        if self.deck {
            out.push(Ask::Deck(None));
        }
        if let Some(white) = self.fade {
            let fade_in = if white { 2 } else { 4 };
            out.push(Ask::Show(fade_in, On::None, [FADE_IN.to_bits(), 0]));
        }
        out
    }
}

/// How long the screen takes to come back then (the scripts' unit, half
/// ticks).
const FADE_IN: f32 = 30.;

/// The newest ask done of each of an enemy's lanes, by its number.
#[derive(Default)]
pub struct Order(HashMap<(u32, Lane), u32>);
/// How many it remembers: well over a full room's, all of whose lanes are in
/// use. Then it begins anew (what is late by then is too late to be done).
const LANES: usize = 4096;

impl Order {
    /// What is to be done of actor `actor`'s ask number `n`: nothing when a
    /// newer one was already.
    pub fn newest(&mut self, actor: u32, n: u32, ask: Ask) -> Vec<Ask> {
        let Some(lane) = ask.lane() else {
            return vec![ask];
        };
        if self.0.len() >= LANES {
            self.0.clear();
        }
        let done = |o: &Self, lane| o.0.get(&(actor, lane)).is_some_and(|&was| was > n);
        // Letting go of every group is letting go of each.
        if ask == Ask::Group(false, 0) {
            let left: Vec<u32> = (0..32).filter(|&g| !done(self, Lane::Group(g))).collect();
            for &g in &left {
                self.0.insert((actor, Lane::Group(g)), n);
            }
            if left.len() == 32 {
                return vec![ask];
            }
            let each = left.into_iter().filter(|&g| g != 0);
            return each.map(|g| Ask::Group(false, g)).collect();
        }
        let placed = matches!(lane, Lane::Place | Lane::Face);
        if done(self, lane) || placed && done(self, Lane::Body) {
            return Vec::new();
        }
        self.0.insert((actor, lane), n);
        vec![ask]
    }
}

/// The captured motion the player in `seat` is in as far as this game asked,
/// while his own game still shows him in another (`shown`: the slot of the
/// one it shows).
pub fn capture_due(tick: u64, seat: u8, shown: Option<usize>) -> Option<usize> {
    let mut o = lock(&OUT);
    o.captures
        .retain(|&(s, slot, at)| tick <= at + CAPTURE_WAIT && (s != seat || shown != Some(slot)));
    o.captures
        .iter()
        .find(|(s, ..)| *s == seat)
        .map(|&(_, slot, _)| slot)
}

/// A tick's moves begin: one that was not made (his field stood still) is
/// over.
pub fn begin_move() {
    *lock(&MOVE) = [0.; 3];
}

pub fn add_move(v: [f32; 3]) {
    let mut m = lock(&MOVE);
    for (m, v) in m.iter_mut().zip(v) {
        *m += v;
    }
}

pub fn take_move() -> [f32; 3] {
    step(std::mem::take(&mut *lock(&MOVE)))
}

/// The player an actor of this game's is engaged with: his seat, or
/// `Some(None)` for this game's own Sora.
pub fn engaged(a: &GalleryActor, tick: u64) -> Option<Option<u8>> {
    a.pin.filter(|(_, until)| tick < *until).map(|(who, _)| who)
}

/// The actor is that player's for a while.
pub fn pin(a: &mut GalleryActor, who: Option<u8>, tick: u64) {
    a.pin = Some((who, tick + HOLD));
    a.chase_slot = who;
}

/// Before the actors' tick: an actor stays with the player whose command it
/// is in while its script holds him.
pub fn keep_pins(game: &Game, actors: &mut [GalleryActor], tick: u64) {
    for a in actors.iter_mut() {
        let Some((who, until)) = a.pin else {
            continue;
        };
        let captive = |player: &player::Player, clips: &player::Clips, object: u32| {
            super::boss::capture_object(player.motion_id(clips)) == Some(object)
        };
        let Some(battle) = a.battle.as_ref() else {
            a.pin = None;
            continue;
        };
        let object = battle.assets.object_id;
        let hooked = matches!(&battle.brain,
            super::enemy_battle::Brain::Script(s) if s.player_hook().is_some());
        let caught = match who {
            None => captive(&game.sora.player, &game.clips, object),
            Some(slot) => game
                .rivals
                .iter()
                .find(|r| r.slot == slot)
                .is_some_and(|r| captive(&r.fighter.player, &r.own.clips, object)),
        };
        let here = who.is_none_or(|slot| {
            super::shared_enemies::other_soras(game)
                .any(|r| r.slot == slot && r.fighter.vitals.hp > 0)
        });
        if !here || !battle.brain.alive() {
            a.pin = None;
        } else if hooked || caught {
            a.pin = Some((who, until.max(tick + HOLD / 4)));
        } else if tick >= until {
            a.pin = None;
        }
    }
}

/// The commands the other players took of this game's actors (`presses`, each
/// with his seat) that may go to their scripts: each actor's from now on
/// belongs to him.
pub fn take_presses(
    game: &mut Game,
    actors: &mut [GalleryActor],
    presses: Vec<(u8, Press)>,
    tick: u64,
) -> Vec<(u64, Press)> {
    let mut out = Vec::new();
    for (seat, p) in presses {
        let Some(a) = actors
            .iter_mut()
            .find(|a| a.id as u32 == p.actor && a.battle.is_some())
        else {
            continue;
        };
        let held = engaged(a, tick);
        let offered = a.battle.as_ref().is_some_and(|b| {
            // (`Search::consider`: none of its own while it does not react; the
            // rows of its deck are taken all the same.)
            let on = b.brain.reaction_active()
                || p.command == player::mickey::command::REVIVE
                || matches!(&b.brain, super::enemy_battle::Brain::Script(s)
                    if s.offers.contains(&Some(p.command)));
            b.error.is_none()
                && b.brain.alive()
                && (held == Some(Some(seat))
                    || on
                        && (p.attack.is_some()
                            || b.brain.reaction_offered(
                                i32::from(p.command),
                                i32::from(p.group),
                                b.assets.default_groups,
                            )))
        });
        let taken = offered && held.is_none_or(|who| who == Some(seat));
        if taken {
            pin(a, Some(seat), tick);
            out.push((a.id, p));
        }
        let actor = a.id;
        game.event(
            serde_json::json!({"event":"other_reaction","tick":tick,"slot":seat,
            "actor":actor,"command":p.command,"taken":taken}),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_survive_their_bytes() {
        let asks = [
            Ask::Image(true),
            Ask::Deck(None),
            Ask::Deck(Some(3)),
            Ask::Menu(4),
            Ask::Group(false, 7),
            Ask::Move([1., 0., -2.]),
            Ask::LetGo,
            Ask::Capture {
                object: 0x2a,
                slots: vec![(253, 0.), (254, 4.)],
                then: vec![(0, 8.)],
            },
            Ask::Motion(5, 2.),
            Ask::Face(1.5),
            Ask::Place([3., 4., 5.]),
            Ask::Jump([0., 0., 1.], 120., 8.),
            Ask::Steer([1., 0., 0.], 4.),
            Ask::Rise(10.),
            Ask::Hp(-3),
            Ask::Fall(4, 254),
            Ask::Charge(0.5),
            Ask::Show(6, On::Sora, [0, 60]),
        ];
        let mut w = Writer::default();
        let all: Vec<Asked> = asks
            .into_iter()
            .enumerate()
            .map(|(n, ask)| Asked {
                serial: n as u32,
                age: n as u8,
                seat: 2,
                actor: 9,
                object: 0x2a,
                ask,
            })
            .collect();
        all.iter().for_each(|a| a.put(&mut w));
        let b = w.into_bytes();
        let mut r = Reader::new(&b);
        let back: Option<Vec<Asked>> = all.iter().map(|_| Asked::get(&mut r)).collect();
        assert_eq!(back, Some(all));
        assert!(r.done());
        assert_eq!(Ask::get(&mut Reader::new(&[2, 9])), None);
        assert_eq!(Ask::get(&mut Reader::new(&[200])), None);
    }

    /// No number of another game's sends him further in a tick than his walls
    /// are swept for in no time.
    #[test]
    fn a_move_from_another_game_has_an_end() {
        assert_eq!(step([3., -4., 0.]), [3., -4., 0.]);
        let far = step([0., 3e4, -4e4]);
        assert!((far[1] - 600.).abs() < 0.1 && (far[2] + 800.).abs() < 0.1);
        for v in [f32::MAX, f32::INFINITY, f32::NAN] {
            assert_eq!(step([v, 0., 0.]), [0.; 3]);
        }
        let heard = |ask: Ask| {
            let mut w = Writer::default();
            ask.put(&mut w);
            Ask::get(&mut Reader::new(&w.into_bytes()))
        };
        assert_eq!(heard(Ask::Move([1e30; 3])), Some(Ask::Move([0.; 3])));
        assert_eq!(heard(Ask::Rise(1e30)), Some(Ask::Rise(FURTHEST)));
        let jump = |h, s| Ask::Jump([0., 0., 1.], h, s);
        assert_eq!(heard(jump(1e30, -1e30)), Some(jump(WORLD, -FURTHEST)));
        assert_eq!(
            heard(Ask::Place([1e30, 5., -1e30])),
            Some(Ask::Place([WORLD, 5., -WORLD]))
        );
    }

    /// Made-up actors do not fill this game's memory.
    #[test]
    fn the_newest_of_each_lane_are_no_more_than_so_many() {
        let mut o = Order::default();
        for actor in 0..3 * LANES as u32 {
            assert_eq!(o.newest(actor, 1, Ask::LetGo).len(), 1);
            assert!(o.0.len() <= LANES);
        }
    }

    #[test]
    fn only_the_player_it_is_engaged_with_may_take_its_commands() {
        let r = Reactions {
            engaged: FREE,
            offers: vec![Offer {
                command: 40,
                group: 1,
                offset: [0, 90, 10],
                radius: 200,
                height: 150,
                attack: None,
            }],
            records: [Some(7), None, None, None, None, None, None, None],
            off: false,
        };
        let at = Vec3::new(100., 0., 0.);
        let free = Drawn::of(&r, 2, at);
        assert_eq!(free.offers[0].1, Vec3::new(100., 90., 10.));
        assert_eq!(free.records, [None; 8]);
        let mine = Reactions {
            engaged: 2,
            ..r.clone()
        };
        assert_eq!(Drawn::of(&mine, 2, at).records[0], Some(7));
        assert!(Drawn::of(&mine, 3, at).offers.is_empty());
        let runner = Reactions {
            engaged: RUNNER,
            ..r
        };
        assert!(Drawn::of(&runner, 2, at).offers.is_empty());
    }

    #[test]
    fn of_two_asks_for_one_thing_the_newer_stands() {
        let mut o = Order::default();
        let capture = Ask::Capture {
            object: 1,
            slots: vec![(253, 0.)],
            then: vec![],
        };
        assert_eq!(o.newest(5, 10, Ask::LetGo), [Ask::LetGo]);
        assert!(o.newest(5, 8, capture.clone()).is_empty(), "he was let go");
        assert!(o.newest(5, 9, Ask::Place([0.; 3])).is_empty());
        assert_eq!(o.newest(6, 8, capture.clone()), [capture]);
        assert_eq!(o.newest(5, 11, Ask::Place([0.; 3])).len(), 1);
        // The menu given back, then late word that it was taken.
        assert_eq!(o.newest(5, 21, Ask::Menu(1)).len(), 1);
        assert!(o.newest(5, 20, Ask::Menu(0)).is_empty());
        assert_eq!(o.newest(5, 20, Ask::Menu(3)).len(), 1);
        // A steps' and an HP's each count.
        for n in [31, 30] {
            assert_eq!(o.newest(5, n, Ask::Hp(-3)).len(), 1);
        }
        // Every group let go, after word of a newer lock.
        assert_eq!(o.newest(5, 42, Ask::Group(true, 3)).len(), 1);
        let rest = o.newest(5, 41, Ask::Group(false, 0));
        assert_eq!(rest.len(), 30);
        assert!(!rest.contains(&Ask::Group(false, 3)));
        assert!(o.newest(5, 40, Ask::Group(true, 1)).is_empty());
        assert_eq!(
            o.newest(5, 43, Ask::Group(false, 0)),
            [Ask::Group(false, 0)]
        );
    }

    #[test]
    fn a_late_ask_is_done_while_it_is_of_use() {
        let motion = Ask::Motion(5, 2.);
        assert!(in_time(&motion, 30, false) && !in_time(&motion, 31, false));
        assert!(
            in_time(&motion, 70, true),
            "it ends the hold he is still in"
        );
        assert!(!in_time(&Ask::Move([0.; 3]), 13, true));
        assert!(!in_time(&Ask::Show(6, On::Sora, [0, 60]), 31, false));
        for always in [
            Ask::LetGo,
            Ask::Menu(1),
            Ask::Hp(-3),
            Ask::Show(4, On::None, [0; 2]),
        ] {
            assert!(in_time(&always, 200, false));
        }
    }

    /// A second's drop loses no ask; where he is put each tick is said once.
    #[test]
    fn asks_go_again_in_their_share_and_order() {
        let mut q = Queue::new();
        let asked = |serial, ask| Asked {
            serial,
            age: 0,
            seat: 2,
            actor: 9,
            object: 0x2a,
            ask,
        };
        for n in 0..30u32 {
            add(&mut q, 100, asked(n, Ask::Hp(n as i32)));
        }
        let mut heard = std::collections::BTreeSet::new();
        for tick in 100..180u64 {
            add(&mut q, tick, asked(1000 + tick as u32, Ask::Place([0.; 3])));
            let now = sent_of(&mut q, tick, 200, 0);
            assert!(now.is_sorted_by_key(|a| a.serial));
            let places = now.iter().filter(|a| matches!(a.ask, Ask::Place(_)));
            assert_eq!(places.count(), 1);
            if tick >= 160 {
                heard.extend(now.iter().map(|a| a.serial).filter(|&n| n < 30));
            }
        }
        assert_eq!(heard.len(), 30);
    }

    #[test]
    fn a_capture_is_due_until_his_game_shows_it() {
        let ask = Ask::Capture {
            object: 1,
            slots: vec![(253, 0.)],
            then: vec![],
        };
        send(1000, 77, (5, 1), ask);
        assert_eq!(capture_due(1001, 77, None), Some(253));
        assert_eq!(capture_due(1002, 77, Some(254)), Some(253));
        assert_eq!(capture_due(1003, 77, Some(253)), None);
        assert_eq!(capture_due(1004, 77, None), None);
    }

    #[test]
    fn what_a_script_left_on_is_taken_back() {
        let of = |asks: &[Ask]| {
            let mut left = LeftOn::default();
            asks.iter().for_each(|a| left.note(a));
            left
        };
        let show = |n| Ask::Show(n, On::None, [0; 2]);
        let on = [
            Ask::Menu(0),
            Ask::Group(true, 3),
            Ask::Image(true),
            Ask::Deck(Some(2)),
            Ask::Show(0, On::Sora, [0; 2]),
            show(1),
        ];
        let back = of(&on).undo();
        assert_eq!(back.len(), on.len());
        for a in [
            Ask::Menu(1),
            Ask::Group(false, 3),
            Ask::Image(false),
            Ask::Deck(None),
            show(0),
        ] {
            assert!(back.contains(&a), "{a:?}");
        }
        assert!(back.iter().any(|a| matches!(a, Ask::Show(2, ..))), "white");
        assert!(matches!(of(&[show(3)]).undo()[..], [Ask::Show(4, ..)]));
        // Taken back by the script itself, nothing is left to do.
        let mut all = on.to_vec();
        all.extend(back);
        assert_eq!(of(&all), LeftOn::default());
        assert!(!of(&[Ask::Menu(0), Ask::Menu(2)]).undo().is_empty());
        assert_eq!(
            of(&[Ask::Group(true, 0), Ask::Group(true, 5)]).undo().len(),
            1
        );
        // He is caught until his own motion or a fall.
        let catch = Ask::Capture {
            object: 7,
            slots: vec![(1, 0.)],
            then: vec![],
        };
        assert_eq!(of(std::slice::from_ref(&catch)).caught, Some(7));
        assert_eq!(of(&[catch, Ask::Motion(0, 4.)]).caught, None);
    }
}
