# T1091 — Port Royal's helm: the ship marker, NEW marks and done marks on their places (#196)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: presentation in the test room only; no final gameplay acceptance is inferred. Prerequisites: T453 (the world
screens, the helm's list and pictures). Build identity: local `main` at `d5ac5b65` plus this change, Rust 1.99.0
Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted
made-cutscene edits were in the working tree; this change touches none of their files). Source: the selected Steam
KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g196a\` FUN_140318560 / FUN_140318c20 / FUN_140317310 / FUN_140319360,
`g196c\` FUN_14034b4c0, `g196_data.txt` the tables at 0x1405bb9c0..); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\helm1` (log, captures).

## What the game does

- The helm's open (FUN_140318c20) lays its marks with FUN_14034b4c0. Each mark is a sprite that sits on the back
  layout's prop for one destination. The prop is picked by the back's scene: in, out and idle each play their own
  flat group per destination (0x1405bb9c8: (3, 5, 4), (6, 8, 7), (9, 0xb, 0xa), (0xc, 0xe, 0xd)).
- The marks:
  - With flag 0x39 clear, SEQD 1 group 0x1a on destination 1 (The Black Pearl).
  - The ship marker, SEQD 1, on the place found through the story-flag table (0x1405bba78). Its group is
    0x15..0x18 by place with flag 0x78, else 0x1b..0x1e.
  - The done marks, SEQD 2 groups 0x19..0x1c, on each destination whose flag is set (0x74, 0x75).
  - The NEW marks, SEQD 2 group 0x17, on each listed destination whose seen bit (save+0x49d8, bit 8 + destination)
    is clear. The open then marks the current destination seen and turns its NEW mark to group 0x18.
- Cursor moves (FUN_140317310) do not touch the marks.

## Changes

- `world_menu::ShipMenu`:
  - lays the Black Pearl mark, the ship marker, the done marks and the NEW marks at the open;
  - each frame, places every mark on its destination's prop for the back's scene, with the prop's alpha. A mark
    whose prop is not shown is hidden.
  - The marks go once the back has gone at the exit. They were killed at the exit's start.
- The done marks were made only for listed destinations and drawn at the screen's origin. They now follow the
  exe's four rows, on their props.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p visual --all-targets --locked -- -D warnings`; `rustfmt --check` on `world_menu.rs` | PASS |
| `perf-diag` release build | PASS |
| The helm opened in ca01 (`t615-ca01-sea.json`, `KH2RW_TOUR_WORLD_MENU=200:76`, captures 215, 260, 330), `helm1` | PASS. At 330 (idle) The Black Pearl's ship sits mid-map with a NEW mark, and the ship marker and a NEW mark (the seen group) sit on Port Royal. At 260 (the map's in scene) the place props are not yet shown, and the marks are hidden with them. Before the change (`helm0`, 330) the map had no marks |
| The glove | NOT RUN: not built. The list's cursor is drawn by the shared list code (FUN_1402f6270), not traced |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The test room's story flags decide which marks show; a save with Port Royal's later flags was not used.
- The marks' sprites play their group with no idle group, as the open's call passes none.

## Verdict

PASS at run level: the helm's marks are laid and follow their places. The glove is still open.

## Next task

The rest of #196: the helm's glove, the Land of Dragons soldier model, the Space Paranoids terminal's extras.
