use super::*;

#[test]
fn a_page_picture_code_names_its_group_and_place() {
    let b = [
        b'A', 0x0f, 3, 0x0f, 0x00, 0x84, 0x01, b'B', 0x10, 0x0f, 0, 0, 0, 0, 0, 0,
    ];
    assert_eq!(page_picture(&b, 0), Some(Some((4, [15, 388]))));
    assert_eq!(page_picture(&b, 9), Some(None));
    assert_eq!(page_picture(b"AB\0", 0), None);
}

#[test]
fn a_button_icon_is_measured_drawn_and_charged_like_a_glyph() {
    let widths = [10u8; 200];
    // "A{09 dc}B": the Xbox cell of 0xdc is 37 (24 wide, column 16 of
    // row 1); a PlayStation pad draws 70.
    let text = [0x21, 0x09, 0xdc, 0x22, 0x00];
    assert_eq!(measure_for_pad(&text, &widths, 1), (44, 24));
    let mut t = Text::new(text.to_vec(), 0x40808080, &widths);
    let g = t.draw(0, 0, &widths);
    assert_eq!(g.len(), 2);
    assert_eq!(t.icons.len(), 1);
    let icon = t.icons[0];
    // Page 44 x 24 centred at 0: left -22, baseline 12; the pen after
    // 'A' is -12, the square of 24 px starts 2 px right of it and ends
    // 3 px under the baseline.
    assert_eq!(icon.rect, [-10., -9., 14., 15.]);
    assert_eq!(icon.uv, [16 * 24, 24, 17 * 24, 48]);
    assert_eq!(icon.rgba, [1., 1., 1., 0.5]);
    // 'B' follows the icon's 24-px advance.
    assert_eq!(g[1].rect[0], 12.);
    t.pad = 2;
    t.draw(0, 0, &widths);
    assert_eq!(t.icons[0].uv[0], (70 % 21) * 24);
}

#[test]
fn code_lengths_follow_the_exe_table() {
    let expect = [
        (0x01, 1),
        (0x04, 2),
        (0x05, 7),
        (0x07, 5),
        (0x08, 4),
        (0x0f, 6),
        (0x10, 1),
        (0x11, 5),
        (0x12, 3),
        (0x13, 5),
        (0x16, 2),
        (0x17, 3),
        (0x19, 2),
    ];
    for (b, n) in expect {
        assert_eq!(code_length(b), n, "{b:#x}");
    }
}

#[test]
fn measures_lines_pages_and_rounds_to_even() {
    // Glyph widths: every glyph 10 px; 'A' = 0x21.
    let widths = [10u8; 200];
    // "AAA{nl}AA{10}A" → page 1: 30 x (24+2+24) = 50; page 2: 10 x 24.
    let text = [0x21, 0x21, 0x21, 0x02, 0x21, 0x21, 0x10, 0x21];
    assert_eq!(measure_page(&text, 0, &widths, 1), (30, 50, Some(7)));
    assert_eq!(measure_page(&text, 7, &widths, 1), (10, 24, None));
    assert_eq!(measure(&text, &widths), (30, 50));
    // A space is a third of the cell: 8 px; odd extents round up.
    assert_eq!(measure(&[0x21, 0x01], &widths), (18, 24));
}

#[test]
fn text_draws_whole_page_at_once_and_pages_on() {
    let widths = [10u8; 200];
    let text = [0x21, 0x02, 0x22, 0x10, 0x23, 0x00];
    let mut t = Text::new(text.to_vec(), 0x80808080, &widths);
    let g = t.draw(256, 336, &widths);
    assert!(t.complete);
    assert_eq!(g.len(), 2);
    // Page 10 x 50 centred: left 251, top 311; line 1 bottom 335 + 2,
    // and the 32-px cell rises from there.
    assert_eq!(g[0].rect, [251., 305., 275., 337.]);
    // Line 2 is 26 px lower; glyph 2 sits in column 2.
    assert_eq!(g[1].rect[3], 363.);
    assert_eq!(g[1].uv, [48, 0, 72, 32]);
    assert!(t.next_page(&widths));
    assert!(!t.complete);
    assert_eq!(t.draw(256, 336, &widths).len(), 1);
    assert!(!t.next_page(&widths));
}

#[test]
fn typewriter_cost_limits_glyphs_per_frame() {
    let widths = [10u8; 200];
    // {17:02 00}AAAA: two frames per glyph.
    let text = [0x17, 0x02, 0x00, 0x21, 0x21, 0x21, 0x21, 0x00];
    let mut t = Text::new(text.to_vec(), 0x80808080, &widths);
    assert_eq!(t.draw(0, 0, &widths).len(), 1);
    assert_eq!(t.draw(0, 0, &widths).len(), 2);
    assert!(!t.complete);
}

/// Synthetic window art: every group one frame long, played once.
fn window_sequence() -> Sequence {
    let group = data::sprite_sequence::AnimationGroup {
        animations: 0..0,
        play_count: 1,
        loop_frames: [0, 0],
        light_position_x: 0,
        text_position_y: 0,
        text_scale: 0,
        ui_padding: 0,
        text_position_x: 0,
    };
    Sequence {
        sprites: Vec::new(),
        parts: Vec::new(),
        sprite_groups: Vec::new(),
        animations: Vec::new(),
        groups: vec![group; 80],
    }
}

#[test]
fn a_notice_has_no_arrow_ignores_advance_and_closes_when_dismissed() {
    let seq = window_sequence();
    let widths = [10u8; 200];
    let mut w = TalkWindow::notice(&seq, vec![0x21, 0x21, 0x00], 0x80808080, &widths);
    for _ in 0..8 {
        assert!(w.step(true).is_empty());
    }
    assert_eq!(w.state, 2);
    assert!(w.arrow.is_none());
    w.dismiss();
    for _ in 0..8 {
        w.step(false);
    }
    assert!(w.deleted());
    // A talk window still waits for the advance with its arrow.
    let mut t = TalkWindow::balloon(&seq, vec![0x21, 0x00], 0x80808080, &widths);
    for _ in 0..4 {
        t.step(false);
    }
    assert_eq!(t.state, 2);
    assert!(t.arrow.is_some());
    assert_eq!(t.step(true), vec![ADVANCE_SOUND]);
}

#[test]
fn colour_codes_follow_the_world_table_and_the_text_alpha() {
    let widths = [10u8; 200];
    // A{04:0a}B{03}C{07:00 f0 f0 80}D, at half the opaque alpha for the
    // base colour's scaling.
    let text = [
        0x21, 0x04, 0x0a, 0x22, 0x03, 0x23, 0x07, 0x00, 0xf0, 0xf0, 0x80, 0x24, 0x00,
    ];
    let mut t = Text::new(text.to_vec(), 0x40050520, &widths);
    t.palette = Arc::from([(10, 0x802e00b8)]);
    let g = t.draw(0, 0, &widths);
    assert_eq!(g[0].rgba, color(0x40050520));
    assert_eq!(g[1].rgba, color(0x402e00b8));
    assert_eq!(g[2].rgba, color(0x40050520));
    assert_eq!(g[3].rgba, color(0x40f0f000));
    // An id the table lacks keeps the colour.
    let mut t = Text::new(vec![0x04, 0x63, 0x21, 0], 0x80050520, &widths);
    t.palette = Arc::from([(10, 0x802e00b8)]);
    assert_eq!(t.draw(0, 0, &widths)[0].rgba, color(0x80050520));
}

#[test]
fn the_close_plays_tail_then_box_and_drops_the_text_with_the_box() {
    let widths = [10u8; 200];
    let seq = window_sequence();
    let mut w = TalkWindow::new(&seq, vec![0x21, 0x00], 0x80050520, &widths);
    for _ in 0..8 {
        w.step(false);
    }
    assert_eq!(w.state, 2);
    assert!(!w.glyphs.is_empty());
    w.step(true);
    assert_eq!(w.state, 3);
    w.close();
    assert_eq!(w.state, 4);
    // The text stays through the tail's close (states 1 to 5).
    w.step(false);
    assert_eq!(w.state, 5);
    assert!(!w.glyphs.is_empty());
    // Then the box closes without it, and the window goes.
    let mut guard = 0;
    while w.state < 6 && guard < 8 {
        w.step(false);
        guard += 1;
    }
    assert_eq!(w.state, 6);
    assert!(w.glyphs.is_empty());
    for _ in 0..8 {
        w.step(false);
    }
    assert!(w.deleted());
}

#[test]
fn reads_libretto_ops() {
    let mut b = Vec::new();
    for (op, args) in [(1u16, vec![0x31f1u32]), (3, vec![7]), (0, vec![])] {
        b.extend(op.to_le_bytes());
        b.extend((args.len() as u16).to_le_bytes());
        for a in args {
            b.extend(a.to_le_bytes());
        }
    }
    assert_eq!(read_script(&b), vec![Op::Message(0x31f1), Op::Signal(7)]);
}
