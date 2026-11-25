//! Frame trigger 8 of slot 1's Keyblade, the second one a Drive form holds
//! (Valor, Master, Final; FUN_14040dd70 case 8 -> FUN_1403c8280).
//!
//! The second Keyblade is a WEAPON object of its own, made and linked to
//! Sora's motion controller like slot 0's (FUN_1403ef750 -> FUN_1403c8e90),
//! so FUN_1403c8cd0 starts Sora's motion slot on it too: its own weapon
//! motion's triggers fire, through its own eight sound slots, and each start
//! fades them first (FUN_1403c8a40 -> FUN_1403c7300). A weapon-bank id plays
//! at the Keyblade in its own bank (FUN_1403dadf0, WEAPON class), placed at
//! its world matrix (FUN_1403b5b40), here slot 1's hand matrix
//! (`keyblade_origin`).
use super::motion_sound::Owner;
use super::{Game, SoundWeapon, keyblade_origin, object_sound};

/// Plays slot 1's triggers of clip pose `clip` passed after tick `from`
/// (None: from the start) up to `frame`.
pub fn play(game: &mut Game, clip: usize, from: Option<u32>, frame: u32) {
    let Some(poses) = game.clip_poses.get(clip) else {
        return;
    };
    let due: Vec<u32> = poses
        .sounds2
        .iter()
        .filter(|&&(at, _)| from.is_none_or(|f| at > f) && at <= frame)
        .map(|&(_, id)| id)
        .collect();
    if due.is_empty() {
        return;
    }
    let blade = keyblade_origin(game, 1).unwrap_or(game.sora.player.position);
    let weapon = SoundWeapon {
        at: blade,
        bank: game.sound_state.keyblade_banks[1],
    };
    for id in due {
        let (played, at) = object_sound(id, blade, Some(weapon));
        game.play_slot_sound_as(id, played, "swing2", Owner::Keyblade(1), at);
    }
}
