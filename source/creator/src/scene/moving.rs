//! Pictures a made scene lays over its screen: a Screen track's clips of
//! `"what": "picture"`, each naming a file of the mod (a `.gif` that moves,
//! or a still `.png`), where it sits and how large. This module reads a GIF
//! into its pictures and says which clip shows what at a frame; the game
//! (`cutscene/made_pictures.rs`) and the Studio's stage and video export
//! draw them from here, so the three agree. [rewrite design: the game's own
//! scenes hold no such layer]
//!
//! A GIF holds one bit of see-through, so a logo that fades is usually made
//! on black: a clip with `"black": true` reads black as see-through (a
//! pixel's brightest channel becomes how solid it is, and its colour is
//! scaled up to match, so over black it looks exactly as the file does).
use serde_json::Value;

/// The folder of the mod the pictures are kept in.
pub const FOLDER: &str = "cutscenes/images";

/// The pictures of one file may hold this much (bytes of RGBA) and no more.
pub const MOST: usize = 640 << 20;

/// Under this a pixel of a `black` picture is left out: what a GIF's
/// dithering leaves on a black ground.
const FAINT: u32 = 6;

/// One picture of a moving picture: when it starts (seconds), the part of
/// the whole it covers (x, y, width, height) and that part's RGBA. A
/// picture with nothing to show has no width.
pub struct Frame {
    pub at: f32,
    pub rect: [u32; 4],
    pub rgba: Vec<u8>,
}

/// A file's pictures, in order, and how long they run (seconds).
pub struct Moving {
    pub size: [u32; 2],
    pub frames: Vec<Frame>,
    pub seconds: f32,
}

impl Moving {
    /// The picture shown `seconds` in: the last one when it has run out, or
    /// from the start again when it repeats.
    pub fn index_at(&self, seconds: f32, repeat: bool) -> usize {
        if self.frames.is_empty() {
            return 0;
        }
        let t = if repeat && self.seconds > 0. {
            seconds.rem_euclid(self.seconds)
        } else {
            seconds.clamp(0., self.seconds)
        };
        self.frames.partition_point(|f| f.at <= t).saturating_sub(1)
    }

    /// A still picture (straight RGBA, `size` wide and high) as one that
    /// does not move.
    pub fn still(size: [u32; 2], rgba: &[u8], black: bool) -> Self {
        let (rect, rgba) = kept(rgba, size, black);
        Self {
            size,
            frames: vec![Frame { at: 0., rect, rgba }],
            seconds: 0.,
        }
    }
}

/// Whether the bytes are a GIF's.
pub fn is_gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

/// A whole picture as it is kept: read as see-through where black when
/// `black`, and cut down to the part that shows.
fn kept(canvas: &[u8], size: [u32; 2], black: bool) -> ([u32; 4], Vec<u8>) {
    let (w, h) = (size[0] as usize, size[1] as usize);
    let mut px = canvas[..(w * h * 4).min(canvas.len())].to_vec();
    px.resize(w * h * 4, 0);
    if black {
        for p in px.as_chunks_mut::<4>().0.iter_mut() {
            let most = u32::from(p[0].max(p[1]).max(p[2]));
            let solid = u32::from(p[3]) * most / 255;
            if solid < FAINT {
                *p = [0; 4];
                continue;
            }
            for c in &mut p[..3] {
                *c = (u32::from(*c) * 255 / most).min(255) as u8;
            }
            p[3] = solid as u8;
        }
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        let row = &px[y * w * 4..(y + 1) * w * 4];
        let shown = |x: &usize| row[x * 4 + 3] != 0;
        if let Some(first) = (0..w).find(shown) {
            let last = (0..w).rev().find(shown).unwrap_or(first);
            x0 = x0.min(first);
            x1 = x1.max(last + 1);
            y0 = y0.min(y);
            y1 = y + 1;
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return ([0; 4], Vec::new());
    }
    let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for y in y0..y1 {
        out.extend_from_slice(&px[(y * w + x0) * 4..(y * w + x1) * 4]);
    }
    (
        [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32],
        out,
    )
}

/// A GIF's packed colour numbers (LZW, `min` bits a colour to start with),
/// up to `want` of them.
fn unpack(min: u8, data: &[u8], want: usize) -> Vec<u8> {
    let min = u32::from(min.clamp(2, 8));
    let clear = 1u16 << min;
    let end = clear + 1;
    let mut before = [0u16; 4096];
    let mut last = [0u8; 4096];
    let mut out = Vec::with_capacity(want);
    let mut word: Vec<u8> = Vec::new();
    let (mut size, mut next, mut prev) = (min + 1, end + 1, None::<u16>);
    let (mut bits, mut held) = (0u32, 0u32);
    // The colours a code stands for, last first, into `word`; false when
    // the code leads nowhere (a broken file).
    let spell = |mut code: u16, word: &mut Vec<u8>, before: &[u16; 4096], last: &[u8; 4096]| {
        word.clear();
        while code > end {
            if word.len() >= 4096 {
                return false;
            }
            word.push(last[usize::from(code)]);
            code = before[usize::from(code)];
        }
        if code >= clear {
            return false;
        }
        word.push(code as u8);
        true
    };
    for &b in data {
        bits |= u32::from(b) << held;
        held += 8;
        while held >= size {
            let code = (bits & ((1 << size) - 1)) as u16;
            bits >>= size;
            held -= size;
            if code == clear {
                (size, next, prev) = (min + 1, end + 1, None);
                continue;
            }
            if code == end || out.len() >= want {
                return out;
            }
            let Some(p) = prev else {
                if code >= clear {
                    return out;
                }
                out.push(code as u8);
                prev = Some(code);
                continue;
            };
            // A code not made yet is the word before with its own first
            // colour at its end.
            let made = code < next;
            if !(made || code == next)
                || !spell(if made { code } else { p }, &mut word, &before, &last)
            {
                return out;
            }
            let first = *word.last().unwrap_or(&0);
            out.extend(word.iter().rev());
            if !made {
                out.push(first);
            }
            if next < 4096 {
                before[usize::from(next)] = p;
                last[usize::from(next)] = first;
                next += 1;
                if u32::from(next) == 1 << size && size < 12 {
                    size += 1;
                }
            }
            prev = Some(code);
        }
    }
    out
}

/// A GIF's pictures: each one whole (what came before it kept or cleared as
/// the file says), then cut down to the part that shows. `black` reads
/// black as see-through.
pub fn read(bytes: &[u8], black: bool) -> Result<Moving, String> {
    if !is_gif(bytes) {
        return Err("is not a GIF".into());
    }
    let short = || "ends early".to_owned();
    let at16 = |i: usize| -> Result<usize, String> {
        let b = bytes.get(i..i + 2).ok_or_else(short)?;
        Ok(usize::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let (w, h) = (at16(6)?, at16(8)?);
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return Err(format!("is {w} by {h}, which cannot be shown"));
    }
    let packed = *bytes.get(10).ok_or_else(short)?;
    let mut i = 13;
    let table = |i: &mut usize, packed: u8| -> Result<&[u8], String> {
        let n = 3 * (2usize << (packed & 7));
        let t = bytes.get(*i..*i + n).ok_or_else(short)?;
        *i += n;
        Ok(t)
    };
    let global: &[u8] = if packed & 0x80 != 0 {
        table(&mut i, packed)?
    } else {
        &[]
    };
    // The run of sub-blocks at `i`, joined.
    let blocks = |i: &mut usize| -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        loop {
            let n = usize::from(*bytes.get(*i).ok_or_else(short)?);
            *i += 1;
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(bytes.get(*i..*i + n).ok_or_else(short)?);
            *i += n;
        }
    };
    let mut canvas = vec![0u8; w * h * 4];
    let mut frames: Vec<Frame> = Vec::new();
    let (mut seconds, mut held) = (0f32, 0usize);
    // What the next picture's control block said: how the picture is left
    // behind, its time (hundredths) and its see-through colour.
    let (mut leave, mut delay, mut clear) = (0u8, 10usize, None::<u8>);
    // The last picture's place and how it is left behind, and the picture
    // before it where it is to be put back.
    let mut left: Option<([usize; 4], u8)> = None;
    let mut before: Vec<u8> = Vec::new();
    loop {
        match *bytes.get(i).ok_or_else(short)? {
            0x3b => break,
            0x21 => {
                let label = *bytes.get(i + 1).ok_or_else(short)?;
                i += 2;
                let data = blocks(&mut i)?;
                if label == 0xf9 && data.len() >= 4 {
                    leave = (data[0] >> 2) & 7;
                    delay = usize::from(u16::from_le_bytes([data[1], data[2]]));
                    clear = (data[0] & 1 != 0).then_some(data[3]);
                }
            }
            0x2c => {
                let (x, y, fw, fh) = (at16(i + 1)?, at16(i + 3)?, at16(i + 5)?, at16(i + 7)?);
                let fpacked = *bytes.get(i + 9).ok_or_else(short)?;
                i += 10;
                let colours = if fpacked & 0x80 != 0 {
                    table(&mut i, fpacked)?
                } else {
                    global
                };
                let min = *bytes.get(i).ok_or_else(short)?;
                i += 1;
                let data = blocks(&mut i)?;
                let numbers = unpack(min, &data, fw * fh);
                // What the picture before left behind.
                if let Some(([px, py, pw, ph], how)) = left.take() {
                    if how == 2 {
                        for row in py..(py + ph).min(h) {
                            let a = (row * w + px.min(w)) * 4;
                            let b = (row * w + (px + pw).min(w)) * 4;
                            canvas[a..b].fill(0);
                        }
                    } else if how == 3 && before.len() == canvas.len() {
                        canvas.copy_from_slice(&before);
                    }
                }
                if leave == 3 {
                    before.clone_from(&canvas);
                }
                // Its rows in order (an interlaced picture's come in four
                // passes).
                let rows: Vec<usize> = if fpacked & 0x40 != 0 {
                    [(0, 8), (4, 8), (2, 4), (1, 2)]
                        .iter()
                        .flat_map(|&(from, step)| (from..fh).step_by(step))
                        .collect()
                } else {
                    (0..fh).collect()
                };
                for (n, &row) in rows.iter().enumerate() {
                    if y + row >= h {
                        continue;
                    }
                    for col in 0..fw.min(w.saturating_sub(x)) {
                        let Some(&c) = numbers.get(n * fw + col) else {
                            break;
                        };
                        if clear == Some(c) {
                            continue;
                        }
                        let Some(rgb) = colours.get(usize::from(c) * 3..usize::from(c) * 3 + 3)
                        else {
                            continue;
                        };
                        let at = ((y + row) * w + x + col) * 4;
                        canvas[at..at + 3].copy_from_slice(rgb);
                        canvas[at + 3] = 255;
                    }
                }
                let (rect, rgba) = kept(&canvas, [w as u32, h as u32], black);
                held += rgba.len();
                if held > MOST {
                    return Err(format!(
                        "is too large to play: its pictures take more than {} MB",
                        MOST >> 20
                    ));
                }
                frames.push(Frame {
                    at: seconds,
                    rect,
                    rgba,
                });
                // (No time, or a hundredth, plays as a tenth of a second, as
                // browsers play it.)
                seconds += if delay <= 1 { 10 } else { delay } as f32 / 100.;
                left = Some(([x, y, fw, fh], leave));
                (leave, delay, clear) = (0, 10, None);
            }
            _ => return Err("is damaged".into()),
        }
    }
    if frames.is_empty() {
        return Err("holds no picture".into());
    }
    Ok(Moving {
        size: [w as u32, h as u32],
        frames,
        seconds,
    })
}

/// A picture clip as it shows at a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// The clip: its track's place among the tracks and its place among
    /// the track's clips.
    pub clip: (usize, usize),
    /// The file, by its path in the mod.
    pub file: String,
    /// Black is see-through.
    pub black: bool,
    /// How far into the file's pictures (seconds), and whether they start
    /// again when they run out.
    pub seconds: f32,
    pub repeat: bool,
    /// How solid (0 to 1): the clip's fades.
    pub alpha: f32,
    /// Its middle, as shares of the screen's width and height, and its
    /// width as a share of the screen's.
    pub middle: [f32; 2],
    pub size: f32,
}

/// The path of a picture clip's file.
pub fn file_of(c: &Value) -> Option<&str> {
    (c.get("what").and_then(Value::as_str) == Some("picture"))
        .then(|| c.get("file").and_then(Value::as_str))
        .flatten()
        .map(str::trim)
        .filter(|f| !f.is_empty())
}

/// The picture clips showing at `frame`, in the order they are drawn.
pub fn at(v: &Value, frame: f32) -> Vec<Shown> {
    let mut out = Vec::new();
    for (ti, t) in super::tracks(v).iter().enumerate() {
        if super::kind_of(t) != Some(super::Kind::Screen) || super::is_off(t) {
            continue;
        }
        for (ci, c) in super::clips(t, "clips").iter().enumerate() {
            let (Some(file), Some([a, b])) = (file_of(c), super::frames(c)) else {
                continue;
            };
            if super::is_off(c) || frame < a || frame > b {
                continue;
            }
            let n = |key: &str, d: f32| super::num(c, key, d);
            let fade_in = n("fade_in", 0.);
            let fade_out = n("fade_out", 0.);
            let mut alpha = n("opacity", 1.).clamp(0., 1.);
            if fade_in > 0. {
                alpha *= ((frame - a) / fade_in).clamp(0., 1.);
            }
            if fade_out > 0. {
                alpha *= ((b - frame) / fade_out).clamp(0., 1.);
            }
            out.push(Shown {
                clip: (ti, ci),
                file: file.to_owned(),
                black: c.get("black").and_then(Value::as_bool).unwrap_or(false),
                seconds: (n("from", 0.) + (frame - a) * n("speed", 1.).max(0.)) / 60.,
                repeat: c.get("loop").and_then(Value::as_bool).unwrap_or(false),
                alpha,
                middle: [n("x", 0.5), n("y", 0.5)],
                size: n("size", 1.).clamp(0.01, 8.),
            });
        }
    }
    out
}

/// Every picture file the scene names, each once, with whether black is
/// see-through (a file used both ways is listed twice).
pub fn files(v: &Value) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for t in super::tracks(v)
        .iter()
        .filter(|t| super::kind_of(t) == Some(super::Kind::Screen))
    {
        for c in super::clips(t, "clips") {
            if let Some(f) = file_of(c) {
                let one = (
                    f.to_owned(),
                    c.get("black").and_then(Value::as_bool).unwrap_or(false),
                );
                if !out.contains(&one) {
                    out.push(one);
                }
            }
        }
    }
    out
}

/// Where a picture lies on a screen `screen` wide and high (any unit): x,
/// y, width, height of the part of it that `frame` holds. The whole
/// picture is `size` of the screen's width, as wide for its height as the
/// file is, on a 16:9 screen.
pub fn place(s: &Shown, of: [u32; 2], frame: &Frame, screen: [f32; 2]) -> [f32; 4] {
    let whole_w = s.size * screen[0];
    let whole_h = s.size * screen[1] * (16. / 9.) * of[1] as f32 / of[0].max(1) as f32;
    let left = s.middle[0] * screen[0] - whole_w / 2.;
    let top = s.middle[1] * screen[1] - whole_h / 2.;
    let (kx, ky) = (whole_w / of[0].max(1) as f32, whole_h / of[1].max(1) as f32);
    [
        left + frame.rect[0] as f32 * kx,
        top + frame.rect[1] as f32 * ky,
        frame.rect[2] as f32 * kx,
        frame.rect[3] as f32 * ky,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A two by one GIF of two pictures (red then blue at the left, the
    /// right left see-through), packed by hand.
    #[test]
    fn a_gif_is_read() {
        let mut g = b"GIF89a".to_vec();
        g.extend([2, 0, 1, 0, 0x80, 0, 0]);
        g.extend([255, 0, 0, 0, 0, 255]);
        for colour in [0u8, 1] {
            g.extend([0x21, 0xf9, 4, 0, 5, 0, 0, 0]);
            g.extend([0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
            // Two bits a colour: clear (4), the colour, end (5), three bits each.
            let word = 4u16 | (u16::from(colour) << 3) | (5 << 6);
            g.extend([2, 2, word as u8, (word >> 8) as u8, 0]);
        }
        g.push(0x3b);
        let m = read(&g, false).expect("read");
        assert_eq!(m.size, [2, 1]);
        assert_eq!(m.frames.len(), 2);
        assert_eq!(m.frames[0].rgba, [255, 0, 0, 255]);
        assert_eq!(m.frames[1].rect, [0, 0, 1, 1]);
        assert_eq!(m.frames[1].rgba, [0, 0, 255, 255]);
        assert!((m.seconds - 0.1).abs() < 1e-6);
        assert_eq!(m.index_at(0.07, false), 1);
        assert_eq!(m.index_at(9., false), 1);
        assert_eq!(m.index_at(0.12, true), 0);
    }

    #[test]
    fn black_is_read_as_see_through() {
        let (rect, px) = kept(&[0, 0, 0, 255, 128, 64, 0, 255], [2, 1], true);
        assert_eq!(rect, [1, 0, 1, 1]);
        assert_eq!(px, [255, 127, 0, 128]);
    }

    #[test]
    fn a_clip_shows_between_its_frames() {
        let v = json!({ "tracks": [{ "id": 1, "kind": "screen", "clips": [
            { "what": "bars", "frames": [0, 600] },
            { "what": "picture", "frames": [100, 220], "file": "cutscenes/images/logo.gif",
              "black": true, "fade_in": 20, "size": 0.5 }] }] });
        assert!(at(&v, 50.).is_empty());
        let s = at(&v, 110.);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].clip, (0, 1));
        assert!((s[0].alpha - 0.5).abs() < 1e-5 && s[0].black);
        assert!((s[0].seconds - 10. / 60.).abs() < 1e-5);
        assert_eq!(files(&v), [("cutscenes/images/logo.gif".to_owned(), true)]);
        // Half the screen wide, in the middle: a 16:9 file fills half the height.
        let f = Frame {
            at: 0.,
            rect: [0, 0, 160, 90],
            rgba: Vec::new(),
        };
        let p = place(&s[0], [160, 90], &f, [1920., 1080.]);
        for (got, want) in p.iter().zip([480., 270., 960., 540.]) {
            assert!((got - want).abs() < 1e-2);
        }
    }
}
