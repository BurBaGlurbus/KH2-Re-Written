//! FUN_1403a5650, the "reset" an area load and an event's jump ask for: the
//! area script's op 0x1d at load (FUN_1403a24c0), every load's kind 0xb
//! (FUN_14039c860's last step), and an entry's sub-op 5 with its jump
//! (FUN_1403a46e0 -> FUN_140152990 -> FUN_140152a90).
//!
//! By kind (`DAT_1409acdd4` / `acdd5` say a Drive form is on):
//! - 0: nothing;
//! - 1: with a form on, as 2; without one, the heal alone;
//! - 2 and 0xc: `DAT_142ae9790 = 0`, the form ends (FUN_1403a5790), the heal;
//! - 0xa: the form ends, the heal;
//! - 4: with a form on, `DAT_142ae9790 = 0` and the form ends; 5 also sets
//!   `DAT_142a11400` bit 18 first; 6 does it whatever the form;
//! - 0xb: if the form is Antiform (6) it ends, and `DAT_142ae9790 = 0`;
//! - any other: the heal.
//!
//! The heal (FUN_1403c04c0 for characters 1 to 15, FUN_1403c2040,
//! FUN_1403c0860): MP back to its maximum with any MP Charge dropped, and HP
//! back to its maximum.
use super::drive_room;
use super::room_area::AreaRes;
use super::room_state::Game;
use bevy::prelude::*;

/// Antiform's form index (`DAT_1409acdd4`).
const ANTIFORM: u8 = 6;

fn form_on(game: &Game) -> bool {
    game.drive
        .as_ref()
        .is_some_and(|d| d.active || d.shown != 0 || d.change.is_some())
}

fn heal(game: &mut Game) {
    let v = &mut game.sora.vitals;
    v.hp = v.target.max_hp;
    let mp = &mut game.sora.player.mp;
    mp.remaining = 0.;
    mp.total = 0.;
    mp.cur = mp.max;
    for m in &mut game.party {
        // [I] A downed member's stats fill as the others' do; its object's
        // knock-out isn't undone here (FUN_1403c0860 only writes the stats).
        m.hp = m.max_hp;
        m.mp.remaining = 0.;
        m.mp.total = 0.;
        m.mp.cur = m.mp.max;
    }
}

/// FUN_1403a5650(kind). [U] `DAT_142ae9790` (FUN_140400830 clears it) and
/// `DAT_142a11400` bit 18 have no reader traced; they are left out.
pub fn apply(game: &mut Game, kind: i32) {
    let tick = game.tick;
    let form = form_on(game);
    let (end_form, heals) = match kind {
        0 => (false, false),
        1 => (form, true),
        2 | 0xc => (true, true),
        0xa => (true, true),
        4 | 5 => (form, false),
        6 => (true, false),
        0xb => (
            game.drive
                .as_ref()
                .is_some_and(|d| d.shown == ANTIFORM && form),
            false,
        ),
        _ => (false, true),
    };
    if end_form {
        drive_room::end_form(game);
    }
    if heals {
        heal(game);
    }
    if end_form || heals {
        game.event(
            serde_json::json!({"event":"area_reset","tick":tick,"kind":kind,
            "form_ended":end_form,"healed":heals}),
        );
    }
}

/// Once per area load: the load's own kind 0xb, then each op 0x1d the area
/// scripts ran.
pub fn tick(mut game: ResMut<Game>, area: Option<Res<AreaRes>>, mut seen: Local<Option<u32>>) {
    let Some(area) = area else {
        return;
    };
    if area.transition.is_some() || area.pending.is_some() || *seen == Some(area.loads) {
        return;
    }
    *seen = Some(area.loads);
    let kinds = area.current.state.setup.party_reset.clone();
    apply(&mut game, 0xb);
    for kind in kinds {
        apply(&mut game, kind as i32);
    }
}
