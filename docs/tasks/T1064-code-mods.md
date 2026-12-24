# T1064 — Code mods: sandboxed WebAssembly in a .kh2mod

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba: "this third way that we are doing is for
more experience modders to make extensive changes ... i want extensive documentation on
it and modders and point an ai to it and they can begin building mods. but the
requirement is that all mods made must be open source and NEVER paid for." Change the
same day: "dont make it so the mod wont load. just add it as a rule in documentation".

Gate: none (a rewrite addition; the original has no mods). No gameplay gate moves.
Prerequisites: the mods system (T729–T752). Build: local `main`, Rust 1.99.0, release.
Source: the selected Steam KH2FM install, validated at each game run; only read.
Scratch work (Skate 3 export, benchmarks, prepared Skate 3 data) in
`%SystemDrive%\kh2-codemods-scratch\`, outside the checkout and any synced folder; the owner's Skate 3 ISO
was only read.

Design: [docs/modding/code-mods-design.md](../modding/code-mods-design.md).

## Stage 1 — design

`docs/modding/code-mods-design.md`: mod.json fields (`code`, `api`, `license`,
`source`, `permissions`, `needs`, `limits`), permission groups, limits, life cycle,
tick order, coordinates, what v1 leaves out, and the runtime choice with numbers.

## Stage 2 — feasibility: Skate 3 under WebAssembly

Exported from `2ba200ee^` (the commit before Skate 3's removal): `skate-sim`,
`skate-disc` (GPL-3.0-only, SK8-ENGINE/skate-3-rust-engine `2e16697`) and the
rewrite's own `skate_source` disc reader, into `%SystemDrive%\kh2-codemods-scratch\skate\`.

- `skate-sim` (Bevy 0.19.1, default features off) compiles for `wasm32-unknown-unknown`
  and `wasm32-wasip1` with no source change. Two C dependencies need a C compiler for
  wasm: `zstd-sys` (from `skate-data`) and `blake3`; the Android NDK's clang
  (r28c, which has the WebAssembly target) builds both
  (`CC_wasm32_unknown_unknown=<ndk>\clang.exe`, `AR_...=llvm-ar.exe`). PASS.
- Riding data prepared natively from the owner's ISO with `skate-disc` (4.2 s, 164 MB).
- A WASI reactor (`skate-wasm`) wraps `Sim::load_with` on a 100 m host floor and one
  `Sim::tick` + `pose()` per call, with the pad pushing and steering. Run by a host
  harness (`runner`) with each runtime, the prepared folder preopened read-only:

| Runtime | Mean / tick | p50 | p99 | max | Load |
| --- | --- | --- | --- | --- | --- |
| native | 1.196 ms | 1.137 | 1.842 | 3.848 | 0.50 s |
| Wasmtime 50.0.0 | 2.161 ms | 2.109 | 2.905 | 5.756 | 1.19 s |
| Wasmtime, epoch interruption | 2.53–2.75 ms | 2.49–2.64 | 3.58–4.18 | 6.5–7.4 | 1.5–1.7 s |
| Wasmtime, fuel | 3.968 ms | 3.640 | 11.62 | 32.3 | 1.96 s |
| wasmi 2.0.3 | 24.70 ms (600 ticks) | 22.93 | 55.35 | 103.1 | 5.27 s |

  Every run ended at the same skater position (z 53.00971 after 1200 ticks; 75.54 after
  600 for wasmi's shorter run). Fuel per tick: p50 19.2 M, p99 28.5 M, max 62.8 M.
  Instance memory 75 MiB. PASS: Skate 3 fits a 16.7 ms frame under Wasmtime (about
  2.5 ms with the time limit); it does not under wasmi.
- The Wasmtime harness builds and links for `aarch64-linux-android` (NDK r28c,
  API 26): PASS (compile and link). Run on a phone: NOT RUN.
- What blocks a straight port into a code mod: `skate-sim` and its git dependencies read
  their prepared files with `std::fs` (about 43 call sites). A code mod has no file
  system, so the port reads through the mod cache instead (stage 7).

## Stage 3 and 4 — the runtime and host API v1 (94f66c7f)

- `source/code_mods` (no engine in it): Wasmtime 50.0.3 (Cranelift, default features
  off), one engine and a watchdog thread that advances the epoch by the milliseconds
  passed; per-call deadline in epochs (`tick_ms`, `init_s`, 100 ms for `kh2_stop`);
  `StoreLimits` memory cap with `trap_on_grow_failure`; one memory, one instance. A
  module's imports are checked before it is instantiated: only module `kh2`, only
  functions of host API v1, only groups its `permissions` list. Any trap or deadline
  turns that mod off with the reason (`Status::Off`); nothing else is called on it.
  No WASI: a mod has no file system, network, process or clock beyond the API.
- Host API v1: 76 functions in 11 groups (`api.rs` `FUNCTIONS`), snapshot in
  (`frame::Snapshot`), requests out (`frame::Requests`); cache folder with a size cap
  and plain-path names (`cache.rs`); collision triangles with a 2 m grid ray cast
  (`collision.rs`).
- In the game: `mods::code` reads `mod.json`'s code fields and starts every enabled
  code mod with the data mods (`apply_at_start`), compiling and running `kh2_init` on
  worker threads; `test_room::mod_hooks` makes the snapshot after the pad is read,
  ticks the mods, merges their requests (locks, blocks and hiding add up; a later mod's
  camera, pose and position win), clears blocked presses, and applies position and
  facing after Sora's move (`RoomSet::SoraMove`), the camera before the frame's draw,
  the pose over Sora's GPU `SkinPose`, and the mods' HUD as its own meshes on the 2D
  layer above everything but hidden while a menu is up (text through the launcher's
  painter, its glyph quads taken back and drawn in the mod's order). `room_simulate`
  honours the lock and blocks; `room_hud` hides the game's HUD. Sounds: mod clips in
  the mixer (keys `0xC0DE_xxxx`), streams mixed through `Mixer::set_stream` while
  nothing else holds it.
- Mods screen: a code mod's license and source (shown as written; never required, by
  the owner's change of 13:49Z), the groups it may use in words, raised limits, its
  needs and status; Right opens the system file picker for the next need (Windows),
  saved in `mods.json` `needs`.

## Stage 5 and 6 — terms, SDK, template, examples, docs

- `docs/modding/MOD-TERMS.md`, marked a draft for the owner; the same terms at the top
  of `modding/sdk/README.md`, the template's README and `lib.rs`, and the publishing
  page. No code checks or refuses `license` / `source` (owner, 13:49Z).
- `modding/`: its own WebAssembly workspace (Rust 1.99.0, `wasm32-unknown-unknown`):
  `sdk` (crate `kh2mod`: `Mod` trait, `export_mod!`, safe wrappers of all 75
  functions, panic messages to the log), `template/code-mod`, `examples/hud-counter`,
  `examples/stamina`, `pack.ps1` / `pack.sh` (build, `.kh2mod`, optional install as a
  folder mod).
- Docs: `README.md` (start here: the three ways to mod), `tutorial.md`,
  `api-reference.md`, `cookbook.md`, `testing.md`, `publishing.md`, `mod.schema.json`,
  and `FOR-AI.md` (the whole manual, the SDK source, template and examples in one file,
  written by `tools/modding_manual.py`). `docs/mods.md`'s safety section now says what
  a code mod can and cannot do.

## Stage 7 — Skate 3 as a code mod

Built in `..\KH2RW-Skate3-Mod` (beside the checkout, GPL-3.0-only, not in this
repository; since 2026-11-27 its own private repository `BurBaGlurbus/KH2RW-Skate3-Mod`,
first commit 8c46eb0, built against this checkout's `modding/sdk` by path, the upstream
test fixture left out): the stage 2 copies of `skate-sim`, `skate-disc`, `skate_source`, the five
upstream engine crates vendored from `2e16697`, and the mod `ride` (crate
`skate3-ride`). Changes to the carried code: every file read the riding needs goes
through a small `skate-vfs` crate that the mod points at its cache (22 call sites in
skate-sim and skate-data); skate-disc prepares straight into the cache (no staging
folder; the marker written last).

- Preparation: in `kh2_init`, from the player's ISO through `needs` (`skate3`, read by
  offset and length through the rewrite's own xdvdfs reader), into the mod cache
  (`limits.init_s` 300, `cache_mb` 1024, `memory_mb` 1024).
- Riding: J (or L3) asks for one long tick (`tick_budget`, added to host API v1 for
  this: 5 s at most, every 60 ticks at most) and builds `Sim` on the room's collision
  (`world::triangles`, units / 100) at Sora's place and facing; then each tick steps it
  with the keyboard and pad as an Xbox pad, locks Sora's control, sets his position and
  yaw from the rider's root, retargets the rider's pose onto him (the rewrite's removed
  `skate_rig.rs`, the rider's pitch and roll folded into the bones) and puts Skate 3's
  gameplay camera in place. J again, an area change or a load gets off.
- Two runtime changes it needed, both general: the cache allows 16 path parts (was 8),
  and wasm-bindgen's placeholder imports (Bevy links wasm-bindgen on wasm32) are given
  trap-on-call functions instead of refusing the module.
- Sound: none. The old version converted Skate 3's EA-XMA audio by running vgmstream; a
  code mod cannot start programs and no Rust decoder for it was available, so the ride is
  silent (the host API's stream would carry it once decoded). No board model (v1 cannot
  draw models) and no score HUD.
- Built `skate3_ride.wasm` 5.3 MB; `out\skate3-ride.kh2mod` 1.7 MB.

## Checks

- `cargo test -p code_mods --locked` (the two tests that cover the runtime:
  `api_reads_snapshot_and_records_requests`, `faults_turn_only_that_mod_off` — an
  endless loop, `unreachable`, memory past a 2 MiB cap and a bad pointer each turn only
  that mod off; a module importing a group it does not list is refused): PASS.
- `cargo fmt --all --check`, `cargo clippy -p code_mods -p main --all-targets --locked
  -- -D warnings`: PASS. Full test suite: NOT RUN (owner's standing rule).
- Release `KH2RW.exe`, test-room arena runs with `KH2RW_MODS_DIR` and a test-only probe
  mod (scratch, not committed) beside the two examples, captures and the probe's log:
  - all three mods start and run; the probe's `init` wrote and read its cache, saw an
    unchosen need as Missing and a `../` name refused: PASS.
  - the snapshot: position, yaw, per-tick velocity (2.0 up while lifted), grounded, HP,
    MP, level, action names (Idle, Run, Jump, Fall, Land, Attack(21), AirAttack(30),
    Cast(n)), 228 bones, the arena's 2040 collision triangles and a ray finding the
    floor (y ≈ 0, normal +Y), the arena Shadow's HP and hits (`HitDealt`,
    `EnemyDefeated`), camera position and FOV, canvas: PASS.
  - requests seen in captures: own camera (top-down), Sora held and lifted with the
    game's HUD hidden, a pose (every bone turned 90° — Sora drawn lying), a texture,
    vertex-coloured triangle, text, the counter and stamina bar draining on attacks:
    PASS.
  - Attack blocked from tick 380 to 460: the autoplay's attack at tick 401 (taken in the
    run without the block) did not start: PASS.
  - a probe build importing all 76 functions with the SDK's declarations links and
    runs (signatures match): PASS.
  - sound: a clip and a streamed tone were sent to the mixer; heard: NOT RUN (no
    listening check).
- Title run, Mods screen captured with three code mods: entries, "Code mod", license,
  source, permissions in words, a need with "press Right to choose it", status: PASS.
  The Right picker itself (a system dialog): NOT RUN.
- Linux and Android builds of the game with the runtime: NOT RUN (the stage 2 harness
  with Wasmtime linked for aarch64-linux-android).
- Packed `.kh2mod` code mods (the two examples from `pack.ps1`) load and run: PASS.
- Skate 3 code mod, test-room arena with the owner's ISO chosen in `mods.json` and the
  mod's test hook (get on at tick 200, push): first start prepared 160 MB into the cache
  inside the sandbox; the ride started (one tick of 936 ms); Sora pushed from z 231 to
  4457 in 6 s, met the arena's far wall and rolled back, state `PhysicsGround`
  throughout; captures show Skate 3's camera behind him and the rider's stance on Sora:
  PASS. 1102 ticks, 3.63 ms a tick on average with the start (about 2.8 ms without),
  inside the 20 ms limit. Second start: "already prepared": PASS. Real keyboard and pad
  riding, tricks, J to get off, area change: NOT RUN (unattended run only).
- Every documented function against the code: `FUNCTIONS` (76) = linked = the SDK's
  `sys.rs` = named in `api-reference.md`, by script: PASS.

## Uncertainty

- The time limit is wall-clock time, so a slow PC gives a mod less work per tick; the
  watchdog's 1 ms steps rest on the OS sleep's resolution.
- Wasmtime on Android and Linux inside the game: compiled for the Android target only in
  the stage 2 harness, never run on a device.
- `MOD-TERMS.md` is a draft until the owner approves it.

## Verdict

PASS for stages 1–6 as checked above; stage 7 PASS for unattended riding, with no sound,
no board model and no score HUD (named in its README). Interactive play: NOT RUN.

## Next

Owner: try the Skate 3 mod and the examples by hand, read and approve `MOD-TERMS.md`.
Later API versions: drawing models (the board), the game's own sound effects, enemy
damage, rebinding keys.
