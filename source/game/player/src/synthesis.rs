//! Synthesis at the Moogle shops: the rules of the shop module's states 8 to
//! 0x17 (FUN_1402ad830, FUN_1402b3070, FUN_1402a3420, FUN_1402a34a0,
//! FUN_1402ad530, FUN_1402a3910, FUN_1402aa860, FUN_1402aafe0,
//! FUN_1402a32c0). Nothing here is random: no RNG call appears in the
//! module. The records come from `mixdata.bar` (read by `data::mixdata`).
use std::collections::BTreeMap;

/// The Moogle's store and the lifetime counts stop here (FUN_1402ad830).
pub const STORE_CAP: u32 = 999;
/// The Moogle's EXP stops here (FUN_1402a3910).
pub const EXP_CAP: u32 = 99_999;
/// A result already held this many times can't be made (FUN_1402a8af0).
pub const STOCK_CAP: u32 = 99;
/// A collection's sum stops here (FUN_1402aa860).
const SUM_CAP: u32 = 99_999;
/// The material list's length (every kind 0x10 item, FUN_1402ab390).
pub const MATERIALS: usize = 60;

/// The extra materials by recipe rank (0x1405b8598, 0x1405b8590,
/// 0x1405b8588): Bright, Energy and Serenity Shard .. Crystal.
pub const BRIGHT: [u16; 4] = [349, 350, 351, 352];
pub const ENERGY: [u16; 4] = [353, 354, 355, 356];
pub const SERENITY: [u16; 4] = [357, 358, 359, 360];

/// Bits of the synthesis flag word (save+0x4a28).
pub mod flag {
    /// Free Development 1, 2 and 3.
    pub const FREE: [u32; 3] = [0, 1, 2];
    /// Level 1: Bright and Energy Materials.
    pub const EXTRAS: u32 = 3;
    /// Level 2: Serenity Materials.
    pub const SERENITY: u32 = 4;
    /// Level 3: two extra materials at once.
    pub const TWO_EXTRAS: u32 = 5;
    /// Levels 4, 5, 6 and 8: rank C, B, A, S materials halved in Creations
    /// (0x1405b85cc).
    pub const HALVE: u32 = 6;
    /// Recipes handed over (`exp` +0x1e).
    pub const RECIPES: u32 = 10;
}

/// The save's synthesis block (save+0x49f4 .. +0x4c35).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save {
    /// +0x49f4: materials ever handed over, bit = material index.
    pub handed: u64,
    /// +0x49fc: collection lists completed, bit = condition.
    pub collections: u64,
    /// +0x4a04: results known, bit = result index (2 × recipe + upgraded).
    pub known: u64,
    /// +0x4a10: results made at least once.
    pub made: u64,
    /// +0x4a1c: results seen (the cursor stood on it, or it was made).
    pub seen: u64,
    /// +0x4a28: `flag` bits, and the shop-unlock bits of conditions.
    pub flags: u64,
    /// +0x4a30.
    pub exp: u32,
    /// +0x4a34: what the Moogle holds, by material index.
    pub store: [u32; MATERIALS],
    /// +0x4b34: every material ever handed over.
    pub lifetime: [u32; MATERIALS],
    /// +0x4c34: 0..8.
    pub level: u8,
}

impl Default for Save {
    fn default() -> Self {
        Self {
            handed: 0,
            collections: 0,
            known: 0,
            made: 0,
            seen: 0,
            flags: 0,
            exp: 0,
            store: [0; MATERIALS],
            lifetime: [0; MATERIALS],
            level: 0,
        }
    }
}

pub const HANDED: usize = 0x49f4;
pub const COLLECTIONS: usize = 0x49fc;
pub const KNOWN: usize = 0x4a04;
pub const MADE: usize = 0x4a10;
pub const SEEN: usize = 0x4a1c;
pub const FLAGS: usize = 0x4a28;
pub const EXP: usize = 0x4a30;
pub const STORE: usize = 0x4a34;
pub const LIFETIME: usize = 0x4b34;
pub const LEVEL: usize = 0x4c34;

fn bit(v: u64, b: u32) -> bool {
    b < 64 && v >> b & 1 != 0
}

impl Save {
    /// From the save image, one byte at a time.
    pub fn read(get: impl Fn(usize) -> u8) -> Self {
        let u64_at = |at: usize| (0..8).fold(0u64, |v, k| v | u64::from(get(at + k)) << (8 * k));
        let u32_at = |at: usize| (0..4).fold(0u32, |v, k| v | u32::from(get(at + k)) << (8 * k));
        Self {
            handed: u64_at(HANDED),
            collections: u64_at(COLLECTIONS),
            known: u64_at(KNOWN),
            made: u64_at(MADE),
            seen: u64_at(SEEN),
            flags: u64_at(FLAGS),
            exp: u32_at(EXP),
            store: std::array::from_fn(|i| u32_at(STORE + 4 * i)),
            lifetime: std::array::from_fn(|i| u32_at(LIFETIME + 4 * i)),
            level: get(LEVEL),
        }
    }

    pub fn write(&self, mut set: impl FnMut(usize, u8)) {
        let mut put = |at: usize, v: u64, n: usize| {
            for k in 0..n {
                set(at + k, (v >> (8 * k)) as u8);
            }
        };
        put(HANDED, self.handed, 8);
        put(COLLECTIONS, self.collections, 8);
        put(KNOWN, self.known, 8);
        put(MADE, self.made, 8);
        put(SEEN, self.seen, 8);
        put(FLAGS, self.flags, 8);
        put(EXP, u64::from(self.exp), 4);
        for i in 0..MATERIALS {
            put(STORE + 4 * i, u64::from(self.store[i]), 4);
            put(LIFETIME + 4 * i, u64::from(self.lifetime[i]), 4);
        }
        put(LEVEL, u64::from(self.level), 1);
    }

    pub fn flag(&self, b: u32) -> bool {
        bit(self.flags, b)
    }

    /// FUN_1403397b0's Journal lines: the Moogle seen (Free Development 1
    /// or recipes accepted), materials (60 bits of `handed`), collection
    /// lists (all 64 bits) and results made (59 bits).
    pub fn journal(&self) -> (bool, u32, u32, u32) {
        (
            self.flag(flag::FREE[0]) || self.flag(flag::RECIPES),
            (self.handed & ((1 << 60) - 1)).count_ones(),
            self.collections.count_ones(),
            (self.made & ((1 << 59) - 1)).count_ones(),
        )
    }
}

/// A recipe (`reci`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recipe {
    pub id: u16,
    pub unlock: u8,
    pub rank: u8,
    pub item: u16,
    pub upgraded: u16,
    pub materials: Vec<(u16, u16)>,
}

/// A collection list row (`cond`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Condition {
    pub reward: u16,
    pub kind: u8,
    pub material_type: u8,
    pub material_rank: u8,
    pub count_kinds: u8,
    pub count: i16,
    pub flag: i16,
}

/// One of the 60 materials, with the item table's type (+4) and rank (+5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Material {
    pub id: u16,
    pub kind: u8,
    pub rank: u8,
}

/// Everything synthesis reads: mixdata and the material list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub recipes: Vec<Recipe>,
    pub conditions: Vec<Condition>,
    /// Each level's flag bit and EXP.
    pub levels: Vec<(i32, u32)>,
    pub per_rank: [u16; 4],
    pub bright: f32,
    /// Story flag 0x814 and its synthesis flag bit (`exp` +0x1c, +0x1e).
    pub recipe_flag: u16,
    pub recipe_bit: u16,
    pub materials: Vec<Material>,
}

/// The inventory's counts (the camp's stock, FUN_1403c4720).
pub type Stock = BTreeMap<u16, u8>;

fn held(stock: &Stock, id: u16) -> u32 {
    u32::from(stock.get(&id).copied().unwrap_or(0))
}

fn take_all(stock: &mut Stock, id: u16) {
    stock.remove(&id);
}

/// FUN_1403c3ce0(id, 100, 1) then FUN_1403c3fe0: one more if it stays under 100.
fn give(stock: &mut Stock, id: u16) -> bool {
    let n = held(stock, id);
    if n + 1 >= 100 {
        return false;
    }
    stock.insert(id, (n + 1) as u8);
    true
}

/// A list's kind: Creations (state 0xc), Free Development (0xe), Recipes
/// (0x10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Creations,
    Free,
    Recipes,
}

/// A list entry: the result index, and whether it shows masked (the debug
/// "show everything" flag 0x4837 lists what isn't reached yet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub result: u8,
    pub masked: bool,
}

impl Entry {
    pub fn recipe(self) -> usize {
        usize::from(self.result >> 1)
    }

    pub fn upgraded(self) -> bool {
        self.result & 1 != 0
    }
}

/// The options on a detail page (`S+0x114a`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub bright: bool,
    pub energy: bool,
    pub serenity: bool,
}

impl Options {
    pub fn count(self) -> u32 {
        u32::from(self.bright) + u32::from(self.energy) + u32::from(self.serenity)
    }
}

/// Why Synthesize refuses (FUN_1402a8af0): the error notice's message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// 0xbef4: an upgraded entry needs Serenity on.
    NeedSerenity,
    /// 0xbef5: not enough materials.
    NotEnough,
    /// 0xbf06: the result's stock is full.
    StockFull,
}

impl Refusal {
    pub fn message(self) -> u16 {
        match self {
            Self::NeedSerenity => 0xbef4,
            Self::NotEnough => 0xbef5,
            Self::StockFull => 0xbf06,
        }
    }
}

/// The ceiling of `count / d`, at least 1 (FUN_1402a3420).
pub fn need(count: u32, d: u32) -> u32 {
    let q = count / d;
    q + u32::from(!count.is_multiple_of(d) || q == 0)
}

impl Book {
    pub fn material_index(&self, id: u16) -> Option<usize> {
        self.materials.iter().position(|m| m.id == id)
    }

    /// FUN_1402a34a0: the store's count, -1 for what isn't a material.
    pub fn store(&self, save: &Save, id: u16) -> i64 {
        self.material_index(id)
            .map_or(-1, |i| i64::from(save.store[i]))
    }

    fn rank_of(&self, id: u16) -> usize {
        self.materials
            .iter()
            .find(|m| m.id == id)
            .map_or(0, |m| usize::from(m.rank.min(3)))
    }

    /// The divisor (FUN_1402b3070): the level's halving counts only in
    /// Creations (`creations` is states 0xc, 0xd, or 0x15 from Creations).
    pub fn divisor(&self, save: &Save, rank: u8, energy: bool, creations: bool) -> u32 {
        let halve = creations && save.flag(flag::HALVE + u32::from(rank.min(3)));
        (if halve { 2 } else { 1 }) * (if energy { 2 } else { 1 })
    }

    /// FUN_1402b3070(id, serenity, energy).
    pub fn can_make(
        &self,
        save: &Save,
        recipe: usize,
        serenity: bool,
        energy: bool,
        creations: bool,
    ) -> bool {
        let Some(r) = self.recipes.get(recipe) else {
            return false;
        };
        let d = self.divisor(save, r.rank, energy, creations);
        let rank = usize::from(r.rank.min(3));
        for &(m, c) in &r.materials {
            if self.store(save, m) < i64::from(need(u32::from(c), d)) {
                return false;
            }
        }
        if serenity && self.store(save, SERENITY[rank]) == 0 {
            return false;
        }
        if energy && self.store(save, ENERGY[rank]) == 0 {
            return false;
        }
        !(serenity && energy) || save.flag(flag::TWO_EXTRAS)
    }

    /// The list colour and the decide test (FUN_1402ad2c0).
    pub fn can_make_any(&self, save: &Save, e: Entry, creations: bool) -> bool {
        let serenity = e.upgraded() && save.flag(flag::SERENITY);
        let energy = save.flag(flag::EXTRAS);
        let r = e.recipe();
        self.can_make(save, r, serenity, false, creations)
            || (energy
                && (!serenity || save.flag(flag::TWO_EXTRAS))
                && self.can_make(save, r, serenity, true, creations))
    }

    /// FUN_1402a3420's EXP: the base counts by material rank, doubled by
    /// Bright Materials.
    pub fn exp_of(&self, recipe: usize, bright: bool) -> u32 {
        let Some(r) = self.recipes.get(recipe) else {
            return 0;
        };
        let x: u32 = r
            .materials
            .iter()
            .map(|&(m, c)| u32::from(c) * u32::from(self.per_rank[self.rank_of(m)]))
            .sum();
        if bright {
            (x as f32 * self.bright) as u32
        } else {
            x
        }
    }

    /// FUN_1402b1cf0: an extra (0 Bright, 1 Energy, 2 Serenity) may be used;
    /// Serenity only in Creations.
    pub fn extra_allowed(
        &self,
        save: &Save,
        which: usize,
        rank: u8,
        check_store: bool,
        creations: bool,
    ) -> bool {
        let mut ok = save.flag(if which < 2 {
            flag::EXTRAS
        } else {
            flag::SERENITY
        });
        if which == 2 && !creations {
            ok = false;
        }
        let rank = usize::from(rank.min(3));
        let id = [BRIGHT, ENERGY, SERENITY][which.min(2)][rank];
        if check_store && self.store(save, id) == 0 {
            ok = false;
        }
        ok
    }

    /// The result an entry makes.
    pub fn result(&self, e: Entry, serenity: bool) -> u16 {
        self.recipes.get(e.recipe()).map_or(0, |r| {
            if !e.upgraded() && !serenity {
                r.item
            } else {
                r.upgraded
            }
        })
    }

    /// FUN_1402a8af0's Synthesize: the result, or why not.
    pub fn check(
        &self,
        save: &Save,
        stock: &Stock,
        e: Entry,
        o: Options,
        creations: bool,
    ) -> Result<u16, Refusal> {
        let r = e.recipe();
        let ok = if !o.serenity || !o.energy || save.flag(flag::TWO_EXTRAS) {
            self.can_make(save, r, o.serenity, o.energy, creations)
        } else {
            let a = self.can_make(save, r, o.serenity, false, creations);
            if e.upgraded() {
                a
            } else {
                a || self.can_make(save, r, false, o.energy, creations)
            }
        };
        if e.upgraded() && !o.serenity {
            return Err(Refusal::NeedSerenity);
        }
        if !ok {
            return Err(Refusal::NotEnough);
        }
        let result = self.result(e, o.serenity);
        if held(stock, result) >= STOCK_CAP {
            return Err(Refusal::StockFull);
        }
        Ok(result)
    }

    /// FUN_1402ad530: what a synthesis takes and gives in EXP.
    pub fn cost(&self, save: &Save, e: Entry, o: Options, creations: bool) -> Pending {
        let Some(r) = self.recipes.get(e.recipe()) else {
            return Pending::default();
        };
        let d = self.divisor(save, r.rank, o.energy, creations);
        let rank = usize::from(r.rank.min(3));
        let mut extras = Vec::new();
        for (on, table) in [
            (o.bright, BRIGHT),
            (o.energy, ENERGY),
            (o.serenity, SERENITY),
        ] {
            if on && let Some(i) = self.material_index(table[rank]) {
                extras.push(i);
            }
        }
        Pending {
            exp: self.exp_of(e.recipe(), o.bright),
            consume: r
                .materials
                .iter()
                .filter_map(|&(m, c)| Some((self.material_index(m)?, need(u32::from(c), d))))
                .collect(),
            extras,
        }
    }

    /// FUN_1402a33b0: the level for an EXP.
    pub fn level_for(&self, exp: u32) -> u8 {
        let mut i = 1;
        while i < self.levels.len().min(9) && exp >= self.levels[i].1 {
            i += 1;
        }
        (i - 1) as u8
    }

    /// FUN_1402ad830 step 5: every material in the inventory goes to the
    /// Moogle. Returns the materials handed over for the first time, or
    /// `None` when nothing was in the inventory.
    pub fn hand_over_materials(&self, save: &mut Save, stock: &mut Stock) -> Option<u64> {
        let any = self.materials.iter().any(|m| held(stock, m.id) > 0);
        if !any {
            return None;
        }
        let mut new = 0u64;
        for (i, m) in self.materials.iter().enumerate().take(MATERIALS) {
            let n = held(stock, m.id);
            if n == 0 {
                continue;
            }
            save.store[i] = (save.store[i] + n).min(STORE_CAP);
            save.lifetime[i] = (save.lifetime[i] + n).min(STORE_CAP);
            take_all(stock, m.id);
            if !bit(save.handed, i as u32) {
                save.handed |= 1 << i;
                new |= 1 << i;
            }
        }
        Some(new)
    }

    /// FUN_1402ad830 step 7: recipe items go to the Moogle once recipes are
    /// accepted. Returns the newly known results, or `None` when nothing was
    /// handed over.
    pub fn hand_over_recipes(&self, save: &mut Save, stock: &mut Stock) -> Option<u64> {
        if !save.flag(flag::RECIPES) {
            return None;
        }
        let fresh =
            self.recipes.iter().enumerate().any(|(i, r)| {
                r.unlock == 0 && held(stock, r.id) > 0 && !bit(save.known, 2 * i as u32)
            });
        if !fresh {
            return None;
        }
        let mut new = 0;
        for (i, r) in self.recipes.iter().enumerate() {
            if held(stock, r.id) == 0 {
                continue;
            }
            let b = 2 * i as u32;
            if r.unlock == 0 {
                if bit(save.known, b) {
                    continue;
                }
                save.known |= 1 << b;
                if !bit(save.seen, b) {
                    new |= 1 << b;
                }
            }
            take_all(stock, r.id);
        }
        Some(new)
    }

    /// FUN_1402a32c0: Free Development's recipes become known. Returns the
    /// results newly known.
    pub fn unlock_free_development(&self, save: &mut Save) -> u64 {
        let mut new = 0;
        for (i, r) in self.recipes.iter().enumerate() {
            let on = matches!(r.unlock, 1..=3) && save.flag(flag::FREE[usize::from(r.unlock - 1)]);
            let b = 2 * i as u32;
            if on && !bit(save.known, b) {
                save.known |= 1 << b;
                new |= 1 << b;
            }
        }
        new
    }

    fn type_ok(c: &Condition, t: u8) -> bool {
        match c.material_type {
            15 | 16 => true,
            17 => !(9..=11).contains(&t),
            18 => (9..=11).contains(&t),
            k => k < 15 && t == k,
        }
    }

    /// FUN_1402aa860: the collection lists, checked at every entry.
    pub fn collections(&self, save: &mut Save, stock: &mut Stock, show_all: bool) -> Collections {
        let mut out = Collections::default();
        for (k, c) in self.conditions.iter().enumerate() {
            let (mut sum, mut kinds, mut fail) = (0u32, 0u32, false);
            for (i, m) in self.materials.iter().enumerate().take(MATERIALS) {
                if (m.id as i16) <= 0 {
                    continue;
                }
                let rank_ok = matches!(c.material_rank, 4 | 5)
                    || (c.material_rank < 4 && m.rank == c.material_rank);
                if !(Self::type_ok(c, m.kind) && rank_ok) {
                    continue;
                }
                let n = save.lifetime[i];
                if n == 0 {
                    if c.material_type == 15 || c.material_rank == 4 {
                        fail = true;
                        break;
                    }
                } else {
                    sum = (sum + n).min(SUM_CAP);
                    kinds += 1;
                }
            }
            let have = if c.count_kinds != 0 { kinds } else { sum };
            let done = !fail && i64::from(c.count) <= i64::from(have);
            if done || show_all {
                out.rows.push((k, done));
            }
            if !done || bit(save.collections, k as u32) {
                continue;
            }
            save.collections |= 1 << k;
            out.new |= 1 << k;
            if c.kind == 0 {
                out.items |= 1 << k;
                if give(stock, c.reward) {
                    out.given.push(c.reward);
                }
                out.flags |= 2;
            } else if c.reward < 2 {
                save.flags |= 1 << c.reward;
                out.results |= self.unlock_free_development(save);
                out.flags |= if c.reward == 0 { 4 } else { 8 };
            } else {
                let found = self
                    .materials
                    .iter()
                    .position(|m| m.kind == c.material_type && m.rank == c.material_rank);
                if let Some(i) = found {
                    out.unlocked |= 1 << i;
                }
                if c.reward < 64 {
                    save.flags |= 1 << c.reward;
                }
                out.story_flags.push(c.flag);
                out.flags |= 0x10;
            }
        }
        out
    }

    /// FUN_1402aafe0: a list's entries.
    pub fn list(&self, save: &Save, list: List, show_all: bool) -> Vec<Entry> {
        let mut out = Vec::new();
        let n = self.recipes.len().min(32);
        match list {
            List::Creations => {
                for r in 0..(2 * n).min(59) {
                    let upgraded_ok = r % 2 == 0 || self.recipes[r / 2].upgraded != 0;
                    if bit(save.made, r as u32) {
                        out.push(Entry {
                            result: r as u8,
                            masked: false,
                        });
                    } else if show_all && upgraded_ok {
                        out.push(Entry {
                            result: r as u8,
                            masked: true,
                        });
                    }
                }
            }
            List::Free | List::Recipes => {
                for (i, rec) in self.recipes.iter().enumerate().take(n) {
                    let b = 2 * i as u32;
                    let (known, made) = (bit(save.known, b), bit(save.made, b));
                    let fits = match list {
                        List::Free => {
                            matches!(rec.unlock, 1..=3)
                                && save.flag(flag::FREE[usize::from(rec.unlock - 1)])
                        }
                        _ => rec.unlock == 0,
                    };
                    let kind_ok = match list {
                        List::Free => rec.unlock != 0,
                        _ => rec.unlock == 0,
                    };
                    if known && !made && fits {
                        out.push(Entry {
                            result: b as u8,
                            masked: false,
                        });
                    } else if show_all && !made && kind_ok {
                        out.push(Entry {
                            result: b as u8,
                            masked: true,
                        });
                    }
                }
            }
        }
        out
    }

    /// State 0x15's leave: the result is marked made, levels' bits set, Free
    /// Development rechecked. Returns the results that are new.
    pub fn finish(&self, save: &mut Save, mut result: u8, serenity: bool) -> u64 {
        if result & 1 == 0 && serenity {
            result += 1;
        }
        let mut new = 0;
        let b = u32::from(result);
        if !bit(save.made, b) {
            save.made |= 1 << b;
            save.seen |= 1 << b;
            new |= 1 << b;
        }
        for &(lb, exp) in self.levels.iter().skip(1).take(8) {
            if save.exp < exp {
                break;
            }
            if (0..64).contains(&lb) {
                save.flags |= 1 << lb;
            }
        }
        new | self.unlock_free_development(save)
    }
}

/// What FUN_1402aa860 found and did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collections {
    /// The listed rows: condition and done.
    pub rows: Vec<(usize, bool)>,
    /// The entry notices' bits (`S+0x160`): 2 item, 4 FD 1, 8 FD 2, 0x10 shop.
    pub flags: u32,
    /// Conditions completed now.
    pub new: u64,
    /// Conditions that gave an item (`S+0x16c`), and the items given.
    pub items: u64,
    pub given: Vec<u16>,
    /// Materials newly sold at shops (`S+0x164`), and the story flags set.
    pub unlocked: u64,
    pub story_flags: Vec<i16>,
    /// Results Free Development made known.
    pub results: u64,
}

/// State 0x15's count (FUN_1402a3910): EXP in, materials out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pending {
    pub exp: u32,
    /// (material index, count) to take one per frame.
    pub consume: Vec<(usize, u32)>,
    /// Extra materials, one each.
    pub extras: Vec<usize>,
}

impl Pending {
    /// One frame, or all at once while a button is held. Returns whether
    /// anything changed; the level follows every frame.
    pub fn step(&mut self, book: &Book, save: &mut Save, fast: bool) -> bool {
        let mut changed = false;
        if self.exp > 0 {
            let n = if fast { self.exp } else { 1 };
            save.exp = (save.exp + n).min(EXP_CAP);
            self.exp -= n;
            changed = true;
        }
        for (i, n) in &mut self.consume {
            if *n == 0 {
                continue;
            }
            let k = if fast { *n } else { 1 };
            save.store[*i] = save.store[*i].saturating_sub(k);
            *n -= k;
            changed = true;
        }
        for i in std::mem::take(&mut self.extras) {
            save.store[i] = save.store[i].saturating_sub(1);
            changed = true;
        }
        save.level = book.level_for(save.exp);
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two materials of rank C (type 8, 0), the extras of rank C, two
    /// recipes and three levels.
    fn book() -> Book {
        let mut materials = vec![
            Material {
                id: 345,
                kind: 8,
                rank: 0,
            },
            Material {
                id: 329,
                kind: 4,
                rank: 1,
            },
        ];
        for (k, table) in [BRIGHT, ENERGY, SERENITY].iter().enumerate() {
            materials.push(Material {
                id: table[0],
                kind: 9 + k as u8,
                rank: 0,
            });
        }
        Book {
            recipes: vec![
                Recipe {
                    id: 382,
                    unlock: 0,
                    rank: 0,
                    item: 5,
                    upgraded: 6,
                    materials: vec![(345, 3), (329, 1)],
                },
                Recipe {
                    id: 453,
                    unlock: 1,
                    rank: 0,
                    item: 197,
                    upgraded: 284,
                    materials: vec![(345, 5)],
                },
            ],
            conditions: vec![
                Condition {
                    reward: 4,
                    kind: 0,
                    material_type: 0x10,
                    material_rank: 5,
                    count_kinds: 1,
                    count: 1,
                    flag: 0,
                },
                Condition {
                    reward: 0,
                    kind: 1,
                    material_type: 0x10,
                    material_rank: 5,
                    count_kinds: 1,
                    count: 2,
                    flag: 0,
                },
                Condition {
                    reward: 20,
                    kind: 1,
                    material_type: 8,
                    material_rank: 0,
                    count_kinds: 0,
                    count: 10,
                    flag: 73,
                },
            ],
            levels: vec![(-1, 0), (3, 40), (4, 100)],
            per_rank: [2, 3, 4, 5],
            bright: 2.0,
            recipe_flag: 0x814,
            recipe_bit: 10,
            materials,
        }
    }

    #[test]
    fn the_save_block_round_trips() {
        let mut s = Save {
            handed: 0x0fff_0000_0000_0003,
            collections: 5,
            known: 1 << 2,
            made: 1,
            seen: 3,
            flags: 1 << 10 | 1 << 20,
            exp: 12345,
            level: 4,
            ..Save::default()
        };
        s.store[59] = 999;
        s.lifetime[0] = 7;
        let mut image = vec![0u8; 0x4d00];
        s.write(|at, v| image[at] = v);
        assert_eq!(image[EXP..EXP + 4], 12345u32.to_le_bytes());
        assert_eq!(image[LEVEL], 4);
        assert_eq!(Save::read(|at| image[at]), s);
    }

    #[test]
    fn need_is_the_ceiling_and_at_least_one() {
        assert_eq!(need(3, 1), 3);
        assert_eq!(need(3, 2), 2);
        assert_eq!(need(1, 4), 1);
        assert_eq!(need(9, 4), 3);
    }

    #[test]
    fn materials_move_to_the_moogle_with_the_cap() {
        let b = book();
        let mut s = Save::default();
        s.store[0] = 995;
        let mut stock = Stock::from([(345, 9), (5, 2)]);
        let new = b.hand_over_materials(&mut s, &mut stock);
        assert_eq!(new, Some(1));
        assert_eq!((s.store[0], s.lifetime[0]), (999, 9));
        assert_eq!(stock, Stock::from([(5, 2)]));
        assert_eq!(b.hand_over_materials(&mut s, &mut stock), None);
    }

    #[test]
    fn recipes_wait_for_their_flag_then_leave_the_inventory() {
        let b = book();
        let mut s = Save::default();
        let mut stock = Stock::from([(382, 1)]);
        assert_eq!(b.hand_over_recipes(&mut s, &mut stock), None);
        assert_eq!(held(&stock, 382), 1);
        s.flags |= 1 << flag::RECIPES;
        assert_eq!(b.hand_over_recipes(&mut s, &mut stock), Some(1));
        assert!(bit(s.known, 0) && stock.is_empty());
        assert_eq!(
            b.list(&s, List::Recipes, false),
            vec![Entry {
                result: 0,
                masked: false
            }]
        );
    }

    #[test]
    fn making_needs_every_material_and_energy_halves_it() {
        let b = book();
        let mut s = Save::default();
        s.store[0] = 2;
        s.store[1] = 1;
        assert!(!b.can_make(&s, 0, false, false, true));
        // Energy halves 3 to 2 but needs an Energy Shard and level 1.
        s.store[3] = 1;
        assert!(b.can_make(&s, 0, false, true, true));
        let e = Entry {
            result: 0,
            masked: false,
        };
        assert!(!b.can_make_any(&s, e, true));
        s.flags |= 1 << flag::EXTRAS;
        assert!(b.can_make_any(&s, e, true));
        // Level 4's halving counts only in Creations.
        s.store[3] = 0;
        s.flags |= 1 << flag::HALVE;
        assert!(b.can_make(&s, 0, false, false, true));
        assert!(!b.can_make(&s, 0, false, false, false));
    }

    #[test]
    fn synthesize_refuses_in_the_executables_order() {
        let b = book();
        let mut s = Save::default();
        let mut stock = Stock::new();
        let up = Entry {
            result: 1,
            masked: false,
        };
        let plain = Entry {
            result: 0,
            masked: false,
        };
        let o = Options::default();
        assert_eq!(b.check(&s, &stock, up, o, true), Err(Refusal::NeedSerenity));
        assert_eq!(b.check(&s, &stock, plain, o, true), Err(Refusal::NotEnough));
        s.store[0] = 3;
        s.store[1] = 1;
        assert_eq!(b.check(&s, &stock, plain, o, true), Ok(5));
        stock.insert(5, 99);
        assert_eq!(b.check(&s, &stock, plain, o, true), Err(Refusal::StockFull));
    }

    #[test]
    fn a_synthesis_counts_down_and_levels_the_moogle() {
        let b = book();
        let mut s = Save::default();
        s.store[0] = 6;
        s.store[1] = 1;
        s.store[2] = 1;
        let e = Entry {
            result: 0,
            masked: false,
        };
        let o = Options {
            bright: true,
            ..Options::default()
        };
        let mut p = b.cost(&s, e, o, true);
        // (3 × 2 + 1 × 3) × 2.
        assert_eq!(p.exp, 18);
        assert_eq!(p.consume, vec![(0, 3), (1, 1)]);
        assert_eq!(p.extras, vec![2]);
        assert!(p.step(&b, &mut s, false));
        assert_eq!((s.exp, s.store[0], s.store[1], s.store[2]), (1, 5, 0, 0));
        assert!(p.step(&b, &mut s, true));
        assert_eq!((s.exp, s.store[0]), (18, 3));
        assert!(!p.step(&b, &mut s, false));
        s.exp = 45;
        s.level = b.level_for(s.exp);
        assert_eq!(s.level, 1);
        let new = b.finish(&mut s, 0, true);
        // Serenity made the upgraded result; level 1's bit is set.
        assert_eq!(new, 1 << 1);
        assert!(s.flag(3) && !s.flag(4));
    }

    #[test]
    fn collections_reward_items_free_development_and_shops() {
        let b = book();
        let mut s = Save::default();
        let mut stock = Stock::new();
        s.lifetime[0] = 12;
        let c = b.collections(&mut s, &mut stock, false);
        assert_eq!(c.rows, vec![(0, true), (2, true)]);
        assert_eq!(c.flags, 2 | 0x10);
        assert_eq!(c.given, vec![4]);
        assert_eq!(c.unlocked, 1);
        assert_eq!(c.story_flags, vec![73]);
        assert!(s.flag(20));
        // Done once only.
        s.lifetime[1] = 1;
        let c = b.collections(&mut s, &mut stock, false);
        assert_eq!(c.new, 1 << 1);
        assert_eq!(c.flags, 4);
        assert!(s.flag(0) && bit(s.known, 2));
        assert_eq!(c.results, 1 << 2);
        assert_eq!(b.list(&s, List::Free, false).len(), 1);
    }

    #[test]
    fn the_creations_list_holds_what_was_made() {
        let b = book();
        let s = Save {
            made: 1 << 1 | 1 << 2,
            ..Save::default()
        };
        let l = b.list(&s, List::Creations, false);
        assert_eq!(l.iter().map(|e| e.result).collect::<Vec<_>>(), vec![1, 2]);
        // Shown all: recipe 1's upgrade exists, so 0..3 all list.
        assert_eq!(b.list(&s, List::Creations, true).len(), 4);
    }
}
