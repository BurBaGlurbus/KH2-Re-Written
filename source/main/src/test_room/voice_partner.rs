//! The partner's name in a battle line: a `vtbl` sound index of -3
//! (FUN_1403cdb60).
//!
//! FUN_1403d69b0 / FUN_1403d5180 hand the pick a partner character: the
//! object of the speaker's target struct (obj+0xbf8, the battle object's
//! target: its handle, collision index, a second handle and the kind at
//! +0xc04; FUN_1403bda50 clears it) when that object is in the field
//! (FUN_1403ba720) and is not the speaker, else 0. Its character is the
//! objentry's +0x4c (FUN_1403b5b20: 1 Sora in every form, 2 Donald, 3 Goofy,
//! 4..15 the world partners, enemies 1000 and up).
//!
//! The -3 sound becomes the index of the partner's name in the speaker's
//! voice bank: rejected for the speaker itself, for character 5 (Auron)
//! on either side while none of story flags 0x184c / 0x180c / 0x182e is
//! set, and for anything outside 1..15 (so no enemy); 1..3 give 0..2, 4..14
//! give 3 and 15 gives 4. A rejected -3 is skipped like any other negative
//! index (its weight is not drawn against).
//!
//! What fills the target struct:
//! * A member (FRIEND AI): the item use (FUN_1401b7d90) and the spell act
//!   (FUN_1401b7e50) put their target object there (FUN_1403bee60), so a
//!   Cure on another member or an item given names that one; the member's
//!   targeting (FUN_1401b8910, FUN_1401b8070) clears it or puts an enemy
//!   there.
//! * Sora (PLAYER): a command copies its target struct there
//!   (FUN_1403d6fc0), and a limit's start fills an empty one with the
//!   nearest target shape (FUN_1403c5170 -> FUN_1403aa560 ->
//!   FUN_1403be4b0). [I] In the room his commands aim at enemies or at
//!   himself, so his partner stays 0 and his -3 lines are skipped.
//! * A Drive form's swap moves every battle object's struct from the old
//!   Sora to the new one (FUN_1403bd2e0), so a member naming Sora keeps
//!   doing so.
use super::party_room::MemberRt;
use super::{AreaRes, Game};
use bevy::prelude::*;

/// The story flags that let character 5 (Auron) be named or name (any one).
pub const STORY_FLAGS: [u32; 3] = [0x184c, 0x180c, 0x182e];
/// Character 5 (P_HE000).
const AURON: u8 = 5;

/// FUN_1403cdb60's -3 case: the sound index naming `partner` in
/// `speaker`'s bank, None when it is rejected. `story`: any of
/// [`STORY_FLAGS`] is set.
pub fn sound(speaker: u8, partner: u8, story: bool) -> Option<i8> {
    if partner == speaker || (!story && (speaker == AURON || partner == AURON)) {
        return None;
    }
    match partner {
        1..=3 => Some(partner as i8 - 1),
        4..=14 => Some(3),
        15 => Some(4),
        _ => None,
    }
}

/// The member's target struct's character: while a Cure or an item use
/// runs, its party slot (0 Sora, k the k-th member; the member itself gives
/// 0, FUN_1403d69b0's "not the speaker"); otherwise 0, since the member's
/// targeting (FUN_1401b8910, `party_style::Targeting`) clears the struct or
/// holds an enemy there (character 1000 and up, which the pick rejects).
/// [I] Exactly when the targeting takes the struct back after an act was
/// not traced. `slots`: each party slot's character.
pub fn aim_member(m: &mut MemberRt, index: usize, slots: &[u8]) {
    let slot = m.follower.attack.and_then(|a| match (a.spell, a.item) {
        (Some(player::party_members::Spell::Cure), _) => Some(a.heal as usize),
        (_, Some((_, target))) => Some(target as usize),
        _ => None,
    });
    let partner = slot
        .filter(|&s| s != index + 1)
        .and_then(|s| slots.get(s).copied())
        .unwrap_or(0);
    if let Some(v) = m.voices.as_mut() {
        v.partner = partner;
    }
}

/// Each party slot's character: Sora (1, whatever his form), then the
/// members in order.
pub fn slot_characters(party: &[MemberRt]) -> Vec<u8> {
    std::iter::once(1)
        .chain(party.iter().map(|m| m.kind.character))
        .collect()
}

/// FUN_14039a980 of [`STORY_FLAGS`] for every speaker's pick: the area's
/// story flags, all clear outside a game area.
pub fn story_flags(mut game: ResMut<Game>, area: Option<Res<AreaRes>>) {
    let story = area.is_some_and(|a| {
        let p = a.source.progress();
        STORY_FLAGS.iter().any(|&f| p.test(f))
    });
    let stale = game.voices.as_ref().is_some_and(|v| v.story != story)
        || game
            .party
            .iter()
            .any(|m| m.voices.as_ref().is_some_and(|v| v.story != story));
    if !stale {
        return;
    }
    if let Some(v) = game.voices.as_mut() {
        v.story = story;
    }
    for m in &mut game.party {
        if let Some(v) = m.voices.as_mut() {
            v.story = story;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_partner_names_by_character() {
        // Donald naming Sora, Goofy and himself.
        assert_eq!(sound(2, 1, false), Some(0));
        assert_eq!(sound(2, 3, false), Some(2));
        assert_eq!(sound(2, 2, false), None);
        // No partner (0), an enemy and anything past 15.
        assert_eq!(sound(2, 0, true), None);
        assert_eq!(sound(1, 16, true), None);
        assert_eq!(sound(1, 200, true), None);
        // The world partners share index 3; 15 has its own.
        assert_eq!(sound(1, 4, false), Some(3));
        assert_eq!(sound(1, 14, false), Some(3));
        assert_eq!(sound(1, 15, false), Some(4));
    }

    /// A synthetic `vtbl` of one row: Donald's line 3, the partner at
    /// weight 100, then two unweighted sounds.
    fn donald_row() -> Vec<u8> {
        let mut b = vec![0u8; 4];
        b.extend(1u32.to_le_bytes());
        b.extend([2, 3, 1, 0]);
        for (s, w) in [(-3i8, 100i8), (13, 0), (14, 0), (-1, 0), (-1, 0)] {
            b.extend([s as u8, w as u8]);
        }
        b
    }

    #[test]
    fn a_minus_three_sound_names_the_partner_or_falls_through() {
        let mut v = super::super::drive_room::Voices::read(&donald_row(), 20).unwrap();
        // Healing Sora: his name (index 0) at the row's priority.
        v.partner = 1;
        assert_eq!(v.pick_line(2, 3), Some((20_000, 1)));
        v.partner = 3;
        assert_eq!(v.pick_line(2, 3), Some((20_002, 1)));
        // No partner: the weight is not drawn against and an unweighted
        // sound plays.
        v.partner = 0;
        for _ in 0..8 {
            let (id, _) = v.pick_line(2, 3).unwrap();
            assert!(id == 20_013 || id == 20_014, "{id}");
        }
    }

    #[test]
    fn auron_is_named_only_after_the_story_flags() {
        assert_eq!(sound(1, 5, false), None);
        assert_eq!(sound(5, 1, false), None);
        assert_eq!(sound(1, 5, true), Some(3));
        assert_eq!(sound(5, 1, true), Some(0));
    }
}
