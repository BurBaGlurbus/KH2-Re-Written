# T614 — Character shadows on the map (field and events), SeqKage / ShadowAlpha / SeqBgcol driving them, the recap subtitles

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-12, briefed by the coordinator for burba's issue pass. Issue #177. Gate: development of the
field renderer and the event player; no final gate is inferred. Prerequisites: T500 (event opcodes), T590 / T601
(the opcodes left), T427 (GPU skinning, whose bone matrices the shadows reuse). Build identity: a detached worktree
of local `main` at `ed02b92d`, package 0.1.2, with only this change on top. Source: the selected Steam KH2FM build
(Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t614\`
(`t614-notes.md`; decompiles `out\d1`..`out\d16`, vtables `out\vt1`, disassembly `out\a1`, data `out\data1-3.txt`,
string tables `out\lists.txt`, searches `out\find-*.txt`, `out\refs1-2.txt`, symbols `out\syms1.txt`; scripts
`scripts\FindSym.java`, `scripts\DumpStrPtrs.java`), plain Ghidra 12.1.4 headless on the read-only project copy
`ghidra-kh2-t590`, no MCP. Runs, captures and logs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t614\`.

## Findings

- **The field draws a silhouette shadow, not a blob.** Per visible model with its shadow bit on, after the map's own
  draw (FUN_140188770 → FUN_14018f7f0 → FUN_1401a5580 → FUN_1401af5c0):
  - a box: the model's bounds (with attached models carrying the shadow flag) stretched down by its own height and
    300 more (model +0x130);
  - the silhouette: the model's **linked shadow model** (the MDLX type-4 block the body header names at +0xc,
    FUN_1401c2680; FUN_1401d13b0 draws it, the body only when there is none) drawn black at the shadow's alpha into a
    cleared texture by a camera straight overhead (light at y = −1e7, DAT_14071d480), fitted so the box spans N − 2
    texels, N = 64, 128 or 256 by the shadow type (FUN_1401ac690), scissored 2 texels in (FUN_1401a1cc0);
  - softened by four offset copies of itself (FUN_1401a1ee0: 0, half a texel up, a quarter down 3/16 to either side);
  - laid on the map: the map meshes inside the box (octree walk FUN_14018faf0, layer ±1) are drawn again with the
    texture projected straight down, ALPHA 0x44 blend, depth tested.
- **Its darkness** (FUN_1403cc3d0): the alpha byte = object alpha / 128 × entity +0xb8c (64 at spawn) × fade; while
  the object stands on the map (FUN_1403ba940: map collision on), × (1 − height over the ground / 300), none at 300
  or with no ground; past view depth 1600 it fades out, gone at 2000 (+0x134, FUN_1401879a0). Hidden by entity +0x124
  bits 7/9 or the world's hide-shadow status (FUN_1403ba890).
- **The shadow type is objentry +0x56** (FUN_1403b3200 → +0xb90; FUN_1403cd820): 0 none; 1, 2, 3 drawn at 64, 128,
  256 texels; 4–6 kept hidden. Every model has one type across its entries in the installed table: Sora 2, Donald and
  Goofy 1, most enemies 1, bosses 1–3, Keyblades 1, the world-map bodies 0.
- **The shadow model's packets are VU type 2** (not type 1): header words 4/5 strip count and offset, 6 the
  per-matrix counts, 8/9 vertex count and offset, 11 the matrix count; strips without UVs, bone-space vertices with
  w = 0, one bone each. Read from the installed models (`model_shadow` example): Sora 884 vertices / 820 triangles,
  Donald 801/803, Goofy 1035/960, Shadow 784/735, Kingdom Key 223/220.
- **0x0B, 0x37, 0x0C act on this shadow.** SeqKage on draws only for types 1–3; ShadowAlpha ramps +0xb8c linearly
  over frames × 2 ticks (FUN_14015ef30, 0 taken as 1); SeqBgcol clears +0x120 bit 0, which turns the height fade on.
- **The project name** (FUN_1402ceb60): `re_` → mode 0x11; one of 8 names (0x140740700) → 0x20 / 0x21; one of the 74
  recaps (0x140740750) → 0x130 and the field music fades over 0x1e0 (FUN_140155260). Bit 0x100 puts the subtitle
  window (WINDOW_CREDIT, FUN_1403bb520) at y 0x18d with text size 28, drawn without the 0.8 scale (FUN_1403bc420).
  Its text alignment is 4: the page's bottom on the line (FUN_1403afd90), for every event.

## Changes

- `data::vpu::read_type2_data` and `model_packets` keep type-2 packets; `model_geometry::read_shadow_geometry` /
  `shadow_geometry` assemble the linked type-4 block; `data::model_shadow` (new) gives its bone-space vertices and
  triangles; `model_pose::Skinning` carries it (`shadow`), with the model's name hash from the named loader;
  `objentry::ObjectEntry::shadow` (+0x56). `model_shadow` research example.
- `visual::actor_shadow` (new, with `actor_shadow.wgsl`): `ShadowCaster` on a model root (type, on, +0xb8c, height
  fade; bones from its `SkinPose` or set by the owner), `ShadowReceivers` (the room's opaque map triangles and floor
  collision), the per-frame box / alpha / fades, a 1024² atlas of 16 cells (the nearest 16 shadows), the silhouette
  pass and the receiving pass after the opaque pass. `register_objects` keys the objentry types by model name hash.
  `KH2RW_NO_SHADOWS=1` leaves them out (comparison aid); with `KH2RW_GPU_PASSES=1` the two passes are timed (`actor_shadow_silhouettes`, `actor_shadow_receivers`) and the shadows' CPU time is printed (`actor_shadow_cost`).
- Hooks: `test_room::spawn_room` records the receivers; `spawn_skinned_model` adds the caster (Sora, Drive forms,
  party, enemies, Mickey); the room and event loaders register the object types; the event player gives each actor a
  caster without the height fade and sets it every frame from `event::shadow::state` (0x0B, 0x37, 0x0C) and its bones,
  with an `event_shadow` log line per change.
- `event::project` (new): the mode from the project name; the event player's subtitles stand on their line by the
  page's bottom (alignment 4), the recaps' at 397 at size 28/32 without the 0.8 scale. `dialogue::Text::page_size`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` | PASS, 1696 passed, 0 failed (`test-full.txt`); the known `frame_limit` wall-clock test passed this time |
| New unit tests: type-2 packet; shadow model bones and triangles; SeqKage by type, ShadowAlpha ramp and instant, map collision start; alpha with height and depth; box and texels; types draw and size; ground ray; receivers once; project name modes | PASS |
| `model_shadow` example on P_EX100, P_EX020, P_EX030, M_EX010, P_EX110, N_EX600_RTN, W_EX010, F_TT010 | PASS: each links a type-4 block that assembles (counts above) |
| tt08 room, autoplay (`room1`, ticks 60–332) | PASS: Sora's shadow under him while running (`crop-room1-1.png`), his silhouette, lighter, on the ground below a jump (`crop-room1-2.png`) |
| mu00 room (`party2`) | PASS: Sora's shadow while running; the party out of shot |
| hb04 room with and without `KH2RW_NO_SHADOWS` (`party1`, `party1-off`) | the dark slab on the floor at tick 90 is the map's (the two captures are identical) |
| mu10 event 292 (`mu292`, frames 150–300) | PASS: Goofy's silhouette on the floor under his jump at 235 as his 0x37 ramp (217, 0 → 64 over 22) runs; Sora, Donald, Goofy and Mulan each with a shadow at 300 |
| tt10 event 524 (`tt524.err`) | PASS for the wiring: `event_shadow` actor 2 off at frame 65 (its 0x0B); the event's camera shows no actor in the captures (an older event-player matter) |
| tt01 event 100s (`rec100s-b`) | PASS for the placement: the recap text at size 28/32 stands on its page's bottom at 397 and stays on screen at frames 200 and 700 (`rec100s-b`, `rec100s-c`); before, centred at 384, its last lines ran off the bottom (T601's `rec100s`). The page ends in blank lines, so its visible text sits higher than the line [I] |
| The shadows or the subtitles side by side with the game | NOT RUN |

## Frame cost (follow-up)

Measured 2026-11-12 on the same PC (RTX 2070 SUPER, i7-9700F), release builds, unattended 1280×720 windows at the 60
FPS cap, with other sessions' work running. GPU times are Bevy's render diagnostics (`KH2RW_GPU_PASSES=1`, which now
also times the two shadow passes and prints the shadows' CPU time every 300 frames); CPU and private memory are the
process's, sampled with `Get-Process`; `nvidia-smi` each second. Shadows on against `KH2RW_NO_SHADOWS=1`, one run each.
Runs: `perf-mu-on` / `-off` (mu00 party room, autoplay, 60 s after a 30 s start), `perf-ev-on` / `-off` (mu10 event
292, 8 s), with their `.err` and `-smi.txt`.

| Measure | mu00 room (1 shadow) | mu10 292 (up to 4 shadows) |
| --- | --- | --- |
| GPU, silhouettes + receivers | 0.011 + 0.016 ms | 0.019 + 0.026 ms |
| GPU, whole frame's passes (on / off) | 2.77 / 2.79 ms | 2.18 / 2.13 ms |
| CPU, gather (main world) + vertices (render world) | 0.08 + 0.05 ms | 0.07–0.10 + 0.05–0.10 ms |
| Process CPU, cores busy (on / off) | 0.40 / 0.31 | 0.51 / 0.46 |
| Private memory (on / off) | 1222 / 1249 MiB | 718 / 715 MiB |
| `nvidia-smi` utilisation, power (on / off) | 28.4% 24.6 W / 28.0% 24.5 W | not sampled |

The shadow passes cost under 0.05 ms of GPU a frame at 720p; their fragment work (about 0.06–0.27 million pixels)
scales with the window, so 1080p stays near 0.1 ms. Their own CPU time is about 0.1–0.2 ms a frame. The process-CPU
and memory differences are within the run-to-run noise of a busy machine (the off runs were not faster in GPU time,
and memory moved both ways); the atlas is 1 MiB. Nothing was changed for cost. The receiving pass rasterizes every map
triangle meeting a box whole and discards outside the cell, which is where most receiver pixels go.

## Uncertainty

- The silhouette's softening: the four copies are taken as four bilinear taps averaged [I]; the PC programs 0x313–0x315
  that draw them were not read.
- The box comes from the skinned shadow model's points, not from the model's own bounds (+0xe8..0xfc, FUN_1403cbfe0)
  [I]. Attached weapons are not in it, and a Keyblade carries no shadow of its own here.
- Receivers are the room's opaque chunks' triangles meeting the box, not the exe's mesh records (a whole mesh is drawn
  there; outside the box its texels are the clear border) [I]; translucent chunks, map objects (FUN_14018f660) and the
  layer ±1 test are left out.
- The ground for the height fade is the highest party-stand floor under the root within 200 above it [I: FUN_1403f3dd0
  not translated]; for an event actor the root carries the body-centre turn offset.
- Models drawn on the CPU (weighted bones, `KH2RW_CPU_SKIN`, townspeople) cast no shadow; event actors do.
- The nearest 16 shadows draw; the exe has no such cap.
- The recap text size takes 32 as the event font's cell height [I]; the field music the recaps fade does not reach the
  event player.
- Whether event actors have +0x9b8 bit 0 (needed for the height fade with 0x0C on) [U].

## Verdict

PASS for the change: the characters cast the exe's silhouette shadow on the map in the field (Sora, Drive forms, party, enemies) and in events, with its darkness, height and depth fades and the type sizes; SeqKage, ShadowAlpha and SeqBgcol drive it in events; the recap subtitles follow the project name and every subtitle stands on its line by the page's bottom. Nothing compared with the game side by side. Frame cost: under 0.05 ms GPU and about 0.1–0.2 ms CPU a frame (see above).

## What #177 still has

| Op | Why not |
| --- | --- |
| 0x0C map collision | Now drives the shadow's height fade; event actors still do not run through the map solve |
| 0x1C IK on/off | No foot IK in the event player |
| 0x42 map ambient sound pause | The event player plays no map ambient sounds |
| 0x4E light rigs | Event actors are drawn unlit; the consumer is not traced |
| 0x4D hide map objects | The event player spawns no field objects |
| 0x21 texture fade | +0xaa4 feeds model +0x7e8 (FUN_1403cc730); its draw use is not traced |
| 0x4A camera follows the player, 0x46 camera collision | As before |
| 0x00 project name | Subtitles done; the recap music fade has no field music to fade; mode 0x11 / 0x20 / 0x21 (the game-speed / screen calls FUN_14014f080, FUN_140126900, FUN_1401546c0) not ported [U] |

## Next

Weapons in their owner's silhouette and shadows for CPU-drawn models (townspeople); shadows on map objects; the light
rigs (0x4E); a side-by-side of a shadow with the game.
