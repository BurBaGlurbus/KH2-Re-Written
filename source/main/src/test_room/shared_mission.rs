//! A room's mission in a party. Each game runs its own copy of the mission's
//! script, with its own gauges, counts and timer, but the enemies fight in one
//! of them (`shared_enemies`), and only there does the mission see what comes
//! of them. So that game's gauges, counts and timer are the ones whose ends
//! count, and it says how the mission ended ([`MissionNow`], in every message,
//! so that none who lost one or came late is left in it); the others end it so
//! too, each with its own overlay and bonus, once ([`Share::settle`]). What
//! his own copy came to meanwhile is kept for a player whose game runs the
//! room next. [rewrite design: the original has one player]

use super::duel_hits::{Reader, Writer};
use enemy::world::MissionCall;
use std::sync::Mutex;

/// A mission by its name, never 0 (FNV-1a).
pub fn key(name: &str) -> u32 {
    let fnv = |h: u32, b: u8| (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    name.bytes().fold(0x811c_9dc5, fnv).max(1)
}

/// The mission of the game that runs the room.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MissionNow {
    /// 0: it has none.
    pub key: u32,
    /// How it ended, and the serial of that.
    pub end: Option<(u32, MissionCall)>,
}

/// The call ends the mission, or fails it.
fn ends(c: &MissionCall) -> bool {
    use MissionCall::{Complete, DeadBoss, Exit, Failed};
    matches!(c, Complete(_) | DeadBoss(_) | Exit(_) | Failed)
}

impl MissionNow {
    /// It ended, and not in a failure.
    pub fn over(&self) -> bool {
        self.end.is_some_and(|(_, c)| c != MissionCall::Failed)
    }

    pub(super) fn put(&self, w: &mut Writer) {
        w.u32(self.key);
        let (serial, call) = self.end.map_or((0, None), |(n, c)| (n, Some(c)));
        w.u32(serial);
        let (kind, arg) = match call {
            Some(MissionCall::Complete(a)) => (1, a),
            Some(MissionCall::DeadBoss(a)) => (2, a),
            Some(MissionCall::Exit(a)) => (3, a),
            Some(MissionCall::Failed) => (4, 0),
            _ => (0, 0),
        };
        w.u8(kind);
        w.i32(arg);
    }

    pub(super) fn get(r: &mut Reader) -> Option<MissionNow> {
        let (key, serial, kind, arg) = (r.u32()?, r.u32()?, r.u8()?, r.i32()?);
        let end = match kind {
            0 => None,
            1 => Some(MissionCall::Complete(arg)),
            2 => Some(MissionCall::DeadBoss(arg)),
            3 => Some(MissionCall::Exit(arg)),
            4 => Some(MissionCall::Failed),
            _ => return None,
        };
        Some(MissionNow {
            key,
            end: end.map(|c| (serial, c)),
        })
    }
}

/// What the game that runs this one's room said last: where, on its tick, and
/// its mission.
type Theirs = ((u8, u8), u32, MissionNow);

static THEIRS: Mutex<Option<Theirs>> = Mutex::new(None);
/// The end taken last, by its serial: a player who comes back to a room whose
/// mission is over does not take it again.
static TAKEN: Mutex<u32> = Mutex::new(0);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Word of it, sent on its tick `sent`.
pub fn hear(place: (u8, u8), sent: u32, now: MissionNow) {
    let mut t = lock(&THEIRS);
    if t.is_none_or(|(at, was, _)| at != place || was <= sent) {
        *t = Some((place, sent, now));
    }
}

/// No other game runs this one's room now, or it began to count anew.
pub fn forget() {
    *lock(&THEIRS) = None;
}

/// The mission of the game that runs the room at `place` for this one.
pub fn theirs(place: Option<(u8, u8)>) -> Option<MissionNow> {
    let of = |&(at, _, now): &Theirs| (Some(at) == place).then_some(now);
    lock(&THEIRS).as_ref().and_then(of)
}

/// [`Share::settle`] with the end this player took last.
pub fn settle(
    share: &mut Share,
    calls: Vec<MissionCall>,
    theirs: Option<&MissionNow>,
) -> (Vec<MissionCall>, bool) {
    share.settle(calls, theirs, &mut lock(&TAKEN))
}

/// A mission's share in the party's.
#[derive(Clone, Debug, Default)]
pub struct Share {
    /// [`key`] of its name.
    pub key: u32,
    /// How it ended by this game's own script, for the others to hear.
    called: Option<(u32, MissionCall)>,
    /// How its script here would have ended it while another game ran it, and
    /// the other game's end taken here.
    held: Option<MissionCall>,
    taken: Option<(u32, MissionCall)>,
    /// The ends of its gauges, counts and timer that went off here alone, and
    /// those only heard of.
    owed: Vec<(i32, i32)>,
    heard: Vec<(i32, i32)>,
}

impl Share {
    pub fn of(name: &str) -> Share {
        Share {
            key: key(name),
            ..Default::default()
        }
    }

    pub fn now(&self) -> MissionNow {
        MissionNow {
            key: self.key,
            end: self.called.or(self.taken),
        }
    }

    /// The other game's mission, if it is this one.
    fn same<'a>(&self, theirs: Option<&'a MissionNow>) -> Option<&'a MissionNow> {
        theirs.filter(|t| t.key != 0 && t.key == self.key)
    }

    /// The gauges', counts' and timer's ends that went off here this tick
    /// (`fired`), as far as they count: all of them, but where another game
    /// runs the mission, whose own come instead ([`Share::hear`]).
    pub fn signals(
        &mut self,
        fired: Vec<(i32, i32)>,
        theirs: Option<&MissionNow>,
    ) -> Vec<(i32, i32)> {
        if self.same(theirs).is_none() {
            // (Not heard of by the time this game runs it: they count now.)
            self.heard.clear();
            let mut all = std::mem::take(&mut self.owed);
            all.extend(fired);
            return all;
        }
        for s in fired {
            match self.heard.iter().position(|h| *h == s) {
                Some(n) => drop(self.heard.remove(n)),
                None => self.owed.push(s),
            }
        }
        Vec::new()
    }

    /// The other game's went off.
    pub fn hear(&mut self, s: (i32, i32)) {
        match self.owed.iter().position(|o| *o == s) {
            Some(n) => drop(self.owed.remove(n)),
            None => self.heard.push(s),
        }
    }

    /// The calls of this tick's to carry out: this game's own, but for the end
    /// of a mission another game runs, which is that game's. True: it is over
    /// there, and this player had his part of it already.
    fn settle(
        &mut self,
        calls: Vec<MissionCall>,
        theirs: Option<&MissionNow>,
        last: &mut u32,
    ) -> (Vec<MissionCall>, bool) {
        let over =
            |c: &Option<(u32, MissionCall)>| c.is_some_and(|(_, c)| c != MissionCall::Failed);
        let Some(t) = self.same(theirs).filter(|_| !over(&self.called)) else {
            // (The end it held back, unless it had the other game's; a failure
            // seen here alone was for want of the enemies.)
            let held = self.held.take().filter(|c| *c != MissionCall::Failed);
            let done = over(&self.taken);
            let mut all: Vec<MissionCall> = held.into_iter().chain(calls).collect();
            all.retain(|c| !done || !ends(c));
            for c in &all {
                if *c == MissionCall::Return {
                    self.called = None;
                } else if ends(c) && self.called.is_none() {
                    self.called = Some((super::shared_fight::next_serial(), *c));
                }
            }
            return (all, false);
        };
        let (own, mut all): (Vec<_>, Vec<_>) = calls.into_iter().partition(ends);
        self.held = self.held.or(own.first().copied());
        let Some(end) = t.end.filter(|e| self.taken != Some(*e)) else {
            return (all, false);
        };
        (self.taken, self.held) = (Some(end), None);
        if std::mem::replace(last, end.0) == end.0 {
            return (all, end.1 != MissionCall::Failed);
        }
        all.push(end.1);
        (all, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use MissionCall::{Complete, DeadBoss, Exit, Failed, Information, Return};

    #[test]
    fn a_mission_survives_its_bytes() {
        assert_ne!(key("MU07_MS111"), key("HE05_MS111"));
        let ends = [Complete(3), DeadBoss(-1), Exit(-1), Failed].map(|c| Some((9, c)));
        for end in ends.into_iter().chain([None]) {
            let now = MissionNow { key: 7, end };
            let mut w = Writer::default();
            now.put(&mut w);
            let mut b = w.into_bytes();
            assert_eq!(MissionNow::get(&mut Reader::new(&b)), Some(now));
            b[8] = 5;
            assert_eq!(MissionNow::get(&mut Reader::new(&b)), None);
        }
    }

    /// The runner's gauge, count and timer count for the room; what went off
    /// here alone does when this game runs it next.
    #[test]
    fn the_running_game_s_gauges_count() {
        const TIME: (i32, i32) = (0x4a, 0);
        const FULL: (i32, i32) = (0x7b, 1);
        let run = Some(&MissionNow { key: 7, end: None });
        let new = || Share {
            key: 7,
            ..Default::default()
        };
        // Alone, or with a runner in another mission: all of its own.
        for theirs in [None, Some(&MissionNow { key: 8, end: None })] {
            assert_eq!(new().signals(vec![TIME], theirs), [TIME]);
        }
        let mut s = new();
        assert!(s.signals(vec![TIME, FULL, FULL], run).is_empty());
        s.hear(FULL);
        assert_eq!(s.signals(vec![], None), [TIME, FULL], "what is owed");
        assert!(s.signals(vec![], None).is_empty());
        // The other's came first.
        s.hear(TIME);
        assert!(s.signals(vec![TIME], run).is_empty());
        assert!(s.signals(vec![], None).is_empty());
    }

    #[test]
    fn a_mission_ends_as_the_running_game_s_does_and_once() {
        let run = |end| MissionNow { key: 7, end };
        let new = || Share {
            key: 7,
            ..Default::default()
        };
        let mut last = 0;
        // The runner, or a game alone: its own calls, and it says how it
        // ended.
        let mut s = new();
        let calls = vec![Information(1), DeadBoss(-1)];
        let other = MissionNow { key: 8, end: None };
        assert_eq!(s.settle(calls.clone(), Some(&other), &mut last).0, calls);
        assert!(matches!(s.now().end, Some((n, DeadBoss(-1))) if n != 0));
        // (Its own end stands, whoever runs the room later.)
        let late = run(Some((3, Complete(0))));
        assert!(s.settle(vec![], Some(&late), &mut last).0.is_empty());

        // A guest: his script's end is held, all else is his; the runner's
        // end comes once, however often it is said.
        let mut s = new();
        let own = vec![Information(1), Complete(2)];
        let (now, _) = s.settle(own, Some(&run(None)), &mut last);
        assert_eq!(now, [Information(1)]);
        assert_eq!(s.now().end, None);
        let end = run(Some((20, DeadBoss(-1))));
        assert_eq!(s.settle(vec![], Some(&end), &mut last).0, [DeadBoss(-1)]);
        assert_eq!(
            s.settle(vec![DeadBoss(-1)], Some(&end), &mut last),
            (vec![], false)
        );
        // He runs the room next: it is over, and he says so.
        assert!(s.settle(vec![DeadBoss(-1)], None, &mut last).0.is_empty());
        assert_eq!(s.now(), end);
        // He leaves and comes back: over, without a second bonus.
        assert_eq!(new().settle(vec![], Some(&end), &mut last), (vec![], true));

        // The runner leaves before the end: what his own came to stands, but
        // not a failure.
        for (own, kept) in [(Exit(-1), Some(Exit(-1))), (Failed, None)] {
            let mut s = new();
            s.settle(vec![own], Some(&run(None)), &mut last);
            let now = s.settle(vec![], None, &mut last).0;
            assert_eq!(now.first().copied(), kept);
        }

        // Failed there, tried again there, then won.
        let mut s = new();
        let failed = run(Some((30, Failed)));
        assert_eq!(s.settle(vec![], Some(&failed), &mut last).0, [Failed]);
        assert!(s.settle(vec![], Some(&run(None)), &mut last).0.is_empty());
        let won = run(Some((31, Complete(0))));
        assert_eq!(s.settle(vec![], Some(&won), &mut last).0, [Complete(0)]);
        let mut s = new();
        s.settle(vec![Failed], None, &mut last);
        s.settle(vec![Return], None, &mut last);
        assert_eq!(s.now().end, None);
    }
}
