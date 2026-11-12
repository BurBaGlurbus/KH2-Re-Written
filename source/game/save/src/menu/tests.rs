use super::*;
use crate::slots::Summary;

struct Fake {
    slots: Vec<Slot>,
    saved: Vec<usize>,
    fail_save: bool,
}

fn valid(level: u8, modified: i64) -> Slot {
    Slot::Valid {
        summary: Summary {
            world: 2,
            area: 8,
            frames: 0,
            munny: 0,
            difficulty: 1,
            level,
            background: 0,
            background_flag: false,
            final_flag: false,
        },
        modified,
    }
}

impl Backend for Fake {
    fn slots(&self) -> Vec<Slot> {
        self.slots.clone()
    }
    fn load(&mut self, slot: usize) -> Option<SaveData> {
        self.slots[slot].is_valid().then(SaveData::blank)
    }
    fn save(&mut self, slot: usize, _: &SaveData) -> bool {
        if self.fail_save {
            return false;
        }
        self.slots[slot] = valid(1, 100);
        self.saved.push(slot);
        true
    }
    fn delete(&mut self, slot: usize) -> bool {
        self.slots[slot] = Slot::Empty;
        true
    }
    fn capture(&mut self) -> SaveData {
        SaveData::blank()
    }
}

fn fake() -> Fake {
    let mut slots = vec![Slot::Empty; SLOT_COUNT];
    slots[5] = valid(10, 50);
    slots[7] = valid(20, 90);
    slots[9] = Slot::Corrupt;
    Fake {
        slots,
        saved: Vec::new(),
        fail_save: false,
    }
}

fn run(menu: &mut Menu, b: &mut Fake, frames: u32) {
    for _ in 0..frames {
        menu.tick(b);
    }
}

fn events(menu: &mut Menu) -> Vec<Event> {
    menu.take_events()
        .into_iter()
        .filter(|e| !matches!(e, Event::Sound(_)))
        .collect()
}

#[test]
fn cursor_starts_on_the_latest_save_unless_one_was_just_used() {
    let b = fake();
    let m = Menu::new(Kind::Title, &b, None);
    assert_eq!(m.cursor.slot, 7);
    let m = Menu::new(Kind::Title, &b, Some(3));
    assert_eq!(m.cursor.slot, 3);
}

#[test]
fn save_point_has_two_rows_and_the_world_point_three() {
    let b = fake();
    let sp = Menu::new(Kind::SavePoint { world_map: false }, &b, None);
    assert_eq!(
        sp.top_rows().iter().map(|r| r.0).collect::<Vec<_>>(),
        [message::SAVE, message::TITLE_SCREEN]
    );
    let wp = Menu::new(Kind::SavePoint { world_map: true }, &b, None);
    assert_eq!(wp.top_rows().len(), 3);
}

#[test]
fn the_ending_menu_opens_on_the_save_list_and_back_leaves() {
    let mut b = fake();
    let mut m = Menu::new(Kind::Ending, &b, None);
    assert!(m.view().top.is_none());
    assert_eq!(m.view().list, Some(Purpose::Save));
    let _ = events(&mut m);
    m.input(Input::Back, &mut b);
    assert_eq!(events(&mut m), [Event::Closed]);
}

#[test]
fn saving_into_an_empty_slot_writes_then_returns_to_the_list() {
    let mut b = fake();
    let mut m = Menu::new(Kind::SavePoint { world_map: false }, &b, None);
    m.input(Input::Decide, &mut b); // Save
    assert!(m.view().list == Some(Purpose::Save));
    m.input(Input::Up, &mut b); // slot 6 (empty)
    assert_eq!(m.cursor.slot, 6);
    m.input(Input::Decide, &mut b);
    assert!(matches!(
        m.view().dialog,
        Some(Dialog::Info {
            message: message::SAVING
        })
    ));
    run(&mut m, &mut b, WORK_FRAMES);
    assert_eq!(events(&mut m), [Event::Saved { slot: 6 }]);
    assert_eq!(b.saved, [6]);
    assert!(m.view().dialog.is_none() && m.view().list.is_some());
    assert!(m.slots()[6].is_valid());
    // The view learns that its cards changed.
    assert_eq!(m.revision(), 1);
}

#[test]
fn overwriting_asks_first_and_no_leaves_the_file_alone() {
    let mut b = fake();
    let mut m = Menu::new(Kind::SavePoint { world_map: false }, &b, None);
    m.input(Input::Decide, &mut b);
    assert_eq!(m.cursor.slot, 7);
    m.input(Input::Decide, &mut b);
    assert_eq!(
        m.view().dialog,
        Some(Dialog::Ask {
            message: message::OVERWRITE_QUESTION,
            cursor: 0
        })
    );
    m.input(Input::Decide, &mut b); // No (default)
    assert!(m.view().dialog.is_none());
    assert!(b.saved.is_empty());
    m.input(Input::Decide, &mut b);
    m.input(Input::Left, &mut b);
    m.input(Input::Decide, &mut b); // Yes
    run(&mut m, &mut b, WORK_FRAMES * 2);
    assert_eq!(events(&mut m), [Event::Saved { slot: 7 }]);
}

#[test]
fn a_failed_write_shows_a_notice() {
    let mut b = fake();
    b.fail_save = true;
    let mut m = Menu::new(Kind::SavePoint { world_map: false }, &b, None);
    m.input(Input::Decide, &mut b);
    m.input(Input::Up, &mut b);
    m.input(Input::Decide, &mut b);
    run(&mut m, &mut b, WORK_FRAMES);
    assert_eq!(
        m.view().dialog,
        Some(Dialog::Notice {
            message: message::FAILED_SAVE
        })
    );
    m.input(Input::Decide, &mut b);
    assert!(m.view().dialog.is_none());
}

#[test]
fn title_load_loads_a_valid_slot_and_refuses_the_others() {
    let mut b = fake();
    let mut m = Menu::new(Kind::Title, &b, None);
    assert_eq!(m.cursor.slot, 7);
    m.input(Input::Up, &mut b);
    m.input(Input::Decide, &mut b); // slot 6: empty
    assert!(m.view().dialog.is_none());
    m.input(Input::Down, &mut b);
    m.input(Input::Decide, &mut b);
    run(&mut m, &mut b, WORK_FRAMES);
    let ev = events(&mut m);
    assert!(matches!(ev.as_slice(), [Event::Loaded { slot: 7, .. }]));
    assert_eq!(m.last_slot(), Some(7));
}

#[test]
fn delete_asks_then_removes() {
    let mut b = fake();
    let mut m = Menu::new(Kind::Title, &b, None);
    m.input(Input::Delete, &mut b);
    assert!(matches!(
        m.view().dialog,
        Some(Dialog::Ask {
            message: message::DELETE_QUESTION,
            ..
        })
    ));
    m.input(Input::Left, &mut b);
    m.input(Input::Decide, &mut b);
    run(&mut m, &mut b, WORK_FRAMES);
    assert_eq!(m.slots()[7], Slot::Empty);
    // Delete on an empty slot does nothing.
    m.input(Input::Delete, &mut b);
    assert!(m.view().dialog.is_none());
}

#[test]
fn world_map_and_title_rows_leave_after_confirming() {
    let mut b = fake();
    let mut m = Menu::new(Kind::SavePoint { world_map: true }, &b, None);
    m.input(Input::Down, &mut b);
    m.input(Input::Decide, &mut b); // World Map
    m.input(Input::Left, &mut b);
    m.input(Input::Decide, &mut b);
    run(&mut m, &mut b, 3);
    assert_eq!(events(&mut m), [Event::JumpToWorldMap]);
    let mut m = Menu::new(Kind::SavePoint { world_map: true }, &b, None);
    m.input(Input::Down, &mut b);
    m.input(Input::Down, &mut b);
    m.input(Input::Decide, &mut b); // Title Screen
    m.input(Input::Back, &mut b); // No
    assert!(m.view().top.is_some());
    m.input(Input::Decide, &mut b);
    m.input(Input::Left, &mut b);
    m.input(Input::Decide, &mut b);
    run(&mut m, &mut b, 3);
    assert_eq!(events(&mut m), [Event::ReturnToTitle]);
}

#[test]
fn back_closes_the_save_point_and_returns_from_the_list() {
    let mut b = fake();
    let mut m = Menu::new(Kind::SavePoint { world_map: false }, &b, None);
    m.input(Input::Decide, &mut b);
    m.input(Input::Back, &mut b);
    assert!(m.view().top.is_some());
    m.input(Input::Back, &mut b);
    assert_eq!(events(&mut m), [Event::Closed]);
}

#[test]
fn list_cursor_wraps_and_windows_four_rows() {
    let b = fake();
    let mut m = Menu::new(Kind::Title, &b, Some(0));
    let mut bb = fake();
    m.input(Input::Up, &mut bb);
    assert_eq!(m.cursor.slot, SLOT_COUNT - 1);
    for _ in 0..3 {
        m.input(Input::Down, &mut bb);
    }
    assert_eq!((m.cursor.slot, m.cursor.row), (2, 3));
    assert_eq!(m.window_start(), SLOT_COUNT - 1);
}
