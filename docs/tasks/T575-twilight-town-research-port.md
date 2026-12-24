# T575 — Twilight Town research port: map-effect occluders, camera planes, BOB shading, townspeople moves, area waves

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project thread ("make a lot of threads and work on big jobs for the
rewrite focusing on 1:1 recreations"), briefed by the coordinator to port the Twilight Town research traces not yet in
the rewrite. Gate: development of the field areas (P16/P21/P24 work); no final gate is inferred. Prerequisites: T097
(Twilight Town areas), T106, T269–T273 (area enemies), T291 (glow), T326 (townspeople motion), T364–T368 / T423–T426
(story signals). Build identity: local `main` after `39294601`, package 0.1.2. Source: the selected Steam KH2FM build
(Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): the earlier specs in
`%LOCALAPPDATA%\KH2FinalRewrite\research\playable-room-20261008\tt-world-01\` (`draw-01`, `draw-02`, `draw-03`,
`pax-01`, `look-02`, `npc-01`, `rtn-02`, `area-01`, `exit-01`, `collide-01`) and this task's decompiles in
`research\tt-port-20261111\g\` (plain Ghidra 12.1.4 headless, read-only project copy `ghidra-kh2-tp1`, no MCP):
`d1` (FUN_1404b1600, FUN_1402c2020), `d2` (projection helpers), `d3` (FUN_140157bb0, FUN_14019dc50), `d4`
(FUN_1403fdce0, FUN_1403fdf00, FUN_1403fdf60, FUN_1403fed40, FUN_1403ff550), `d5` (FUN_1403ffd90, FUN_1403ffe40,
FUN_1403fffb0), `dd1.txt` (plane and sky-scale constants), `dis1.txt` (FUN_1403fed40 disassembly). Runs:
`%USERPROFILE%\kh2-ttport-out\`.

## Survey: what was already ported

Before this task the rewrite already had, from later tasks than T097: the glow pass (`visual::glow`, arif bit 4,
SeqGlow), BOB LOD with hysteresis (`visual::scenery::next_level`, Euclidean eye distance), the townspeople's 10-tick
pop-in/out, their push split (1/6 : 5/6), NPC-NPC meets and head look-at, the map PAX started per background group
with sounds, the lens flare and its probe, every ppp program the TT map effects use, the event screen opcodes (fog,
SkyOff, SeqBlur, SeqFade, BgGrupe), the map tint blender, area enemies with group waves, and story signals behind
`KH2RW_STORY_EVENTS`. The gaps found are listed below with what this task did about each.

## Changes

- **Map-effect visibility (pax-01 §2, §6).** `effect::occlusion` reads the map's `WA_t` (BAR type 19, a COCT of quads)
  and builds per frame FUN_140185930's five-plane occluders (camera-facing, on screen, mesh group on; at most 16), with
  FUN_140186130's clip test and FUN_140185f00 / FUN_1401702c0's point test. `data::object_effect` reads the PDATA
  bounding box (+0x00..0x80) and viewClipStop (+0xf8); `Instance::bounds` puts the box through the instance matrix
  (FUN_1402c1fc0) and `Instance::frame` skips stepping and drawing an occluded instance with viewClipStop once its time
  is past 0, after the start wait, as FUN_1402c28e0 does. `drive_fx::tick` sets it for the map's elements and logs
  `map_fx_visibility` once a second. [I] The clip space is the scene camera's own frustum.
- **Camera planes and sky scale (draw-01 §5).** `area::near_plane` / `far_plane` / `sky_scale` translate FUN_140157bb0's
  per-room switch (keyed world × 1000 + area; near 4 by default, 8 / 12 / 16 / 20 / 23.25 / 32 for the listed rooms,
  room 3001 unset, far 200000 for 4001; sky scale 0.01 for tt14, 0.9 for 8007, 1.2 for 18018) and FUN_14019dc50's
  `max(camera near, floor)`. `test_room::room_planes` keeps the scene camera's planes (was 5 / 200000) and the sky
  chunks' scale on them.
- **BOB shading (draw-02 §2.1, §3.2; FUN_1401d0320).** Field map objects draw every chunk in the opaque pass,
  alpha-tested at AREF 0x10 (31.5/255), with their vertex colours (raw / 128); a chunk with word 0 bit 0 draws again in
  the alpha pass, additive with bit 27, else standard. Before, they were opaque and uncoloured. `spawn_parts` can now
  leave a part out of a pass; the world map keeps its own shading. A BOB motion's length is no longer clamped to 4096
  ticks (tt08's BOB 0 runs 13750; FUN_140184d60 wraps at the header's length).
- **Townspeople moves (look-02 §2, npc-01 §4).** `test_room::npc_motion`: each townsperson's root-motion step and the
  push others gave it (obj+0xa48) go through the map solve with its own body (first kind-0/4 entry, class 3,
  FUN_1404165e0), so walls stop a push and walkers keep to the floor; the push uses the kind-1 shapes and
  `player::body_push::resolve` (FUN_14040ad70) for Sora against each townsperson and each townsperson against Sora
  and the others; a push given to one that already moved waits for its next move. Sora's share goes through his own
  map solve. Shop and item keepers (no kind-1 entry) are walked through. Sora falls back to P_EX100's entry 1 (r 35,
  h 55, centre 85, weight 100) where the room loaded no collision archive for him.
- **Townspeople details (npc-01 §3.1, rtn-02 §3).** Every route walker starts on its curve (the nearest point with
  flag bit 1, FUN_140550d80), not only the random-start ones; a fixed townsperson keeps its facing after a talk
  (after_talk returns before `obj_set_dir`); the pop-out count runs only while no fade runs and no talk holds the field
  (FUN_140416270).
- **Look held during crossfades (look-02 §1.1).** While a motion change blends (8 ticks), the head shows the look it
  had at the switch (or none), unchanged: FUN_1401c3a30 blends FUN_1403c73c0's two snapshots and never re-applies the
  look. The weight ramp keeps running; [I] the yaw/pitch steps pause for the blend (the exe steps them in the AI tick).
- **Area waves (area-01 §3.4–3.5).** Spawn points' signal records register on their event entries (FUN_1403fdce0 →
  FUN_1403f5dc0, FUN_1403f6320 / FUN_1403f62e0; signal 0x4a matches any argument); a fired entry enables or disables
  its points (FUN_1403f61a0 → FUN_1403fdf60 / FUN_1403fdf00) and is used up. Without story events the signals still
  switch the points (`Area::raise_points` from `mission_tick`); with them, `story_events` applies the same list. A
  cleared unit raises 3 with its point's id (FUN_1403fed40's `edx` = point +2), not 0. Type-3 signal zones now raise
  their signal (FUN_1403fe320 case 3).
- **Defeated-enemy memory (FUN_1403f5980 / 5900 / 5be0, FUN_1403ffd90).** `area::defeat_memory`: four room slots and
  a load counter; a room entered again within its keep (op 0x06, default 3, 0 for a map program past 50) keeps its
  list, and an ordinary enemy (objentry type 4 / 0x15) whose serial is on it is not placed again. Only the fallen whose
  spawn record's +0x30 is below 100 stay on the list when the room is left; others are taken off (FUN_1403ffd90's two
  branches).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` (shared working tree) | FAIL, not this task's: `prize_room.rs:419` too many arguments, another thread's uncommitted edit; nothing from this task |
| `cargo test --locked` (shared working tree, 36 suites) | PASS: 1633 tests |
| `effect::occlusion` tests (on-screen codes, wall occludes, behind/group off, cap 16) | PASS |
| `area` tests (point records enable the next wave; 0x4a; used up), `defeat_memory` tests (keep, expiry, reuse, only the fallen) | PASS |
| `main` lib tests (near/far/sky table; root step; walker) | PASS |
| tt08 `b_40` (`a-tt08-b40`: battle program 108, `KH2RW_AREA_ENEMIES=1`, `KH2RW_TOUR_SIGNAL=600:3:57`) | PASS: signal 3/57 picked the entry registered from point 58's record (`area_entry_points`), point 58 opened and its five M_EX880 came one every 10 ticks from tick 601 |
| tt08 townspeople (`b3-tt08-npc`: `test-room-tt.json`, `--npc-tour`) | PASS: first contact moved Sora back 41.5 and the townsperson 8.3 (5:1), later contacts follow; walkers stand on the floor (y 0); `map_fx_visibility`: 2 map effects, 1 occluder (the ground plane), the dust behind the camera held, the sun drawn (capture) |
| tt01 and tt14 with the owner's settings file (`KH2RW_SETTINGS_FILE`, render scale 200%, AA) | PASS for loading and drawing: tt01 builds its 3 wall occluders, 4 map effects shown; tt14 draws its sky at 1/100 with the 8.0 near plane |
| Comparison against the game (captures side by side), a hand play, a defeated room re-entered, a cleared unit by real kills | NOT RUN |

## Not done (traced, still open)

- BOB part fade f[6..11] (which TT BOBs are multi-part is unknown), the COL_ light colour (out flag bit 1; how the
  sampled colour is consumed is [I]), the BG-object 2100/400 far cull (no TT object shown to use that path), BOB
  back-face culling and the map's single/double-sided sub-buffers, map tint's black latch and clear-colour tint.
- Townspeople: the look target point details (type-20 shape centre, Sora's look point), tutor and skater triggers,
  physics mode 5, the BG solve's fall (a townsperson with no floor under it stays where it is), NPC script and move
  interleaved per object.
- Area: ARD op 0x0a world scripts, op 0x04 capacity, op 0x11 / attribute bit 12 map-edge message, slide floors, jump
  kinds 5 and 6.
- The world map's effects are not gated (no WA_t there in TT terms); the cutscene player has no map PAX.

## Verdict

PROGRESS. Next: ARD op 0x0a world scripts, BOB part fade after a multi-part probe, the map's single-sided culling.
