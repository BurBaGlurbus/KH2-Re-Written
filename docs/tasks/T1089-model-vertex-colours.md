# T1089 — Field models keep their own vertex colours (#200)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: presentation only (no rule changes); no final gameplay acceptance is inferred. Prerequisites: T562 (the
world map's shaded models), T768/T769 (vertex colours on the stored texel, the characters' light). Build identity:
local `main` at `3ce92695` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target
folder outside the checkout (another thread's uncommitted made-cutscene edits were in the working tree; this change
touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only
read.

Private evidence (outside the checkout): a throwaway census of every object model's VPU colours (an example run
once and deleted); the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\vcl-before`, `vcl-after` (logs,
captures, `vcl-cmp-00.png`, `vcl-crop.png`), `vc-before`, `vc-after`.

## What the data and the exe say

- The PC's model shader multiplies the texel by the vertex colour over 0x80 (VS 015's `vc`, T768), as the map and
  the world map's models take theirs (T562).
- Census of the object table's models (VPU colour arrays, any RGB other than 0x80):
  - characters (P_, M_, most N_ and B_): no colour arrays;
  - field objects: 278 of 552 F_ models;
  - bosses: 22 of 133 B_ models, e.g. B_AL100 (Volcanic/Blizzard Lord), B_LK120, B_EX180, B_EX240, B_EX330,
    B_NM110, B_TR000, B_TR020;
  - also 8 W_ weapon models (W_EX010_40 / _60 and their world copies), a few H_ and N_ models and the PO models.
  The colours are baked shading (RGB down to 0x17 of 0x80).
- The room drew every model it spawned with `spawn_model` / `spawn_skinned_model` white: the colours were read
  (T562) and dropped. T562 named this as its own task. The room's BOBs already draw shaded (`spawn_bobs`).

## Changes

- `room_spawn::spawn_parts`: every model part takes its corners' vertex colours (0x80 = 1.0), multiplied on the
  stored texel by `fog.wgsl` as the map's are.
  - A part with no colours is unchanged (0x80 is 1.0).
  - Outside the shaded pass, the vertex alpha is left at 1. Those parts draw without their own blending, so a vertex
    alpha of 0 would make them vanish, for example under a fade.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on `room_spawn.rs` | PASS |
| `perf-diag` release build | PASS |
| al03 with the Lords' programs (map 130, btl 59; `vc-al03-lords.json`, `--boss-fight`, `KH2RW_AREA_ENEMIES=1`), before and after, capture 200 | PASS. B_AL100_ICE now shows its baked shading: a darker band under the belly and darker cape edges. Before, it was flat. The two runs' places differ by a few units, so the frames are compared by eye (`vcl-crop.png`) |
| he00 btl 35's floating pots (F_HE030_S), before and after (`vc-*`) | No change in the frames: identical captures, so the pots in view carry no colour, or none was in view |
| A field object with colours (F_) in view | NOT RUN: field objects are spawned only with the `KH2RW_FIELD_GIMMICKS` test switch (T850) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The vertex alpha of unshaded parts is not applied. Parts whose alpha is below 0x80 (B_AL100's flames, B_EX330)
  may be meant to blend; their per-part blending (the mesh group's word 0) is not used outside the world map.
- The glow class from a vertex alpha over 0x80 applies only to the shaded pass, as before.

## Verdict

PASS at run level: models carrying baked vertex shading draw with it.

## Next task

The rest of #200: the lamp halo and the lamp tiles' class, the glow's XYOFFSET (needs a runtime capture), the
dusk sky's group.
