//! The sandbox's test setup: everything unlocked. Sora gets every ability
//! the installed tables can give him (level rows, bonus levels, form levels,
//! the development templates), every Drive form is owned and raised to its
//! top level (the form levels' own growth and abilities with it), Donald,
//! Goofy and each world's guest get every ability of their tables with the
//! AP to equip them, and the stock holds every consumable, material, weapon,
//! armor, accessory and summon charm, with each spell at its third tier.
//! [rewrite design for testing, not the campaign's unlock schedule: the
//! story's own saves and progression are untouched; only the sandbox and
//! the debug menu's "Unlock everything" row run it]
//!
//! It only adds: nothing held is taken away, so running it again (each
//! sandbox room start does) changes nothing but used-up stock.
use super::camp_load::{ELEMENT_ITEMS, KINGDOM_KEY};
use super::camp_menu::CampRes;
use super::room_state::Game;
use super::{ability_inventory, debug_menu, drive_room, party_room};
use bevy::prelude::*;
use data::item_table::Item;
use player::party_members;
use std::sync::Arc;

/// Stock counts the grant tops up to: consumables and materials as many as
/// the camp holds, armor and accessories one for each party slot, weapons
/// one.
const MANY: u8 = 99;
const GEAR: u8 = 4;
/// The spells' top tier (the element items' count).
const SPELL_TIER: u8 = 3;
/// A member's ability page lists 48 slots (`camp_menu::with_marks`).
const MEMBER_SLOTS: usize = 48;
/// Enough form EXP to pass every fmlv row.
const FORM_EXP: i32 = 10_000_000;

/// What `grant` added, for the debug menu's message and the log.
#[derive(Clone, Copy, Debug, Default)]
pub struct Granted {
    pub sora: usize,
    pub members: usize,
    pub forms: usize,
    pub items: usize,
}

/// The count the grant gives `item`, if any.
fn target(item: &Item, charms: &[u16]) -> Option<u8> {
    if charms.contains(&item.id) {
        return Some(1);
    }
    if ELEMENT_ITEMS.contains(&item.id) {
        return Some(SPELL_TIER);
    }
    // Unnamed or pictureless rows are the table's dummies; one-bit counts
    // (flags bit 0) are key items the story owns.
    if item.name == 0 || item.picture == 0 || item.flags & 1 != 0 {
        return None;
    }
    match item.kind {
        0 | 1 | 16 => Some(MANY),
        2..=13 => Some(1),
        14 | 15 => Some(GEAR),
        _ => None,
    }
}

/// Every ability of `character`'s tables into a member's record, and the AP
/// bonus (record +8) to equip them all.
pub fn member(
    save: &mut party_members::Save,
    character: u8,
    src: &party_room::ReloadSource,
) -> usize {
    let wanted = ability_inventory::member_full(&src.items, &src.battle, character);
    let added = ability_inventory::add_missing(&mut save.abilities, &wanted, MEMBER_SLOTS);
    let cost = ability_inventory::ap_cost(&save.abilities, &src.items);
    save.bonus[0] = save.bonus[0].max(cost.clamp(0, 255) as u8);
    added
}

/// Every Drive form owned and at its top level: the form's starting
/// abilities first (a save written with no form record has none), then the
/// level-ups as Sora's form EXP gives them (`Forms::add_exp`), which move
/// the form's and Sora's growth abilities up as they go.
fn forms(game: &mut Game) -> usize {
    let Some(d) = game.drive.as_mut() else {
        return 0;
    };
    let src = Arc::clone(&d.src);
    for f in drive_room::ROOM_FORMS {
        if !d.forms.owned[f as usize] {
            d.forms.obtain(f, KINGDOM_KEY);
        }
    }
    let mut raised = 0;
    for f in drive_room::ROOM_FORMS {
        if let Some(r) = d.forms.record_mut(f)
            && let Some((_, start)) = src.starting.iter().find(|(form, _)| *form == f)
        {
            for &id in start {
                if !r.abilities.iter().any(|&s| s & 0x7fff == id & 0x7fff) {
                    r.add_ability(id & 0x7fff);
                }
            }
        }
        let ups = d.forms.add_exp(
            f,
            FORM_EXP,
            &src.fmlv,
            &mut game.sora_record.ability_slots,
            false,
        );
        raised += ups.len();
    }
    raised
}

/// The grant on the field and, when there is one, the camp (which keeps its
/// own copy of Sora's slots and the stock).
pub fn grant(game: &mut Game, mut camp: Option<&mut CampRes>) -> Granted {
    let mut out = Granted::default();
    let Some(src) = game.party_state.party_reload.clone() else {
        return out;
    };
    if game.sora_record.ability_slots.len() < 80 {
        game.sora_record.ability_slots.resize(80, 0);
    }
    out.forms = forms(game);
    // Sora: the development inventory with the bonus levels' abilities; the
    // plain one if the whole set no longer fits his 80 slots.
    let full = ability_inventory::load_full(&src.items, &src.battle)
        .map(|i| i.slots)
        .unwrap_or_else(|_| game.sora_record.ability_source.inventory.slots.clone());
    out.sora = ability_inventory::add_missing(&mut game.sora_record.ability_slots, &full, 80);
    player::forms::merge_growth(&mut game.sora_record.ability_slots);
    if let Some(c) = camp.as_deref_mut() {
        c.ability_slots.clone_from(&game.sora_record.ability_slots);
        let cost = ability_inventory::ap_cost(&game.sora_record.ability_slots, &src.items);
        c.source.numbers.ap = c.source.numbers.ap.max(cost);
    }
    // The party in the field and the world's reserve.
    for i in 0..game.party.len() {
        let character = game.party[i].kind.character;
        out.members += member(&mut game.party[i].save, character, &src);
        let m = &mut game.party[i];
        m.abilities = party_room::member_abilities(&game.sora_record.ability_source, &m.save);
    }
    if let Some(r) = game.party_state.reserve.as_mut() {
        out.members += member(&mut r.save, r.character, &src);
    }
    // The stock, raised to its counts (never lowered).
    let charms: Vec<u16> = game
        .limits
        .second_deck
        .as_ref()
        .map(|sd| sd.summons.iter().map(|s| s.charm).collect())
        .unwrap_or_default();
    for item in &src.items {
        let Some(want) = target(item, &charms) else {
            continue;
        };
        let held =
            |stock: &std::collections::BTreeMap<u16, u8>| stock.get(&item.id).copied().unwrap_or(0);
        let field = game.items.as_ref().map(|it| held(&it.stock));
        let kept = camp.as_deref().map(|c| held(&c.stock));
        if field.max(kept).unwrap_or(0) >= want {
            continue;
        }
        out.items += 1;
        if ELEMENT_ITEMS.contains(&item.id) {
            let t = ELEMENT_ITEMS
                .iter()
                .position(|&e| e == item.id)
                .unwrap_or(0);
            debug_menu::set_spell_tier(game, camp.as_deref_mut(), t as u8, want);
            continue;
        }
        if let Some(it) = game.items.as_mut() {
            it.stock.insert(item.id, want);
        }
        if let Some(c) = camp.as_deref_mut() {
            c.stock.insert(item.id, want);
        }
    }
    let slots = game.sora_record.ability_slots.clone();
    drive_room::rebuild_abilities(game, Some(&slots));
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"unlock_all","tick":tick,"sora":out.sora,
        "members":out.members,"form_levels":out.forms,"items":out.items}),
    );
    out
}

/// The sandbox's grant, once, on the room's first field tick (after the
/// loaded game and the camp have taken the hand-off save).
pub fn sandbox_start(mut game: ResMut<Game>, camp: Option<ResMut<CampRes>>, mut done: Local<bool>) {
    if *done || !crate::sandbox::on() {
        return;
    }
    *done = true;
    let mut camp = camp;
    grant(&mut game, camp.as_deref_mut());
}
