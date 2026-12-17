//! A made scene's pictures over its screen (`creator::scene::moving`): a
//! Screen track's `"what": "picture"` clips, each a `.gif` or `.png` of the
//! mod. They are read whole when the scene is prepared; while a clip shows,
//! its picture of the moment is one sheet of the 2D frame (a new upload
//! takes the slot when the picture changes), drawn over the bars and the
//! fade and under the subtitles, as the Studio's Camera view and its video
//! export draw it. [rewrite design: the original has no made scenes]
use bevy::prelude::*;
use creator::scene::moving::{self, Moving};
use data::sprite_sequence::Quad;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use visual::overlay::Ui2dFrame;

#[derive(Resource, Default)]
pub struct Pictures {
    /// The files read, by their path and whether black is see-through.
    files: HashMap<(String, bool), Arc<Moving>>,
    /// A clip's sheet slot and the picture it holds now.
    slots: HashMap<(usize, usize), (usize, usize)>,
}

/// Reads every picture the scene names. One that cannot be read is said
/// and left out (the scene plays without it).
pub fn read(made: &crate::mods::scenes::Scene, doc: &Value) -> Pictures {
    let mut files = HashMap::new();
    for (file, black) in moving::files(doc) {
        let got = made.read_file(&file).and_then(|bytes| {
            if moving::is_gif(&bytes) {
                moving::read(&bytes, black)
            } else {
                image::load_from_memory(&bytes)
                    .map(|i| {
                        let i = i.to_rgba8();
                        Moving::still([i.width(), i.height()], i.as_raw(), black)
                    })
                    .map_err(|e| e.to_string())
            }
        });
        match got {
            Ok(m) => {
                files.insert((file, black), Arc::new(m));
            }
            Err(e) => eprintln!("{file}: {e}"),
        }
    }
    Pictures {
        files,
        slots: HashMap::new(),
    }
}

impl Pictures {
    pub fn count(&self) -> usize {
        self.files.len()
    }

    /// Draws the clips showing at the scene's frame `at`, on a screen
    /// `height` high whose 16:9 picture spans x 0 to 512.
    pub fn draw(
        &mut self,
        doc: &Value,
        at: f32,
        frame: &mut Ui2dFrame,
        images: &mut Assets<Image>,
        height: f32,
    ) {
        for s in moving::at(doc, at) {
            let Some(m) = self.files.get(&(s.file.clone(), s.black)).cloned() else {
                continue;
            };
            let n = m.index_at(s.seconds, s.repeat);
            let Some(f) = m.frames.get(n).filter(|f| f.rect[2] > 0 && s.alpha > 0.) else {
                continue;
            };
            let size = [f.rect[2], f.rect[3]];
            let slot = match self.slots.get(&s.clip).copied() {
                Some((slot, shown)) if shown == n => slot,
                Some((slot, _)) => {
                    frame.add_sheet(images, f.rgba.clone(), size, 1.);
                    let sheet = frame.sheets.pop().expect("the sheet just added");
                    let previous = frame.sheets[slot].image.id();
                    frame.rebind(slot, sheet);
                    images.remove(previous);
                    slot
                }
                None => frame.add_sheet(images, f.rgba.clone(), size, 1.),
            };
            self.slots.insert(s.clip, (slot, n));
            let [x, y, w, h] = moving::place(&s, m.size, f, [512., height]);
            frame.draws.push((
                slot,
                vec![Quad {
                    corners: [[x, y], [x + w, y], [x, y + h], [x + w, y + h]],
                    uv: [0, 0, size[0] as i32, size[1] as i32],
                    colors: [[1., 1., 1., s.alpha]; 4],
                    blend: 0,
                }],
            ));
        }
    }
}
