//! When to show what another player's game said (`other_players.rs`,
//! `shared_enemies.rs`). His game says once a tick where his Sora and his
//! room's enemies are, but the network brings it unevenly: two at once, none
//! for a while, one after a later one, one never. So each is shown a little
//! after it was said, by a clock of this game's own that runs a tick a tick:
//! as little later as the connection has lately needed, from one tick on a
//! wired network to six (a tenth of a second) on a bad one. What comes in time
//! is shown at its own moment, whatever it met on the way. [rewrite design:
//! the original has one player; the idea of one steady clock measured from the
//! fastest arrivals is `CREDITS.md`'s co-op project's]

use std::collections::VecDeque;

/// Arrivals looked back on (a second and a half).
const WINDOW: usize = 90;
/// So many in a row all late, or all early: one of the two games' own clocks
/// stood still a while, and what was known before counts no more.
const RECENT: usize = 12;
/// One in so many is thought to have come sooner than the network brings
/// them: a long frame of this game hears what came in it on its first tick,
/// before it has made up its own.
const EARLY: usize = 6;
/// The ticks what was said waits at least and at most.
const LEAST: f64 = 1.;
const MOST: f64 = 6.;
/// The share of a second's arrivals the wait may miss, one in so many.
const MISSED: usize = 20;
/// The share of its error the clock makes up a tick, near its place and far
/// from it, and how far off it is put right at once.
const PULL: f64 = 0.05;
const PULL_FAR: f64 = 0.125;
const PUT_RIGHT: f64 = 30.;
/// Ticks a thing goes on at its last pace with nothing newer to go by.
pub const CARRY: f64 = 6.;
/// The other game started again, when it counts from so much before.
pub const RESTARTED: u64 = 600;
/// Something that moved further than this a tick was put there.
pub const PUT_THERE: f32 = 200.;

/// One other game's clock as this one follows it.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    /// Ticks of this game counted here.
    now: i64,
    newest: Option<u64>,
    /// Of each arrival: how far this count was past his when it came, and
    /// past the first tick it filled in (what was lost before it was waited
    /// for as well).
    arrivals: VecDeque<(i64, i64)>,
    play: Option<f64>,
}

impl Clock {
    /// A tick of this game begins.
    pub fn begin(&mut self) {
        self.now += 1;
    }

    /// What his game said on its tick `sent` came. True when he counts from the
    /// start again: what was kept of him is of another run.
    pub fn heard(&mut self, sent: u64) -> bool {
        let again = self.newest.is_some_and(|n| sent + RESTARTED < n);
        if again {
            *self = Clock {
                now: self.now,
                ..Default::default()
            };
        }
        let past = self.now - sent as i64;
        // (After a pause of his there was nothing to wait for.)
        let filled = match self.newest {
            Some(n) if sent > n && sent - n <= RECENT as u64 => self.now - (n as i64 + 1),
            _ => past,
        };
        self.newest = Some(self.newest.map_or(sent, |n| n.max(sent)));
        // (This game stood still for longer, in a load: what came before it
        // was not late.)
        if self
            .arrivals
            .front()
            .is_some_and(|a| past + (PUT_RIGHT as i64) < a.0)
        {
            self.arrivals.clear();
        }
        self.arrivals.push_back((past, filled));
        if self.arrivals.len() > WINDOW {
            self.arrivals.pop_front();
        }
        if let Some(from) = self.arrivals.len().checked_sub(RECENT)
            && let Some(all) = self.least()
        {
            let lately = self.arrivals.iter().skip(from).map(|a| a.0);
            if lately.clone().all(|p| p > all + MOST as i64)
                || lately.clone().all(|p| p + (MOST as i64) < all)
            {
                self.arrivals.drain(..from);
            }
        }
        again
    }

    /// How far this count is past his when what he says comes as fast as the
    /// network brings it.
    fn least(&self) -> Option<i64> {
        let mut past: Vec<i64> = self.arrivals.iter().map(|a| a.0).collect();
        past.sort_unstable();
        past.get(past.len() / EARLY).copied()
    }

    /// The ticks what he says waits now.
    pub fn delay(&self) -> f64 {
        let Some(least) = self.least() else {
            return LEAST;
        };
        let mut late: Vec<i64> = self.arrivals.iter().map(|a| a.1 - least).collect();
        late.sort_unstable();
        let at = (late.len() - 1) - (late.len() - 1) / MISSED;
        (late[at] as f64).clamp(LEAST, MOST)
    }

    /// The tick of his to show now (None before anything was heard). It never
    /// goes back, and no further than [`CARRY`] past the newest heard.
    pub fn play(&mut self) -> Option<f64> {
        let newest = self.newest? as f64;
        let least = self.least()?;
        let aim = (self.now - least) as f64 - self.delay();
        let at = match self.play {
            Some(p) if (aim - p - 1.).abs() <= PUT_RIGHT => {
                let off = aim - (p + 1.);
                let pull = if off.abs() > MOST { PULL_FAR } else { PULL };
                let next = p + 1. + off * pull;
                if (aim - next).abs() < 0.1 { aim } else { next }.max(p)
            }
            _ => aim,
        };
        let at = at.min(newest + CARRY);
        self.play = Some(at);
        Some(at)
    }

    pub fn newest(&self) -> Option<u64> {
        self.newest
    }

    /// The ticks what he said on `sent` was on its way, past the fastest.
    pub fn late(&self, sent: u64) -> i64 {
        self.least().map_or(0, |l| self.now - sent as i64 - l)
    }
}

/// Puts a thing that was carried on past what was known of it back on its way
/// a little at a time, not at a stroke.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ease {
    off: [f32; 3],
    /// Where it was shown last, and at what pace it was being carried on.
    carried: Option<([f32; 3], [f32; 3])>,
}

/// What is left of the error after a tick.
const EASED: f32 = 0.8;

impl Ease {
    /// Where to show it, with `at` its place by what is known now; `carried`:
    /// the pace it is carried on at, with nothing newer to go by.
    pub fn show(&mut self, at: [f32; 3], carried: Option<[f32; 3]>) -> [f32; 3] {
        match (self.carried, carried) {
            (Some((was, pace)), None) => {
                self.off = [0, 1, 2].map(|k| was[k] + pace[k] - at[k]);
                if length(self.off) > PUT_THERE {
                    self.off = [0.; 3];
                }
            }
            _ => self.off = self.off.map(|v| v * EASED),
        }
        if length(self.off) < 0.05 {
            self.off = [0.; 3];
        }
        let shown = [0, 1, 2].map(|k| at[k] + self.off[k]);
        self.carried = carried.map(|pace| (shown, pace));
        shown
    }
}

pub fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|c| c * c).sum::<f32>().sqrt()
}

/// The pace between two places `span` ticks apart (none when it was put there).
pub fn pace(from: [f32; 3], to: [f32; 3], span: u64) -> [f32; 3] {
    let v = [0, 1, 2].map(|k| (to[k] - from[k]) / span.max(1) as f32);
    if length(v) > PUT_THERE { [0.; 3] } else { v }
}

/// The turn from `a` to `b`, the short way.
pub fn turn(a: f32, b: f32) -> f32 {
    (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A network between two games for the tests: each packet takes `delay`
    /// ticks and up to `jitter` more, `loss` in a hundred never come, and every
    /// so often it holds everything back for `stall` ticks.
    #[derive(Clone, Copy)]
    pub struct Lag {
        pub delay: f64,
        pub jitter: f64,
        pub loss: u32,
        pub stall: u32,
    }

    pub const WIRED: Lag = Lag {
        delay: 0.2,
        jitter: 0.6,
        loss: 0,
        stall: 0,
    };
    pub const WIRELESS: Lag = Lag {
        delay: 0.5,
        jitter: 3.,
        loss: 2,
        stall: 5,
    };
    pub const BAD: Lag = Lag {
        delay: 3.,
        jitter: 6.,
        loss: 8,
        stall: 8,
    };

    /// The same numbers every run.
    pub struct Dice(pub u32);
    impl Dice {
        pub fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0
        }
        pub fn part(&mut self) -> f64 {
            f64::from(self.next() % 10_000) / 10_000.
        }
    }

    impl Lag {
        /// The packets that arrive on each of `ticks` ticks, by the tick they
        /// were sent on, in the order they come.
        pub fn arrivals(self, ticks: u64) -> Vec<Vec<u64>> {
            let mut dice = Dice(0x2545_f491);
            let mut out = vec![Vec::new(); ticks as usize + 1];
            let mut held = 0u64;
            for sent in 0..ticks {
                if self.stall > 0 && dice.next().is_multiple_of(180) {
                    held = sent + u64::from(self.stall);
                }
                if dice.next() % 100 < self.loss {
                    continue;
                }
                let at = (sent as f64).max(held as f64) + self.delay + dice.part() * self.jitter;
                if let Some(o) = out.get_mut(at.ceil() as usize) {
                    o.push(sent);
                }
            }
            out
        }
    }

    /// A runner who turns, stops and starts again.
    pub fn path(t: f64) -> [f32; 3] {
        let leg = (t / 90.).floor();
        let part = t - leg * 90.;
        let moved = |n: f64| (n * 60.) as f32 * 8.;
        let x = moved(leg) + part.min(60.) as f32 * 8.;
        [x, 0., (t / 40.).sin() as f32 * 60.]
    }

    /// What an eye would see of the path through `lag`: the mean and the worst
    /// of the steps' unevenness (how much a tick's step differs from the one
    /// before it), and the ticks behind on average.
    fn seen(lag: Lag, mut show: impl FnMut(&[u64]) -> Option<[f32; 3]>) -> (f32, u32, f64) {
        let (mut last, mut step): (Option<[f32; 3]>, Option<[f32; 3]>) = (None, None);
        let (mut rough, mut jumps, mut n, mut behind) = (0., 0, 0, 0.);
        for (t, came) in lag.arrivals(3600).iter().enumerate() {
            let Some(at) = show(came) else { continue };
            if t > 300 {
                if let (Some(l), Some(s)) = (last, step) {
                    let now = [0, 1, 2].map(|k| at[k] - l[k]);
                    let d = length([0, 1, 2].map(|k| now[k] - s[k]));
                    rough += d;
                    // (A runner's stop is a change of 8.)
                    jumps += u32::from(d > 9.);
                    n += 1;
                }
                let age = (0..40).min_by(|&a, &b| {
                    let far = |a: i32| {
                        let p = path(t as f64 - f64::from(a) / 2.);
                        length([0, 1, 2].map(|k| p[k] - at[k]))
                    };
                    far(a).total_cmp(&far(b))
                });
                behind += f64::from(age.unwrap_or(0)) / 2.;
            }
            if let Some(l) = last {
                step = Some([0, 1, 2].map(|k| at[k] - l[k]));
            }
            last = Some(at);
        }
        (rough / n as f32, jumps, behind / f64::from(n))
    }

    /// The path as the clock shows it.
    fn by_the_clock() -> impl FnMut(&[u64]) -> Option<[f32; 3]> {
        let mut clock = Clock::default();
        let mut ease = Ease::default();
        let mut kept: BTreeMap<u64, [f32; 3]> = BTreeMap::new();
        move |came| {
            clock.begin();
            for &sent in came {
                clock.heard(sent);
                kept.insert(sent, path(sent as f64));
            }
            let play = clock.play()?;
            let (&t, &a) = kept.range(..=play as u64).next_back()?;
            let past = (play - t as f64) as f32;
            let next = kept.range(t + 1..).next().map(|(t, p)| (*t, *p));
            let before = kept.range(..t).next_back().map(|(t, p)| (*t, *p));
            let (at, carried) = match next {
                Some((to, b)) => {
                    let part = past / (to - t) as f32;
                    ([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * part), None)
                }
                None => {
                    let v = before.map_or([0.; 3], |(b, p)| pace(p, a, t - b));
                    let on = past.min(CARRY as f32);
                    ([0, 1, 2].map(|k| a[k] + v[k] * on), Some(v))
                }
            };
            Some(ease.show(at, carried))
        }
    }

    /// The enemies before this clock: the newest message, carried on while the
    /// next is late.
    fn by_the_newest() -> impl FnMut(&[u64]) -> Option<[f32; 3]> {
        let (mut newest, mut before): (Option<u64>, Option<u64>) = (None, None);
        let mut quiet = 0.;
        move |came| {
            let fresh = came
                .iter()
                .copied()
                .max()
                .filter(|s| newest.is_none_or(|n| *s > n));
            match fresh {
                Some(s) => (before, newest, quiet) = (newest, Some(s), 0.),
                None => quiet += 1f64,
            }
            let (n, b) = (newest?, before?);
            let v = pace(path(b as f64), path(n as f64), n - b);
            let at = path(n as f64);
            Some([0, 1, 2].map(|k| at[k] + v[k] * quiet.min(6.) as f32))
        }
    }

    #[test]
    fn a_bad_network_is_shown_evenly() {
        for (name, lag, ticks) in [
            ("wired", WIRED, 2.),
            ("wireless", WIRELESS, 6.),
            ("bad", BAD, 12.),
        ] {
            let (was, was_jumps, was_behind) = seen(lag, by_the_newest());
            let (is, jumps, behind) = seen(lag, by_the_clock());
            println!(
                "{name}: unevenness {was:.2} -> {is:.2} a tick, jumps {was_jumps} -> {jumps} in 55 s, \
                 behind {was_behind:.1} -> {behind:.1} ticks"
            );
            assert!(behind <= ticks, "{name}: {behind}");
            assert!(is <= was + 0.05, "{name}: {is} was {was}");
            if name != "wired" {
                assert!(is * 2. < was, "{name}: {is} was {was}");
                assert!(jumps * 10 <= was_jumps, "{name}: {jumps} was {was_jumps}");
            }
        }
    }

    /// One a tick on a wired network waits a single tick; a pause of his whole
    /// game is over in a fifth of a second; this game's own leaves nothing.
    #[test]
    fn the_wait_is_as_short_as_the_network_lets_it() {
        let mut c = Clock::default();
        for t in 0..200u64 {
            c.begin();
            c.heard(t);
            let p = c.play().unwrap();
            assert_eq!(p, t as f64 - 1.);
        }
        // His game stands still for forty ticks, his count too.
        for _ in 0..40 {
            c.begin();
            let p = c.play().unwrap();
            assert!(p <= 199. + CARRY);
        }
        for t in 200..260u64 {
            c.begin();
            c.heard(t);
            c.play();
        }
        let p = c.play.unwrap();
        assert!((259. - p) < 4., "{p}");
        // This game stands still for a hundred: at the newest at once.
        c.begin();
        for t in 260..360u64 {
            c.heard(t);
        }
        assert!(359. - c.play().unwrap() <= 2. * MOST);
        for t in 360..400u64 {
            c.begin();
            c.heard(t);
            c.play();
        }
        assert!(399. - c.play.unwrap() <= MOST);
        // He started again.
        assert!(!c.heard(300));
        assert!(!c.heard(1000));
        assert!(c.heard(3));
        assert_eq!(c.newest(), Some(3));
    }

    /// A long frame of this game (nine ticks, every second and a half) hears
    /// all that came in it on its first tick. It does not make the wait longer.
    #[test]
    fn a_long_frame_of_this_game_costs_no_wait() {
        let mut c = Clock::default();
        let mut heard = 0u64;
        for t in 1..1200u64 {
            let long = t % 90;
            if long < 9 && t > 90 {
                continue;
            }
            let ticks = if long == 9 && t > 90 { 10 } else { 1 };
            for k in 0..ticks {
                c.begin();
                if k == 0 {
                    (heard..t).for_each(|sent| {
                        c.heard(sent);
                    });
                    heard = t;
                }
                c.play();
            }
            if t > 90 {
                let behind = (t - 1) as f64 - c.play.unwrap();
                assert!((0. ..=2.5).contains(&behind), "{t}: {behind}");
            }
        }
    }

    #[test]
    fn what_was_carried_too_far_comes_back_in_steps() {
        let mut e = Ease::default();
        let v = [8., 0., 0.];
        assert_eq!(e.show([0.; 3], Some(v)), [0.; 3]);
        assert_eq!(e.show([8., 0., 0.], Some(v)), [8., 0., 0.]);
        // He had stopped at 8.
        let first = e.show([8., 0., 0.], None);
        assert_eq!(first, [16., 0., 0.]);
        let mut x = first[0];
        for _ in 0..40 {
            let next = e.show([8., 0., 0.], None)[0];
            assert!(next <= x && x - next < 2.);
            x = next;
        }
        assert_eq!(x, 8.);
        // (One put elsewhere is there at once.)
        let mut e = Ease::default();
        e.show([0.; 3], Some(v));
        assert_eq!(e.show([900., 0., 0.], None), [900., 0., 0.]);
    }
}
