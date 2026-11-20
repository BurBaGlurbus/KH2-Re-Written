//! The KH2 logo and art the Studio shows, read from the user's own install
//! (the title screen's PC pictures, `menu/us/title.2ld`) in the background
//! when the window opens, and cut out here: the logo's heart and wordmark
//! put together, the title painting and a sketch with their white paper
//! taken out. Nothing of the game's is stored in the repository or on disk;
//! without the install the Studio draws its name and a plain gradient.
use bevy::prelude::*;
use std::sync::{Arc, Mutex};
use visual::overlay::Ui2dFrame;

/// The title screen's pictures: the logo parts, the painting, a sketch.
const TITLE: &str = "menu/us/title.2ld";
const LOGO_PARTS: &str = "_2ld7.png";
const PAINTING: &str = "_2ld4.png";
const SKETCH: &str = "_2ld3.png";
/// In the 1024x1024 logo parts: the heart and the wordmark (x, y, w, h).
const HEART: [u32; 4] = [669, 89, 320, 373];
const WORDMARK: [u32; 4] = [68, 551, 634, 193];

/// An RGBA picture and its size.
type Picture = (Vec<u8>, [u32; 2]);

struct Loaded {
    logo: Picture,
    painting: Option<Picture>,
    sketch: Option<Picture>,
}

type Slot = Arc<Mutex<Option<Result<Loaded, String>>>>;

/// The art once uploaded: each picture's sheet and size.
#[derive(Default)]
pub struct Art {
    job: Option<Slot>,
    pub logo: Option<(usize, [u32; 2])>,
    pub painting: Option<(usize, [u32; 2])>,
    pub sketch: Option<(usize, [u32; 2])>,
    /// Why there is no art (the install was not found), once known.
    pub missing: Option<String>,
}

fn crop(rgba: &[u8], width: u32, r: [u32; 4]) -> image::RgbaImage {
    let mut out = image::RgbaImage::new(r[2], r[3]);
    for y in 0..r[3] {
        for x in 0..r[2] {
            let at = (((r[1] + y) * width + r[0] + x) * 4) as usize;
            if let Some(px) = rgba.get(at..at + 4) {
                out.put_pixel(x, y, image::Rgba([px[0], px[1], px[2], px[3]]));
            }
        }
    }
    out
}

/// The logo: the heart with the wordmark across its lower half.
fn logo(rgba: &[u8], width: u32) -> Picture {
    let heart = crop(rgba, width, HEART);
    let word = crop(rgba, width, WORDMARK);
    let w = WORDMARK[2];
    let word_top = (HEART[3] as f32 * 0.40) as u32;
    let h = HEART[3].max(word_top + WORDMARK[3]);
    let mut out = image::RgbaImage::new(w, h);
    image::imageops::overlay(&mut out, &heart, i64::from((w - HEART[2]) / 2), 0);
    image::imageops::overlay(&mut out, &word, 0, i64::from(word_top));
    let size = [out.width(), out.height()];
    (out.into_raw(), size)
}

/// A painting on white paper with the paper made see-through ("colour to
/// alpha" against white), cut to what is left, at most `most` across.
fn cut_out(rgba: &[u8], size: [u32; 2], most: u32, tint: Option<[u8; 3]>) -> Option<Picture> {
    let mut img = image::RgbaImage::new(size[0], size[1]);
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let at = ((y * size[0] + x) * 4) as usize;
            let px = rgba.get(at..at + 4)?;
            let lowest = px[..3].iter().copied().min().unwrap_or(255);
            // The paper goes; the colours stay as painted, a little more
            // solid than the paper's share says, so they do not turn muddy
            // over a dark sky.
            let a = ((1. - f32::from(lowest) / 255.) * 1.7).min(1.);
            if a < 0.03 {
                continue;
            }
            let rgb = tint.unwrap_or([px[0], px[1], px[2]]);
            img.put_pixel(
                x,
                y,
                image::Rgba([rgb[0], rgb[1], rgb[2], (a * f32::from(px[3])) as u8]),
            );
            if a > 0.06 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    if x0 > x1 || y0 > y1 {
        return None;
    }
    let mut img = image::imageops::crop_imm(&img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    if img.width() > most {
        let h = (img.height() as f32 * most as f32 / img.width() as f32).round() as u32;
        img = image::imageops::resize(&img, most, h.max(1), image::imageops::FilterType::Triangle);
    }
    let size = [img.width(), img.height()];
    Some((img.into_raw(), size))
}

fn read() -> Result<Loaded, String> {
    let game = creator::game::Game::find()?;
    let (w, _, parts) = game.picture(TITLE, LOGO_PARTS).map_err(|e| e.to_string())?;
    if w != 1024 {
        return Err("the title's logo picture is not the size expected".into());
    }
    let painting = game
        .picture(TITLE, PAINTING)
        .ok()
        .and_then(|(w, h, rgba)| cut_out(&rgba, [w, h], 640, None));
    let sketch = game
        .picture(TITLE, SKETCH)
        .ok()
        .and_then(|(w, h, rgba)| cut_out(&rgba, [w, h], 360, Some([0x9f, 0xb8, 0xe8])));
    Ok(Loaded {
        logo: logo(&parts, w),
        painting,
        sketch,
    })
}

/// Starts the read once, and uploads what it found when it is done.
pub fn upload(art: &mut Art, images: &mut Assets<Image>, f: &mut Ui2dFrame) {
    let Some(slot) = &art.job else {
        if art.missing.is_none() && art.logo.is_none() {
            let slot: Slot = Arc::default();
            let out = slot.clone();
            std::thread::spawn(move || {
                let got = read();
                if let Ok(mut s) = out.lock() {
                    *s = Some(got);
                }
            });
            art.job = Some(slot);
        }
        return;
    };
    let Some(got) = slot.lock().ok().and_then(|mut s| s.take()) else {
        return;
    };
    art.job = None;
    match got {
        Ok(l) => {
            let mut add = |(rgba, size): Picture| (f.add_sheet(images, rgba, size, 1.), size);
            art.logo = Some(add(l.logo));
            art.painting = l.painting.map(&mut add);
            art.sketch = l.sketch.map(&mut add);
        }
        Err(why) => art.missing = Some(why),
    }
}
