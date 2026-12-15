//! The flight's treasures ([`gummi::treasure`]): an enemy's carried
//! treasure drops instead of its prizes, flies to the ship, and once picked
//! up goes on the found list the world map's save write reads.

use super::{Flight, from_frame};
use data::gummi_table::Treasure;

/// One treasure in flight (gb::TREASURE_ITEM): its run, its treasure.bin
/// row and the number its effect runs under.
pub struct Flying {
    pub item: gummi::treasure::Item,
    pub row: Treasure,
    pub serial: u64,
}

#[derive(Default)]
pub struct Treasures {
    /// The level's treasure.bin rows placed in the stage (the route less
    /// one, the level without EX, place != 0).
    rows: Vec<Treasure>,
    /// The rank prizes by FUN_1402082e0's argument (0 the first clear's,
    /// 1..=6 the ranks'): the rows of place 0 whose slot is 6 less it, at
    /// the level with EX's +100.
    prizes: [Option<Treasure>; 7],
    /// The bits the save handed over holds.
    saved: Vec<u32>,
    pub flying: Vec<Flying>,
    serial: u64,
    /// The found list (DAT_140af5330): the rows' bits, in the order found.
    pub found: Vec<u32>,
    /// Treasures picked up this tick, for the item window (bit, item).
    pub picked: Vec<(u32, u32)>,
    /// FUN_140207400's state 2 has run (DAT_140af4264), and a prize went on
    /// the list (DAT_140af4265).
    pub goal_done: bool,
    pub prize_found: bool,
}

impl Treasures {
    pub fn new(
        table: &[Treasure],
        (route, level, ex): (u8, u8, bool),
        save: Option<&[u8]>,
    ) -> Self {
        let prize_level = gummi::rules::table_level(level, ex);
        let prizes = std::array::from_fn(|n| {
            table
                .iter()
                .find(|t| {
                    t.route == route.saturating_sub(1)
                        && t.level == prize_level
                        && t.stage == 0
                        && usize::from(t.slot) == 6 - n
                })
                .copied()
        });
        let rows: Vec<Treasure> = table
            .iter()
            .filter(|t| t.route == route.saturating_sub(1) && t.level == level && t.stage != 0)
            .copied()
            .collect();
        let saved = save.map_or_else(Vec::new, |s| {
            rows.iter()
                .chain(prizes.iter().flatten())
                .filter(|t| gummi::record::obtained(s, t.bit))
                .map(|t| t.bit)
                .collect()
        });
        Self {
            rows,
            prizes,
            saved,
            ..Self::default()
        }
    }

    /// The level's placed treasures: (place, bit, in the save).
    pub fn placed(&self) -> Vec<(u8, u32, bool)> {
        self.rows
            .iter()
            .map(|t| (t.stage, t.bit, self.saved.contains(&t.bit)))
            .collect()
    }

    /// FUN_140207400's state 2: each prize the run earned
    /// ([`gummi::treasure::goal_prizes`]) the save lacks goes on the found
    /// list (FUN_1402081e0). Returns the bits added.
    pub fn goal(&mut self, first: bool, ranks: u32) -> Vec<u32> {
        self.goal_done = true;
        let mut added = Vec::new();
        for n in gummi::treasure::goal_prizes(first, ranks) {
            let Some(row) = self.prizes.get(n).copied().flatten() else {
                continue;
            };
            if self.saved.contains(&row.bit) {
                continue;
            }
            if self.found.len() < gummi::treasure::FOUND_MAX && !self.found.contains(&row.bit) {
                self.found.push(row.bit);
            }
            self.prize_found = true;
            added.push(row.bit);
        }
        added
    }

    /// FUN_140208240 then FUN_1402087c0: the row of a carried treasure the
    /// save does not have yet.
    fn row(&self, carried: u32) -> Option<Treasure> {
        let row = *self.rows.iter().find(|t| u32::from(t.stage) == carried)?;
        (!self.saved.contains(&row.bit)).then_some(row)
    }
}

/// FUN_140214350 / FUN_1402146a0: an enemy's carried treasure, when it has
/// one the save lacks, made at its place (FUN_140208a70). False when there
/// is none, so its prizes drop instead.
pub fn drop(f: &mut Flight, enemy: usize) -> bool {
    let Some(e) = f.script.enemies.get(enemy) else {
        return false;
    };
    let carried = gummi::treasure::carried(&e.params);
    let Some(row) = (carried != 0).then(|| f.treasures.row(carried)).flatten() else {
        return false;
    };
    let Some(matrix) = f.frame.as_ref().map(|fr| fr.matrix) else {
        return false;
    };
    let at = from_frame(&matrix, e.position);
    let ship = super::ship_local(f);
    let t = &mut f.treasures;
    t.serial += 1;
    t.flying.push(Flying {
        item: gummi::treasure::Item::new(at, ship),
        row,
        serial: t.serial,
    });
    f.log.push(
        serde_json::json!({"event":"gummi_treasure_drop","tick":f.tick,
        "enemy":enemy,"carried":carried,"bit":row.bit,"item":row.item,"at":at}),
    );
    true
}

/// Each treasure's frame (FUN_140208cd0) against the ship's place in the
/// rail frame. State 3 opens the item window (FUN_140233820), puts the row
/// on the found list (FUN_1402081e0) and plays the pick-up sound.
pub fn update(f: &mut Flight) {
    let ship = super::ship_local(f);
    let mut picked = Vec::new();
    f.treasures
        .flying
        .retain_mut(|t| match t.item.tick(ship, 1.) {
            gummi::treasure::Step::Flying => true,
            gummi::treasure::Step::PickedUp => {
                picked.push(t.row);
                true
            }
            gummi::treasure::Step::Done => false,
        });
    for row in picked {
        let t = &mut f.treasures;
        if t.found.len() < gummi::treasure::FOUND_MAX && !t.found.contains(&row.bit) {
            t.found.push(row.bit);
        }
        t.picked.push((row.bit, row.item));
        f.sounds.push(gummi::treasure::PICKUP_SOUND);
        f.log.push(
            serde_json::json!({"event":"gummi_treasure_found","tick":f.tick,
            "bit":row.bit,"item":row.item,"found":f.treasures.found}),
        );
    }
}
