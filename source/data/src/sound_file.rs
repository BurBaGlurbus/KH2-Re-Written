//! A mod's own sound files: 16-bit PCM `.wav` and Ogg Vorbis `.ogg`, as
//! interleaved i16 PCM (`scd::Pcm`, no loop). Mythril Studio's Cutscene
//! Maker imports them into a mod, and the game's event player plays a made
//! scene's with this same reader. [rewrite design: the original reads only
//! its own SCD banks]
use crate::scd::Pcm;
use std::io;

/// The longest sound read: half an hour at 48 kHz.
const MAX_FRAMES: usize = 48_000 * 60 * 30;

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_owned())
}

/// A sound file by its name's extension (`.wav` or `.ogg`, any case).
pub fn read(name: &str, bytes: &[u8]) -> io::Result<Pcm> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".wav") {
        wav(bytes)
    } else if lower.ends_with(".ogg") {
        ogg(bytes)
    } else {
        Err(invalid("only .wav and .ogg sounds are read"))
    }
}

/// A RIFF `.wav` of 16-bit PCM (format 1, or the extensible header 0xfffe
/// holding it).
pub fn wav(bytes: &[u8]) -> io::Result<Pcm> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(invalid("not a RIFF WAVE file"));
    }
    let mut at = 12;
    let (mut channels, mut rate, mut bits, mut format) = (0u16, 0u32, 0u16, 0u16);
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size =
            u32::from_le_bytes(bytes[at + 4..at + 8].try_into().expect("four bytes")) as usize;
        let body = &bytes[at + 8..(at + 8).saturating_add(size).min(bytes.len())];
        if id == b"fmt " && body.len() >= 16 {
            format = u16::from_le_bytes([body[0], body[1]]);
            channels = u16::from_le_bytes([body[2], body[3]]);
            rate = u32::from_le_bytes(body[4..8].try_into().expect("four bytes"));
            bits = u16::from_le_bytes([body[14], body[15]]);
        } else if id == b"data" {
            if !(format == 1 || format == 0xfffe) || bits != 16 || channels == 0 || rate == 0 {
                return Err(invalid("only 16-bit PCM .wav files are read"));
            }
            let samples: Vec<i16> = body
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b))
                .collect();
            if samples.len() / usize::from(channels) > MAX_FRAMES {
                return Err(invalid("the sound is longer than half an hour"));
            }
            return Ok(Pcm {
                channels,
                rate,
                samples,
                loop_start: 0,
                loop_end: 0,
            });
        }
        at += 8 + size + (size & 1);
    }
    Err(invalid("the .wav file has no sound data"))
}

/// An Ogg Vorbis file: its three header packets, then its audio packets,
/// decoded as the game decodes its banks' streams (`scd::decode_vorbis`).
pub fn ogg(bytes: &[u8]) -> io::Result<Pcm> {
    let bad = |e: &dyn std::fmt::Debug| invalid(&format!("Vorbis: {e:?}"));
    let mut packets = crate::ogg::Packets::new(bytes, 0);
    let mut next = || -> io::Result<Vec<u8>> {
        Ok(packets
            .next_packet()?
            .ok_or_else(|| invalid("the Vorbis headers are missing"))?
            .data)
    };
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
    let channels = usize::from(ident.audio_channels.max(1));
    let mut window = lewton::audio::PreviousWindowRight::new();
    let mut samples: Vec<i16> = Vec::new();
    let mut last_granule = 0i64;
    while let Some(p) = packets.next_packet()? {
        let pcm: Vec<Vec<f32>> =
            lewton::audio::read_audio_packet_generic(&ident, &setup, &p.data, &mut window)
                .map_err(|e| bad(&e))?;
        if let Some(first) = pcm.first() {
            for i in 0..first.len() {
                for c in &pcm {
                    samples.push((c[i] * 32767.).trunc().clamp(-32768., 32767.) as i16);
                }
            }
        }
        if p.granule >= 0 {
            last_granule = p.granule;
        }
        if samples.len() / channels > MAX_FRAMES {
            return Err(invalid("the sound is longer than half an hour"));
        }
    }
    // The last page's granule trims the final packet.
    if last_granule > 0 {
        samples.truncate(last_granule as usize * channels);
    }
    if samples.is_empty() {
        return Err(invalid("the .ogg file holds no sound"));
    }
    Ok(Pcm {
        channels: channels as u16,
        rate: ident.audio_sample_rate,
        samples,
        loop_start: 0,
        loop_end: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made 16-bit stereo `.wav` reads back its samples; other files are
    /// said to be what they are not.
    #[test]
    fn a_wav_file_is_read() {
        let samples: [i16; 4] = [1, -2, 300, -400];
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut f = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        f.extend(16u32.to_le_bytes());
        f.extend(1u16.to_le_bytes());
        f.extend(2u16.to_le_bytes());
        f.extend(22_050u32.to_le_bytes());
        f.extend((22_050u32 * 4).to_le_bytes());
        f.extend(4u16.to_le_bytes());
        f.extend(16u16.to_le_bytes());
        f.extend(b"data");
        f.extend((data.len() as u32).to_le_bytes());
        f.extend(&data);
        let pcm = read("Line.WAV", &f).unwrap();
        assert_eq!((pcm.channels, pcm.rate), (2, 22_050));
        assert_eq!(pcm.samples, samples);
        assert!(read("x.mp3", &f).is_err());
        assert!(ogg(&f).is_err());
    }
}
