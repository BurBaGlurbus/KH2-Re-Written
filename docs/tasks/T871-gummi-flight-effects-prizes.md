# T871 — Gummi flight: the effect player and the drawn prizes (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T871 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 33) |
| **Prerequisites** | T866, T868 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126c` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r33h` (FUN_1404db590, the program 239 point draw: look = alpha, frame, turn, size);
- `r33i`–`r33o` (the container's other users: ship effects 0..6 through FUN_1402c6e00; the shots' pools 7, 0xd, 0x40 and FUN_1401f0020's ids; FUN_1401ff340, the ship's hit, starts none);
- `r33m` (FUN_140214570: medals are kind 0, heals kind 2).

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g46*` (route 1-1, autoplay, captures 310/325/345/1115/1150).

## What the original does

- **The container.** `60gb_effect.bar` holds 34 elements. Element 0x28 has one program, 203. That is the prize sprite draw (FUN_1404d7ed0), already translated for the field's PRIZE effects (`effect::prize`).
- **The points it takes.**
  - The point's first look byte is the group: the prize's kind, 0 for medals and 2 for heals.
  - Then the alpha (+0x97), +0x96, and the flip-book frame (+0x98), which the draw steps and FUN_14020e260 copies back.
  - This is the layout the Trinity Limit's points have (`enemy::traps::trinity::Point`).
- **T866's prize fields:** +0x96 / +0x97 start at 0xd0 / 0x80 (FUN_14020d560 writes 0x80d0).

## Changes

- `world_map::effects::Effects`:
  - `add_quads`: sprites an owner drew, batched at the next step; their DPD is registered so their pictures are found;
  - `instance_mut`.
- `gummi_flight::fx` (new):
  - loads `effect/texcommon.dpd` and `60gb_effect.bar`'s first PAX;
  - reads element 0x28's program 203 groups;
  - each tick, after the flight, draws each live prize as `drive_fx` draws the Trinity points: nearest first; alpha 0 skipped; frame from `point_frame` (stepped and kept in +0x98); quads in the effect view;
  - steps the player and presents its meshes.
- `gummi::prize::Prize::look3` (+0x98); `Kind::byte`; tint / alpha start at 0xd0 / 0x80.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1-1 autoplay (`g46`) | PASS: the container loads (34 elements) and element 0x28's sprites are read. At tick 325 the first kill's two medals show as gold medal sprites; at 345 one has drifted toward the screen and grown. No texture was reported missing (one was, until the DPD was registered) |
| Heals drawn | NOT RUN (this stage drops none) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The draw order is taken as nearest the eye first (FUN_14020d760's sort was not read closely). The layer is 0.
- [I] The archive's folder is taken as `gumibattle/` (it loaded from there).
- [U] Not drawn:
  - the homing trails (the second group, DAT_140af7378 / DAT_140af7388);
  - the shots (the pools of 7, 0xd, 0x40 and FUN_1401f0020's ids);
  - the ship's effects 0..6.
- [U] The ship's hit effect is not found. FUN_1401ff340 starts none, and the ship's effects 0..6 belong to its state functions.

## Verdict

PASS for the slice: the flight has an effect player and the prizes are drawn.

## Next

#142:
- the ship's effects 0..6 (which state starts which);
- the shots' pools;
- the hit effect and its sound.
