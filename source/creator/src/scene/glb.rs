//! A made scene's actor or prop whose model is a `.glb` of the mod's own
//! (a Birth by Sleep character opened from its cutscene, a model made in a
//! 3D program): drawn from its own parts, posed by its own skeleton with
//! its own clips, as the Studio's preview plays a model's own clip. Both
//! the Studio's stage and the game's made-scene player pose it here, so it
//! looks the same in both. [rewrite design: the original reads only its
//! own model format]
//!
//! A clip of the actor is named in the track's clip as an imported
//! animation of the actor's own file (`{"imported": <the .glb>, "clip":
//! <name>}`). Ticks are 60 a second; places in game units (the file's
//! metres times `import::UNITS_PER_METRE`).
use crate::import::Imported;
use crate::look::{self, Bind};
use data::clip_import::{IDENTITY, Matrix, mul};

pub struct GlbActor {
    pub model: Imported,
    bind: Bind,
    rest: Vec<Matrix>,
    /// Each clip's name and each frame's node matrices (model space).
    clips: Vec<(String, Vec<Vec<Matrix>>)>,
}

/// Whether a track's model is a `.glb` (or `.gltf`) of the mod's.
pub fn is_glb(model: &str) -> bool {
    let l = model.to_ascii_lowercase();
    l.ends_with(".glb") || l.ends_with(".gltf")
}

impl GlbActor {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self::of(crate::import::read_gltf(bytes)?))
    }

    pub fn of(model: Imported) -> Self {
        let rest = look::node_worlds(&model);
        let by_hand: Vec<(String, usize)> = model
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.name.clone(), i))
            .collect();
        let bind = look::bind(&model, &rest, &by_hand);
        let clips = (0..model.clips.len())
            .filter_map(|i| {
                let clip = crate::import::clip(&model, i).ok()?;
                let frames = clip
                    .frames
                    .iter()
                    .map(|frame| {
                        let mut worlds: Vec<Matrix> = Vec::with_capacity(frame.len());
                        for (j, local) in frame.iter().enumerate() {
                            let world = match clip.joints.get(j).and_then(|x| x.1) {
                                Some(p) if p < j => data::clip_import::mul(&worlds[p], local),
                                _ => *local,
                            };
                            worlds.push(world);
                        }
                        worlds
                    })
                    .collect();
                Some((clip.name, frames))
            })
            .collect();
        Self {
            model,
            bind,
            rest,
            clips,
        }
    }

    /// The clip named (the first when none is).
    pub fn clip(&self, name: Option<&str>) -> Option<usize> {
        match name {
            Some(n) => self.clips.iter().position(|c| c.0 == n),
            None => (!self.clips.is_empty()).then_some(0),
        }
    }

    /// A clip's length in ticks.
    pub fn length(&self, clip: usize) -> Option<f32> {
        self.clips
            .get(clip)
            .map(|c| c.1.len().saturating_sub(1).max(1) as f32)
    }

    /// The nodes' matrices of `clip` at `tick` (held at its ends).
    fn at(&self, clip: usize, tick: f32) -> Option<&Vec<Matrix>> {
        let frames = &self.clips.get(clip)?.1;
        let last = frames.len().checked_sub(1)?;
        frames.get((tick.max(0.).round() as usize).min(last))
    }

    /// Its nodes at rest (model space).
    pub fn rest(&self) -> &[Matrix] {
        &self.rest
    }

    /// Its nodes under `layers` (clip, tick, weight; each mixed over the
    /// ones before it), its rest pose with none.
    pub fn bones(&self, layers: &[(usize, f32, f32)]) -> Vec<Matrix> {
        let mut out: Option<Vec<Matrix>> = None;
        for &(clip, tick, weight) in layers {
            let Some(here) = self.at(clip, tick) else {
                continue;
            };
            out = Some(match out {
                Some(under) if weight < 0.999 => under
                    .iter()
                    .zip(here)
                    .map(|(a, b)| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * weight))
                    .collect(),
                _ => here.clone(),
            });
        }
        out.unwrap_or_else(|| self.rest.clone())
    }

    /// Each part's vertices (game units) with its nodes at `bones`.
    pub fn posed(&self, bones: &[Matrix]) -> Vec<Vec<[f32; 3]>> {
        if self.model.joints.is_empty() {
            let unit = crate::import::UNITS_PER_METRE;
            return self
                .model
                .parts
                .iter()
                .map(|p| p.positions.iter().map(|v| v.map(|x| x * unit)).collect())
                .collect();
        }
        look::pose(&self.model, &self.bind, bones)
    }

    /// The node named (a bone to hold a prop in), by its name.
    pub fn node(&self, name: &str) -> Option<usize> {
        self.model.nodes.iter().position(|n| n.name == name)
    }

    /// `bones` with node `node` (a neck) and every node it carries turned
    /// about the node's place, by `w` (0 to 1) of a turn of `down` degrees
    /// about the model's side axis then `left` about its up axis (the model
    /// faces +Z): a look clip's `turn` (`scene::look::Target::Turn`).
    pub fn turn(&self, bones: &mut [Matrix], node: usize, down: f32, left: f32, w: f32) {
        let n = self.model.nodes.len().min(bones.len());
        if w <= 0. || node >= n {
            return;
        }
        let mut carried = vec![false; n];
        carried[node] = true;
        loop {
            let mut more = false;
            for j in 0..n {
                if !carried[j]
                    && self.model.nodes[j]
                        .parent
                        .is_some_and(|p| p < n && carried[p])
                {
                    carried[j] = true;
                    more = true;
                }
            }
            if !more {
                break;
            }
        }
        let (sy, cy) = (left * w).to_radians().sin_cos();
        let (sx, cx) = (down * w).to_radians().sin_cos();
        let up: Matrix = [
            cy, 0., -sy, 0., 0., 1., 0., 0., sy, 0., cy, 0., 0., 0., 0., 1.,
        ];
        let side: Matrix = [
            1., 0., 0., 0., 0., cx, sx, 0., 0., -sx, cx, 0., 0., 0., 0., 1.,
        ];
        let at = [bones[node][12], bones[node][13], bones[node][14]];
        let mut to = IDENTITY;
        let mut back = IDENTITY;
        for i in 0..3 {
            to[12 + i] = at[i];
            back[12 + i] = -at[i];
        }
        let r = mul(&to, &mul(&mul(&up, &side), &back));
        for j in 0..n {
            if carried[j] {
                bones[j] = mul(&r, &bones[j]);
            }
        }
    }
}

/// The identity matrix, for a node that is not there.
pub const NONE: Matrix = IDENTITY;
