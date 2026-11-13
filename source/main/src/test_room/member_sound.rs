//! Frame trigger 8 of the party members' motions (FUN_14040dd70 case 8):
//! the member's own body motion and its weapon object's motion each play
//! through their object's eight sound slots (FUN_1403c8280, `motion_sound`).
//!
//! * The bank gate: with more than three parameters and p3 set, the trigger
//!   plays only when p0 is the trigger's own object's bank (obj+0xbb0's i16
//!   at +2; an object with no record never matches).
//! * FUN_1403c8280 plays through FUN_1403dadf0 at the object
//!   (FUN_1403b5b40): a member is of the PARTY class, so a weapon-bank id
//!   (500xxx) of its body motion plays at its slot-0 weapon in the weapon's
//!   bank; the weapon is of the WEAPON class and does the same with its own.
//!   The slot keeps the trigger's id.
//! * FUN_1403c8cd0 starts the owner's motion on the weapon's controller too,
//!   and each start runs FUN_1403c7300 first (FUN_1403c8a40): both objects'
//!   slot sounds fade out and their slots clear.
//! * A hidden object (+0x120 & 0x10080000, FUN_1403baa80) is not updated by
//!   FUN_1403bfd30, so its triggers do not fire; hiding it (FUN_1403b4700)
//!   clears its slots. A weapon put away is only not drawn (+0x124 bit 8,
//!   `WeaponDraw::shown`), which that gate does not read, so its motion's
//!   triggers still fire. A stopped object (FUN_1403baad0) runs only the
//!   slot refresh, so no trigger fires either; members are never stopped
//!   here (`sound_owner_seen`).
use super::motion_sound::Owner;
use super::party_room::MemberRt;
use super::{Game, object_sound};

/// What one member's scan raised since the room last played it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raised {
    /// The controller start (`Ctl::serial`) and frame of the last scan.
    seen: Option<(u32, f32)>,
    /// A new motion started since the last scan.
    pub started: bool,
    /// Trigger ids (p0 · 1000 + p1) of the body motion and of the weapon's.
    pub body: Vec<u32>,
    pub weapon: Vec<u32>,
}

/// FUN_14040dd70 case 8's id for a trigger's parameters, or None when the
/// bank gate holds it back (`bank`: the trigger's own object's sound bank).
pub fn trigger_id(params: &[u16], bank: Option<u16>) -> Option<u32> {
    let (&p0, &p1) = (params.first()?, params.get(1)?);
    let (p0, p1) = (p0 as i16, p1 as i16);
    if p0 < 0 || p1 < 0 {
        return None;
    }
    if params.len() > 3 && params[3] != 0 && bank.is_none_or(|b| i32::from(b) != i32::from(p0)) {
        return None;
    }
    Some(p0 as u32 * 1000 + p1 as u32)
}

/// Collects the triggers 8 the member's controller passed since the last
/// scan (all those up to the frame after a new start, the ones past the last
/// frame otherwise, and from the loop's return after a wrap), as
/// `motion_elements` does for trigger 1.
pub fn scan(m: &mut MemberRt) {
    let ctl = m.follower.ctl;
    let now = ctl.frame();
    let seen = m.motion_sounds.seen;
    let (body, weapon) = {
        let Some((data, _)) = m.shown() else {
            return;
        };
        let passed = |at: f32| match seen {
            Some((serial, last)) if serial == ctl.serial => {
                if now >= last {
                    at > last && at <= now
                } else {
                    at > last || (at >= data.loop_start as f32 && at <= now)
                }
            }
            _ => at <= now,
        };
        let body: Vec<u32> = data
            .events
            .frames
            .iter()
            .filter(|f| f.kind == 8 && passed(f.frame as i16 as f32))
            .filter_map(|f| trigger_id(&f.params, m.kind.body_bank))
            .collect();
        let weapon: Vec<u32> = data
            .weapon_sounds
            .iter()
            .filter(|f| passed(f.frame as i16 as f32))
            .filter_map(|f| trigger_id(&f.params, m.kind.weapon_bank))
            .collect();
        (body, weapon)
    };
    let raised = &mut m.motion_sounds;
    raised.started |= seen.is_some_and(|(s, _)| s != ctl.serial);
    raised.seen = Some((ctl.serial, now));
    raised.body.extend(body);
    raised.weapon.extend(weapon);
}

/// Plays what each member raised: a new motion fades both objects' slot
/// sounds first, then the body's triggers play at the member (a weapon-bank
/// id at its weapon) and the weapon's at the weapon, each through its own
/// object's slots.
pub fn play(game: &mut Game) {
    let tick = game.tick;
    for i in 0..game.party.len() {
        let m = &mut game.party[i];
        let raised = std::mem::take(&mut m.motion_sounds.body);
        let weapon_raised = std::mem::take(&mut m.motion_sounds.weapon);
        let started = std::mem::take(&mut m.motion_sounds.started);
        let origin = m.follower.position;
        let weapon = m.sound_weapon();
        let name = m.kind.name;
        if started {
            game.clear_slot_sounds(Owner::Member(i));
            game.clear_slot_sounds(Owner::MemberWeapon(i));
        }
        for id in raised {
            let (played, at) = object_sound(id, origin, weapon);
            game.play_slot_sound_as(id, played, "party_motion_se", Owner::Member(i), at);
            game.event(serde_json::json!({"event":"party_motion_se","tick":tick,
                "member":name,"object":"body","trigger":id,"id":played,"at":at,"origin":origin}));
        }
        let Some(w) = weapon else {
            continue;
        };
        for id in weapon_raised {
            let (played, at) = object_sound(id, w.at, Some(w));
            game.play_slot_sound_as(id, played, "party_weapon_se", Owner::MemberWeapon(i), at);
            game.event(serde_json::json!({"event":"party_motion_se","tick":tick,
                "member":name,"object":"weapon","trigger":id,"id":played,"at":at,"origin":origin}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bank_gate_holds_back_another_objects_bank() {
        // Two parameters: always plays.
        assert_eq!(trigger_id(&[2, 7], None), Some(2_007));
        // p3 clear: plays.
        assert_eq!(trigger_id(&[535, 1, 0, 0], Some(560)), Some(535_001));
        // p3 set: only for the object's own bank.
        assert_eq!(trigger_id(&[535, 1, 0, 1], Some(535)), Some(535_001));
        assert_eq!(trigger_id(&[535, 1, 0, 1], Some(560)), None);
        assert_eq!(trigger_id(&[535, 1, 0, 1], None), None);
        // Negative parameters play nothing.
        assert_eq!(trigger_id(&[0xffff, 1], None), None);
        assert_eq!(trigger_id(&[5], None), None);
    }
}
