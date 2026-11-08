//! Event records that act on the whole scene rather than one actor: camera
//! shake (0x27), game speed (0x20), voice fade-outs (0x53), pad rumble
//! (0x35), balloon windows that hold the clock (0x2D), cross-fades (0x1B)
//! and the pre-rendered movie (0x44).
use data::event_script::Command;

/// One 0x27 shake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    pub frame: i32,
    pub amplitude: [f32; 3],
    pub frames: i32,
    pub envelope: i16,
}

/// One 0x2D record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dialog {
    pub frame: i32,
    pub put: i16,
    pub message: i16,
    /// 0 open, 1 close, 2 wait until read.
    pub mode: i16,
    /// 0 balloon, 1 tutorial.
    pub kind: i16,
}

/// The two motors' keys of a 0x35 record: (time, strength) pairs.
pub type Motors = [Vec<(u32, u32)>; 2];

#[derive(Clone, Debug, Default)]
pub struct ScreenEffects {
    pub shakes: Vec<Shake>,
    /// 0x20: (frame, ticks, speed).
    pub speeds: Vec<(i32, i32, f32)>,
    /// 0x53: (frame, fade frames).
    pub voice_fades: Vec<(i32, i32)>,
    /// 0x35: (frame, the two motors' keys).
    pub rumbles: Vec<(i32, Motors)>,
    pub dialogs: Vec<Dialog>,
    /// 0x1B: (frame, frames, mode).
    pub cross_fades: Vec<(i32, i32, bool)>,
    /// 0x44: the movie's name (one per event).
    pub movie: Option<String>,
    /// 0x49 and 0x48 in script order.
    pub fogs: Vec<FogRecord>,
    /// 0x4B: (frame, sky shown).
    pub skies: Vec<(i32, bool)>,
}

/// An event fog record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FogRecord {
    /// 0x49 (FUN_14016f980): colour, near and the clamp; far is kept.
    Set {
        frame: i32,
        min: u8,
        max: u8,
        near: f32,
        colour: [u8; 3],
    },
    /// 0x48 (FUN_14016f4a0 each tick): black fog from near 0, far easing
    /// from `from` to `to` over `frames`.
    Black {
        frame: i32,
        frames: i32,
        from: f32,
        to: f32,
    },
}

impl FogRecord {
    fn frame(&self) -> i32 {
        match *self {
            FogRecord::Set { frame, .. } | FogRecord::Black { frame, .. } => frame,
        }
    }
}

/// The fog an event asks for at a frame: `far` None keeps the area's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EventFog {
    pub colour: [u8; 3],
    pub near: f32,
    pub far: Option<f32>,
    pub min: f32,
    pub max: f32,
}

impl ScreenEffects {
    pub fn new(commands: &[Command]) -> Self {
        let mut s = ScreenEffects::default();
        for c in commands {
            match c {
                Command::Shake {
                    frame,
                    amplitude,
                    frames,
                    envelope,
                } => s.shakes.push(Shake {
                    frame: i32::from(*frame),
                    amplitude: amplitude.map(f32::from),
                    frames: i32::from(*frames),
                    envelope: *envelope,
                }),
                Command::GameSpeed {
                    frame,
                    ticks,
                    speed,
                } => s
                    .speeds
                    .push((i32::from(*frame), i32::from(*ticks), *speed)),
                Command::VoiceFade { frame, time } => {
                    s.voice_fades.push((i32::from(*frame), i32::from(*time)))
                }
                Command::Vibration { frame, motors } => {
                    s.rumbles.push((i32::from(*frame), motors.clone()))
                }
                Command::Dialog {
                    frame,
                    put,
                    message,
                    mode,
                    kind,
                } => s.dialogs.push(Dialog {
                    frame: i32::from(*frame),
                    put: *put,
                    message: *message,
                    mode: *mode,
                    kind: *kind,
                }),
                Command::CrossFade {
                    frame,
                    frames,
                    mode,
                } => s
                    .cross_fades
                    .push((i32::from(*frame), i32::from(*frames), *mode)),
                Command::Movie { name, .. } => s.movie = Some(name.clone()),
                Command::Sky { frame, on } => s.skies.push((i32::from(*frame), *on)),
                Command::Fog {
                    frame,
                    min,
                    max,
                    near,
                    colour,
                } => s.fogs.push(FogRecord::Set {
                    frame: i32::from(*frame),
                    min: *min,
                    max: *max,
                    near: *near as f32,
                    colour: *colour,
                }),
                Command::BlackFog {
                    frame,
                    frames,
                    from,
                    to,
                } => s.fogs.push(FogRecord::Black {
                    frame: i32::from(*frame),
                    frames: i32::from(*frames),
                    from: *from,
                    to: *to,
                }),
                _ => {}
            }
        }
        s.speeds.sort_by_key(|x| x.0);
        s.shakes.sort_by_key(|x| x.frame);
        s
    }

    /// Whether the sky models are drawn at `frame` (0x4B, FUN_1402da9e0:
    /// bit 4 of the two sky models' +0x118); shown until a record says
    /// otherwise.
    pub fn sky(&self, frame: f32) -> bool {
        self.skies
            .iter()
            .filter(|s| s.0 as f32 <= frame)
            .max_by_key(|s| s.0)
            .is_none_or(|s| s.1)
    }

    /// The fog at `frame`: the last fog record started (None before any).
    pub fn fog(&self, frame: f32) -> Option<EventFog> {
        let r = self.fogs.iter().rev().find(|r| r.frame() as f32 <= frame)?;
        Some(match *r {
            FogRecord::Set {
                min,
                max,
                near,
                colour,
                ..
            } => EventFog {
                colour,
                near,
                far: None,
                min: f32::from(min),
                max: f32::from(max),
            },
            FogRecord::Black {
                frame: at,
                frames,
                from,
                to,
            } => {
                let k = if frames <= 0 {
                    1.
                } else {
                    ((frame - at as f32) / frames as f32).clamp(0., 1.)
                };
                EventFog {
                    colour: [0; 3],
                    near: 0.,
                    far: Some(from + (to - from) * k),
                    min: 0.,
                    max: 255.,
                }
            }
        })
    }

    /// The game speed at `frame` (FUN_1402d8f70 → FUN_1401545c0): each
    /// record eases from the speed before it to its own over its ticks;
    /// 1.0 at the event start.
    pub fn speed(&self, frame: f32) -> f32 {
        let mut before = 1.;
        let mut now = 1.;
        for &(at, ticks, speed) in &self.speeds {
            if at as f32 > frame {
                break;
            }
            // Ticks are 1/60 s: two per event frame.
            let done = if ticks <= 0 {
                1.
            } else {
                ((frame - at as f32) * 2. / ticks as f32).clamp(0., 1.)
            };
            now = before + (speed - before) * done;
            before = speed;
        }
        now
    }

    /// The shake running at `frame`, as its envelope factor (FUN_140528920):
    /// 0 flat, 1 triangle, 2 ramp up, 3 ramp down. A later shake replaces an
    /// earlier one.
    pub fn shake(&self, frame: f32) -> Option<(Shake, f32)> {
        let s = *self.shakes.iter().rev().find(|s| s.frame as f32 <= frame)?;
        let duration = s.frames as f32;
        let t = frame - s.frame as f32;
        if duration <= 0. || t >= duration {
            return None;
        }
        let k = t / duration;
        let factor = match s.envelope {
            0 => 1.,
            1 => 2. * if k > 0.5 { 1. - k } else { k },
            2 => k,
            3 => 1. - k,
            _ => 0.,
        };
        Some((s, factor))
    }

    /// The two motors' strengths (0..=255) at `frame` (FUN_14019b1d0: the
    /// key pair around the time gives the later key's strength scaled by
    /// the share of the gap passed — not a blend from the earlier one).
    pub fn rumble(&self, frame: f32) -> [u8; 2] {
        let Some((at, motors)) = self.rumbles.iter().rev().find(|r| r.0 as f32 <= frame) else {
            return [0; 2];
        };
        let t = frame - *at as f32;
        motors.clone().map(|keys| {
            keys.windows(2)
                .find(|w| (w[0].0 as f32) <= t && t < w[1].0 as f32)
                .map_or(0, |w| {
                    let span = (w[1].0 - w[0].0) as f32;
                    (w[1].1 as f32 * (t - w[0].0 as f32) / span) as u8
                })
        })
    }

    /// The balloon windows open at `frame`, by (put, message), and kind.
    pub fn windows_at(&self, frame: f32) -> Vec<Dialog> {
        let mut open: Vec<Dialog> = Vec::new();
        for d in self.dialogs.iter().filter(|d| d.frame as f32 <= frame) {
            match d.mode {
                0 => open.push(*d),
                1 => open.retain(|o| (o.put, o.message) != (d.put, d.message)),
                _ => {}
            }
        }
        open
    }

    /// The first wait (mode 2) at or before `frame` that is not yet done,
    /// with a window still open for it. A wait in the same frame as its
    /// window's opening does not hold (FUN_1402d0100).
    pub fn wait_at(&self, frame: f32, done: &[usize]) -> Option<usize> {
        self.dialogs.iter().enumerate().position(|(i, d)| {
            d.mode == 2
                && d.frame as f32 <= frame
                && !done.contains(&i)
                && self
                    .dialogs
                    .iter()
                    .rev()
                    .find(|o| {
                        o.mode == 0
                            && o.frame <= d.frame
                            && (o.put, o.message) == (d.put, d.message)
                    })
                    .is_some_and(|o| o.frame < d.frame)
        })
    }

    /// The cross-fade running at `frame`: its start and the old picture's
    /// alpha (0..=1), `128 * remaining / duration` (FUN_140163110).
    pub fn cross_fade(&self, frame: f32) -> Option<(i32, f32)> {
        let &(at, frames, mode) = self
            .cross_fades
            .iter()
            .rev()
            .find(|c| c.0 as f32 <= frame)?;
        // Mode 0 runs two ticks (one frame) shorter.
        let duration = if mode {
            frames as f32
        } else {
            frames as f32 - 1.
        };
        let remaining = duration - (frame - at as f32);
        (duration > 0. && remaining > 0.).then(|| (at, (remaining / duration).clamp(0., 1.)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_follows_the_last_record_and_fog_eases() {
        let s = ScreenEffects::new(&[
            Command::Sky {
                frame: 10,
                on: false,
            },
            Command::Sky {
                frame: 50,
                on: true,
            },
            Command::BlackFog {
                frame: 0,
                frames: 10,
                from: 6000.,
                to: 2000.,
            },
        ]);
        assert!(s.sky(5.));
        assert!(!s.sky(20.));
        assert!(s.sky(60.));
        let f = s.fog(5.).unwrap();
        assert_eq!((f.far, f.colour), (Some(4000.), [0; 3]));
    }

    #[test]
    fn game_speed_eases_from_the_last_one() {
        let s = ScreenEffects::new(&[
            Command::GameSpeed {
                frame: 10,
                ticks: 20,
                speed: 0.2,
            },
            Command::GameSpeed {
                frame: 40,
                ticks: 0,
                speed: 1.0,
            },
        ]);
        assert_eq!(s.speed(5.), 1.);
        assert!((s.speed(15.) - 0.6).abs() < 1e-6);
        assert!((s.speed(30.) - 0.2).abs() < 1e-6);
        assert_eq!(s.speed(40.), 1.);
    }

    #[test]
    fn shakes_follow_their_envelope() {
        let s = ScreenEffects::new(&[Command::Shake {
            frame: 0,
            amplitude: [10, 0, 0],
            frames: 10,
            envelope: 1,
        }]);
        assert!((s.shake(2.5).unwrap().1 - 0.5).abs() < 1e-6);
        assert!((s.shake(7.5).unwrap().1 - 0.5).abs() < 1e-6);
        assert!(s.shake(10.).is_none());
    }

    #[test]
    fn rumble_scales_the_later_key() {
        let s = ScreenEffects::new(&[Command::Vibration {
            frame: 100,
            motors: [vec![(0, 50), (10, 200)], vec![]],
        }]);
        assert_eq!(s.rumble(105.), [100, 0]);
        assert_eq!(s.rumble(120.), [0, 0]);
    }

    #[test]
    fn a_wait_holds_only_after_its_window_opened() {
        let d = |frame, mode| Command::Dialog {
            frame,
            put: 1,
            message: 7,
            mode,
            kind: 0,
        };
        let s = ScreenEffects::new(&[d(10, 0), d(39, 2), d(40, 1), d(50, 0), d(50, 2)]);
        assert_eq!(s.windows_at(20.).len(), 1);
        assert_eq!(s.wait_at(39., &[]), Some(1));
        assert_eq!(s.wait_at(39., &[1]), None);
        assert!(s.windows_at(45.).is_empty());
        // Opened and waited on in the same frame: no hold.
        assert_eq!(s.wait_at(50., &[1]), None);
    }
}
