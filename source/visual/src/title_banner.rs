//! The rewrite's own changes to the title, at the project owner's request
//! (not in the original game). Both edit data loaded from the install in
//! memory; nothing of the game's is stored in the repository.
//!
//! - The boot splash's copyright block (title.2ld SEQD 1 group 2) holds for
//!   one second less.
//! - The logo banner reads "Final Re:WRITE" instead of "Final Mix". The new
//!   text (`assets/final-rewrite-text.png`, drawn from a system font by
//!   `tools/Make-BannerText.ps1`) replaces the old text in title image 7.
//!   The banner's ornaments move outward to fit it, and its end lines are
//!   squeezed to keep their tapers.
//! - The coloured picture of Sora and Roxas (title image 4) is the owner's
//!   own art with a small crab on Sora's head
//!   (`assets/title-art-sunset-crab.png`, lined up with the original
//!   picture at 1024x1024 so it sits in the same place on the screen).
use crate::menu_screen::Texture;
use data::menu_layout::Layout;

/// Frames cut from the copyright block's hold (60 Hz).
pub const COPYRIGHT_CUT: i32 = 60;

/// The boot-splash sequence and its copyright group.
const SPLASH_SEQUENCE: usize = 1;
const COPYRIGHT_GROUP: usize = 2;
/// Frames of the copyright group's six animations in the installed build:
/// the backdrop lead-in (two), the block, its fade-in overlay, its fade-out
/// overlay and the bare backdrop after it.
const COPYRIGHT_FRAMES: [[i32; 2]; 6] = [
    [520, 539],
    [520, 539],
    [540, 779],
    [540, 599],
    [720, 779],
    [780, 850],
];

/// Shortens the copyright block's hold: the block ends, fades out and the
/// backdrop tail all come `COPYRIGHT_CUT` frames earlier, so scene 8 is that
/// much shorter. False (and no change) if the group is not the one expected.
pub fn shorten_copyright(layout: &mut Layout) -> bool {
    let Some(seq) = layout.sequences.get_mut(SPLASH_SEQUENCE) else {
        return false;
    };
    let Some(range) = seq
        .groups
        .get(COPYRIGHT_GROUP)
        .map(|g| g.animations.clone())
    else {
        return false;
    };
    let Some(anims) = seq.animations.get_mut(range) else {
        return false;
    };
    if anims.len() != COPYRIGHT_FRAMES.len()
        || anims
            .iter()
            .zip(COPYRIGHT_FRAMES)
            .any(|(a, f)| a.frames != f)
    {
        return false;
    }
    anims[2].frames[1] -= COPYRIGHT_CUT;
    for a in &mut anims[4..] {
        a.frames = a.frames.map(|f| f - COPYRIGHT_CUT);
    }
    true
}

/// The new banner text, embedded in the binary.
pub const BANNER_TEXT_PNG: &[u8] = include_bytes!("../assets/final-rewrite-text.png");

/// The owner's art, embedded in the binary.
pub const ART_PNG: &[u8] = include_bytes!("../assets/title-art-sunset-crab.png");

/// Title image 4 (the coloured Sora and Roxas), as its 1024x1024 HD
/// replacement.
pub const ART_IMAGE: usize = 4;

/// Puts the owner's art in place of the picture. False (and no change) for
/// any other image size.
pub fn sunset_crab_art(t: &mut Texture) -> Result<bool, image::ImageError> {
    if t.size != LOGO_SIZE || t.rgba.len() != 1024 * 1024 * 4 {
        return Ok(false);
    }
    let art = image::load_from_memory_with_format(ART_PNG, image::ImageFormat::Png)?.to_rgba8();
    if [art.width(), art.height()] != LOGO_SIZE {
        return Ok(false);
    }
    t.rgba = art.into_raw();
    Ok(true)
}

/// Title image 7 (the logo parts), as its 1024x1024 HD replacement.
pub const LOGO_IMAGE: usize = 7;
const LOGO_SIZE: [u32; 2] = [1024, 1024];
/// The banner's rows and the columns cleared and rebuilt (the Disney and
/// Square Enix logos to the right are left alone).
const BAND_ROWS: std::ops::Range<usize> = 0..56;
const BAND_COLS: std::ops::Range<usize> = 64..560;
/// Columns of the banner parts in the replacement image: the left line
/// (taper at 70), left ornament, old text, right ornament, right line.
const LEFT_LINE: [usize; 2] = [70, 160];
const LEFT_ORNAMENT: [usize; 2] = [160, 207];
const RIGHT_ORNAMENT: [usize; 2] = [419, 467];
const RIGHT_LINE: [usize; 2] = [467, 555];
/// Where the text image's top row goes, and the banner's centre column.
const TEXT_TOP: usize = 12;
const CENTRE: usize = 313;
/// The last column of the left ornament's point and the first of the right
/// one's (alpha drawn), and the empty columns kept between them and the
/// letters.
const LEFT_TIP: usize = 204;
const RIGHT_TIP: usize = 420;
const PAD: usize = 3;
/// Text columns whose strongest alpha is below this are stray pixels of the
/// font rendering, not letters.
const LETTER_ALPHA: u8 = 32;

/// Rewrites the banner in place. False (and no change) for any other image
/// size.
pub fn final_rewrite_banner(t: &mut Texture) -> Result<bool, image::ImageError> {
    let text =
        image::load_from_memory_with_format(BANNER_TEXT_PNG, image::ImageFormat::Png)?.to_rgba8();
    // The ornaments hug the letters, not the picture's empty margins.
    let text = trim_columns(&text);
    Ok(compose_banner(
        t,
        text.as_raw(),
        [text.width(), text.height()],
    ))
}

/// The text picture cut to its columns that hold any letter.
fn trim_columns(text: &image::RgbaImage) -> image::RgbaImage {
    let used = |x: u32| (0..text.height()).any(|y| text.get_pixel(x, y)[3] >= LETTER_ALPHA);
    let (Some(first), Some(last)) = (
        (0..text.width()).find(|&x| used(x)),
        (0..text.width()).rev().find(|&x| used(x)),
    ) else {
        return text.clone();
    };
    image::imageops::crop_imm(text, first, 0, last - first + 1, text.height()).to_image()
}

fn compose_banner(t: &mut Texture, text: &[u8], text_size: [u32; 2]) -> bool {
    let [tw, th] = text_size.map(|v| v as usize);
    // Each ornament moves (inward or outward) so its point stops `PAD`
    // empty columns from the letters; its line stretches or squeezes to
    // keep its outer end.
    let left = CENTRE - tw / 2;
    let right = left + tw;
    let Some(left_move) = (left as isize - PAD as isize - 1).checked_sub(LEFT_TIP as isize) else {
        return false;
    };
    let right_move = RIGHT_TIP as isize - (right + PAD) as isize;
    let fits = |line: [usize; 2], moved: isize| {
        let len = line[1] as isize - line[0] as isize + moved;
        len > 8
    };
    if t.size != LOGO_SIZE
        || t.rgba.len() != 1024 * 1024 * 4
        || !fits(LEFT_LINE, left_move)
        || !fits(RIGHT_LINE, right_move)
        || TEXT_TOP + th > BAND_ROWS.end
        || LEFT_ORNAMENT[1] as isize + left_move > left as isize
        || RIGHT_ORNAMENT[0] as isize - right_move < right as isize
    {
        return false;
    }
    let width = LOGO_SIZE[0] as usize;
    let src = t.rgba.clone();
    let at = |x: usize, y: usize| (y * width + x) * 4;
    let copy_column = |from: usize, to: usize, rgba: &mut [u8]| {
        for y in BAND_ROWS {
            rgba[at(to, y)..at(to, y) + 4].copy_from_slice(&src[at(from, y)..at(from, y) + 4]);
        }
    };
    for y in BAND_ROWS {
        t.rgba[at(BAND_COLS.start, y)..at(BAND_COLS.end, y)].fill(0);
    }
    // Lines: stretched or squeezed to their new inner ends (nearest column),
    // keeping their outer ends.
    let [l0, l1] = LEFT_LINE;
    let l_end = (l1 as isize + left_move) as usize;
    for x in l0..l_end {
        copy_column(l0 + (x - l0) * (l1 - l0) / (l_end - l0), x, &mut t.rgba);
    }
    let [r0, r1] = RIGHT_LINE;
    let r_start = (r0 as isize - right_move) as usize;
    for x in r_start..r1 {
        copy_column(
            r0 + (x - r_start) * (r1 - r0) / (r1 - r_start),
            x,
            &mut t.rgba,
        );
    }
    for x in LEFT_ORNAMENT[0]..LEFT_ORNAMENT[1] {
        copy_column(x, (x as isize + left_move) as usize, &mut t.rgba);
    }
    for x in RIGHT_ORNAMENT[0]..RIGHT_ORNAMENT[1] {
        copy_column(x, (x as isize - right_move) as usize, &mut t.rgba);
    }
    // The text over the cleared middle.
    for y in 0..th {
        for x in 0..tw {
            let s = (y * tw + x) * 4;
            if text[s + 3] != 0 {
                let d = at(left + x, TEXT_TOP + y);
                t.rgba[d..d + 4].copy_from_slice(&text[s..s + 4]);
            }
        }
    }
    true
}
