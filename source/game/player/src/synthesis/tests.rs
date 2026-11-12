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
