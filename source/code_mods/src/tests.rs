//! Synthetic modules in WebAssembly text: the API reads the snapshot and
//! records requests, permissions are enforced, and every fault turns only
//! the faulty mod off.

use super::*;

fn spec(permissions: &[Group], tick_ms: u32, memory_mb: u32) -> CodeSpec {
    CodeSpec {
        code: "mod.wasm".into(),
        api: ApiVersion::new(1, 0),
        license: String::new(),
        source: String::new(),
        permissions: permissions.iter().map(|g| g.bit()).fold(0, |a, b| a | b),
        needs: Vec::new(),
        limits: Limits {
            tick_ms,
            memory_mb,
            ..Limits::DEFAULT
        },
        settings: Vec::new(),
        title_entry: None,
        problems: Vec::new(),
    }
}

fn start(name: &str, wat: &str, spec: CodeSpec) -> ModStart {
    ModStart {
        id: name.into(),
        name: name.into(),
        wasm: wat.as_bytes().to_vec(),
        spec,
        cache: std::env::temp_dir().join(format!("kh2rw-code-mods-{}-{name}", std::process::id())),
        needs: Vec::new(),
        settings_file: None,
        assets: Vec::new(),
        measure: None,
        font_load: None,
    }
}

fn started(rt: &mut Runtime) {
    let until = Instant::now() + Duration::from_secs(30);
    while rt.slots.iter().any(|s| s.status == Status::Starting) {
        assert!(Instant::now() < until, "the mods start");
        std::thread::sleep(Duration::from_millis(5));
        rt.poll();
    }
}

const READER: &str = r#"(module
  (import "kh2" "key_down" (func $key_down (param i32) (result i32)))
  (import "kh2" "player_position" (func $pos (param i32) (result i32)))
  (import "kh2" "player_set_position" (func $set (param f32 f32 f32) (result i32)))
  (import "kh2" "control_lock" (func $lock (param i32)))
  (import "kh2" "hud_text" (func $text (param f32 f32 f32 i32 f32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (data (i32.const 100) "hello")
  (func (export "kh2_tick")
    (if (call $key_down (i32.const 10))
      (then
        (call $lock (i32.const 1))
        (drop (call $pos (i32.const 0)))
        (drop (call $set
          (f32.add (f32.load (i32.const 0)) (f32.const 1))
          (f32.load (i32.const 4))
          (f32.load (i32.const 8))))
        (drop (call $text (f32.const 10) (f32.const 20) (f32.const 24)
          (i32.const -1) (f32.const 0) (i32.const 0) (i32.const 100) (i32.const 5)))))))"#;

/// The tick's snapshot reaches the mod and its requests come back; a
/// function of a group the mod does not list keeps the mod from running.
#[test]
fn api_reads_snapshot_and_records_requests() {
    let camera = r#"(module
      (import "kh2" "camera_release" (func))
      (memory (export "memory") 1)
      (func (export "kh2_tick")))"#;
    let mut rt = Runtime::start(vec![
        start(
            "reader",
            READER,
            spec(
                &[Group::Input, Group::Player, Group::Control, Group::Hud],
                16,
                16,
            ),
        ),
        start("camera", camera, spec(&[Group::Hud], 16, 16)),
    ]);
    started(&mut rt);
    match &rt.slots[1].status {
        Status::Off(why) => assert!(why.contains("\"camera\" group"), "{why}"),
        s => panic!("the camera mod must be refused: {s:?}"),
    }
    let mut snap = Snapshot {
        tick: 7,
        player: Some(frame::Player {
            position: [5., 6., 7.],
            ..Default::default()
        }),
        ..Default::default()
    };
    snap.keys.down = 1 << 10;
    rt.tick(&Arc::new(snap));
    let requests: Vec<Requests> = rt.requests().map(|(_, r)| r.clone()).collect();
    assert_eq!(requests.len(), 1);
    let r = &requests[0];
    assert!(r.lock);
    assert_eq!(r.position, Some([6., 6., 7.]));
    assert_eq!(
        r.hud,
        vec![frame::HudDraw::Text {
            x: 10.,
            y: 20.,
            size: 24.,
            rgba: u32::MAX,
            align: 0.,
            face: 0,
            font: 0,
            text: "hello".into()
        }]
    );
    // The next tick without the key: the lock holds, the move does not.
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("still running");
    assert!(r.lock && r.position.is_none() && r.hud.is_empty());
}

/// `hud_hide` keeps its bits, `hud_hide_game` is all of them or none;
/// `player_hide_weapon` holds; `player_weapon_model` gives the snapshot's
/// name (its full length, the bytes cut to the room given) or -2.
#[test]
fn hide_parts_weapon_and_weapon_model() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "hud_hide" (func $hide (param i32)))
      (import "kh2" "hud_hide_game" (func $hide_game (param i32)))
      (import "kh2" "player_hide_weapon" (func $hide_weapon (param i32)))
      (import "kh2" "player_weapon_model" (func $weapon (param i32 i32) (result i32)))
      (import "kh2" "player_set_hp" (func $set_hp (param i32)))
      (import "kh2" "hud_text" (func $text (param f32 f32 f32 i32 f32 i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick") (local $n i32)
        (local.set $n (call $weapon (i32.const 16) (i32.const 4)))
        (call $set_hp (i32.add (local.get $n) (i32.const 100)))
        (if (i32.gt_s (local.get $n) (i32.const 0))
          (then (drop (call $text (f32.const 0) (f32.const 0) (f32.const 10)
            (i32.const -1) (f32.const 0) (i32.const 0) (i32.const 16) (i32.const 4)))))
        (if (i64.eq (call $tick) (i64.const 1))
          (then
            (call $hide (i32.const 0xff))
            (call $hide (i32.const 1))
            (call $hide_weapon (i32.const 1))))
        (if (i64.eq (call $tick) (i64.const 3))
          (then (call $hide_game (i32.const 1))))
        (if (i64.eq (call $tick) (i64.const 4))
          (then (call $hide_game (i32.const 0)) (call $hide_weapon (i32.const 0))))))"#;
    let mut rt = Runtime::start(vec![start(
        "hide",
        wat,
        spec(&[Group::Hud, Group::Control, Group::Player], 16, 16),
    )]);
    started(&mut rt);
    let snap = |tick: u64, weapon: &str| {
        Arc::new(Snapshot {
            tick,
            player: Some(frame::Player {
                weapon: weapon.into(),
                ..Default::default()
            }),
            ..Default::default()
        })
    };
    let mut seen = Vec::new();
    let mut names = Vec::new();
    for (tick, weapon) in [(1, "W_EX010"), (2, ""), (3, "W_EX010_10"), (4, "W_EX010")] {
        rt.tick(&snap(tick, weapon));
        let (_, r) = rt.requests().next().expect("running");
        seen.push((r.hide_hud, r.hide_weapon));
        let text = r.hud.iter().find_map(|h| match h {
            frame::HudDraw::Text { text, .. } => Some(text.clone()),
            _ => None,
        });
        names.push((r.hp, text));
    }
    assert_eq!(
        seen,
        vec![
            (frame::hud::COMMAND_MENU, true),
            (frame::hud::COMMAND_MENU, true),
            (frame::hud::ALL, true),
            (0, false)
        ]
    );
    // HP carries the length + 100 (HP is never below 0).
    let w = || Some("W_EX".to_owned());
    assert_eq!(
        names,
        vec![
            (Some(107), w()),
            (Some(100 + ERR_NONE), None),
            (Some(110), w()),
            (Some(107), w())
        ]
    );
}

/// `attack_sphere` and `model_show` are refused without their groups.
#[test]
fn attack_and_models_need_their_groups() {
    let attack = r#"(module
      (import "kh2" "attack_sphere" (func (param i32 i32 f32 f32 f32 f32 f32) (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")))"#;
    let model = r#"(module
      (import "kh2" "model_show" (func (param i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")))"#;
    let bounds = r#"(module
      (import "kh2" "model_bounds" (func (param i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")))"#;
    let all = [Group::Input, Group::Player, Group::Control, Group::Enemies];
    let mut rt = Runtime::start(vec![
        start("attack", attack, spec(&all, 16, 16)),
        start("model", model, spec(&[Group::Attack], 16, 16)),
        start("bounds", bounds, spec(&[Group::Attack], 16, 16)),
        start("attack-ok", attack, spec(&[Group::Attack], 16, 16)),
        start("model-ok", model, spec(&[Group::Models], 16, 16)),
    ]);
    started(&mut rt);
    let off = |i: usize| match &rt.slots[i].status {
        Status::Off(why) => why.clone(),
        s => panic!("{} must be off: {s:?}", rt.slots[i].name),
    };
    assert!(off(0).contains("\"attack\" group"), "{}", off(0));
    assert!(off(1).contains("\"models\" group"), "{}", off(1));
    assert!(off(2).contains("\"models\" group"), "{}", off(2));
    assert!(matches!(rt.slots[3].status, Status::Running { .. }));
    assert!(matches!(rt.slots[4].status, Status::Running { .. }));
}

/// Attack spheres: bad arguments return -1 and record nothing, a tick takes
/// at most `ATTACKS` (then -3), and the next tick starts empty. Each check
/// that passes sets one bit of the MP the mod asks for.
#[test]
fn attack_sphere_checks_and_caps() {
    let wat = r#"(module
      (import "kh2" "attack_sphere" (func $atk (param i32 i32 f32 f32 f32 f32 f32) (result i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (import "kh2" "tick_count" (func $tick (result i64)))
      (memory (export "memory") 1)
      (func (export "kh2_tick") (local $bits i32) (local $i i32) (local $r i32)
        (if (i64.ne (call $tick) (i64.const 0)) (then (return)))
        ;; radius 0, a negative height, atkp past 65535, a NaN centre
        (if (i32.eq (call $atk (i32.const 1) (i32.const 0) (f32.const 0) (f32.const 0) (f32.const 0)
              (f32.const 0) (f32.const 0)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 1)))))
        (if (i32.eq (call $atk (i32.const 1) (i32.const 0) (f32.const 0) (f32.const 0) (f32.const 0)
              (f32.const 50) (f32.const -1)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 2)))))
        (if (i32.eq (call $atk (i32.const 1) (i32.const 70000) (f32.const 0) (f32.const 0) (f32.const 0)
              (f32.const 50) (f32.const 0)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 4)))))
        (if (i32.eq (call $atk (i32.const 1) (i32.const 0) (f32.const nan) (f32.const 0) (f32.const 0)
              (f32.const 50) (f32.const 0)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 8)))))
        ;; a good one with the default row, then the cap
        (if (i32.eqz (call $atk (i32.const 7) (i32.const 0) (f32.const 1) (f32.const 2) (f32.const 3)
              (f32.const 40) (f32.const 0)))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 16)))))
        (loop $l
          (local.set $r (call $atk (i32.const 8) (i32.const 127) (f32.const 0) (f32.const 0)
            (f32.const 0) (f32.const 30) (f32.const 60)))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if $l (i32.lt_u (local.get $i) (i32.const 20))))
        (if (i32.eq (local.get $r) (i32.const -3))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 32)))))
        (call $mp (local.get $bits))))"#;
    let mut rt = Runtime::start(vec![start(
        "attack",
        wat,
        spec(&[Group::Attack, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!(r.mp, Some(63));
    assert_eq!(r.attacks.len(), api::ATTACKS);
    assert_eq!(
        r.attacks[0],
        frame::Attack {
            key: 7,
            atkp: 0,
            centre: [1., 2., 3.],
            radius: 40.,
            height: 0.,
        }
    );
    assert!(r.attacks[1..].iter().all(|a| a.key == 8 && a.atkp == 127));
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    assert!(r.attacks.is_empty());
}

/// A mod's own mesh: made from 36-byte vertices, u32 indices and a
/// picture, drawn with a finite matrix, deleted; bad counts, an index past
/// the vertices and unknown ids are refused.
#[test]
fn mesh_create_show_delete() {
    let wat = r#"(module
      (import "kh2" "mesh_create" (func $create (param i32 i32 i32 i32 i32 i32 i32) (result i32)))
      (import "kh2" "mesh_show" (func $show (param i32 i32 i32) (result i32)))
      (import "kh2" "mesh_delete" (func $delete (param i32) (result i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (import "kh2" "tick_count" (func $tick (result i64)))
      (memory (export "memory") 1)
      ;; Three vertices at 1000 (all zero but the second's x = 1.0, the third's y = 1.0).
      (data (i32.const 1036) "\00\00\80\3f")
      (data (i32.const 1076) "\00\00\80\3f")
      ;; Indices 0 1 2, then a bad triple 0 1 3.
      (data (i32.const 2000) "\00\00\00\00\01\00\00\00\02\00\00\00\00\00\00\00\01\00\00\00\03\00\00\00")
      ;; A 1 x 1 picture and the identity matrix.
      (data (i32.const 2100) "\ff\80\40\ff")
      (data (i32.const 2200) "\00\00\80\3f\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\3f\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\3f\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\3f")
      (func (export "kh2_tick") (local $bits i32) (local $id i32)
        (if (i64.ne (call $tick) (i64.const 0)) (then (return)))
        (if (i32.eq (call $create (i32.const 1000) (i32.const 2) (i32.const 2000) (i32.const 3) (i32.const 0) (i32.const 0) (i32.const 0)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 1)))))
        (if (i32.eq (call $create (i32.const 1000) (i32.const 3) (i32.const 2012) (i32.const 3) (i32.const 0) (i32.const 0) (i32.const 0)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 2)))))
        (local.set $id (call $create (i32.const 1000) (i32.const 3) (i32.const 2000) (i32.const 3) (i32.const 1) (i32.const 1) (i32.const 2100)))
        (if (i32.gt_s (local.get $id) (i32.const 0))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 4)))))
        (if (i32.eqz (call $show (local.get $id) (i32.const 2200) (i32.const 1)))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 8)))))
        (if (i32.eq (call $show (i32.const 99) (i32.const 2200) (i32.const 0)) (i32.const -4))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 16)))))
        (if (i32.eq (call $show (local.get $id) (i32.const 2200) (i32.const 4)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 32)))))
        (if (i32.eqz (call $show (local.get $id) (i32.const 2200) (i32.const 3)))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 128)))))
        (if (i32.eq (call $delete (i32.const 99)) (i32.const -4))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 64)))))
        (call $mp (local.get $bits))))"#;
    let mut rt = Runtime::start(vec![start(
        "mesh",
        wat,
        spec(&[Group::Models, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!(r.mp, Some(255));
    assert_eq!(r.mesh_draws.len(), 2);
    assert!(r.mesh_draws[0].front && !r.mesh_draws[0].lit);
    // Flag 2 (1.3): lit by the area's light.
    assert!(r.mesh_draws[1].front && r.mesh_draws[1].lit);
    match &r.meshes[..] {
        [
            frame::MeshOp::Put {
                vertices,
                indices,
                width,
                rgba,
                ..
            },
        ] => {
            assert_eq!(vertices.len(), 3);
            assert_eq!(vertices[1].position, [1., 0., 0.]);
            assert_eq!(indices[..], [0, 1, 2]);
            assert_eq!((*width, &rgba[..]), (1, &[0xff, 0x80, 0x40, 0xff][..]));
        }
        other => panic!("one mesh made, got {other:?}"),
    }
}

/// Models: names of A-Z, a-z, 0-9 and _ up to 32 long, a finite matrix, at
/// most `MODELS` a tick; `model_bounds` reads the snapshot's bounds, says a
/// missing model is missing and asks for one not read yet.
#[test]
fn model_show_checks_and_caps() {
    let wat = r#"(module
      (import "kh2" "model_show" (func $show (param i32 i32 i32) (result i32)))
      (import "kh2" "model_bounds" (func $bounds (param i32 i32 i32) (result i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (import "kh2" "tick_count" (func $tick (result i64)))
      (memory (export "memory") 1)
      (data (i32.const 100) "F_TT010")
      (data (i32.const 120) "F-TT010")
      (data (i32.const 140) "NOPE")
      (data (i32.const 160) "LATER")
      (data (i32.const 200) "\00\00\80\3f\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\3f\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\3f\00\00\00\00\00\00\c8\42\00\00\00\00\00\00\00\00\00\00\80\3f")
      (data (i32.const 300) "\00\00\c0\7f")
      (func (export "kh2_tick") (local $bits i32) (local $i i32) (local $r i32)
        (if (i64.ne (call $tick) (i64.const 0)) (then (return)))
        (if (i32.eq (call $show (i32.const 120) (i32.const 7) (i32.const 200)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 1)))))
        (if (i32.eq (call $show (i32.const 100) (i32.const 0) (i32.const 200)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 2)))))
        (if (i32.eq (call $show (i32.const 100) (i32.const 40) (i32.const 200)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 4)))))
        (if (i32.eq (call $show (i32.const 100) (i32.const 7) (i32.const 252)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 8)))))
        (loop $l
          (local.set $r (call $show (i32.const 100) (i32.const 7) (i32.const 200)))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if $l (i32.lt_u (local.get $i) (i32.const 5))))
        (if (i32.eq (local.get $r) (i32.const -3))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 16)))))
        (if (i32.and
              (i32.eq (call $bounds (i32.const 100) (i32.const 7) (i32.const 400)) (i32.const 1))
              (f32.eq (f32.load (i32.const 412)) (f32.const 30)))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 32)))))
        (if (i32.eq (call $bounds (i32.const 140) (i32.const 4) (i32.const 400)) (i32.const -4))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 64)))))
        (if (i32.eqz (call $bounds (i32.const 160) (i32.const 5) (i32.const 400)))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 128)))))
        (call $mp (local.get $bits))))"#;
    let mut rt = Runtime::start(vec![start(
        "model",
        wat,
        spec(&[Group::Models, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    let mut models = HashMap::new();
    models.insert("F_TT010".to_owned(), Some([-10., 0., -40., 30., 5., 40.]));
    models.insert("NOPE".to_owned(), None);
    rt.tick(&Arc::new(Snapshot {
        models: Arc::new(models),
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!(r.mp, Some(255));
    assert_eq!(r.models.len(), api::MODELS);
    assert_eq!(r.models[0].name, "F_TT010");
    let mut matrix = [0.; 16];
    for i in [0, 5, 10, 15] {
        matrix[i] = 1.;
    }
    // Column-major: the translation is 12, 13, 14 (x 100 here).
    matrix[12] = 100.;
    assert_eq!(r.models[0].matrix, matrix);
    assert_eq!(r.model_loads, vec!["LATER".to_owned()]);
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    assert!(r.models.is_empty() && r.model_loads.is_empty());
}

/// An endless loop, a trap and memory past the cap each turn that mod off
/// with a reason; the well-behaved mod beside them keeps running.
#[test]
fn faults_turn_only_that_mod_off() {
    let looping = r#"(module (memory (export "memory") 1)
      (func (export "kh2_tick") (loop $l (br $l))))"#;
    let trapping = r#"(module (memory (export "memory") 1)
      (func (export "kh2_tick") unreachable))"#;
    let growing = r#"(module (memory (export "memory") 1)
      (func (export "kh2_tick") (drop (memory.grow (i32.const 100)))))"#;
    let bad_pointer = r#"(module
      (import "kh2" "log" (func $log (param i32 i32 i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick") (call $log (i32.const 1) (i32.const 65530) (i32.const 100))))"#;
    let fine = r#"(module (memory (export "memory") 1) (func (export "kh2_tick")))"#;
    let mut rt = Runtime::start(vec![
        start("looping", looping, spec(&[], 5, 16)),
        start("trapping", trapping, spec(&[], 16, 16)),
        start("growing", growing, spec(&[], 16, 2)),
        start("pointer", bad_pointer, spec(&[], 16, 16)),
        start("fine", fine, spec(&[], 16, 16)),
    ]);
    started(&mut rt);
    let t = Instant::now();
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(t.elapsed() < Duration::from_secs(2), "the loop is cut off");
    let off = |i: usize| match &rt.slots[i].status {
        Status::Off(why) => why.clone(),
        s => panic!("{} must be off: {s:?}", rt.slots[i].name),
    };
    assert!(off(0).contains("past its time"), "{}", off(0));
    assert!(off(1).contains("stopped itself"), "{}", off(1));
    assert!(off(2).contains("kh2_tick"), "{}", off(2));
    assert!(off(3).contains("outside the mod's memory"), "{}", off(3));
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(matches!(rt.slots[4].status, Status::Running { .. }));
    assert_eq!(rt.requests().count(), 1);
}

/// A `mod.json` with settings pages, as the Skate 3 mod writes them.
const SETTINGS_JSON: &str = r#"{
  "code": "mod.wasm", "api": "1.1", "permissions": ["settings", "control"],
  "settings": [
    { "id": "skate", "title": "Skating", "help": "Riding.", "options": [
      { "id": "enabled", "title": "Skating", "kind": "toggle", "default": 1 },
      { "id": "board", "title": "Board", "kind": "choice", "default": 9,
        "choices": [ { "title": "Drawn Keyblade", "value": "" },
                     { "title": "Kingdom Key", "value": "W_EX010" } ] },
      { "id": "ride_key", "kind": "choice", "default": 1, "choices": ["J", "K", "G"] },
      { "id": "volume", "title": "Skate sounds", "kind": "number",
        "min": 0, "max": 10, "step": 2, "default": 50 }
    ]},
    { "id": "mw2", "title": "MW2", "options": [
      { "id": "fov", "kind": "number", "min": 65, "max": 90, "step": 5 }
    ]}
  ]
}"#;

fn read_spec(json: &str) -> CodeSpec {
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(json).expect("the test's mod.json is JSON");
    let mut warnings = Vec::new();
    read(&map, &mut warnings).expect("a code mod")
}

/// The pages and options are read, defaults brought into range (a choice's
/// default past its last is its last, a number's past its max is the max,
/// a number with none is its min); a choice's title stands in for a value.
#[test]
fn settings_parse_with_clamped_defaults() {
    let spec = read_spec(SETTINGS_JSON);
    assert!(spec.problems.is_empty(), "{:?}", spec.problems);
    assert!(spec.allows(Group::Settings));
    let pages = &spec.settings;
    assert_eq!(pages.len(), 2);
    assert_eq!(
        (pages[0].title.as_str(), pages[0].help.as_str()),
        ("Skating", "Riding.")
    );
    assert_eq!(pages[1].help, "");
    let defaults: Vec<i32> = pages[0].options.iter().map(|o| o.default).collect();
    assert_eq!(defaults, vec![1, 1, 1, 10]);
    assert_eq!(pages[0].options[2].title, "ride_key");
    assert_eq!(pages[1].options[0].default, 65);
    let v = settings::Values::new(spec.settings.clone());
    assert_eq!(v.get("skate.enabled"), Some(1));
    assert_eq!(v.get("mw2.fov"), Some(65));
    assert_eq!(v.get("skate.nope"), None);
    assert_eq!(v.get("nope.enabled"), None);
    assert_eq!(v.get("skate"), None);
    assert_eq!(v.text("skate.board").as_deref(), Some("W_EX010"));
    assert_eq!(v.text("skate.ride_key").as_deref(), Some("K"));
    assert_eq!(v.text("skate.volume"), None);
    let o = &pages[0].options;
    assert_eq!(
        (o[0].shown(1), o[0].shown(0)),
        ("On".to_owned(), "Off".to_owned())
    );
    assert_eq!(o[1].shown(0), "Drawn Keyblade");
    assert_eq!(o[3].shown(4), "4");
}

/// Bad pages and options are problems (the mod does not run), and pages
/// need the "settings" permission.
#[test]
fn settings_problems() {
    let bad = |settings: &str, permissions: &str| {
        read_spec(&format!(
            r#"{{"code": "m.wasm", "api": "1.1", "permissions": {permissions}, "settings": {settings}}}"#
        ))
        .problems
    };
    let ok = r#"[{"id": "a", "options": [{"id": "t", "kind": "toggle"}]}]"#;
    assert!(bad(ok, r#"["settings"]"#).is_empty());
    assert!(bad(ok, "[]")[0].contains("\"settings\""));
    for (settings, says) in [
        (r#"{"id": "a"}"#, "list of pages"),
        (r#"[{"id": "A", "options": []}]"#, "page id"),
        (r#"[{"id": "a"}]"#, "\"options\""),
        (
            r#"[{"id": "a", "options": [{"id": "t", "kind": "slider"}]}]"#,
            "\"kind\"",
        ),
        (
            r#"[{"id": "a", "options": [{"id": "t-1", "kind": "toggle"}]}]"#,
            "setting id",
        ),
        (
            r#"[{"id": "a", "options": [{"id": "t", "kind": "choice", "choices": []}]}]"#,
            "1 to 32",
        ),
        (
            r#"[{"id": "a", "options": [{"id": "n", "kind": "number", "min": 5, "max": 3}]}]"#,
            "min",
        ),
        (
            r#"[{"id": "a", "options": [{"id": "n", "kind": "number", "min": 1, "max": 3, "step": 0}]}]"#,
            "step",
        ),
        (
            r#"[{"id": "a", "options": [{"id": "t", "kind": "toggle"}, {"id": "t", "kind": "toggle"}]}]"#,
            "twice",
        ),
        (
            r#"[{"id": "a", "options": []}, {"id": "a", "options": []}]"#,
            "twice",
        ),
        (
            r#"[{"id": "a", "options": [{"id": "t", "kind": "toggle", "default": "on"}]}]"#,
            "default",
        ),
    ] {
        let p = bad(settings, r#"["settings"]"#);
        assert!(p.iter().any(|p| p.contains(says)), "{settings}: {p:?}");
    }
    let pages: Vec<String> = (0..9)
        .map(|i| format!(r#"{{"id": "p{i}", "options": []}}"#))
        .collect();
    assert!(bad(&format!("[{}]", pages.join(",")), r#"["settings"]"#)[0].contains("at most 8"));
    let id = "a".repeat(25);
    assert!(
        !bad(
            &format!(r#"[{{"id": "{id}", "options": []}}]"#),
            r#"["settings"]"#
        )
        .is_empty()
    );
}

/// Steps: a toggle flips, a choice wraps both ways, a number moves by its
/// step and stops at its ends; `set` clamps.
#[test]
fn settings_steps_and_clamping() {
    let mut v = settings::Values::new(read_spec(SETTINGS_JSON).settings);
    assert_eq!(v.step(0, 0, true), Some(0));
    assert_eq!(v.step(0, 0, false), Some(1));
    assert_eq!(v.step(0, 2, true), Some(2));
    assert_eq!(v.step(0, 2, true), Some(0));
    assert_eq!(v.step(0, 2, false), Some(2));
    assert_eq!(v.step(0, 3, true), Some(10));
    assert_eq!(v.step(0, 3, false), Some(8));
    assert!(v.set(0, 3, -5));
    assert_eq!(v.get("skate.volume"), Some(0));
    assert_eq!(v.step(0, 3, false), Some(0));
    assert!(!v.set(0, 3, 0), "no change");
    assert!(v.set(1, 0, 1000));
    assert_eq!(v.get("mw2.fov"), Some(90));
    assert!(!v.set(5, 0, 1), "no such page");
}

/// Values are kept in their file and read back; a value for an option the
/// mod no longer has, one out of range or of the wrong type is left at the
/// default, as is everything when the file is not JSON.
#[test]
fn settings_kept_and_read_back() {
    let dir = std::env::temp_dir().join(format!("kh2rw-mod-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("mod-settings").join("skate3.json");
    let pages = read_spec(SETTINGS_JSON).settings;
    let mut v = settings::Values::kept(pages.clone(), file.clone());
    assert_eq!(v.get("skate.board"), Some(1), "no file yet: defaults");
    v.set(0, 1, 0);
    v.set(0, 3, 4);
    v.set(1, 0, 80);
    let back = settings::Values::kept(pages.clone(), file.clone());
    assert_eq!(back, v);
    assert_eq!(back.text("skate.board").as_deref(), Some(""));
    std::fs::write(
        &file,
        r#"{"skate.board": 7, "skate.volume": "4", "skate.gone": 1, "mw2.fov": 70, "skate.enabled": 0}"#,
    )
    .unwrap();
    let stale = settings::Values::kept(pages.clone(), file.clone());
    assert_eq!(stale.get("skate.board"), Some(1));
    assert_eq!(stale.get("skate.volume"), Some(10));
    assert_eq!(stale.get("mw2.fov"), Some(70));
    assert_eq!(stale.get("skate.enabled"), Some(0));
    std::fs::write(&file, "not json").unwrap();
    let broken = settings::Values::kept(pages.clone(), file.clone());
    assert_eq!(broken.get("mw2.fov"), Some(65));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `settings_get` and `settings_text` from a mod: values, a choice's text
/// cut to the room given with its full length returned, -1 for what is not
/// there; a change from the menu shows on the next tick. Without the
/// "settings" permission the mod does not start.
#[test]
fn settings_get_and_text_from_a_mod() {
    let wat = r#"(module
      (import "kh2" "settings_get" (func $get (param i32 i32) (result i32)))
      (import "kh2" "settings_text" (func $text (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (import "kh2" "hud_text" (func $draw (param f32 f32 f32 i32 f32 i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 100) "skate.volume")
      (data (i32.const 120) "skate.board")
      (data (i32.const 140) "skate.nope")
      (data (i32.const 160) "skate.enabled")
      (func (export "kh2_tick") (local $n i32) (local $bits i32)
        (call $hp (call $get (i32.const 100) (i32.const 12)))
        (local.set $n (call $text (i32.const 120) (i32.const 11) (i32.const 200) (i32.const 4)))
        (drop (call $draw (f32.const 0) (f32.const 0) (f32.const 10)
          (i32.const -1) (f32.const 0) (i32.const 0) (i32.const 200) (i32.const 4)))
        (local.set $bits (local.get $n))
        (if (i32.eq (call $get (i32.const 140) (i32.const 10)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 0x100)))))
        (if (i32.eq (call $text (i32.const 100) (i32.const 12) (i32.const 200) (i32.const 4)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 0x200)))))
        (if (i32.eq (call $get (i32.const 100) (i32.const 0)) (i32.const -1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 0x400)))))
        (if (i32.eq (call $get (i32.const 160) (i32.const 13)) (i32.const 1))
          (then (local.set $bits (i32.or (local.get $bits) (i32.const 0x800)))))
        (call $mp (local.get $bits))))"#;
    let mut with = spec(&[Group::Settings, Group::Control, Group::Hud], 16, 16);
    with.settings = read_spec(SETTINGS_JSON).settings;
    let mut without = spec(&[Group::Control, Group::Hud], 16, 16);
    without.settings = with.settings.clone();
    let mut rt = Runtime::start(vec![
        start("settings", wat, with),
        start("no-permission", wat, without),
    ]);
    started(&mut rt);
    match &rt.slots[1].status {
        Status::Off(why) => assert!(why.contains("\"settings\" group"), "{why}"),
        s => panic!("the mod without the permission must be off: {s:?}"),
    }
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    // "W_EX010" is 7 bytes; 4 of them fit.
    assert_eq!((r.hp, r.mp), (Some(10), Some(7 | 0xf00)));
    let drawn = r.hud.iter().find_map(|h| match h {
        frame::HudDraw::Text { text, .. } => Some(text.clone()),
        _ => None,
    });
    assert_eq!(drawn.as_deref(), Some("W_EX"));
    // The camp menu changes them: the next tick sees it.
    {
        let mut v = rt.slots[0].settings.lock().unwrap();
        v.set(0, 3, 6);
        v.set(0, 1, 0);
        v.set(0, 0, 0);
    }
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!((r.hp, r.mp), (Some(6), Some(0x700)));
}

/// The SDK (modding/sdk) declares exactly the host's functions, and says
/// the host's API version: a function added without the SDK, or a minor
/// bump in one and not the other, fails here.
#[test]
fn sdk_matches_host_api() {
    let sys = include_str!("../../../modding/sdk/src/sys.rs");
    let mut declared: Vec<&str> = sys
        .split("fn ")
        .skip(1)
        .filter_map(|s| s.split('(').next())
        .map(str::trim)
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
        .collect();
    declared.sort_unstable();
    let mut host: Vec<&str> = FUNCTIONS.iter().map(|(n, _)| *n).collect();
    host.sort_unstable();
    assert_eq!(declared, host, "modding/sdk/src/sys.rs and api::FUNCTIONS");

    let newest = ADDED.iter().map(|(_, m)| *m).max().unwrap_or(0);
    assert_eq!(
        newest, HOST_API.minor,
        "the newest api::ADDED entry is HOST_API's minor"
    );
    let lib = include_str!("../../../modding/sdk/src/lib.rs");
    for line in [
        format!("pub const API_MAJOR: u32 = {};", HOST_API.major),
        format!("pub const API_MINOR: u32 = {};", HOST_API.minor),
        format!("pub const API: &str = \"{HOST_API}\";"),
    ] {
        assert!(lib.contains(&line), "modding/sdk/src/lib.rs has `{line}`");
    }
}

/// Only another major version refuses a mod: a newer minor is a warning,
/// and a function the game lacks still keeps the module from running.
#[test]
fn newer_minor_runs_missing_function_refused() {
    let read_api = |api: &str| {
        let map: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&format!(r#"{{"code": "mod.wasm", "api": {api}}}"#)).unwrap();
        let mut warnings = Vec::new();
        let spec = read(&map, &mut warnings).expect("a code mod");
        (spec.problems, warnings)
    };
    let (problems, warnings) = read_api(r#""1.999""#);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(warnings.iter().any(|w| w.contains("newer")), "{warnings:?}");
    assert_eq!(read_api(r#""2.0""#).0.len(), 1);
    // kh2_api says 1.999 too: the module runs while it imports what is here.
    let newer = r#"(module
      (import "kh2" "tick_count" (func (result i64)))
      (memory (export "memory") 1)
      (func (export "kh2_api") (result i32) (i32.const 0x103e7))
      (func (export "kh2_tick")))"#;
    let mut spec = spec(&[], 16, 16);
    spec.api = ApiVersion::new(1, 999);
    assert!(check(newer.as_bytes(), &spec).is_ok());
    let missing = newer.replace(
        "tick_count\" (func (result i64))",
        "not_yet_a_function\" (func)",
    );
    let why = check(missing.as_bytes(), &spec).expect_err("refused");
    assert!(why.contains("not_yet_a_function"), "{why}");
}

/// `sound_game` plays a named game sound (its se000 number) and refuses a
/// name the game does not have; `sound_game_name` lists the names.
#[test]
fn game_sounds_by_name() {
    let wat = r#"(module
      (import "kh2" "sound_game" (func $play (param i32 i32 f32 f32 f32) (result i32)))
      (import "kh2" "sound_game_name" (func $name (param i32 i32 i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "decide")
      (data (i32.const 16) "no_such_sound")
      (func (export "kh2_tick")
        (drop (call $play (i32.const 0) (i32.const 6) (f32.const 1) (f32.const 1) (f32.const 0)))
        (call $hp (i32.add
          (i32.mul (i32.eq (call $play (i32.const 16) (i32.const 13) (f32.const 1) (f32.const 1) (f32.const 0)) (i32.const -4)) (i32.const 100))
          (call $name (i32.const 1) (i32.const 64) (i32.const 32))))))"#;
    let mut rt = Runtime::start(vec![start(
        "sounds",
        wat,
        spec(&[Group::Sound, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    assert!(
        matches!(r.sounds[..], [frame::SoundOp::Game { sound: 2, .. }]),
        "{:?}",
        r.sounds
    );
    // -4 for the unknown name, and "decide" (index 1) is 6 bytes long.
    assert_eq!(r.hp, Some(100 + 6));
}

/// `mouse_position` gives the pointer on the canvas (0 when there is
/// none), `mouse_wheel` the wheel's turn.
#[test]
fn mouse_position_and_wheel() {
    let wat = r#"(module
      (import "kh2" "mouse_position" (func $pos (param i32) (result i32)))
      (import "kh2" "mouse_wheel" (func $wheel (result f32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (call $hp (i32.add (i32.mul (call $pos (i32.const 0)) (i32.const 10000))
          (i32.trunc_f32_s (f32.load (i32.const 0)))))
        (call $mp (i32.trunc_f32_s (f32.mul (call $wheel) (f32.const 10))))))"#;
    let mut rt = Runtime::start(vec![start(
        "mouse",
        wat,
        spec(&[Group::Input, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert_eq!(rt.requests().next().expect("running").1.hp, Some(0));
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        pointer: Some([640., 360.]),
        wheel: 2.,
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!((r.hp, r.mp), (Some(10_640), Some(20)));
}

/// A `"key"` option: its default from a key or pad button name, shown by
/// name, set to any key code or pad button, not stepped.
#[test]
fn key_settings() {
    let spec = read_spec(
        r#"{"code": "mod.wasm", "api": "1.3", "permissions": ["settings"], "settings": [
          {"id": "keys", "options": [
            {"id": "ride", "kind": "key", "default": "J"},
            {"id": "jump", "kind": "key", "default": "pad south"},
            {"id": "none", "kind": "key"}]}]}"#,
    );
    assert!(spec.problems.is_empty(), "{:?}", spec.problems);
    let mut v = settings::Values::new(spec.settings.clone());
    assert_eq!(
        (v.get("keys.ride"), v.get("keys.jump"), v.get("keys.none")),
        (Some(10), Some(settings::PAD), Some(0))
    );
    let opt = &spec.settings[0].options[1];
    assert_eq!(opt.shown(settings::PAD), "Pad South");
    assert_eq!(v.step(0, 0, true), Some(10));
    v.set(0, 0, 53);
    assert_eq!(
        v.pages[0].options[0].shown(v.get("keys.ride").unwrap()),
        "Space"
    );
    v.set(0, 0, 999);
    assert_eq!(v.get("keys.ride"), Some(0));
    let bad = read_spec(
        r#"{"code": "mod.wasm", "api": "1.3", "permissions": ["settings"], "settings": [
          {"id": "keys", "options": [{"id": "ride", "kind": "key", "default": "Jay"}]}]}"#,
    );
    assert!(
        bad.problems.iter().any(|p| p.contains("Jay")),
        "{:?}",
        bad.problems
    );
}

/// A `HIT` event reaches the mod with who struck (c) and whether it was
/// guarded (w).
#[test]
fn hit_event_fields() {
    let wat = r#"(module
      (import "kh2" "event_next" (func $next (param i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (if (call $next (i32.const 0))
          (then
            (call $hp (i32.add (i32.load (i32.const 0)) (i32.mul (i32.load (i32.const 12)) (i32.const -10))))
            (call $mp (i32.trunc_f32_s (f32.add (f32.load (i32.const 16)) (f32.load (i32.const 28)))))))))"#;
    let mut rt = Runtime::start(vec![start("hits", wat, spec(&[Group::Control], 16, 16))]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot {
        events: vec![frame::Event {
            kind: frame::event::HIT,
            a: 12,
            b: frame::event::who::SORA,
            c: frame::event::who::PARTY - 1,
            x: 40.,
            w: 1.,
            ..Default::default()
        }],
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    // kind 7 + c (-3) × -10 = 37; x 40 + guarded 1 = 41.
    assert_eq!((r.hp, r.mp), (Some(37), Some(41)));
}

/// `model_play` asks for a posed draw (its motion, time, loop and light);
/// `model_motion_length` asks for the read, then gives the length.
#[test]
fn model_play_and_motion_length() {
    let wat = r#"(module
      (import "kh2" "model_play" (func $play (param i32 i32 i32 i32 f32 i32) (result i32)))
      (import "kh2" "model_motion_length" (func $len (param i32 i32 i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "P_EX100")
      (data (i32.const 100) "\00\00\80\3f\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\3f\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\3f\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\3f")
      (func (export "kh2_tick")
        (call $hp (i32.sub
          (call $play (i32.const 0) (i32.const 7) (i32.const 100) (i32.const 3) (f32.const 12.5) (i32.const 3))
          (i32.mul (call $play (i32.const 0) (i32.const 7) (i32.const 100) (i32.const 3) (f32.const 0) (i32.const 4)) (i32.const 10))))
        (call $mp (i32.add (i32.const 1000) (call $len (i32.const 0) (i32.const 7) (i32.const 3))))))"#;
    let mut rt = Runtime::start(vec![start(
        "play",
        wat,
        spec(&[Group::Models, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    // 0 - (-1 × 10): the second call's flag 4 is refused.
    assert_eq!((r.hp, r.mp), (Some(10), Some(1000)));
    assert_eq!(r.models.len(), 1);
    let m = &r.models[0];
    assert_eq!(
        (m.name.as_str(), m.lit, m.motion),
        (
            "P_EX100",
            true,
            Some(frame::ModelMotion {
                slot: 3,
                time: 12.5,
                looped: true
            })
        )
    );
    assert_eq!(r.motion_loads, [("P_EX100".to_owned(), "3".to_owned())]);
    let frames = frame::MotionFrames {
        frames: vec![vec![[0.; 16]]; 90],
        loop_start: 0,
    };
    let motions = [(
        ("P_EX100".to_owned(), "3".to_owned()),
        Some(Arc::new(frames)),
    )]
    .into_iter()
    .collect();
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        motions: Arc::new(motions),
        ..Default::default()
    }));
    assert_eq!(rt.requests().next().expect("running").1.mp, Some(1090));
}

/// Motion names: a slot in decimal or an event motion's folder and file.
#[test]
fn motion_names() {
    assert_eq!(frame::motion_name(b"550").as_deref(), Some("550"));
    assert_eq!(frame::motion_name(b"0550").as_deref(), Some("550"));
    assert_eq!(frame::motion_name(b"1024"), None);
    assert_eq!(
        frame::motion_name(b"ex/EEX00010E").as_deref(),
        Some("ex/EEX00010E")
    );
    for bad in [
        &b""[..],
        b"ex/",
        b"/EEX",
        b"ex/a/b",
        b"../x",
        b"ex/EEX.anb",
        b"ex\\x",
    ] {
        assert_eq!(frame::motion_name(bad), None, "{bad:?}");
    }
    // Past the end: round from the loop frame, or the last held.
    let f = frame::MotionFrames {
        frames: (0..10).map(|i| vec![[i as f32; 16]]).collect(),
        loop_start: 4,
    };
    let at = |t: f32, l: bool| f.at(t, l).unwrap()[0][0];
    assert_eq!(
        (at(3., true), at(9.5, true), at(10., true), at(15., true)),
        (3., 9., 4., 9.)
    );
    assert_eq!((at(10., false), at(-2., false)), (9., 0.));
}

/// `model_motion_ticks` / `model_motion_bones` by an event motion's name:
/// read asked for, then its length and that tick's bones; `sound_voice`
/// plays Sora's line by kind as bank x 1000 + sound, `sound_game_id` any id.
#[test]
fn motion_bones_and_voice() {
    let wat = r#"(module
      (import "kh2" "model_motion_ticks" (func $ticks (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "model_motion_bones" (func $bones (param i32 i32 i32 i32 f32 i32 i32 i32) (result i32)))
      (import "kh2" "sound_voice" (func $voice (param i32 i32 f32 f32 f32) (result i32)))
      (import "kh2" "sound_game_id" (func $id (param i32 f32 f32 f32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "P_EX100")
      (data (i32.const 16) "ex/EEX00010E")
      (func (export "kh2_tick")
        (call $hp (i32.add (i32.mul (call $ticks (i32.const 0) (i32.const 7) (i32.const 16) (i32.const 12)) (i32.const 1000))
          (call $bones (i32.const 0) (i32.const 7) (i32.const 16) (i32.const 12) (f32.const 7) (i32.const 1) (i32.const 256) (i32.const 4))))
        (call $mp (i32.add (i32.mul (call $voice (i32.const 8) (i32.const 1) (f32.const 1) (f32.const 1) (f32.const 0)) (i32.const 0))
          (i32.add (i32.add (i32.const 100) (call $voice (i32.const 8) (i32.const 3) (f32.const 1) (f32.const 1) (f32.const 0)))
            (i32.mul (call $id (i32.const 999019) (f32.const 1) (f32.const 1) (f32.const 0.5)) (i32.const 0)))))))"#;
    let mut rt = Runtime::start(vec![start(
        "emote",
        wat,
        spec(&[Group::Models, Group::Control, Group::Sound], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    // Not read yet: 0 and 0; no voices loaded: ERR_NONE (-2).
    assert_eq!(r.hp, Some(0));
    assert_eq!(
        r.motion_loads,
        [("P_EX100".to_owned(), "ex/EEX00010E".to_owned())]
    );
    let frames = frame::MotionFrames {
        frames: (0..5).map(|i| vec![[i as f32; 16]; 2]).collect(),
        loop_start: 2,
    };
    let motions = [(
        ("P_EX100".to_owned(), "ex/EEX00010E".to_owned()),
        Some(Arc::new(frames)),
    )]
    .into_iter()
    .collect();
    let voices = frame::SoraVoices {
        bank: 12,
        rows: vec![(8, [25, 32, 33, -1, -1])],
    };
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        motions: Arc::new(motions),
        voices: Some(Arc::new(voices)),
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    // 5 ticks long, 2 bones; line 3 of kind 8 is none (ERR_MISSING).
    assert_eq!(r.hp, Some(5002));
    assert_eq!(r.mp, Some(100 + crate::ERR_MISSING));
    let sounds: Vec<u32> = r
        .sounds
        .iter()
        .filter_map(|s| match s {
            frame::SoundOp::Game { sound, .. } => Some(*sound),
            _ => None,
        })
        .collect();
    // The first tick's id (no voices then) is still queued before them.
    assert_eq!(sounds, [999_019, 12_032, 999_019]);
}

/// A synthetic RIFF WAVE: `tag`, channels, rate, bits and the data bytes.
fn wave(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    let mut b = b"RIFF\0\0\0\0WAVE".to_vec();
    b.extend(b"LIST\x02\0\0\0xx"); // a chunk the reader skips
    b.extend(b"fmt \x10\0\0\0");
    b.extend(tag.to_le_bytes());
    b.extend(channels.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * channels as u32 * bits as u32 / 8).to_le_bytes());
    b.extend((channels * bits / 8).to_le_bytes());
    b.extend(bits.to_le_bytes());
    b.extend(b"data");
    b.extend((data.len() as u32).to_le_bytes());
    b.extend(data);
    b
}

/// `sound_load` decodes a .wav into a clip (16-bit, 8-bit and float
/// samples), writes channels, rate and frames, and refuses what it cannot
/// read.
#[test]
fn sound_load_wav() {
    use crate::decode::decode;
    let pcm16 = wave(
        1,
        2,
        22_050,
        16,
        &[0x00, 0x80, 0xff, 0x7f, 0x01, 0x00, 0x00, 0x00],
    );
    let d = decode(&pcm16).expect("16-bit");
    assert_eq!(
        (d.channels, d.rate, &d.samples[..]),
        (2, 22_050, &[-32768, 32767, 1, 0][..])
    );
    let d = decode(&wave(1, 1, 8000, 8, &[0, 128, 255])).expect("8-bit");
    assert_eq!(d.samples, [-32768, 0, 32512]);
    let float: Vec<u8> = [1f32, -0.5].iter().flat_map(|f| f.to_le_bytes()).collect();
    assert_eq!(
        decode(&wave(3, 1, 48_000, 32, &float))
            .expect("float")
            .samples,
        [32767, -16384]
    );
    assert!(
        decode(&wave(1, 6, 48_000, 16, &[0; 12])).is_err(),
        "six channels"
    );
    assert!(decode(b"MThd....").is_err());

    let hex: String = pcm16.iter().map(|b| format!("\\{b:02x}")).collect();
    let wat = format!(
        r#"(module
      (import "kh2" "sound_load" (func $load (param i32 i32 i32 i32 i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (data (i32.const 1000) "{hex}")
      (data (i32.const 2000) "junk")
      (func (export "kh2_tick")
        (call $hp (call $load (i32.const 1000) (i32.const {len}) (i32.const 0) (i32.const 2) (i32.const 0)))
        (call $mp (i32.add (i32.mul (i32.load (i32.const 8)) (i32.const 100))
          (i32.mul (i32.eq (call $load (i32.const 2000) (i32.const 4) (i32.const -1) (i32.const -1) (i32.const 100)) (i32.const -1)) (i32.const 10))))))"#,
        len = pcm16.len()
    );
    let mut rt = Runtime::start(vec![start(
        "load",
        &wat,
        spec(&[Group::Sound, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    // Clip 1; 2 frames × 100, + 10 for the refused junk.
    assert_eq!((r.hp, r.mp), (Some(1), Some(210)));
    assert!(matches!(
        &r.sounds[..],
        [frame::SoundOp::Create {
            id: 1,
            channels: 2,
            rate: 22_050,
            looped: Some((0, 2)),
            ..
        }]
    ));
}

/// Off the field (`screen`): the mod sees which screen, and what it makes
/// waits for the field while its plays are dropped.
#[test]
fn screen_and_requests_kept_for_the_field() {
    let wat = r#"(module
      (import "kh2" "screen" (func $screen (result i32)))
      (import "kh2" "texture_create" (func $tex (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "texture_update" (func $upd (param i32 i32 i32) (result i32)))
      (import "kh2" "sound_create" (func $snd (param i32 i32 i32 i32 i32 i32) (result i32)))
      (import "kh2" "sound_play" (func $play (param i32 f32 f32 f32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "tick_count" (func $tick (result i64)))
      (memory (export "memory") 1)
      (global $t (mut i32) (i32.const 0))
      (func (export "kh2_tick")
        (call $hp (call $screen))
        (if (i64.eq (call $tick) (i64.const 1))
          (then
            (global.set $t (call $tex (i32.const 1) (i32.const 1) (i32.const 0) (i32.const 4)))
            (drop (call $snd (i32.const 1) (i32.const 8000) (i32.const 0) (i32.const 2) (i32.const -1) (i32.const -1)))))
        (drop (call $upd (global.get $t) (i32.const 0) (i32.const 4)))
        (drop (call $play (i32.const 1) (f32.const 1) (f32.const 1) (f32.const 0)))))"#;
    let mut new = spec(&[Group::Hud, Group::Sound, Group::Control], 16, 16);
    new.api = EVERY_SCREEN;
    let old = spec(&[Group::Hud, Group::Sound, Group::Control], 16, 16);
    let mut rt = Runtime::start(vec![
        start("outside", wat, new),
        start("field-only", wat, old),
    ]);
    started(&mut rt);
    for tick in 1..=5 {
        rt.tick_off_field(&Arc::new(Snapshot {
            tick,
            screen: frame::screen::TITLE,
            ..Default::default()
        }));
        for (_, r) in rt.requests() {
            r.keep_for_field();
        }
    }
    let seen: Vec<_> = rt
        .requests()
        .map(|(_, r)| (r.hp, r.textures.len()))
        .collect();
    // A mod made for 1.2 or before is ticked in the field only.
    assert_eq!(seen[1], (None, 0));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!(r.hp, Some(frame::screen::TITLE as i32));
    // One texture op (its last update), the clip made, no plays.
    assert_eq!(r.textures.len(), 1, "{:?}", r.textures);
    assert!(
        matches!(r.sounds[..], [frame::SoundOp::Create { id: 1, .. }]),
        "{:?}",
        r.sounds
    );
}

/// The `save` group reads the snapshot's progress; changes are taken only
/// while the field runs, and a flag reads as the game tests it.
#[test]
fn save_reads_and_changes() {
    let wat = r#"(module
      (import "kh2" "munny" (func $munny (result i32)))
      (import "kh2" "munny_set" (func $set (param i32) (result i32)))
      (import "kh2" "item_set" (func $item (param i32 i32) (result i32)))
      (import "kh2" "story_flag" (func $flag (param i32) (result i32)))
      (import "kh2" "story_flag_set" (func $flag_set (param i32 i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (call $hp (call $munny))
        (call $mp (i32.add (i32.add
          (i32.mul (call $flag (i32.const 0x412)) (i32.const 100))
          (i32.mul (i32.eq (call $set (i32.add (call $munny) (i32.const 50))) (i32.const -2)) (i32.const 10)))
          (i32.eq (call $item (i32.const 1) (i32.const 500)) (i32.const 0))))
        (drop (call $flag_set (i32.const 0x412) (i32.const 0)))))"#;
    let mut rt = Runtime::start(vec![start(
        "save",
        wat,
        spec(&[Group::Save, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    // Flag 0x412: world 1, word 8 + 0, bit 18.
    let mut words = vec![0u32; 16];
    words[8] = 1 << 18;
    let view = frame::SaveView {
        munny: Some(250),
        story: Some(Arc::new(words)),
        ..Default::default()
    };
    // In a menu: read, but nothing changed.
    rt.tick(&Arc::new(Snapshot {
        field: frame::field::MENU,
        save: Some(view.clone()),
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!((r.hp, r.mp, r.save.len()), (Some(250), Some(110), 0));
    // Running: the changes come back, the count kept to 99.
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        field: frame::field::RUNNING,
        save: Some(view),
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!(r.mp, Some(101));
    assert_eq!(
        r.save,
        [
            frame::SaveOp::Munny(300),
            frame::SaveOp::Item(1, 99),
            frame::SaveOp::StoryFlag(0x412, false)
        ]
    );
}

/// `enemy_spawn` takes a kind the game lists while the field runs, up to
/// four a tick; `enemy_kind_name` names the kinds.
#[test]
fn enemy_spawn_kinds() {
    let wat = r#"(module
      (import "kh2" "enemy_spawn" (func $spawn (param i32 i32 f32 f32 f32 f32) (result i32)))
      (import "kh2" "enemy_kind_count" (func $count (result i32)))
      (import "kh2" "enemy_kind_name" (func $name (param i32 i32 i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "M_TEST1")
      (data (i32.const 16) "M_NONE")
      (func (export "kh2_tick") (local $i i32) (local $ok i32)
        (loop $five
          (if (i32.eqz (call $spawn (i32.const 0) (i32.const 7) (f32.const 1) (f32.const 2) (f32.const 3) (f32.const 0)))
            (then (local.set $ok (i32.add (local.get $ok) (i32.const 1)))))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if $five (i32.lt_s (local.get $i) (i32.const 5))))
        (call $hp (i32.add (i32.mul (local.get $ok) (i32.const 10))
          (i32.eq (call $spawn (i32.const 16) (i32.const 6) (f32.const 0) (f32.const 0) (f32.const 0) (f32.const 0)) (i32.const -4))))
        (call $mp (i32.add (i32.mul (call $count) (i32.const 100))
          (call $name (i32.const 1) (i32.const 64) (i32.const 32))))))"#;
    let mut rt = Runtime::start(vec![start(
        "spawn",
        wat,
        spec(&[Group::Spawn, Group::Control], 16, 16),
    )]);
    started(&mut rt);
    let kinds = Arc::new(vec!["M_TEST1".to_owned(), "M_TEST22".to_owned()]);
    rt.tick(&Arc::new(Snapshot {
        field: frame::field::RUNNING,
        enemy_kinds: kinds.clone(),
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    // Four taken, the unknown kind refused; two kinds, the second 8 long.
    assert_eq!((r.hp, r.mp), (Some(41), Some(208)));
    assert_eq!(r.spawns.len(), 4);
    assert_eq!(r.spawns[0].position, [1., 2., 3.]);
    // In a menu none is taken.
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        field: frame::field::MENU,
        enemy_kinds: kinds,
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!((r.hp, r.spawns.len()), (Some(1), 0));
}

/// `item_name`, `item_find` and `item_kind` answer from the snapshot's
/// names (`-2` before they are read).
#[test]
fn item_names_and_find() {
    let wat = r#"(module
      (import "kh2" "item_name" (func $name (param i32 i32 i32) (result i32)))
      (import "kh2" "item_find" (func $find (param i32 i32) (result i32)))
      (import "kh2" "item_kind" (func $kind (param i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "potion")
      (func (export "kh2_tick")
        (call $hp (i32.add (i32.mul (call $find (i32.const 0) (i32.const 6)) (i32.const 100))
          (call $name (i32.const 0x188) (i32.const 100) (i32.const 32))))
        (call $mp (i32.add (call $kind (i32.const 0x188)) (i32.const 1000)))))"#;
    let mut rt = Runtime::start(vec![start("names", wat, spec(&[Group::Control], 16, 16))]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    // Not read yet: -2 each (hp kept to 0).
    assert_eq!((r.hp, r.mp), (Some(0), Some(998)));
    let names = vec![
        frame::ItemName {
            id: 1,
            kind: 0,
            name: "Potion".into(),
            icon: 0,
        },
        frame::ItemName {
            id: 0x188,
            kind: 0x13,
            name: "Combo Plus".into(),
            icon: 3,
        },
    ];
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        item_names: Arc::new(names),
        ..Default::default()
    }));
    let (_, r) = rt.requests().next().expect("running");
    // Potion is item 1 (100), "Combo Plus" is 10 long; an ability.
    assert_eq!((r.hp, r.mp), (Some(110), Some(1019)));
}

/// Host API 1.5: a title row is read from `"title_entry"` (it needs
/// `"input"`), its event reaches the one mod sent it, and `title_release`
/// comes back as that mod's request.
#[test]
fn title_entry_event_and_release() {
    let row = read_spec(
        r#"{"code": "m.wasm", "api": "1.5", "permissions": ["input"], "title_entry": "MULTIPLAYER"}"#,
    );
    assert!(row.problems.is_empty(), "{:?}", row.problems);
    assert_eq!(row.title_entry.as_deref(), Some("MULTIPLAYER"));
    let no_input = read_spec(
        r#"{"code": "m.wasm", "api": "1.5", "permissions": [], "title_entry": "MULTIPLAYER"}"#,
    );
    assert!(!no_input.problems.is_empty());
    let wat = r#"(module
      (import "kh2" "event_next" (func $next (param i32) (result i32)))
      (import "kh2" "title_release" (func $release))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (if (call $next (i32.const 0))
          (then (if (i32.eq (i32.load (i32.const 0)) (i32.const 12))
            (then (call $release)))))))"#;
    let mut s = spec(&[Group::Input], 16, 16);
    s.api = ApiVersion::new(1, 5);
    let mut rt = Runtime::start(vec![start("row", wat, s.clone()), start("other", wat, s)]);
    started(&mut rt);
    rt.send_event(
        0,
        frame::Event {
            kind: frame::event::TITLE_ENTRY,
            a: 1,
            ..Default::default()
        },
    );
    rt.tick_off_field(&Arc::new(Snapshot::default()));
    let released: Vec<bool> = rt.requests().map(|(_, r)| r.title_release).collect();
    assert_eq!(released, vec![true, false]);
    // The next tick asks nothing again.
    rt.tick_off_field(&Arc::new(Snapshot::default()));
    assert!(rt.requests().all(|(_, r)| !r.title_release));
}

/// The `party` group: `party_manage` holds; joins stop at `PARTY_MAX`;
/// a change for a character not in the party is refused; the reads follow
/// the snapshot; the group needs its permission.
#[test]
fn party_reads_and_changes() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "party_manage" (func $manage (param i32)))
      (import "kh2" "party_count" (func $count (result i32)))
      (import "kh2" "party_row" (func $row (param i32) (result i32)))
      (import "kh2" "party_place" (func $place (param i32) (result i32)))
      (import "kh2" "party_object_character" (func $character (param i32) (result i32)))
      (import "kh2" "party_join" (func $join (param i32) (result i32)))
      (import "kh2" "party_out" (func $out (param i32 i32) (result i32)))
      (import "kh2" "party_call" (func $call (param i32) (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (if (i64.eq (call $tick) (i64.const 1))
          (then
            (call $manage (i32.const 1))
            ;; Two members and the row set: join the guest (object 0x5a,
            ;; character 10) once; a second join is past the limit.
            (if (i32.and
                  (i32.and (i32.eq (call $count) (i32.const 2))
                           (i32.eq (call $row (i32.const 0)) (i32.const 1)))
                  (i32.eq (call $character (call $place (i32.const 3))) (i32.const 10)))
              (then
                (drop (call $join (call $place (i32.const 3))))
                (if (i32.eq (call $join (call $place (i32.const 3))) (i32.const -3))
                  (then (drop (call $call (i32.const 2)))))))
            (drop (call $out (i32.const 3) (i32.const 1)))
            ;; Not a member: refused.
            (if (i32.ne (call $out (i32.const 99) (i32.const 1)) (i32.const -1))
              (then (drop (call $call (i32.const 3)))))))
        (if (i64.eq (call $tick) (i64.const 3))
          (then (call $manage (i32.const 0))))))"#;
    use frame::{PartyMember, PartyOp, PartyView};
    let view = Arc::new(PartyView {
        members: vec![
            PartyMember {
                character: 2,
                ..Default::default()
            },
            PartyMember {
                character: 3,
                ..Default::default()
            },
        ],
        row: [0, 1, 2, 3],
        row_set: true,
        place: vec![0, 0x10, 0x11, 0x5a],
        friends: vec![0x10, 0x5a],
        characters: vec![(0x10, 2), (0x11, 3), (0x5a, 10)],
        voices: Vec::new(),
    });
    let mut rt = Runtime::start(vec![start("party", wat, spec(&[Group::Party], 16, 16))]);
    started(&mut rt);
    let mut managed = Vec::new();
    for tick in 1..=4 {
        rt.tick(&Arc::new(Snapshot {
            tick,
            field: frame::field::RUNNING,
            party: Some(view.clone()),
            ..Default::default()
        }));
        let (_, r) = rt.requests().next().expect("running");
        if tick == 1 {
            assert_eq!(
                r.party,
                vec![PartyOp::Join(0x5a), PartyOp::Call(2), PartyOp::Out(3, true)]
            );
        } else {
            assert!(r.party.is_empty(), "ops last one tick");
        }
        managed.push(r.party_manage);
    }
    assert_eq!(managed, vec![true, true, false, false]);
    // Without the permission the module is refused.
    let mut rt = Runtime::start(vec![start("no-party", wat, spec(&[], 16, 16))]);
    started(&mut rt);
    match &rt.slots[0].status {
        Status::Off(why) => assert!(why.contains("\"party\" group"), "{why}"),
        s => panic!("must be off: {s:?}"),
    }
}

/// A need's `"find"` is read when every part of it is usable (a bad one is
/// warned about and left out), and a need chosen while the mod runs
/// (`set_need`, the title row's question) is read from its next tick.
#[test]
fn need_find_hint_and_a_need_chosen_while_running() {
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
        r#"{"code": "m.wasm", "api": "1.5", "permissions": ["needs"], "needs": [
            {"id": "dt", "kind": "folder", "find": {"steam_app": 2552430, "path": "Image/dt", "has": ["kh2_first.hed"]}},
            {"id": "bad", "kind": "folder", "find": {"steam_app": 1, "path": "../up"}}]}"#,
    )
    .expect("the test's mod.json is JSON");
    let mut warnings = Vec::new();
    let read_back = read(&map, &mut warnings).expect("a code mod");
    let find = read_back.needs[0].find.as_ref().expect("the hint");
    assert_eq!(find.steam_app, 2552430);
    assert_eq!(find.path, PathBuf::from("Image").join("dt"));
    assert_eq!(find.has, vec![PathBuf::from("kh2_first.hed")]);
    assert!(read_back.needs[1].find.is_none());
    assert_eq!(
        warnings.iter().filter(|w| w.contains("\"find\"")).count(),
        1,
        "{warnings:?}"
    );

    // The mod gives the title back once dt/f.bin is there with 5 bytes.
    let wat = r#"(module
      (import "kh2" "need_size" (func $size (param i32 i32) (result i64)))
      (import "kh2" "title_release" (func $release))
      (memory (export "memory") 1)
      (data (i32.const 0) "dt/f.bin")
      (func (export "kh2_tick")
        (if (i64.eq (call $size (i32.const 0) (i32.const 8)) (i64.const 5))
          (then (call $release)))))"#;
    let mut s = spec(&[Group::Needs, Group::Input], 16, 16);
    s.api = ApiVersion::new(1, 5);
    let need = Need {
        id: "dt".into(),
        title: "dt".into(),
        folder: true,
        why: String::new(),
        find: None,
    };
    s.needs = vec![need.clone()];
    let mut m = start("needer", wat, s);
    m.needs = vec![(need, None)];
    let mut rt = Runtime::start(vec![m]);
    started(&mut rt);
    rt.tick_off_field(&Arc::new(Snapshot::default()));
    assert!(rt.requests().all(|(_, r)| !r.title_release));
    let folder = std::env::temp_dir().join(format!("kh2rw-need-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a temp folder");
    std::fs::write(folder.join("f.bin"), [1, 2, 3, 4, 5]).expect("a synthetic file");
    rt.set_need(0, "dt", folder.clone());
    rt.tick_off_field(&Arc::new(Snapshot::default()));
    assert!(rt.requests().all(|(_, r)| r.title_release));
    let _ = std::fs::remove_dir_all(folder);
}

/// Host API 1.10: `deck_party` puts the mod's label and rows (empty rows
/// dropped) in its requests, refuses a label or row too long and clears on
/// an empty label; `other_pose` keeps a pose for the slot, refuses one
/// that is not finite, and clears on a count of 0.
#[test]
fn deck_party_rows_and_other_pose() {
    let wat = r#"(module
      (import "kh2" "deck_party" (func $deck (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "other_pose" (func $pose (param i32 i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "Emote")
      (data (i32.const 16) "Wave\n\nBow\n")
      (data (i32.const 64) "0123456789012345678901234567890123456789X")
      (global $t (mut i32) (i32.const 0))
      (func (export "kh2_tick")
        (global.set $t (i32.add (global.get $t) (i32.const 1)))
        ;; Two identity bones at 1024 (and a NaN one after them).
        (f32.store (i32.const 1024) (f32.const 1))
        (f32.store (i32.const 1044) (f32.const 1))
        (f32.store (i32.const 1064) (f32.const 1))
        (f32.store (i32.const 1084) (f32.const 1))
        (f32.store (i32.const 1088) (f32.const 1))
        (f32.store (i32.const 1108) (f32.const 1))
        (f32.store (i32.const 1128) (f32.const 1))
        (f32.store (i32.const 1148) (f32.const 1))
        (f32.store (i32.const 1152) (f32.const nan))
        (if (i32.eq (global.get $t) (i32.const 1))
          (then
            (i32.store (i32.const 512) (call $deck (i32.const 0) (i32.const 5) (i32.const 16) (i32.const 10)))
            (i32.store (i32.const 516) (call $deck (i32.const 64) (i32.const 41) (i32.const 16) (i32.const 10)))
            (i32.store (i32.const 520) (call $deck (i32.const 0) (i32.const 5) (i32.const 64) (i32.const 41)))
            (i32.store (i32.const 524) (call $pose (i32.const 3) (i32.const 1024) (i32.const 2) (i32.const 1)))
            (i32.store (i32.const 528) (call $pose (i32.const 3) (i32.const 1088) (i32.const 2) (i32.const 0)))
            (i32.store (i32.const 532) (call $pose (i32.const 0) (i32.const 1024) (i32.const 2) (i32.const 0)))
            (if (i32.or (i32.or (i32.load (i32.const 512)) (i32.ne (i32.load (i32.const 516)) (i32.const -3)))
                        (i32.or (i32.ne (i32.load (i32.const 520)) (i32.const -3))
                                (i32.or (i32.load (i32.const 524))
                                        (i32.or (i32.ne (i32.load (i32.const 528)) (i32.const -1))
                                                (i32.ne (i32.load (i32.const 532)) (i32.const -1))))))
              (then unreachable))))
        (if (i32.eq (global.get $t) (i32.const 2))
          (then
            (drop (call $deck (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0)))
            (drop (call $pose (i32.const 3) (i32.const 0) (i32.const 0) (i32.const 0)))))))"#;
    assert_eq!(
        (ERR_ARG, ERR_LIMIT),
        (-1, -3),
        "the numbers the module checks"
    );
    let mut s = spec(&[Group::Control, Group::Players], 16, 16);
    s.api = ApiVersion::new(1, 10);
    let mut rt = Runtime::start(vec![start("deck", wat, s)]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("running");
    let deck = r.deck_party.clone().expect("the mod's command");
    assert_eq!(deck.label, "Emote");
    assert_eq!(deck.rows, ["Wave", "Bow"]);
    let pose = players::pose(3).expect("slot 3's pose");
    assert_eq!(pose.bones.len(), 2);
    assert_eq!(pose.bones[1][0], 1.);
    assert!(pose.hide_weapon);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("still running");
    assert_eq!(r.deck_party, None);
    assert!(players::pose(3).is_none());
}

/// The tests whose mods travel run one at a time: the game has one ask.
static TRAVELS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `travel` takes every world there is: a made world's number goes past 31
/// when more than thirteen are made (they are numbered from 19 up, and
/// 1.6 stopped at 31). A number no world has is still refused.
#[test]
fn travel_takes_a_made_world_past_31() {
    let _alone = TRAVELS.lock();
    let last = (0..14)
        .filter_map(|k| data::worlds::register(&format!("api_test_world_{k:02}"), "Test"))
        .max()
        .expect("made worlds");
    assert!(last >= 32, "fourteen made worlds reach number 32: {last}");
    let none = data::worlds::count() + 40;
    let wat = format!(
        r#"(module
      (import "kh2" "travel" (func $travel (param i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (if (i32.ne (call $travel (i32.const {none}) (i32.const 1) (i32.const 0)) (i32.const -1))
          (then unreachable))
        ;; A world, an area or an entrance that is no byte, and area 255.
        (if (i32.ne (call $travel (i32.const -1) (i32.const 1) (i32.const 0)) (i32.const -1))
          (then unreachable))
        (if (i32.ne (call $travel (i32.const 256) (i32.const 1) (i32.const 0)) (i32.const -1))
          (then unreachable))
        (if (i32.ne (call $travel (i32.const 2) (i32.const 300) (i32.const 0)) (i32.const -1))
          (then unreachable))
        (if (i32.ne (call $travel (i32.const 2) (i32.const 1) (i32.const -4)) (i32.const -1))
          (then unreachable))
        (if (i32.ne (call $travel (i32.const 2) (i32.const 255) (i32.const 0)) (i32.const -1))
          (then unreachable))
        (if (call $travel (i32.const {last}) (i32.const 1) (i32.const 2))
          (then unreachable))))"#
    );
    let mut rt = Runtime::start(vec![start("travel", &wat, spec(&[Group::Session], 16, 16))]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    assert_eq!(
        session::take_travel(|_| true),
        Some(session::Travel::Area {
            world: last,
            area: 1,
            entrance: 2,
            programs: session::OWN_PROGRAMS,
        })
    );
}

/// Host API 1.21 `travel_program`: a room by its map, battle and event
/// programs; -1 keeps the story's own.
#[test]
fn travel_goes_by_a_room_s_programs() {
    let _alone = TRAVELS.lock();
    let wat = r#"(module
      (import "kh2" "travel_program" (func $go (param i32 i32 i32 i32 i32 i32) (result i32)))
      (import "kh2" "area_programs" (func $programs (param i32) (result i32)))
      (memory (export "memory") 1)
      (func $refused (param i32 i32 i32 i32 i32 i32)
        (if (i32.ne (call $go (local.get 0) (local.get 1) (local.get 2)
                              (local.get 3) (local.get 4) (local.get 5)) (i32.const -1))
          (then unreachable)))
      (func (export "kh2_tick")
        (call $refused (i32.const 2) (i32.const 255) (i32.const 0)
                       (i32.const 1) (i32.const 1) (i32.const 1))
        (call $refused (i32.const 2) (i32.const 20) (i32.const 0)
                       (i32.const -2) (i32.const 1) (i32.const 1))
        (call $refused (i32.const 2) (i32.const 20) (i32.const 0)
                       (i32.const 1) (i32.const 40000) (i32.const 1))
        (if (call $go (i32.const 2) (i32.const 20) (i32.const 0)
                      (i32.const 213) (i32.const 137) (i32.const -1))
          (then unreachable))
        ;; Off the field no room runs.
        (if (i32.ge_s (call $programs (i32.const 0)) (i32.const 0))
          (then unreachable))))"#;
    let mut rt = Runtime::start(vec![start(
        "programs",
        wat,
        spec(&[Group::Session], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    assert_eq!(
        session::take_travel(|_| true),
        Some(session::Travel::Area {
            world: 2,
            area: 20,
            entrance: 0,
            programs: [213, 137, -1],
        })
    );
}

/// Host API 1.21 `travel_cancel` and `story_on`: an ask not taken is taken
/// back, and the mod is told whether the field plays the story.
#[test]
fn a_travel_is_taken_back() {
    let _alone = TRAVELS.lock();
    let wat = r#"(module
      (import "kh2" "travel" (func $go (param i32 i32 i32) (result i32)))
      (import "kh2" "travel_cancel" (func $stay (result i32)))
      (import "kh2" "story_on" (func $story (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (if (call $go (i32.const 2) (i32.const 1) (i32.const 0)) (then unreachable))
        ;; In a story it stays where it is.
        (if (call $story)
          (then (if (call $stay) (then unreachable))))))"#;
    let mut rt = Runtime::start(vec![start("cancel", wat, spec(&[Group::Session], 16, 16))]);
    started(&mut rt);
    for story in [false, true] {
        session::set_story(story);
        rt.tick(&Arc::new(Snapshot::default()));
        assert_eq!(session::take_travel(|_| true).is_none(), story);
    }
    session::set_story(false);
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
}

/// A text longer than the host keeps is cut at the end of a whole
/// character: a cut inside a multi-byte one must not turn the mod off.
#[test]
fn a_long_text_is_cut_at_a_whole_character() {
    // "a" then 1500 two-byte letters: `hud_text` keeps 2000 bytes, which
    // ends inside the thousandth letter; `world_find` keeps 64, inside the
    // thirty-second.
    let wat = r#"(module
      (import "kh2" "hud_text" (func $text (param f32 f32 f32 i32 f32 i32 i32 i32) (result i32)))
      (import "kh2" "world_find" (func $find (param i32 i32) (result i32)))
      (import "kh2" "log" (func $log (param i32 i32 i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick") (local $i i32)
        (i32.store8 (i32.const 0) (i32.const 97))
        (loop $l
          (i32.store16 (i32.add (i32.const 1) (i32.shl (local.get $i) (i32.const 1))) (i32.const 0xa9c3))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if $l (i32.lt_u (local.get $i) (i32.const 3000))))
        (if (call $text (f32.const 10) (f32.const 20) (f32.const 24)
              (i32.const -1) (f32.const 0) (i32.const 0) (i32.const 0) (i32.const 3001))
          (then unreachable))
        (if (i32.ne (call $find (i32.const 0) (i32.const 3001)) (i32.const -2))
          (then unreachable))
        (call $log (i32.const 1) (i32.const 0) (i32.const 6001))))"#;
    let mut rt = Runtime::start(vec![start(
        "cut",
        wat,
        spec(&[Group::Hud, Group::World], 16, 16),
    )]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let (_, r) = rt.requests().next().expect("running");
    let frame::HudDraw::Text { text, .. } = &r.hud[0] else {
        panic!("a text: {:?}", r.hud);
    };
    assert_eq!(text.chars().count(), api::TEXT_CHARS);
    assert!(text.starts_with("a\u{e9}\u{e9}"));
}

/// A mod that locked the debug menu and then trapped leaves it open: the
/// lock is its own, and goes when it is turned off.
#[test]
fn a_trapped_mod_s_debug_menu_lock_goes_with_it() {
    let locker = r#"(module
      (import "kh2" "debug_menu_allow" (func $allow (param i32)))
      (memory (export "memory") 1)
      (global $t (mut i32) (i32.const 0))
      (func (export "kh2_tick")
        (global.set $t (i32.add (global.get $t) (i32.const 1)))
        (call $allow (i32.const 0))
        (if (i32.eq (global.get $t) (i32.const 2)) (then unreachable))))"#;
    let fine = r#"(module (memory (export "memory") 1) (func (export "kh2_tick")))"#;
    let mut rt = Runtime::start(vec![
        start("locker", locker, spec(&[Group::Session], 16, 16)),
        start("fine", fine, spec(&[], 16, 16)),
    ]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(!session::debug_menu_allowed(), "locked while it runs");
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(matches!(rt.slots[0].status, Status::Off(_)));
    assert!(session::debug_menu_allowed(), "open once its mod is off");
    assert!(matches!(rt.slots[1].status, Status::Running { .. }));
}

/// Host API 1.13: an enemy's state is read by its place in the list, its HP
/// is changed by its id, and only an enemy a mod brought in can be taken
/// out of the room.
#[test]
fn enemy_state_and_changes() {
    let wat = r#"(module
      (import "kh2" "api_minor" (func $minor (result i32)))
      (import "kh2" "enemy_state" (func $state (param i32 i32) (result i32)))
      (import "kh2" "enemy_set_hp" (func $hp (param i32 i32) (result i32)))
      (import "kh2" "enemy_remove" (func $remove (param i32) (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (if (i32.lt_s (call $minor) (i32.const 13)) (then unreachable))
        (if (i32.ne (call $state (i32.const 0) (i32.const 0)) (i32.const 1)) (then unreachable))
        (if (i32.ne (i32.load (i32.const 0)) (i32.const 7)) (then unreachable))
        (if (i32.ne (i32.load (i32.const 4)) (i32.const -1)) (then unreachable))
        (if (i32.ne (i32.load (i32.const 8)) (i32.const 3)) (then unreachable))
        (if (i32.ne (i32.load (i32.const 12)) (i32.const 1)) (then unreachable))
        (if (call $state (i32.const 2) (i32.const 0)) (then unreachable))
        (if (call $hp (i32.const 5) (i32.const 40)) (then unreachable))
        (if (i32.ne (call $hp (i32.const 99) (i32.const 40)) (i32.const -4)) (then unreachable))
        (if (i32.ne (call $remove (i32.const 5)) (i32.const -1)) (then unreachable))
        (if (call $remove (i32.const 6)) (then unreachable))))"#;
    let mut rt = Runtime::start(vec![start(
        "enemies",
        wat,
        spec(&[Group::Enemies, Group::Spawn], 16, 16),
    )]);
    started(&mut rt);
    let enemy = |id, flags| frame::Enemy {
        id,
        alive: true,
        hp: 100,
        max_hp: 100,
        position: [0.; 3],
        yaw: 0.,
        name: String::new(),
        motion: 7,
        act: -1,
        elapsed: 3,
        flags,
        acts: Default::default(),
    };
    rt.tick(&Arc::new(Snapshot {
        field: frame::field::RUNNING,
        enemies: vec![
            enemy(5, frame::enemy_flag::TARGETABLE),
            enemy(6, frame::enemy_flag::BROUGHT),
        ],
        ..Default::default()
    }));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let (_, r) = rt.requests().next().expect("running");
    assert_eq!(
        r.enemy_ops,
        vec![frame::EnemyOp::SetHp(5, 40), frame::EnemyOp::Remove(6)]
    );
}

/// A 2 by 1 PNG (red, then half-clear blue), written here: stored, not
/// packed, with its checksums.
fn tiny_png() -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = !0u32;
        for b in bytes {
            c ^= *b as u32;
            for _ in 0..8 {
                c = (c >> 1) ^ (0xedb8_8320 & (!(c & 1)).wrapping_add(1));
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
        out.extend((body.len() as u32).to_be_bytes());
        let from = out.len();
        out.extend(kind);
        out.extend(body);
        let sum = crc(&out[from..]);
        out.extend(sum.to_be_bytes());
    }
    let row = [0u8, 255, 0, 0, 255, 0, 0, 255, 128];
    let (mut a, mut b) = (1u32, 0u32);
    for v in row {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut packed = vec![0x78, 0x01, 0x01, 9, 0, !9, 0xff];
    packed.extend(row);
    packed.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
    chunk(&mut out, b"IDAT", &packed);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// A mod reads its own files under `assets/` by their path from there and
/// no other file: a path with `..`, a drive or a root is refused, a file it
/// does not have is missing. A picture of its own becomes a texture.
#[test]
fn a_mod_reads_its_own_assets() {
    let wat = r#"(module
      (import "kh2" "asset_count" (func $count (result i32)))
      (import "kh2" "asset_name" (func $name (param i32 i32 i32) (result i32)))
      (import "kh2" "asset_size" (func $size (param i32 i32) (result i64)))
      (import "kh2" "asset_read" (func $read (param i32 i32 i64 i32 i32) (result i32)))
      (import "kh2" "texture_asset" (func $texture (param i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "data/note.txt")
      (data (i32.const 32) "../secret.txt")
      (data (i32.const 64) "images/dot.png")
      (data (i32.const 96) "C:/secret.txt")
      (data (i32.const 128) "/data/note.txt")
      (data (i32.const 160) "data/none.txt")
      (data (i32.const 192) "DATA\\NOTE.TXT")
      (func (export "kh2_tick")
        (if (i32.ne (call $count) (i32.const 2)) (then unreachable))
        (if (i32.ne (call $name (i32.const 0) (i32.const 512) (i32.const 64)) (i32.const 13))
          (then unreachable))
        (if (i32.ne (call $name (i32.const 2) (i32.const 512) (i32.const 64)) (i32.const -2))
          (then unreachable))
        (if (i64.ne (call $size (i32.const 0) (i32.const 13)) (i64.const 5)) (then unreachable))
        (if (i64.ne (call $size (i32.const 192) (i32.const 13)) (i64.const 5)) (then unreachable))
        (if (i64.ne (call $size (i32.const 32) (i32.const 13)) (i64.const -1)) (then unreachable))
        (if (i64.ne (call $size (i32.const 96) (i32.const 13)) (i64.const -1)) (then unreachable))
        (if (i64.ne (call $size (i32.const 128) (i32.const 14)) (i64.const -1)) (then unreachable))
        (if (i64.ne (call $size (i32.const 160) (i32.const 13)) (i64.const -4)) (then unreachable))
        ;; Read in two parts: "hel", then "lo", then the end.
        (if (i32.ne (call $read (i32.const 0) (i32.const 13) (i64.const 0) (i32.const 600) (i32.const 3))
          (i32.const 3)) (then unreachable))
        (if (i32.ne (call $read (i32.const 0) (i32.const 13) (i64.const 3) (i32.const 603) (i32.const 8))
          (i32.const 2)) (then unreachable))
        (if (i32.ne (i32.load8_u (i32.const 604)) (i32.const 111)) (then unreachable))
        (if (call $read (i32.const 0) (i32.const 13) (i64.const 5) (i32.const 600) (i32.const 8))
          (then unreachable))
        (if (i32.ne (call $read (i32.const 32) (i32.const 13) (i64.const 0) (i32.const 600) (i32.const 8))
          (i32.const -1)) (then unreachable))
        ;; Its picture: texture 1, 2 by 1. A text file is no picture.
        (if (i32.ne (call $texture (i32.const 64) (i32.const 14) (i32.const 700)) (i32.const 1))
          (then unreachable))
        (if (i32.ne (i32.load (i32.const 700)) (i32.const 2)) (then unreachable))
        (if (i32.ne (i32.load (i32.const 704)) (i32.const 1)) (then unreachable))
        (if (i32.ne (call $texture (i32.const 0) (i32.const 13) (i32.const 700)) (i32.const -1))
          (then unreachable))
        (if (i32.ne (call $texture (i32.const 160) (i32.const 13) (i32.const 700)) (i32.const -4))
          (then unreachable))))"#;
    let folder = std::env::temp_dir().join(format!("kh2rw-mod-assets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = |name: &str, bytes: &[u8]| {
        let path = folder.join(name);
        std::fs::write(&path, bytes).expect("a file");
        data::mod_files::Source::File(path)
    };
    let mut mod_start = start("assets", wat, spec(&[Group::Hud], 16, 16));
    mod_start.assets = vec![
        ("data/note.txt".to_owned(), file("note.txt", b"hello")),
        ("images/dot.png".to_owned(), file("dot.png", &tiny_png())),
    ];
    let mut rt = Runtime::start(vec![mod_start]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let (_, r) = rt.requests().next().expect("running");
    match r.textures.as_slice() {
        [
            frame::TextureOp::Put {
                id: 1,
                width: 2,
                height: 1,
                rgba,
            },
        ] => {
            assert_eq!(rgba.as_slice(), [255, 0, 0, 255, 0, 0, 255, 128]);
        }
        other => panic!("one texture, not {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// The LAN (1.6): one mod's two sockets on this PC, a packet from one to
/// the other with its sender's address; a port below 1024, a socket that
/// is not open and an address off the local network are refused.
#[test]
fn net_loopback_send_and_receive() {
    let wat = r#"(module
      (import "kh2" "net_open" (func $open (param i32) (result i32)))
      (import "kh2" "net_port" (func $port (param i32) (result i32)))
      (import "kh2" "net_send" (func $send (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "net_recv" (func $recv (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "net_close" (func $close (param i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "\7f\00\00\01")
      (data (i32.const 16) "ping")
      (data (i32.const 32) "\08\08\08\08\09\00")
      (global $t (mut i32) (i32.const 0))
      (global $a (mut i32) (i32.const 0))
      (global $b (mut i32) (i32.const 0))
      (global $done (mut i32) (i32.const 0))
      (func (export "kh2_tick")
        (global.set $t (i32.add (global.get $t) (i32.const 1)))
        (if (i32.eq (global.get $t) (i32.const 1))
          (then
            (if (i32.ne (call $open (i32.const 80)) (i32.const -1)) (then unreachable))
            (global.set $a (call $open (i32.const 0)))
            (global.set $b (call $open (i32.const 0)))
            (if (i32.lt_s (global.get $a) (i32.const 0)) (then unreachable))
            (if (i32.lt_s (global.get $b) (i32.const 0)) (then unreachable))
            (if (i32.ne (call $port (i32.const 99)) (i32.const -1)) (then unreachable))
            ;; 127.0.0.1 and the second socket's port.
            (i32.store16 (i32.const 4) (call $port (global.get $b)))
            (if (call $recv (global.get $b) (i32.const 100) (i32.const 64) (i32.const 200))
              (then unreachable))
            (if (i32.ne (call $send (global.get $a) (i32.const 32) (i32.const 16) (i32.const 4))
              (i32.const -1)) (then unreachable))
            (if (i32.ne (call $send (i32.const 99) (i32.const 0) (i32.const 16) (i32.const 4))
              (i32.const -1)) (then unreachable))
            (if (i32.ne (call $send (global.get $a) (i32.const 0) (i32.const 16) (i32.const 4))
              (i32.const 4)) (then unreachable))))
        (if (i32.and (i32.gt_s (global.get $t) (i32.const 1)) (i32.eqz (global.get $done)))
          (then
            (if (i32.eq (call $recv (global.get $b) (i32.const 100) (i32.const 64) (i32.const 200))
              (i32.const 4))
              (then
                (if (i32.ne (i32.load (i32.const 100)) (i32.load (i32.const 16)))
                  (then unreachable))
                (if (i32.ne (i32.load (i32.const 200)) (i32.load (i32.const 0)))
                  (then unreachable))
                (if (i32.ne (i32.load16_u (i32.const 204)) (call $port (global.get $a)))
                  (then unreachable))
                (call $close (global.get $a))
                (if (i32.ne (call $port (global.get $a)) (i32.const -1)) (then unreachable))
                (global.set $done (i32.const 1))))))
        ;; No packet after forty ticks: the mod stops, and the test fails.
        (if (i32.and (i32.gt_s (global.get $t) (i32.const 40)) (i32.eqz (global.get $done)))
          (then unreachable))))"#;
    let mut rt = Runtime::start(vec![start("net", wat, spec(&[Group::Net], 16, 16))]);
    started(&mut rt);
    for _ in 0..42 {
        rt.tick(&Arc::new(Snapshot::default()));
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
}

/// The other players and the duel (1.7, 1.9): the seat, a slot shown and
/// hidden, a duel set, its hits read (none, then the field's), a hit
/// handed over and the tally; bad slots, seats and rules are refused.
#[test]
fn players_seat_slots_and_duel() {
    let wat = r#"(module
      (import "kh2" "players_seat" (func $seat (param i32) (result i32)))
      (import "kh2" "other_show" (func $show (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "other_hide" (func $hide (param i32) (result i32)))
      (import "kh2" "duel_set" (func $set (param i32 i32 i32 i32 i32) (result i32)))
      (import "kh2" "duel_hits" (func $hits (param i32 i32 i32) (result i32)))
      (import "kh2" "duel_take" (func $take (param i32 i32 i32) (result i32)))
      (import "kh2" "duel_tally" (func $tally (param i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "seat-state")
      (data (i32.const 32) "blow")
      (global $t (mut i32) (i32.const 0))
      (func (export "kh2_tick")
        (global.set $t (i32.add (global.get $t) (i32.const 1)))
        (if (i32.eq (global.get $t) (i32.const 1))
          (then
            (if (i32.ne (call $seat (i32.const 4)) (i32.const -1)) (then unreachable))
            (if (i32.ne (call $seat (i32.const -2)) (i32.const -1)) (then unreachable))
            (if (call $seat (i32.const 2)) (then unreachable))
            ;; Slot 0 is this game's own Sora; 4 is past the last.
            (if (i32.ne (call $show (i32.const 0) (i32.const 7) (i32.const 0) (i32.const 10))
              (i32.const -1)) (then unreachable))
            (if (i32.ne (call $show (i32.const 4) (i32.const 7) (i32.const 0) (i32.const 10))
              (i32.const -1)) (then unreachable))
            (if (i32.ne (call $show (i32.const 2) (i32.const 7) (i32.const 0) (i32.const 0))
              (i32.const -1)) (then unreachable))
            (if (i32.ne (call $show (i32.const 2) (i32.const 7) (i32.const 0) (i32.const 2049))
              (i32.const -1)) (then unreachable))
            (if (call $show (i32.const 2) (i32.const 7) (i32.const 0) (i32.const 10))
              (then unreachable))
            (if (i32.ne (call $hide (i32.const 0)) (i32.const -1)) (then unreachable))
            (if (call $hide (i32.const 2)) (then unreachable))
            ;; A duel against slot 0, or with a damage no lobby allows.
            (if (i32.ne (call $set (i32.const 1) (i32.const 300) (i32.const 150) (i32.const 40) (i32.const 0))
              (i32.const -1)) (then unreachable))
            (if (i32.ne (call $set (i32.const 4) (i32.const 5000) (i32.const 150) (i32.const 40) (i32.const 0))
              (i32.const -1)) (then unreachable))
            (if (call $set (i32.const 4) (i32.const 300) (i32.const 150) (i32.const 40) (i32.const 1))
              (then unreachable))
            ;; No blows on slot 2 yet; the duel is on and nothing counted.
            (if (i32.ne (call $hits (i32.const 2) (i32.const 100) (i32.const 64)) (i32.const -2))
              (then unreachable))
            (if (i32.ne (call $hits (i32.const 0) (i32.const 100) (i32.const 64)) (i32.const -1))
              (then unreachable))
            (if (i32.ne (call $tally (i32.const 2) (i32.const 200)) (i32.const 1))
              (then unreachable))
            (if (i32.load (i32.const 200)) (then unreachable))
            (if (i32.ne (call $take (i32.const 2) (i32.const 32) (i32.const 0)) (i32.const -1))
              (then unreachable))
            (if (call $take (i32.const 2) (i32.const 32) (i32.const 4)) (then unreachable))))
        (if (i32.eq (global.get $t) (i32.const 2))
          (then
            ;; The field's blows on slot 2: too small a room, then read.
            (if (i32.ne (call $hits (i32.const 2) (i32.const 100) (i32.const 2)) (i32.const -3))
              (then unreachable))
            (if (i32.ne (call $hits (i32.const 2) (i32.const 100) (i32.const 64)) (i32.const 3))
              (then unreachable))
            (if (i32.ne (i32.load8_u (i32.const 102)) (i32.const 9)) (then unreachable))
            (if (i32.ne (call $tally (i32.const 2) (i32.const 200)) (i32.const 1))
              (then unreachable))
            (if (i32.ne (i32.load (i32.const 200)) (i32.const 2)) (then unreachable))
            (if (i32.ne (i32.load (i32.const 208)) (i32.const 31)) (then unreachable))
            ;; The duel ends: the tally says so.
            (if (call $set (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0))
              (then unreachable))
            (if (call $tally (i32.const 2) (i32.const 200)) (then unreachable))
            (if (call $seat (i32.const -1)) (then unreachable))))))"#;
    let mut rt = Runtime::start(vec![start("duel", wat, spec(&[Group::Players], 16, 16))]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    assert_eq!(players::seat(), Some(2));
    let (asks, _) = players::take();
    assert!(
        asks.iter().any(|a| matches!(a, players::Ask::Show { slot: 2, tick: 7, state } if state == b"seat-state")),
        "slot 2 shown"
    );
    assert!(
        matches!(asks.last(), Some(players::Ask::Hide { slot: 2 })),
        "then hidden"
    );
    let (mask, rules) = duel::settings().expect("the duel is on");
    assert_eq!((mask, rules.damage, rules.hit_cap), (0b100, 3., 40));
    assert!(rules.defender_wins);
    assert_eq!(duel::incoming(), [(2, b"blow".to_vec())]);
    // What the field would say between the mod's ticks.
    duel::set_out(2, Some(vec![1, 2, 9]));
    duel::count(2, |t| {
        t.landed = 2;
        t.damage = 31;
    });
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    assert!(duel::settings().is_none());
    assert_eq!(players::seat(), None);
}

/// `world_find` (1.8): a world of the game by its file code, a made world
/// by its own name, and none for a name no world has.
#[test]
fn world_find_by_code_and_made_name() {
    let he = data::worlds::index("he").expect("the game's own world");
    let made = data::worlds::register("api_find_world", "Found").expect("a made world");
    let wat = format!(
        r#"(module
      (import "kh2" "world_find" (func $find (param i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "he")
      (data (i32.const 16) "api_find_world")
      (data (i32.const 48) "no_such_world")
      (func (export "kh2_tick")
        (if (i32.ne (call $find (i32.const 0) (i32.const 2)) (i32.const {he}))
          (then unreachable))
        (if (i32.ne (call $find (i32.const 16) (i32.const 14)) (i32.const {made}))
          (then unreachable))
        (if (i32.ne (call $find (i32.const 48) (i32.const 13)) (i32.const -2))
          (then unreachable))
        (if (i32.ne (call $find (i32.const 0) (i32.const 0)) (i32.const -2))
          (then unreachable))))"#
    );
    assert!(made >= data::worlds::GAME_COUNT);
    let mut rt = Runtime::start(vec![start("find", &wat, spec(&[Group::World], 16, 16))]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
}

/// A picture's size is read from its header, so one over a texture's side
/// is refused before anything is decoded: a small file can name a picture
/// of hundreds of megabytes.
#[test]
fn a_picture_s_size_is_told_from_its_header() {
    assert_eq!(api::picture_size(&tiny_png()), Some((2, 1)));
    let mut big = tiny_png();
    big[16..20].copy_from_slice(&8192u32.to_be_bytes());
    big[20..24].copy_from_slice(&8192u32.to_be_bytes());
    assert_eq!(api::picture_size(&big), Some((8192, 8192)));
    let mut dds = b"DDS ".to_vec();
    dds.extend_from_slice(&124u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&600u32.to_le_bytes());
    dds.extend_from_slice(&800u32.to_le_bytes());
    assert_eq!(api::picture_size(&dds), Some((800, 600)));
    assert_eq!(api::picture_size(b"not a picture"), None);
    // The module is handed the 8192 x 8192 header (its checksum is wrong:
    // the size is refused first, with -3, where a decode would say -1).
    let wat = r#"(module
      (import "kh2" "texture_asset" (func $texture (param i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "images/big.png")
      (func (export "kh2_tick")
        (if (i32.ne (call $texture (i32.const 0) (i32.const 14) (i32.const 100)) (i32.const -3))
          (then unreachable))))"#;
    let folder = std::env::temp_dir().join(format!("kh2rw-mod-big-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let path = folder.join("big.png");
    std::fs::write(&path, &big).expect("a file");
    let mut mod_start = start("big", wat, spec(&[Group::Hud], 16, 16));
    mod_start.assets = vec![(
        "images/big.png".to_owned(),
        data::mod_files::Source::File(path),
    )];
    let mut rt = Runtime::start(vec![mod_start]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Host API 1.14: a mod's own models, fonts and music by their paths under
/// `assets/`. Each is taken by its file's ending, the same path twice is
/// one thing, and the draws, the text and the music reach the game as
/// requests; a texture the mod has not made is refused on a model.
#[test]
fn the_assets_folder_gives_models_fonts_and_music() {
    let wat = r#"(module
      (import "kh2" "model_asset" (func $model (param i32 i32) (result i32)))
      (import "kh2" "model_asset_show" (func $show (param i32 i32 i32) (result i32)))
      (import "kh2" "model_asset_texture" (func $skin (param i32 i32 i32) (result i32)))
      (import "kh2" "font_asset" (func $font (param i32 i32) (result i32)))
      (import "kh2" "hud_text_font"
        (func $text (param i32 f32 f32 f32 i32 f32 i32 i32) (result i32)))
      (import "kh2" "hud_text_font_size" (func $size (param i32 f32 i32 i32 i32) (result i32)))
      (import "kh2" "music_play" (func $music (param i32 f32 i32) (result i32)))
      (import "kh2" "music_play_game" (func $track (param i32 f32 i32) (result i32)))
      (import "kh2" "music_stop" (func $stop (param i32) (result i32)))
      (import "kh2" "game_music_hold" (func $hold (param i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "models/a.glb")
      (data (i32.const 20) "models/a.txt")
      (data (i32.const 40) "models/b.glb")
      (data (i32.const 60) "fonts/f.ttf")
      (data (i32.const 80) "hello")
      ;; The identity matrix at 200.
      (data (i32.const 200) "\00\00\80\3f") (data (i32.const 220) "\00\00\80\3f")
      (data (i32.const 240) "\00\00\80\3f") (data (i32.const 260) "\00\00\80\3f")
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func (export "kh2_tick")
        (call $is (call $model (i32.const 0) (i32.const 12)) (i32.const 1))
        (call $is (call $model (i32.const 0) (i32.const 12)) (i32.const 1))
        (call $is (call $model (i32.const 20) (i32.const 12)) (i32.const -1))
        (call $is (call $model (i32.const 40) (i32.const 12)) (i32.const -4))
        (call $is (call $show (i32.const 1) (i32.const 200) (i32.const 0)) (i32.const 0))
        (call $is (call $show (i32.const 2) (i32.const 200) (i32.const 0)) (i32.const -1))
        (call $is (call $skin (i32.const 1) (i32.const 0) (i32.const 5)) (i32.const -1))
        (call $is (call $font (i32.const 60) (i32.const 11)) (i32.const 1))
        (call $is (call $font (i32.const 60) (i32.const 11)) (i32.const 1))
        (call $is (call $font (i32.const 0) (i32.const 12)) (i32.const -1))
        (call $is (call $text (i32.const 1) (f32.const 10) (f32.const 20) (f32.const 30)
          (i32.const -1) (f32.const 0) (i32.const 80) (i32.const 5)) (i32.const 0))
        (call $is (call $text (i32.const 2) (f32.const 10) (f32.const 20) (f32.const 30)
          (i32.const -1) (f32.const 0) (i32.const 80) (i32.const 5)) (i32.const -1))
        (call $is (call $size (i32.const 1) (f32.const 30) (i32.const 80) (i32.const 5)
          (i32.const 400)) (i32.const 1))
        (if (f32.ne (f32.load (i32.const 400)) (f32.const 150)) (then unreachable))
        (call $is (call $music (i32.const 1) (f32.const 1) (i32.const 0)) (i32.const -1))
        (call $is (call $track (i32.const 1000) (f32.const 1) (i32.const 0)) (i32.const -1))
        (call $is (call $track (i32.const 51) (f32.const 1) (i32.const 0)) (i32.const -2))
        (call $is (call $stop (i32.const 601)) (i32.const -1))
        (call $is (call $stop (i32.const 30)) (i32.const 0))
        (call $is (call $hold (i32.const 1) (i32.const 45)) (i32.const 0))))"#;
    let folder = std::env::temp_dir().join(format!("kh2rw-mod-114-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    for name in ["a.glb", "a.txt", "f.ttf"] {
        std::fs::write(folder.join(name), b"bytes").expect("a file");
    }
    let file = |name: &str| data::mod_files::Source::File(folder.join(name));
    let mut mod_start = start(
        "assets114",
        wat,
        spec(&[Group::Models, Group::Hud, Group::Sound], 16, 16),
    );
    mod_start.assets = vec![
        ("models/a.glb".to_owned(), file("a.glb")),
        ("models/a.txt".to_owned(), file("a.txt")),
        ("fonts/f.ttf".to_owned(), file("f.ttf")),
    ];
    // A font reader that takes any file: each character is as wide as the
    // size.
    mod_start.font_load = Some(frame::FontLoad(Arc::new(|_: &[u8]| {
        let measure: Arc<frame::FontMeasureFn> =
            Arc::new(|size: f32, text: &str| [size * text.chars().count() as f32, size, size]);
        Some(measure)
    })));
    let mut rt = Runtime::start(vec![mod_start]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let (_, r) = rt.requests().next().expect("the mod's requests");
    assert_eq!(r.model_assets.len(), 1);
    let key = r.model_assets[0].key.clone();
    assert!(frame::is_asset_model(&key) && key.ends_with("/1"), "{key}");
    assert_eq!(r.model_assets[0].kind, frame::ModelKind::Gltf);
    assert_eq!(r.models.len(), 1);
    assert_eq!(r.models[0].name, key);
    assert!(r.model_textures.is_empty());
    assert_eq!(r.fonts.len(), 1);
    assert!(r.hud.iter().any(|d| matches!(
        d,
        frame::HudDraw::Text { font: 1, text, .. } if text == "hello"
    )));
    assert!(matches!(
        r.sounds.as_slice(),
        [frame::SoundOp::MusicStop(30)]
    ));
    assert_eq!(r.music_hold, Some(45));
    let _ = std::fs::remove_dir_all(&folder);
}

/// Host API 1.14: the game's own font and icons and the clip rectangle
/// reach the game as draws in the mod's order; without the game's font
/// (outside a field) the text and the icons answer -2.
#[test]
fn the_game_font_icons_and_clip_are_drawn_in_order() {
    let wat = r#"(module
      (import "kh2" "hud_game_text"
        (func $text (param f32 f32 f32 i32 f32 i32 i32) (result i32)))
      (import "kh2" "hud_game_text_size" (func $size (param f32 i32 i32 i32) (result i32)))
      (import "kh2" "hud_icon" (func $icon (param i32 f32 f32 f32 i32) (result i32)))
      (import "kh2" "hud_pad_icon" (func $pad (param i32 i32) (result i32)))
      (import "kh2" "hud_pad_kind" (func $kind (result i32)))
      (import "kh2" "hud_clip" (func $clip (param f32 f32 f32 f32) (result i32)))
      (import "kh2" "hud_clip_clear" (func $clear))
      (import "kh2" "item_icon" (func $item (param i32) (result i32)))
      (import "kh2" "tick_count" (func $tick (result i64)))
      (memory (export "memory") 1)
      (data (i32.const 80) "hello")
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func (export "kh2_tick")
        ;; Cross on a PlayStation pad, the D-pad on an Xbox one; a key has none.
        (call $is (call $pad (i32.const 1) (i32.const 2)) (i32.const 68))
        (call $is (call $pad (i32.const 10) (i32.const 1)) (i32.const 22))
        (call $is (call $pad (i32.const 1) (i32.const 0)) (i32.const -1))
        (call $is (call $pad (i32.const 11) (i32.const 1)) (i32.const -1))
        (call $clear)
        (call $is (call $clip (f32.const 10) (f32.const 20) (f32.const -1) (f32.const 5))
          (i32.const -1))
        (if (i64.eqz (call $tick))
          (then
            (call $is (call $text (f32.const 1) (f32.const 2) (f32.const 18) (i32.const -1)
              (f32.const 0) (i32.const 80) (i32.const 5)) (i32.const -2))
            (call $is (call $size (f32.const 18) (i32.const 80) (i32.const 5) (i32.const 400))
              (i32.const -2))
            (call $is (call $icon (i32.const 3) (f32.const 0) (f32.const 0) (f32.const 24)
              (i32.const -1)) (i32.const -2))
            (call $is (call $item (i32.const 1)) (i32.const -2))
            (return)))
        (call $is (call $kind) (i32.const 2))
        (call $is (call $clip (f32.const 10) (f32.const 20) (f32.const 300) (f32.const 50))
          (i32.const 0))
        (call $is (call $text (f32.const 1) (f32.const 2) (f32.const 18) (i32.const -1)
          (f32.const 0) (i32.const 80) (i32.const 5)) (i32.const 0))
        (call $is (call $text (f32.const 1) (f32.const 2) (f32.const 500) (i32.const -1)
          (f32.const 0) (i32.const 80) (i32.const 5)) (i32.const -1))
        (call $is (call $size (f32.const 18) (i32.const 80) (i32.const 5) (i32.const 400))
          (i32.const 1))
        (if (f32.ne (f32.load (i32.const 400)) (f32.const 90)) (then unreachable))
        (call $is (call $icon (call $item (i32.const 0x188)) (f32.const 5) (f32.const 6)
          (f32.const 24) (i32.const -1)) (i32.const 0))
        (call $is (call $icon (i32.const 256) (f32.const 5) (f32.const 6) (f32.const 24)
          (i32.const -1)) (i32.const -1))
        (call $is (call $item (i32.const 7)) (i32.const -4))
        (call $clear)
        (call $clear)))"#;
    let mut rt = Runtime::start(vec![start("gamehud", wat, spec(&[Group::Hud], 16, 16))]);
    started(&mut rt);
    rt.tick(&Arc::new(Snapshot::default()));
    let (_, r) = rt.requests().next().expect("the mod's requests");
    assert!(r.hud.is_empty(), "{:?}", r.hud);
    let measure: Arc<frame::FontMeasureFn> =
        Arc::new(|size: f32, text: &str| [size * text.chars().count() as f32, size, size]);
    rt.tick(&Arc::new(Snapshot {
        tick: 1,
        game_text: Some(frame::GameText(measure)),
        pad_kind: 2,
        item_names: Arc::new(vec![frame::ItemName {
            id: 0x188,
            kind: 0x13,
            name: "Combo Plus".into(),
            icon: 3,
        }]),
        ..Default::default()
    }));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let (_, r) = rt.requests().next().expect("the mod's requests");
    assert!(
        matches!(
            r.hud.as_slice(),
            [
                frame::HudDraw::Clip(Some([10., 20., 300., 50.])),
                frame::HudDraw::GameText { text, .. },
                frame::HudDraw::Icon { icon: 3, .. },
                frame::HudDraw::Clip(None),
            ] if text == "hello"
        ),
        "{:?}",
        r.hud
    );
}

/// Host API 1.14: the game's levels, the party's numbers, the room's
/// people, chests and prizes and the touches are read from the snapshot;
/// a spell's level, a member's HP and a prize reach the game as asks; a
/// voice that follows an enemy is placed each tick until the enemy is gone.
#[test]
fn the_game_state_of_1_14_is_read_and_asked() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "magic_level" (func $magic (param i32) (result i32)))
      (import "kh2" "magic_level_set" (func $magic_set (param i32 i32) (result i32)))
      (import "kh2" "form_state" (func $form (param i32 i32) (result i32)))
      (import "kh2" "summon_state" (func $summon (param i32) (result i32)))
      (import "kh2" "party_stats" (func $stats (param i32 i32) (result i32)))
      (import "kh2" "party_set_hp" (func $hp (param i32 i32) (result i32)))
      (import "kh2" "party_set_mp" (func $mp (param i32 i32) (result i32)))
      (import "kh2" "npc_count" (func $npcs (result i32)))
      (import "kh2" "npc_state" (func $npc (param i32 i32) (result i32)))
      (import "kh2" "npc_name" (func $npc_name (param i32 i32 i32) (result i32)))
      (import "kh2" "chest_count" (func $chests (result i32)))
      (import "kh2" "chest_state" (func $chest (param i32 i32) (result i32)))
      (import "kh2" "prize_count" (func $prizes (result i32)))
      (import "kh2" "prize_state" (func $prize (param i32 i32) (result i32)))
      (import "kh2" "prize_drop" (func $drop (param i32 f32 f32 f32) (result i32)))
      (import "kh2" "sound_follow" (func $follow (param i32 f32 i32 i32) (result i32)))
      (import "kh2" "sound_move" (func $move (param i32 f32 f32 f32 f32) (result i32)))
      (import "kh2" "touch_count" (func $touches (result i32)))
      (import "kh2" "touch_state" (func $touch (param i32 i32) (result i32)))
      (import "kh2" "players_version" (func $version (result i32)))
      (memory (export "memory") 1)
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func (export "kh2_tick")
        (if (i64.ne (call $tick) (i64.const 1)) (then (return)))
        (call $is (call $magic (i32.const 3)) (i32.const 2))
        (call $is (call $magic (i32.const 6)) (i32.const -1))
        (call $is (call $magic_set (i32.const 0) (i32.const 3)) (i32.const 0))
        (call $is (call $magic_set (i32.const 0) (i32.const 4)) (i32.const -1))
        (call $is (call $form (i32.const 5) (i32.const 100)) (i32.const 1))
        (call $is (i32.load (i32.const 100)) (i32.const 4))
        (call $is (i32.load (i32.const 104)) (i32.const 77))
        (call $is (i32.load (i32.const 108)) (i32.const 1))
        (call $is (call $form (i32.const 0) (i32.const 100)) (i32.const -1))
        (call $is (call $summon (i32.const 100)) (i32.const 1))
        (call $is (i32.load (i32.const 100)) (i32.const 3))
        (call $is (call $stats (i32.const 0) (i32.const 100)) (i32.const 1))
        (call $is (i32.load (i32.const 104)) (i32.const 12))
        (call $is (call $stats (i32.const 1) (i32.const 100)) (i32.const -1))
        (call $is (call $hp (i32.const 2) (i32.const 50)) (i32.const 0))
        (call $is (call $mp (i32.const 9) (i32.const 5)) (i32.const -1))
        (call $is (call $npcs) (i32.const 1))
        (call $is (call $npc (i32.const 0) (i32.const 100)) (i32.const 1))
        (call $is (i32.load (i32.const 104)) (i32.const 21))
        (call $is (i32.load (i32.const 108)) (i32.const 3))
        (call $is (call $npc (i32.const 1) (i32.const 100)) (i32.const 0))
        (call $is (call $npc_name (i32.const 0) (i32.const 200) (i32.const 16)) (i32.const 6))
        (call $is (i32.load8_u (i32.const 200)) (i32.const 78))
        (call $is (call $chests) (i32.const 1))
        (call $is (call $chest (i32.const 0) (i32.const 100)) (i32.const 1))
        (call $is (i32.load (i32.const 104)) (i32.const 1))
        (call $is (i32.load (i32.const 108)) (i32.const 2))
        (call $is (call $prizes) (i32.const 2))
        (call $is (call $prize (i32.const 1) (i32.const 100)) (i32.const 1))
        (call $is (i32.load (i32.const 100)) (i32.const 100))
        (call $is (i32.load (i32.const 104)) (i32.const 1))
        (call $is (call $drop (i32.const 0) (f32.const 1) (f32.const 2) (f32.const 3))
          (i32.const 0))
        (call $is (call $drop (i32.const 9) (f32.const 1) (f32.const 2) (f32.const 3))
          (i32.const -1))
        (call $is (call $follow (i32.const 1) (f32.const 1) (i32.const 2) (i32.const 7))
          (i32.const 0))
        (call $is (call $follow (i32.const 3) (f32.const 1) (i32.const 2) (i32.const 99))
          (i32.const -4))
        (call $is (call $follow (i32.const 3) (f32.const 1) (i32.const 4) (i32.const 0))
          (i32.const -1))
        (call $is (call $move (i32.const 2) (f32.const 1) (f32.const 0) (f32.const 0)
          (f32.const 0)) (i32.const 0))
        (call $is (call $touches) (i32.const 1))
        (call $is (call $touch (i32.const 0) (i32.const 100)) (i32.const 1))
        (call $is (i32.load (i32.const 100)) (i32.const 4))
        (call $is (i32.load (i32.const 104)) (i32.const 1))
        (call $is (call $touch (i32.const 1) (i32.const 100)) (i32.const 0))
        (call $is (call $version) (i32.const 0x060401))))"#;
    crate::players::set_version(6, 4, 1);
    let groups = [
        Group::Save,
        Group::Party,
        Group::World,
        Group::Spawn,
        Group::Sound,
        Group::Input,
        Group::Players,
    ];
    let mut rt = Runtime::start(vec![start("state114", wat, spec(&groups, 16, 16))]);
    started(&mut rt);
    let enemy = frame::Enemy {
        id: 7,
        alive: true,
        hp: 10,
        max_hp: 10,
        position: [0., 0., -100.],
        yaw: 0.,
        name: String::new(),
        motion: 0,
        act: -1,
        elapsed: 0,
        flags: 0,
        acts: Default::default(),
    };
    let mut identity = [0f32; 16];
    for k in [0, 5, 10, 15] {
        identity[k] = 1.;
    }
    let snapshot = |tick: u64, enemies: Vec<frame::Enemy>| {
        Arc::new(Snapshot {
            tick,
            field: frame::field::RUNNING,
            camera: Some(frame::Camera {
                matrix: identity,
                fov: 1.,
            }),
            enemies,
            save: Some(frame::SaveView {
                magic: Some([1, 0, 3, 2, 0, 0]),
                forms: Some([
                    (1, 0, true),
                    (1, 0, false),
                    (1, 0, false),
                    (1, 0, false),
                    (4, 77, true),
                    (1, 0, false),
                ]),
                summon: Some((3, 9)),
                ..Default::default()
            }),
            party: Some(Arc::new(frame::PartyView {
                members: vec![frame::PartyMember {
                    character: 2,
                    hp: 30,
                    max_hp: 60,
                    strength: 11,
                    magic: 12,
                    defense: 13,
                    ..Default::default()
                }],
                ..Default::default()
            })),
            room: Some(Arc::new(frame::Room {
                npcs: vec![frame::Npc {
                    object: 0x500,
                    talk: 21,
                    flags: 3,
                    position: [1., 2., 3.],
                    yaw: 0.5,
                    name: Arc::from("N_TEST"),
                }],
                chests: vec![frame::RoomChest {
                    object: 0x600,
                    item: 1,
                    state: 2,
                    position: [0.; 3],
                    yaw: 0.,
                    bit: 0,
                }],
                prizes: vec![
                    frame::Prize {
                        kind: frame::prize::BIG_HP,
                        item: 0,
                        position: [0.; 3],
                    },
                    frame::Prize {
                        kind: frame::prize::ITEM,
                        item: 1,
                        position: [0.; 3],
                    },
                ],
            })),
            touches: vec![frame::Touch {
                id: 4,
                phase: 1,
                at: [100., 200.],
            }],
            ..Default::default()
        })
    };
    let places = |sounds: &[frame::SoundOp]| -> Vec<u32> {
        sounds
            .iter()
            .filter_map(|s| match s {
                frame::SoundOp::Place { voice, .. } => Some(*voice),
                _ => None,
            })
            .collect()
    };
    rt.tick(&snapshot(1, vec![enemy.clone()]));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        assert_eq!(r.save, vec![frame::SaveOp::Magic(0, 3)]);
        assert_eq!(r.party, vec![frame::PartyOp::Hp(2, 50)]);
        assert_eq!(r.prizes, vec![(0, [1., 2., 3.])]);
        assert_eq!(places(&std::mem::take(&mut r.sounds)), vec![1, 2]);
    }
    // The enemy is still there: the voice that follows it is placed again
    // (the moved one is not); once it is gone, no more.
    rt.tick(&snapshot(2, vec![enemy]));
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        assert_eq!(places(&std::mem::take(&mut r.sounds)), vec![1]);
    }
    rt.tick(&snapshot(3, Vec::new()));
    rt.tick(&snapshot(4, Vec::new()));
    let (_, r) = rt.requests().next().expect("the mod's requests");
    assert!(places(&r.sounds).is_empty(), "{:?}", r.sounds);
}

/// Host API 1.15: a talk window, a line, a prompt, an enemy-side volume and
/// a cutscene reach the game as asks while the room can carry them out and
/// are refused when it cannot; the mod's own bytes are kept for the save.
#[test]
fn the_asks_of_1_15_reach_the_game() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "event_next" (func $event (param i32) (result i32)))
      (import "kh2" "talk_show" (func $talk (param i32 i32) (result i32)))
      (import "kh2" "talk_choice" (func $choice (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "talk_close" (func $close (result i32)))
      (import "kh2" "info_show" (func $info (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "prompt_set"
        (func $prompt (param i32 i32 i32 f32 f32 f32 f32 f32) (result i32)))
      (import "kh2" "prompt_clear" (func $clear (param i32) (result i32)))
      (import "kh2" "enemy_attack_sphere"
        (func $claw (param i32 i32 f32 f32 f32 f32 f32 i32) (result i32)))
      (import "kh2" "save_data_size" (func $size (result i32)))
      (import "kh2" "save_data_read" (func $read (param i32 i32 i32) (result i32)))
      (import "kh2" "save_data_write" (func $write (param i32 i32) (result i32)))
      (import "kh2" "cutscene_play" (func $scene (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "cutscene_play_made" (func $made (param i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 100) "Hi")
      (data (i32.const 110) "206")
      (data (i32.const 120) "a.b")
      (data (i32.const 130) "Yes\nNo")
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func $room (result i32)
        (call $prompt (i32.const 5) (i32.const 100) (i32.const 2)
          (f32.const 1) (f32.const 2) (f32.const 3) (f32.const 100) (f32.const 0)))
      (func $swipe (param i32) (result i32)
        (call $claw (i32.const 1) (i32.const 0)
          (f32.const 0) (f32.const 0) (f32.const 0) (f32.const 50) (f32.const 0) (local.get 0)))
      (func (export "kh2_tick")
        (if (i64.eq (call $tick) (i64.const 1)) (then
          (call $is (call $close) (i32.const -2))
          (call $is (call $choice (i32.const 100) (i32.const 2) (i32.const 130) (i32.const 6))
            (i32.const 1))
          (call $is (call $talk (i32.const 100) (i32.const 2)) (i32.const -3))
          (call $is (call $info (i32.const 0) (i32.const 0) (i32.const 100) (i32.const 2))
            (i32.const 1))
          (call $is (call $info (i32.const 2) (i32.const 0) (i32.const 100) (i32.const 2))
            (i32.const -1))
          (call $is (call $room) (i32.const 0))
          (call $is (call $room) (i32.const 0))
          (call $is (call $clear (i32.const 6)) (i32.const -2))
          (call $is (call $swipe (i32.const 10)) (i32.const 0))
          (call $is (call $swipe (i32.const 1000)) (i32.const -1))
          (call $is (call $write (i32.const 100) (i32.const 2)) (i32.const 0))
          (call $is (call $write (i32.const 0) (i32.const 65537)) (i32.const -3))
          (call $is (call $size) (i32.const 2))
          (call $is (call $read (i32.const 1) (i32.const 300) (i32.const 8)) (i32.const 1))
          (call $is (i32.load8_u (i32.const 300)) (i32.const 105))
          (call $is (call $scene (i32.const 2) (i32.const 6) (i32.const 110) (i32.const 3))
            (i32.const 1))
          (call $is (call $scene (i32.const 2) (i32.const 6) (i32.const 110) (i32.const 3))
            (i32.const -3))
          (call $is (call $made (i32.const 120) (i32.const 3)) (i32.const -1))))
        (if (i64.eq (call $tick) (i64.const 2)) (then
          ;; The window closed (its event came); the room can do none of it now.
          (call $is (call $event (i32.const 400)) (i32.const 1))
          (call $is (i32.load (i32.const 400)) (i32.const 26))
          (call $is (i32.load (i32.const 404)) (i32.const 1))
          (call $is (call $talk (i32.const 100) (i32.const 2)) (i32.const -2))
          (call $is (call $info (i32.const 1) (i32.const 0) (i32.const 100) (i32.const 2))
            (i32.const -2))
          (call $is (call $swipe (i32.const 0)) (i32.const -2))
          (call $is (call $scene (i32.const 2) (i32.const 6) (i32.const 110) (i32.const 3))
            (i32.const -2))
          (call $is (call $clear (i32.const 5)) (i32.const 0))))))"#;
    let groups = [
        Group::Control,
        Group::Hud,
        Group::Attack,
        Group::Cache,
        Group::Session,
    ];
    let mut rt = Runtime::start(vec![start("asks115", wat, spec(&groups, 16, 16))]);
    started(&mut rt);
    let snapshot = |tick: u64, can: u32| {
        Arc::new(Snapshot {
            tick,
            field: frame::field::RUNNING,
            can,
            ..Default::default()
        })
    };
    rt.tick(&snapshot(1, u32::MAX));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        let talk = r.talk.take().expect("the window asked for");
        assert_eq!((talk.id, talk.text.as_str()), (1, "Hi"));
        assert_eq!(talk.rows, ["Yes", "No"]);
        assert_eq!(r.infos.len(), 1);
        assert_eq!(r.prompts.len(), 1, "the same key twice is one prompt");
        assert_eq!((r.prompts[0].key, r.prompts[0].radius), (5, 100.));
        assert_eq!(r.enemy_attacks.len(), 1);
        assert_eq!(r.enemy_attacks[0].power, 10);
        assert_eq!(
            r.cutscene,
            Some(frame::CutsceneAsk::Game {
                id: 1,
                world: 2,
                area: 6,
                event: "206".into()
            })
        );
    }
    assert_eq!(crate::save_data::read("asks115", 0, 16), b"Hi");
    rt.send_event(
        0,
        frame::Event {
            kind: frame::event::TALK_CLOSED,
            a: 1,
            b: 0,
            ..Default::default()
        },
    );
    rt.tick(&snapshot(2, 0));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let (_, r) = rt.requests().next().expect("the mod's requests");
    assert!(r.prompts.is_empty(), "{:?}", r.prompts);
    assert!(r.enemy_attacks.is_empty(), "a volume lasts one tick");
}

/// Host API 1.18: an enemy's acts read, and the asks to start one, play a
/// motion, hold it and turn it on a party member; the room's exits, fog
/// and lights read, and the asks to shut an exit, place a box, change the
/// fog, tint and lights and hide a person and a chest as the game gets
/// them; a room's asks ending as it is left.
#[test]
fn the_asks_of_1_18_reach_the_game() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "enemy_act_count" (func $acts (param i32) (result i32)))
      (import "kh2" "enemy_act_name" (func $act_name (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "enemy_act" (func $act (param i32 i32) (result i32)))
      (import "kh2" "enemy_motion" (func $motion (param i32 i32) (result i32)))
      (import "kh2" "enemy_freeze" (func $freeze (param i32 i32) (result i32)))
      (import "kh2" "enemy_target" (func $target (param i32 i32) (result i32)))
      (import "kh2" "exit_count" (func $exits (result i32)))
      (import "kh2" "exit_state" (func $exit (param i32 i32) (result i32)))
      (import "kh2" "exit_block" (func $block (param i32 i32) (result i32)))
      (import "kh2" "room_fog_get" (func $fog (param i32) (result i32)))
      (import "kh2" "room_fog_set"
        (func $fog_set (param i32 i32 i32 f32 f32 f32 f32) (result i32)))
      (import "kh2" "room_fog_reset" (func $fog_reset))
      (import "kh2" "room_tint" (func $tint (param i32 i32 i32) (result i32)))
      (import "kh2" "room_light_get" (func $light (param i32 i32) (result i32)))
      (import "kh2" "room_light_set" (func $light_set (param i32 i32 i32) (result i32)))
      (import "kh2" "solid_box"
        (func $box (param i32 f32 f32 f32 f32 f32 f32 f32) (result i32)))
      (import "kh2" "solid_clear" (func $unbox (param i32) (result i32)))
      (import "kh2" "npc_hide" (func $npc (param i32 i32) (result i32)))
      (import "kh2" "chest_hide" (func $chest (param i32 i32) (result i32)))
      (memory (export "memory") 1)
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func (export "kh2_tick")
        (if (i64.eq (call $tick) (i64.const 1)) (then
          ;; Enemy 5 has two acts; enemy 6 is hand-made; 7 is not there.
          (call $is (call $acts (i32.const 5)) (i32.const 2))
          (call $is (call $acts (i32.const 6)) (i32.const 0))
          (call $is (call $acts (i32.const 7)) (i32.const -4))
          (call $is (call $act_name (i32.const 5) (i32.const 1) (i32.const 300) (i32.const 16))
                    (i32.const 5))
          (call $is (i32.load8_u (i32.const 300)) (i32.const 102))
          (call $is (call $act_name (i32.const 5) (i32.const 2) (i32.const 300) (i32.const 16))
                    (i32.const -1))
          (call $is (call $act (i32.const 5) (i32.const 1)) (i32.const 0))
          (call $is (call $act (i32.const 5) (i32.const 2)) (i32.const -1))
          (call $is (call $act (i32.const 6) (i32.const 0)) (i32.const -2))
          (call $is (call $motion (i32.const 5) (i32.const 3)) (i32.const 0))
          (call $is (call $motion (i32.const 5) (i32.const 256)) (i32.const -1))
          (call $is (call $freeze (i32.const 5) (i32.const 90)) (i32.const 0))
          (call $is (call $freeze (i32.const 5) (i32.const 30)) (i32.const 0))
          (call $is (call $freeze (i32.const 5) (i32.const 601)) (i32.const -1))
          (call $is (call $freeze (i32.const 7) (i32.const 10)) (i32.const -4))
          ;; The party has one member standing: its place is 1.
          (call $is (call $target (i32.const 5) (i32.const 1)) (i32.const 0))
          (call $is (call $target (i32.const 6) (i32.const 2)) (i32.const -4))
          (call $is (call $target (i32.const 5) (i32.const 4)) (i32.const -1))
          ;; One exit, to world 2 area 3.
          (call $is (call $exits) (i32.const 1))
          (call $is (call $exit (i32.const 0) (i32.const 400)) (i32.const 1))
          (call $is (i32.load (i32.const 400)) (i32.const 59))
          (call $is (i32.load (i32.const 408)) (i32.const 3))
          (call $is (i32.load (i32.const 416)) (i32.const 1))
          (call $is (call $exit (i32.const 1) (i32.const 400)) (i32.const 0))
          (call $is (call $block (i32.const 0) (i32.const 1)) (i32.const 0))
          (call $is (call $block (i32.const 0) (i32.const 1)) (i32.const 0))
          (call $is (call $block (i32.const 1) (i32.const 1)) (i32.const -1))
          ;; The room's fog and its light table.
          (call $is (call $fog (i32.const 500)) (i32.const 1))
          (call $is (i32.trunc_f32_s (f32.load (i32.const 504))) (i32.const 165))
          (call $is (call $fog_set (i32.const 220) (i32.const 40) (i32.const 40)
                      (f32.const 0) (f32.const 9000) (f32.const 10) (f32.const 200))
                    (i32.const 0))
          (call $is (call $fog_set (i32.const 128) (i32.const 128) (i32.const 128)
                      (f32.const 0) (f32.const 9000) (f32.const 0) (f32.const 255))
                    (i32.const -1))
          (call $is (call $fog_set (i32.const 256) (i32.const 0) (i32.const 0)
                      (f32.const 0) (f32.const 9000) (f32.const 0) (f32.const 200))
                    (i32.const -1))
          (call $is (call $fog_set (i32.const 1) (i32.const 2) (i32.const 3)
                      (f32.const 500) (f32.const 500) (f32.const 0) (f32.const 200))
                    (i32.const -1))
          (call $is (call $tint (i32.const 96) (i32.const 96) (i32.const 176)) (i32.const 0))
          (call $is (call $tint (i32.const 300) (i32.const 0) (i32.const 0)) (i32.const -1))
          (call $is (call $light (i32.const 2) (i32.const 600)) (i32.const 1))
          (call $is (i32.load8_u (i32.const 600)) (i32.const 9))
          (call $is (call $light (i32.const 16) (i32.const 600)) (i32.const -1))
          (call $is (call $light_set (i32.const 2) (i32.const 0x80402010) (i32.const 1))
                    (i32.const 0))
          (call $is (call $light_set (i32.const 16) (i32.const 0) (i32.const 1)) (i32.const -1))
          ;; A box, moved by its key; a second key; one too thin.
          (call $is (call $box (i32.const 7) (f32.const 1) (f32.const 2) (f32.const 3)
                      (f32.const 50) (f32.const 10) (f32.const 50) (f32.const 0))
                    (i32.const 0))
          (call $is (call $box (i32.const 7) (f32.const 9) (f32.const 2) (f32.const 3)
                      (f32.const 50) (f32.const 10) (f32.const 50) (f32.const 0))
                    (i32.const 0))
          (call $is (call $box (i32.const 8) (f32.const 0) (f32.const 0) (f32.const 0)
                      (f32.const 5) (f32.const 5) (f32.const 5) (f32.const 1))
                    (i32.const 0))
          (call $is (call $box (i32.const 9) (f32.const 0) (f32.const 0) (f32.const 0)
                      (f32.const 0.5) (f32.const 5) (f32.const 5) (f32.const 0))
                    (i32.const -1))
          (call $is (call $unbox (i32.const 8)) (i32.const 0))
          (call $is (call $unbox (i32.const 8)) (i32.const -2))
          ;; One person and one chest.
          (call $is (call $npc (i32.const 0) (i32.const 1)) (i32.const 0))
          (call $is (call $npc (i32.const 1) (i32.const 1)) (i32.const -1))
          (call $is (call $chest (i32.const 0) (i32.const 1)) (i32.const 0))
          (call $is (call $chest (i32.const 0) (i32.const 0)) (i32.const 0))
          (call $is (call $chest (i32.const 1) (i32.const 1)) (i32.const -1))))
        (if (i64.eq (call $tick) (i64.const 2)) (then
          ;; The room's holds stand; the fog is given back, the target too.
          (call $fog_reset)
          (call $is (call $tint (i32.const 128) (i32.const 128) (i32.const 128)) (i32.const 0))
          (call $is (call $light_set (i32.const 2) (i32.const 0) (i32.const 0)) (i32.const 0))
          (call $is (call $target (i32.const 5) (i32.const 0)) (i32.const 0))
          (call $is (call $block (i32.const 0) (i32.const 0)) (i32.const 0))))))"#;
    let groups = [Group::World, Group::Enemies, Group::Spawn, Group::Room];
    let mut rt = Runtime::start(vec![start("asks118", wat, spec(&groups, 18, 18))]);
    started(&mut rt);
    let enemy = |id: u32, acts: &[&str]| frame::Enemy {
        id,
        alive: true,
        hp: 10,
        acts: Arc::new(acts.iter().map(|a| a.to_string()).collect()),
        ..Default::default()
    };
    let room = Arc::new(frame::Room {
        npcs: vec![frame::Npc {
            object: 1,
            talk: 0,
            flags: frame::npc_flag::HERE,
            position: [0.; 3],
            yaw: 0.,
            name: Arc::from("N_EX"),
        }],
        chests: vec![frame::RoomChest {
            object: 0x600,
            item: 1,
            state: 0,
            position: [0.; 3],
            yaw: 0.,
            bit: 7,
        }],
        ..Default::default()
    });
    let mut lights = [[0x80u8; 4]; 16];
    lights[2] = [9, 8, 7, 6];
    let snapshot = |tick: u64| {
        Arc::new(Snapshot {
            tick,
            field: frame::field::RUNNING,
            can: frame::can::SOLIDS,
            area: Some(Default::default()),
            player: Some(Default::default()),
            enemies: vec![enemy(5, &["idle", "fight"]), enemy(6, &[])],
            party: Some(Arc::new(frame::PartyView {
                members: vec![frame::PartyMember {
                    hp: 10,
                    ..Default::default()
                }],
                ..Default::default()
            })),
            room: Some(room.clone()),
            exits: Arc::new(vec![frame::Exit {
                point: 59,
                world: 2,
                area: 3,
                entrance: 2,
                flags: frame::exit_flag::OPEN,
                ..Default::default()
            }]),
            look: Some(frame::RoomLook {
                fog: Some(frame::Fog {
                    colour: [165, 140, 101],
                    near: 0.,
                    far: 30000.,
                    min: 190.,
                    max: 255.,
                }),
                lights,
            }),
            ..Default::default()
        })
    };
    rt.tick(&snapshot(1));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        assert_eq!(
            r.enemy_ops,
            [frame::EnemyOp::Act(5, 1), frame::EnemyOp::Motion(5, 3)]
        );
        assert_eq!(r.enemy_freeze, [(5, 30)], "the last ask of a tick holds");
        assert_eq!(r.enemy_targets, [(5, 1)]);
        assert_eq!(r.exits_shut, [(2, 3)]);
        assert_eq!(
            r.fog.map(|f| (f.colour, f.far)),
            Some(([220, 40, 40], 9000.))
        );
        assert_eq!(r.tint, Some([96, 96, 176]));
        assert_eq!(r.lights, [(2, [0x10, 0x20, 0x40, 0x80])]);
        assert_eq!(r.solids.len(), 1, "one key is one box");
        assert_eq!((r.solids[0].key, r.solids[0].centre[0]), (7, 9.));
        assert_eq!(
            (&r.npcs_hidden[..], &r.chests_hidden[..]),
            (&[0u16][..], &[][..])
        );
    }
    rt.tick(&snapshot(2));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        assert!(r.enemy_ops.is_empty() && r.enemy_freeze.is_empty());
        assert!(r.fog.is_none() && r.tint.is_none() && r.lights.is_empty());
        assert!(r.enemy_targets.is_empty() && r.exits_shut.is_empty());
        assert_eq!(
            (r.solids.len(), r.npcs_hidden.len()),
            (1, 1),
            "a room's holds stand"
        );
        // The room is left: what was asked of it is over.
        r.room_left();
        assert!(r.solids.is_empty() && r.npcs_hidden.is_empty());
    }
}

/// Host API 1.19: the language, volumes, HUD parts and effect files read;
/// the clip stack, a layer, the other screens, a mark, a shake, a cover,
/// an effect file, effects and a video as the game gets them; an effect
/// forgotten once the game says it ended; a music file streamed.
#[test]
fn the_asks_of_1_19_reach_the_game() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "language" (func $language (param i32 i32) (result i32)))
      (import "kh2" "volume_get" (func $volume (param i32) (result i32)))
      (import "kh2" "sound_voice_of"
        (func $voice_of (param i32 i32 i32 f32 f32 f32) (result i32)))
      (import "kh2" "sound_playing" (func $playing (param i32) (result i32)))
      (import "kh2" "screen_fade" (func $fade (param i32 i32) (result i32)))
      (import "kh2" "camera_shake" (func $shake (param f32 i32) (result i32)))
      (import "kh2" "hud_clip_push" (func $push (param f32 f32 f32 f32) (result i32)))
      (import "kh2" "hud_clip_pop" (func $pop (result i32)))
      (import "kh2" "hud_layer" (func $layer (param i32) (result i32)))
      (import "kh2" "hud_screens" (func $screens (param i32) (result i32)))
      (import "kh2" "hud_part_rect" (func $part (param i32 i32) (result i32)))
      (import "kh2" "map_marker" (func $mark (param i32 f32 f32 f32 i32) (result i32)))
      (import "kh2" "map_marker_clear" (func $unmark (param i32) (result i32)))
      (import "kh2" "model_shadows" (func $shadows (param i32)))
      (import "kh2" "effect_file" (func $file (param i32 i32) (result i32)))
      (import "kh2" "effect_file_state" (func $file_state (param i32 i32) (result i32)))
      (import "kh2" "effect_element" (func $element (param i32 i32) (result i32)))
      (import "kh2" "effect_start"
        (func $start (param i32 i32 f32 f32 f32 f32) (result i32)))
      (import "kh2" "effect_start_on" (func $start_on (param i32 i32 i32 i32 i32) (result i32)))
      (import "kh2" "effect_colour" (func $colour (param i32 i32) (result i32)))
      (import "kh2" "effect_stop" (func $stop (param i32 i32) (result i32)))
      (import "kh2" "effect_alive" (func $alive (param i32) (result i32)))
      (import "kh2" "video_open_game" (func $movie (param i32 i32 f32) (result i32)))
      (import "kh2" "video_texture" (func $movie_texture (param i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 16) "magic/FIRE_1.mag")
      (data (i32.const 64) "opn")
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func (export "kh2_tick")
        (if (i64.eq (call $tick) (i64.const 1)) (then
          (call $is (call $language (i32.const 300) (i32.const 8)) (i32.const 2))
          (call $is (i32.load8_u (i32.const 300)) (i32.const 102))
          (call $is (call $volume (i32.const 1)) (i32.const 8))
          (call $is (call $volume (i32.const 4)) (i32.const -1))
          ;; The first member's voice row has one line; Sora's are not loaded.
          (call $is (call $voice_of (i32.const 1) (i32.const 8) (i32.const 0)
                      (f32.const 1) (f32.const 1) (f32.const 0))
                    (i32.const 1))
          (call $is (call $playing (i32.const 1)) (i32.const 1))
          (call $is (call $voice_of (i32.const 1) (i32.const 8) (i32.const 1)
                      (f32.const 1) (f32.const 1) (f32.const 0))
                    (i32.const -4))
          (call $is (call $voice_of (i32.const 2) (i32.const 8) (i32.const 0)
                      (f32.const 1) (f32.const 1) (f32.const 0))
                    (i32.const -4))
          (call $is (call $voice_of (i32.const 0) (i32.const 8) (i32.const 0)
                      (f32.const 1) (f32.const 1) (f32.const 0))
                    (i32.const -2))
          ;; A rectangle inside another is cut to it; a pop goes back.
          (call $is (call $push (f32.const 10) (f32.const 10) (f32.const 100) (f32.const 100))
                    (i32.const 0))
          (call $is (call $push (f32.const 50) (f32.const 50) (f32.const 100) (f32.const 100))
                    (i32.const 0))
          (call $is (call $pop) (i32.const 0))
          (call $is (call $pop) (i32.const 0))
          (call $is (call $pop) (i32.const -2))
          (call $is (call $layer (i32.const 1)) (i32.const 0))
          (call $is (call $layer (i32.const 3)) (i32.const -1))
          (call $is (call $screens (i32.const 5)) (i32.const 0))
          (call $is (call $screens (i32.const 8)) (i32.const -1))
          (call $is (call $part (i32.const 0) (i32.const 400)) (i32.const 1))
          (call $is (i32.trunc_f32_s (f32.load (i32.const 408))) (i32.const 3))
          (call $is (call $part (i32.const 1) (i32.const 400)) (i32.const 0))
          (call $is (call $part (i32.const 7) (i32.const 400)) (i32.const -1))
          ;; One key is one mark.
          (call $is (call $mark (i32.const 1) (f32.const 1) (f32.const 2) (f32.const 3)
                      (i32.const 255))
                    (i32.const 0))
          (call $is (call $mark (i32.const 1) (f32.const 4) (f32.const 2) (f32.const 3)
                      (i32.const 255))
                    (i32.const 0))
          (call $is (call $mark (i32.const 2) (f32.const 0) (f32.const 0) (f32.const 0)
                      (i32.const 255))
                    (i32.const 0))
          (call $is (call $unmark (i32.const 2)) (i32.const 0))
          (call $is (call $unmark (i32.const 2)) (i32.const -2))
          (call $is (call $shake (f32.const 8) (i32.const 30)) (i32.const 0))
          (call $is (call $shake (f32.const 101) (i32.const 30)) (i32.const -1))
          (call $is (call $fade (i32.const 255) (i32.const 2)) (i32.const 0))
          (call $is (call $fade (i32.const 255) (i32.const 601)) (i32.const -1))
          (call $shadows (i32.const 1))
          ;; The file is asked for once and is not read yet.
          (call $is (call $file (i32.const 16) (i32.const 16)) (i32.const 1))
          (call $is (call $file (i32.const 16) (i32.const 16)) (i32.const 1))
          (call $is (call $file_state (i32.const 1) (i32.const 500)) (i32.const 0))
          (call $is (call $start (i32.const 1) (i32.const 7)
                      (f32.const 1) (f32.const 2) (f32.const 3) (f32.const 0.5))
                    (i32.const -2))
          (call $is (call $movie (i32.const 64) (i32.const 3) (f32.const 1)) (i32.const 1))
          (if (i32.le_s (call $movie_texture (i32.const 1)) (i32.const 0)) (then unreachable))
          (call $is (call $movie_texture (i32.const 2)) (i32.const -4))))
        (if (i64.eq (call $tick) (i64.const 2)) (then
          ;; The file is read: elements 7 and 9.
          (call $is (call $file_state (i32.const 1) (i32.const 500)) (i32.const 1))
          (call $is (i32.load (i32.const 500)) (i32.const 2))
          (call $is (call $element (i32.const 1) (i32.const 1)) (i32.const 9))
          (call $is (call $element (i32.const 1) (i32.const 2)) (i32.const -1))
          (call $is (call $start (i32.const 1) (i32.const 7)
                      (f32.const 1) (f32.const 2) (f32.const 3) (f32.const 0.5))
                    (i32.const 1))
          (call $is (call $start (i32.const 1) (i32.const 8)
                      (f32.const 1) (f32.const 2) (f32.const 3) (f32.const 0))
                    (i32.const -4))
          ;; On enemy 5; no enemy 6; on the first member's bone 4.
          (call $is (call $start_on (i32.const 1) (i32.const 9) (i32.const 2) (i32.const 5)
                      (i32.const -1))
                    (i32.const 2))
          (call $is (call $start_on (i32.const 1) (i32.const 9) (i32.const 2) (i32.const 6)
                      (i32.const -1))
                    (i32.const -4))
          (call $is (call $start_on (i32.const 1) (i32.const 9) (i32.const 1) (i32.const 1)
                      (i32.const 4))
                    (i32.const 3))
          (call $is (call $colour (i32.const 1) (i32.const 0x80ffffff)) (i32.const 0))
          (call $is (call $stop (i32.const 2) (i32.const -1)) (i32.const 0))
          (call $is (call $colour (i32.const 9) (i32.const 0)) (i32.const -4))
          (call $is (call $alive (i32.const 2)) (i32.const 1))))
        (if (i64.eq (call $tick) (i64.const 12)) (then
          ;; The game says only effect 1 still runs; the voice is long over.
          (call $is (call $alive (i32.const 1)) (i32.const 1))
          (call $is (call $alive (i32.const 2)) (i32.const 0))
          (call $is (call $stop (i32.const 3) (i32.const 0)) (i32.const -4))
          (call $is (call $playing (i32.const 1)) (i32.const 0))))))"#;
    let groups = [Group::Hud, Group::Sound, Group::Camera, Group::Models];
    let mut rt = Runtime::start(vec![start("asks119", wat, spec(&groups, 18, 18))]);
    started(&mut rt);
    let voices = Arc::new(frame::SoraVoices {
        bank: 3,
        rows: vec![(8, [5, -1, -1, -1, -1])],
    });
    let snapshot = |tick: u64| {
        let mut hud_parts = [None; frame::hud_part::COUNT];
        hud_parts[frame::hud_part::GAUGE] = Some([1., 2., 3., 4.]);
        Arc::new(Snapshot {
            tick,
            screen: frame::screen::FIELD,
            field: frame::field::RUNNING,
            canvas: [0., 0., 1280., 720.],
            area: Some(Default::default()),
            player: Some(Default::default()),
            language: Arc::from("fr"),
            volumes: [10, 8, 6, 4],
            hud_parts,
            enemies: vec![frame::Enemy {
                id: 5,
                alive: true,
                hp: 10,
                ..Default::default()
            }],
            party: Some(Arc::new(frame::PartyView {
                members: vec![frame::PartyMember {
                    hp: 10,
                    ..Default::default()
                }],
                voices: vec![Some(voices.clone())],
                ..Default::default()
            })),
            effects: Arc::new(frame::EffectsView {
                files: if tick >= 2 {
                    vec![(0, 1, 1, Arc::new(vec![7, 9]))]
                } else {
                    Vec::new()
                },
                alive: if tick >= 3 { vec![(0, 1)] } else { Vec::new() },
            }),
            ..Default::default()
        })
    };
    let running = |rt: &Runtime| {
        assert!(
            matches!(rt.slots[0].status, Status::Running { .. }),
            "{:?}",
            rt.slots[0].status
        );
    };
    rt.tick(&snapshot(1));
    running(&rt);
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        let clips: Vec<_> = r
            .hud
            .iter()
            .filter_map(|d| match d {
                frame::HudDraw::Clip(c) => Some(*c),
                _ => None,
            })
            .collect();
        assert_eq!(
            clips,
            [
                Some([10., 10., 100., 100.]),
                Some([50., 50., 60., 60.]),
                Some([10., 10., 100., 100.]),
                None
            ]
        );
        assert!(r.hud.contains(&frame::HudDraw::Layer(1)));
        assert_eq!(r.hud_screens, 5);
        assert_eq!(r.markers.len(), 1, "one key is one mark");
        assert_eq!((r.markers[0].key, r.markers[0].at), (1, [4., 2., 3.]));
        assert_eq!(r.shake, Some((8., 30)));
        assert!(r.shadows);
        assert!(matches!(
            &r.effect_files[..],
            [frame::EffectFile { file: 1, source: frame::FileSource::Game(name) }]
                if name == "magic/FIRE_1.mag"
        ));
        assert!(matches!(
            &r.videos[..],
            [frame::VideoOp::Open { id: 1, source: frame::FileSource::Game(name), .. }]
                if name == "opn"
        ));
    }
    rt.tick(&snapshot(2));
    running(&rt);
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        // The cover, half-way in, under what the mod draws.
        assert!(matches!(
            r.hud.first(),
            Some(frame::HudDraw::Triangles { vertices, .. })
                if vertices.len() == 6 && vertices[0].rgba == 128
        ));
        assert_eq!(
            r.effect_ops,
            [
                frame::EffectOp::Start {
                    handle: 1,
                    file: 1,
                    element: 7,
                    anchor: frame::EffectAnchor::At([1., 2., 3.], 0.5),
                },
                frame::EffectOp::Start {
                    handle: 2,
                    file: 1,
                    element: 9,
                    anchor: frame::EffectAnchor::Enemy(5, -1),
                },
                frame::EffectOp::Start {
                    handle: 3,
                    file: 1,
                    element: 9,
                    anchor: frame::EffectAnchor::Member(1, 4),
                },
                frame::EffectOp::Colour(1, [128. / 255., 1., 1., 1.]),
                frame::EffectOp::Stop(2, -1),
            ]
        );
        assert_eq!(r.shake, None, "a shake is asked for once");
        assert_eq!(r.markers.len(), 1, "a mark stays");
    }
    for tick in 3..=12 {
        rt.tick(&snapshot(tick));
    }
    running(&rt);

    // A music file is decoded a little ahead, to its end.
    let ogg = include_bytes!("../../../modding/examples/api-tour/assets/sounds/tune.ogg");
    let mut music = crate::music_stream::MusicStream::open(Arc::new(ogg.to_vec()), 1., 0, false)
        .expect("an Ogg Vorbis file");
    let mut queue = std::collections::VecDeque::new();
    music.fill(&mut queue);
    assert_eq!(queue.len(), 2 * crate::music_stream::AHEAD);
    assert!(queue.iter().any(|v| v.abs() > 0.05), "it sounds");
    let mut frames = queue.len() / 2;
    while !music.over() {
        queue.clear();
        music.fill(&mut queue);
        frames += queue.len() / 2;
    }
    // Two seconds at the mixer's 48,000 a second.
    assert!((94_000..=98_000).contains(&frames), "{frames} frames");
    assert!(
        crate::music_stream::MusicStream::open(Arc::new(b"hello".to_vec()), 1., 0, false).is_err()
    );
}

/// Host API 1.17: the mission and the shops read, and the asks for a
/// mission, a shop, worlds, flags, chests, pieces, the workshop, EXP and
/// levels as the game gets them.
#[test]
fn the_asks_of_1_17_reach_the_game() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "mission_state" (func $mission (param i32 i32) (result i32)))
      (import "kh2" "mission_name" (func $name (param i32 i32) (result i32)))
      (import "kh2" "mission_start" (func $start (param i32 i32) (result i32)))
      (import "kh2" "mission_stop" (func $stop (result i32)))
      (import "kh2" "shop_count" (func $shops (result i32)))
      (import "kh2" "shop_signal" (func $signal (param i32) (result i32)))
      (import "kh2" "shop_goods" (func $goods (param i32 i32 i32) (result i32)))
      (import "kh2" "shop_open" (func $open (param i32) (result i32)))
      (import "kh2" "shop_stock" (func $stock (param i32 i32 i32) (result i32)))
      (import "kh2" "chest_bit" (func $bit (param i32) (result i32)))
      (import "kh2" "world_state" (func $world (param i32) (result i32)))
      (import "kh2" "world_state_set" (func $world_set (param i32 i32) (result i32)))
      (import "kh2" "menu_flag" (func $flag (param i32) (result i32)))
      (import "kh2" "menu_flag_set" (func $flag_set (param i32 i32) (result i32)))
      (import "kh2" "chest_opened" (func $chest (param i32) (result i32)))
      (import "kh2" "chest_opened_set" (func $chest_set (param i32 i32) (result i32)))
      (import "kh2" "puzzle_piece" (func $piece (param i32 i32) (result i32)))
      (import "kh2" "puzzle_piece_set" (func $piece_set (param i32 i32 i32) (result i32)))
      (import "kh2" "synthesis_state" (func $workshop (param i32 i32) (result i32)))
      (import "kh2" "synthesis_stock" (func $held (param i32) (result i32)))
      (import "kh2" "synthesis_stock_set" (func $held_set (param i32 i32) (result i32)))
      (import "kh2" "player_exp_add" (func $exp (param i32) (result i32)))
      (import "kh2" "form_level_set" (func $form (param i32 i32) (result i32)))
      (import "kh2" "summon_level_set" (func $summon (param i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 100) "TT07_MS101")
      (data (i32.const 120) "no name!")
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func (export "kh2_tick")
        (if (i64.eq (call $tick) (i64.const 1)) (then
          ;; No mission runs: one is asked for, once.
          (call $is (call $mission (i32.const 300) (i32.const 10)) (i32.const 10))
          (call $is (i32.load (i32.const 300)) (i32.const 0))
          (call $is (call $name (i32.const 400) (i32.const 32)) (i32.const 0))
          (call $is (call $stop) (i32.const -2))
          (call $is (call $start (i32.const 120) (i32.const 8)) (i32.const -1))
          (call $is (call $start (i32.const 100) (i32.const 10)) (i32.const 0))
          (call $is (call $start (i32.const 100) (i32.const 10)) (i32.const -3))
          ;; Shop 103 sells items 1 and 2; item 60 has no page in a shop.
          (call $is (call $shops) (i32.const 1))
          (call $is (call $signal (i32.const 0)) (i32.const 103))
          (call $is (call $signal (i32.const 1)) (i32.const -1))
          (call $is (call $goods (i32.const 103) (i32.const 300) (i32.const 8)) (i32.const 2))
          (call $is (i32.load (i32.const 304)) (i32.const 2))
          (call $is (call $goods (i32.const 9) (i32.const 300) (i32.const 8)) (i32.const -4))
          (call $is (call $open (i32.const 103)) (i32.const 0))
          (call $is (call $open (i32.const 9)) (i32.const -4))
          (call $is (call $stock (i32.const 103) (i32.const 50) (i32.const 1)) (i32.const 0))
          (call $is (call $stock (i32.const 103) (i32.const 1) (i32.const 2)) (i32.const 0))
          (call $is (call $stock (i32.const 103) (i32.const 60) (i32.const 1)) (i32.const -1))
          (call $is (call $stock (i32.const 103) (i32.const 77) (i32.const 1)) (i32.const -4))
          (call $is (call $stock (i32.const 9) (i32.const 1) (i32.const 1)) (i32.const -4))
          (call $is (call $stock (i32.const 103) (i32.const 1) (i32.const 3)) (i32.const -1))
          ;; The room's one chest keeps bit 7, which is set.
          (call $is (call $bit (i32.const 0)) (i32.const 7))
          (call $is (call $bit (i32.const 1)) (i32.const -1))
          (call $is (call $chest (i32.const 7)) (i32.const 1))
          (call $is (call $chest (i32.const 8)) (i32.const 0))
          (call $is (call $chest (i32.const 0)) (i32.const -1))
          (call $is (call $chest_set (i32.const 8) (i32.const 1)) (i32.const 0))
          (call $is (call $world (i32.const 2)) (i32.const 2))
          (call $is (call $world (i32.const 3)) (i32.const -1))
          (call $is (call $world_set (i32.const 1) (i32.const 2)) (i32.const 0))
          (call $is (call $world_set (i32.const 1) (i32.const 3)) (i32.const -1))
          (call $is (call $flag (i32.const 33)) (i32.const 1))
          (call $is (call $flag (i32.const 32)) (i32.const 0))
          (call $is (call $flag (i32.const 64)) (i32.const -1))
          (call $is (call $flag_set (i32.const 32) (i32.const 1)) (i32.const 0))
          (call $is (call $piece (i32.const 1) (i32.const 5)) (i32.const 1))
          (call $is (call $piece (i32.const 1) (i32.const 6)) (i32.const 0))
          (call $is (call $piece (i32.const 2) (i32.const 0)) (i32.const -1))
          (call $is (call $piece_set (i32.const 1) (i32.const 6) (i32.const 1)) (i32.const 0))
          (call $is (call $workshop (i32.const 300) (i32.const 4)) (i32.const 4))
          (call $is (i32.load (i32.const 300)) (i32.const 3))
          (call $is (i32.load (i32.const 308)) (i32.const 2))
          (call $is (call $held (i32.const 280)) (i32.const 12))
          (call $is (call $held (i32.const 1)) (i32.const -4))
          (call $is (call $held_set (i32.const 280) (i32.const 999)) (i32.const 0))
          (call $is (call $held_set (i32.const 280) (i32.const 1000)) (i32.const -1))
          (call $is (call $held_set (i32.const 1) (i32.const 5)) (i32.const -4))
          (call $is (call $exp (i32.const 500)) (i32.const 0))
          (call $is (call $exp (i32.const 0)) (i32.const -1))
          ;; Valor is at level 2 and Wisdom owned too (the cap is 4); Limit
          ;; is not owned. The summons are at level 3.
          (call $is (call $form (i32.const 1) (i32.const 4)) (i32.const 0))
          (call $is (call $form (i32.const 1) (i32.const 2)) (i32.const 0))
          (call $is (call $form (i32.const 1) (i32.const 1)) (i32.const -1))
          (call $is (call $form (i32.const 1) (i32.const 5)) (i32.const -3))
          (call $is (call $form (i32.const 3) (i32.const 2)) (i32.const -4))
          (call $is (call $form (i32.const 6) (i32.const 2)) (i32.const -1))
          (call $is (call $summon (i32.const 5)) (i32.const 0))
          (call $is (call $summon (i32.const 2)) (i32.const -1))
          (call $is (call $summon (i32.const 8)) (i32.const -1))))
        (if (i64.eq (call $tick) (i64.const 2)) (then
          ;; A mod's mission runs: read, no second one, and dropped.
          (call $is (call $mission (i32.const 300) (i32.const 10)) (i32.const 10))
          (call $is (i32.load (i32.const 300)) (i32.const 1))
          (call $is (i32.load (i32.const 308)) (i32.const 600))
          (call $is (i32.load (i32.const 312)) (i32.const 1))
          (call $is (i32.load (i32.const 316)) (i32.const 4))
          (call $is (i32.load (i32.const 320)) (i32.const -1))
          (call $is (call $name (i32.const 400) (i32.const 32)) (i32.const 10))
          (call $is (i32.load8_u (i32.const 409)) (i32.const 49))
          (call $is (call $start (i32.const 100) (i32.const 10)) (i32.const -2))
          (call $is (call $stop) (i32.const 0))))))"#;
    let groups = [Group::World, Group::Session, Group::Control, Group::Save];
    let mut rt = Runtime::start(vec![start("asks117", wat, spec(&groups, 17, 17))]);
    started(&mut rt);
    let item = |id: u16, kind: u8| frame::ItemName {
        id,
        kind,
        name: String::new(),
        icon: 0,
    };
    let save = frame::SaveView {
        stats: Some(Default::default()),
        forms: Some([
            (2, 0, true),
            (1, 0, true),
            (1, 0, false),
            (1, 0, false),
            (1, 0, false),
            (1, 0, true),
        ]),
        summon: Some((3, 0)),
        ..Default::default()
    };
    let progress = Arc::new(frame::ProgressView {
        worlds: vec![0, 1, 2],
        menu_flags: vec![0, 2],
        chests: vec![0x80, 0],
        pieces: [(1u8, 5u8)].into_iter().collect(),
        puzzles: 2,
        synthesis: Some(frame::Synthesis {
            level: 3,
            exp: 40,
            known: 2,
            made: 1,
            store: vec![(280, 12)],
        }),
    });
    let room = Arc::new(frame::Room {
        chests: vec![frame::RoomChest {
            object: 0x600,
            item: 1,
            state: 2,
            position: [0.; 3],
            yaw: 0.,
            bit: 7,
        }],
        ..Default::default()
    });
    let snapshot = |tick: u64, mission: Option<frame::MissionView>| {
        Arc::new(Snapshot {
            tick,
            field: frame::field::RUNNING,
            area: Some(Default::default()),
            save: Some(save.clone()),
            player: Some(Default::default()),
            item_names: Arc::new(vec![item(1, 0), item(2, 0), item(50, 15), item(60, 0x13)]),
            shops: Arc::new(vec![frame::Shop {
                signal: 103,
                goods: vec![1, 2],
            }]),
            progress: Some(progress.clone()),
            room: Some(room.clone()),
            mission: mission.map(Arc::new),
            ..Default::default()
        })
    };
    rt.tick(&snapshot(1, None));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        assert_eq!(r.mission.as_deref(), Some("TT07_MS101"));
        assert_eq!(r.shop_open, Some(103));
        assert_eq!(r.shop_stock, [(103, 50, true), (103, 1, false)]);
        assert_eq!(
            r.save,
            [
                frame::SaveOp::Chest(8, true),
                frame::SaveOp::World(1, 2),
                frame::SaveOp::MenuFlag(32, true),
                frame::SaveOp::Piece(1, 6, true),
                frame::SaveOp::SynthesisStock(280, 999),
                frame::SaveOp::Exp(500),
                frame::SaveOp::FormLevel(1, 4),
                frame::SaveOp::SummonLevel(5),
            ]
        );
    }
    let mission = frame::MissionView {
        state: 1,
        id: 0,
        name: "TT07_MS101".into(),
        by_mod: Some(0),
        timer: Some((600, true)),
        counts: [Some(4), None, None],
        ..Default::default()
    };
    rt.tick(&snapshot(2, Some(mission)));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let (_, r) = rt.requests().next().expect("the mod's requests");
    assert!(r.mission.is_none() && r.shop_open.is_none() && r.mission_stop);
    assert_eq!(r.shop_stock.len(), 2, "a shop's changes hold");
}

/// Host API 1.16: Sora's commands, what he wears, damage rates, hits kept
/// off, his speed and abilities, the field's speed and the mod's menu rows
/// reach the game as asks while he can take them, and are refused when he
/// cannot or when the save has not got what they name.
#[test]
fn the_asks_of_1_16_reach_the_game() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "player_attack" (func $attack (param i32) (result i32)))
      (import "kh2" "player_cast" (func $cast (param i32 i32) (result i32)))
      (import "kh2" "player_use_item" (func $item (param i32) (result i32)))
      (import "kh2" "drive_change" (func $drive (param i32) (result i32)))
      (import "kh2" "deck_command_count" (func $count (result i32)))
      (import "kh2" "deck_command_get" (func $get (param i32 i32) (result i32)))
      (import "kh2" "deck_command" (func $deck (param i32) (result i32)))
      (import "kh2" "reaction_take" (func $take (result i32)))
      (import "kh2" "equip" (func $equip (param i32 i32 i32) (result i32)))
      (import "kh2" "damage_scale" (func $scale (param i32 i32) (result i32)))
      (import "kh2" "player_invulnerable" (func $safe (param i32) (result i32)))
      (import "kh2" "enemy_invulnerable" (func $shield (param i32 i32) (result i32)))
      (import "kh2" "player_tune" (func $tune (param i32 i32) (result i32)))
      (import "kh2" "ability_grant" (func $grant (param i32 i32) (result i32)))
      (import "kh2" "field_speed" (func $speed (param i32 i32) (result i32)))
      (import "kh2" "deck_rows" (func $rows (param i32 i32 i32) (result i32)))
      (import "kh2" "deck_attack" (func $label (param i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 100) "One\nTwo")
      (data (i32.const 120) "1\n2\n3\n4\n5")
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func (export "kh2_tick")
        (if (i64.eq (call $tick) (i64.const 1)) (then
          (call $is (call $attack (i32.const 21)) (i32.const 0))
          (call $is (call $cast (i32.const 0) (i32.const 0)) (i32.const 0))
          (call $is (call $cast (i32.const 1) (i32.const 0)) (i32.const -4))
          (call $is (call $cast (i32.const 6) (i32.const 0)) (i32.const -1))
          (call $is (call $item (i32.const 1)) (i32.const 0))
          (call $is (call $item (i32.const 2)) (i32.const -4))
          (call $is (call $drive (i32.const 1)) (i32.const 0))
          (call $is (call $drive (i32.const 6)) (i32.const -1))
          (call $is (call $count) (i32.const 2))
          (call $is (call $get (i32.const 1) (i32.const 300)) (i32.const 1))
          (call $is (i32.load (i32.const 300)) (i32.const 700))
          (call $is (i32.load (i32.const 304)) (i32.const 2))
          (call $is (i32.load (i32.const 308)) (i32.const 0))
          (call $is (call $get (i32.const 2) (i32.const 300)) (i32.const 0))
          (call $is (call $deck (i32.const 600)) (i32.const 0))
          (call $is (call $deck (i32.const 700)) (i32.const -2))
          (call $is (call $deck (i32.const 9)) (i32.const -4))
          (call $is (call $take) (i32.const 31))
          ;; Item 50 is an accessory in stock, 41 the Keyblade he holds,
          ;; 51 an accessory he has none of, 1 no accessory at all.
          (call $is (call $equip (i32.const 2) (i32.const 0) (i32.const 50)) (i32.const 0))
          (call $is (call $equip (i32.const 0) (i32.const 0) (i32.const 41)) (i32.const 0))
          (call $is (call $equip (i32.const 2) (i32.const 0) (i32.const 51)) (i32.const -4))
          (call $is (call $equip (i32.const 2) (i32.const 0) (i32.const 1)) (i32.const -1))
          (call $is (call $equip (i32.const 2) (i32.const 4) (i32.const 0)) (i32.const -1))
          (call $is (call $equip (i32.const 0) (i32.const 0) (i32.const 0)) (i32.const -1))
          (call $is (call $scale (i32.const 0) (i32.const 50)) (i32.const 0))
          (call $is (call $scale (i32.const 3) (i32.const 50)) (i32.const -1))
          (call $is (call $scale (i32.const 2) (i32.const 1001)) (i32.const -1))
          (call $is (call $safe (i32.const 30)) (i32.const 0))
          (call $is (call $safe (i32.const 90)) (i32.const 0))
          (call $is (call $safe (i32.const 601)) (i32.const -1))
          (call $is (call $shield (i32.const 7) (i32.const 60)) (i32.const 0))
          (call $is (call $shield (i32.const 8) (i32.const 60)) (i32.const -4))
          (call $is (call $tune (i32.const 0) (i32.const 150)) (i32.const 0))
          (call $is (call $tune (i32.const 1) (i32.const 9)) (i32.const -1))
          (call $is (call $grant (i32.const 94) (i32.const 1)) (i32.const 0))
          (call $is (call $grant (i32.const 94) (i32.const 1)) (i32.const 0))
          (call $is (call $grant (i32.const 95) (i32.const 0)) (i32.const -2))
          (call $is (call $speed (i32.const 50) (i32.const 60)) (i32.const 0))
          (call $is (call $speed (i32.const 5) (i32.const 60)) (i32.const -1))
          (call $is (call $speed (i32.const 0) (i32.const 61)) (i32.const -1))
          (call $is (call $rows (i32.const 1) (i32.const 100) (i32.const 7)) (i32.const 0))
          (call $is (call $rows (i32.const 2) (i32.const 120) (i32.const 9)) (i32.const -3))
          (call $is (call $rows (i32.const 0) (i32.const 100) (i32.const 3)) (i32.const -1))
          (call $is (call $label (i32.const 100) (i32.const 3)) (i32.const 0))))
        (if (i64.eq (call $tick) (i64.const 2)) (then
          ;; Sora takes no command now; what is held stays held.
          (call $is (call $attack (i32.const 21)) (i32.const -2))
          (call $is (call $cast (i32.const 0) (i32.const 0)) (i32.const -2))
          (call $is (call $drive (i32.const 0)) (i32.const -2))
          (call $is (call $take) (i32.const -2))
          (call $is (call $tune (i32.const 0) (i32.const 100)) (i32.const 0))
          (call $is (call $grant (i32.const 94) (i32.const 0)) (i32.const 0))
          (call $is (call $label (i32.const 0) (i32.const 0)) (i32.const 0))))))"#;
    let groups = [Group::Control, Group::Attack, Group::Save];
    let mut rt = Runtime::start(vec![start("asks116", wat, spec(&groups, 16, 16))]);
    started(&mut rt);
    let item = |id: u16, kind: u8| frame::ItemName {
        id,
        kind,
        name: String::new(),
        icon: 0,
    };
    let save = frame::SaveView {
        magic: Some([3, 0, 0, 0, 0, 0]),
        equipment: Arc::new([vec![41], vec![0], vec![0, 0], vec![1, 0]]),
        items: Arc::new([(50u16, 1u8)].into_iter().collect()),
        ..Default::default()
    };
    let snapshot = |tick: u64, can: u32| {
        Arc::new(Snapshot {
            tick,
            field: frame::field::RUNNING,
            can,
            save: Some(save.clone()),
            player: Some(Default::default()),
            item_names: Arc::new(vec![item(1, 0), item(41, 2), item(50, 15), item(51, 15)]),
            enemies: vec![frame::Enemy {
                id: 7,
                alive: true,
                ..Default::default()
            }],
            reaction: (can != 0).then_some(31),
            deck: Arc::new(vec![
                frame::DeckCommand {
                    command: 600,
                    kind: 1,
                    usable: true,
                    cost: 3,
                },
                frame::DeckCommand {
                    command: 700,
                    kind: 2,
                    usable: false,
                    cost: 0,
                },
            ]),
            ..Default::default()
        })
    };
    rt.tick(&snapshot(1, u32::MAX));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        assert_eq!(
            r.acts,
            frame::Acts {
                attack: Some(21),
                cast: Some((0, 0)),
                item: Some(1),
                drive: Some(1),
                deck: Some(600),
                reaction: true,
            }
        );
        assert_eq!(r.save, [frame::SaveOp::Equip(2, 0, 50)]);
        assert_eq!(r.damage, [Some(50), None, None]);
        assert_eq!(r.invulnerable, 90, "the longest asked");
        assert_eq!(r.enemy_invulnerable, [(7, 60)]);
        assert_eq!(r.tune, [150, 0, 0]);
        assert_eq!(r.grants, [94], "an ability is held once");
        assert_eq!(r.speed, Some((50, 60)));
        assert_eq!(r.deck_rows[0], ["One", "Two"]);
        assert!(r.deck_rows[1].is_empty());
        assert_eq!(r.deck_attack.as_deref(), Some("One"));
    }
    rt.tick(&snapshot(2, 0));
    assert!(
        matches!(rt.slots[0].status, Status::Running { .. }),
        "{:?}",
        rt.slots[0].status
    );
    let (_, r) = rt.requests().next().expect("the mod's requests");
    assert!(!r.acts.any(), "a command lasts one tick: {:?}", r.acts);
    assert_eq!(r.damage, [Some(50), None, None], "a rate holds");
    assert_eq!((r.tune, r.grants.len()), ([0, 0, 0], 0));
    assert!(r.speed.is_none() && r.deck_attack.is_none());
    assert_eq!(r.deck_rows[0].len(), 2, "rows hold until changed");
}

/// Host API 1.20: the game's actions and sticks, the clock, a binding's
/// two rows on the "Controls" page (what the player set there is what
/// the binding reads), and the camp entry, page and its close.
#[test]
fn the_asks_of_1_20_reach_the_game() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "action_state" (func $actions (param i32) (result i32)))
      (import "kh2" "action_sticks" (func $sticks (param i32) (result i32)))
      (import "kh2" "clock_now" (func $clock (param i32) (result i32)))
      (import "kh2" "bind" (func $bind (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "binding_inputs" (func $inputs (param i32 i32) (result i32)))
      (import "kh2" "binding_down" (func $down (param i32) (result i32)))
      (import "kh2" "camp_entry" (func $entry (param i32 i32 i32 i32) (result i32)))
      (import "kh2" "camp_page_state" (func $page (result i32)))
      (import "kh2" "camp_page_close" (func $close (result i32)))
      (import "kh2" "other_body" (func $body (param i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 16) "Ride")
      (data (i32.const 32) "Arena")
      (data (i32.const 48) "Fight again.")
      (func $is (param i32 i32) (if (i32.ne (local.get 0) (local.get 1)) (then unreachable)))
      (func (export "kh2_tick")
        (if (i64.eq (call $tick) (i64.const 1)) (then
          (call $is (call $actions (i32.const 300)) (i32.const 1))
          (call $is (i32.load (i32.const 300)) (i32.const 3))
          (call $is (i32.load (i32.const 304)) (i32.const 2))
          (call $is (i32.load (i32.const 308)) (i32.const 4))
          (call $is (call $sticks (i32.const 320)) (i32.const 1))
          (if (f32.ne (f32.load (i32.const 324)) (f32.const 1)) (then unreachable))
          ;; The clock: its offset is known, 90 minutes.
          (call $is (call $clock (i32.const 340)) (i32.const 1))
          (if (i64.ne (i64.load (i32.const 340)) (i64.const 1700000000123)) (then unreachable))
          (call $is (i32.load (i32.const 348)) (i32.const 90))
          ;; Ride on J (key 10) and pad button 3: two rows, as coded.
          (call $is (call $bind (i32.const 16) (i32.const 4) (i32.const 10) (i32.const 3))
                    (i32.const 0))
          (call $is (call $inputs (i32.const 0) (i32.const 360)) (i32.const 1))
          (call $is (i32.load (i32.const 360)) (i32.const 10))
          (call $is (i32.load (i32.const 364)) (i32.const 103))
          (call $is (call $inputs (i32.const 1) (i32.const 360)) (i32.const -1))
          (call $is (call $entry (i32.const 32) (i32.const 5) (i32.const 48) (i32.const 12))
                    (i32.const 0))
          (call $is (call $page) (i32.const 0))
          (call $is (call $close) (i32.const -2))
          (call $is (call $body (i32.const 0) (i32.const 0)) (i32.const -1))
          (call $is (call $body (i32.const 2) (i32.const 0)) (i32.const 0))))
        (if (i64.eq (call $tick) (i64.const 2)) (then
          ;; The player set the first row to K (key 11), which is held.
          (call $is (call $inputs (i32.const 0) (i32.const 360)) (i32.const 1))
          (call $is (i32.load (i32.const 360)) (i32.const 11))
          (call $is (call $down (i32.const 0)) (i32.const 1))
          (call $is (call $page) (i32.const 1))
          (call $is (call $close) (i32.const 0))))))"#;
    let groups = [Group::Input, Group::Hud, Group::Players];
    let mut rt = Runtime::start(vec![start("asks120", wat, spec(&groups, 18, 18))]);
    started(&mut rt);
    let snapshot = |tick: u64, keys: u128, camp_page: Option<usize>| {
        Arc::new(Snapshot {
            tick,
            screen: frame::screen::FIELD,
            keys: frame::Keys {
                down: keys,
                ..Default::default()
            },
            actions: frame::Actions {
                held: frame::action::CONFIRM | frame::action::CANCEL,
                pressed: frame::action::CANCEL,
                released: frame::action::GUARD,
                sticks: [0., 1., 0., 0.],
            },
            clock: frame::Clock {
                unix_ms: 1_700_000_000_123,
                offset_minutes: Some(90),
            },
            camp_page,
            ..Default::default()
        })
    };
    let running = |rt: &Runtime| {
        assert!(
            matches!(rt.slots[0].status, Status::Running { .. }),
            "{:?}",
            rt.slots[0].status
        );
    };
    rt.tick(&snapshot(1, 0, None));
    running(&rt);
    {
        let (_, r) = rt.requests().next().expect("the mod's requests");
        assert_eq!(
            r.camp_entry,
            Some(("Arena".to_owned(), "Fight again.".to_owned()))
        );
        assert!(!r.camp_close);
    }
    // The page the game made for the binding, and the player's change.
    {
        let mut v = rt.slots[0].settings.lock().expect("the mod's settings");
        let page = v.pages.len() - 1;
        assert_eq!(v.pages[page].id, crate::settings::BIND_PAGE);
        assert_eq!(v.pages[page].title, "Controls");
        let titles: Vec<_> = v.pages[page].options.iter().map(|o| &*o.title).collect();
        assert_eq!(titles, ["Ride", "or"]);
        assert_eq!(v.get("~controls.ride.a"), Some(10));
        assert!(v.set(page, 0, 11));
    }
    rt.tick(&snapshot(2, 1 << 11, Some(0)));
    running(&rt);
    let (_, r) = rt.requests().next().expect("the mod's requests");
    assert!(r.camp_close);
    assert!(r.camp_entry.is_some(), "the entry holds");
    assert!(players::body_hidden(2) && !players::body_hidden(1));
    players::set_body_hidden(2, false);
}

/// Host API 1.21: a fallen Sora of a party waits, until said otherwise.
#[test]
fn a_fallen_sora_waits_while_a_mod_says_so() {
    let wat = r#"(module
      (import "kh2" "tick_count" (func $tick (result i64)))
      (import "kh2" "players_fall_waits" (func $waits (param i32) (result i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (if (i32.ne (call $waits (i64.eq (call $tick) (i64.const 1))) (i32.const 0))
          (then unreachable))))"#;
    let mut rt = Runtime::start(vec![start("asks121", wat, spec(&[Group::Players], 18, 18))]);
    started(&mut rt);
    for (tick, waits) in [(1, true), (2, false)] {
        rt.tick(&Arc::new(Snapshot {
            tick,
            ..Default::default()
        }));
        assert!(
            matches!(rt.slots[0].status, Status::Running { .. }),
            "{:?}",
            rt.slots[0].status
        );
        assert_eq!(players::fall_waits(), waits, "tick {tick}");
    }
}

/// The C header (modding/c/kh2mod.h, written by tools/modding_c_header.py
/// from the SDK's sys.rs) declares the host's functions, each once, and
/// says the host's API version: run the script again when this fails.
#[test]
fn c_header_matches_host_api() {
    let header = include_str!("../../../modding/c/kh2mod.h");
    let mut declared: Vec<&str> = header
        .split("import_name(\"")
        .skip(1)
        .filter_map(|s| s.split('"').next())
        .collect();
    declared.sort_unstable();
    let mut host: Vec<&str> = FUNCTIONS.iter().map(|(n, _)| *n).collect();
    host.sort_unstable();
    assert_eq!(
        declared, host,
        "modding/c/kh2mod.h and api::FUNCTIONS (run tools/modding_c_header.py)"
    );
    assert_eq!(
        header.matches("import_module(\"kh2\")").count(),
        host.len(),
        "every declaration of modding/c/kh2mod.h imports from \"kh2\""
    );
    for line in [
        format!("#define KH2_API_MAJOR {}", HOST_API.major),
        format!("#define KH2_API_MINOR {}", HOST_API.minor),
    ] {
        assert!(header.contains(&line), "modding/c/kh2mod.h has `{line}`");
    }
}

/// Host API 1.22 `steam_state` and `steam_name`: a build without Steam, a
/// game started while it was closed, and one with the player's name.
#[test]
fn a_mod_sees_the_player_s_steam() {
    let wat = r#"(module
      (import "kh2" "steam_state" (func $state (result i32)))
      (import "kh2" "steam_name" (func $name (param i32 i32) (result i32)))
      (import "kh2" "player_set_hp" (func $hp (param i32)))
      (import "kh2" "player_set_mp" (func $mp (param i32)))
      (memory (export "memory") 1)
      (func (export "kh2_tick")
        (call $hp (i32.add (i32.const 100) (call $state)))
        ;; Three of the name's bytes fit.
        (call $mp (i32.add (i32.const 100) (call $name (i32.const 0) (i32.const 3))))
        (if (i32.load8_u (i32.const 3)) (then unreachable))))"#;
    let groups = spec(&[Group::Online, Group::Control], 16, 16);
    let mut rt = Runtime::start(vec![
        start("steam", wat, groups),
        start("no-permission", wat, spec(&[Group::Control], 16, 16)),
    ]);
    started(&mut rt);
    match &rt.slots[1].status {
        Status::Off(why) => assert!(why.contains("\"online\" group"), "{why}"),
        s => panic!("the mod without the permission must be off: {s:?}"),
    }
    let name = "Sora R".to_owned();
    for (steam, state, length) in [
        (online::Steam::NotBuilt, ERR_MISSING, ERR_NONE),
        (online::Steam::Off, 0, ERR_NONE),
        (online::Steam::On { name }, 1, 6),
    ] {
        online::set_steam(steam);
        rt.tick(&Arc::new(Snapshot::default()));
        let (_, r) = rt.requests().next().expect("running");
        assert_eq!((r.hp, r.mp), (Some(100 + state), Some(100 + length)));
    }
    online::set_steam(online::Steam::NotBuilt);
}
