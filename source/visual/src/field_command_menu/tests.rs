#[test]
fn a_world_layout_names_its_reaction_pen() {
    assert_eq!(layout_style("field2d/us/he1command.2dd", true), 1);
    assert_eq!(layout_style("field2d/us/tt6command.2dd", true), 0xb);
    assert_eq!(layout_style("field2d/us/tt6command.2dd", false), 3);
    assert_eq!(layout_style("field2d/us/zz0command.2dd", true), 0);
    assert_eq!(world_pen(Some(1)), 0xee);
    assert_eq!(world_pen(Some(0)), 0xe7);
    assert_eq!(world_pen(None), 0xe3);
}
use super::*;

/// A menu with no sequence behind it (input only).
fn bare(items: Vec<Item>, opens: Vec<Option<usize>>) -> CommandMenu {
    CommandMenu {
        root: Player {
            group: 0,
            time: 0.,
            state: 1,
            plays_left: 0,
        },
        slots: Vec::new(),
        counter: 0,
        items,
        reaction: None,
        reaction_pen: 0xea,
        reaction_glyph: TRIANGLE_GLYPH,
        reaction_draw: ReactionDraw::default(),
        bursts: Vec::new(),
        cursor: 0,
        last_cursor: None,
        last_count: 0,
        opens,
        second: Vec::new(),
        second_opens: Vec::new(),
        kind: FIRST_DECK,
        last_kind: FIRST_DECK,
        style: 0,
        last_style: 0,
        locked: false,
        overridden: [false; 8],
        sub: None,
        list: None,
        list_mode: 3,
        layout_style: None,
        shortcut: Vec::new(),
        last_list: false,
        last_shortcut: false,
    }
}

fn row(icon: u8, colour: usize) -> Item {
    Item {
        label: vec![0x2e],
        icon,
        colour,
    }
}

#[test]
fn the_reaction_prompt_pen_follows_the_world_layout() {
    assert_eq!(reaction_pen("field2d/us/tt0command.2dd", 0, false), 0xeb);
    assert_eq!(reaction_pen("tt6command.2dd", 0, false), 0xea);
    assert_eq!(reaction_pen("bb0command.2dd", 0, false), 0xec);
    assert_eq!(reaction_pen("lm0command.2dd", 0, false), 0xed);
    assert_eq!(reaction_pen("al0command.2dd", 0, false), 0xe3);
    assert_eq!(reaction_pen("al0command.2dd", 3, false), 0xe6);
    assert_eq!(reaction_pen("eh0command.2dd", 0, false), 0xe6);
    assert_eq!(reaction_pen("lk0command.2dd", 0, true), 0xea);
}

#[test]
fn a_list_deck_takes_the_row_of_the_pressed_face_button() {
    let mut menu = bare(vec![row(0, 0), row(0, 0), row(0, 5)], vec![None; 3]);
    menu.list = Some(vec![2, 3, 4]);
    let face = |k: u8| Buttons {
        face: 1 << k,
        ..Buttons::default()
    };
    // Square (bit 26) is selector 3: the second row.
    assert_eq!(menu.press(face(2)), Decision::Execute(1));
    // Cross (bit 27) names the third row, which cannot be used.
    assert_eq!(menu.press(face(3)), Decision::Invalid);
    // Circle names no row; decide and the D-pad do nothing.
    assert_eq!(menu.press(face(0)), Decision::None);
    let decide = Buttons {
        decide: true,
        down: true,
        ..Buttons::default()
    };
    assert_eq!(menu.press(decide), Decision::None);
    assert_eq!(menu.cursor, 0);
}

#[test]
fn left_swaps_the_decks_and_keeps_the_cursor_row() {
    let mut menu = bare(
        vec![row(1, 0), row(2, 0), row(3, 0), row(4, 0)],
        vec![None, Some(1), Some(2), Some(3)],
    );
    // Attack, Summon (blank: colour 5), Party, Limit.
    menu.second = vec![row(1, 0), row(0, 5), row(6, 0), row(7, 0)];
    menu.second_opens = vec![None, None, Some(8), Some(9)];
    menu.input(false, true, false);
    menu.input(false, true, false);
    let left = Buttons {
        left: true,
        ..Buttons::default()
    };
    assert_eq!(menu.press(left), Decision::Toggled);
    assert_eq!((menu.kind, menu.cursor), (SECOND_DECK, 2));
    // Party opens the party list; right opens it too.
    assert_eq!(menu.input(false, false, true), Decision::Open(2));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    assert_eq!(menu.press(right), Decision::Open(2));
    // A blank row neither opens nor executes.
    menu.input(true, false, false);
    assert_eq!(menu.press(right), Decision::None);
    assert_eq!(menu.input(false, false, true), Decision::Invalid);
    // With a submenu up, left closes it instead of swapping.
    menu.open_sub(8, vec![row(6, 0)]);
    assert_eq!(menu.press(left), Decision::Closed);
    assert_eq!(menu.kind, SECOND_DECK);
    // Back on the top level swaps back; a cursor past the other deck's
    // end returns to its first row (FUN_1403b1b80).
    menu.second.push(row(1, 0));
    menu.cursor = 4;
    assert_eq!(menu.press(left), Decision::Toggled);
    assert_eq!((menu.kind, menu.cursor), (FIRST_DECK, 0));
    // A locked menu does not swap.
    menu.locked = true;
    assert_eq!(menu.press(left), Decision::None);
    assert_eq!(menu.kind, FIRST_DECK);
}

#[test]
fn without_a_second_deck_the_first_stays_shown() {
    let mut menu = bare(
        vec![row(1, 0), row(2, 5), row(3, 0), row(4, 5)],
        vec![None, Some(1), Some(2), None],
    );
    let left = Buttons {
        left: true,
        ..Buttons::default()
    };
    // The duel's empty second deck: a swap leaves no rows and no Attack.
    assert_eq!(menu.press(left), Decision::Toggled);
    assert!(menu.rows().is_empty());
    assert_eq!(menu.input(false, false, true), Decision::None);
    // Held on the first deck: it comes back, and left no longer swaps.
    menu.hold_first_deck();
    assert_eq!((menu.kind, menu.rows().len()), (FIRST_DECK, 4));
    assert_eq!(menu.press(left), Decision::None);
    assert_eq!(menu.kind, FIRST_DECK);
    assert_eq!(menu.input(false, false, true), Decision::Execute(0));
}

#[test]
fn the_shortcut_menu_shows_its_own_rows_and_takes_no_deck_input() {
    let mut menu = bare(vec![row(1, 0), row(2, 0)], vec![None, Some(1)]);
    menu.shortcut = vec![row(2, 0), row(2, 5), row(2, 2), row(2, 0)];
    assert_eq!(menu.rows().len(), 2);
    menu.list = Some(SHORTCUT_SELECTORS.to_vec());
    menu.list_mode = SHORTCUT_DECK;
    assert!(menu.shortcut_up());
    assert_eq!(menu.rows().len(), 4);
    let keys = Buttons {
        up: true,
        decide: true,
        back: true,
        left: true,
        right: true,
        ..Buttons::default()
    };
    assert_eq!(menu.press(keys), Decision::None);
    assert_eq!((menu.kind, menu.cursor), (FIRST_DECK, 0));
    // The world pen in front of the button glyph (FUN_14015aab0).
    assert_eq!(world_pen(None), 0xe3);
    menu.list = None;
    assert!(!menu.shortcut_up());
    assert_eq!(menu.rows().len(), 2);
}

#[test]
fn execution_on_the_second_deck_reports_its_row() {
    let mut menu = bare(vec![row(1, 0)], vec![None]);
    menu.second = vec![row(1, 0), row(5, 0)];
    menu.second_opens = vec![None, None];
    menu.kind = SECOND_DECK;
    menu.input(false, true, false);
    assert_eq!(menu.rows()[menu.cursor].icon, 5);
    assert_eq!(menu.input(false, false, true), Decision::Execute(1));
    assert_eq!((menu.kind, menu.cursor), (SECOND_DECK, 0));
}

#[test]
fn text_advances_by_scaled_width() {
    let widths = [11u8; 100];
    let font = Font {
        widths: &widths,
        pad: 1,
    };
    let q = text_quads(&[0x2e, 0x01, 0x2e], [10., 20.], [1.; 4], &font);
    assert_eq!(q.len(), 2);
    // 'A' is glyph 14: cell (14 * 18, 0).
    assert_eq!(q[0].uv, [252, 0, 270, 24]);
    // 11 * 14/18 + 0.5 -> 9; space 6 * 14/18 + 0.5 -> 5.
    assert_eq!(q[1].corners[0][0], 10. + 9. + 5.);
}

#[test]
fn list_label_puts_the_button_glyph_left_of_the_text() {
    let label = glyph_label(list_pen(3), 0xdf, &[0x2e]);
    assert_eq!(
        label,
        [
            0x11, 0xe2, 0xff, 0x1c, 0, 0x09, 0xdf, 0x11, 2, 0, 0x1c, 0, 0x2e
        ]
    );
    let widths = [11u8; 100];
    let font = Font {
        widths: &widths,
        pad: 2,
    };
    let (glyphs, icons) = label_quads(&label, [10., 20.], [1.; 4], &font, 14.);
    // The codes' parameters draw nothing; the text starts 2 right of
    // the origin.
    assert_eq!(glyphs.len(), 1);
    assert_eq!(glyphs[0].corners[0][0], 12.);
    // Triangle on a PlayStation pad (0x1405c4d40 row 3): icon 67, a
    // 17 px square 2 right of x - 30.
    assert_eq!(icons.len(), 1);
    let i = &icons[0];
    assert_eq!(
        i.uv,
        [(67 % 21) * 24, (67 / 21) * 24, (67 % 21) * 24 + 24, 72 + 24]
    );
    assert_eq!(i.corners[0][0], 10. - 30. + 2.);
    assert_eq!(i.corners[3][0] - i.corners[0][0], 17.);
}

#[test]
fn cursor_wraps_and_execution_returns_to_top() {
    let items = (0..4)
        .map(|i| Item {
            label: vec![0x2e],
            icon: 1,
            colour: if i == 1 { 5 } else { 0 },
        })
        .collect();
    let mut menu = bare(items, Vec::new());
    menu.input(true, false, false);
    assert_eq!(menu.cursor, 3);
    assert_eq!(menu.input(false, false, true), Decision::Execute(3));
    assert_eq!(menu.cursor, 0);
    menu.input(false, true, false);
    assert_eq!(menu.input(false, false, true), Decision::Invalid);
}

#[test]
fn a_submenu_opens_executes_and_backs_out() {
    let items = (0..3)
        .map(|_| Item {
            label: vec![0x2e],
            icon: 2,
            colour: 0,
        })
        .collect();
    let mut menu = bare(items, vec![None, Some(1), None]);
    // Row 1 opens the submenu and the cursor stays on it.
    menu.input(false, true, false);
    assert_eq!(menu.input(false, false, true), Decision::Open(1));
    assert_eq!(menu.cursor, 1);
    let sub_items = vec![
        Item {
            label: vec![0x2e],
            icon: 2,
            colour: 0,
        },
        Item {
            label: vec![0x2e],
            icon: 2,
            colour: 5,
        },
    ];
    menu.open_sub(1, sub_items);
    // Back closes it without leaving the top row.
    assert_eq!(
        menu.input_with_back(false, false, false, true),
        Decision::Closed
    );
    assert_eq!(menu.cursor, 1);
    // Reopen, move to the unusable row (error), back to the usable one,
    // decide: the sub closes and the top cursor returns to 0.
    menu.open_sub(
        1,
        vec![
            Item {
                label: vec![0x2e],
                icon: 2,
                colour: 0,
            },
            Item {
                label: vec![0x2e],
                icon: 2,
                colour: 5,
            },
        ],
    );
    menu.input(false, true, false);
    assert_eq!(menu.input(false, false, true), Decision::Invalid);
    menu.input(true, false, false);
    assert_eq!(
        menu.input(false, false, true),
        Decision::ExecuteSub { row: 1, index: 0 }
    );
    assert!(menu.sub.is_none());
    assert_eq!(menu.cursor, 0);
}
