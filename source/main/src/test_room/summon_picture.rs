//! `obj_show_picture` (1:285, FUN_14042beb0 -> FUN_1403db2a0): a scene of
//! the 2LD an object's archive holds (BAR type 46 of `obj/<model>.a.us`,
//! found by FUN_1403a6420) starts as a `dk::Layout` of its own
//! (FUN_140167870 -> FUN_1401677d0 with priority 0x12c0 and no next scene:
//! it plays once and deletes itself, as an event's SeqLayout does,
//! cutscene/layout.rs). Peter Pan's limit starts scene 8 of his.
//!
//! [I] Drawn over the scene and under the field HUD (its priority is below
//! the HUD's draw task's). The file is read the first time a scene of it
//! is asked for.
use super::Game;
use bevy::prelude::*;
use data::menu_layout::LayoutTask;
use std::collections::HashMap;
use visual::menu_screen::{self, Menu2ld};
use visual::overlay::Ui2dFrame;

/// The archives' layouts read so far, and the scenes playing.
#[derive(Resource, Default)]
pub struct Pictures {
    /// By model: the 2LD and a sheet per image (None: the archive has
    /// none, or it could not be read).
    files: HashMap<String, Option<(Menu2ld, Vec<usize>)>>,
    running: Vec<(String, LayoutTask)>,
}

/// One 60 Hz tick: the scenes the summon's script asked for start, every
/// playing one steps and the finished ones go.
pub fn tick(
    mut game: ResMut<Game>,
    gallery: Res<super::enemy_gallery::EnemyGallery>,
    mut pictures: ResMut<Pictures>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let requests = super::summon::take_pictures(&mut game);
    let p = &mut *pictures;
    for (model, scene) in requests {
        let file = p.files.entry(model.clone()).or_insert_with(|| {
            let mut menu = load(&gallery.source, &model)?;
            let sheets = (0..menu.image_sizes.len())
                .map(
                    |k| match menu.replacements.get_mut(k).and_then(Option::take) {
                        Some(t) => frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale),
                        None => frame.add_sheet(&mut images, vec![0; 4], [1, 1], 1.),
                    },
                )
                .collect();
            Some((menu, sheets))
        });
        let started = file
            .as_ref()
            .filter(|(menu, _)| scene < menu.layout.scenes.len())
            .map(|(menu, _)| LayoutTask::new(&menu.layout, scene));
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"summon_picture","tick":tick,"model":model,
            "scene":scene,"read":file.is_some(),"started":started.is_some()}),
        );
        if let Some(task) = started {
            p.running.push((model, task));
        }
    }
    for (model, task) in &mut p.running {
        if let Some(Some((menu, _))) = p.files.get(model) {
            task.update(&menu.layout, 1.);
        }
    }
    p.running.retain(|(_, t)| !t.dead);
}

fn load(source: &data::probe_source::ProbeSource, model: &str) -> Option<Menu2ld> {
    let library = data::path_lookup::Library::open(source).ok()?;
    let f = library.find(&format!("obj/{model}.a.us"))?;
    menu_screen::load_object_layout(source, f.index, f.ordinal, f.name_hash).ok()
}

/// The playing scenes' quads.
pub fn compose(pictures: &Pictures, frame: &mut Ui2dFrame) {
    for (model, task) in &pictures.running {
        let Some(Some((menu, sheets))) = pictures.files.get(model) else {
            continue;
        };
        for b in menu_screen::draw(menu, task, [0, 0]) {
            if let Some(&sheet) = sheets.get(b.image) {
                frame.draws.push((sheet, b.quads));
            }
        }
    }
}
