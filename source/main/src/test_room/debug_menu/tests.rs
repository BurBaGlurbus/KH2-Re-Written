use super::*;

fn test_row(action: Action) -> Row {
    Row {
        label: text("Row"),
        value: Vec::new(),
        action,
        enabled: true,
    }
}

#[test]
fn scroll_keeps_the_cursor_in_view() {
    assert_eq!(scroll(20, 0, 15), 20 + 1 - 15);
    assert_eq!(scroll(3, 10, 15), 3);
    assert_eq!(scroll(12, 5, 15), 5);
    // A page with header lines shows fewer rows.
    assert_eq!(scroll(12, 0, 11), 2);
}

#[test]
fn spell_items_cap_at_their_level() {
    assert_eq!(cap_of(ELEMENT_ITEMS[0]), MAX_SPELL);
    assert_eq!(cap_of(1), MAX_STOCK);
}

#[test]
fn tabs_wrap_in_both_directions() {
    let preview = |t| Page::Preview(t);
    assert_eq!(
        preview(PreviewTab::Playback).next_tab(1),
        Some(preview(PreviewTab::Motions))
    );
    assert_eq!(
        preview(PreviewTab::Playback).next_tab(-1),
        Some(preview(PreviewTab::Enemy))
    );
    assert_eq!(
        preview(PreviewTab::View).next_tab(5),
        Some(preview(PreviewTab::View))
    );
    assert_eq!(
        Page::Home(HomeTab::Help).next_tab(1),
        Some(Page::Home(HomeTab::Sora))
    );
    assert_eq!(
        Page::Home(HomeTab::Sora).next_tab(-1),
        Some(Page::Home(HomeTab::Help))
    );
    assert_eq!(Page::Items.next_tab(1), None);
}

#[test]
fn back_climbs_to_the_page_that_opened_it() {
    assert_eq!(Page::Home(HomeTab::Warp).parent(), None);
    assert_eq!(Page::Items.parent(), Some(Page::Home(HomeTab::Sora)));
    assert_eq!(Page::Rooms(2).parent(), Some(Page::Home(HomeTab::Warp)));
    assert_eq!(Page::Preview(PreviewTab::View).parent(), Some(Page::Actors));
    assert_eq!(Page::Actors.parent(), Some(Page::Home(HomeTab::Enemies)));
    assert!(leads_to(Action::Page(Page::Rooms(2)), Page::Rooms(2), None));
    assert!(!leads_to(
        Action::Page(Page::Rooms(3)),
        Page::Rooms(2),
        None
    ));
    assert!(leads_to(
        Action::SelectActor(4),
        Page::Preview(PreviewTab::Motions),
        Some(4)
    ));
    assert!(!leads_to(
        Action::SelectActor(5),
        Page::Preview(PreviewTab::Motions),
        Some(4)
    ));
}

#[test]
fn header_lines_leave_room_for_the_rows() {
    assert_eq!(Page::Home(HomeTab::Sora).visible_rows(), LINES);
    assert_eq!(Page::Home(HomeTab::Warp).visible_rows(), LINES - 1);
    assert_eq!(Page::Items.visible_rows(), LINES - 1);
    assert_eq!(
        Page::Preview(PreviewTab::Playback).visible_rows(),
        LINES - 2
    );
    assert_eq!(Page::Preview(PreviewTab::Motions).visible_rows(), LINES - 3);
}

#[test]
fn the_cursor_passes_over_section_headings() {
    let list = [
        test_row(Action::Section),
        test_row(Action::Restore),
        test_row(Action::Section),
        test_row(Action::LevelUp),
        test_row(Action::KnockOut),
    ];
    assert_eq!(settle(&list, 0), 1);
    assert_eq!(settle(&list, 2), 3);
    assert_eq!(step_cursor(&list, 1, 1), 3);
    assert_eq!(step_cursor(&list, 3, -1), 1);
    // Wrapping skips the heading at the top.
    assert_eq!(step_cursor(&list, 4, 1), 1);
    assert_eq!(step_cursor(&list, 1, -1), 4);
    // A list of headings only leaves the cursor where it is.
    let headings = [test_row(Action::Section), test_row(Action::Section)];
    assert_eq!(step_cursor(&headings, 0, 1), 0);
    assert_eq!(settle(&[], 3), 0);
}

#[test]
fn every_page_row_has_a_description() {
    use enemy_catalog::Category;
    for action in [
        Action::Page(Page::Items),
        Action::Page(Page::Forms),
        Action::Page(Page::Growth),
        Action::Page(Page::Roster(Category::Heartless)),
        Action::Page(Page::Roster(Category::Nobody)),
        Action::Page(Page::Roster(Category::Unresolved)),
        Action::Page(Page::Actors),
        Action::Page(Page::Preview(PreviewTab::Playback)),
        Action::Page(Page::Rooms(2)),
        Action::Restore,
        Action::ToggleScan,
        Action::Warp(2, 1),
        Action::PlaybackSpeed,
    ] {
        assert!(!action.describe().is_empty(), "{action:?}");
    }
}

/// Whether the menu font can show every character of `s`.
fn printable(s: &str) -> bool {
    s.chars()
        .all(|c| c == ' ' || text(&c.to_string())[0] != 0x01)
}

#[test]
fn every_line_uses_characters_the_font_has() {
    let pages = [
        Page::Home(HomeTab::Sora),
        Page::Home(HomeTab::Help),
        Page::Home(HomeTab::Warp),
        Page::Items,
        Page::Forms,
        Page::Growth,
        Page::Actors,
        Page::Roster(enemy_catalog::Category::Unresolved),
        Page::Preview(PreviewTab::Playback),
        Page::Preview(PreviewTab::Motions),
        Page::Rooms(4),
    ];
    for page in pages {
        for s in [page.title(), page.path(), page.hints().to_string()] {
            assert!(printable(&s), "{s}");
        }
    }
    for action in [
        Action::Page(Page::Actors),
        Action::Page(Page::Growth),
        Action::Item(1),
        Action::Growth(0),
        Action::KnockOut,
        Action::Form(0),
        Action::SaveStart,
    ] {
        assert!(printable(action.describe()), "{action:?}");
    }
}

#[test]
fn help_lists_every_field_hotkey() {
    let keys: Vec<&str> = HELP
        .iter()
        .find(|(heading, _)| *heading == "Field hotkeys")
        .map(|(_, rows)| rows.iter().map(|&(_, keys)| keys).collect())
        .unwrap_or_default();
    for key in [
        "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F11", "F12", "J", "Esc",
    ] {
        assert!(
            keys.iter().any(|k| k.split(", ").any(|part| part == key)),
            "{key} missing from Help"
        );
    }
    // Every help line uses only characters the menu font has.
    for (heading, rows) in HELP {
        for s in std::iter::once(*heading).chain(rows.iter().flat_map(|&(a, b)| [a, b])) {
            assert!(printable(s), "{s}");
        }
    }
}

#[test]
fn motion_settles_quickly() {
    let mut menu = DebugMenu {
        open: true,
        cursor: 6,
        ..DebugMenu::default()
    };
    menu.slide = 1.;
    // Two frames at 60 fps are not yet open; after the opening time
    // it is.
    menu.animate(1. / 60.);
    menu.animate(1. / 60.);
    assert!(menu.appear > 0. && menu.appear < 1.);
    assert!(menu.cursor_at > 0. && menu.cursor_at < 6.);
    for _ in 0..12 {
        menu.animate(1. / 60.);
    }
    assert_eq!(menu.appear, 1.);
    assert_eq!(menu.slide, 0.);
    assert_eq!(menu.cursor_at, 6.);
    menu.open = false;
    for _ in 0..5 {
        menu.animate(1. / 60.);
    }
    assert_eq!(menu.appear, 0.);
    assert_eq!(ease(0.), 0.);
    assert_eq!(ease(1.), 1.);
    assert!(ease(0.5) > 0.5);
}

#[test]
fn search_reads_back_what_the_menu_font_shows() {
    assert_eq!(plain(&text("Shadow 12")), "shadow 12");
    assert_eq!(plain(&text("Idle: slot 3.")), "idle: slot 3.");
    assert_eq!(plain(&text("N_HIT")), "n hit");
    assert!(searchable_char('a') && searchable_char('7') && searchable_char('-'));
    assert!(!searchable_char('_') && !searchable_char('#'));
}

#[test]
fn draws_put_text_inside_the_box() {
    let line = |label: &str, value: &str, look| Line {
        label: text(label),
        value: text(value),
        look,
        opens: true,
        adjustable: true,
    };
    let view = View {
        title: text("Enemy Preview"),
        position: text("3 / 40"),
        tabs: vec![text("Playback"), text("Motions"), text("Actions")],
        tab_open: 1,
        tab_at: 0.5,
        info: vec![text("Shadow - Idle"), text("Frame 1.0 / 48")],
        search: Some(text("Search: type to filter")),
        lines: vec![
            line("Play", "", Look::Section),
            line("Items", "12", Look::Normal),
            line("Level up", "Lv 3", Look::Disabled),
        ],
        selected: Some(1),
        cursor_at: 1.,
        scrollbar: Some([0., 0.5]),
        description: text("Change item stock and spell levels."),
        hints: text("Enter/A select   Esc/B back"),
        appear: 1.,
        ..View::default()
    };
    let widths = [10u8; 224];
    let d = draws(&view, 0, 1, &widths);
    assert_eq!(d.len(), 2);
    for draw in &d {
        let Draw::Quads { quads, .. } = draw else {
            panic!("quad draws")
        };
        for q in quads {
            for [x, y] in q.corners {
                assert!((BOX[0]..=BOX[2]).contains(&x) && (BOX[1]..=BOX[3]).contains(&y));
            }
        }
    }
    // A hidden view draws nothing visible.
    assert!(!View::default().visible());
}
