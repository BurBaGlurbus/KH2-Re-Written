//! The command menu's layout follows the world (FUN_140153ee0): each room
//! names `field2d/<lang>/<world><n>command.2dd` through its arif digit, and
//! a new name loads that file's 'comw' sheet and reloads the menu without
//! its intro (FUN_14015db50). The `--command-deck-tour` steps through every
//! installed layout instead.
use super::room_area::AreaRes;
use super::room_state::{Game, Hud, MenuState};
use super::{deck_tour, settings_room};
use bevy::prelude::*;
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use visual::hud;
use visual::hud::Sheet;

/// Loads a layout's sheet.
fn load(source: &ProbeSource, found: &data::path_lookup::Found) -> Result<Sheet, String> {
    hud::load(source, found.index, found.ordinal, found.name_hash, b"comw")
        .map_err(|e| e.to_string())
}

fn install(game: &mut Game, m: &mut MenuState, name: String, sheet: Result<Sheet, String>) {
    match sheet {
        Ok(sheet) => {
            m.sheet = sheet;
            m.menu.reload(&m.sheet.sequence);
            game.event(
                serde_json::json!({"event":"command_layout","tick":game.tick,
                "file":name,"groups":m.sheet.sequence.groups.len()}),
            );
        }
        Err(e) => {
            game.event(
                serde_json::json!({"event":"command_layout_error","tick":game.tick,
                "file":name,"error":e}),
            );
        }
    }
    // FUN_140153ee0 -> FUN_1401534b0: the world menus (config bit 6 clear,
    // FUN_1402e5380) keep the layout's style for the reaction-style labels.
    m.menu.layout_style = (game.config_flags >> 6 & 1 == 0)
        .then(|| visual::field_command_menu::layout_style(&name, true));
    m.layout = Some(name);
}

pub fn follow(
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    hud: Option<ResMut<Hud>>,
    settings: Option<Res<settings_room::SettingsRes>>,
    mut library: Local<Option<Library>>,
    mut painted: Local<Option<u8>>,
) {
    let Some(mut hud) = hud else { return };
    let Some(m) = hud.menu.as_mut() else { return };
    if game.tours.deck {
        // The tour's own layouts, from the selected source.
        let Some(code) = deck_tour::layout_at(game.tick) else {
            return;
        };
        let Some(settings) = settings else { return };
        let source = settings.source();
        if library.is_none() {
            *library = Library::open(source).ok();
        }
        let name = format!("field2d/{}/{code}command.2dd", m.language);
        let sheet = match library.as_ref().and_then(|l| l.find(&name)) {
            Some(found) => load(source, &found),
            None => Err("not installed".into()),
        };
        install(&mut game, m, name, sheet);
        hud.updated = true;
        return;
    }
    let Some(area) = area else { return };
    let (world, number) = (area.current.world, area.current.area);
    let name = area
        .source
        .command_layout(world, number, &m.language, false);
    // (A made world's own picture of the menu: the menu it borrows, painted
    // anew. Two worlds can borrow one menu, so the picture is followed too.)
    let own = data::worlds::made(world).and_then(|made| made.own.menu.map(|p| (made.index, p)));
    let wanted = own.as_ref().map(|(index, _)| *index);
    if m.layout.as_deref() == Some(name.as_str()) && *painted == wanted {
        return;
    }
    let mut sheet = match area.source.find(&name) {
        Some((found, source)) => load(source, &found),
        None => Err("not installed".into()),
    };
    if let (Ok(sheet), Some((index, picture))) = (sheet.as_mut(), own.as_ref()) {
        let on = sheet.repaint(picture);
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"command_menu_picture","tick":tick,
            "world":index,"on":on,"size":sheet.texture_size,"scale":sheet.texel_scale}),
        );
    }
    *painted = wanted;
    install(&mut game, m, name, sheet);
    hud.updated = true;
}
