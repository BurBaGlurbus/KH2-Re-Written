//! `music_stream` (host API 1.19): an Ogg Vorbis file of a mod's played as
//! its music without being decoded whole first. The file's bytes stay
//! packed; each tick a quarter second ahead is decoded, brought to the
//! mixer's 48 kHz stereo and queued on the mod's stream, so a long track
//! costs its file's size and not its samples'.
//! [rewrite design: the original has no mods]

use std::collections::VecDeque;
use std::sync::Arc;

/// The mixer's rate.
const RATE: f64 = 48_000.;
/// How far ahead of the mixer the music is decoded, in frames.
pub const AHEAD: usize = 12_000;

/// The file's packets, one after another.
#[derive(Default)]
struct Reader {
    /// The next page's place, the packet being put together and the
    /// packets ready.
    at: usize,
    pending: Vec<u8>,
    packets: VecDeque<Vec<u8>>,
}

impl Reader {
    /// The next packet, None at the file's end (or at a page that cannot
    /// be read).
    fn packet(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        while self.packets.is_empty() {
            let p = data::ogg::page(bytes, self.at).ok()?;
            let mut pos = 0;
            for &l in p.laces {
                self.pending
                    .extend_from_slice(p.body.get(pos..pos + l as usize)?);
                pos += l as usize;
                if l < 255 {
                    self.packets.push_back(std::mem::take(&mut self.pending));
                }
            }
            self.at += p.length.max(1);
        }
        self.packets.pop_front()
    }
}

pub struct MusicStream {
    bytes: Arc<Vec<u8>>,
    ident: lewton::header::IdentHeader,
    setup: lewton::header::SetupHeader,
    window: lewton::audio::PreviousWindowRight,
    reader: Reader,
    /// Where the audio packets begin (a loop goes back there).
    audio_at: usize,
    looped: bool,
    ended: bool,
    /// Decoded frames not yet resampled, and how far into the first one
    /// the next output frame is.
    frames: VecDeque<[f32; 2]>,
    phase: f64,
    /// The level now, the level it moves to, the step a frame, and whether
    /// it ends when it gets to 0.
    gain: f32,
    to: f32,
    step: f32,
    ends_silent: bool,
}

impl MusicStream {
    /// Reads the file's headers. `fade` is in ticks.
    pub fn open(bytes: Arc<Vec<u8>>, gain: f32, fade: u16, looped: bool) -> Result<Self, String> {
        let bad = |e: &dyn std::fmt::Debug| format!("Vorbis: {e:?}");
        if bytes.get(..4) != Some(b"OggS") {
            return Err("not an Ogg Vorbis file".into());
        }
        let mut reader = Reader::default();
        let mut next = || reader.packet(&bytes).ok_or("Vorbis header packets missing");
        let identification = next()?;
        let _comment = next()?;
        let setup = next()?;
        let ident = lewton::header::read_header_ident(&identification).map_err(|e| bad(&e))?;
        let setup = lewton::header::read_header_setup(
            &setup,
            ident.audio_channels,
            (ident.blocksize_0, ident.blocksize_1),
        )
        .map_err(|e| bad(&e))?;
        if !(1..=2).contains(&ident.audio_channels) {
            return Err(format!(
                "{} channels (1 or 2 are played)",
                ident.audio_channels
            ));
        }
        if !(8000..=96_000).contains(&ident.audio_sample_rate) {
            return Err(format!(
                "{} Hz (8,000 to 96,000 are played)",
                ident.audio_sample_rate
            ));
        }
        // The headers end their pages: what follows is audio, read again
        // from here on a loop.
        let audio_at = reader.at;
        let mut s = MusicStream {
            bytes,
            ident,
            setup,
            window: lewton::audio::PreviousWindowRight::new(),
            reader: Reader {
                at: audio_at,
                ..Default::default()
            },
            audio_at,
            looped,
            ended: false,
            frames: VecDeque::new(),
            phase: 0.,
            gain: 0.,
            to: gain,
            step: 0.,
            ends_silent: false,
        };
        s.fade(gain, fade, false);
        Ok(s)
    }

    /// Moves the level to `gain` over `ticks`; `end` ends the music once
    /// it is silent.
    pub fn fade(&mut self, gain: f32, ticks: u16, end: bool) {
        self.to = gain;
        self.ends_silent = end;
        if ticks == 0 {
            self.gain = gain;
            self.step = 0.;
        } else {
            self.step = (gain - self.gain) / (f32::from(ticks) / 60. * RATE as f32);
        }
    }

    /// Nothing more comes: the file ended (and does not loop) or it was
    /// faded out to its end.
    pub fn over(&self) -> bool {
        (self.ended && self.frames.len() < 2) || (self.ends_silent && self.gain <= 0.)
    }

    /// Decodes one more packet into `frames`; false at the end.
    fn decode(&mut self) -> bool {
        let Some(packet) = self.reader.packet(&self.bytes) else {
            if !self.looped || self.audio_at >= self.bytes.len() {
                self.ended = true;
                return false;
            }
            self.reader = Reader {
                at: self.audio_at,
                ..Default::default()
            };
            self.window = lewton::audio::PreviousWindowRight::new();
            // (A file with no audio packet at all would loop for ever.)
            let Some(first) = self.reader.packet(&self.bytes) else {
                self.ended = true;
                return false;
            };
            return self.take(&first);
        };
        self.take(&packet)
    }

    fn take(&mut self, packet: &[u8]) -> bool {
        let pcm: Vec<Vec<f32>> = match lewton::audio::read_audio_packet_generic(
            &self.ident,
            &self.setup,
            packet,
            &mut self.window,
        ) {
            Ok(p) => p,
            Err(_) => {
                self.ended = true;
                return false;
            }
        };
        if let Some(left) = pcm.first() {
            let right = pcm.get(1).unwrap_or(left);
            self.frames
                .extend(left.iter().zip(right).map(|(l, r)| [*l, *r]));
        }
        true
    }

    /// Queues frames on `out` (interleaved stereo at 48 kHz) until it
    /// holds `AHEAD` of them or the music is over.
    pub fn fill(&mut self, out: &mut VecDeque<f32>) {
        let rate = f64::from(self.ident.audio_sample_rate) / RATE;
        while out.len() / 2 < AHEAD && !self.over() {
            // Two frames to go between.
            while self.frames.len() < 2 + self.phase as usize {
                if !self.decode() {
                    break;
                }
            }
            let whole = self.phase as usize;
            if self.frames.len() < whole + 2 {
                // The file's end: what is left is dropped (under a frame).
                self.frames.clear();
                break;
            }
            self.frames.drain(..whole);
            self.phase -= whole as f64;
            let (a, b) = (self.frames[0], self.frames[1]);
            let t = self.phase as f32;
            if self.step != 0. {
                self.gain += self.step;
                if (self.step > 0. && self.gain >= self.to)
                    || (self.step < 0. && self.gain <= self.to)
                {
                    self.gain = self.to;
                    self.step = 0.;
                }
            }
            for k in 0..2 {
                let v = (a[k] + (b[k] - a[k]) * t) * self.gain;
                out.push_back(if v.is_finite() { v.clamp(-1., 1.) } else { 0. });
            }
            self.phase += rate;
        }
    }
}
