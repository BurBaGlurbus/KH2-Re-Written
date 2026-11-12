use super::*;
use crate::{Quad, Rng};
use data::object_effect::{Dpd, ShapeRef};
use std::collections::HashMap;

const CURSOR: usize = 0x20;
const ANIM: usize = 0x200;

fn put(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn putf(b: &mut [u8], at: usize, v: f32) {
    put(b, at, v.to_bits());
}

/// Synthetic DPD bytes: use_val list [56, 44, 64] at 0, one MegaBirth
/// keyframe at `CURSOR`, and a one-sprite shape 0 at `ANIM`.
fn dpd(edit: impl FnOnce(&mut [u8])) -> Dpd {
    let mut b = vec![0u8; 0x300];
    put(&mut b, 0, 56);
    put(&mut b, 4, 44);
    put(&mut b, 8, 64);
    let k = CURSOR;
    put(&mut b, k + 0xd0, 0xffff); // no VSF
    putf(&mut b, k + 0x4c, 1.);
    putf(&mut b, k + 0x50, 1.);
    putf(&mut b, k + 0xbc, 1.);
    putf(&mut b, k + 0xc0, 1.);
    putf(&mut b, k + 0xc4, 1.);
    edit(&mut b[k..k + 0xdc]);
    // Shape: one sequence (wait 0x200, loop) → frame of one sprite.
    b[ANIM + 6] = 1;
    b[ANIM + 0x10] = 0x20;
    b[ANIM + 0x13] = 0x02;
    b[ANIM + 0x14] = 0x80;
    let f = ANIM + 0x20;
    b[f + 2] = 1;
    put(&mut b, f + 4, 0x30);
    for (i, v) in [-16i16, -16, 16, 16, 0, 0, 16, 16].into_iter().enumerate() {
        b[f + 0x20 + 2 * i..f + 0x22 + 2 * i].copy_from_slice(&v.to_le_bytes());
    }
    b[f + 0x30..f + 0x38].copy_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x48, 0, 0, 0]);
    let mut shapes = HashMap::new();
    shapes.insert(
        0,
        ShapeRef {
            anim: ANIM,
            packet_size: 0,
        },
    );
    Dpd {
        bytes: b,
        pdata: Vec::new(),
        shapes,
        model_vertices: HashMap::new(),
        models: HashMap::new(),
        vsf: HashMap::new(),
        textures: Vec::new(),
    }
}

fn program() -> Program {
    Program {
        kind: crate::programs::MEGA_BIRTH,
        param_size: 0xd4,
        keys: 1,
        params: CURSOR,
        use_val: 0,
    }
}

fn part() -> Part {
    let mut part = Part {
        frame: 0,
        cur: IDENTITY,
        draw: IDENTITY,
        just_created: false,
        vars: vec![0; 164],
        cursors: vec![CURSOR],
        mega: HashMap::new(),
        mega_model: HashMap::new(),
        model_filter: HashMap::new(),
        vertex_override: None,
        ribbons: HashMap::new(),
        shipoly: HashMap::new(),
        thunder: HashMap::new(),
        serial: 1,
        parent: None,
        restarted: false,
        restart_pending: false,
    };
    // Colour variable u1 = 44: bytes +8..+0xb = 1.0 each.
    part.vars[52..56].fill(0x80);
    part
}

/// Runs `ticks` VM ticks (update, then draw) and returns the live slot
/// count after each and the last tick's quads.
fn run(dpd: &Dpd, ticks: usize, part: &mut Part, skip_between: bool) -> (Vec<usize>, Vec<Quad>) {
    let mut rng = Rng::default();
    let mut unsupported = Vec::new();
    let mut live = Vec::new();
    let mut quads = Vec::new();
    let p = program();
    let mut first = true;
    for _ in 0..ticks {
        for skip in [true, false] {
            if skip && !skip_between {
                continue;
            }
            quads.clear();
            let mut ctx = Ctx {
                dpd,
                world: IDENTITY,
                view: IDENTITY,
                ed60: IDENTITY,
                ede0: IDENTITY,
                scales: [1.; 3],
                origin: [0., 0., 0., 1.],
                colour: [1.; 4],
                parent_cur: None,
                skip,
                rng: &mut rng,
                quads: &mut quads,
                model_draws: &mut Vec::new(),
                triangles: &mut Vec::new(),
                refractions: &mut Vec::new(),
                screen: crate::DEFAULT_SCREEN_SCALE,
                heads: Vec::new(),
                births: Vec::new(),
                unsupported: &mut unsupported,
                catch_up: false,
                flags: &mut [0; 3],
                trail: None,
                user: &mut crate::UserLists::default(),
            };
            if first {
                create(&p, part, &mut ctx);
                first = false;
            }
            update(&p, CURSOR, part, &mut ctx);
            draw(&p, CURSOR, part, &mut ctx);
        }
        live.push(part.mega[&0].slots.iter().filter(|s| s.life != 0).count());
    }
    assert!(unsupported.is_empty());
    (live, quads)
}

#[test]
fn births_follow_the_interval_and_cap_and_slots_expire() {
    // Pool 4, 2 births per tick, every 2 ticks, life 3.
    let dpd = dpd(|k| {
        k[0x1c] = 4;
        k[0x1e] = 2;
        k[0x20] = 2;
        k[0x22] = 3;
    });
    let mut part = part();
    let (live, _) = run(&dpd, 7, &mut part, true);
    // Skip halves leave the timer alone; births reset it; slots born at
    // tick 2 free at tick 5 and are reused at tick 6.
    assert_eq!(live, [0, 2, 2, 4, 2, 4, 2]);
    assert_eq!(part.i16(64 + E_TIMER), 1);
    assert_eq!(part.i32(64 + E_POOL_SIZE), 4);
    let mut part2 = self::part();
    let (live, _) = run(&dpd, 3, &mut part2, false);
    assert_eq!(live, [0, 2, 2]);
}

#[test]
fn motion_fade_and_draw() {
    // One slot: sphere radius 10 along (0,1,0), speed 2, drift accel
    // 0.5 along axis (2,0,0), life 4, fade-in 2.
    let dpd = dpd(|k| {
        k[0x1c] = 1;
        k[0x1e] = 1;
        k[0x22] = 4;
        k[0x24] = 2;
        k[0x08] = 0x00;
        k[0x09] = 0x02;
        k[0x90..0x94].copy_from_slice(&1f32.to_le_bytes());
        k[0x98..0x9c].copy_from_slice(&2f32.to_le_bytes());
        k[0xa4..0xa8].copy_from_slice(&2f32.to_le_bytes());
        k[0xb4..0xb8].copy_from_slice(&0.5f32.to_le_bytes());
        k[0xb8..0xbc].copy_from_slice(&10f32.to_le_bytes());
    });
    let mut part = part();
    let (live, quads) = run(&dpd, 2, &mut part, true);
    assert_eq!(live, [1, 1]);
    let slot = part.mega[&0].slots[0];
    assert_eq!(slot.pos, [0.5, 12., 0., 0.]);
    assert_eq!((slot.life, slot.age, slot.fade), (3, 1, 64.));
    assert_eq!(part.vec4(64 + E_AXIS), [1., 0., 0., 0.]);
    // Drawn at the slot position, alpha 0x80 − 64 = 0.5.
    assert_eq!(quads.len(), 1);
    let q = quads[0];
    assert_eq!(q.corners[0], [-0.5, 11., 0.]);
    assert_eq!(q.corners[2], [1.5, 13., 0.]);
    assert_eq!(q.colour, [1., 1., 1., 0.5]);
    assert_eq!(q.blend, 0x48);
}
