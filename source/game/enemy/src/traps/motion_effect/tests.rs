//! The motion's switched-off effect list on synthetic objects.
use super::*;
use crate::traps::test_support::{ai_object, call, frame, world_with};
use crate::world::Object;

#[test]
fn an_id_takes_the_last_free_slot_once_and_leaves_its_first_slot() {
    let mut list = EMPTY;
    add(&mut list, 41);
    add(&mut list, 41);
    add(&mut list, 7);
    assert_eq!(list[15], 41);
    assert_eq!(list[14], 7);
    assert_eq!(list.iter().filter(|&&v| v >= 0).count(), 2);
    assert!(listed(&list, 41) && listed(&list, 7) && !listed(&list, 8));
    remove(&mut list, 41);
    assert_eq!(list[15], -1);
    assert!(!listed(&list, 41));
    // A full list keeps what it has.
    let mut full = [3; SLOTS];
    add(&mut full, 9);
    assert!(!listed(&full, 9));
}

#[test]
fn the_traps_switch_the_objects_own_list() {
    let mut world = world_with(&[0.]);
    let mut me = Object::bare(0);
    let mut f = frame();
    let a = ai_object(&mut f, 0, 1);
    call(
        &mut world,
        &mut me,
        &mut f,
        disable,
        &[Slot::address(a), Slot::int(44)],
    );
    let off = world.objects[1].as_ref().unwrap().sys.motion_effect_off;
    assert!(listed(&off, 44));
    call(
        &mut world,
        &mut me,
        &mut f,
        enable,
        &[Slot::address(a), Slot::int(44)],
    );
    let off = world.objects[1].as_ref().unwrap().sys.motion_effect_off;
    assert_eq!(off, EMPTY);
}
