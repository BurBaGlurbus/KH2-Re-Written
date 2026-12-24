# T1317: Ship select's stats chart (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1316 (the stats box). |
| **Build/source identity** | local main after 5e80cb01; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- The stats frame's draw callback FUN_14028a530 reads the frame item's place with FUN_140270db0. That is its parents'
  places plus its own, plus the playing group's animated position (+0x120 / +0x124, FUN_140193880). It moves y up by
  2 and calls FUN_1402948c0 on gm::GUMISHIPPARAM (the box's +0x140) with colour 0x80808080.
- gm::GUMISHIPPARAM (FUN_140294420) starts with each value and top at 50 and its scale (+0x18c) at 64.0.
  FUN_14028ab90 sets value and top per corner (T1316).
- FUN_1402948c0 gives each corner's radius as `min((v + 1) / top, 1) × 0.95 + 0.05`. A negative value gives 0.05, and
  a top of 0 gives 1. FUN_140294680 builds a seven-point GS fan:
  - the middle, then corner `i` at middle + direction[i] × 64 × radius[i], then the first corner again;
  - the directions are DAT_14073f600, stride 0x10: (0, -0.553), (0.526, -0.191), (0.325, 0.447), (-0.325, 0.447),
    (-0.526, -0.191);
  - flat colour, PRIM 0x45 (fan, alpha blending on).
- The packet sets FRAME_1 0x000800d8 (no write mask, from the initializer at 0x14001ba20), ZBUF_1 with ZMSK, and
  TEST_1 0x30000. It sets no ALPHA_1.
- The PC path draws the seven vertices with program 2: VS 002 multiplies the colour by a constant (cb2[4].xxxy) and
  PS 030 passes it through. The vertex colour 0x80 is 1.0, as for the other programs.

## Changes [Rewrite]

- `gummi::menu::ship`: `STAT_CORNERS`, `CHART_DIRECTIONS`, `CHART_SCALE`, `CHART_COLOUR`, `chart_tier`
  (FUN_14027f240), `chart_radii`, and `Cell::tier`.
- `visual::gummi_menu`: `Items::draw_with_chart` draws the fan right after the frame item's art, as five triangles at
  the item's context less 2 in y. `world_map_menu::Sheet::White` is the one-texel sheet the world map already holds
  (`ui.white`).

## Runs

Private: `kh2-issues-out/pass-20261215/runs/ch1`, same command as T1316.

| Run | Result |
|---|---|
| `ch1` | Plan 37 on Special Models draws a white five-sided shape on the radar's middle. The HP corner (1468, over tier 0's top of 600) reaches the full 64. The gun corner (380) is at about two thirds. The thruster corner (-23 of -100..300) is short. The digits and icons draw over it. |

## Checks

- rustfmt and cargo clippy -p gummi -p visual --all-targets --no-deps -- -D warnings: PASS.
- cargo build --release -p main --locked: PASS.
- Tests: none added; the run is the check.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The blend. The packet leaves ALPHA_1 as the last draw set it, so it is taken as plain alpha. With colour and
  alpha at 1.0, plain and additive both give white over the radar's green.
- [U] What cb2[4] holds for program 2. If it does not scale 0x80 to 1.0, the shape would be grey or see-through.
- FUN_140294c70, the class's other draw (vtable), is not traced.

## Verdict

PASS at run level. Its look against the installed game is NOT RUN.

## Next

Compare the shape against a capture of the installed game's ship select when one is available.
