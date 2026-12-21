//! A script recipe (`create/scripts/<name>.json`, docs/modding/recipes.md):
//! the AI script of one of the game's objects (an enemy, a boss, a party
//! member) replaced, whole, by one the mod brings as text. [rewrite design:
//! the original has no such tool]
//!
//! `{ "name": "Patient Shadow", "model": "M_EX010",
//!    "file": "assets/data/shadow.bdscript" }`: `model` is the object's
//! model (`obj/<model>.mdlx`, which holds its script) and `file` a text
//! file of the mod in the form `data::bdscript_write` assembles (OpenKH's
//! bdscript text). The text is assembled when the recipe is read, so one
//! with a mistake is left out with the reason, and again as the mod is
//! applied, into the installed model file.
use crate::recipe::{ModFile, Problem};
use data::mod_files::{Change, Source};
use serde_json::Value;

/// Where script recipes are kept.
pub const SCRIPTS: &str = "create/scripts";

/// The most bytes of a script's text.
pub const TEXT_LIMIT: u64 = 1 << 20;

/// A script recipe, read and checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    /// The object's model (`obj/<model>.mdlx`).
    pub model: String,
    /// The script as text.
    pub text: String,
}

/// Reads a script recipe. `file` gives a file of the mod by its path:
/// none when the mod has no such file, else its bytes or why they could
/// not be read.
pub fn read(v: &Value, file: &ModFile) -> Result<Script, Problem> {
    let model = v
        .get("model")
        .and_then(Value::as_str)
        .filter(|m| {
            !m.is_empty()
                && m.len() <= 32
                && m.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .ok_or_else(|| Problem::new("model", "is not a model's name", "\"M_EX010\""))?;
    let want = "a text file of the mod, such as \"assets/data/shadow.bdscript\"";
    let path = v
        .get("file")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty())
        .ok_or_else(|| Problem::new("file", "is missing", want))?;
    let bytes = file(path)
        .ok_or_else(|| Problem::new("file", "is not a file of the mod", want))?
        .map_err(|why| Problem::new("file", &format!("could not be read ({why})"), want))?;
    let text =
        String::from_utf8(bytes).map_err(|_| Problem::new("file", "is not text (UTF-8)", want))?;
    // Assembled here for its mistakes, and read as the game reads a script.
    let script = data::bdscript_write::assemble(&text).map_err(|why| {
        Problem::new(
            "file",
            &format!("does not assemble ({why})"),
            "a script in OpenKH's bdscript text",
        )
    })?;
    if script.is_empty() {
        return Err(Problem::new(
            "file",
            "is an empty script",
            "a script with code",
        ));
    }
    data::bdscript::Program::read(&script).map_err(|why| {
        Problem::new(
            "file",
            &format!("assembles to a script the game cannot read ({why})"),
            "a header whose triggers point into the code",
        )
    })?;
    Ok(Script {
        model: model.to_owned(),
        text,
    })
}

impl Script {
    /// The model file's path and the change the game makes to it. `what`
    /// names it in the game's messages.
    pub fn edit(&self, what: &str) -> (String, Change) {
        (
            format!("obj/{}.mdlx", self.model),
            Change::ModelScript(Source::Made {
                name: what.to_owned(),
                bytes: std::sync::Arc::new(self.text.clone().into_bytes()),
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::bar::{Bar, BarData, BarItem, parse_bar, write_bar};

    /// A script recipe on a synthetic model file: the model's script entry
    /// becomes what the text assembles to, read back by the game's script
    /// reader, and its other entries stay. A text with a mistake, and a
    /// file the mod lacks, are refused when the recipe is read.
    #[test]
    fn script_recipe_replaces_the_models_script() {
        let text = "---\nName: made\nWorkSize: 8\nTriggers:\n- Key: 3\n  Addr: start\n---\n\
            section .text\nstart:\n push 5\n drop\n exit\n";
        let files = |path: &str| match path {
            "assets/data/made.bdscript" => Some(Ok(text.as_bytes().to_vec())),
            "assets/data/bad.bdscript" => Some(Ok(b"---\n---\n fly 1\n".to_vec())),
            _ => None,
        };
        let recipe = |file: &str| serde_json::json!({ "model": "M_TEST", "file": file });
        let script = read(&recipe("assets/data/made.bdscript"), &files).unwrap();
        assert!(read(&recipe("assets/data/bad.bdscript"), &files).is_err());
        assert!(read(&recipe("assets/data/none.bdscript"), &files).is_err());

        let item = |entry_type: u16, bytes: &[u8]| BarItem {
            entry_type,
            index: 0,
            name_bytes: *b"test",
            data: BarData::Bytes(bytes.to_vec()),
        };
        let model = write_bar(&Bar {
            header_field_8: 0,
            header_field_12: 0,
            items: vec![item(4, b"mesh"), item(3, b"old script"), item(7, b"skin")],
            layout: None,
        });
        let (path, change) = script.edit("test");
        assert_eq!(path, "obj/M_TEST.mdlx");
        let new = data::mod_files::apply_change(&model, &change, 1 << 20).unwrap();
        let new = parse_bar(&new).unwrap();
        let bytes = |i: usize| match &new.items[i].data {
            BarData::Bytes(b) => b.clone(),
            BarData::Absent { .. } => panic!("an entry lost its bytes"),
        };
        assert_eq!((bytes(0), bytes(2)), (b"mesh".to_vec(), b"skin".to_vec()));
        let made = bytes(1);
        let program = data::bdscript::Program::read(&made).unwrap();
        assert_eq!((program.name, program.work_bytes), (&b"made"[..], 8));
        assert_eq!(program.triggers.len(), 1);
        assert_eq!(program.triggers[0].id, 3);
        assert_eq!(program.triggers[0].address, program.code_start);
        // A model with no script is refused when the change is made.
        let bare = write_bar(&Bar {
            header_field_8: 0,
            header_field_12: 0,
            items: vec![item(4, b"mesh")],
            layout: None,
        });
        assert!(data::mod_files::apply_change(&bare, &change, 1 << 20).is_err());
    }
}
