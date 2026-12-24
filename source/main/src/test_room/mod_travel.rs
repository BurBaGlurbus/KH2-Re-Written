//! Host API 1.6 `travel` / `travel_world_map` in the field: a code mod
//! takes Sora where another player went. A room of the same world is
//! reached as the debug menu's warp does; another world as a door to it
//! does (the field starts there with the party settled, T324), either by the
//! programs the mod names (1.21) or the story's own; the world map as a
//! world point's World Map does. [rewrite design: the original
//! has no mods]

use super::camp_menu::CampRes;
use super::debug_menu::warp_with;
use super::game_save;
use super::room_area::{AreaRes, Transition};
use super::room_state::Game;
use super::{Stage, mod_hooks::ModHooks};
use bevy::prelude::*;
use code_mods::session::{self, Travel};
use visual::fade::Fade;

/// Takes a travel a mod asked for, when the field can go: no area change
/// under way and no menu up.
pub fn travel(
    hooks: Res<ModHooks>,
    mut game: ResMut<Game>,
    camp: Option<Res<CampRes>>,
    area: Option<ResMut<AreaRes>>,
) {
    let (Some(mut area), Some(camp)) = (area, camp) else {
        return;
    };
    if area.transition.is_some() || hooks.menu {
        return;
    }
    let here = (area.current.world, area.current.area);
    let Some(t) = session::take_travel(|_| true) else {
        return;
    };
    // A fallen player goes along on his feet, as he gets up when a fight is
    // over: the next room makes Sora anew, who would walk there with no HP.
    if !game.versus && game.sora.vitals.hp == 0 {
        let v = &mut game.sora.vitals;
        let half = v.target.max_hp / 2;
        super::game_over::stand(v, half);
    }
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"mod_travel","tick":tick,"to":format!("{t:?}"),
        "from":[here.0, here.1]}),
    );
    match t {
        Travel::WorldMap => game_save::jump_to_world_map(&mut game, &camp, Some(&area)),
        Travel::Area {
            world,
            area: place,
            entrance,
            programs,
        } if world == here.0 => warp_with(&mut area, (world, place, entrance), programs),
        Travel::Area {
            world,
            area: place,
            entrance,
            programs,
        } => {
            // As room_simulate's door to another world: black over 15,
            // then the field starts there (room_area's door dispatch).
            let mut fade = Fade::default();
            fade.fade_out(15, false);
            game.world_signals.door_out = Some(((world, place, entrance), programs));
            area.transition = Some(Transition {
                stage: Stage::Black,
                iris: None,
                fade,
                target: (world, place, entrance),
                arrival: None,
                job: None,
            });
        }
    }
}
