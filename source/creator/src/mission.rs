//! A mission recipe (Mythril Studio's Mission kind, `create/missions/`):
//! the mission file it makes (`msn/us/<file>.bar`, a copy of the game's
//! mission `mission.base` with its record changed, `data::mission_write`)
//! and the information bar's text it adds to `sys.bar`. A map recipe's
//! Area step starts it (`area.mission.name`).
//! [rewrite design: the original has no such tool]
//!
//! `{ "name": "Sandlot trial", "file": "TT05_MS900", "mission": { "base":
//! "TT05_MS401", ... }, "information_text": { "id": 32000, "text": "Defeat
//! them all!" } }`. `file` names a mission the game does not have (a copy
//! of `base`) or `base` itself (the game's mission changed in place).
use crate::recipe::Problem;
use data::mission_write;
use data::mod_files::BarEdit;
use data::mod_files::{Change, Source};
use serde_json::Value;
use std::sync::Arc;

/// Where mission recipes are kept.
pub const MISSIONS: &str = "create/missions";

/// A mission recipe, read and checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    /// The mission file's name (`msn/us/<file>.bar`).
    pub file: String,
    /// The recipe's `mission` block.
    pub block: Value,
    /// The information bar's own text: its `sys.bar` id and words.
    pub text: Option<(u16, String)>,
}

/// Reads a mission recipe.
pub fn read(v: &Value) -> Result<Mission, Problem> {
    let block = v
        .get("mission")
        .filter(|m| m.is_object())
        .cloned()
        .ok_or_else(|| Problem::new("mission", "is missing", "the mission block"))?;
    let base = mission_write::base(&block)
        .map_err(|why| Problem::new("mission.base", &why, "TT05_MS401"))?;
    let file = match v.get("file") {
        None | Some(Value::Null) => base.clone(),
        Some(f) => f
            .as_str()
            .filter(|f| mission_write::is_name(f))
            .map(str::to_owned)
            .ok_or_else(|| {
                Problem::new("file", "is not a mission file's name", "\"TT05_MS900\"")
            })?,
    };
    // The block's values, checked on a record of no blocks (the base is
    // the game's: read when the mod is applied).
    let mut blank = [0u8; 32];
    blank[0] = 2;
    let mut empty = mission_write::read(&blank).expect("an empty record reads");
    mission_write::apply(&mut empty, &block).map_err(|why| {
        let (field, what) = why.split_once(' ').unwrap_or(("mission", why.as_str()));
        Problem::new(field, what, "a mission block as docs/creator-kit.md shows")
    })?;
    let text = match v.get("information_text") {
        None | Some(Value::Null) => None,
        // No words: the base mission's own information.
        Some(t)
            if t.get("text")
                .and_then(Value::as_str)
                .is_some_and(str::is_empty) =>
        {
            None
        }
        Some(t) => {
            let id = t
                .get("id")
                .and_then(Value::as_u64)
                .filter(|&id| (1..0x8000).contains(&id))
                .ok_or_else(|| {
                    Problem::new(
                        "information_text.id",
                        "is not a text number from 1 to 32767",
                        "32000",
                    )
                })?;
            let words = t
                .get("text")
                .and_then(Value::as_str)
                .filter(|w| w.chars().count() <= 200)
                .ok_or_else(|| {
                    Problem::new(
                        "information_text.text",
                        "is not text of up to 200 letters",
                        "\"Defeat them all!\"",
                    )
                })?;
            Some((id as u16, words.to_owned()))
        }
    };
    Ok(Mission { file, block, text })
}

impl Mission {
    /// Every change the game makes for it: each file's path and change.
    pub fn edits(&self, what: &str) -> Vec<(String, Change)> {
        let made = |name: &str, text: String| Source::Made {
            name: format!("{what} ({name})"),
            bytes: Arc::new(text.into_bytes()),
        };
        let mut block = self.block.clone();
        if let Some((id, _)) = &self.text {
            block["information"] = Value::from(*id);
        }
        let mut out = vec![(
            format!("msn/us/{}.bar", self.file),
            Change::Mission(made("mission", block.to_string())),
        )];
        if let Some((id, text)) = &self.text {
            out.push((
                "msg/us/sys.bar".into(),
                Change::Bar(vec![BarEdit {
                    name: "sys".into(),
                    index: 0,
                    entry_type: 2,
                    content: Change::Messages(vec![(
                        made(
                            "information",
                            crate::tables::messages_yaml(&[(*id, text.clone())]),
                        ),
                        "en".into(),
                    )]),
                }]),
            ));
        }
        out
    }
}
