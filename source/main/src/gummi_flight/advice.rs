//! The opening's advice notice (FUN_14020ff40 states 0, 1 and 3): the page
//! `gummi::advice::pick` chooses from the save, shown on
//! `gumibattle/advice/<lang>/advice.lad` with its picture
//! (`visual::gummi_advice_notice`), and the ids seen, handed back to the
//! world map's save (FUN_1402c7e70).

use super::Flight;
use super::pause::{Picture, decode, stored_picture};
use bevy::prelude::*;
use data::path_lookup::Library;
use data::sprite_sequence::Sequence;
use visual::gummi_advice_notice::AdviceNotice;
use visual::overlay::Ui2dFrame;
use visual::world_map_menu::Sheet;

const LAYOUT: &str = "gumibattle/advice/us/advice.lad";

/// The notice picked for this flight: its record, the layout, the window and
/// its picture (to upload, then its slot on the 2D layer).
pub struct Notice {
    pub record: gummi::advice::Advice,
    seqs: Vec<Sequence>,
    pub window: AdviceNotice,
    picture: Option<Picture>,
    slot: Option<usize>,
}

/// FUN_14020ff40 state 0's pick (FUN_140233a40), with FUN_14023ccc0's
/// files. No notice when either file is missing.
pub fn load(
    library: &mut Library,
    save: Option<&[u8]>,
    flight: gummi::advice::Flight,
) -> Option<Notice> {
    let records = gummi::advice::read(&library.read("gumibattle/advice.bin").ok()?);
    let empty = [];
    let record = *gummi::advice::pick(&records, save.unwrap_or(&empty), flight)?;
    let layout = data::menu_layout::read_layd(&library.read(LAYOUT).ok()?).ok()?;
    let picture = decode(&stored_picture(library, u8::try_from(record.id).ok()?)?)?;
    Some(Notice {
        record,
        seqs: layout.sequences,
        window: AdviceNotice::default(),
        picture: Some(picture),
        slot: None,
    })
}

/// The opening's steps for the notice: shown at state 1's end, closed and
/// marked seen by state 3's Decide.
pub fn step(f: &mut Flight, step: gummi::goal::OpeningStep) {
    use gummi::goal::OpeningStep;
    let Some(n) = f.advice.as_mut() else {
        return;
    };
    match step {
        OpeningStep::Notice => n.window.show(),
        OpeningStep::NoticeClosed => {
            n.window.close();
            let id = n.record.id;
            if !f.advice_seen.contains(&id) {
                f.advice_seen.push(id);
            }
        }
        _ => return,
    }
    let (tick, id, page) = (f.tick, n.record.id, n.record.page);
    f.log.push(
        serde_json::json!({"event":"gummi_advice_notice","tick":tick,
        "step":format!("{step:?}"),"id":id,"page":page}),
    );
}

/// One frame of the window.
pub fn tick(f: &mut Flight) {
    let Some(n) = f.advice.as_mut() else {
        return;
    };
    let sounds = n.window.tick(&n.seqs);
    f.sounds.extend(sounds);
}

/// The window on the 2D layer, its picture as image 0.
pub fn draw(
    mut flight: ResMut<Flight>,
    frame: Option<ResMut<Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(mut frame), Some(n)) = (frame, flight.advice.as_mut()) else {
        return;
    };
    if !n.window.is_open() {
        return;
    }
    if let Some(p) = n.picture.take() {
        n.slot = Some(frame.add_sheet(&mut images, p.rgba, p.size, p.scale));
    }
    let font = visual::field_command_menu::Font {
        widths: &[],
        pad: 0,
    };
    for (sheet, quads) in n.window.draw(&n.seqs, &font) {
        if let (Sheet::Image(0), Some(to)) = (sheet, n.slot) {
            frame.draws.push((to, quads));
        }
    }
}
