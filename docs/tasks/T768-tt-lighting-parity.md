# T768 — Twilight Town lighting against the PC picture: glow placement, vertex colours on the stored values

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-25, burba through the project coordinator: make the field's lighting match the Steam PC KH2FM
at one spot (Twilight Town, the shops in front of the Help Wanted board) and repeat until it matches. Gate:
presentation only (no rule changes). Prerequisites: T229 (the scene blends in gamma space), T291 (glow), T713. Build
identity: local `main` at `2ba200ee` plus this change, built as an export of HEAD with these files (the shared folder
did not compile during the work: another thread's import rewrite of `test_room`). Source: the selected Steam KH2FM
build, validated by each run; the install was only read.

Reference: burba's capture of the original at 2560x1440 (`.local\lighting-parity\original-tt-shops.png`, ignored,
not committed). The spot is **tt07** (Market Street: Station Heights), not tt06: the shop with the dress sign, the
round yellow and pink building and the Help Wanted board are all in tt07. Runs: `room` with
`.local\test-room\test-room-tt07-95.json`, a copy of burba's settings (2560x1440 window, Resolution 200%,
Anti-aliasing on, Brightness 5), and the new tour aids below; captures and logs in `%USERPROFILE%\kh2-lighting-out`.
Private research (Ghidra outputs, notes): `research\lighting-parity-20261124\`.

## What was wrong, by the brief's items

1. **Glow blobs above the lamps.** The pass is the exe's quads (T291), but their placement was read as
   `ceil(p - 0.5)` of VS 000 with no other offset, so the corners sat on whole pixels while FUN_140168c90 adds half a
   pixel (8 in 12.4) to positions and UVs alike. Each of the 14 plain copies then became a half-texel blend that
   moved the image up and left; the result sat 30–40 px up-left of its source at 2560x1440 and the lamps got
   almost none of their own glow. Corners now keep the half pixel (`glow::corner`), so a plain copy is 1:1 and only
   the shifted half-blends blur. [I: chosen against the PC picture — the original's lamp tiles have no halo past
   2 px and cores brighter than the unglowed tile; the GS-pixel-centre reading (`ceil(x + 0.5)`) was tried as well
   and put the blob about 20 px down-right. The VS position offsets (cbConstantVS from dev +0x138, the GS XYOFFSET
   written by FUN_1404726b0) are not traced.] The board's wide yellow halo is gone with it.
2. **Weak shadow band on the plaza**, and 3. **haze / lifted darks.** One cause: pixel shaders 039 and 026 compute
   `tex * vc` on the stored (gamma) texel with `vc = raw / 128`; Bevy multiplied the vertex colour into the decoded
   (linear) texel, so a baked shadow of 0.5 came out at about 0.73 of the stored value and an overbright 1.5 at
   about 1.2. `fog.wgsl` now takes the vertex colour back out and multiplies it on the stored value (every
   `FogMaterial` with vertex colours: map, sky, BOBs, shaded models). Not fog, not the screen filter: tt07's fog
   (0..30000, at most 25.5%) adds about 2% near the camera, and the final filter is identity at the default
   settings.
   Also in this change (no effect in tt07, whose MAP and SK0 chunks have no fc bit 7): the alpha pass's subtractive
   chunks (fc bit 7 without bit 6, ALPHA_1 0x8000000042, FUN_1401cf5e0) draw `Cd − Cs·As` (the `room_spawn` half
   was swept into `2ba200ee` by another thread's commit), and additive/subtractive draws take Cs and As clamped to
   [0, 1] before multiplying, as an 8-bit UNORM target does, instead of Bevy's premultiply with a vertex alpha
   over 0x80.
4. **Sora's lighting.** Not changed. The field draws characters unlit (texture × their own vertex colours); the
   exe lights them (VS 015: `sat(ColorMatrix · sat(LightMatrix · n) + ambient) × vc × cbShaderParam[1] × 1.992`,
   with the colours from the area's type-14 light table picked through the COL_ collision at the actor). The
   original's Roxas reads warmer than ours by about R ×1.11, G ×0.97, B ×0.83 on the shirt, close to the light
   table's warm entries. That is a port of its own (the COL_ pick, the light matrices and which branch the field
   uses are [U] in draw-01 §8.3).
5. **Actor shadow.** Not changed. The original does draw one (soft, about 20% darker than the lit floor between
   Roxas's feet); ours is 50% darker with a firmer edge. One candidate is the PC's blend state for the alpha
   channel when the silhouette is drawn (FUN_140472110's jump tables, not expanded): if alpha blends like colour,
   the stored silhouette alpha is 0.25, not 0.5. [U]
6. **HUD portrait.** Same size, place and tint as the original (face patch (160,116,77) in both). The original's
   shot hides the gauges; no HUD change.

## Measurements (mean RGB, same features; original / before / after)

| Region | Original | Before | After |
| --- | --- | --- | --- |
| Shop wall (dress-sign facade) | 60, 38, 35 | 93, 59, 49 | 59, 38, 35 |
| Plaza floor, lit, near | 149, 70, 39 | 164, 87, 55 | 151, 76, 43 |
| Plaza floor, far lit | 142, 73, 44 | 164, 88, 56 | 149, 75, 44 |
| Shadow band in front of the shops | 74, 41, 31 | 111, 58, 44 | 76, 39, 32 |
| Pink base of the round building | 103, 58, 59 | — | 101, 54, 59 |
| Round floor lamp, brightest 40 px | 255, 255, 224 | 243, 236, 172 (+4 from glow) | 255 core, halo 20–30 px |

Still different: the sky (the original's is a dim purple dusk, ours the orange sunset clouds, doubled by the glow:
the sky chunks are class 1; the story state's sky was not found among programs 1, 95, 100, 101), Sora's colour
(item 4) and the shadow (item 5).

## Tour aids (unattended runs)

- `KH2RW_TOUR_VIEWS=x,y,z,yaw;...`: drops Sora at each place (scene coordinates, game `(x, -y, -z)`; yaw in the
  scene, `π − game rot`) every 120 ticks from tick 100, the camera swung behind him; capture 100 ticks after a drop
  (the first drop can be undone by the entrance, so repeat the place). The shops: `-2022,200,933,0.44`.
- `KH2RW_TOUR_BODY=<model>` with views: that body from tick 5 (`P_EX110`, Roxas).
- `KH2RW_GLOW_OFF`: the glow pass skipped, for a capture of what it adds.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p visual -p main --all-targets --locked -- -D warnings` on the export (HEAD `2ba200ee` + this change) | PASS |
| Release runs at the shops (tt07) with burba's settings (AA on, 200%): before, after, Roxas body, glow on/off | PASS (no validation errors) |
| Station Plaza area (`test-room-tt`) before/after | PASS: runs clean; darker baked shading as at the shops; no original to compare |
| Tests | NOT RUN (no test covers these shaders; none added) |
| Whole-game equivalence | not claimed: one spot of one area |

Pictures (ignored, `.local\lighting-parity\`): `compare-original-before-after.png`, `compare-crops.png` (board,
shop, lamps, band), `before-same-spot.png`, `after-01.png` (Sora), `after-02-roxas.png`, `tt08-before.png`,
`tt08-after.png`.

## Verdict

PASS for items 1–3 and 6 at this spot; items 4 and 5 open. Next: actor lighting from the type-14 light table and
COL_ (VS 015), the shadow's alpha blend state, and the dusk sky's group.
