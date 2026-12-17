//! A made scene's own picture for the game's Theater: a small PNG of the
//! scene's Camera view at a frame the maker picked, kept in the mod
//! (`cutscenes/pictures/<slug>.png`) and named by the scene's `picture`.
//! The Theater shows it behind the list for that scene's row and, the
//! first scene's that has one, for the mod's chapter, at the size of the
//! game's own chapter pictures. [rewrite design: the original Theater shows
//! only its chapters' pictures]
use serde_json::Value;

/// The game's chapter pictures' size (`menu/eventviewer.2ld`, 256 x 144).
pub const SIZE: [u32; 2] = [256, 144];

/// The folder of the mod the pictures are kept in.
pub const FOLDER: &str = "cutscenes/pictures";

/// The scene's picture, by its path in the mod.
pub fn picture(v: &Value) -> Option<&str> {
    v.get("picture")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|p| !p.is_empty())
}

/// Where the picture of the scene `slug` is kept in the mod.
pub fn path_for(slug: &str) -> String {
    format!("{FOLDER}/{slug}.png")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_scene_names_its_picture() {
        assert_eq!(
            picture(&json!({ "picture": "cutscenes/pictures/a.png" })),
            Some("cutscenes/pictures/a.png")
        );
        assert_eq!(picture(&json!({ "picture": " " })), None);
        assert_eq!(path_for("walk-in"), "cutscenes/pictures/walk-in.png");
    }
}
