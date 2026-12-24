# T1131 — Gummi flight: the rank during the flight and the HUD's rank-up (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: Gummi flight rules and presentation only; no gate moves. Prerequisites: T1130 (the flight HUD's gauge),
`gummi::rules` (rank steps, rank.bin kinds), `data::gummi_table::read_rank`. Build identity: local `main` at
`5f96eb92` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g142h6\` .. `g142h14\`, `g142rg\`, `g142v2\`, `g142r3.txt` .. `g142r6.txt`:
FUN_140207400, FUN_140207950, FUN_1402076f0, FUN_140209980, FUN_1402333b0, FUN_140232f30, FUN_140232fa0,
FUN_140211820 / FUN_140211b80 and the getters they call); the runs `%USERPROFILE%\kh2-issues-out\gummi-20261126\
rnk1` .. `rnk5`.

## What was left

#142: the flight never ranked. `gummi::rules` had the step but nothing called it, the flight handed back rank 0, and
the HUD's MENU_RANK was not built.

## What the game does

- FUN_140207950 picks the rank.bin row whose route (0..8) and level match the flight's; EX flights take the same
  row. FUN_1402076f0 starts the rank at 0.
- FUN_140207400, each frame: it waits until the ship plays (+0x5d8 = 2), then ranks until the goal (+0x5d8 = 3).
  It skips ranking while the saved record of this mission (FUN_1402c76f0) has +0x19 = 1 and +0x1d (cleared) = 0
  (FUN_140209980). The value is the row's kind: 0 the medal value, 1 ships destroyed, 2 the score. While the rank
  is below its top (6 below level 3, else 16) and the value reaches the current rank's threshold, the rank rises by
  one. Each rise starts MENU_RANK (FUN_1402333b0), and the first sets the result's rank-up (+0x1c, FUN_1402099a0).
- MENU_RANK (FUN_140232fa0) on SEQD 6 of the flight's sprite set, shifted 85 right:
  - a banner (0x10 when the rank-up flag was not yet set, else 0x11), with sound 0xf36d3;
  - the rank's picture (ranks 1..5 groups 4..0, higher ranks 5);
  - once the picture's place is off zero, ranks 7..16 add a number (0x12..0x1b) that follows the picture at the
    picture's alpha (its colour's alpha / 128).
  A new rise destroys the parts and starts again.

## Changes

- `gummi_flight`: `Rank` (row, skip, state, rank, rank-up, steps) and `update_rank`, FUN_140207400 on
  `gummi::rules::rank_step`. The row comes from `gumibattle/rank.bin`. The skip reads the save the world map hands
  over (`--load-image`). The result handed back carries the rank and the rank-up. Each rise logs `gummi_rank`.
- `world_map` (`--gummi-result`, `gummi_run`): the eighth field, rank-up, goes to the result panel.
- `visual::gummi_hud`: MENU_RANK (banner, picture, number) on each new rise.
- `[Tour aid]` `KH2RW_GUMMI_RANK_SHARE=<f>` multiplies the row's thresholds, so an unattended flight reaches the ranks.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Route 1, levels 1..3 on autoplay (`rnk1` .. `rnk3`) | PASS for the rows: level 1 ranks the medal value (10..30), level 2 ships destroyed (200..500), level 3 the score (500,000..4,300,000). Autoplay reaches none of them, so no rise |
| Level 3 with `KH2RW_GUMMI_RANK_SHARE=0.002` (`rnk4`, `rnk5`) | PASS. All 16 rises, one a frame at most, the first at 1166. Captures show "MISSION CLEAR" with E on the first rise, "RANK UP!" with D, S at rank 6, "S +1" at rank 7 (the number joins once the picture moves) and "S +10" at rank 16 |
| The world map's result panel with a flight's rank | NOT RUN: autoplay flights hand back nothing |
| The skip on an uncleared level-1 record | NOT RUN: autoplay flights have no save |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- MENU_RANK's close condition (state 3) needs its banner gone, which this code never sees, so the parts stay until
  the next rise or the HUD's end. They are kept the same way here; the groups end on their own.
- The rank prizes at the goal (FUN_140207400 state 2, FUN_1402082e0) are not run here; the world map's result
  handles the record.

## Verdict

PASS for the change: the flight ranks against rank.bin and shows each rise.

## Next task

#142: MENU_ITEM (the gummi block pick-ups it names are not in the flight yet), the gauge's remaining parts.
