# T1087 — The Coliseum rounds' prizes are made, drawn and fly to Sora (#197)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T550-T558 (the
cup rounds and their scoring, `boss::colosseum_kill`), T709 (the prizes' flight), the Struggle orbs (their list
and drawing). Build identity: local `main` at `c34651b1` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag`
release build in a target folder outside the checkout (another thread's uncommitted made-cutscene edits were in
the working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at
each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g197p\`, `g197f\`, `g197h\`, `g197_desc.txt`, `g197_k.txt`); the object
table's PRIZE rows (the `object_dump` example); the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\col1`,
`col2` (logs, captures).

## What the game does

- The prize objects of type 0x16 are built by their sub type (FUN_1404129d0). Sub 13 is `PRIZE_COLOSSEUM`
  (objentry 0x859, `obj/PRIZE_COLOSSEUM.mdlx`). Its object (FUN_140414a70) is the singleton the kills use.
- A kill (FUN_1403dc170 -> FUN_140414b50) makes one small prize for each point of the prize row's nine counts
  (scaled by the drop rate, doubled in double-score mode). It then makes min(combo / 2, 6) big prizes. The
  points were already built (T550s).
- Each prize is made with its template (FUN_1403dc950):
  - The big template (0x1405d09a0) is group 0 with its centre 37.2 above the prize.
  - The small template (0x1405d09b0) is group 1 with its centre 21.7.
  - Both use se000 0x29 for a bounce and 0x2a for the pickup, as the Struggle orbs do.
  - The random velocity has the same spread as the field's prizes (x and z −20..20, up 20..40).
- Each tick (FUN_140414cc0), the prize falls and bounces (FUN_1404132d0). The singleton's callback (FUN_140414a10)
  then checks it. Once it has bounced (+0x40) and is falling again (+0x30), it starts the collected flight into
  Sora (FUN_140413650 mode 0).

## Changes

- `boss::colosseum_kill` returns the small and big counts with the points. The kill's scatter makes the prizes
  (`struggle_orbs::colosseum_spawn`) at the place the field's prizes start from. The log's `colosseum_points` gains
  `small` and `big`.
- The prizes share the Struggle orbs' list, marked by their model (`OrbModel`):
  - Each prize falls and bounces with the bounce sound.
  - After its first bounce, once it falls again, it flies into Sora with the pickup sound. Who is near does not
    matter.
  - A Struggle orb's centre comes from its template (`StruggleOrb::centre`).
- `obj/PRIZE_COLOSSEUM.mdlx`'s effect is read with the other prize models. The presenter takes its sprites when a
  Coliseum prize is first out, and draws each prize at its centre with group = template, as the Struggle orbs
  are drawn. The log records `colosseum_prize_model` and `colosseum_prizes_drawn`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| P&P Cup round 1 (`cup-he09-r1e.json`, `--enemy-combat-tour`, `KH2RW_STORY_EVENTS=1 KH2RW_AREA_ENEMIES=1`), `col1` | PASS. The kill at tick 1365 scores 3 and makes 3 small prizes. The model is read (`loaded`), and the prizes are drawn from 1380. They bounce at 1383-1388 (se 41) and take off for Sora at 1389-1395 (se 42); none is left by 1440 |
| The same run's capture at 1400 (`col2`) | PASS: a prize's sprite is seen in flight beside Sora |
| A big prize (combo of 2 or more at a kill) | NOT RUN: the tour's kills came with no combo |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The prizes' fall uses the field prizes' fall and bounce (gravity 0.408, half speed at a bounce). FUN_1404132d0's
  own constants (the template 0x1405cf9d0's −0.8) were not traced.
- A prize that comes to rest without bouncing would never fly. None did in the run.
- The flight's end applies nothing: the points are given as the prizes are made, as the exe does.

## Verdict

PASS at run level: the Coliseum rounds' small prizes are made at a kill, drawn from their own model, bounce and fly
to Sora. The big prizes use the same path and were not seen.

## Next task

Retry from the Coliseum's repeat-clear list (#197).
