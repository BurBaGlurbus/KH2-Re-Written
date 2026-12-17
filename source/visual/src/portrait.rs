//! A HUD face sheet made from a model's bust (`data::model_portrait`), for a
//! character the game gives no face sheet (Kairi in the party mode)
//! [rewrite design]: laid into another face sheet's shapes so its
//! animations (the hit flash, the low-HP look) play on it.
use data::model_portrait::Picture;
use data::sprite_sequence::{Sprite, SpritePart};

pub use data::model_portrait::bust;

/// `face`'s shapes with `picture` in each: every sprite group its
/// animations draw becomes one part, the size of all its parts together,
/// showing the whole picture (the sheet's own animations, its flashes and
/// moves, play on it as on the face it replaces).
pub fn in_face_shapes(face: &crate::hud::Sheet, picture: Picture) -> crate::hud::Sheet {
    let mut sequence = face.sequence.clone();
    let [pw, ph] = picture.size;
    let sprite = sequence.sprites.len();
    // White corners (0x80 is 1.0): the picture as it is.
    sequence.sprites.push(Sprite {
        uv: [0, 0, pw as i32, ph as i32],
        scroll: [0.; 2],
        colors: [0x8080_8080; 4],
    });
    let mut made: Vec<(usize, usize)> = Vec::new();
    for animation in 0..sequence.animations.len() {
        let group = sequence.animations[animation].sprite_group;
        let into = match made.iter().find(|(from, _)| *from == group) {
            Some(&(_, into)) => into,
            None => {
                let Some(range) = sequence.sprite_groups.get(group).cloned() else {
                    continue;
                };
                let parts = &sequence.parts[range];
                if parts.is_empty() {
                    continue;
                }
                let mut rect = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
                for p in parts {
                    rect[0] = rect[0].min(p.rect[0].min(p.rect[2]));
                    rect[1] = rect[1].min(p.rect[1].min(p.rect[3]));
                    rect[2] = rect[2].max(p.rect[0].max(p.rect[2]));
                    rect[3] = rect[3].max(p.rect[1].max(p.rect[3]));
                }
                let start = sequence.parts.len();
                sequence.parts.push(SpritePart { rect, sprite });
                sequence.sprite_groups.push(start..start + 1);
                let into = sequence.sprite_groups.len() - 1;
                made.push((group, into));
                into
            }
        };
        sequence.animations[animation].sprite_group = into;
    }
    crate::hud::Sheet {
        sequence,
        texture_rgba: picture.rgba,
        texture_size: picture.size,
        texel_scale: 1,
    }
}

/// The width-to-height of the shapes `face`'s first group draws (to make
/// a picture that fills them).
pub fn face_aspect(face: &crate::hud::Sheet, group: usize) -> f32 {
    let s = &face.sequence;
    let mut rect = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    let animations = s
        .groups
        .get(group)
        .map(|g| g.animations.clone())
        .unwrap_or(0..0);
    for a in &s.animations[animations] {
        for p in s
            .sprite_groups
            .get(a.sprite_group)
            .map_or(&[][..], |r| &s.parts[r.clone()])
        {
            rect[0] = rect[0].min(p.rect[0].min(p.rect[2]));
            rect[1] = rect[1].min(p.rect[1].min(p.rect[3]));
            rect[2] = rect[2].max(p.rect[0].max(p.rect[2]));
            rect[3] = rect[3].max(p.rect[1].max(p.rect[3]));
        }
    }
    if rect[2] > rect[0] && rect[3] > rect[1] {
        (rect[2] - rect[0]) as f32 / (rect[3] - rect[1]) as f32
    } else {
        1.
    }
}
