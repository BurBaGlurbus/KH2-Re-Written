# T1141 — Gummi flight: the HP gauge's hit groups (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the Gummi flight HUD only; no gate moves. Prerequisites: T900 (the flight HUD's gauge). Build identity: local
`main` at `dd5427f5` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside
the checkout (another thread's uncommitted edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g142h1\`, `g142h3\`, `gg1\` .. `gg5\`, `fd1.txt`: FUN_140235cd0, FUN_1401ffdb0,
FUN_1401ffa80, FUN_1401fd1e0, FUN_140225f00); a one-off dump of MENU_GAUGE's groups 0x21..0x28 from a temporary build
(`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\g142dump2.err`); the runs `g142hit1`, `g142hit2` there.

## What was left

The gauge's header listed as not built "the second part's groups 0x23..0x25 (FUN_1401ffdb0, not traced)".

## What the game does

- FUN_1401fd1e0 state 2 turns a hit's flag into a flag that lasts one update; FUN_1401ffdb0 reads it.
- FUN_140235cd0, the gauge's frame, plays a group on its second part (+0x10) while that flag is up. The group depends on
  the hit's kind (FUN_1401ffa80, the HP's +0x50): 0x25 for kind 2 (light), 0x24 for kind 3, 0x23 for kind 4 (heavy).
- Each frame, a part whose group has run out goes back to its loop: 0x22, 0x28 or 0x2b.
- In the data, 0x23..0x25 play once (60, 45 and 30 frames). They show only the dark centre disc, with bounce on, and
  without the loop's red pulse. The ring and bars follow that part's place, so the gauge shakes with it.

## Changes

- `gummi_hud::Numbers` takes the ship's hit count and its last hit's kind.
- `gauge_frame` plays the hit group on a new hit and sends each finished part back to its loop.
- `gummi_flight::hud` fills them from `Ship::hits_taken` and `Hp::kind`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main -p visual --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Route 1-1 autoplay. Hits at 1205 (kind 2) and 5971 (kind 3); shots at 1204..1232 and 5970..6010 (`g142hit2`) | PASS. Before each hit the centre pulses red. After it the centre is dark and the gauge shifts, through 1232 (kind 2) and 6010 (kind 3). By 1240 the loop's pulse is back (`g142hit1`) |
| A kind 4 hit (40% of the maximum or more) | NOT RUN: route 1-1's autoplay takes none |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The rewrite counts a hit in `Ship::hit` only. The game's flag may also be raised by paths the rewrite doesn't model,
  such as the shield's blocks.

## Verdict

PASS for the change: the gauge plays its hit group by the hit's kind.

## Next task

#142: the gauge's row of 0x1b parts (the ship's parts list), its SEQD 2 part and its 0x1d text part.
