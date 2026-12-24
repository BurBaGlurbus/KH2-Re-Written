# T1113 — The Gummi ship's hit effect and sound (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the Gummi flight only; no gate moves. Prerequisites: T871 (the flight's effect player), T902
(a hit's medal value), the 2026-11-26 Gummi handoff (element 1 named). Build identity: local `main` at `2e396b35` plus
this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another
thread's uncommitted edits were in the working tree; this change touches none of their files). Source: the selected
Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g142a\`: FUN_1401fd1e0, FUN_1401fdf90, FUN_1401ff340, FUN_1402c6e00); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\ghit1` and `ghit2` (route 1-1, autoplay) with `ghit2`'s captures.

## What was left

#142's handoff: "the ship's hit effect is element 1 ... it needs the ship's place or model". Its hit sound was listed
as not found.

## What the game does

- FUN_1401ff340, an enemy shot's hit: unless the ship is invincible (flags 0x400020 / 0x40010), it sets flag 1 on the
  ship (+0x140c) and lands the damage.
- The ship's next update (FUN_1401fd1e0, and FUN_1401fdf90 in its other state) clears flag 1, sets flag 2, and does
  three things:
  - takes the medal value off and adds the hit to the score (FUN_140207db0, FUN_140207a90; T902);
  - starts element 1 of `60gb_effect.bar`'s container (FUN_1402c6e00(container, 1, start, 1, 0, 0)), with the ship's
    matrix (+0x240) as the start's base;
  - sets flag 0x100000 when the HP's check FUN_140225df0 says so.
- Element 1 (`gumi_sys`) is unbound (flags 0). Its sound is 997026, so the hit sound is the element's own.

## Changes

- `gummi_flight`: each hit that lands queues the effect (`ship_hit_effects`).
- `gummi_flight::fx::ship_hit`: starts element 1 once per hit, each under its own handle. While it runs, its world is
  its own transform on the ship's base, every frame, so it follows the ship. Logged as `gummi_ship_hit_effect`.
  - The base is the ship's place on the rail (`ship.offset` in the rail frame) with the frame's axes.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Route 1-1 autoplay (`ghit2`, captures at 1203, 1208, 1214) | PASS. 6 hits, each with `gummi_ship_hit_effect` on the same tick, and sound 997026 found and played. At the first hit (1205), the ship's offset is (−180, −140) in the rail frame: up and to the left. At 1208 and 1214 the captures show electric bolts there, growing; at 1203 there are none |
| First version, unbound element left at the origin (`ghit1`) | FAIL, as found: the log's `at` was (0, 0, 0). Fixed by placing it on the ship's base each frame |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The flight draws no ship model, so the base has the rail frame's axes, without the ship's roll, bank or hit
  tilt. A ship turned in the installed game would turn its bolts with it.
- How FUN_1402c6e00 combines the start's base with the element's own transform was not read. It is taken as the
  element's transform first, then the base.
- Flag 0x100000 (FUN_140225df0) and what reads it are not built.

## Verdict

PASS for the change: a hit on the Gummi ship starts its hit effect and sound on the ship.

## Next task

#142: the HP gauge (MENU_GAUGE, needs a mask for its radial bars), MENU_RANK / MENU_ITEM, program 241, and the ship
model.
