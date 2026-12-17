//! Texture animation on a user's own model (Mythril Studio's docs/creator-kit.md,
//! "Texture animation"): a look's or a Keyblade's recipe block names patches
//! of frame pictures over its pictures (blinking eyes, a talking mouth) and
//! UV scrolls; they become each picture's texture footer
//! (`data::texture_footer`, TEXA and UVSC chunks), carried in the model's
//! glTF as `extras.kh2_texture_footers` and read back by `import::read_gltf`.
//!
//! ```json
//! "texture_animation": [ { "picture": 0, "rect": [192, 160, 64, 64],
//!     "frames": ["models/eyes_half.png", "models/eyes_shut.png"],
//!     "play": "blink", "ticks": 4, "wait": [120, 300], "asked": [] } ],
//! "uv_scroll": [ { "picture": 1, "u": 32, "v": 0 } ]
//! ```
//! `play` is "blink" (the picture's own pixels for a random `wait`, then
//! the frames there and back), "loop" (each frame `ticks` to `most`) or
//! "once" (the last frame kept); ticks are 60ths of a second. `asked`:
//! the motions' face numbers it plays for (none: always). Scroll speeds
//! are pixels a second. [rewrite design: the original reads footers only
//! from its own textures]
use crate::import::Imported;
use data::texture_footer::{self, Footer, Play, Scroll};
use serde_json::{Value, json};

/// The most patches and scrolls a model takes.
pub const MOST: usize = 32;

fn whole(v: &Value, key: &str, or: u64) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(or)
}

/// The play of a recipe's patch.
pub fn play_of(p: &Value) -> Play {
    let ticks = whole(p, "ticks", 4).clamp(1, 6000) as u16;
    match p.get("play").and_then(Value::as_str).unwrap_or("blink") {
        "loop" => Play::Loop {
            ticks,
            most: whole(p, "most", u64::from(ticks)).clamp(1, 6000) as u16,
        },
        "once" => Play::Once { ticks },
        _ => {
            let wait = p.get("wait").and_then(Value::as_array);
            let at = |i: usize, or: u64| {
                wait.and_then(|w| w.get(i))
                    .and_then(Value::as_u64)
                    .unwrap_or(or)
                    .min(60_000) as u16
            };
            Play::Blink {
                wait: [at(0, 120), at(1, 300)],
                ticks,
            }
        }
    }
}

/// Each picture's footer from a recipe's model block (`look` or `model`):
/// `read` gives a frame file of the mod by its path. Problems are said, the
/// patch or scroll left out.
pub fn footers(
    block: &Value,
    model: &Imported,
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
    problems: &mut Vec<String>,
) -> Vec<(usize, Footer)> {
    let mut out: Vec<(usize, Footer)> = Vec::new();
    fn of(out: &mut Vec<(usize, Footer)>, picture: usize) -> &mut Footer {
        let i = match out.iter().position(|(p, _)| *p == picture) {
            Some(i) => i,
            None => {
                out.push((picture, Footer::default()));
                out.len() - 1
            }
        };
        &mut out[i].1
    }
    let size = |picture: usize| {
        model
            .images
            .get(picture)
            .and_then(|b| texture_footer::decode(b))
            .map(|(w, h, _)| (w, h))
    };
    for (n, p) in block["texture_animation"]
        .as_array()
        .into_iter()
        .flatten()
        .take(MOST)
        .enumerate()
    {
        let picture = whole(p, "picture", 0) as usize;
        let Some((pw, ph)) = size(picture) else {
            problems.push(format!(
                "Texture animation {}: the model has no picture {picture} (or it is not a PNG).",
                n + 1
            ));
            continue;
        };
        let r = p.get("rect").and_then(Value::as_array);
        let at = |i: usize, or: u32| {
            r.and_then(|r| r.get(i))
                .and_then(Value::as_u64)
                .map_or(or, |v| v as u32)
        };
        let (x, y) = (at(0, 0).min(pw - 1), at(1, 0).min(ph - 1));
        let rect = [x, y, at(2, pw).clamp(1, pw - x), at(3, ph).clamp(1, ph - y)];
        let mut images = Vec::new();
        for f in p["frames"].as_array().into_iter().flatten().take(64) {
            let Some(name) = f.as_str() else { continue };
            match read(name).and_then(|b| texture_footer::decode(&b)) {
                Some(frame) => images.push(texture_footer::fit(frame, (pw, ph), rect)),
                None => problems.push(format!(
                    "Texture animation {}: the frame {name} is missing or not a PNG.",
                    n + 1
                )),
            }
        }
        if images.is_empty() {
            problems.push(format!("Texture animation {} has no frames yet.", n + 1));
            continue;
        }
        let asked: Vec<u16> = p["asked"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .filter_map(|n| u16::try_from(n).ok())
            .take(64)
            .collect();
        of(&mut out, picture).patches.push(texture_footer::patch(
            picture,
            rect,
            images,
            play_of(p),
            &asked,
        ));
    }
    for (n, s) in block["uv_scroll"]
        .as_array()
        .into_iter()
        .flatten()
        .take(MOST)
        .enumerate()
    {
        let picture = whole(s, "picture", 0) as usize;
        if picture >= model.images.len() {
            problems.push(format!(
                "UV scroll {}: the model has no picture {picture}.",
                n + 1
            ));
            continue;
        }
        let speed = |key: &str| {
            s.get(key).and_then(Value::as_f64).unwrap_or(0.) as f32
                * texture_footer::SPEED_PER_PIXEL
        };
        of(&mut out, picture).scrolls.push(Scroll {
            index: picture as u32,
            u: speed("u"),
            v: speed("v"),
        });
    }
    out
}

/// Whether a model block animates any picture.
pub fn animates(block: &Value) -> bool {
    ["texture_animation", "uv_scroll"]
        .iter()
        .any(|k| block[*k].as_array().is_some_and(|a| !a.is_empty()))
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.len();
        let word = u32::from(chunk[0]) << 16
            | u32::from(*chunk.get(1).unwrap_or(&0)) << 8
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= n {
                ALPHABET[(word >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

/// A `.glb` or `.gltf` with each picture's footer written into its
/// description (`extras.kh2_texture_footers`: the picture and the footer's
/// bytes as base64); the rest of the file as it was.
pub fn embed(file: &[u8], footers: &[(usize, Footer)]) -> Result<Vec<u8>, String> {
    let list: Vec<Value> = footers
        .iter()
        .map(|(p, f)| json!({"picture": p, "footer": base64(&texture_footer::write(f))}))
        .collect();
    let mark = |json: &mut Value| {
        if !json["extras"].is_object() {
            json["extras"] = json!({});
        }
        json["extras"]["kh2_texture_footers"] = Value::Array(list.clone());
    };
    if !file.starts_with(b"glTF") {
        let mut json: Value = serde_json::from_slice(file).map_err(|e| e.to_string())?;
        mark(&mut json);
        return serde_json::to_vec(&json).map_err(|e| e.to_string());
    }
    let word = |at: usize| -> Result<usize, String> {
        file.get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
            .ok_or_else(|| "the .glb is cut short".to_owned())
    };
    let json_len = word(12)?;
    let mut json: Value = serde_json::from_slice(
        file.get(20..20 + json_len)
            .ok_or("the .glb's description is cut short")?,
    )
    .map_err(|e| e.to_string())?;
    mark(&mut json);
    let mut text = serde_json::to_vec(&json).map_err(|e| e.to_string())?;
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let rest = &file[(20 + json_len).min(file.len())..];
    let total = 12 + 8 + text.len() + rest.len();
    let mut out = Vec::with_capacity(total);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend(rest);
    Ok(out)
}

/// A model file with its recipe block's texture animation (the file as it
/// is when the block animates nothing).
pub fn bake(
    file: &[u8],
    block: &Value,
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
    problems: &mut Vec<String>,
) -> Result<Vec<u8>, String> {
    if !animates(block) {
        return Ok(file.to_vec());
    }
    let model = crate::import::read_gltf(file)?;
    let footers = footers(block, &model, read, problems);
    embed(file, &footers)
}

/// The recipe block's texture animation put on a model already read.
pub fn apply(
    model: &mut Imported,
    block: &Value,
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
    problems: &mut Vec<String>,
) {
    if animates(block) {
        model.texture_footers = footers(block, model, read, problems);
    }
}
