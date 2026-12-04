//! `sound_load` (host API 1.3): a `.wav` or `.ogg` file a mod hands over,
//! decoded by the game into 16-bit PCM for `sound_create`'s clips. Ogg
//! Vorbis goes through the reader the game's own banks use (`data::ogg`
//! and lewton, as `data::scd::decode_vorbis`).
//! [rewrite design: the original has no mods]

/// The longest sound decoded: ten minutes at 48 kHz.
pub const MAX_FRAMES: usize = 48_000 * 60 * 10;

/// Decoded PCM: 1 or 2 channels interleaved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub channels: u16,
    pub rate: u32,
    pub samples: Vec<i16>,
}

/// The file by its first bytes: RIFF/WAVE or Ogg Vorbis.
pub fn decode(bytes: &[u8]) -> Result<Decoded, String> {
    let d = match bytes.get(..4) {
        Some(b"RIFF") => wav(bytes)?,
        Some(b"OggS") => ogg(bytes)?,
        _ => return Err("not a .wav (RIFF) or .ogg (Ogg Vorbis) file".into()),
    };
    if !(1..=2).contains(&d.channels) {
        return Err(format!("{} channels (1 or 2 are played)", d.channels));
    }
    if !(8000..=96_000).contains(&d.rate) {
        return Err(format!("{} Hz (8,000 to 96,000 are played)", d.rate));
    }
    if d.samples.is_empty() {
        return Err("no samples".into());
    }
    Ok(d)
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// A RIFF WAVE of integer PCM (8, 16, 24 or 32 bits) or 32-bit float, as
/// format 1 / 3 or the extensible header (0xfffe) holding either.
fn wav(b: &[u8]) -> Result<Decoded, String> {
    if b.get(8..12) != Some(b"WAVE") {
        return Err("a RIFF file that is not WAVE".into());
    }
    let mut at = 12;
    let mut format = None;
    while at + 8 <= b.len() {
        let id = &b[at..at + 4];
        let size = u32_at(b, at + 4).unwrap_or(0) as usize;
        let body = at + 8;
        let end = body.saturating_add(size).min(b.len());
        match id {
            b"fmt " => {
                let tag = u16_at(b, body).ok_or("short fmt chunk")?;
                let channels = u16_at(b, body + 2).ok_or("short fmt chunk")?;
                let rate = u32_at(b, body + 4).ok_or("short fmt chunk")?;
                let bits = u16_at(b, body + 14).ok_or("short fmt chunk")?;
                // The extensible header's sub-format GUID starts with the tag.
                let tag = if tag == 0xfffe {
                    u16_at(b, body + 24).ok_or("short extensible fmt chunk")?
                } else {
                    tag
                };
                format = Some((tag, channels, rate, bits));
            }
            b"data" => {
                let (tag, channels, rate, bits) = format.ok_or("data before fmt")?;
                let data = &b[body..end];
                let samples = wav_samples(tag, bits, data)?;
                let frames = samples.len() / channels.max(1) as usize;
                if frames > MAX_FRAMES {
                    return Err("longer than ten minutes".into());
                }
                return Ok(Decoded {
                    channels,
                    rate,
                    samples,
                });
            }
            _ => {}
        }
        // Chunks are padded to an even size.
        at = body.saturating_add(size + (size & 1));
    }
    Err("no data chunk".into())
}

fn wav_samples(tag: u16, bits: u16, data: &[u8]) -> Result<Vec<i16>, String> {
    let to16 = |v: f32| (v * 32767.).round().clamp(-32768., 32767.) as i16;
    Ok(match (tag, bits) {
        (1, 8) => data.iter().map(|&s| ((s as i16) - 128) << 8).collect(),
        (1, 16) => data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|s| i16::from_le_bytes(*s))
            .collect(),
        (1, 24) => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|s| i16::from_le_bytes([s[1], s[2]]))
            .collect(),
        (1, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|s| (i32::from_le_bytes(*s) >> 16) as i16)
            .collect(),
        (3, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|s| to16(f32::from_le_bytes(*s)))
            .collect(),
        _ => return Err(format!("WAVE format {tag} with {bits} bits is not read")),
    })
}

/// An Ogg Vorbis file: its three header packets, then the audio packets
/// to the last page's granule.
fn ogg(b: &[u8]) -> Result<Decoded, String> {
    let bad = |e: &dyn std::fmt::Debug| format!("Vorbis: {e:?}");
    let mut packets = data::ogg::Packets::new(b, 0);
    let mut next = || -> Result<data::ogg::Packet, String> {
        packets
            .next_packet()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Vorbis header packets missing".to_owned())
    };
    let identification = next()?.data;
    let _comment = next()?;
    let setup = next()?.data;
    let ident = lewton::header::read_header_ident(&identification).map_err(|e| bad(&e))?;
    let setup = lewton::header::read_header_setup(
        &setup,
        ident.audio_channels,
        (ident.blocksize_0, ident.blocksize_1),
    )
    .map_err(|e| bad(&e))?;
    let channels = ident.audio_channels as usize;
    if !(1..=2).contains(&channels) {
        return Err(format!("{channels} channels (1 or 2 are played)"));
    }
    let mut window = lewton::audio::PreviousWindowRight::new();
    let mut samples: Vec<i16> = Vec::new();
    let mut last_granule = -1i64;
    while let Ok(p) = next() {
        let pcm: Vec<Vec<f32>> =
            lewton::audio::read_audio_packet_generic(&ident, &setup, &p.data, &mut window)
                .map_err(|e| bad(&e))?;
        if let Some(first) = pcm.first() {
            for i in 0..first.len() {
                for c in &pcm {
                    samples.push((c[i] * 32767.).round().clamp(-32768., 32767.) as i16);
                }
            }
        }
        if p.granule >= 0 {
            last_granule = p.granule;
        }
        if samples.len() / channels > MAX_FRAMES {
            return Err("longer than ten minutes".into());
        }
    }
    // The last page's granule trims the final packet.
    if last_granule >= 0 {
        samples.truncate(last_granule as usize * channels);
    }
    Ok(Decoded {
        channels: channels as u16,
        rate: ident.audio_sample_rate,
        samples,
    })
}
