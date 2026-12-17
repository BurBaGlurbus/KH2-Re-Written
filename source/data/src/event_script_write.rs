//! Writing event (cutscene) scripts: the records `event_script::read`
//! decodes, made into bytes again, for Mythril Studio's Cutscene Maker,
//! which opens a game's event, edits it and writes it back.
//! [rewrite design: the original only reads them]
//!
//! A script is a run of `[u16 size][u16 opcode][payload]` records ended by
//! a zero size; every installed record starts 4-aligned (the camera keys of
//! 0x13 rely on it), so a written record is padded with zeros to a length
//! of four.
//!
//! The reader skips some words (a pad after a frame, the first word of a
//! voice entry) and does not read every record to its end, so a record
//! made from its `Command` alone can differ from the original in those
//! bytes. [`split`] keeps every original record whole, [`encode_over`]
//! writes an edited command over its original so the bytes the reader
//! skipped are kept, and a record left alone is written as it was read:
//! an unedited script is written back byte for byte.
use crate::event_script::{CameraData, CameraKey, Command, Load, SplinePoint};
use std::io;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// A script's records, each whole (its size and opcode words with it),
/// and the bytes from the zero size that ends it to the end of the entry.
pub fn split(bytes: &[u8]) -> io::Result<(Vec<Vec<u8>>, Vec<u8>)> {
    let mut at = 0;
    let mut records = Vec::new();
    while at + 2 <= bytes.len() {
        let size = u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
        if size == 0 {
            return Ok((records, bytes[at..].to_vec()));
        }
        let record = bytes
            .get(at..at + size)
            .filter(|_| size >= 4)
            .ok_or_else(|| invalid("event record exceeds script"))?;
        records.push(record.to_vec());
        at += size;
    }
    Err(invalid("event script has no terminator"))
}

/// The command of one whole record (as [`split`] gives it).
pub fn decode(record: &[u8]) -> io::Result<Command> {
    if record.len() < 4 {
        return Err(invalid("event record shorter than its header"));
    }
    let opcode = u16::from_le_bytes([record[2], record[3]]);
    crate::event_script::command(opcode, &record[4..])
}

/// The script made of `records` (whole records), ended by `tail` (the
/// bytes [`split`] gave; empty: a zero size word and a zero opcode).
pub fn write(records: &[Vec<u8>], tail: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = records.iter().flatten().copied().collect();
    if tail.len() >= 2 && tail[..2] == [0, 0] {
        out.extend_from_slice(tail);
    } else {
        out.extend_from_slice(&[0; 4]);
    }
    out
}

/// The bytes of one record being made, and which of them a field of the
/// command wrote (the rest are pads and words the reader skips).
#[derive(Default)]
struct Out {
    bytes: Vec<u8>,
    known: Vec<bool>,
}

impl Out {
    fn put(&mut self, b: &[u8], known: bool) {
        self.bytes.extend_from_slice(b);
        self.known.extend(std::iter::repeat_n(known, b.len()));
    }
    fn i16(&mut self, v: i16) {
        self.put(&v.to_le_bytes(), true);
    }
    fn u16(&mut self, v: u16) {
        self.put(&v.to_le_bytes(), true);
    }
    fn u8(&mut self, v: u8) {
        self.put(&[v], true);
    }
    fn u32(&mut self, v: u32) {
        self.put(&v.to_le_bytes(), true);
    }
    fn i32(&mut self, v: i32) {
        self.put(&v.to_le_bytes(), true);
    }
    fn f32(&mut self, v: f32) {
        self.put(&v.to_bits().to_le_bytes(), true);
    }
    fn vec3(&mut self, v: [f32; 3]) {
        v.iter().for_each(|&x| self.f32(x));
    }
    fn flag(&mut self, v: bool) {
        self.i16(i16::from(v));
    }
    /// `n` bytes the reader skips.
    fn skip(&mut self, n: usize) {
        self.put(&vec![0; n], false);
    }
    /// Zeros to the next multiple of `n` bytes from `base` (the record's
    /// start, where `bytes` holds the payload only).
    fn align(&mut self, n: usize, base: usize) {
        let len = base + self.bytes.len();
        self.skip(len.next_multiple_of(n) - len);
    }
    fn cstr(&mut self, s: &str) -> io::Result<()> {
        let bytes = text(s)?;
        self.put(&bytes, true);
        self.put(&[0], true);
        Ok(())
    }
}

/// A script string as the reader made it (one character a byte).
fn text(s: &str) -> io::Result<Vec<u8>> {
    s.chars()
        .map(|c| {
            u8::try_from(u32::from(c))
                .ok()
                .filter(|&b| b != 0)
                .ok_or_else(|| {
                    invalid(format!("{s:?}: an event string holds one byte a character"))
                })
        })
        .collect()
}

fn key(o: &mut Out, k: &CameraKey) -> io::Result<()> {
    if !(-0x1000_0000..0x1000_0000).contains(&k.time) {
        return Err(invalid("camera key time out of range"));
    }
    o.u32((u32::from(k.interpolation & 7) << 29) | (k.time as u32 & 0x1fff_ffff));
    o.f32(k.value);
    o.f32(k.tangent_in);
    o.f32(k.tangent_out);
    Ok(())
}

fn count(n: usize) -> io::Result<i16> {
    i16::try_from(n).map_err(|_| invalid("too many entries for one event record"))
}

fn camera(o: &mut Out, camera: &CameraData) -> io::Result<()> {
    o.i16(camera.id);
    let mut index = 0;
    for channel in &camera.channels {
        o.i16(count(index)?);
        o.i16(count(channel.len())?);
        index += channel.len();
    }
    // The keys start 4-aligned in the record (header included).
    o.align(4, 4);
    for channel in &camera.channels {
        for k in channel {
            key(o, k)?;
        }
    }
    Ok(())
}

fn load(item: &Load) -> io::Result<Vec<u8>> {
    let mut o = Out::default();
    let opcode = match item {
        Load::Actor {
            object,
            actor,
            name,
        } => {
            o.u16(*object);
            o.i16(*actor);
            o.cstr(name)?;
            0x38
        }
        Load::Motion {
            object,
            actor,
            delete,
            name,
        } => {
            o.u16(*object);
            o.i16(*actor);
            o.i16(*delete);
            o.cstr(name)?;
            0x25
        }
        Load::Audio(name) => {
            o.cstr(name)?;
            0x26
        }
        Load::Effect { id, name } => {
            o.i16(*id);
            o.cstr(name)?;
            0x39
        }
        Load::Layout(name) => {
            o.cstr(name)?;
            0x3e
        }
        Load::Other { opcode, payload } => {
            o.put(payload, true);
            *opcode
        }
    };
    o.align(4, 4);
    let len = u16::try_from(o.bytes.len() + 4).map_err(|_| invalid("event load too long"))?;
    let mut out = Vec::with_capacity(len as usize);
    out.extend_from_slice(&opcode.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&o.bytes);
    Ok(out)
}

fn spline_point(o: &mut Out, p: &SplinePoint) {
    o.vec3(p.position);
    o.vec3(p.handle_a);
    o.vec3(p.handle_b);
    o.f32(p.distance);
}

/// The opcode of a command and its payload.
fn payload(command: &Command) -> io::Result<(u16, Out)> {
    let mut o = Out::default();
    let opcode = match command {
        Command::Project {
            memory,
            version,
            camera_type,
            name,
        } => {
            o.u32(*memory);
            o.u8(*version);
            o.u8(*camera_type);
            o.cstr(name)?;
            0x00
        }
        Command::Actor {
            object,
            actor,
            name,
        } => {
            o.u16(*object);
            o.i16(*actor);
            o.cstr(name)?;
            0x01
        }
        Command::ActorPosition {
            sub,
            field_02,
            position,
            rotation,
            scale,
            actor,
            frame,
        } => {
            o.i16(*sub);
            o.i16(*field_02);
            o.vec3(*position);
            o.vec3(*rotation);
            o.f32(*scale);
            o.i16(*actor);
            o.i16(*frame);
            0x02
        }
        Command::Map { world, place } => {
            o.i16(*place);
            o.cstr(world)?;
            0x03
        }
        Command::Camera {
            camera,
            start,
            end,
            field_06,
        } => {
            [*camera, *start, *end, *field_06]
                .iter()
                .for_each(|&v| o.i16(v));
            0x06
        }
        Command::EndFrame { frame, field_02 } => {
            o.i16(*frame);
            o.i16(*field_02);
            0x08
        }
        Command::Effect {
            start,
            loop_frame,
            effect,
            pax,
            pax_entry,
            end_type,
            fade,
        } => {
            [
                *start,
                *loop_frame,
                *effect,
                *pax,
                *pax_entry,
                *end_type,
                *fade,
            ]
            .iter()
            .for_each(|&v| o.i16(v));
            0x09
        }
        Command::AttachEffect {
            start,
            end,
            attach,
            actor,
            bone,
            pax_entry,
            kind,
        } => {
            [*start, *end, *attach, *actor, *bone, *pax_entry, *kind]
                .iter()
                .for_each(|&v| o.i16(v));
            0x0a
        }
        Command::Part {
            start,
            end,
            actor,
            parts,
        } => {
            o.i16(*start);
            o.i16(*end);
            o.i16(*actor);
            parts.iter().for_each(|&p| o.i16(p));
            0x0d
        }
        Command::Setup => 0x0f,
        Command::BgGroup { frame, group, show } => {
            o.i16(*frame);
            o.u8(*group);
            o.u8(u8::from(*show));
            0x16
        }
        Command::Start { fade_in, field_02 } => {
            o.i16(*fade_in);
            o.i16(*field_02);
            0x10
        }
        Command::Fade {
            frame,
            duration,
            kind,
        } => {
            [*frame, *duration, *kind].iter().for_each(|&v| o.i16(v));
            0x12
        }
        Command::CameraData(data) => {
            camera(&mut o, data)?;
            0x13
        }
        Command::Subtitle {
            frame,
            slot,
            message,
            hide,
        } => {
            o.i16(*frame);
            o.i16(*slot);
            o.u16(*message);
            o.i16(*hide);
            0x15
        }
        Command::Blur {
            frame,
            switch,
            alpha,
            rotation,
            x,
            y,
            rotation_frames,
            field_0e,
        } => {
            o.i16(*frame);
            o.u8(*switch);
            o.u8(*alpha);
            o.f32(*rotation);
            [*x, *y, *rotation_frames, *field_0e]
                .iter()
                .for_each(|&v| o.i16(v));
            0x17
        }
        Command::TextureAnimation {
            frame,
            actor,
            number,
            flag,
            field_07,
        } => {
            o.i16(*frame);
            o.i16(*actor);
            o.i16(*number);
            o.u8(*flag);
            o.u8(*field_07);
            0x19
        }
        Command::ActorLeave { frame, actor } => {
            o.i16(*frame);
            o.i16(*actor);
            0x1a
        }
        Command::WideMask { frame, flag } => {
            o.i16(*frame);
            o.i16(*flag);
            0x22
        }
        Command::Voices(voices) => {
            o.u16(u16::try_from(voices.len()).map_err(|_| invalid("too many voices"))?);
            o.skip(2);
            for voice in voices {
                let name = text(&voice.name)?;
                // Each entry is 0x20 bytes: a skipped word, the frame, a
                // skipped byte and the name with its terminator.
                if name.len() > 0x20 - 8 {
                    return Err(invalid(format!("voice name {:?} is too long", voice.name)));
                }
                o.skip(4);
                o.i16(voice.frame);
                o.skip(1);
                o.put(&name, true);
                o.put(&[0], true);
                o.skip(0x20 - 8 - name.len());
            }
            0x23
        }
        Command::Loads {
            start,
            end,
            field_06,
            loads,
        } => {
            o.i16(count(loads.len())?);
            o.i16(*start);
            o.i16(*end);
            o.i16(*field_06);
            for item in loads {
                o.put(&load(item)?, true);
            }
            0x24
        }
        Command::SoundData { put, bank, wave } => {
            [*put, *bank, *wave].iter().for_each(|&v| o.i16(v));
            0x2a
        }
        Command::PlaySound {
            put,
            kind,
            number,
            frame,
            field_0a,
        } => {
            o.i16(*put);
            o.i16(*kind);
            o.i32(*number);
            o.i16(*frame);
            o.i16(*field_0a);
            0x2b
        }
        Command::Animation {
            start,
            end,
            motion_start,
            loop_start,
            loop_end,
            actor,
            blend,
            name,
        } => {
            [
                *start,
                *end,
                *motion_start,
                *loop_start,
                *loop_end,
                *actor,
                *blend,
            ]
            .iter()
            .for_each(|&v| o.i16(v));
            o.cstr(name)?;
            0x2c
        }
        Command::PlayBgm {
            frame,
            volume_continue,
            volume_start,
            volume_end,
            fade,
            bank,
        } => {
            o.i16(*frame);
            o.i16(*volume_continue);
            [*volume_start, *volume_end, *fade, *bank]
                .iter()
                .for_each(|&v| o.u8(v));
            0x2e
        }
        Command::ReadBgm { put, bgm } => {
            o.i16(*put);
            o.i16(*bgm);
            0x2f
        }
        Command::SetBgm { frame, bank, bgm } => {
            [*frame, *bank, *bgm].iter().for_each(|&v| o.i16(v));
            0x30
        }
        Command::StopEffect { frame, put } => {
            o.i16(*frame);
            o.i16(*put);
            0x3f
        }
        Command::Shadow { frame, actor, on } => {
            o.i16(*frame);
            o.skip(2);
            o.i16(*actor);
            o.flag(*on);
            0x0b
        }
        Command::MapCollision { frame, actor, on } => {
            o.i16(*frame);
            o.skip(2);
            o.i16(*actor);
            o.flag(*on);
            0x0c
        }
        Command::Alpha {
            frame,
            from,
            to,
            frames,
            actor,
        } => {
            o.i16(*frame);
            o.skip(2);
            o.u8(*from);
            o.u8(*to);
            o.i16(*frames);
            o.i16(*actor);
            0x0e
        }
        Command::Separator(v) => {
            o.i16(*v);
            0x14
        }
        Command::Focus {
            frame,
            off,
            flag,
            distance,
        } => {
            o.i16(*frame);
            o.u8(u8::from(*off));
            o.u8(*flag);
            o.i32(*distance);
            0x18
        }
        Command::CrossFade {
            frame,
            frames,
            mode,
        } => {
            o.i16(*frame);
            o.u16((frames & 0x7fff) | if *mode { 0x8000 } else { 0 });
            0x1b
        }
        Command::Ik { frame, actor, on } => {
            o.i16(*frame);
            o.skip(2);
            o.i16(*actor);
            o.flag(*on);
            0x1c
        }
        Command::SplineKeys { id, keys } => {
            o.i16(*id);
            o.skip(2);
            o.i16(count(keys.len())?);
            o.skip(2);
            for k in keys {
                key(&mut o, k)?;
            }
            0x1d
        }
        Command::SplinePoints {
            id,
            curve,
            length,
            points,
        } => {
            o.i16(*id);
            o.i16(count(points.len())?);
            o.i16(*curve);
            o.skip(2);
            o.f32(*length);
            points.iter().for_each(|p| spline_point(&mut o, p));
            0x1e
        }
        Command::Spline {
            actor,
            start,
            end,
            spline,
        } => {
            o.i16(*actor);
            o.u16(*start);
            o.u16(*end);
            o.u16(*spline);
            0x1f
        }
        Command::GameSpeed {
            frame,
            ticks,
            speed,
        } => {
            o.u16(*frame);
            o.u16(*ticks);
            o.f32(*speed);
            0x20
        }
        Command::TextureFade {
            frame,
            actor,
            from,
            to,
            duration,
        } => {
            o.i16(*frame);
            o.i16(*actor);
            o.f32(*from);
            o.f32(*to);
            o.f32(*duration);
            0x21
        }
        Command::Shake {
            frame,
            amplitude,
            frames,
            envelope,
        } => {
            o.i16(*frame);
            amplitude.iter().for_each(|&v| o.i16(v));
            o.i16(*frames);
            o.i16(*envelope);
            0x27
        }
        Command::Scale {
            frame,
            actor,
            from,
            to,
            frames,
            axis,
        } => {
            o.i16(*frame);
            o.i16(*actor);
            o.f32(*from);
            o.f32(*to);
            o.i16(*frames);
            o.i16(*axis);
            0x28
        }
        Command::Turn {
            frame,
            actor,
            direction,
            frames,
            angle,
        } => {
            o.i16(*frame);
            o.i16(*actor);
            o.u16(*direction);
            o.i16(*frames);
            o.f32(*angle);
            0x29
        }
        Command::Dialog {
            frame,
            put,
            message,
            mode,
            kind,
        } => {
            [*frame, *put, *message, *mode, *kind]
                .iter()
                .for_each(|&v| o.i16(v));
            0x2d
        }
        Command::ObjectCamera { frame, mode } => {
            o.i16(*frame);
            o.i16(*mode);
            0x31
        }
        Command::MusicalHeader { beat, field_02 } => {
            o.i16(*beat);
            o.i16(*field_02);
            0x32
        }
        Command::MusicalInput {
            frame,
            kind,
            beats,
            offset,
            window,
            value,
            jump,
            actor,
            bone,
        } => {
            [
                *frame, *kind, *beats, *offset, *window, *value, *jump, *actor, *bone,
            ]
            .iter()
            .for_each(|&v| o.i16(v));
            0x33
        }
        Command::Seek { frame, target } => {
            o.i16(*frame);
            o.i16(*target);
            0x34
        }
        Command::Vibration { frame, motors } => {
            o.i16(*frame);
            o.skip(2);
            // The VIBD block: its tag, a word the reader skips, each motor's
            // key count and offset (from the block's start), then the keys.
            let header = 0x18;
            o.put(b"VIBD", true);
            o.skip(4);
            let mut offset = header;
            for motor in motors {
                o.u32(u32::try_from(motor.len()).map_err(|_| invalid("too many vibration keys"))?);
                o.u32(offset as u32);
                offset += 8 * motor.len();
            }
            for (time, strength) in motors.iter().flatten() {
                o.u32(*time);
                o.u32(*strength);
            }
            0x35
        }
        Command::LookAt {
            frame,
            actor,
            yaw,
            pitch,
            frames,
            release,
        } => {
            o.i16(*frame);
            o.i16(*actor);
            o.f32(*yaw);
            o.f32(*pitch);
            o.i16(*frames);
            o.flag(*release);
            0x36
        }
        Command::ShadowAlpha {
            frame,
            actor,
            from,
            to,
            frames,
        } => {
            o.i16(*frame);
            o.i16(*actor);
            o.u8(*from);
            o.u8(*to);
            o.i16(*frames);
            0x37
        }
        Command::Mirror { frame, actor, axes } => {
            o.i16(*frame);
            o.i16(*actor);
            axes.iter().for_each(|&a| o.flag(a));
            0x3a
        }
        Command::SystemScreen { frame, value } => {
            o.i16(*frame);
            o.i16(*value);
            0x3b
        }
        Command::SequenceEffect { frame, entry, mode } => {
            [*frame, *entry, *mode].iter().for_each(|&v| o.i16(v));
            0x3c
        }
        Command::Layout {
            frame,
            sequence,
            name,
        } => {
            o.i16(*frame);
            o.i16(*sequence);
            if let Some(name) = name {
                o.cstr(name)?;
            }
            0x3d
        }
        Command::CacheClear { frame, keep } => {
            o.i16(*frame);
            let mut flags = [0u8; 96];
            for (f, &k) in flags.iter_mut().zip(keep) {
                *f = u8::from(k);
            }
            o.put(&flags, true);
            0x40
        }
        Command::ObjectPause { frame, value } => {
            o.i16(*frame);
            o.u8(*value);
            0x41
        }
        Command::MapSound { frame, resume } => {
            o.i16(*frame);
            o.u8(u8::from(*resume));
            0x42
        }
        Command::Glow { frame, off } => {
            o.i16(*frame);
            o.u8(u8::from(*off));
            0x43
        }
        Command::Movie { frame, name } => {
            o.i16(*frame);
            o.cstr(name)?;
            0x44
        }
        Command::Spawn { frame, actor } => {
            o.i16(*frame);
            o.i16(*actor);
            0x45
        }
        Command::CameraCollision { frame, mode } => {
            o.i16(*frame);
            o.i16(*mode);
            0x46
        }
        Command::Move {
            actor,
            frame,
            from,
            to,
            rotation,
            frames,
            field_2e,
        } => {
            o.i16(*actor);
            o.i16(*frame);
            o.vec3(*from);
            o.vec3(*to);
            o.vec3(*rotation);
            o.u16(*frames);
            o.i16(*field_2e);
            0x47
        }
        Command::BlackFog {
            frame,
            frames,
            from,
            to,
        } => {
            o.i16(*frame);
            o.i16(*frames);
            o.f32(*from);
            o.f32(*to);
            0x48
        }
        Command::Fog {
            frame,
            min,
            max,
            near,
            colour,
        } => {
            o.i16(*frame);
            o.u8(*min);
            o.u8(*max);
            o.i32(*near);
            colour.iter().for_each(|&c| o.u8(c));
            0x49
        }
        Command::FollowPlayer { frame, stop } => {
            o.i16(*frame);
            o.flag(*stop);
            0x4a
        }
        Command::Sky { frame, on } => {
            o.i16(*frame);
            o.flag(*on);
            0x4b
        }
        Command::CameraDamping => 0x4c,
        Command::MapObjects { frame, show } => {
            o.i16(*frame);
            o.flag(*show);
            0x4d
        }
        Command::Lights(rigs) => {
            o.i16(count(rigs.len())?);
            o.skip(2);
            for rig in rigs {
                o.i16(rig.actor);
                o.i16(rig.start);
                o.i16(rig.end);
                o.u8(rig.flags[0]);
                o.u8(rig.flags[1]);
                rig.data.iter().for_each(|&d| o.f32(d));
            }
            0x4e
        }
        Command::Mob {
            frame,
            actor,
            position,
            param,
            area,
            yaw,
        } => {
            o.i16(*frame);
            o.i16(*actor);
            o.vec3(*position);
            o.i32(*param);
            o.vec3(*area);
            o.f32(*yaw);
            0x4f
        }
        Command::Countdown { frame } => {
            o.i16(*frame);
            0x50
        }
        Command::Tag {
            frame,
            field_06,
            tag,
        } => {
            o.i16(*frame);
            o.i16(*field_06);
            o.i32(*tag);
            0x51
        }
        Command::WallClip { frame, value } => {
            o.i16(*frame);
            o.i16(*value);
            0x52
        }
        Command::VoiceFade { frame, time } => {
            o.i16(*frame);
            o.i16(*time);
            0x53
        }
        Command::Other { opcode, payload } => {
            o.put(payload, true);
            *opcode
        }
    };
    Ok((opcode, o))
}

fn finish(opcode: u16, mut o: Out) -> io::Result<(Vec<u8>, Vec<bool>)> {
    o.align(4, 4);
    let size = u16::try_from(o.bytes.len() + 4).map_err(|_| invalid("event record too long"))?;
    let mut bytes = Vec::with_capacity(size as usize);
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(&opcode.to_le_bytes());
    bytes.extend_from_slice(&o.bytes);
    let mut known = vec![true; 4];
    known.extend_from_slice(&o.known);
    Ok((bytes, known))
}

/// The whole record of `command`, padded with zeros to a multiple of four.
pub fn encode(command: &Command) -> io::Result<Vec<u8>> {
    let (opcode, o) = payload(command)?;
    Ok(finish(opcode, o)?.0)
}

/// The whole record of `command` written over `original` (its record as
/// read): when they are the same record kind and length, the bytes no
/// field of the command holds (pads, skipped words, what the reader does
/// not read) are the original's; otherwise as [`encode`]. A command equal
/// to the original's gives the original back.
pub fn encode_over(command: &Command, original: &[u8]) -> io::Result<Vec<u8>> {
    if decode(original).ok().as_ref() == Some(command) {
        return Ok(original.to_vec());
    }
    let (opcode, o) = payload(command)?;
    let (bytes, known) = finish(opcode, o)?;
    if original.len() < bytes.len() || original.get(2..4) != Some(&opcode.to_le_bytes()[..]) {
        return Ok(bytes);
    }
    // Same kind: keep the original's tail past what the reader reads when
    // the lengths differ only by it (a fixed layout), else write anew.
    let fixed = !matches!(
        command,
        Command::Project { .. }
            | Command::Actor { .. }
            | Command::Map { .. }
            | Command::Part { .. }
            | Command::CameraData(_)
            | Command::Voices(_)
            | Command::Loads { .. }
            | Command::Animation { .. }
            | Command::SplineKeys { .. }
            | Command::SplinePoints { .. }
            | Command::Vibration { .. }
            | Command::Layout { .. }
            | Command::Movie { .. }
            | Command::Lights(_)
            | Command::Other { .. }
    );
    if !fixed && original.len() != bytes.len() {
        return Ok(bytes);
    }
    let mut out = original.to_vec();
    for (i, (&b, &k)) in bytes.iter().zip(&known).enumerate() {
        if k {
            out[i] = b;
        }
    }
    if !fixed {
        // A variable layout of the same length: only the fields are sure.
        return Ok(out);
    }
    out[..2].copy_from_slice(&(original.len() as u16).to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_script::{LightRig, Voice};

    fn samples() -> Vec<Command> {
        let k = |t, v| CameraKey {
            interpolation: 2,
            time: t,
            value: v,
            tangent_in: 0.5,
            tangent_out: -0.25,
        };
        vec![
            Command::Project {
                memory: 0x12345,
                version: 3,
                camera_type: 1,
                name: "tt_event_613".into(),
            },
            Command::Actor {
                object: 0x236,
                actor: 1,
                name: "p_ex100".into(),
            },
            Command::ActorPosition {
                sub: 0,
                field_02: -1,
                position: [1., -2., 3.5],
                rotation: [0., 90., 0.],
                scale: 1.,
                actor: 1,
                frame: 12,
            },
            Command::Map {
                world: "tt".into(),
                place: 19,
            },
            Command::Camera {
                camera: 0,
                start: 0,
                end: 120,
                field_06: 0,
            },
            Command::EndFrame {
                frame: 300,
                field_02: 0,
            },
            Command::Part {
                start: 0,
                end: 10,
                actor: 1,
                parts: vec![1, 2, 3],
            },
            Command::Setup,
            Command::Start {
                fade_in: 30,
                field_02: 0,
            },
            Command::CameraData(CameraData {
                id: 0,
                channels: [
                    vec![k(0, 1.), k(512, 2.)],
                    vec![k(-5, 3.)],
                    vec![],
                    vec![k(0, 4.)],
                    vec![k(0, 5.)],
                    vec![k(0, 6.)],
                    vec![k(0, 0.)],
                    vec![k(0, 50.), k(1024, 40.)],
                ],
            }),
            Command::Subtitle {
                frame: 40,
                slot: 0,
                message: 0x4e21,
                hide: 0,
            },
            Command::Voices(vec![
                Voice {
                    frame: 30,
                    name: "tt0101".into(),
                },
                Voice {
                    frame: 90,
                    name: "tt0102_long_name_here_xx".into(),
                },
            ]),
            Command::Loads {
                start: 0,
                end: 0,
                field_06: 0,
                loads: vec![
                    Load::Actor {
                        object: 1,
                        actor: 2,
                        name: "abc".into(),
                    },
                    Load::Motion {
                        object: 1,
                        actor: 2,
                        delete: 0,
                        name: "anm_tt/p_ex100/tt613_a".into(),
                    },
                    Load::Audio("voice".into()),
                    Load::Effect {
                        id: 3,
                        name: "fx".into(),
                    },
                    Load::Layout("lay".into()),
                ],
            },
            Command::Animation {
                start: 0,
                end: 100,
                motion_start: 0,
                loop_start: 0,
                loop_end: -1,
                actor: 1,
                blend: 4,
                name: "anm_tt/p_ex100/tt613_a".into(),
            },
            Command::Shadow {
                frame: 1,
                actor: 1,
                on: true,
            },
            Command::Alpha {
                frame: 2,
                from: 0,
                to: 0x80,
                frames: 30,
                actor: 1,
            },
            Command::CrossFade {
                frame: 5,
                frames: 20,
                mode: true,
            },
            Command::SplineKeys {
                id: 1,
                keys: vec![k(0, 0.), k(100, 100.)],
            },
            Command::SplinePoints {
                id: 1,
                curve: 3,
                length: 10.,
                points: vec![SplinePoint {
                    position: [1., 2., 3.],
                    handle_a: [0.; 3],
                    handle_b: [0.; 3],
                    distance: 0.,
                }],
            },
            Command::Vibration {
                frame: 3,
                motors: [vec![(0, 255), (10, 0)], vec![(5, 100)]],
            },
            Command::LookAt {
                frame: 9,
                actor: 1,
                yaw: 30.,
                pitch: -10.,
                frames: 12,
                release: false,
            },
            Command::Layout {
                frame: 1,
                sequence: 2,
                name: Some("lay".into()),
            },
            Command::Layout {
                frame: 1,
                sequence: 2,
                name: None,
            },
            Command::CacheClear {
                frame: 7,
                keep: (0..96).map(|i| i % 3 == 0).collect(),
            },
            Command::Lights(vec![LightRig {
                actor: 1,
                start: 0,
                end: 10,
                flags: [1, 2],
                data: [0.5; 21],
            }]),
            Command::Fog {
                frame: 0,
                min: 1,
                max: 2,
                near: 1000,
                colour: [1, 2, 3],
            },
            Command::Move {
                actor: 1,
                frame: 0,
                from: [0.; 3],
                to: [1.; 3],
                rotation: [0., 45., 0.],
                frames: 30,
                field_2e: 0,
            },
            Command::Turn {
                frame: 0,
                actor: 1,
                direction: 1,
                frames: 10,
                angle: 90.,
            },
            Command::Tag {
                frame: 0,
                field_06: 0,
                tag: 101,
            },
            Command::CameraDamping,
            Command::Other {
                opcode: 0x7f,
                payload: vec![1, 2, 3, 4],
            },
        ]
    }

    #[test]
    fn every_kind_reads_back_as_written() {
        for c in samples() {
            let bytes = encode(&c).unwrap();
            assert_eq!(bytes.len() % 4, 0, "{c:?}");
            assert_eq!(decode(&bytes).unwrap(), c);
            assert_eq!(encode_over(&c, &bytes).unwrap(), bytes);
        }
    }

    #[test]
    fn a_script_splits_and_writes_back() {
        let records: Vec<_> = samples().iter().map(|c| encode(c).unwrap()).collect();
        let bytes = write(&records, &[]);
        let (split_records, tail) = split(&bytes).unwrap();
        assert_eq!(split_records, records);
        assert_eq!(write(&split_records, &tail), bytes);
        let commands = crate::event_script::read(&bytes).unwrap();
        assert_eq!(commands, samples());
    }

    #[test]
    fn every_kind_reads_back_from_json() {
        for c in samples() {
            let text = serde_json::to_string(&c).unwrap();
            let back: Command = serde_json::from_str(&text).unwrap();
            assert_eq!(back, c, "{text}");
        }
    }

    #[test]
    fn an_edit_keeps_the_bytes_the_reader_skips() {
        let mut original = encode(&Command::Shadow {
            frame: 1,
            actor: 2,
            on: true,
        })
        .unwrap();
        original[6] = 0x55; // the skipped word after the frame
        let edited = Command::Shadow {
            frame: 9,
            actor: 2,
            on: true,
        };
        let out = encode_over(&edited, &original).unwrap();
        assert_eq!(out[6], 0x55);
        assert_eq!(decode(&out).unwrap(), edited);
    }
}
