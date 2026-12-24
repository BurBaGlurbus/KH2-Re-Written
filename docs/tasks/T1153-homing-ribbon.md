# T1153 — Gummi flight: the homing shot's ribbon is drawn, turned and kept in the rail's space (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the Gummi flight in the test room only; no gate moves. Prerequisites: T900-T903 (the flight's shots and their
effects), T1149 (the goal's white flash). Build identity: local `main` at `239192bf` plus this change, Rust 1.99.0
Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted
edits were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build,
validated at each run; the install was only read.

Private evidence (outside the checkout):
- a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\`):
  - FUN_1402217d0 (the homing shot's class), FUN_14023e270, FUN_140218330;
  - FUN_1401f0160, FUN_1402bebd0, FUN_1401e8a30 (the rail matrix and its inverse);
  - the ribbon program's space-2 update and draw;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\hr3`, `hr4` and `hr5` (`gummi.sh`, route 1-1). `hr3`
  and `hr5` used a temporary local patch that made every enemy shot a homing one; that patch is not in the change.

## What was left

The shots' code (T900): "0x25's program (241) the effect player lacks, so it is stepped and not shown."

## What the game does

- The homing shot's class (gb::ENEMY_HOMING, kind 0x25) starts its element at the shot. It then:
  - turns the element to the shot's direction, as pitch and yaw (FUN_14023e270 with FUN_140218330);
  - draws it at twice its size (a constant 2.0 times the instance scale);
  - gives the instance a list of two matrices (FUN_1401f0160): the rail's matrix and its inverse, which the rail
    writes each tick.
- The element's ribbon (program 241) is in space 2:
  - each new sample is taken through the instance's world matrix, then through list entry 1 (the rail's inverse),
    so the trail is kept in the rail's own space;
  - the draw puts the samples through list entry 0 (the rail's matrix) and then the view.
- So the trail stays behind the shot while the whole course moves with the rail.

## Changes

- `effect::ribbon`: space 2 reads the instance's list. A sample is placed through entry 1, and the draw goes
  through entry 0 and then the view. With no list, the old behaviour is kept (samples in world space, drawn through
  the view).
- `gummi_flight::fx`: a homing shot's element:
  - is turned to the shot's direction as it starts;
  - is drawn at twice its size;
  - gets the rail's matrix and its inverse as its list each tick.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p effect --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Route 1-1 with every enemy shot made a homing one, with the change (`hr3`) | PASS. Each homing shot draws a long trail behind it, which moves with the course |
| The same without the change (`hr5`) | The trails are not drawn (the before picture) |
| Route 1-1 as it is (`hr4`) | PASS. No homing shot is fired; the other shots are drawn as before |
| A route that fires homing shots on its own | NOT RUN. None of the routes surveyed (1-1 to 4-1, 5-3 to 9-3, EX 9-3) fires one |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The turn is set once, as the shot starts. Whether the game turns the element again as the shot steers was not
  traced.
- How the homing shot itself moves was not compared.
- Other classes that give their instances the same list (likely the ship's own missiles) are not done.

## Verdict

PASS for the change: the homing shot's ribbon is drawn, turned to the shot and kept in the rail's space.

## Next task

#142: the rank and item HUD, the Gummi menus, and the other classes that use the rail's list.
