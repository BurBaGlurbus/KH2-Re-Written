//! The flight's HUD (`visual::gummi_hud`) on `gumibattle/sprite/us/sprite.bar`,
//! stepped with the flight's tick and laid on the 2D layer.

use super::{Flight, destroyed_count};
use bevy::prelude::*;
use data::{path_lookup::Library, probe_source::ProbeSource};
use visual::gummi_hud::{FlightHud, Numbers};
use visual::menu_screen::Menu2ld;
use visual::overlay::Ui2dFrame;

/// The sprite set FUN_1401f3270's system loads (the result panel's).
const SPRITES: &str = "gumibattle/sprite/us/sprite.bar";

#[derive(Resource, Default)]
pub struct Hud {
    menu: Option<Menu2ld>,
    hud: FlightHud,
    /// Each image's sheet on the 2D layer, once uploaded.
    sheets: Option<Vec<Option<usize>>>,
}

pub fn load(source: &ProbeSource, library: &Library) -> Hud {
    let menu = library
        .find(SPRITES)
        .ok_or_else(|| format!("{SPRITES} is not in the installed packages").into())
        .and_then(|f| visual::menu_screen::load(source, f.index, f.ordinal, f.name_hash));
    match menu {
        Ok(menu) => Hud {
            menu: Some(menu),
            ..Hud::default()
        },
        Err(e) => {
            eprintln!("Gummi HUD unavailable: {e}");
            Hud::default()
        }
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

pub fn draw(
    flight: Res<Flight>,
    mut hud: ResMut<Hud>,
    frame: Option<ResMut<Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(mut frame), true) = (frame, hud_open(&flight)) else {
        return;
    };
    let Hud { menu, hud, sheets } = &mut *hud;
    let Some(menu) = menu.as_mut() else {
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
    for (k, quads, mask) in hud.draw(&menu.layout.sequences) {
        if let Some(Some(sheet)) = sheets.get(k) {
            match mask {
                Some(mask) => frame.push_masked(*sheet, quads, mask),
                None => frame.draws.push((*sheet, quads)),
            }
        }
    }
}
