use super::*;

fn record(opcode: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = ((payload.len() + 4) as u16).to_le_bytes().to_vec();
    out.extend(opcode.to_le_bytes());
    out.extend(payload);
    out
}

fn words(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn one(opcode: u16, payload: &[u8]) -> Command {
    let mut script = record(opcode, payload);
    script.extend([0, 0]);
    read(&script).unwrap().remove(0)
}

#[test]
fn decodes_moves_turns_and_fades() {
    let mut p = words(&[3, 120]);
    p.extend(floats(&[1., 2., 3., 4., 5., 6., 0., 90., 0.]));
    p.extend(words(&[30, 24]));
    assert_eq!(
        one(0x47, &p),
        Command::Move {
            actor: 3,
            frame: 120,
            from: [1., 2., 3.],
            to: [4., 5., 6.],
            rotation: [0., 90., 0.],
            frames: 30,
            field_2e: 24,
        }
    );
    let mut p = words(&[10, 2, 1, 15]);
    p.extend(floats(&[45.]));
    assert_eq!(
        one(0x29, &p),
        Command::Turn {
            frame: 10,
            actor: 2,
            direction: 1,
            frames: 15,
            angle: 45.
        }
    );
    let mut p = words(&[5, 0]);
    p.extend([0x00, 0x80]);
    p.extend(words(&[20, 4]));
    assert_eq!(
        one(0x0e, &p),
        Command::Alpha {
            frame: 5,
            from: 0,
            to: 0x80,
            frames: 20,
            actor: 4
        }
    );
    // The cross-fade's mode is the length word's top bit.
    assert_eq!(
        one(0x1b, &words(&[7, 0x8000u16 as i16 | 12])),
        Command::CrossFade {
            frame: 7,
            frames: 12,
            mode: true
        }
    );
}

#[test]
fn decodes_a_spline_and_its_path() {
    let mut p = words(&[9, 0, 1, 0]);
    p.extend((1u32 << 29).to_le_bytes());
    p.extend(floats(&[100., 0., 0.]));
    let Command::SplineKeys { id, keys } = one(0x1d, &p) else {
        panic!()
    };
    assert_eq!((id, keys.len(), keys[0].value), (9, 1, 100.));
    let mut p = words(&[9, 2, 3, 0]);
    p.extend(floats(&[50.]));
    for k in 0..2 {
        let x = k as f32 * 50.;
        p.extend(floats(&[x, 0., 0., 0., 0., 0., 0., 0., 0., x]));
    }
    let Command::SplinePoints {
        id,
        curve,
        length,
        points,
    } = one(0x1e, &p)
    else {
        panic!()
    };
    assert_eq!((id, curve, length, points.len()), (9, 3, 50., 2));
    assert_eq!(points[1].position, [50., 0., 0.]);
    assert_eq!(points[1].distance, 50.);
}

#[test]
fn decodes_vibration_keys_and_layout_names() {
    let mut p = words(&[4, 0]);
    let mut block = b"VIBD".to_vec();
    for w in [0x100u32, 1, 0x18, 1, 0x20] {
        block.extend(w.to_le_bytes());
    }
    for w in [10u32, 200, 20, 80] {
        block.extend(w.to_le_bytes());
    }
    p.extend(block);
    assert_eq!(
        one(0x35, &p),
        Command::Vibration {
            frame: 4,
            motors: [vec![(10, 200)], vec![(20, 80)]]
        }
    );
    let mut p = words(&[620, 1]);
    p.extend(b"al_107s_2\0\0\0");
    assert_eq!(
        one(0x3d, &p),
        Command::Layout {
            frame: 620,
            sequence: 1,
            name: Some("al_107s_2".into())
        }
    );
    assert_eq!(
        one(0x3d, &words(&[700, 2])),
        Command::Layout {
            frame: 700,
            sequence: 2,
            name: None
        }
    );
}

#[test]
fn decodes_a_background_group_toggle() {
    let mut script = record(0x16, &[0x00, 0x00, 0x01, 0x01]);
    script.extend(record(0x16, &[0x2c, 0x01, 0x07, 0x00]));
    script.extend([0, 0]);
    assert_eq!(
        read(&script).unwrap(),
        vec![
            Command::BgGroup {
                frame: 0,
                group: 1,
                show: true
            },
            Command::BgGroup {
                frame: 300,
                group: 7,
                show: false
            }
        ]
    );
}

#[test]
fn decodes_records_and_terminator() {
    let mut script = record(0x0f, &[]);
    script.extend(record(0x08, &[0x45, 0x04, 0x12, 0x00]));
    let mut anim = Vec::new();
    for v in [0i16, 152, 0, -1, -1, 3, 0] {
        anim.extend(v.to_le_bytes());
    }
    anim.extend(b"anm_tt/X\0\0");
    script.extend(record(0x2c, &anim));
    script.extend([0, 0]);
    let commands = read(&script).unwrap();
    assert_eq!(commands[0], Command::Setup);
    assert_eq!(
        commands[1],
        Command::EndFrame {
            frame: 1093,
            field_02: 18
        }
    );
    let Command::Animation {
        end, actor, name, ..
    } = &commands[2]
    else {
        panic!()
    };
    assert_eq!((*end, *actor, name.as_str()), (152, 3, "anm_tt/X"));
    assert!(read(&script[..script.len() - 2]).is_err());
}

#[test]
fn camera_keys_split_flag_word() {
    let mut p = 7i16.to_le_bytes().to_vec();
    for ch in 0..8i16 {
        p.extend((ch.min(1)).to_le_bytes());
        p.extend(1i16.to_le_bytes());
    }
    p.extend([0, 0]); // align
    for (flag, value) in [(2u32 << 29, 1.5f32), ((1u32 << 29) | 0x1fff_fffc, -2.0)] {
        p.extend(flag.to_le_bytes());
        p.extend(value.to_le_bytes());
        p.extend(0f32.to_le_bytes());
        p.extend(0f32.to_le_bytes());
    }
    let mut script = record(0x13, &p);
    script.extend([0, 0]);
    let Command::CameraData(cam) = &read(&script).unwrap()[0] else {
        panic!()
    };
    assert_eq!(cam.id, 7);
    assert_eq!(cam.channels[0][0].interpolation, 2);
    assert_eq!(cam.channels[1][0].time, -4);
    assert_eq!(cam.channels[1][0].interpolation, 1);
}
