use super::*;
use std::sync::Arc;

fn op(op: u16, args: &[u32]) -> ScriptOp {
    ScriptOp {
        op,
        args: args.to_vec(),
    }
}

fn event(
    id: u8,
    kind: u8,
    priority: u8,
    trigger: u32,
    ev: u32,
    script: Vec<ScriptOp>,
) -> WorldEvent {
    WorldEvent {
        id,
        kind,
        priority,
        trigger,
        event: ev,
        script,
    }
}

#[test]
fn program_jumps_find_their_area() {
    let areas = vec![
        vec![],
        vec![(0x33, 0), (0x38, 1)],
        vec![(0x33, 9), (0x40, 4)],
    ];
    assert_eq!(
        resolve_program(&areas, 2, 0x40),
        Some(Target {
            world: 2,
            area: 4,
            entrance: 0,
            spawn: Some(0x40),
        })
    );
    assert_eq!(resolve_program(&areas, 2, 0x41), None);
    assert_eq!(resolve_program(&areas, 9, 0x33), None);
}

#[test]
fn record_state_rules() {
    let mut r = WorldRecord {
        flags: 3,
        ..Default::default()
    };
    r.set_state(2);
    assert_eq!((r.state, r.flags), (2, 2));
    r.set_state(3);
    assert_eq!(r.state, 3);
    r.set_state(3);
    assert_eq!(r.state, 4);
    r.set_state(1);
    assert_eq!(r.state, 1);
}

#[test]
fn event_script_ops() {
    let mut s = WorldState::default();
    let apply = s.run_event_script(
        &[
            op(3, &[2, 4]),
            op(5, &[4]),
            op(4, &[4]),
            op(6, &[8]),
            op(7, &[2]),
            op(10, &[21]),
            op(8, &[1, 2]),
            op(12, &[33]),
            op(15, &[3]),
        ],
        true,
    );
    assert_eq!(s.records[2].state, 3);
    assert_eq!((s.records[4].state, s.records[4].flags), (2, 0));
    assert_eq!(s.records[8].flags, 1);
    assert_eq!(s.symbol_slot(21), 2);
    assert_eq!(s.symbol_slot(1), 0);
    assert!(s.episodes[1] & 2 != 0 && s.episodes_new[1] & 2 != 0);
    s.run_event_script(&[op(13, &[33])], false);
    assert!(s.episodes[1] & 2 != 0 && s.episodes_new[1] & 2 == 0);
    assert_eq!((apply, s.draw_group_set), (Some(3), 3));
    assert_eq!(s.run_event_script(&[op(15, &[7])], false), None);
    assert_eq!(s.draw_group_set, 7);
}

fn progress_with(tables: WorldTables) -> Progress {
    let mut p = Progress::new(vec![None; 19]);
    p.set_world_tables(Arc::new(tables));
    p
}

#[test]
fn flags_queue_world_events_and_hold_kind_one() {
    let mut p = progress_with(WorldTables {
        events: vec![
            event(1, 1, 5, 0x8ad, 0x1f6, vec![]),
            event(2, 0, 2, 0x8ad, 0x1f7, vec![op(3, &[2])]),
            event(3, 0, 9, 0x8ae, 0x1f7, vec![op(15, &[4])]),
            event(0x25, 0, 1, 0x8af, 0, vec![]),
        ],
        ..Default::default()
    });
    p.set(HOLD_FLAG);
    p.set(0x8ad);
    // Both marked; the kind-1 event is held back.
    assert!(p.world.event_seen(1) && p.world.event_seen(2));
    assert_eq!(p.world.queue, vec![2]);
    p.set(0x8ae);
    // Marked once only.
    p.set(0x8ad);
    assert_eq!(p.world.queue, vec![2, 3]);
    let (events, apply) = p.play_queued_world_events();
    assert_eq!(events, vec![0x1f7]);
    assert_eq!(apply, Some(4));
    assert_eq!(p.world.records[2].state, 2);
    assert!(p.world.queue.is_empty());
    // Event 0x25 is gated by event 0x73.
    p.world.event_bits[3] |= 1 << 0x13;
    p.set(0x8af);
    assert!(!p.world.event_seen(0x25));
}

#[test]
fn link_table_sets_results_and_recurses() {
    let c = |kind, id| Condition { kind, id };
    let mut conditions = [Condition::default(); 13];
    conditions[0] = c(1, 0x200b);
    conditions[1] = c(1, 0x140f);
    let mut second = [Condition::default(); 13];
    second[0] = c(1, 0x1834);
    let mut p = progress_with(WorldTables {
        links: vec![
            Link {
                result: c(1, 0x1834),
                conditions,
                need: 2,
            },
            Link {
                result: c(3, 5),
                conditions: second,
                need: 1,
            },
        ],
        ..Default::default()
    });
    p.set(0x200b);
    assert!(!p.test(0x1834));
    p.set(0x140f);
    assert!(p.test(0x1834));
    assert!(p.world.menu_flag(5));
}

#[test]
fn world_points_landing_grid_and_default_landing() {
    let tables = WorldTables {
        landing_cells: vec![
            LandingCell {
                point: 0,
                world: 7,
                cell: 1,
                picture: 0,
            },
            LandingCell {
                point: 1,
                world: 7,
                cell: 3,
                picture: 1,
            },
            LandingCell {
                point: 2,
                world: 7,
                cell: 2,
                picture: 2,
            },
        ],
        world_points: vec![
            WorldPoint {
                world: 7,
                area: 2,
                entrance: 0x63,
            },
            WorldPoint {
                world: 7,
                area: 6,
                entrance: 0x63,
            },
            WorldPoint {
                world: 7,
                area: 8,
                entrance: 0x63,
            },
        ],
        default_landings: vec![
            DefaultLanding {
                world: 7,
                set: 1,
                area: 0,
                entrance: 0,
            },
            DefaultLanding {
                world: 7,
                set: 2,
                area: 0x34,
                entrance: 0,
            },
        ],
        ..Default::default()
    };
    let mut p = progress_with(tables.clone());
    assert_eq!(p.landing_grid(&tables, 7), LandingGrid::default());
    p.world.enter_area_with_world_point(&tables, 7, 6);
    p.world.touch_point(0);
    let grid = p.landing_grid(&tables, 7);
    assert_eq!(grid.placed, 2);
    assert_eq!(grid.cells.len(), 3);
    assert!(grid.cells[1].is_none());
    assert_eq!(grid.cells[2].unwrap().target, Target::at(7, 6, 0x63));
    assert_eq!(p.default_landing(&tables, 7), Target::NONE);
    p.world.records[7].landing_set = 1;
    assert_eq!(p.default_landing(&tables, 7), Target::at(7, 0, 0));
    p.world.records[7].landing_set = 2;
    assert_eq!(p.default_landing(&tables, 7).spawn, Some(0x34));
}

#[test]
fn world_map_entry_and_special_points() {
    assert_eq!(world_map_entry(2), Target::at(WORLD_MAP, 0, 1));
    assert_eq!(world_map_entry(17), Target::at(WORLD_MAP, 0, 15));
    assert_eq!(world_map_entry(3), Target::at(WORLD_MAP, 0, 0));
    let mut p = Progress::new(vec![None; 19]);
    p.set(0x401e);
    assert!(p.world.point_touched(0xd) && p.world.point_touched(16));
    p.set(0x2023);
    assert!(p.world.point_touched(41));
}

#[test]
fn a_finished_story_opens_by_the_last_scripts_and_queues_nothing() {
    let mut p = progress_with(WorldTables {
        events: vec![
            event(
                1,
                2,
                149,
                0xffff_ffff,
                0x6c6,
                vec![op(4, &[2, 4]), op(15, &[24])],
            ),
            event(
                2,
                2,
                39,
                0xffff_ffff,
                0x71f,
                vec![op(5, &[2, 4]), op(15, &[10])],
            ),
            event(0x25, 2, 58, 0xffff_ffff, 0, vec![op(3, &[6])]),
            event(0x73, 2, 60, 0xffff_ffff, 0, vec![op(4, &[6])]),
        ],
        world_points: vec![
            WorldPoint {
                world: 2,
                area: 9,
                entrance: 0x63,
            };
            0x19
        ],
        ..Default::default()
    });
    p.finish_story();
    for w in [2, 4] {
        assert_eq!((p.world.records[w].state, p.world.records[w].flags), (2, 0));
    }
    assert_eq!(p.world.draw_group_set, 24);
    // Event 0x25 plays before the event that gates it.
    assert!(p.world.event_seen(0x25) && p.world.event_seen(0x73));
    assert!(p.world.queue.is_empty());
    assert!(p.world.point_touched(2));
    assert!(!p.world.point_touched(NO_OBJECT_POINT));
}

#[test]
fn open_episodes_stop_at_the_next_world() {
    let ep = |bit, world, index| Episode {
        bit,
        world,
        index,
        title: 0,
        help: 0,
    };
    let tables = WorldTables {
        episodes: vec![ep(32, 2, 1), ep(33, 2, 2), ep(2, 4, 1), ep(40, 2, 3)],
        ..Default::default()
    };
    let mut s = WorldState::default();
    s.run_event_script(&[op(12, &[33, 2, 40])], false);
    let open: Vec<u16> = s.open_episodes(&tables, 2).map(|e| e.bit).collect();
    assert_eq!(open, vec![33]);
    assert_eq!(s.open_episodes(&tables, 4).count(), 1);
}
