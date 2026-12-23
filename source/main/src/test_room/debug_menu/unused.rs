//! The Unused page: models the install carries that the game never shows,
//! after OpenKH's list of unused KH2 content (openkh.dev/kh2/unused.html,
//! Apache-2.0; the labels are our own). Nothing is copied: each model is
//! read from the player's install when it is worn or spawned, and a model
//! the install lacks or that fails to load says so in the list.
use super::super::enemy_catalog::{Category, Entry};
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// The model names (no `obj/` or `.mdlx`) and a short label.
pub const MODELS: [(&str, &str); 51] = [
    ("B_EX340", "Dragon head of Xemnas's dragon"),
    ("F_CM510", "Naminé's charm (CoM scenes)"),
    ("F_EX510", "Naminé's sketchbook"),
    ("F_EX520", "Naminé's coloured pencil"),
    ("F_EX540", "Naminé's doll"),
    ("F_PO640", "Carrot (Hundred Acre game)"),
    ("F_PO650", "Pumpkin (Hundred Acre game)"),
    ("F_PO660", "Cabbage (Hundred Acre game)"),
    ("F_TR040", "Grid bug"),
    ("F_TT650", "Coloured pencil (Twilight Town)"),
    ("G_PP100", "Gummi route hazard"),
    ("G_PP110", "Gummi bee enemy"),
    ("G_PP200", "Gummi ship enemy"),
    ("G_PP300", "Stand-in Highwind gummi ship"),
    ("G_PP500", "Gummi breakable object"),
    ("G_PP610", "Gummi breakable pillar"),
    ("H_CM000", "Marluxia (CoM scenes)"),
    ("H_CM020", "Lexaeus (CoM scenes)"),
    ("H_CM040", "Vexen (CoM scenes)"),
    ("H_CM050", "Naminé (CoM scenes)"),
    ("H_CM060", "Riku in the coat (CoM scenes)"),
    ("H_CM070", "Riku, first game (CoM scenes)"),
    ("H_CM080", "Kairi (CoM scenes)"),
    ("H_EX500_TR_UTLF", "Final Form, Space Paranoids"),
    ("H_EX501", "Sora, Halloween Town scenes"),
    ("H_ZZ040", "Donald, classic clothes"),
    ("H_ZZ050", "Goofy, classic clothes"),
    ("M_EX310", "Behemoth (early trailers)"),
    ("M_EX320_NPC", "Wyvern (early trailers)"),
    ("M_EX350", "Mushroom XIII"),
    ("N_CM050", "Naminé townsperson (CoM scenes)"),
    ("N_CM060_TSURU", "Leon (CoM scenes)"),
    ("N_CM070_TSURU", "Yuffie (CoM scenes)"),
    ("N_CM080_TSURU", "Aerith (CoM scenes)"),
    ("N_CM090_TSURU", "Cid (CoM scenes)"),
    ("N_CM100_TSURU", "Tidus (CoM scenes)"),
    ("N_CM110_TSURU", "Selphie (CoM scenes)"),
    ("N_CM120_TSURU", "Wakka (CoM scenes)"),
    ("N_EX621", "Naminé townsperson, spare"),
    ("N_EX830_BTL", "Roxas, hood down"),
    ("N_HB050", "Stitch's ship"),
    ("N_ZZ010", "Marluxia, hood up"),
    ("N_ZZ160_EV", "Guardian"),
    ("P_EX300", "Woody"),
    ("P_EX310", "Buzz Lightyear"),
    ("PO06_F_ZZ000", "Toy box (Hundred Acre)"),
    ("W_EX010_Y0", "Detection Saber"),
    ("W_EX010_Z0", "Frontier of Ultima"),
    ("W_EX020_Y0", "Detection staff"),
    ("W_EX030_Y0", "Detection shield"),
    ("W_EX030_Z0", "Save the King shield"),
];

/// Whether `model` is a Keyblade Sora can hold (`W_EX010_*`); the unused
/// staff and shields belong to Donald and Goofy and are spawned.
pub fn keyblade(model: &str) -> bool {
    model.starts_with("W_EX010_")
}

/// Which of `MODELS` the install has, read once.
pub fn installed(source: &ProbeSource) -> &'static [bool] {
    static FOUND: OnceLock<Vec<bool>> = OnceLock::new();
    FOUND.get_or_init(|| {
        let Ok(library) = Library::open(source) else {
            return vec![false; MODELS.len()];
        };
        MODELS
            .iter()
            .map(|(name, _)| library.find(&format!("obj/{name}.mdlx")).is_some())
            .collect()
    })
}

fn failures() -> &'static Mutex<HashMap<String, String>> {
    static FAILED: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    FAILED.get_or_init(Default::default)
}

/// A spawned model failed to load (from the enemy gallery).
pub fn note_failed(model: &str, error: &str) {
    if let Ok(mut f) = failures().lock() {
        f.insert(model.to_owned(), error.to_owned());
    }
}

/// Why `model` last failed to load, if it did.
pub fn failure(model: &str) -> Option<String> {
    failures().lock().ok()?.get(model).cloned()
}

/// Forgets a failure before another try.
pub fn retry(model: &str) {
    if let Ok(mut f) = failures().lock() {
        f.remove(model);
    }
}

/// A gallery entry for a model with no objentry record: its bind pose,
/// no motions or script.
pub fn bare_entry(model: &str, label: &str, available: bool) -> Entry {
    Entry {
        flags: 0,
        target_type: 0,
        object_id: 0,
        character: 0,
        object_type: 8,
        model_name: model.to_owned(),
        animation_name: String::new(),
        name: label.to_owned(),
        name_bytes: None,
        category: Category::Object,
        classification: "unused model",
        model_available: available,
        motions_available: false,
    }
}

/// The Unused page's Enter on model `index`: a Keyblade goes in Sora's
/// hand (again: back to the equipped one), a body Outfits can wear is
/// worn, anything else is spawned in front of Sora.
pub(super) fn use_model(
    index: u8,
    game: &mut super::super::room_state::Game,
    gallery: &mut super::super::enemy_gallery::EnemyGallery,
) -> Option<String> {
    use bevy::prelude::Vec3;
    let &(model, label) = MODELS.get(usize::from(index))?;
    if keyblade(model) {
        let d = game.drive.as_mut()?;
        let back = crate::keyblade_model::held().as_deref() == Some(model);
        d.hold_keyblade((!back).then_some(model));
        return Some(if back {
            "Back to the equipped Keyblade".into()
        } else {
            format!("Sora holds {label}")
        });
    }
    let worn = game
        .drive
        .as_ref()
        .and_then(|d| d.src.outfits.iter().find(|o| o.model == model).cloned());
    if let Some(o) = worn {
        super::super::outfit::wear(game, &o);
        return Some(format!("Wearing {label}"));
    }
    retry(model);
    let record = super::objects::records(&gallery.source)
        .iter()
        .find(|r| super::objects::model(r) == model)
        .cloned();
    let entry = match record.map(|r| super::objects::entry_index(gallery, &r)) {
        Some(Ok(entry)) => entry,
        _ => match gallery
            .catalog
            .entries
            .iter()
            .position(|e| e.model_name == model && e.object_id == 0)
        {
            Some(entry) => entry,
            None => {
                let found = installed(&gallery.source)[usize::from(index)];
                gallery
                    .catalog
                    .entries
                    .push(bare_entry(model, label, found));
                gallery.catalog.entries.len() - 1
            }
        },
    };
    let (from, yaw) = (
        Vec3::from_array(game.sora.player.position),
        game.sora.player.yaw,
    );
    super::objects::spawn(gallery, entry, 1, from, yaw);
    Some(format!("Spawning {label}"))
}
