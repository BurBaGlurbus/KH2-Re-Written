# T562 — World map: entering without the long black hold; the objects' own vertex colours and glow

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project chat ("some glows and some world effects are still not 1:1
and when going into the world map it loads for 2 seconds before fading in it should be instant as this is a ps2
game"), handed over by the project's coordinator session. Gate: development of the world map program and the shared
model spawner; no final gate is inferred. Prerequisites: T561 (the world map's effects, push and dash), T291 (the
glow pass), T433 (one window host and its decode-ahead), T237 (HD textures and threaded loads). Build identity: local
`main` after `a748b958`, package 0.1.2; private release builds in a separate target folder, then the release launcher
with the `skate3` feature. Source: the selected Steam KH2FM build, validated each run; the install was only read.
Ghidra 12.1.4 headless (plain `analyzeHeadless -readOnly`, no MCP).

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\wm-fx-gummi-20261110\` (decompiles
`out\d8`..`out\d11`, references `out\refs4..7.txt`, the model and map probes `out\probe3.txt`, `out\probe4.txt` and their
tools). Reused: `research\playable-room-20261008\tt-world-01\draw-01\` (FUN_1401b9b30, the draw spec),
`research\drive-magic-20261026\g\range\` (FUN_1403cc930, FUN_1403ba720). Runs and captures: `%USERPROFILE%\kh2-wmfx-out\`
(`lt1` / `ft1` before, `lt7` after; `hb-vc`, `hb-ng`, `hb9`, `eh9`, `run9`, `hbh-*`, `hide-*`). Reference footage:
DSPGaming's "Kingdom Hearts 2 Final Mix HD playthrough pt24" (2:52–3:06 and 8:32, the HD ReMIX on PS3), frames viewed
in the browser only.

## The entry

Measured standalone (`KH2_LOAD_TIMES=1`, frame times logged by a temporary build):

| Stage | Before | After |
| --- | --- | --- |
| Area (map, objects, townspeople) | 1.9 s | 1.9 s (shared field loader, unchanged) |
| World map objects (models, motions, PAX) | 1.3 s | 0.5 s (read on up to eight threads) |
| Menus, landing and scenes, sounds and camp | 1.5 s | 1.4 s |
| Black frames before the first tick | 90 frames (1.5 s at 60 Hz) | 5–8 frames (0.1–0.13 s) |

- The map held its first tick for a fixed 90 frames (`WARM_UP_FRAMES`, from the program's first commit, made so that
  unattended captures would be steady); the arrival's fade in (FUN_1401561b0, n = 15) only starts with the ticks, so
  every entry showed 1.5 s of black before the fade. The first frames do take time: two stalls (412 ms at frame 3,
  216 ms at frame 6) while meshes, textures and pipelines go up, then a steady 16.7 ms from frame 9. The ticks now
  start once two frames in a row came in under 34 ms (at most 90 frames as before), and while fading in at most one
  tick runs per drawn frame, so a late frame slows the fade instead of spending it unseen.
- From the title's Continue the host already decodes the world map ahead (T433, `likely_next`); the visible wait there
  was the 90 frames. From a field's save point the decode is not done ahead (the save image is written at that moment
  and read by the world map), so that path still shows the loading screen for the decode (now about 3.9 s instead of
  4.8 s on this PC).

## The objects' vertex colours

- The world map's object models (the symbols, the cursor) and map objects (BOBs) carry a colour per strip entry in
  their VPU packets (header words 8 / 9, beside the UVs). The geometry reader dropped them and every model part was
  drawn white and opaque-alpha. In the data: The World That Never Was's glow cards (mesh groups 0..8, translucent and
  additive) have vertex alpha 0 at their edges up to 0x7e at their middle, so they are soft; its opaque parts carry
  baked shading (RGB 0x18..0x73 of 0x80); several parts have alpha 0xff (probe3). The PC multiplies the texture by the
  vertex colour over 0x80 (draw-spec §4.5, `vc = raw/128`), as the rewrite's map chunks already do.
- `data::model_geometry` keeps each strip entry's colour; `InspectionModel` parts carry each corner's
  (`corner_colours`, kept through `merge_parts_by_texture`); `test_room::spawn_model_shaded` / `spawn_bobs_with` draw a
  model's parts with them, each part's blending from its mesh group's word 0 and a material per texture and blending.
  The world map spawns its objects and map objects this way. Other parts of the game keep `spawn_model` (white) for
  now; see Open.
- FUN_1401bb350 writes the glow stencil for model triangles with a vertex alpha over 0x80 as the map does (draw-spec,
  T291 noted the models had none because their colours were not read). Shaded opaque parts now carry the class
  (`UV_1`), so those parts bloom.

What each change fixed, by capture (`hb-vc`, `vc-eh`, `vc-run` before; `hb9`, `eh9`, `run9` after):
- The World That Never Was: the large cyan card under the castle fades out at its edges instead of ending in a hard
  rectangle; the castle's walls are shaded instead of flat white.
- East of Twilight Town (seen from The World That Never Was): the white card with a yellow square fades out.
- Hollow Bastion: the pink clouds around the world fade at their edges; the world's model is shaded.
- Twilight Town: the world's model is shaded; its glow ring is unchanged (map geometry, see Open).

## The effect flags left from T561

- Flags 8 / 0x10 (FUN_1402c6910 / FUN_1402c6780) give a bound element the owner's light colour, read by FUN_1403cc930
  at obj+0x8b0 (or +0xa98, the map light the movement eases toward ±16 a tick in FUN_1403b9090); 0x10 makes it grey
  (luminance). The world map keeps no map light on its objects; the light is neutral (0x80), so nothing changes
  there. Not built.
- Flag 0x400 (FUN_1402c58f0 → FUN_1402c7300) ends an element when its owner is gone (FUN_1403ba720: obj+0x120 &
  0x10080000) or in range bit 29 / +0x124 bit 10. No world map object is removed. Not built.

## Checks

| Check | Result |
| --- | --- |
| Unit tests: corners take their strip entries' colours (and white without); the earlier world map tests | PASS |
| `cargo test --locked` (1604 passed, 0 failed), `cargo build --locked`, smoke `--frames 180` | PASS |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | FAIL on `main` before this change in `test_room/magic_tour.rs` (T560: one rewrap, one `manual_is_multiple_of`), not this task's file; with it patched in the working tree only, clippy PASS; this task's files are rustfmt-clean |
| `wm --autoplay` timings (`lt1` before; `lt7`, `lt10` after) | PASS: objects 1.3 s → 0.5 s, the whole decode 4.8 s → 4.0 s; first tick at frames 5, 8, 5, 8 in four runs instead of 90 |
| Captures before/after at Hollow Bastion, The World That Never Was and the arrival | PASS for the soft cards and the shading listed above |
| Side by side with the installed PC game | NOT RUN (no save reaches the world map) |
| The field-to-map hand-over in the one-window host | NOT RUN (measured standalone) |

## Uncertainty

- The glow. The PS3 footage's map floor is about RGB (8, 15, 55); the rewrite's is (33, 48, 130) with the glow pass and
  (18, 26, 67) without it. wm00's opaque chunks and sky all carry vertex alpha 0xff, and FUN_1401b9b30 sorts triangles
  over 0x80 into the stencil lists (FUN_1401b9090 draws lists 2 and 3 with stencil 0xff when FUN_1401ba2c0 runs with
  the glow on, DAT_140723bb0 = 1 and DAT_140ad7754 = 0), so the PC code as read blooms the whole map; the glow flag is
  the arif row's bit 4 (FUN_140169180 → FUN_1403a5a80). The footage is the PS3 release, so it does not settle what the
  PC draws. Left as the PC code reads; the deciding check is the PC game itself.
- Hollow Bastion's and Twilight Town's rings are translucent map chunks (they go with the map hidden, `hbh-map`). They
  draw as solid bands, where the footage shows thin lines with a soft halo. Not traced here (texture region, scroll or
  the map's alpha pass).
- [I] The first tick's rule (two frames under 34 ms) is a measurement of this PC, not the exe's; the exe has no such
  wait.
- [I] A model part's glow class is taken per vertex (its alpha over 0x80) after the mesh shares vertices; the exe's is per
  triangle. The world map's parts have one alpha per part.

## Open

- `spawn_model` elsewhere (the field's characters and objects, the room's BOBs) still draws white: the same colours
  would apply there and change the whole game's look, so that is its own task.
- Decoding the world map ahead of a save point's hand-over.
- The rings (above) and the glow question.

## Verdict

PASS for the change (the entry's black hold gone, objects read in parallel, the objects' vertex colours and glow class),
on unit tests, timings and captures. No side-by-side with the PC game.

## Next

A capture of the PC game's world map to settle the glow and the rings.
