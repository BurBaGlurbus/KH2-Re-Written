//! Development inventory derived from installed Sora templates and rewards.
//! Granting these now is a test-room choice, not the campaign unlock schedule.
use super::room_load::bar_entry;
use data::{battle_tables, item_table::Item};
use player::abilities;
use std::collections::BTreeMap;
use visual::pause_menu;

pub struct Inventory {
    pub slots: Vec<u16>,
    pub ap: i32,
    /// Normal Sora's available tiers in each growth family (no form-only MAX).
    pub growth: [Vec<u16>; 5],
}

/// A bounded tour through the actual camp controls, followed by a growth jump.
pub struct Tour {
    pub inputs: Vec<(u64, u64)>,
    pub captures: Vec<u64>,
    pub close: u64,
    pub end: u64,
    pub expected_slots: Vec<u16>,
    /// Ticks the field's Attack button is pressed (the gear tour swings the
    /// new Keyblade).
    pub attacks: Vec<u64>,
}

impl Tour {
    pub fn new(table: &[pause_menu::items::ItemInfo], inventory: &Inventory) -> Self {
        let member = pause_menu::abilities::MemberAbilities {
            slots: inventory.slots.clone(),
            ap_max: inventory.ap,
            weapon_ability: 0,
            ..Default::default()
        };
        let entries = pause_menu::abilities::entries(table, &member);
        let mut inputs = vec![(40, 2), (100, 0x20), (140, 4), (200, 4)];
        let mut captures = vec![260];
        let (mut cursor, mut tick) = (0, 300);
        let mut expected_slots = inventory.slots.clone();
        for (index, entry) in entries.iter().enumerate() {
            if entry.cat != 1
                && !matches!(
                    entry.id,
                    abilities::item::COMBO_PLUS
                        | abilities::item::AIR_COMBO_PLUS
                        | abilities::item::COMBO_BOOST
                        | abilities::item::AIR_COMBO_BOOST
                        | abilities::item::REACTION_BOOST
                        | abilities::item::FINISHING_PLUS
                        | abilities::item::NEGATIVE_COMBO
                        | 0x21b
                )
            {
                continue;
            }
            while cursor < index {
                inputs.push((tick, 0x20));
                cursor += 1;
                tick += 8;
            }
            if !entry.equipped {
                inputs.push((tick, 0x1000));
            }
            if let Some(slot) = entry.slot {
                expected_slots[slot] |= 0x8000;
            }
            tick += 24;
            if entry.cat == 1 {
                captures.push(tick - 1);
            }
        }
        captures.push(tick + 20);
        let close = tick + 60;
        inputs.push((close, 2));
        captures.push(close + 100);
        Self {
            inputs,
            captures,
            close,
            end: close + 200,
            expected_slots,
            attacks: Vec::new(),
        }
    }

    pub fn logical(&self, tick: u64) -> u64 {
        self.inputs
            .iter()
            .filter(|r| r.0 == tick)
            .fold(0, |bits, r| bits | r.1)
    }
}

fn counts(ids: impl IntoIterator<Item = u16>, items: &[Item]) -> BTreeMap<u16, usize> {
    let mut out = BTreeMap::new();
    for raw in ids {
        let id = raw & 0x7fff;
        if items.iter().any(|r| r.id == id && r.kind == 0x13) {
            *out.entry(id).or_default() += 1;
        }
    }
    out
}

fn merge_max(into: &mut BTreeMap<u16, usize>, from: BTreeMap<u16, usize>) {
    for (id, n) in from {
        let old = into.entry(id).or_default();
        *old = (*old).max(n);
    }
}

/// Template availability is unioned; mutually exclusive level choices use
/// maximum multiplicity, and actual form rewards and `bonus` (bonus-level
/// abilities) add to that progression.
fn build(
    items: &[Item],
    templates: &[Vec<u16>],
    levels: &[battle_tables::PlayerLevel],
    rewards: &[battle_tables::FormLevel],
    bonus: &[u16],
) -> Result<Inventory, Box<dyn std::error::Error>> {
    let mut available = BTreeMap::new();
    for list in templates {
        merge_max(&mut available, counts(list.iter().copied(), items));
    }
    let mut progression = BTreeMap::new();
    for choice in 0..3 {
        merge_max(
            &mut progression,
            counts(levels.iter().map(|l| l.abilities[choice]), items),
        );
    }
    for (id, n) in counts(
        rewards
            .iter()
            .filter(|r| (1..=5).contains(&(r.id >> 4)) && r.id & 15 > 1)
            .map(|r| r.ability),
        items,
    ) {
        *progression.entry(id).or_default() += n;
    }
    for (id, n) in counts(bonus.iter().copied(), items) {
        *progression.entry(id).or_default() += n;
    }
    merge_max(&mut available, progression);
    let mut growth: [Vec<u16>; 5] = std::array::from_fn(|_| Vec::new());
    for (family, bits) in abilities::GROWTH.iter().enumerate() {
        let top = items
            .iter()
            .filter(|r| available.contains_key(&r.id) && r.weapon_stats as u8 == 3)
            .filter_map(|r| bits.iter().position(|&b| b != 0 && r.amount == b as u16))
            .max();
        if let Some(top) = top {
            for &bit in &bits[..=top] {
                let item = items
                    .iter()
                    .find(|r| r.kind == 0x13 && r.weapon_stats as u8 == 3 && r.amount == bit as u16)
                    .ok_or("growth tier missing from installed item table")?;
                growth[family].push(item.id);
            }
            // Original progression replaces the previous tier in a single slot.
            for r in items.iter().filter(|r| {
                r.kind == 0x13
                    && r.weapon_stats as u8 == 3
                    && bits.iter().any(|&b| b != 0 && r.amount == b as u16)
            }) {
                available.remove(&r.id);
            }
            available.insert(growth[family][top], 1);
        }
    }
    let mut slots = Vec::new();
    let mut ap = 0;
    for item in items.iter().filter(|r| r.kind == 0x13) {
        // Every ability starts unequipped (burba, 2026-12-05): the player
        // turns on what they want in Abilities. The installed key-1 rows'
        // Guard and Aerial Recovery equip bits are not taken.
        for _ in 0..available.get(&item.id).copied().unwrap_or(0) {
            slots.push(item.id);
            ap += (item.weapon_stats >> 8) as i32;
        }
    }
    if slots.len() > 80 {
        return Err("installed Sora development inventory exceeds the 80 member slots".into());
    }
    slots.resize(80, 0);
    Ok(Inventory { slots, ap, growth })
}

pub fn load(items: &[Item], battle: &[u8]) -> Result<Inventory, Box<dyn std::error::Error>> {
    let templates = battle_tables::member_ability_lists(bar_entry(battle, b"plrp")?, 1)?;
    let lvup = bar_entry(battle, b"lvup")?;
    let levels = (1..=99)
        .map(|l| battle_tables::player_level(lvup, 1, l))
        .collect::<std::io::Result<Vec<_>>>()?;
    let rewards = battle_tables::form_levels(bar_entry(battle, b"fmlv")?)?;
    build(items, &templates, &levels, &rewards, &[])
}

/// The ability items `bons` (00battle bonus levels) gives `character`, every
/// row's both slots.
pub fn bonus_abilities(battle: &[u8], character: u8) -> Vec<u16> {
    let Ok(bons) = bar_entry(battle, b"bons") else {
        return Vec::new();
    };
    let count = bons
        .get(4..8)
        .map_or(0, |w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize);
    (0..count.min(0x400))
        .filter_map(|k| bons.get(8 + k * 0x10..8 + (k + 1) * 0x10))
        .filter(|rec| rec[1] == character)
        .flat_map(|rec| [8, 10].map(|at| u16::from_le_bytes([rec[at], rec[at + 1]])))
        .filter(|&a| a != 0)
        .collect()
}

/// Sora's whole set for the sandbox's grant (`unlock_all`): the development
/// inventory plus every bonus level's abilities. [test-room grant, not the
/// campaign's schedule]
pub fn load_full(items: &[Item], battle: &[u8]) -> Result<Inventory, Box<dyn std::error::Error>> {
    let templates = battle_tables::member_ability_lists(bar_entry(battle, b"plrp")?, 1)?;
    let lvup = bar_entry(battle, b"lvup")?;
    let levels = (1..=99)
        .map(|l| battle_tables::player_level(lvup, 1, l))
        .collect::<std::io::Result<Vec<_>>>()?;
    let rewards = battle_tables::form_levels(bar_entry(battle, b"fmlv")?)?;
    build(
        items,
        &templates,
        &levels,
        &rewards,
        &bonus_abilities(battle, 1),
    )
}

/// A party member's whole set (`character` as objentry +0x4c names it):
/// its `plrp` templates unioned at their largest counts, plus its level
/// rows (the largest of the three choices per ability) and its bonus
/// levels. Ability items only, equip bits dropped. [test-room grant]
pub fn member_full(items: &[Item], battle: &[u8], character: u8) -> Vec<u16> {
    let mut available = BTreeMap::new();
    if let Ok(plrp) = bar_entry(battle, b"plrp")
        && let Ok(templates) = battle_tables::member_ability_lists(plrp, character)
    {
        for list in &templates {
            merge_max(&mut available, counts(list.iter().copied(), items));
        }
    }
    let mut progression = BTreeMap::new();
    if let Ok(lvup) = bar_entry(battle, b"lvup") {
        let levels: Vec<_> = (1..=99)
            .map_while(|l| battle_tables::player_level(lvup, usize::from(character), l).ok())
            .collect();
        for choice in 0..3 {
            merge_max(
                &mut progression,
                counts(levels.iter().map(|l| l.abilities[choice]), items),
            );
        }
    }
    for (id, n) in counts(bonus_abilities(battle, character), items) {
        *progression.entry(id).or_default() += n;
    }
    merge_max(&mut available, progression);
    available
        .into_iter()
        .flat_map(|(id, n)| std::iter::repeat_n(id, n))
        .collect()
}

/// The growth family an ability item belongs to (High Jump, Quick Run,
/// Dodge Roll, Aerial Dodge, Glide; `forms::GROWTH_ITEMS`).
pub fn growth_family(id: u16) -> Option<usize> {
    player::forms::GROWTH_ITEMS
        .iter()
        .position(|tiers| tiers[1..].contains(&(id & 0x7fff)))
}

/// Puts into `slots` (at most the first `cap`) the copies of `wanted`'s
/// abilities it lacks, unequipped, in empty slots. A growth family the
/// slots already hold at some tier keeps that tier. Returns how many went
/// in.
pub fn add_missing(slots: &mut [u16], wanted: &[u16], cap: usize) -> usize {
    let cap = cap.min(slots.len());
    let mut want: BTreeMap<u16, usize> = BTreeMap::new();
    for &w in wanted.iter().filter(|&&w| w & 0x7fff != 0) {
        *want.entry(w & 0x7fff).or_default() += 1;
    }
    let mut added = 0;
    for (id, n) in want {
        let held = match growth_family(id) {
            Some(f) => {
                if slots[..cap].iter().any(|&s| growth_family(s) == Some(f)) {
                    continue;
                }
                0
            }
            None => slots[..cap].iter().filter(|&&s| s & 0x7fff == id).count(),
        };
        for _ in held..n {
            let Some(slot) = slots[..cap].iter_mut().find(|s| **s & 0x7fff == 0) else {
                return added;
            };
            *slot = id;
            added += 1;
        }
    }
    added
}

/// The AP the slots' abilities cost together (item +6's high byte).
pub fn ap_cost(slots: &[u16], items: &[Item]) -> i32 {
    slots
        .iter()
        .filter(|&&s| s & 0x7fff != 0)
        .filter_map(|&s| items.iter().find(|r| r.id == s & 0x7fff && r.kind == 0x13))
        .map(|r| i32::from(r.weapon_stats >> 8))
        .sum()
}

/// Puts every growth family into `slots` at its MAX tier, equipped, in
/// place of any tier it held (the debug menu's Quick row; AP is not
/// counted). Returns how many families went in.
pub fn equip_max_growth(slots: &mut [u16]) -> usize {
    let mut placed = 0;
    for family in &player::forms::GROWTH_ITEMS {
        let held = |s: u16| family[1..].contains(&(s & 0x7fff));
        let at = slots
            .iter()
            .position(|&s| held(s))
            .or_else(|| slots.iter().position(|&s| s & 0x7fff == 0));
        for s in slots.iter_mut().filter(|s| held(**s)) {
            *s = 0;
        }
        if let Some(at) = at {
            slots[at] = family[4] | 0x8000;
            placed += 1;
        }
    }
    placed
}

impl Inventory {
    /// Growth family `family`'s tiers the Growth page steps through: the
    /// learned ones, and MAX while a slot holds it (`equip_max_growth`).
    pub fn tiers(&self, family: usize, slots: &[u16]) -> Option<Vec<u16>> {
        let mut tiers = self.growth.get(family)?.clone();
        let max = player::forms::GROWTH_ITEMS
            .iter()
            .find(|t| tiers.first().is_some_and(|first| t.contains(first)))
            .map(|t| t[4]);
        if let Some(max) = max
            && slots.iter().any(|&s| s & 0x7fff == max)
        {
            tiers.push(max);
        }
        Some(tiers)
    }

    /// Select another learned growth tier while preserving its equipped bit.
    pub fn change_growth(&self, slots: &mut [u16], family: usize, step: i32) -> Option<u16> {
        let tiers = self.tiers(family, slots)?;
        let slot = slots.iter_mut().find(|s| tiers.contains(&(**s & 0x7fff)))?;
        let at = tiers.iter().position(|&id| id == *slot & 0x7fff)?;
        let next = (at as i32 + step).rem_euclid(tiers.len() as i32) as usize;
        *slot = (*slot & 0x8000) | tiers[next];
        Some(tiers[next])
    }
}
