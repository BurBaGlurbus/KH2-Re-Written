//! The flight's pause (FUN_1401e2110 -> mode 0x33): Start while the ship
//! plays opens `visual::gummi_pause` on `file/us/gm_ps.2ld`; the flight
//! holds until it closes. Its settings stay with the flight (FUN_1401e2080
//! writes them back to DAT_1409ba860).

use super::Flight;
use bevy::prelude::*;
use data::{path_lookup::Library, probe_source::ProbeSource};
use visual::gummi_pause::{AdvicePage, CHOICE_TEXTS, Choice, PICTURE_SHEET, PauseMenu, TEXTS};
use visual::menu_screen::Menu2ld;
use visual::overlay::Ui2dFrame;
use visual::world_map_menu::Sheet;

const MENU: &str = "file/us/gm_ps.2ld";

/// FUN_1401e2110 opens the menu on logical 0x2 (Start).
pub const PAUSE_BUTTON: u64 = 0x2;
/// FUN_1405374a0(0x1800) at the open: the stream at 0x1800 of 0x3fff;
/// FUN_1401e2080 sets 0x3fff back on Continue.
pub const MUSIC_LOW: f32 = 0x1800 as f32 / 0x3fff as f32;

/// The Advice Log's texts: its title and the page label.
const ADVICE_TEXTS: [u32; 2] = [0x4903, 0x4906];

/// An Advice Log page's picture as stored: the remaster's picture (bytes,
/// declared length) and the original IMGD's width, or the original IMGD
/// when there is no remaster one.
pub(super) enum Stored {
    Hd(Vec<u8>, usize, u16),
    Original(Vec<u8>),
}

/// A decoded picture: RGBA, size, HD texels per original texel.
pub(super) struct Picture {
    pub(super) rgba: Vec<u8>,
    pub(super) size: [u32; 2],
    pub(super) scale: f32,
}

#[derive(Resource, Default)]
pub struct Pause {
    menu: Option<Menu2ld>,
    texts: Vec<Vec<u8>>,
    list: Option<PauseMenu>,
    sheets: Option<Vec<Option<usize>>>,
    /// The Advice Log's pages (`gumibattle/advice.bin`) and their pictures
    /// by number, kept encoded until shown.
    pages: Vec<AdvicePage>,
    pictures: std::collections::HashMap<u8, Stored>,
    /// The picture to upload, and the 2D layer's slot it goes in.
    picture: Option<Picture>,
    picture_slot: Option<usize>,
}

/// `gumibattle/advice/us/advice_%03d.imz` (FUN_1402ef430's name) as stored:
/// the first IMGD's remaster picture, or the IMGD itself.
pub(super) fn stored_picture(library: &mut Library, id: u8) -> Option<Stored> {
    let name = format!("gumibattle/advice/us/advice_{id:03}.imz");
    let bytes = library.read(&name).ok()?;
    let imgd = data::menu_layout::read_imgz(&bytes)
        .ok()?
        .into_iter()
        .next()?;
    let width = data::image_structure::read_imgd_header(imgd).ok()?.width;
    match library
        .read_replacements(&name)
        .ok()
        .and_then(|mut r| r.pop())
    {
        Some(r) => Some(Stored::Hd(
            r.bytes,
            r.metadata.declared_decompressed_length as usize,
            width,
        )),
        None => Some(Stored::Original(imgd.to_vec())),
    }
}

pub(super) fn decode(stored: &Stored) -> Option<Picture> {
    match stored {
        Stored::Hd(bytes, length, width) => {
            let d = data::hd_image::decode_hd_image(bytes, *length).ok()?;
            Some(Picture {
                scale: (d.width as f32 / f32::from((*width).max(1))).max(1.),
                size: [d.width, d.height],
                rgba: d.pixels_rgba,
            })
        }
        Stored::Original(imgd) => {
            let (w, h, rgba) = data::imgd_write::rgba(imgd).ok()?;
            Some(Picture {
                rgba,
                size: [w, h],
                scale: 1.,
            })
        }
    }
}

/// `save`'s seen-advice bits list their pages (FUN_1402f0e20); `notice`,
/// the opening's advice, is listed too once it has shown.
pub fn load(
    source: &ProbeSource,
    library: &mut Library,
    save: Option<&[u8]>,
    notice: Option<u32>,
) -> Pause {
    let find = |name: &str| {
        library
            .find(name)
            .map(|f| (f.index, f.ordinal, f.name_hash))
    };
    let menu = find(MENU)
        .ok_or_else(|| format!("{MENU} is not in the installed packages").into())
        .and_then(|(i, o, h)| visual::menu_screen::load(source, i, o, h));
    let ids: Vec<u32> = TEXTS
        .iter()
        .chain(CHOICE_TEXTS.iter().flatten())
        .chain(&ADVICE_TEXTS)
        .copied()
        .collect();
    // The texts are gumi.bar's, else sys.bar's.
    let read = |name: &str| {
        find(name)
            .and_then(|(i, o, h)| visual::hud::load_messages_optional(source, i, o, h, &ids).ok())
            .unwrap_or_default()
    };
    let (gumi, sys) = (read("msg/us/gumi.bar"), read("msg/us/sys.bar"));
    let texts = (0..ids.len())
        .map(|k| {
            gumi.get(k)
                .cloned()
                .flatten()
                .or_else(|| sys.get(k).cloned().flatten())
                .unwrap_or_default()
        })
        .collect();
    let pages = library
        .read("gumibattle/advice.bin")
        .map(|b| {
            visual::gummi_pause::advice_pages(&b, |id| {
                notice == Some(id) || save.is_some_and(|s| gummi::advice::seen(s, id))
            })
        })
        .unwrap_or_default();
    let pictures = pages
        .iter()
        .filter_map(|p| Some((p.id, stored_picture(library, p.id)?)))
        .collect();
    match menu {
        Ok(menu) => Pause {
            menu: Some(menu),
            texts,
            pages,
            pictures,
            ..Pause::default()
        },
        Err(e) => {
            eprintln!("Gummi pause menu unavailable: {e}");
            Pause::default()
        }
    }
}

/// The menu for one tick while the flight is paused.
pub fn tick(mut flight: ResMut<Flight>, mut pause: ResMut<Pause>) {
    let f = &mut *flight;
    if !f.paused {
        return;
    }
    let Pause {
        menu,
        texts,
        list,
        pages,
        pictures,
        picture,
        ..
    } = &mut *pause;
    let Some(menu) = menu.as_ref() else {
        // No menu to show: the pause closes as Continue.
        f.paused = false;
        f.music_level = Some(1.);
        return;
    };
    let seqs = &menu.layout.sequences;
    let list = list.get_or_insert_with(|| {
        let text = |k: usize| texts.get(k).cloned().unwrap_or_default();
        let mut list = PauseMenu::new(
            seqs,
            std::array::from_fn(text),
            std::array::from_fn(|s| std::array::from_fn(|k| text(TEXTS.len() + s * 2 + k))),
            f.settings,
            f.level,
        );
        let advice = TEXTS.len() + CHOICE_TEXTS.len() * 2;
        list.set_advice(pages.clone(), text(advice), text(advice + 1));
        list
    });
    f.pause_frames += 1;
    // [Tour aid] KH2RW_GUMMI_PAUSE_KEYS=<frame>:<pad bits>,...: pressed on
    // that frame of the pause (1 is its first).
    let extra = visual::env::var("KH2RW_GUMMI_PAUSE_KEYS").map_or(0, |v| {
        v.split(',')
            .filter_map(|p| {
                let (t, b) = p.split_once(':')?;
                let b = b.trim().trim_start_matches("0x");
                (t.trim().parse::<u64>().ok()? == f.pause_frames)
                    .then(|| u64::from_str_radix(b, 16).ok())?
            })
            .fold(0, |a, b| a | b)
    });
    let before = (list.cursor, list.settings, list.advice_index());
    let sounds = list.tick(seqs, f.pad.pressed | extra, f.pad.repeat | extra);
    f.sounds.extend(sounds);
    // The Advice Log's next picture (FUN_1402e3a00(6, ..) -> FUN_1402ef1d0).
    if let Some(id) = list.picture_wanted() {
        *picture = pictures.get(&id).and_then(decode);
        f.log
            .push(serde_json::json!({"event":"gummi_advice_picture",
            "frame":f.pause_frames,"page":id,"decoded":picture.is_some(),
            "size":picture.as_ref().map(|p| p.size)}));
        list.picture_loaded(seqs);
    }
    if (list.cursor, list.settings, list.advice_index()) != before {
        f.log.push(serde_json::json!({"event":"gummi_pause_menu",
            "frame":f.pause_frames,"cursor":list.cursor,"advice":list.advice_index(),
            "settings":format!("{:?}", list.settings)}));
    }
    let Some(choice) = list.result else {
        return;
    };
    // FUN_1401e2080: the settings back; Continue raises the stream again,
    // the others end the flight through the mode system.
    f.settings = list.settings;
    f.ship.y_reverse = f.settings.y_reverse;
    pause.list = None;
    pause.picture = None;
    f.paused = false;
    f.log.push(
        serde_json::json!({"event":"gummi_pause_closed","tick":f.tick,
        "frames":f.pause_frames,"choice":format!("{choice:?}"),
        "settings":format!("{:?}", f.settings)}),
    );
    if choice == Choice::Continue {
        f.music_level = Some(1.);
    } else {
        f.quit = Some(choice);
        f.finished = true;
    }
}

/// The menu on the 2D layer over the HUD, its text in the system font.
pub fn draw(
    mut pause: ResMut<Pause>,
    mut hud: ResMut<super::hud::Hud>,
    frame: Option<ResMut<Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut frame) = frame else {
        return;
    };
    let Pause {
        menu,
        list,
        sheets,
        picture,
        picture_slot,
        ..
    } = &mut *pause;
    let (Some(menu), Some(list)) = (menu.as_mut(), list.as_ref()) else {
        return;
    };
    let sheets = sheets.get_or_insert_with(|| {
        (0..menu.image_sizes.len())
            .map(|k| {
                let t = menu.replacements.get_mut(k).and_then(Option::take)?;
                Some(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale))
            })
            .collect()
    });
    // A new Advice Log picture takes the slot of the last one.
    if let Some(p) = picture.take() {
        let slot = frame.add_sheet(&mut images, p.rgba, p.size, p.scale);
        if let Some(old) = *picture_slot {
            let sheet = frame.sheets.pop().expect("the sheet just added");
            let previous = frame.sheets[old].image.id();
            frame.rebind(old, sheet);
            images.remove(previous);
        } else {
            *picture_slot = Some(slot);
        }
    }
    let (font_sheet, widths) = hud.font(&mut frame, &mut images);
    let text_font = visual::field_command_menu::Font {
        widths: &widths,
        pad: 0,
    };
    for (sheet, quads) in list.draw(&menu.layout.sequences, &text_font) {
        let to = match sheet {
            Sheet::Image(PICTURE_SHEET) => *picture_slot,
            Sheet::Image(k) => sheets.get(k).copied().flatten(),
            Sheet::Font => font_sheet,
            _ => None,
        };
        if let Some(to) = to {
            frame.draws.push((to, quads));
        }
    }
}
