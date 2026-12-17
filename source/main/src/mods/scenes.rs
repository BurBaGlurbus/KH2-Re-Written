//! The made cutscenes of the mods this run started with (Mythril Studio's
//! Cutscene Maker writes them, `create/cutscenes/<slug>.json`, read and
//! checked by `creator::recipe::cutscene`): every one is listed in the
//! Theater under its mod's name, one may play on entering a room, one in
//! place of one of the game's own scenes (`creator::scene::Plays`); the
//! event player plays them (`crate::cutscene::made`). A scene with a
//! problem is left out with a line on stderr. [rewrite design: the original
//! has no mods]
use super::{Contents, Entry};
use data::mod_files::Source;
use serde_json::Value;
use std::sync::OnceLock;

/// The largest scene file read.
const SCENE_LIMIT: u64 = 8 << 20;
/// The largest sound or animation file of a scene read.
const FILE_LIMIT: u64 = 256 << 20;

/// One made scene of a mod.
pub struct Scene {
    /// `<mod id>/<slug>`: what the event player's `--made` names.
    pub key: String,
    pub mod_name: String,
    /// Its name as the Theater lists it.
    pub name: String,
    /// The scene (`creator::scene`).
    pub doc: Value,
    pub plays: ::creator::scene::Plays,
    /// The mod's files, for the scene's own sounds and animations.
    files: Contents,
}

impl Scene {
    /// A file of the scene's mod by its path there (any case).
    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        super::find(&self.files, path)
            .ok_or_else(|| format!("{path} is not in the mod"))?
            .read(FILE_LIMIT)
            .map_err(|e| format!("{path}: {e}"))
    }

    /// Its own picture for the Theater (`creator::scene::picture`): RGBA at
    /// the game's chapter pictures' size; none when it names none or it
    /// cannot be read (said on stderr).
    pub fn picture(&self) -> Option<(Vec<u8>, [u32; 2])> {
        let path = ::creator::scene::picture::picture(&self.doc)?;
        let read = self.read_file(path).and_then(|bytes| {
            image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
                .map_err(|e| format!("{path}: {e}"))
        });
        match read {
            Ok(picture) => {
                let [w, h] = ::creator::scene::picture::SIZE;
                let rgba = picture
                    .resize_exact(w, h, image::imageops::FilterType::Triangle)
                    .to_rgba8()
                    .into_raw();
                Some((rgba, [w, h]))
            }
            Err(why) => {
                eprintln!("The picture of {} is left out: {why}", self.key);
                None
            }
        }
    }
}

/// The files of a mod read in place (a folder, or a `.kh2mod` with its
/// `mod.json` at its top or one folder in, as `read_packed` finds it).
fn contents(m: &super::Mod) -> Contents {
    let mut out = Contents::new();
    if !m.packed {
        super::walk(&m.place, "", super::MAX_DEPTH, &mut out);
        return out;
    }
    let Ok(entries) = std::fs::File::open(&m.place)
        .and_then(|f| data::zip_archive::list(&mut std::io::BufReader::new(f)))
    else {
        return out;
    };
    let top = entries
        .iter()
        .any(|e| e.name.eq_ignore_ascii_case(super::MANIFEST));
    let prefix = if top {
        String::new()
    } else {
        entries
            .iter()
            .find_map(|e| {
                let (folder, rest) = e.name.split_once('/')?;
                rest.eq_ignore_ascii_case(super::MANIFEST)
                    .then(|| format!("{folder}/"))
            })
            .unwrap_or_default()
    };
    for entry in entries {
        if let Some(path) = entry
            .name
            .strip_prefix(&prefix)
            .and_then(super::own_path)
            .filter(|p| !p.split('/').any(|part| part.starts_with('.')))
        {
            out.push((
                path,
                Source::Packed {
                    archive: m.place.clone(),
                    entry,
                },
            ));
        }
    }
    out
}

fn read_all() -> Vec<Scene> {
    let applied = super::applied();
    if applied.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for entry in super::scan(&super::mods_dir()) {
        let Entry::Mod(m) = entry else { continue };
        if m.openkh || !applied.iter().any(|(id, _)| *id == m.id) {
            continue;
        }
        let files = contents(&m);
        let folder = format!("{}/", ::creator::scene::FOLDER);
        let mut found: Vec<&(String, Source)> = files
            .iter()
            .filter(|(p, _)| {
                let lower = p.to_ascii_lowercase();
                lower.starts_with(&folder)
                    && lower.ends_with(".json")
                    && !lower[folder.len()..].contains('/')
            })
            .collect();
        found.sort_by_key(|(p, _)| p.to_lowercase());
        let mut scenes = Vec::new();
        for (path, source) in found {
            let text = source.read(SCENE_LIMIT).map_err(|e| e.to_string());
            // A game cutscene (format 2) is one of the game's own event
            // scripts, put in its room's archive (`creator::game_edits`).
            if text
                .as_deref()
                .is_ok_and(::creator::recipe::game_cutscene::is_game_text)
            {
                continue;
            }
            let read = text
                .and_then(|text| ::creator::recipe::cutscene::read(&text).map_err(|p| p.sentence()))
                .and_then(
                    |doc| match ::creator::recipe::cutscene::problems(&doc).first() {
                        Some(p) => Err(p.sentence()),
                        None => Ok(doc),
                    },
                );
            match read {
                Ok(doc) => {
                    let slug = path[folder.len()..].trim_end_matches(".json").to_owned();
                    scenes.push((slug, doc));
                }
                Err(why) => eprintln!("Mod \"{}\": {path} was left out: {why}.", m.name),
            }
        }
        for (slug, doc) in scenes {
            out.push(Scene {
                key: format!("{}/{slug}", m.id),
                mod_name: m.name.clone(),
                name: ::creator::scene::scene_name(&doc),
                plays: ::creator::scene::plays(&doc),
                doc,
                files: files.clone(),
            });
        }
    }
    if !out.is_empty() {
        eprintln!(
            "{}",
            serde_json::json!({"event":"made_scenes","scenes":out.iter().map(|s| &s.key).collect::<Vec<_>>()})
        );
    }
    out
}

/// Every made scene of the mods this run started with, in mod order.
pub fn all() -> &'static [Scene] {
    static ALL: OnceLock<Vec<Scene>> = OnceLock::new();
    ALL.get_or_init(read_all)
}

/// The scene `key` names (`<mod id>/<slug>`).
pub fn find(key: &str) -> Option<&'static Scene> {
    all().iter().find(|s| s.key == key)
}

/// The made scene that plays in place of the game's scene `event`
/// (`<world>:<area>:<name>`, a field track after `@` left aside): the first
/// mod's in list order.
pub fn replacing(event: &str) -> Option<&'static Scene> {
    let event = event.split('@').next().unwrap_or(event);
    let (world, area, name) = ::creator::scene::event_parts(event)?;
    all().iter().find(|s| {
        s.plays
            .replace
            .as_deref()
            .and_then(::creator::scene::event_parts)
            .is_some_and(|(w, a, n)| w == world && a == area && n.eq_ignore_ascii_case(&name))
    })
}

/// The made scenes that play on entering room `area` of world `world`.
pub fn entering(world: u8, area: u8) -> Vec<&'static Scene> {
    all()
        .iter()
        .filter(|s| {
            s.plays
                .enter
                .as_ref()
                .is_some_and(|e| e.room.world_number() == Some(world) && e.room.area == area)
        })
        .collect()
}
