use super::*;

#[test]
fn masks_hide_depth_tested_pixels_only() {
    let mut canvas = Canvas::new(1.);
    let white = [255u8; 16];
    let texture = Texture {
        rgba: &white,
        size: [2, 2],
        texel_scale: 1.,
    };
    let square = |x: f32| Quad {
        corners: [[x, 0.], [x + 4., 0.], [x, 4.], [x + 4., 4.]],
        uv: [0, 0, 2, 2],
        colors: [[1.; 4]; 4],
        blend: 0,
    };
    let draws = [
        Draw::Mask {
            polygons: vec![[[0., 0.], [4., 0.], [0., 4.], [4., 4.]]],
            z: 200,
        },
        Draw::Quads {
            quads: vec![square(0.), square(8.)],
            z: 100,
            sheet: 0,
        },
        Draw::Quads {
            quads: vec![square(0.)],
            z: 300,
            sheet: 0,
        },
    ];
    canvas.render(&draws, std::slice::from_ref(&texture));
    let pad = CANVAS_PAD.ceil() as usize;
    let alpha = |c: &Canvas, x: usize, y: usize| c.rgba[(y * c.width + x + pad) * 4 + 3];
    // z 100 is hidden by the z 200 mask; z 300 shows; unmasked shows.
    assert_eq!(alpha(&canvas, 1, 1), 255);
    assert_eq!(alpha(&canvas, 9, 1), 255);
    canvas.render(&draws[..2], std::slice::from_ref(&texture));
    assert_eq!(alpha(&canvas, 1, 1), 0);
    assert_eq!(alpha(&canvas, 9, 1), 255);
}

#[test]
fn a_looping_animation_draws_each_state_once() {
    let white = [255u8; 16];
    let texture = Texture {
        rgba: &white,
        size: [2, 2],
        texel_scale: 1.,
    };
    let frame = |alpha: f32| Draw::Quads {
        quads: vec![Quad {
            corners: [[0., 0.], [40., 0.], [0., 40.], [40., 40.]],
            uv: [0, 0, 2, 2],
            colors: [[1., 1., 1., alpha]; 4],
            blend: 0,
        }],
        z: 0,
        sheet: 0,
    };
    let mut canvas = Canvas::new(1.);
    let textures = std::slice::from_ref(&texture);
    assert!(canvas.render(&[frame(0.25)], textures));
    let first = canvas.rgba.clone();
    let tiles = canvas.drawn.len();
    assert!(tiles > 0);
    assert!(canvas.render(&[frame(0.75)], textures));
    assert_ne!(canvas.rgba, first);
    assert_eq!(canvas.drawn.len(), tiles * 2);
    // Back to the first state: the saved tiles, the same bytes.
    assert!(canvas.render(&[frame(0.25)], textures));
    assert_eq!(canvas.rgba, first);
    assert_eq!(canvas.drawn.len(), tiles * 2, "nothing new was drawn");
    // Nothing over a tile any more clears it.
    assert!(canvas.render(&[], textures));
    assert!(canvas.rgba.iter().all(|&b| b == 0));
    canvas.forget();
    assert_eq!(canvas.drawn.len(), 0);
}

#[test]
fn threaded_frames_match_one_thread() {
    let texture = Texture {
        rgba: &[
            255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 255, 255, 255, 0,
        ],
        size: [2, 2],
        texel_scale: 1.,
    };
    let full = |blend, alpha| Quad {
        corners: [[-90., 0.], [600., 0.], [-90., 416.], [600., 416.]],
        uv: [0, 0, 2, 2],
        colors: [
            [1., 1., 1., alpha],
            [0.5, 1., 1., 1.],
            [1., 0.2, 1., 1.],
            [1.; 4],
        ],
        blend,
    };
    let draws = [
        Draw::Quads {
            quads: vec![full(0, 1.), full(1, 0.5)],
            z: 0,
            sheet: 0,
        },
        Draw::Mask {
            polygons: vec![[[10., 10.], [300., 40.], [20., 380.], [400., 300.]]],
            z: 200,
        },
        Draw::Quads {
            quads: vec![full(0, 0.7), full(2, 0.3)],
            z: 100,
            sheet: 0,
        },
    ];
    let mut one = Canvas::new(1.);
    one.threads = 1;
    let mut many = Canvas::new(1.);
    many.threads = 5;
    for _ in 0..2 {
        one.render(&draws, std::slice::from_ref(&texture));
        many.render(&draws, std::slice::from_ref(&texture));
        assert!(one.rgba == many.rgba);
    }
    assert!(one.rgba.iter().any(|&b| b != 0));
}

/// Random quads, masks and blends over several frames (so the clears
/// are exercised), on one and on several threads.
#[test]
fn tiles_and_skips_draw_the_same_bytes_as_before() {
    let seed = std::cell::Cell::new(0x9e37_79b9_u32);
    let next = || {
        let mut s = seed.get();
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        seed.set(s);
        s
    };
    let texels: Vec<u8> = (0..32 * 32 * 4).map(|_| next() as u8).collect();
    let texture = Texture {
        rgba: &texels,
        size: [32, 32],
        texel_scale: 2.,
    };
    for scale in [1., 2.] {
        let mut tiled = Canvas::new(scale);
        let mut many = Canvas::new(scale);
        many.threads = 4;
        let mut before = reference::RefCanvas::new(scale);
        before.threads = 1;
        let mut mirror = tiled.rgba.clone();
        for frame in 0..12 {
            let f = || (next() % 10_000) as f32 / 10_000.;
            let mut draws = Vec::new();
            for _ in 0..(1 + frame % 4) {
                let quads = (0..(2 + frame * 3))
                    .map(|_| {
                        let (x, y) = (f() * 700. - 100., f() * 460. - 20.);
                        let (w, h) = (f() * if frame % 5 == 0 { 600. } else { 60. }, f() * 50.);
                        Quad {
                            corners: [
                                [x, y],
                                [x + w, y + f() * 9.],
                                [x - f() * 7., y + h],
                                [x + w, y + h],
                            ],
                            uv: [0, 0, 16, 16].map(|v: i32| v + (next() % 8) as i32),
                            colors: [
                                [f(), f(), f(), f() * 1.2],
                                [1.; 4],
                                [f(); 4],
                                [0.5, 1., f(), 1.],
                            ],
                            blend: (next() % 3) as i32,
                        }
                    })
                    .collect();
                draws.push(Draw::Quads {
                    quads,
                    z: [0, 100, 300][(next() % 3) as usize],
                    sheet: 0,
                });
                if next() % 2 == 0 {
                    let (x, y) = (f() * 500., f() * 400.);
                    draws.push(Draw::Mask {
                        polygons: vec![[
                            [x, y],
                            [x + 80., y + 5.],
                            [x, y + 70.],
                            [x + 90., y + 60.],
                        ]],
                        z: 200,
                    });
                }
            }
            let slice = std::slice::from_ref(&texture);
            // Each frame, then the same frame with one quad moved (most
            // tiles keep their pixels).
            for nudge in [false, true] {
                if nudge && let Some(Draw::Quads { quads, .. }) = draws.first_mut() {
                    quads[0].corners.iter_mut().for_each(|c| c[1] += 3.);
                }
                before.render(&draws, slice);
                // (A nudge may move a quad that draws nothing.)
                assert!(tiled.render(&draws, slice) || nudge);
                tiled.copy_redrawn(&mut mirror);
                // The redrawn rectangles carry the same bytes.
                for ([x, y, w, h], rgba) in tiled.redrawn() {
                    let (x, y, w, h) = (x as usize, y as usize, w as usize, h as usize);
                    for r in 0..h {
                        let at = ((y + r) * tiled.width + x) * 4;
                        assert!(rgba[r * w * 4..(r + 1) * w * 4] == tiled.rgba[at..at + w * 4]);
                    }
                }
                many.render(&draws, slice);
                assert!(tiled.rgba == before.rgba, "scale {scale} frame {frame}");
                assert!(mirror == tiled.rgba, "copied tiles, frame {frame}");
                assert!(
                    many.rgba == before.rgba,
                    "threads, scale {scale} frame {frame}"
                );
                // The same input again changes nothing.
                assert!(!tiled.render(&draws, slice));
                assert!(tiled.rgba == before.rgba);
                assert!(before.rgba.iter().any(|&b| b != 0));
            }
        }
    }
}

#[test]
fn low_hp_follows_integer_quarter() {
    let stats = |hp| GaugeStats {
        hp,
        max_hp: 20,
        mp: 100,
        max_mp: 100,
        drive_mode: 1,
        drive: 0,
        drive_level: 0,
        drive_max: 3,
        mp_charge: None,
        form_bars: 0,
        form_time: 0.,
        form_max_time: 0.,
    };
    assert_eq!(Gauge::state_of(&stats(5)), 1);
    assert_eq!(Gauge::state_of(&stats(6)), 0);
}

#[test]
fn the_second_friend_gauge_slides_up_while_party_slot_one_is_empty() {
    let group = |pitch| data::sprite_sequence::AnimationGroup {
        animations: 0..0,
        play_count: 0,
        loop_frames: [0; 2],
        light_position_x: 0,
        text_position_y: 0,
        text_scale: 0,
        ui_padding: 0,
        text_position_x: pitch,
    };
    let mut groups = vec![group(0); 0x4b];
    groups[FRIEND_INTRO] = group(40);
    let seq = Sequence {
        sprites: Vec::new(),
        parts: Vec::new(),
        sprite_groups: Vec::new(),
        animations: Vec::new(),
        groups,
    };
    let stats = FriendStats {
        hp: 10,
        max_hp: 10,
        mp: 5,
        max_mp: 5,
        event: 0,
    };
    let sheets = [&seq];
    fn root(g: &FriendGauge) -> &Element {
        &g.elements[g.find(Id::Root)]
    }
    let mut first = FriendGauge::new(&sheets, None, 0, &stats);
    let mut second = FriendGauge::new(&sheets, None, 1, &stats);
    assert_eq!(root(&second).offset, [0., 40.]);
    // The first gauge never slides; the second slides up once.
    first.partner_changed(false);
    first.update(&sheets, &stats);
    assert_eq!(root(&first).offset, [0., 0.]);
    second.partner_changed(false);
    second.update(&sheets, &stats);
    assert_eq!(root(&second).offset, [0., 0.]);
    assert_eq!(root(&second).queued, Some(FRIEND_LOOP[0]));
    assert!(second.slid);
    second.partner_changed(false);
    second.update(&sheets, &stats);
    assert!(second.slid);
    // Back down with 0x4a from its own place.
    second.partner_changed(true);
    second.update(&sheets, &stats);
    assert_eq!(root(&second).offset, [0., 40.]);
    assert!(!second.slid);
}
