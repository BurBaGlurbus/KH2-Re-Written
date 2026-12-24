# T866 — Gummi flight: the prizes fly, home on the ship and are collected (medals, heals, se997 #71 / #72) (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T866 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 32) |
| **Prerequisites** | T865 (the trace), T860 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126b` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r32a` (the view helpers FUN_1401e9f80 / 9f20 / 9a30 / 9bd0 / 9330, FUN_140225f40);
- `r32b`, `r32c.txt` (the constants);
- `r32d`–`r32n` (the pick-up reach: FUN_140225ce0 from FUN_1401fb8b0, the block stat table DAT_140af0fc0 loaded from `decogumiparam` by FUN_140206520, "2i 11s 2c");
- `r32o`, `r32p.txt` (FUN_140225ee0, FUN_1402265e0, FUN_140207c30, DAT_1405b5610);
- T865's `r31b` / `r31c`.

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g42.*`.

## What the original does

T865 has the states. These rounds read the rest:
- **The view helpers.** FUN_1401e9bd0 sets the drift's goal to the prize's x and y times |eye z| / (|z| + |eye z|). FUN_1401e9330 keeps a goal in the box ±180 × ±140 in view modes 0–3. The ship's place in the view is its +0x80 (FUN_1401e9a30).
- **Constants:**
  - a goal at least 100 out;
  - the pick-up margin +80;
  - the drift speed 20 under depth 100, plus 20 per 600 to 40;
  - the tint 0x60 + |z| / 1000 × 112 (0xd0 past 1000) and the alpha |z| / 100 × 128;
  - the homing reach with the ship's flag 8 or state 3: 500 on each axis, z between −500 and 500.
- **The pick-up reach** (the HP's +0x48) is the sum, over the ship's blocks, of their `decogumiparam` record's short +0x12 (FUN_1401fb8b0 → FUN_1402064c0 → FUN_140225ce0).
- **A heal** (FUN_1401ffc60) gives (the HP's +0x30 / 100 + 1) × playerparam +0x64 (FUN_1402265e0: at least 1, to the maximum).
- **A medal** adds one to the result's +0x12 (FUN_140209940). FUN_140207c30 also counts medals in tens for its own sounds (0xf36b1 …).

## Changes

- `gummi::prize`: `Prize` with its states, a `Lcg` (×0x10dcd), and `Ship` (place, eye, reach):
  - start (the time, and the speed by depth);
  - fly out (slowing; then the goal and 450 frames at 40);
  - drift (speed by depth, tint / alpha, the plane and the time, the pick-up reach);
  - home (speed +1 a frame to 20, collected within 30).
- `gummi::ship`: `PlayerParam::heal` (+0x64) and `Hp::heal`.
- `data::gummi_table::blueprint_stat`: a stat summed over a blueprint's blocks, with the record size taken from the file.
- `gummi_flight`:
  - the pick-up reach from the ship's blueprint;
  - each kill's prizes (and 3:135's) made at the enemy's place in the rail's frame, 256 at most at once;
  - each frame the prizes run;
  - a medal adds to the medals and plays #71; a heal heals the ship and plays #72;
  - `gummi_prize_collected` is logged;
  - the result line carries the medals (its fifth field).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p data -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1-1 autoplay flight (`g42`) | PASS: the ship's pick-up reach is 0 (planset entry 0's blocks have none), so the margin of 80 is the reach. 24 kills dropped 46 medals and no heals; 20 were collected (+1 medal each), and #71 played 17 times (3 dropped at the voice cap) |
| Heals collected in a run | NOT RUN (this stage's enemies drop none) |
| Prizes drawn | NOT RUN: not built (the flight draws no shots or prizes yet) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The view's frame is taken as the rail's: the ship's offset lives there.
- [I] The prize generator's first value is 1. DAT_140783ca0's seed was not traced.
- [I] The heal factor's +0x30 stat is taken as 0 (factor 1).
- The pool's size, taken as 272 (256 in flight), is FUN_14020dea0's 0x110 (T868).
- [U] The ship's share that trades kinds (FUN_140225e20 / FUN_140226080) and the special homing reach (flag 8, state 3) are not built.
- [U] The four-place trail and FUN_140207c30's medal-ten sounds are not built.

## Verdict

PASS for the slice: the prizes run, are collected, count as medals and play their sound. They are not drawn.

## Next

#142:
- drawing the prizes (and the shots);
- the heal factor's stat;
- the medal-ten sounds;
- the hit effect.
