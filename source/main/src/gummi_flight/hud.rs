//! The flight's HUD (`visual::gummi_hud`) on `gumibattle/sprite/us/sprite.bar`,
//! stepped with the flight's tick and laid on the 2D layer.

use super::{Flight, destroyed_count};
use bevy::prelude::*;
use data::{path_lookup::Library, probe_source::ProbeSource};
use visual::gummi_hud::{FlightHud, Numbers};
use visual::gummi_result::{ResultEvent, ResultInput, ResultPanel};
use visual::menu_screen::Menu2ld;
use visual::overlay::Ui2dFrame;
use visual::world_map_menu::Sheet;

/// The sprite set FUN_1401f3270's system loads (the result panel's).
const SPRITES: &str = "gumibattle/sprite/us/sprite.bar";

#[derive(Resource, Default)]
pub struct Hud {
    menu: Option<Menu2ld>,
    hud: FlightHud,
    /// Each image's sheet on the 2D layer, once uploaded.
    sheets: Option<Vec<Option<usize>>>,
    /// The mission window of the opening (gb::MENU_RESULT), and whether it
    /// was opened already.
    window: Option<ResultPanel>,
    window_shown: bool,
    /// The route's name (sys `route_name`) and the system font the window's
    /// text draws with, and its sheet once uploaded.
    route_name: Vec<u8>,
    font: Option<visual::hud::SystemFont>,
    font_sheet: Option<usize>,
}

pub fn load(source: &ProbeSource, library: &Library, route: u8) -> Hud {
    let menu = library
        .find(SPRITES)
        .ok_or_else(|| format!("{SPRITES} is not in the installed packages").into())
        .and_then(|f| visual::menu_screen::load(source, f.index, f.ordinal, f.name_hash));
    let find = |name: &str| {
        library
            .find(name)
            .map(|f| (f.index, f.ordinal, f.name_hash))
    };
    let font = find("msg/us/fontimage.bar")
        .zip(find("msg/us/fontinfo.bar"))
        .and_then(|(image, info)| {
            visual::hud::load_system_font(source, image, info)
                .map_err(|e| eprintln!("Gummi window font unavailable: {e}"))
                .ok()
        });
    let id = ::world_map::gummi::route_name(route) & 0x7fff;
    let route_name = find("msg/us/sys.bar")
        .and_then(|(i, o, h)| visual::hud::load_messages_optional(source, i, o, h, &[id]).ok())
        .and_then(|mut t| t.pop().flatten())
        .unwrap_or_default();
    match menu {
        Ok(menu) => Hud {
            menu: Some(menu),
            route_name,
            font,
            ..Hud::default()
        },
        Err(e) => {
            eprintln!("Gummi HUD unavailable: {e}");
            Hud::default()
        }
    }
}

/// The mission window (FUN_1402378a0 states 4, 5 and 9) for one tick: it
/// opens with the opening's state 2 while the ship idles and fades out at
/// the launch or the skip. Its sounds go to the flight's list.
pub fn window_tick(mut flight: ResMut<Flight>, mut hud: ResMut<Hud>) {
    let f = &mut *flight;
    let Hud {
        menu,
        window,
        window_shown,
        route_name,
        ..
    } = &mut *hud;
    let Some(menu) = menu.as_ref() else {
        return;
    };
    let seqs = &menu.layout.sequences;
    if f.window && !*window_shown {
        *window_shown = true;
        let saved = f.saved.unwrap_or_default();
        let first = f.saved.is_none_or(|m| m.level == 1 && !m.cleared);
        // FUN_140238a30: a target while the saved rank is below the top.
        let target = f.rank.row.as_ref().and_then(|r| {
            (saved.rank < gummi::rules::max_rank(f.level))
                .then(|| gummi::rules::shown_threshold(saved.rank, &r.thresholds).max(0) as u32)
        });
        let kind = f.rank.row.as_ref().map_or(f.level - 1, |r| r.kind);
        *window = Some(ResultPanel::window(ResultInput {
            route_name: route_name.clone(),
            level: f.level,
            ex: f.ex,
            kind,
            run: gummi::Mission::default(),
            saved,
            first,
            target,
        }));
        f.log.push(
            serde_json::json!({"event":"gummi_window_open","tick":f.tick,
            "first":first,"kind":kind,"target":target,"saved_rank":saved.rank}),
        );
    }
    let Some(w) = window.as_mut() else {
        return;
    };
    if !f.window {
        w.close();
    }
    for e in w.tick(seqs, false) {
        let ResultEvent::Sound(id) = e;
        f.sounds.push(id);
    }
    if w.done {
        *window = None;
        f.log
            .push(serde_json::json!({"event":"gummi_window_closed","tick":f.tick}));
    }
}

/// The HUD task's frame (FUN_140211970) after the flight's.
pub fn tick(flight: Res<Flight>, mut hud: ResMut<Hud>) {
    let f = &*flight;
    let Hud { menu, hud, .. } = &mut *hud;
    let Some(menu) = menu.as_ref() else {
        return;
    };
    // FUN_1401e1ba0's phase 6: the HUD opens (FUN_140211b80) 30 ticks after
    // the opening.
    if !hud_open(f) {
        return;
    }
    // The flight's phase 0xe (the goal reached) or 10 (the ship destroyed)
    // closes the HUD (FUN_140211820).
    if (f.goal.is_some() || f.failure.is_some()) && !hud.closed() {
        hud.close();
        println!(
            "{}",
            serde_json::json!({"event":"gummi_hud_close","tick":f.tick})
        );
    }
    let n = Numbers {
        medal_value: f.medal.value,
        medal_tens: f.medal.tens,
        medal_risen: f.medal.flags & 2 != 0,
        destroyed: destroyed_count(f),
        score: f.score.value,
        hp: f.ship.hp.map(|h| (h.hp as i32, h.max)),
        hp_low: f.ship.hp.is_some_and(|h| h.low()),
        hits: f.ship.hits_taken,
        hit_kind: f.ship.hp.map_or(0, |h| h.kind),
        rank: f.rank.value,
        rank_steps: f.rank.steps,
        rank_first: f.rank.first_step,
    };
    hud.tick(
        &menu.layout.sequences,
        &n,
        [f.ship.offset[0], f.ship.offset[1]],
        1.,
    );
}

/// Whether the HUD has opened: [`gummi::goal::HUD_WAIT`] after the flight
/// started playing.
fn hud_open(f: &Flight) -> bool {
    f.playing_since
        .is_some_and(|t| f.tick as f32 > t as f32 + gummi::goal::HUD_WAIT)
}

/// Each image of the sprite set on the 2D layer, uploaded once.
fn upload<'a>(
    sheets: &'a mut Option<Vec<Option<usize>>>,
    menu: &mut Menu2ld,
    frame: &mut Ui2dFrame,
    images: &mut Assets<Image>,
) -> &'a Vec<Option<usize>> {
    sheets.get_or_insert_with(|| {
        (0..menu.image_sizes.len())
            .map(|k| {
                let t = menu.replacements.get_mut(k).and_then(Option::take)?;
                Some(frame.add_sheet(images, t.rgba, t.size, t.texel_scale))
            })
            .collect()
    })
}

impl Hud {
    /// The system font's sheet on the 2D layer (uploaded once) and its
    /// glyph widths.
    pub fn font(
        &mut self,
        frame: &mut Ui2dFrame,
        images: &mut Assets<Image>,
    ) -> (Option<usize>, Vec<u8>) {
        if self.font_sheet.is_none()
            && let Some(f) = self.font.as_mut()
        {
            self.font_sheet = Some(frame.add_sheet(
                images,
                std::mem::take(&mut f.rgba),
                f.size,
                f.texel_scale as f32,
            ));
        }
        let widths = self
            .font
            .as_ref()
            .map_or_else(Vec::new, |f| f.widths.clone());
        (self.font_sheet, widths)
    }
}

/// The mission window on the 2D layer, its text in the system font.
pub fn window_draw(
    mut hud: ResMut<Hud>,
    frame: Option<ResMut<Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut frame) = frame else {
        return;
    };
    let Hud {
        menu,
        sheets,
        window,
        font,
        font_sheet,
        ..
    } = &mut *hud;
    let (Some(menu), Some(w)) = (menu.as_mut(), window.as_ref()) else {
        return;
    };
    let sheets = upload(sheets, menu, &mut frame, &mut images);
    if font_sheet.is_none()
        && let Some(f) = font.as_mut()
    {
        *font_sheet = Some(frame.add_sheet(
            &mut images,
            std::mem::take(&mut f.rgba),
            f.size,
            f.texel_scale as f32,
        ));
    }
    let widths = font.as_ref().map_or(&[][..], |f| &f.widths[..]);
    let text_font = visual::field_command_menu::Font { widths, pad: 0 };
    for (sheet, quads) in w.draw(&menu.layout.sequences, &text_font) {
        let to = match sheet {
            Sheet::Image(k) => sheets.get(k).copied().flatten(),
            Sheet::Font => *font_sheet,
            _ => None,
        };
        if let Some(to) = to {
            frame.draws.push((to, quads));
        }
    }
}

pub fn draw(
    flight: Res<Flight>,
    mut hud: ResMut<Hud>,
    frame: Option<ResMut<Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(mut frame), true) = (frame, hud_open(&flight)) else {
        return;
    };
    let Hud {
        menu, hud, sheets, ..
    } = &mut *hud;
    let Some(menu) = menu.as_mut() else {
        return;
    };
    let sheets = upload(sheets, menu, &mut frame, &mut images);
    for (k, quads, mask) in hud.draw(&menu.layout.sequences) {
        if let Some(Some(sheet)) = sheets.get(k) {
            match mask {
                Some(mask) => frame.push_masked(*sheet, quads, mask),
                None => frame.draws.push((*sheet, quads)),
            }
        }
    }
}
