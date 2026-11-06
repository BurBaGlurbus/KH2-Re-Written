//! `KH2RW_HUD_COMPARE=<dir>`: the HUD's software canvas (`gauge::Canvas`,
//! how the HUD was drawn before T420) beside the GPU canvas, for checking
//! that they draw the same picture. From the 120th HUD frame, every 30th, up
//! to 20 frames: the software canvas draws the frame's draws into
//! `cpu-NNN.rgba` and the GPU canvas image of the same frame is read back
//! into `gpu-NNN.rgba` (straight-alpha RGBA rows, `size.txt` holds the width
//! and height).
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use std::path::PathBuf;
use visual::gauge::{Canvas, Draw, Texture};

const FIRST: u32 = 120;
const EVERY: u32 = 30;
const COUNT: u32 = 20;

pub struct HudCompare {
    dir: PathBuf,
    canvas: Canvas,
    frames: u32,
    saved: u32,
}

impl HudCompare {
    pub fn from_env(scale: f32) -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("KH2RW_HUD_COMPARE")?);
        std::fs::create_dir_all(&dir).ok()?;
        let canvas = Canvas::new(scale);
        std::fs::write(
            dir.join("size.txt"),
            format!("{} {}\n", canvas.width, canvas.height),
        )
        .ok()?;
        info!("HUD compare: writing to {}", dir.display());
        Some(Self {
            dir,
            canvas,
            frames: 0,
            saved: 0,
        })
    }

    pub fn frame(
        &mut self,
        draws: &[Draw],
        textures: &[Texture],
        image: &Handle<Image>,
        commands: &mut Commands,
    ) {
        self.frames += 1;
        if self.frames < FIRST
            || !(self.frames - FIRST).is_multiple_of(EVERY)
            || self.saved >= COUNT
        {
            return;
        }
        let n = self.saved;
        self.saved += 1;
        self.canvas.render(draws, textures);
        let _ = std::fs::write(self.dir.join(format!("cpu-{n:03}.rgba")), &self.canvas.rgba);
        let (w, h) = (self.canvas.width, self.canvas.height);
        let path = self.dir.join(format!("gpu-{n:03}.rgba"));
        commands.spawn(Readback::texture(image.clone())).observe(
            move |done: On<ReadbackComplete>, mut commands: Commands| {
                commands.entity(done.entity).despawn();
                // A readback runs each frame until its entity goes: the
                // first is this frame's.
                let Ok(mut file) = std::fs::File::create_new(&path) else {
                    return;
                };
                let row = (w * 4).div_ceil(256) * 256;
                let mut out = Vec::with_capacity(w * h * 4);
                for y in 0..h {
                    if let Some(bytes) = done.data.get(y * row..y * row + w * 4) {
                        out.extend_from_slice(bytes);
                    }
                }
                let _ = std::io::Write::write_all(&mut file, &out);
            },
        );
    }
}
