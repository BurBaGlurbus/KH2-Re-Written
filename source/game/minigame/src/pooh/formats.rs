//! Readers for the minigame_po_06/07/08 type-42 entries and the mission record
//! (msn BAR type 2). Field names follow the code that reads them; fields with no
//! reader in the exe stay raw.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    Short { need: usize, have: usize },
    Magic { want: &'static str, found: [u8; 4] },
    Size(&'static str),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Short { need, have } => write!(f, "need {need} bytes, have {have}"),
            FormatError::Magic { want, found } => write!(f, "want {want}, found {found:?}"),
            FormatError::Size(what) => write!(f, "bad size: {what}"),
        }
    }
}

impl std::error::Error for FormatError {}

pub type Result<T> = std::result::Result<T, FormatError>;

fn need(b: &[u8], n: usize) -> Result<()> {
    if b.len() < n {
        return Err(FormatError::Short {
            need: n,
            have: b.len(),
        });
    }
    Ok(())
}

fn u16_at(b: &[u8], o: usize) -> Result<u16> {
    need(b, o + 2)?;
    Ok(u16::from_le_bytes([b[o], b[o + 1]]))
}

fn u32_at(b: &[u8], o: usize) -> Result<u32> {
    need(b, o + 4)?;
    Ok(u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]))
}

/// The 16-byte header MCF2 / MGIF / MPOP / MSQ2 share: magic, version, count, 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub magic: [u8; 4],
    pub version: u32,
    pub count: u32,
}

pub fn header(bytes: &[u8], want: &'static str) -> Result<Header> {
    need(bytes, 16)?;
    let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if magic != *want.as_bytes() {
        return Err(FormatError::Magic { want, found: magic });
    }
    Ok(Header {
        magic,
        version: u32_at(bytes, 4)?,
        count: u32_at(bytes, 8)?,
    })
}

/// MCF2: `count` records of equal size after the header (0x180 for po_06/po_08, 0x80
/// for po_07's eight courses). The games hold `entry + 0x10` and index from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mcf2 {
    pub record_size: usize,
    pub records: Vec<Vec<u8>>,
}

impl Mcf2 {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let h = header(bytes, "MCF2")?;
        let body = bytes.len() - 16;
        if h.count == 0 || !body.is_multiple_of(h.count as usize) {
            return Err(FormatError::Size("MCF2 body is not count records"));
        }
        let size = body / h.count as usize;
        let records = bytes[16..].chunks(size).map(<[u8]>::to_vec).collect();
        Ok(Mcf2 {
            record_size: size,
            records,
        })
    }

    pub fn f32(&self, record: usize, offset: usize) -> Option<f32> {
        let r = self.records.get(record)?;
        u32_at(r, offset).ok().map(f32::from_bits)
    }
}

/// Hunny Slider's per-course MCF2 fields (record = MPOP course byte - 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderTuning {
    /// +0x00: path frames per frame before the 0.5 step (FUN_140545f20).
    pub speed: f32,
    /// +0x0c / +0x10: how near Sora takes a prize, with Pooh off the sled
    /// and with Pooh on it (MGHachimitsuPlayer's vt+0x198, FUN_14054bd00:
    /// player +0xe88 is Pooh, object 0x65e, and his +0x6a0 holder is set
    /// while he rides).
    pub take_reach: f32,
    pub take_reach_with_pooh: f32,
    /// +0x14 / +0x18: distances past which an object is out of range
    /// (FUN_1405459a0 / FUN_1405445d0).
    pub range_near: f32,
    pub range_far: f32,
    /// +0x1c: written to the player on a hit (+0x3a8, FUN_14054c8c0).
    pub hit_stun: f32,
    /// +0x34: Pooh's hit cooldown (+0xe64, FUN_14055c5e0).
    pub pooh_hit_cooldown: f32,
    /// +0x48 / +0x4c: Pooh's chatter waits (FUN_14055e1d0).
    pub chatter_min: f32,
    pub chatter_max: f32,
    /// +0x28 / +0x2c: Pooh's knock-off speed and angle (radians), +0x40 the
    /// height its arc peaks at (FUN_14055d090); +0x30 his sideways push per
    /// frame while the hit cooldown runs (FUN_14055cdc0).
    pub knock_speed: f32,
    pub knock_angle: f32,
    pub knock_height: f32,
    pub pooh_push: f32,
    /// +0x38 / +0x3c: the gopher's knock-off speed and its second angle
    /// (FUN_140561600 picks pi - +0x2c or +0x3c at random).
    pub gopher_speed: f32,
    pub gopher_angle: f32,
    /// +0x24: a taken prize's fly-in frames (FUN_14042a6c0 at the course's
    /// start, FUN_1405460d0 / FUN_1405462b0).
    pub prize_flight: f32,
}

impl SliderTuning {
    pub fn from_mcf2(m: &Mcf2, record: usize) -> Option<Self> {
        Some(SliderTuning {
            speed: m.f32(record, 0)?,
            take_reach: m.f32(record, 0xc)?,
            take_reach_with_pooh: m.f32(record, 0x10)?,
            range_near: m.f32(record, 0x14)?,
            range_far: m.f32(record, 0x18)?,
            hit_stun: m.f32(record, 0x1c)?,
            pooh_hit_cooldown: m.f32(record, 0x34)?,
            chatter_min: m.f32(record, 0x48)?,
            chatter_max: m.f32(record, 0x4c)?,
            knock_speed: m.f32(record, 0x28)?,
            knock_angle: m.f32(record, 0x2c)?,
            knock_height: m.f32(record, 0x40)?,
            pooh_push: m.f32(record, 0x30)?,
            gopher_speed: m.f32(record, 0x38)?,
            gopher_angle: m.f32(record, 0x3c)?,
            prize_flight: m.f32(record, 0x24)?,
        })
    }
}

/// Balloon Bounce's MCF2 fields (record 0).
#[derive(Clone, Debug, PartialEq)]
pub struct BounceTuning {
    /// +0x10 + 4i (FUN_140547a90): the bounce heights.
    pub height: [f32; 12],
    /// +0x40 + 4i (FUN_140547a80): the launch speeds.
    pub speed: [f32; 12],
    /// +0x74 (FUN_140547aa0): frames Pooh hovers before he bounces untimed.
    pub window: f32,
}

impl BounceTuning {
    pub fn from_mcf2(m: &Mcf2) -> Option<Self> {
        let mut height = [0.; 12];
        let mut speed = [0.; 12];
        for i in 0..12 {
            height[i] = m.f32(0, 0x10 + 4 * i)?;
            speed[i] = m.f32(0, 0x40 + 4 * i)?;
        }
        Some(BounceTuning {
            height,
            speed,
            window: m.f32(0, 0x74)?,
        })
    }
}

/// A Blustery Rescue's MCF2 fields with a known reader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RescueTuning {
    /// +0x00: camera scroll base (FUN_1405422b0).
    pub scroll: f32,
    /// +0x24: handed to FUN_14042a6c0 at the ctor (prize system).
    pub prize_param: f32,
}

impl RescueTuning {
    pub fn from_mcf2(m: &Mcf2) -> Option<Self> {
        Some(RescueTuning {
            scroll: m.f32(0, 0)?,
            prize_param: m.f32(0, 0x24)?,
        })
    }
}

/// One MGIF row (32 bytes). Only the group code and index are named; the consumer
/// is not decompiled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MgifRow {
    /// +2: two ASCII digits ("10", "11", ...).
    pub group: [u8; 2],
    /// +4: index within the group.
    pub index: u16,
    /// +6..+0x1f as u16s (+6 is 0x7fff in every installed row).
    pub words: [u16; 13],
}

pub fn read_mgif(bytes: &[u8]) -> Result<Vec<MgifRow>> {
    let h = header(bytes, "MGIF")?;
    let n = h.count as usize;
    need(bytes, 16 + 32 * n)?;
    (0..n)
        .map(|i| {
            let r = &bytes[16 + 32 * i..48 + 32 * i];
            let mut words = [0u16; 13];
            for (k, w) in words.iter_mut().enumerate() {
                *w = u16_at(r, 6 + 2 * k)?;
            }
            Ok(MgifRow {
                group: [r[2], r[3]],
                index: u16_at(r, 4)?,
                words,
            })
        })
        .collect()
}

/// A Hunny Slider course segment (12 bytes, FUN_1405464a0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub start: i32,
    pub end: i32,
    pub kind: u8,
    pub arg: u8,
    pub tail: u16,
}

/// One MPOP record (FUN_14055c3e0 walks `0x40 + 12 * segments` per record).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Course {
    /// +0: start path position (the slider's first +0xb8).
    pub start: i32,
    /// +4: end path position.
    pub end: i32,
    /// +8: the course number, MCF2 record + 1.
    pub course: u8,
    /// +9: the light set FUN_1405460d0 enables.
    pub light: u8,
    /// +0xb..+0x3f, not read by the decompiled code.
    pub rest: Vec<u8>,
    pub segments: Vec<Segment>,
}

/// The shared course reader (`crate::course::data::read_mpop`, FUN_14055c3e0)
/// with Hunny Slider's names for the record bytes and its segments decoded.
pub fn read_mpop(bytes: &[u8]) -> Result<Vec<Course>> {
    let mpop = crate::course::data::read_mpop(bytes).map_err(|e| match e {
        crate::course::data::ReadError::Short { at, need, have } => FormatError::Short {
            need: at + need,
            have,
        },
        _ => FormatError::Size("MPOP"),
    })?;
    Ok(mpop
        .sections
        .into_iter()
        .map(|s| {
            let mut rest = vec![s.unk0b];
            rest.extend_from_slice(&s.rest);
            Course {
                start: s.start,
                end: s.end,
                course: s.node_id,
                light: s.unk09,
                rest,
                segments: s
                    .extras
                    .iter()
                    .map(|e| Segment {
                        start: i32::from_le_bytes([e[0], e[1], e[2], e[3]]),
                        end: i32::from_le_bytes([e[4], e[5], e[6], e[7]]),
                        kind: e[8],
                        arg: e[9],
                        tail: u16::from_le_bytes([e[10], e[11]]),
                    })
                    .collect(),
            }
        })
        .collect())
}

/// MSQ2 / TIAFPBIN: only the header is decoded; the body is kept for the consumer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawTable {
    pub header: Header,
    pub body: Vec<u8>,
}

pub fn read_msq2(bytes: &[u8]) -> Result<RawTable> {
    let header = header(bytes, "MSQ2")?;
    Ok(RawTable {
        header,
        body: bytes[16..].to_vec(),
    })
}

pub fn read_path(bytes: &[u8]) -> Result<RawTable> {
    need(bytes, 16)?;
    if &bytes[..8] != b"TIAFPBIN" {
        let mut found = [0u8; 4];
        found.copy_from_slice(&bytes[..4]);
        return Err(FormatError::Magic {
            want: "TIAFPBIN",
            found,
        });
    }
    let header = Header {
        magic: *b"TIAF",
        version: u16_at(bytes, 8)? as u32,
        count: u32_at(bytes, 0xc)?,
    };
    Ok(RawTable {
        header,
        body: bytes[16..].to_vec(),
    })
}

/// A timer (kind 4) or counter (kind 5) sub-record (FUN_1403fc150).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CounterDef {
    pub first: i32,
    /// +8 without bit 30 (bit 30 is a flag, PO08_MS301).
    pub max: i32,
    pub max_flag: bool,
    pub warning: i32,
    /// +0x10: the BAR entry (1-based) of its layout, 0 for none.
    pub layout: u16,
    pub side: u8,
    /// +0x13: which timer / counter slot.
    pub number: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubRecord {
    pub kind: u16,
    pub words: Vec<u32>,
}

/// The mission record (msn BAR type 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionRecord {
    /// +2: the mission number (= the starter's key).
    pub number: u16,
    pub flags: u16,
    /// +8: 0x1f story, 0x02 FREE (FUN_1403a3540's mask 0x102000004).
    pub class: u8,
    /// +9: bit index in DAT_1409ad864 set when the mission first runs.
    pub done_bit: u8,
    pub subs: Vec<SubRecord>,
}

impl MissionRecord {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        need(bytes, 0x1c)?;
        let mut subs = Vec::new();
        let mut at = 0x1c;
        loop {
            let kind = u16_at(bytes, at)?;
            if kind == 0 {
                break;
            }
            let n = u16_at(bytes, at + 2)? as usize;
            let words = (0..n)
                .map(|k| u32_at(bytes, at + 4 + 4 * k))
                .collect::<Result<_>>()?;
            subs.push(SubRecord { kind, words });
            at += 4 + 4 * n;
        }
        Ok(MissionRecord {
            number: u16_at(bytes, 2)?,
            flags: u16_at(bytes, 4)?,
            class: bytes[8],
            done_bit: bytes[9],
            subs,
        })
    }

    fn defs(&self, kind: u16) -> Vec<CounterDef> {
        self.subs
            .iter()
            .filter(|s| s.kind == kind && s.words.len() >= 4)
            .map(|s| {
                let w = &s.words;
                CounterDef {
                    first: w[0] as i32,
                    max: (w[1] & !0x4000_0000) as i32,
                    max_flag: w[1] & 0x4000_0000 != 0,
                    warning: w[2] as i32,
                    layout: (w[3] & 0xffff) as u16,
                    side: (w[3] >> 16) as u8,
                    number: (w[3] >> 24) as u8,
                }
            })
            .collect()
    }

    /// Kind 4: timers (seconds in `first`).
    pub fn timers(&self) -> Vec<CounterDef> {
        self.defs(4)
    }

    /// Kind 5: counters.
    pub fn counters(&self) -> Vec<CounterDef> {
        self.defs(5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_header(magic: &[u8; 4], version: u32, count: u32, body: &[u8]) -> Vec<u8> {
        let mut v = magic.to_vec();
        v.extend(version.to_le_bytes());
        v.extend(count.to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.extend(body);
        v
    }

    #[test]
    fn mcf2_records_and_tuning() {
        let mut body = vec![0u8; 0x180];
        body[0..4].copy_from_slice(&0.25f32.to_le_bytes());
        for i in 0..12 {
            body[0x10 + 4 * i..0x14 + 4 * i].copy_from_slice(&(i as f32 * 10.).to_le_bytes());
            body[0x40 + 4 * i..0x44 + 4 * i].copy_from_slice(&(i as f32).to_le_bytes());
        }
        // +0x24 is also height[5] in po_08's layout; po_06 reads it as the prize value.
        body[0x24..0x28].copy_from_slice(&7.0f32.to_le_bytes());
        body[0x74..0x78].copy_from_slice(&12.0f32.to_le_bytes());
        let m = Mcf2::read(&with_header(b"MCF2", 1, 1, &body)).unwrap();
        assert_eq!(m.record_size, 0x180);
        let r = RescueTuning::from_mcf2(&m).unwrap();
        assert_eq!((r.scroll, r.prize_param), (0.25, 7.0));
        let b = BounceTuning::from_mcf2(&m).unwrap();
        assert_eq!(
            (b.height[3], b.height[5], b.speed[11], b.window),
            (30., 7., 11., 12.)
        );
        assert!(Mcf2::read(&with_header(b"MCF2", 1, 3, &[0; 4])).is_err());
        assert!(Mcf2::read(&with_header(b"MCFX", 1, 1, &body)).is_err());
    }

    #[test]
    fn mpop_walks_variable_records() {
        let mut body = Vec::new();
        for (start, end, segs) in [(0i32, 50i32, 2u8), (5, 9, 0)] {
            let mut r = vec![0u8; 0x40];
            r[0..4].copy_from_slice(&start.to_le_bytes());
            r[4..8].copy_from_slice(&end.to_le_bytes());
            r[8] = 1;
            r[9] = 2;
            r[0xa] = segs;
            body.extend(r);
            for k in 0..segs {
                body.extend((k as i32 * 10).to_le_bytes());
                body.extend((k as i32 * 10 + 5).to_le_bytes());
                body.extend([0xc, 7, 0, 0]);
            }
        }
        let c = read_mpop(&with_header(b"MPOP", 1, 2, &body)).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(
            c[0].segments[1],
            Segment {
                start: 10,
                end: 15,
                kind: 0xc,
                arg: 7,
                tail: 0
            }
        );
        assert_eq!((c[1].start, c[1].end, c[1].segments.len()), (5, 9, 0));
        assert!(read_mpop(&with_header(b"MPOP", 1, 3, &body)).is_err());
    }

    #[test]
    fn mgif_rows() {
        let mut r = vec![0u8; 32];
        r[2] = b'1';
        r[3] = b'1';
        r[4] = 3;
        r[6..8].copy_from_slice(&0x7fffu16.to_le_bytes());
        let rows = read_mgif(&with_header(b"MGIF", 1, 1, &r)).unwrap();
        assert_eq!(
            (rows[0].group, rows[0].index, rows[0].words[0]),
            (*b"11", 3, 0x7fff)
        );
    }

    #[test]
    fn mission_record_counters() {
        let mut b = vec![0u8; 0x1c];
        b[2] = 5;
        b[8] = 0x1f;
        b[9] = 0x10;
        let mut sub = |kind: u16, w: &[u32]| {
            b.extend(kind.to_le_bytes());
            b.extend((w.len() as u16).to_le_bytes());
            for x in w {
                b.extend(x.to_le_bytes());
            }
        };
        sub(1, &[0x0402]);
        sub(5, &[0, 0x4000_000a, 0, 13]);
        sub(4, &[60, 60, 0, 0x0001_000f]);
        b.extend([0, 0, 0, 0]);
        let m = MissionRecord::read(&b).unwrap();
        assert_eq!((m.number, m.class, m.done_bit), (5, 0x1f, 0x10));
        let c = m.counters()[0];
        assert_eq!((c.max, c.max_flag, c.layout, c.number), (10, true, 13, 0));
        let t = m.timers()[0];
        assert_eq!((t.first, t.layout, t.side), (60, 15, 1));
    }
}
