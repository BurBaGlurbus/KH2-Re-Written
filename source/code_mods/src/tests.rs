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
