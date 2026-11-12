use super::*;
use std::collections::HashMap;

struct World {
    rows: HashMap<u16, Row>,
    on: bool,
    items: HashMap<u16, AutoItem>,
}

impl Env for World {
    fn row(&self, id: u16) -> Option<Row> {
        self.rows.get(&id).copied()
    }
    fn offered(&self, _: &Shape) -> bool {
        self.on
    }
    fn auto_item(&self, item: u16) -> Option<AutoItem> {
        self.items.get(&item).copied()
    }
}

fn block() -> Row {
    Row {
        id: 664,
        exec: 664,
        argument: 664,
        flags: 0xb917,
        facing_cos: -1.,
        target_yaw: 0.,
        target_cos: -1.,
        priority: 100,
        mark: 5,
        ..Default::default()
    }
}

fn world() -> World {
    World {
        rows: [(664, block())].into(),
        on: true,
        items: HashMap::new(),
    }
}

fn sora() -> Sora {
    Sora {
        centre: [0., 85., 0.],
        radius: 35.,
        height: 55.,
        battle: true,
        class: 1,
        leader: true,
        ..Default::default()
    }
}

fn sphere(owner: u32, at: [f32; 3]) -> Shape {
    Shape {
        owner,
        group: 3,
        command: 664,
        centre: at,
        radius: 3000.,
        height: 3000.,
        owner_yaw: 0.,
        attack: None,
    }
}

fn inputs(shapes: Vec<Shape>) -> Inputs {
    Inputs {
        sora: sora(),
        shapes,
        ..Default::default()
    }
}

#[test]
fn a_wide_sphere_offers_its_command_in_battle_unless_its_group_is_off() {
    let mut w = world();
    let mut seed = 1;
    let i = inputs(vec![sphere(7, [0., 170., 750.])]);
    let o = search(&w, &i, &mut seed).unwrap();
    assert_eq!(
        (
            o.command(),
            o.candidate.target.owner,
            o.score,
            o.candidate.mode
        ),
        (664, 7, 750, 0)
    );
    // Locked on: half the distance.
    let mut l = i.clone();
    l.locked = Some(7);
    assert_eq!(search(&w, &l, &mut seed).unwrap().score, 375);
    // Out of the sphere.
    let far = inputs(vec![sphere(7, [0., 170., 3100.])]);
    assert!(search(&w, &far, &mut seed).is_none());
    w.on = false;
    assert!(search(&w, &i, &mut seed).is_none());
}

#[test]
fn no_control_dims_a_flag_bit_1_command_and_the_lion_never_sees_it() {
    let w = world();
    let mut seed = 1;
    let mut i = inputs(vec![sphere(7, [0., 170., 750.])]);
    i.sora.no_control = true;
    let o = search(&w, &i, &mut seed).unwrap();
    assert!(o.dimmed());
    assert_eq!(o.score & !DIMMED, 750);
    i.sora.no_control = false;
    i.sora.class = 0x14;
    assert!(search(&w, &i, &mut seed).is_none());
}

#[test]
fn higher_priority_wins_then_the_lower_score() {
    let mut w = world();
    let mut talk = block();
    talk.id = 31;
    talk.exec = 31;
    talk.priority = 120;
    w.rows.insert(31, talk);
    let mut seed = 1;
    let mut s = vec![sphere(1, [0., 170., 200.]), sphere(2, [0., 170., 900.])];
    s[1].command = 31;
    assert_eq!(
        search(&w, &inputs(s.clone()), &mut seed).unwrap().command(),
        31
    );
    s[1].command = 664;
    let o = search(&w, &inputs(s), &mut seed).unwrap();
    assert_eq!(o.candidate.target.owner, 1);
}

#[test]
fn the_shown_target_scores_shorter_and_the_offered_record_outranks_shapes() {
    let mut w = world();
    let mut follow = block();
    follow.id = 0x2c4;
    follow.exec = 0x2c4;
    follow.priority = 0;
    w.rows.insert(0x2c4, follow);
    let mut seed = 1;
    let s = vec![sphere(1, [0., 170., 400.]), sphere(2, [0., 170., 450.])];
    let mut i = inputs(s);
    i.shown = Some((
        664,
        Target {
            owner: 2,
            group: 3,
            attack: None,
        },
    ));
    // 450 x 0.8 = 360 beats 400.
    assert_eq!(search(&w, &i, &mut seed).unwrap().candidate.target.owner, 2);
    i.offered = Some((0x2c4, Target::default()));
    let o = search(&w, &i, &mut seed).unwrap();
    assert_eq!(
        (o.command(), o.priority, o.candidate.source),
        (0x2c4, OFFERED, Source::Offered)
    );
}

#[test]
fn the_taken_command_holds_the_slot_in_mode_8_until_a_higher_source() {
    let w = world();
    let mut seed = 1;
    let mut i = inputs(vec![sphere(7, [0., 170., 750.])]);
    let t = Target {
        owner: 7,
        group: 3,
        attack: None,
    };
    i.sora.hold = Some((664, t));
    let o = search(&w, &i, &mut seed).unwrap();
    assert_eq!(
        (o.priority, o.candidate.mode, o.candidate.source),
        (HOLD, MODE_HOLD, Source::Hold)
    );
    // A state-locked shape (0xca) takes over.
    let mut chained = block();
    chained.flags |= 0x40;
    chained.chain = 665;
    let mut w2 = world();
    w2.rows.insert(664, chained);
    i.sora.state = Some(665);
    let o = search(&w2, &i, &mut seed).unwrap();
    assert_eq!((o.priority, o.candidate.source), (STATE, Source::Shape));
}

#[test]
fn the_partner_command_outranks_shapes_and_the_offered_record_in_mode_7() {
    let mut w = world();
    let mut catch = block();
    catch.id = 28;
    catch.exec = 28;
    catch.priority = 255;
    w.rows.insert(28, catch);
    let mut seed = 1;
    let mut i = inputs(vec![sphere(7, [0., 170., 750.])]);
    i.offered = Some((664, Target::default()));
    i.sora.partner = Some((28, 9));
    let o = search(&w, &i, &mut seed).unwrap();
    assert_eq!(
        (
            o.command(),
            o.priority,
            o.candidate.mode,
            o.candidate.target.owner
        ),
        (28, PARTNER, MODE_PARTNER, 9)
    );
    assert_eq!(o.candidate.source, Source::Partner);
}

#[test]
fn a_form_mask_is_read_through_the_record_chain_and_a_group_lock_dims() {
    let mut w = world();
    let mut base = block();
    base.id = 0x298;
    base.exec = 0x298;
    base.form_mask = 1 << 2;
    let mut alias = block();
    alias.id = 700;
    alias.exec = 0x298;
    alias.group = 3;
    w.rows.insert(0x298, base);
    w.rows.insert(700, alias);
    let mut s = sora();
    assert_eq!(mode(&w, &alias, &s), 0);
    s.form = 2;
    assert_eq!(mode(&w, &alias, &s), MODE_DIM);
    s.form = 0;
    s.group_lock = 1 << 3;
    assert_eq!(mode(&w, &alias, &s), MODE_DIM);
}

#[test]
fn low_hp_offers_an_owned_auto_form_and_keeps_the_one_shown() {
    let mut w = world();
    for (item, cmd) in [(0x181u16, 0x226u16), (0x182, 0x227)] {
        let mut r = block();
        r.id = cmd;
        r.exec = 4;
        w.rows.insert(cmd, r);
        w.items.insert(
            item,
            AutoItem {
                kind: 0x13,
                held: true,
                command: cmd,
            },
        );
    }
    let mut i = inputs(vec![]);
    i.auto = Auto {
        menu_kind: Some(0),
        status: true,
        hp_low: true,
        ..Default::default()
    };
    let mut seed = 1;
    let o = search(&w, &i, &mut seed).unwrap();
    assert!(matches!(o.candidate.source, Source::Auto(0x181 | 0x182)));
    assert_eq!(o.priority, 0);
    i.shown = Some((0x226, Target::default()));
    let o = search(&w, &i, &mut seed).unwrap();
    assert_eq!(o.command(), 0x226);
    // Not in a submenu, not at full HP.
    i.auto.menu_kind = Some(1);
    assert!(search(&w, &i, &mut seed).is_none());
    i.auto.menu_kind = Some(0);
    i.auto.hp_low = false;
    assert!(search(&w, &i, &mut seed).is_none());
}

#[test]
fn the_random_index_matches_the_executable_scaling() {
    let mut seed = 1;
    assert_eq!(random_index(&mut seed, 1), 0);
    assert_eq!(seed, 0x10dcd);
    let mut seed = 0xffff_ffff / 0x10dcd + 1;
    // A draw near the top of the range picks the last choice.
    let i = random_index(&mut seed, 4);
    assert!(i < 4);
}

#[test]
fn the_slot_restarts_its_marker_on_a_new_target_and_hides_it_in_mode_8() {
    let w = world();
    let mut slot = Slot::default();
    let offer = |owner: u32, mode: u8| Offer {
        candidate: Candidate {
            command: 664,
            kind: 1,
            mode,
            target: Target {
                owner,
                group: 3,
                attack: None,
            },
            ..Default::default()
        },
        score: 10,
        priority: 100,
    };
    slot.update(&w, Some(offer(1, 0)), SlotState::default());
    let first = slot.marker_group().unwrap();
    assert_eq!(first.1, 0x3a);
    slot.update(&w, Some(offer(1, 0)), SlotState::default());
    assert_eq!(slot.marker_group(), Some(first));
    slot.update(&w, Some(offer(2, 0)), SlotState::default());
    assert_ne!(slot.marker_group().unwrap().0, first.0);
    slot.update(&w, Some(offer(2, MODE_HOLD)), SlotState::default());
    assert!(slot.marker_group().is_none());
    slot.update(&w, None, SlotState::default());
    assert!(!slot.shown.valid());
    assert_eq!(slot.shown.mode, MODE_DIM);
}

#[test]
fn triangle_takes_a_usable_command_and_buzzes_a_dimmed_one() {
    let row = block();
    let mut slot = Slot::default();
    assert_eq!(
        press(&mut slot, Manager::default(), true, None, |_| true),
        Some(Press::Menu)
    );
    slot.shown = Candidate {
        command: 664,
        mode: 0,
        ..Default::default()
    };
    assert_eq!(
        press(&mut slot, Manager::default(), true, Some(&row), |_| true),
        Some(Press::Taken {
            command: 664,
            argument: 664,
            cost: 0
        })
    );
    assert_eq!(
        press(&mut slot, Manager::default(), true, Some(&row), |_| false),
        Some(Press::Ignored)
    );
    let locked = Manager {
        locked: true,
        ..Default::default()
    };
    assert_eq!(press(&mut slot, locked, true, Some(&row), |_| true), None);
    assert_eq!(slot.shown.mode, MODE_DIM);
    assert_eq!(
        press(&mut slot, Manager::default(), true, Some(&row), |_| true),
        Some(Press::Refused)
    );
    assert_eq!(hold_after(&row, true), Some(664));
    let mut no_hold = row;
    no_hold.flags |= 0x200;
    assert_eq!(hold_after(&no_hold, true), None);
}

#[test]
fn can_act_follows_the_window_lockout_and_the_record_flags() {
    let row = block();
    let mut a = Actor {
        window: true,
        ..Default::default()
    };
    assert!(can_act(&a, &row, true));
    a.lockout = true;
    assert!(!can_act(&a, &row, true));
    // Flag bit 2 lets the command through outside a window.
    a = Actor::default();
    assert!(can_act(&a, &row, true));
    let mut strict = row;
    strict.flags &= !4;
    assert!(!can_act(&a, &strict, true));
    a.no_control = true;
    assert!(!can_act(&a, &row, true));
    // A command only for the field (flag bit 4 clear) in battle.
    let mut field = row;
    field.flags &= !0x10;
    assert!(!can_act(
        &Actor {
            window: true,
            ..Default::default()
        },
        &field,
        true
    ));
}

#[test]
fn the_ellipsoid_test_uses_both_extents() {
    assert!(shapes_touch([0.; 3], 10., 10., [0., 0., 19.], 10., 1.));
    assert!(!shapes_touch([0.; 3], 10., 10., [0., 0., 20.], 10., 1.));
    assert!(!shapes_touch([0.; 3], 10., 10., [0., 11., 0.], 10., 1.));
}

#[test]
fn shape_commands_take_the_clash_and_the_spawn_record() {
    assert_eq!(shape_command(5, 664, 0, None), 664);
    assert_eq!(shape_command(5, 0x83, 0, Some(31)), 31);
    assert_eq!(shape_command(5, 0x83, 0, None), 0x83);
    assert_eq!(shape_command(14, 0, 0x55, None), 0x55);
}
