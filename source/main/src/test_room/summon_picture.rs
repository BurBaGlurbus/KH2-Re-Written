//! `obj_show_picture` (1:285, FUN_14042beb0 -> FUN_1403db2a0): a scene of
//! the 2LD an object's archive holds (BAR type 46 of `obj/<model>.a.us`,
//! found by FUN_1403a6420) starts as a `dk::Layout` of its own
//! (FUN_140167870 -> FUN_1401677d0 with priority 0x12c0 and no next scene:
//! it plays once and deletes itself, as an event's SeqLayout does,
//! cutscene/layout.rs). Peter Pan's limit starts scene 8 of his.
//!
//! `picture_change` (1:290, FUN_1402ec550) restarts a shown task on another
//! scene with none after it; `picture_set_pos` (1:315, FUN_1401679b0 ->
//! FUN_140195020) moves it. Both name the handle the show returned. Xigbar's
//! scope (B_EX140) shows, sways and closes his this way.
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

/// A script's call on a picture: a scene of an object's 2LD.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Show {
        model: String,
        scene: usize,
        handle: u32,
    },
    Change {
        handle: u32,
        scene: usize,
    },
    Pos {
        handle: u32,
        at: [i32; 2],
    },
}

/// A scene playing: its archive's model, the task, the handle the script
/// holds and the task's position.
struct Running {
    model: String,
    task: LayoutTask,
    handle: u32,
    at: [i32; 2],
}

/// The archives' layouts read so far, and the scenes playing.
#[derive(Resource, Default)]
pub struct Pictures {
    /// By model: the 2LD and a sheet per image (None: the archive has
    /// none, or it could not be read).
    files: HashMap<String, Option<(Menu2ld, Vec<usize>)>>,
    running: Vec<Running>,
}

/// One 60 Hz tick: the scenes the summon's and the fighters' scripts asked
/// for start, change or move, every playing one steps and the finished ones
/// go.
pub fn tick(
    mut game: ResMut<Game>,
    gallery: Res<super::enemy_gallery::EnemyGallery>,
    mut pictures: ResMut<Pictures>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut requests = super::summon::take_pictures(&mut game);
    if let Ok(mut list) = gallery.pictures.lock() {
        requests.append(&mut list);
    }
    let p = &mut *pictures;
    for call in requests {
        let (model, scene, handle) = match call {
            Call::Show {
                model,
                scene,
                handle,
            } => (model, scene, handle),
            Call::Change { handle, scene } => {
                let r = p.running.iter_mut().find(|r| r.handle == handle);
                let layout = r
                    .as_ref()
                    .and_then(|r| p.files.get(&r.model))
                    .and_then(Option::as_ref)
                    .map(|(menu, _)| &menu.layout);
                let changed = match (r, layout) {
                    (Some(r), Some(l)) if scene < l.scenes.len() => {
                        r.task.set_scene(scene, None);
                        true
                    }
                    _ => false,
                };
                let tick = game.tick;
                game.event(serde_json::json!({"event":"picture_change","tick":tick,
                    "handle":handle,"scene":scene,"changed":changed}));
                continue;
            }
            Call::Pos { handle, at } => {
                if let Some(r) = p.running.iter_mut().find(|r| r.handle == handle) {
                    r.at = at;
                }
                continue;
            }
        };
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
            p.running.push(Running {
                model,
                task,
                handle,
                at: [0, 0],
            });
        }
    }
    for r in &mut p.running {
        if let Some(Some((menu, _))) = p.files.get(&r.model) {
            r.task.update(&menu.layout, 1.);
        }
    }
    p.running.retain(|r| !r.task.dead);
}

fn load(source: &data::probe_source::ProbeSource, model: &str) -> Option<Menu2ld> {
    let library = data::path_lookup::Library::open(source).ok()?;
    let f = library.find(&format!("obj/{model}.a.us"))?;
    menu_screen::load_object_layout(source, f.index, f.ordinal, f.name_hash).ok()
}

/// The playing scenes' quads.
pub fn compose(pictures: &Pictures, frame: &mut Ui2dFrame) {
    for r in &pictures.running {
        let Some(Some((menu, sheets))) = pictures.files.get(&r.model) else {
            continue;
        };
        for b in menu_screen::draw(menu, &r.task, r.at) {
            if let Some(&sheet) = sheets.get(b.image) {
                frame.draws.push((sheet, b.quads));
            }
        }
    }
}
