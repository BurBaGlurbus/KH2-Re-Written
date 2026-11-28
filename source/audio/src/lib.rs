//! Sound output for the test room: a software mixer (safe) feeding the
//! Windows waveOut device (the only FFI, in `winmm`) or, elsewhere, cpal's
//! default output. Clips arrive already decoded; voices are resampled
//! linearly to the device rate.
use std::sync::{Arc, Mutex};

#[cfg(not(windows))]
mod cpal_device;
pub mod memory;
pub mod reverb;
pub mod spatial;
#[cfg(windows)]
mod winmm;

#[cfg(not(windows))]
use cpal_device as device;
#[cfg(windows)]
use winmm as device;

/// Device format: 16-bit stereo.
pub const RATE: u32 = 48_000;

/// How long a sound started now takes to reach the speakers: the frames the
/// output keeps queued (the system's own mixer adds its own, not counted).
pub fn output_latency() -> f32 {
    device::QUEUED_FRAMES as f32 / RATE as f32
}
const MAX_VOICES: usize = 32;

/// A decoded sound: interleaved 16-bit samples with an optional loop range
/// in frames (end inclusive).
#[derive(Debug, Clone)]
pub struct Clip {
    pub channels: u16,
    pub rate: u32,
    pub samples: Arc<[i16]>,
    pub loop_frames: Option<(u32, u32)>,
    /// The sound's bus (its SCD header's +1 byte, which both the exe's SE
    /// player FUN_1401398e0 and its voice player FUN_1401dfbb0 hand to the
    /// engine); [`VOICE_BUS`] takes the Voices volume.
    pub bus: u8,
}

/// Bus 3, whose volume the Game Settings' Voices row sets (CSoundMenu ->
/// FUN_140138440).
pub const VOICE_BUS: u8 = 3;
/// Bus 1, the BGM row's (FUN_140137d50): a sound authored on it takes the
/// music volume like the field and battle tracks.
pub const MUSIC_BUS: u8 = 1;
/// The buses a menu's pause stops (FUN_140138e80: 2, 3, 5, 6, 7, 8 with a
/// fade of 0x14); bus 4 and the music go on.
pub const PAUSED_BUSES: [u8; 6] = [2, 3, 5, 6, 7, 8];
/// That fade, taken as 20 frames at 60 a second [I: the Sd unit].
const PAUSE_FADE_SECONDS: f32 = 20. / 60.;
/// FUN_140138e80 mode 2's factor on the music (DAT_140623a4c).
const MENU_MUSIC_DUCK: f32 = 0.5;

/// A menu's sound pause (FUN_1402eb810 -> FUN_1401dcbf0 -> FUN_140138e80):
/// mode 0 none, 1 everything paused (an event is current: the music too),
/// 2 the music at half; the paused buses fade out and then stand still.
#[derive(Clone, Copy, Debug)]
struct MenuPause {
    mode: u8,
    /// The paused buses' level, 1 to 0 as the pause fades in.
    level: f32,
}

impl Default for MenuPause {
    fn default() -> Self {
        Self { mode: 0, level: 1. }
    }
}

impl Clip {
    fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }

    fn frame(&self, index: usize) -> [f32; 2] {
        let c = self.channels as usize;
        let at = index * c;
        let left = self.samples[at] as f32;
        let right = if c > 1 {
            self.samples[at + 1] as f32
        } else {
            left
        };
        if c >= 4 {
            // Quad (front L/R, rear L/R) folded to stereo [inferred: the
            // exe hands 4 channels to XAudio2].
            return [
                left + self.samples[at + 2] as f32,
                right + self.samples[at + 3] as f32,
            ];
        }
        [left, right]
    }
}

struct Voice {
    clip: Clip,
    key: u32,
    position: f64,
    step: f64,
    gain: f32,
    /// Left and right gains of a mono voice (the panner's, `spatial`); a
    /// voice of two or more channels keeps its own.
    pan: [f32; 2],
    /// Gain change per output frame, the target, and whether reaching it
    /// stops (or pauses) the voice.
    fade: Option<(f32, f32, FadeEnd)>,
    paused: bool,
    /// Paused by a fade's end (`FadeEnd::Pause`), not held: a paused voice
    /// does not advance, so a later fade that would stop it could never
    /// finish (see `fade`).
    parked: bool,
    /// Plays on silent (a placed request muted for the frame, request
    /// +0x28 bit 3 of FUN_1401df020; the next move clears it).
    muted: bool,
    /// The voice also feeds the room reverb (`reverb`).
    send: bool,
}

/// What happens when a fade reaches its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeEnd {
    Hold,
    Stop,
    Pause,
}

/// The mixer's voices by state (`Mixer::census`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceCensus {
    pub voices: usize,
    pub loops: usize,
    pub paused: usize,
    pub muted: usize,
    pub silent: usize,
    /// The keys of the looping voices, once each.
    pub loop_keys: Vec<u32>,
}

/// A source that renders its own interleaved stereo at `RATE` (-1..1).
pub type Stream = Box<dyn FnMut(&mut [f32]) + Send>;

#[derive(Default)]
pub struct Mixer {
    voices: Vec<Voice>,
    stream: Option<Stream>,
    gains: Gains,
    /// `mix`'s buffers, kept so the output callback does not allocate.
    sum: Vec<f32>,
    rendered: Vec<f32>,
    /// The loudest output sample since `take_peak` (a check that sound
    /// reaches the device).
    peak: u16,
    /// The room reverb and its mono send buffer.
    reverb: Option<reverb::Reverb>,
    send: Vec<f32>,
    menu: MenuPause,
}

/// Output volumes: `music` for the voices of `music_keys`, `effects` for
/// every other voice and the stream.
struct Gains {
    music: f32,
    effects: f32,
    /// Clips on [`VOICE_BUS`].
    voices: f32,
    music_keys: Vec<u32>,
}

impl Default for Gains {
    fn default() -> Self {
        Self {
            music: 1.,
            effects: 1.,
            voices: 1.,
            music_keys: Vec::new(),
        }
    }
}

impl Mixer {
    /// The loudest sample handed to the device since the last call.
    pub fn take_peak(&mut self) -> u16 {
        std::mem::take(&mut self.peak)
    }

    /// Starts `clip`; `key` identifies the request for `stop`. The oldest
    /// voice is dropped past the voice limit.
    pub fn play(&mut self, clip: Clip, key: u32, gain: f32, pitch: f32) {
        self.play_panned(clip, key, gain, pitch, [1., 1.]);
    }

    /// `play` with left and right gains for a mono clip.
    pub fn play_panned(&mut self, clip: Clip, key: u32, gain: f32, pitch: f32, pan: [f32; 2]) {
        self.start(clip, key, gain, pitch, pan, false);
    }

    /// `play_panned` for a voice that also feeds the room reverb (its pan
    /// gains summed to mono, send 1.0: FUN_1400d18f0).
    pub fn play_reverberant(&mut self, clip: Clip, key: u32, gain: f32, pitch: f32, pan: [f32; 2]) {
        self.start(clip, key, gain, pitch, pan, true);
    }

    /// The reverb's wet return (presetWet × the room's level); 0 turns it
    /// off.
    pub fn set_reverb(&mut self, wet: f32) {
        match self.reverb.as_mut() {
            Some(r) => r.wet = wet,
            None if wet > 0. => {
                let mut r = reverb::Reverb::new(RATE);
                r.wet = wet;
                self.reverb = Some(r);
            }
            None => {}
        }
    }

    fn start(&mut self, clip: Clip, key: u32, gain: f32, pitch: f32, pan: [f32; 2], send: bool) {
        if clip.frames() == 0 {
            return;
        }
        if self.voices.len() >= MAX_VOICES {
            // The oldest one-shot goes first, then the oldest loop; the
            // music (and a voice's only copy of a bed) last.
            let music = &self.gains.music_keys;
            let oldest = self
                .voices
                .iter()
                .position(|v| v.clip.loop_frames.is_none() && !music.contains(&v.key))
                .or_else(|| self.voices.iter().position(|v| !music.contains(&v.key)))
                .unwrap_or(0);
            self.voices.remove(oldest);
        }
        let step = clip.rate as f64 / RATE as f64 * pitch as f64;
        let pan = if clip.channels == 1 { pan } else { [1., 1.] };
        self.voices.push(Voice {
            clip,
            key,
            position: 0.,
            step,
            gain,
            pan,
            fade: None,
            paused: false,
            parked: false,
            muted: false,
            send,
        });
    }

    /// Moves the voices of `key` to a new gain and stereo place (a placed
    /// request that follows its source, FUN_1401deee0). A fading voice
    /// keeps its fade's gain; voices of two or more channels keep their
    /// own pan.
    pub fn place(&mut self, key: u32, gain: f32, pan: [f32; 2]) {
        for v in self.voices.iter_mut().filter(|v| v.key == key) {
            if v.fade.is_none() {
                v.gain = gain;
            }
            if v.clip.channels == 1 {
                v.pan = pan;
            }
        }
    }

    /// Ramps the voices of `key` linearly to `target` over `seconds`. A
    /// voice a fade paused (the field track under battle music) is silent
    /// and does not advance, so a fade that stops it ends it at once:
    /// otherwise it would wait for good and a later `resume` of its key
    /// would bring it back over the voice that replaced it.
    pub fn fade(&mut self, key: u32, target: f32, seconds: f32, end: FadeEnd) {
        if end == FadeEnd::Stop {
            self.voices.retain(|v| !(v.key == key && v.parked));
        }
        let frames = (seconds * RATE as f32).max(1.);
        for v in self.voices.iter_mut().filter(|v| v.key == key) {
            v.fade = Some(((target - v.gain) / frames, target, end));
        }
    }

    /// Resumes paused voices of `key`, ramping up to `target`.
    pub fn resume(&mut self, key: u32, target: f32, seconds: f32) {
        for v in self.voices.iter_mut().filter(|v| v.key == key) {
            v.paused = false;
            v.parked = false;
        }
        self.fade(key, target, seconds, FadeEnd::Hold);
    }

    /// Holds (`true`) or releases every voice of `key` at its position,
    /// without a fade.
    pub fn hold(&mut self, key: u32, held: bool) {
        for v in self.voices.iter_mut().filter(|v| v.key == key) {
            v.paused = held;
            v.parked = false;
        }
    }

    /// Silences (`true`) or sounds again every voice of `key`; a muted
    /// voice keeps its place, gain and fade.
    pub fn mute(&mut self, key: u32, muted: bool) {
        for v in self.voices.iter_mut().filter(|v| v.key == key) {
            v.muted = muted;
        }
    }

    pub fn paused(&self, key: u32) -> bool {
        self.voices.iter().any(|v| v.key == key && v.paused)
    }

    /// Fades out every looping voice `keep` does not name, over `seconds`.
    /// Returns how many.
    pub fn stop_loops(&mut self, seconds: f32, keep: impl Fn(u32) -> bool) -> usize {
        let frames = (seconds * RATE as f32).max(1.);
        let before = self.voices.len();
        self.voices
            .retain(|v| !(v.parked && v.clip.loop_frames.is_some() && !keep(v.key)));
        let mut n = before - self.voices.len();
        for v in self
            .voices
            .iter_mut()
            .filter(|v| v.clip.loop_frames.is_some() && !keep(v.key))
        {
            v.fade = Some((-v.gain / frames, 0., FadeEnd::Stop));
            n += 1;
        }
        n
    }

    /// Fades out the looping voices of `key` over `seconds` and stops them;
    /// its one-shots play on. Returns how many.
    pub fn end_loops(&mut self, key: u32, seconds: f32) -> usize {
        let frames = (seconds * RATE as f32).max(1.);
        let before = self.voices.len();
        self.voices
            .retain(|v| !(v.key == key && v.parked && v.clip.loop_frames.is_some()));
        let mut n = before - self.voices.len();
        for v in self
            .voices
            .iter_mut()
            .filter(|v| v.key == key && v.clip.loop_frames.is_some())
        {
            v.fade = Some((-v.gain / frames, 0., FadeEnd::Stop));
            n += 1;
        }
        n
    }

    pub fn stop(&mut self, key: u32) {
        self.voices.retain(|v| v.key != key);
    }

    pub fn playing(&self, key: u32) -> bool {
        self.voices.iter().any(|v| v.key == key)
    }

    /// Where the first voice of `key` is in its clip, in seconds.
    pub fn position_seconds(&self, key: u32) -> Option<f32> {
        self.voices
            .iter()
            .find(|v| v.key == key)
            .map(|v| (v.position / f64::from(v.clip.rate.max(1))) as f32)
    }

    /// Moves the voices of `key` to `seconds` into their clip. Past a
    /// looping clip's loop end the place wraps within the loop; another
    /// clip stays at its last frame.
    pub fn seek_seconds(&mut self, key: u32, seconds: f32) {
        for v in self.voices.iter_mut().filter(|v| v.key == key) {
            let frames = v.clip.frames() as f64;
            let mut place = f64::from(seconds.max(0.)) * f64::from(v.clip.rate);
            if let Some((start, end)) = v.clip.loop_frames {
                let (start, end) = (f64::from(start), (f64::from(end) + 1.).min(frames));
                if place >= end && end > start {
                    place = start + (place - start) % (end - start);
                }
            }
            v.position = place.min((frames - 1.).max(0.));
        }
    }

    pub fn voices(&self) -> usize {
        self.voices.len()
    }

    /// What the voices are doing, for a census: looping, paused, muted, or
    /// held at no gain with no fade to end them.
    pub fn census(&self) -> VoiceCensus {
        let mut c = VoiceCensus {
            voices: self.voices.len(),
            ..VoiceCensus::default()
        };
        for v in &self.voices {
            if v.clip.loop_frames.is_some() {
                c.loops += 1;
                c.loop_keys.push(v.key);
            }
            c.paused += usize::from(v.paused);
            c.muted += usize::from(v.muted);
            c.silent += usize::from(v.gain <= 0. && v.fade.is_none());
        }
        c.loop_keys.sort_unstable();
        c.loop_keys.dedup();
        c
    }

    /// Adds (or with None removes) a stream mixed over the voices.
    pub fn set_stream(&mut self, stream: Option<Stream>) {
        self.stream = stream;
    }

    pub fn has_stream(&self) -> bool {
        self.stream.is_some()
    }

    /// Sets the output volumes (see `Gains`); they apply from the next
    /// buffer.
    pub fn set_gains(&mut self, music: f32, effects: f32, voices: f32, music_keys: &[u32]) {
        self.gains = Gains {
            music,
            effects,
            voices,
            music_keys: music_keys.to_vec(),
        };
    }

    /// FUN_140138e80 through the menus' pause stack: 0 resumes, 1 pauses
    /// the paused buses and the music, 2 pauses the buses and halves the
    /// music.
    pub fn set_menu_pause(&mut self, mode: u8) {
        self.menu.mode = mode;
    }

    /// Mixes into interleaved stereo `out` at `RATE`.
    pub fn mix(&mut self, out: &mut [i16]) {
        // The paused buses' level steps once a buffer toward its target.
        let step = (out.len() / 2) as f32 / (PAUSE_FADE_SECONDS * RATE as f32);
        let menu = &mut self.menu;
        menu.level = if menu.mode != 0 {
            (menu.level - step).max(0.)
        } else {
            (menu.level + step).min(1.)
        };
        let menu = self.menu;
        let mut sum = std::mem::take(&mut self.sum);
        sum.clear();
        sum.resize(out.len(), 0.);
        let mut send = std::mem::take(&mut self.send);
        send.clear();
        send.resize(out.len() / 2, 0.);
        let gains = &self.gains;
        if let Some(stream) = self.stream.as_mut() {
            let rendered = &mut self.rendered;
            rendered.clear();
            rendered.resize(out.len(), 0.);
            stream(rendered);
            for (s, r) in sum.iter_mut().zip(rendered.iter()) {
                *s += r * 32767. * gains.effects;
            }
        }
        self.voices.retain_mut(|v| {
            if v.paused {
                return true;
            }
            // The music streams (FUN_140138e80's list at DAT_140713470) are
            // the music keys; bus 1 also holds many sound effects (5486
            // sounds in 298 `se` banks against one `bgm` bank, T823), which
            // take the BGM volume but not the menu's pause.
            let stream = gains.music_keys.contains(&v.key);
            let music = stream || v.clip.bus == MUSIC_BUS;
            let on_paused_bus = !music && PAUSED_BUSES.contains(&v.clip.bus);
            // A menu's pause: the buses stand still once faded out; mode 1
            // stops the music streams as well.
            if (on_paused_bus && menu.mode != 0 && menu.level <= 0.) || (stream && menu.mode == 1) {
                return true;
            }
            let bus = if v.muted {
                0.
            } else if music {
                gains.music
                    * if stream && menu.mode == 2 {
                        MENU_MUSIC_DUCK
                    } else {
                        1.
                    }
            } else if v.clip.bus == VOICE_BUS {
                gains.voices * menu.level
            } else if on_paused_bus {
                gains.effects * menu.level
            } else {
                gains.effects
            };
            let frames = v.clip.frames();
            for (n, pair) in sum.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let mut ended = None;
                if let Some((step, target, end)) = v.fade {
                    v.gain += step;
                    if (step >= 0. && v.gain >= target) || (step < 0. && v.gain <= target) {
                        v.gain = target;
                        v.fade = None;
                        ended = Some(end);
                    }
                }
                let mut index = v.position as usize;
                if let Some((start, end)) = v.clip.loop_frames {
                    let end = (end as usize).min(frames - 1);
                    if index > end && (start as usize) < end {
                        v.position -= (end + 1 - start as usize) as f64;
                        index = v.position as usize;
                    }
                }
                if index >= frames {
                    return false;
                }
                let t = (v.position - index as f64) as f32;
                let a = v.clip.frame(index);
                let b = if index + 1 < frames {
                    v.clip.frame(index + 1)
                } else {
                    a
                };
                let l = (a[0] + (b[0] - a[0]) * t) * v.gain * bus * v.pan[0];
                let r = (a[1] + (b[1] - a[1]) * t) * v.gain * bus * v.pan[1];
                pair[0] += l;
                pair[1] += r;
                if v.send {
                    send[n] += l + r;
                }
                v.position += v.step;
                match ended {
                    Some(FadeEnd::Stop) => return false,
                    Some(FadeEnd::Pause) => {
                        v.paused = true;
                        v.parked = true;
                        return true;
                    }
                    _ => {}
                }
            }
            true
        });
        if let Some(reverb) = self.reverb.as_mut().filter(|r| r.wet > 0.) {
            for (pair, &x) in sum.as_chunks_mut::<2>().0.iter_mut().zip(&send) {
                let y = reverb.process(x) * reverb.wet;
                pair[0] += y;
                pair[1] += y;
            }
        }
        self.send = send;
        let mut peak = 0u16;
        for (o, s) in out.iter_mut().zip(&sum) {
            *o = s.clamp(-32768., 32767.) as i16;
            peak = peak.max(o.unsigned_abs());
        }
        self.peak = self.peak.max(peak);
        self.sum = sum;
    }
}

/// The open device and its shared mixer. Dropping it stops playback.
pub struct Output {
    pub mixer: Arc<Mutex<Mixer>>,
    _device: device::Device,
}

impl Output {
    pub fn open() -> std::io::Result<Self> {
        let mixer = Arc::new(Mutex::new(Mixer::default()));
        let feed = mixer.clone();
        let device = device::Device::open(RATE, move |buffer| {
            if let Ok(mut m) = feed.lock() {
                m.mix(buffer);
            } else {
                buffer.fill(0);
            }
        })?;
        Ok(Self {
            mixer,
            _device: device,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looped(frames: usize) -> Clip {
        Clip {
            channels: 1,
            rate: RATE,
            samples: vec![1000i16; frames].into(),
            loop_frames: Some((0, frames as u32 - 1)),
            bus: 0,
        }
    }

    /// A field track paused under battle music and stopped by a room change
    /// does not come back over the new room's track; an element's loop ends
    /// while a one-shot under its key plays on.
    #[test]
    fn stopped_pauses_and_element_loops_end() {
        let mut m = Mixer::default();
        let mut out = vec![0i16; 2 * 480];
        m.play(looped(4800), 1, 1., 1.);
        m.fade(1, 0., 0.001, FadeEnd::Pause);
        m.mix(&mut out);
        assert!(m.paused(1));
        m.fade(1, 0., 1., FadeEnd::Stop);
        m.play(looped(4800), 1, 1., 1.);
        m.resume(1, 1., 0.001);
        m.mix(&mut out);
        assert_eq!(m.census().voices, 1);
        let one_shot = Clip {
            loop_frames: None,
            ..looped(48_000)
        };
        m.play(looped(4800), 7, 1., 1.);
        m.play(one_shot, 7, 1., 1.);
        assert_eq!(m.end_loops(7, 0.001), 1);
        m.mix(&mut out);
        let c = m.census();
        assert_eq!((c.voices, c.loops), (2, 1));
    }
}
