//! A move as a code string (the Studio's move builder, docs/creator-kit.md
//! "Move builder"): the parts of an attack recipe that make the move, as
//! one line to copy and paste, like a skill code of other games' builders.
//! The line is `KH2MOVE1.` then the move's JSON in URL-safe base64 with no
//! padding. Reading one checks the prefix and that the JSON is a block;
//! the recipe reader checks the rest when it is pasted into a recipe.
//! [rewrite design]
use serde_json::{Map, Value};

/// The start of every move code.
pub const PREFIX: &str = "KH2MOVE1.";

/// The recipe keys a move code carries: the animation and how it plays,
/// when it is chosen, its hits and what the builder placed. Not the name
/// of the ability it needs or its cost: those belong to the mod.
pub const KEYS: [&str; 10] = [
    "name",
    "animation",
    "speed",
    "like",
    "when",
    "hits",
    "effects",
    "sounds",
    "movement",
    "rules",
];

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let v = ALPHABET.iter().position(|&a| a == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// The move code of an attack recipe.
pub fn code(recipe: &Value) -> String {
    let mut kept = Map::new();
    for key in KEYS {
        if let Some(v) = recipe.get(key) {
            kept.insert(key.to_owned(), v.clone());
        }
    }
    let json = serde_json::to_string(&Value::Object(kept)).unwrap_or_default();
    format!("{PREFIX}{}", encode(json.as_bytes()))
}

/// The move a code holds, as recipe keys to lay over a recipe; why not
/// when it is not one.
pub fn read(code: &str) -> Result<Map<String, Value>, String> {
    let body = code
        .trim()
        .strip_prefix(PREFIX)
        .ok_or("that is not a move code: it starts with KH2MOVE1.")?;
    let bytes = decode(body).ok_or("the code is cut short or has a wrong letter in it")?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|_| "the code is cut short or has a wrong letter in it")?;
    let Value::Object(map) = value else {
        return Err("the code holds no move".into());
    };
    Ok(map
        .into_iter()
        .filter(|(k, _)| KEYS.contains(&k.as_str()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A move comes back from its code as it was, without the keys that
    /// belong to the mod; a changed letter or another prefix is refused.
    #[test]
    fn a_move_code_round_trips() {
        let recipe = json!({
            "name": "Sky Breaker",
            "for": "sora",
            "animation": "ground-5",
            "like": "ground-5",
            "hits": [{ "frames": [15, 23], "like": "ground-5", "power": 200,
                "shape": { "at": "tip", "offset": [0, 10, 40], "radius": 50 } }],
            "effects": [{ "file": "magic/fire_1.mag", "frames": [10, 40], "at": "hand" }],
            "sounds": [{ "bank": 500, "sound": 3, "frames": [12, 52] }],
            "movement": [{ "frames": [0, 10], "push": [0, 0, 120] }],
            "unlock": { "ability": "Sky Breaker", "ap": 2 }
        });
        let line = code(&recipe);
        assert!(line.starts_with(PREFIX));
        assert!(line.bytes().all(|b| b.is_ascii_graphic()));
        let back = read(&line).unwrap();
        assert_eq!(back.get("hits"), recipe.get("hits"));
        assert_eq!(back.get("effects"), recipe.get("effects"));
        assert_eq!(back.get("movement"), recipe.get("movement"));
        assert!(back.get("unlock").is_none() && back.get("for").is_none());
        for n in 0..5 {
            let bytes: Vec<u8> = (0..n).map(|i| i * 37 + 1).collect();
            assert_eq!(decode(&encode(&bytes)).unwrap(), bytes);
        }
        assert!(read("KH2MOVE2.abc").is_err());
        assert!(read(&format!("{}!", &line[..line.len() - 1])).is_err());
    }
}
