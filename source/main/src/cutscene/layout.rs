//! SeqLayout (0x3D): an event's 2D layouts, Twilight Town's day and place
//! cards (`tt_telop`) and the story recaps' pages. A record starts its
//! layout's scene once (FUN_140167720 -> FUN_1402ec3b0, a Tz::Layout with
//! no next scene that deletes itself at the scene's end, update
//! FUN_1402ec5a0); `event::layouts` resolves the records to their files.
use super::{Event, Pause};
use bevy::prelude::*;
use data::menu_layout::LayoutTask;
use visual::menu_screen::{self, Menu2ld};
use visual::overlay::Ui2dFrame;

/// The event's layout files and the scenes playing.
#[derive(Resource)]
pub struct Layouts {
    /// (name, file, a sheet per image).
    files: Vec<(String, Menu2ld, Vec<usize>)>,
    cues: Vec<event::layouts::LayoutCue>,
    next: usize,
    /// (file index, its task), in start order (the later one drawn above
    /// [I: same priority 0x12c0, so creation order]).
    running: Vec<(usize, LayoutTask)>,
}

impl Layouts {
    pub fn new(files: Vec<(String, Menu2ld)>, timeline: &event::Timeline) -> Self {
        Self {
            files: files.into_iter().map(|(n, m)| (n, m, Vec::new())).collect(),
            cues: event::layouts::cues(&timeline.other),
            next: 0,
            running: Vec::new(),
        }
    }
}

/// Each layout image on its own sheet (an image without a picture gets an
/// empty one, so the indices line up).
pub fn setup(
    mut layouts: ResMut<Layouts>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    for (_, menu, sheets) in &mut layouts.files {
        for k in 0..menu.image_sizes.len() {
            let sheet = match menu.replacements.get_mut(k).and_then(Option::take) {
                Some(t) => frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale),
                None => frame.add_sheet(&mut images, vec![0; 4], [1, 1], 1.),
            };
            sheets.push(sheet);
        }
    }
}

/// One 60 Hz tick: records due by the event frame start their scene (the
/// task plays from its next update), then every task steps once and the
/// finished ones go. The tasks are not the event clock's: they run on
/// while a balloon holds the clock, and stand while the pause list is open
/// [I: the pause holds the event's tasks].
pub fn tick(mut layouts: ResMut<Layouts>, mut event: ResMut<Event>, pause: Res<Pause>) {
    if pause.menu.is_some() || event.finished {
        return;
    }
    let l = &mut *layouts;
    while let Some(cue) = l.cues.get(l.next) {
        if cue.frame as f32 > event.frame {
            break;
        }
        l.next += 1;
        let file = l.files.iter().position(|(n, ..)| *n == cue.name);
        let started = file.filter(|&i| cue.scene < l.files[i].1.layout.scenes.len());
        if let Some(i) = started {
            l.running
                .push((i, LayoutTask::new(&l.files[i].1.layout, cue.scene)));
        }
        let (tick, frame) = (event.tick, event.frame);
        event
            .log
            .push(serde_json::json!({"event":"event_layout","tick":tick,
            "frame":frame,"cue":cue.frame,"name":cue.name,"scene":cue.scene,
            "started":started.is_some()}));
    }
    for (i, task) in &mut l.running {
        task.update(&l.files[*i].1.layout, 1.);
    }
    l.running.retain(|(_, t)| !t.dead);
}

/// The playing scenes' quads.
pub fn compose(layouts: &Layouts, frame: &mut Ui2dFrame) {
    for (i, task) in &layouts.running {
        let (_, menu, sheets) = &layouts.files[*i];
        for b in menu_screen::draw(menu, task, [0, 0]) {
            if let Some(&sheet) = sheets.get(b.image) {
                frame.draws.push((sheet, b.quads));
            }
        }
    }
}
