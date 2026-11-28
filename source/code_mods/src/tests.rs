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
