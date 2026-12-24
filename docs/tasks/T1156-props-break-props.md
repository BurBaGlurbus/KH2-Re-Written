# T1156 — A Blustery Rescue: a blown prop breaks another it runs into (#198)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the 100 Acre Wood minigames in the test room only; no gate moves. Prerequisites: T1148 (the props' knock
slide). Build identity: local `main` at `50d9c937` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release
build in a target folder outside the checkout (another thread's uncommitted edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout):
- a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\pk1`, `pk4`):
  - FUN_14055a520 (a prop is hit), FUN_1403d4960 (the push), FUN_14055aa30 (a prop's start);
- the props' objentry rows (a local, uncommitted change to the `objentry_row` example) and their collision tables
  (`collision_dump`);
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\pb1` .. `pb3` (`minigame-po06.json`,
  `KH2RW_POOH_TOUR=1`, `--autoplay`). `pb2` and `pb3` used temporary local patches that are not in the change: `pb2`
  logged each pair of near props and their weights; `pb3` also gave every prop a weight of at least 1.

## What was left

T1148: "Prop-prop branch (weight = MGIF row +0x18, both not sliding) not built."

## What the game does

- A prop's hit (FUN_14055a520) takes another branch when the attacker is itself a blown prop:
  - the object flag bit 27 is set and bit 7 is clear;
  - its +0xdd0 is below 0, which FUN_14055aa30 gives every prop and neither tornado spot.
- In that branch, nothing happens if:
  - either prop is sliding from a knock;
  - either prop's weight is 0 (the MGIF row's +0x18, read through the object's +0xd50 row);
  - the attacker is the lighter.
- Otherwise the victim breaks:
  - it plays its break motion and is marked done (+0xde8);
  - its hit count is not raised, and it throws no ring or prize;
  - it is pushed straight away from the attacker on the course plane with its own knock strength's size, for every
    prop kind. A negative strength gives it no direction (FUN_1403d4960).
- The shapes (collision tables, all in group 0, on by default):

  | Model | ATTACK (kind 6) | HIT (kind 2) |
  |---|---|---|
  | PO06_F_PO040 (0x65a) | radius 30 | radius 63 |
  | PO06_F_PO050 (0x65b) | radius 130 | radius 170 |
  | PO06_F_PO080 (0x65d, the pot) | none | radius 40 |
  | PO06_F_PO060_S (0x65c, the balloon) | none | none |

- The rows' weights in po06 are only 0 or 1.

## Changes

- `blustery_rescue`:
  - `BlownProp.weight` (the row's +0x18);
  - `prop_breaks_prop` (the three tests);
  - `PropKnock::bumped` (the push away from the attacker).
- `pooh_room`:
  - each prop's ATTACK sphere is read alongside its HIT sphere;
  - each frame, a prop's ATTACK sphere on another's HIT sphere breaks and pushes the victim when the rule allows;
  - the event `blustery_rescue_prop_bump` is logged.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p minigame --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| po06 with the tour and its hits (`pb1`) | PASS. No bump; the hits and knocks are as before |
| Which pairs touch, with their weights (`pb2`, logging patch) | Several props overlap. Each overlapping pair had a weight-0 prop in it, so none breaks |
| Every weight forced to at least 1 (`pb3`) | PASS for the path. Ten bumps between ticks 535 and 2041, each pushed away from its attacker (strength 30, or 15 for the pot), and each slide ends |
| A natural bump between two weight-1 props | NOT RUN: none happened in the runs |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The order in which the collision system hands over the pairs is not read. Here it goes by attacker, then by
  victim, in table order. So of two equal props, the first breaks the second, which is then sliding and can't break
  back.
- [I] Flag bit 7 is taken to mean the prop is gone. A broken prop takes no part here.
- [I] A touch is the sum of the two radii in the course plane, as for Sora's hits.

## Verdict

PASS for the change: a blown prop breaks a no-heavier prop it runs into and pushes it away. A natural bump was not
seen in the runs.

## Next task

#198: the state that switches on PO06_PLAYER's attack groups.
