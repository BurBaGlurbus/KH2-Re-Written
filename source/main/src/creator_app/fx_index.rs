//! Every effect of the installed game, sorted by how it looks
//! (docs/creator-kit.md, "Ability Builder"). The game gives its effects no
//! names or kinds: an effect is a numbered part of an effect file (an
//! object's `obj/NAME.a.us`, a spell's `magic/NAME.mag`). So each part is
//! run for a moment on the game's own effect player, without drawing it,
//! and what it would have drawn decides its group: the colour of its
//! sprites (red and orange are Fire, yellow Thunder, green Wind, cyan Ice,
//! pale blue Ice, deep blue Magic, purple Dark), plain white light (Light, or
//! Sparks when an emitter throws it), grey that is blended rather than
//! added (Smoke), the kind of its programs (a lightning program is Thunder,
//! a tail, ribbon or swing trail is Trails) and plain model shapes
//! (Shapes). A spell's own file takes its spell's group. The result is kept beside
//! the Studio's settings (`fx-index.json`) and read back the next time; it
//! holds file names and numbers only. Nothing of it is in the repository.
//! [rewrite design: a sorting aid, not a game rule]
use ::effect::{Instance, Rng, math::Mat};
use data::object_effect::{Dpd, Pax};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

/// Raised when the sorting changes, so an older file is made again.
const VERSION: u32 = 3;
const FILE: &str = "fx-index.json";
/// Ticks each part is run for, and for at most when nothing shows by then
/// (a part may wait before it starts).
const TICKS: usize = 48;
const LONGEST: usize = 150;
/// The looks, in the order the library lists them.
pub const LOOKS: [&str; 13] = [
    "Fire",
    "Ice",
    "Thunder",
    "Wind",
    "Light",
    "Dark",
    "Magic",
    "Sparks",
    "Smoke",
    "Trails",
    "Shapes",
    "Unseen",
    "Other effects",
];

/// One effect: a part of an effect file and how it looks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fx {
    pub file: String,
    /// Its place among the file's parts.
    pub part: u16,
    /// A place in `LOOKS`.
    pub look: u8,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    version: u32,
    /// How many files were looked for (another count: made again).
    wanted: usize,
    list: Vec<Fx>,
}

/// The index as it is being made.
pub struct Index {
    pub list: Mutex<Arc<Vec<Fx>>>,
    pub files: AtomicUsize,
    pub files_done: AtomicUsize,
    pub done: AtomicBool,
}

static INDEX: OnceLock<Arc<Index>> = OnceLock::new();

/// The index, once asked for.
pub fn get() -> Option<&'static Arc<Index>> {
    INDEX.get()
}

/// The effects sorted so far.
pub fn list() -> Arc<Vec<Fx>> {
    get()
        .and_then(|i| i.list.lock().ok().map(|l| l.clone()))
        .unwrap_or_default()
}

/// How far the sorting is: files done and files in all (none: not asked,
/// or done).
pub fn working() -> Option<(usize, usize)> {
    let i = get()?;
    (!i.done.load(Relaxed)).then(|| (i.files_done.load(Relaxed), i.files.load(Relaxed)))
}

/// Starts the sorting once, in the background: the kept file when it fits
/// the game's files, else every file read and each part run.
pub fn ask(state_dir: &Path, files: Vec<String>) {
    if INDEX.get().is_some() || files.is_empty() {
        return;
    }
    let index = Arc::new(Index {
        list: Mutex::new(Arc::new(Vec::new())),
        files: AtomicUsize::new(files.len()),
        files_done: AtomicUsize::new(0),
        done: AtomicBool::new(false),
    });
    if INDEX.set(index.clone()).is_err() {
        return;
    }
    let kept: PathBuf = state_dir.join(FILE);
    let _ = std::thread::Builder::new()
        .name("mythril studio effects".into())
        .spawn(move || {
            let read: Option<Kept> = std::fs::read(&kept)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok());
            if let Some(k) = read.filter(|k| k.version == VERSION && k.wanted == files.len()) {
                if let Ok(mut l) = index.list.lock() {
                    *l = Arc::new(k.list);
                }
                index.files_done.store(files.len(), Relaxed);
                index.done.store(true, Relaxed);
                return;
            }
            let wanted = files.len();
            let list = sort_all(&index, files);
            let out = Kept {
                version: VERSION,
                wanted,
                list,
            };
            if let Ok(bytes) = serde_json::to_vec(&out) {
                let _ = std::fs::write(&kept, bytes);
            }
            index.done.store(true, Relaxed);
        });
}

/// Every file, a few at a time on threads of their own; the list grows as
/// they finish and ends in the files' order.
fn sort_all(index: &Arc<Index>, files: Vec<String>) -> Vec<Fx> {
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get().saturating_sub(2))
        .clamp(1, 6);
    let next = Arc::new(AtomicUsize::new(0));
    let files = Arc::new(files);
    let found: Arc<Mutex<Vec<Sorted>>> = Arc::new(Mutex::new(Vec::new()));
    let workers: Vec<_> = (0..threads)
        .map(|_| {
            let (next, files, found, index) =
                (next.clone(), files.clone(), found.clone(), index.clone());
            std::thread::spawn(move || {
                let Ok(game) = creator::game::Game::find() else {
                    return;
                };
                loop {
                    let at = next.fetch_add(1, Relaxed);
                    let Some(file) = files.get(at) else { break };
                    let sorted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        sort_file(&game, file)
                    }))
                    .unwrap_or_default();
                    if let Ok(mut all) = found.lock() {
                        if !sorted.is_empty() {
                            all.push((at, sorted));
                        }
                        // The library shows what is sorted so far, now and
                        // then.
                        let done = index.files_done.fetch_add(1, Relaxed) + 1;
                        if done % 40 == 0
                            && let Ok(mut l) = index.list.lock()
                        {
                            *l = Arc::new(in_order(&all));
                        }
                    }
                }
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
    let list = found.lock().map(|all| in_order(&all)).unwrap_or_default();
    if let Ok(mut l) = index.list.lock() {
        *l = Arc::new(list.clone());
    }
    list
}

/// A file's place among the files, and its sorted parts.
type Sorted = (usize, Vec<Fx>);

fn in_order(found: &[Sorted]) -> Vec<Fx> {
    let mut by_file: Vec<&Sorted> = found.iter().collect();
    by_file.sort_by_key(|f| f.0);
    by_file.into_iter().flat_map(|f| f.1.clone()).collect()
}

/// An effect file's container without the remaster's pictures (the looks
/// come from what the parts draw, not from their pictures' detail).
fn read_plain(game: &creator::game::Game, file: &str) -> Option<Pax> {
    let bytes = game.read(file).ok()?;
    let table = data::bar::read_bar(&bytes).ok()?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 18 && e.size > 0)?;
    let at = e.offset as usize;
    data::object_effect::read_pax(bytes.get(at..at + e.size as usize)?).ok()
}

fn sort_file(game: &creator::game::Game, file: &str) -> Vec<Fx> {
    let Some(pax) = read_plain(game, file) else {
        return Vec::new();
    };
    let place = |name: &str| LOOKS.iter().position(|l| *l == name).unwrap_or(0) as u8;
    // A spell's own file is its spell's look.
    let stem = file.rsplit('/').next().unwrap_or(file).to_ascii_lowercase();
    let spell = [
        ("fire", "Fire"),
        ("blizzard", "Ice"),
        ("thunder", "Thunder"),
        ("cure", "Light"),
        ("reflect", "Light"),
        ("magnet", "Magic"),
    ]
    .into_iter()
    .find(|(name, _)| file.starts_with("magic/") && stem.starts_with(name))
    .map(|(_, look)| place(look));
    let mut means: HashMap<(usize, usize), [f32; 3]> = HashMap::new();
    (0..pax.elements.len())
        .map(|part| Fx {
            file: file.to_owned(),
            part: part as u16,
            look: spell.unwrap_or_else(|| place(look_of(&pax, part, &mut means))),
        })
        .collect()
}

/// A picture's colour: the mean of what is not see-through.
fn mean(dpd: &Dpd, texture: usize) -> [f32; 3] {
    let Some(t) = dpd.textures.get(texture) else {
        return [1.; 3];
    };
    let (mut sum, mut weight) = ([0f64; 3], 0f64);
    for px in t.rgba.as_chunks::<4>().0 {
        let a = f64::from(px[3]) / 255.;
        if a < 0.06 {
            continue;
        }
        for c in 0..3 {
            sum[c] += f64::from(px[c]) / 255. * a;
        }
        weight += a;
    }
    if weight <= 0. {
        return [1.; 3];
    }
    [0, 1, 2].map(|c| (sum[c] / weight) as f32)
}

/// What a part drew over its first ticks.
#[derive(Default)]
struct Seen {
    rgb: [f64; 3],
    weight: f64,
    added: f64,
    quads: usize,
    area: f64,
    ribbons: f64,
    models: usize,
    /// The colour of the models drawn, and how much of it.
    model_rgb: [f64; 3],
    model_weight: f64,
    /// The part runs a lightning program, a trail, an emitter.
    lightning: bool,
    trail: bool,
    emitter: bool,
}

fn look_of(pax: &Pax, part: usize, means: &mut HashMap<(usize, usize), [f32; 3]>) -> &'static str {
    let Some(element) = pax.elements.get(part) else {
        return "Other effects";
    };
    let Some(dpx) = pax.effect(element.effect_number) else {
        return "Other effects";
    };
    let Some(dpd) = pax.dpds.get(dpx.dpd).cloned() else {
        return "Other effects";
    };
    let world: Mat =
        ::effect::instance_matrix(element.translation, element.rotation, element.scale);
    let Some(mut instance) = Instance::new(dpd.clone(), dpx.pdata, world, 0.) else {
        return "Other effects";
    };
    let view = crate::world_map::effects::view([0., -80., -600.], [0., -60., 0.]);
    let mut rng = Rng::default();
    let mut seen = Seen::default();
    for program in dpd
        .pdata
        .get(dpx.pdata)
        .into_iter()
        .flat_map(|d| &d.entries)
        .flat_map(|e| &e.programs)
    {
        match ::effect::family(program.kind) {
            Some(::effect::Family::Lightning) => seen.lightning = true,
            Some(::effect::Family::Trail) => seen.trail = true,
            Some(::effect::Family::Emitter) => seen.emitter = true,
            None => {}
        }
    }
    for tick in 0..LONGEST {
        if tick >= TICKS && (seen.weight > 0. || seen.models > 0) {
            break;
        }
        let quads = instance.frame(&view, &mut rng);
        for q in &quads {
            let c = q.corners.map(bevy::math::Vec3::from_array);
            let area = f64::from((c[1] - c[0]).cross(c[2] - c[0]).length())
                .max(f64::from((c[2] - c[0]).cross(c[3] - c[0]).length()));
            let alpha = f64::from(q.colour[3].clamp(0., 1.));
            let w = alpha * area.sqrt().max(0.05);
            if w <= 0. {
                continue;
            }
            let texture = dpd.textures.iter().position(|t| t.dbp == q.tbp);
            let tint = match texture {
                Some(t) => *means.entry((dpx.dpd, t)).or_insert_with(|| mean(&dpd, t)),
                None => [1.; 3],
            };
            for (i, tint) in tint.iter().enumerate() {
                seen.rgb[i] += f64::from(q.colour[i].clamp(0., 1.6) * tint) * w;
            }
            seen.weight += w;
            if q.blend == 0x48 {
                seen.added += w;
            }
            seen.quads += 1;
            seen.area += area;
        }
        for t in &instance.triangles {
            let alpha = t.colours.iter().map(|c| f64::from(c[3])).sum::<f64>() / 3. / 128.;
            let c = t.corners.map(bevy::math::Vec3::from_array);
            let area = f64::from((c[1] - c[0]).cross(c[2] - c[0]).length());
            let w = alpha.clamp(0., 1.) * area.sqrt().max(0.05);
            for i in 0..3 {
                let v = t.colours.iter().map(|c| f64::from(c[i])).sum::<f64>() / 3. / 128.;
                seen.rgb[i] += v.min(1.6) * w;
            }
            seen.weight += w;
            seen.ribbons += w;
        }
        for m in &instance.model_draws {
            let w = f64::from(m.rgba[3]) / 128.;
            for (sum, v) in seen.model_rgb.iter_mut().zip(m.rgba) {
                *sum += f64::from(v) / 128. * w;
            }
            seen.model_weight += w;
        }
        seen.models += instance.model_draws.len();
        if instance.finished() {
            break;
        }
    }
    named(&seen)
}

/// The look's name from what was seen.
fn named(s: &Seen) -> &'static str {
    if s.lightning {
        return "Thunder";
    }
    if s.trail || (s.weight > 1e-6 && s.ribbons > s.weight * 0.6) {
        return "Trails";
    }
    // Models alone: their own colour, or plain shapes.
    let models_only = s.weight <= 1e-6;
    if models_only && s.model_weight <= 1e-6 {
        return if s.models > 0 { "Shapes" } else { "Unseen" };
    }
    let (rgb, weight) = if models_only {
        (s.model_rgb, s.model_weight)
    } else {
        (s.rgb, s.weight)
    };
    let [r, g, b] = rgb.map(|v| (v / weight) as f32);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let saturation = if max <= 0. { 0. } else { (max - min) / max };
    if saturation < 0.2 {
        if models_only {
            return "Shapes";
        }
        // No colour of its own: light when it is added to the picture, else
        // smoke; what an emitter throws, or small sprites, are sparks.
        if s.added < s.weight * 0.5 {
            return if max < 0.25 { "Dark" } else { "Smoke" };
        }
        let each = s.area / s.quads.max(1) as f64;
        return if s.emitter || each < 60. {
            "Sparks"
        } else {
            "Light"
        };
    }
    let d = (max - min).max(1e-6);
    let hue = if max == r {
        60. * ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        60. * ((b - r) / d + 2.)
    } else {
        60. * ((r - g) / d + 4.)
    };
    match hue {
        h if !(48. ..345.).contains(&h) => "Fire",
        h if h < 72. => "Thunder",
        h if h < 165. => "Wind",
        h if h < 200. => "Ice",
        // (Pale blue is ice, deep blue magic.)
        h if h < 255. && saturation < 0.6 => "Ice",
        h if h < 255. => "Magic",
        _ => "Dark",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What was seen decides the look: colour by its hue, white by how it
    /// is blended and how big its sprites are, ribbons and shapes by what
    /// drew them, and nothing at all as Unseen.
    #[test]
    fn a_look_follows_what_was_seen() {
        let seen = |rgb: [f64; 3], added: f64, each: f64| Seen {
            rgb,
            weight: 1.,
            added,
            quads: 10,
            area: each * 10.,
            ..Seen::default()
        };
        assert_eq!(named(&seen([1., 0.4, 0.1], 1., 500.)), "Fire");
        assert_eq!(named(&seen([1., 0.9, 0.2], 1., 500.)), "Thunder");
        assert_eq!(named(&seen([0.3, 1., 0.4], 1., 500.)), "Wind");
        assert_eq!(named(&seen([0.3, 0.9, 1.], 1., 500.)), "Ice");
        assert_eq!(named(&seen([0.2, 0.3, 1.], 1., 500.)), "Magic");
        assert_eq!(named(&seen([0.6, 0.7, 1.], 1., 500.)), "Ice");
        assert_eq!(named(&seen([0.7, 0.2, 1.], 1., 500.)), "Dark");
        assert_eq!(named(&seen([1., 1., 1.], 1., 500.)), "Light");
        assert_eq!(named(&seen([1., 1., 1.], 1., 20.)), "Sparks");
        assert_eq!(named(&seen([0.6, 0.6, 0.6], 0., 500.)), "Smoke");
        assert_eq!(named(&seen([0.1, 0.1, 0.1], 0., 500.)), "Dark");
        let ribbon = Seen {
            ribbons: 0.9,
            ..seen([1., 1., 1.], 1., 500.)
        };
        assert_eq!(named(&ribbon), "Trails");
        let shape = Seen {
            models: 3,
            ..Seen::default()
        };
        assert_eq!(named(&shape), "Shapes");
        let ring = Seen {
            models: 3,
            model_rgb: [1., 0.3, 0.1],
            model_weight: 1.,
            ..Seen::default()
        };
        assert_eq!(named(&ring), "Fire");
        let bolt = Seen {
            lightning: true,
            ..seen([1., 1., 1.], 1., 500.)
        };
        assert_eq!(named(&bolt), "Thunder");
        let thrown = Seen {
            emitter: true,
            ..seen([1., 1., 1.], 1., 500.)
        };
        assert_eq!(named(&thrown), "Sparks");
        assert_eq!(named(&Seen::default()), "Unseen");
        assert!(LOOKS.contains(&"Other effects"));
    }
}
