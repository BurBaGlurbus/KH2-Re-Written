# T1088 — Retry from the Coliseum's repeat-clear list, and the ceremony's notices (#197)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T557 (the
Quit / Retry list), T558 (the ceremony's gifts), T1086 (the gifts' notice). Build identity: local `main` at
`576bee10` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted made-cutscene edits were in the working tree; this change touches none of
their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\retry1`,
`retry2`, `cer1`, `cer2` (logs, captures).

## What was wrong

T557 left Retry NOT RUN. An unattended run could not reach it: `KH2RW_MISSION_CHOICE` gave its down presses
only as presses, but the list moves its cursor on the repeat mask. Every unattended pick was therefore the first
row, Quit (`retry1`: one down asked for, result 4 picked).

## Changes

- `mission_choice`: an unattended press is given as both the press and the repeat, so the downs move the cursor.
  A player's pad is read as before.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on `mission_choice.rs` | PASS |
| `perf-diag` release build | PASS |
| Titan Cup round 10 cleared again (`cup-he09-titan10-again.json`, `KH2RW_STORY_EVENTS=1 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_SIGNAL=300:2 KH2RW_MISSION_CHOICE=1400:1`, `--autoplay`), `retry2` | PASS. The list opens at 1322 with Quit / Retry. Retry (result 3) is picked at 1404 and raises 0x8b, with reset kind 12 and the world work cleared. The cup's he09 entrance 1 loads with program 191, HE_COLOSSEUM_3 starts again, and the first round's set (`b_c1`, two M_EX600) is placed in place of round 10's Hercules (`b_c0`). The score reads 0 (capture 1780). Before the change (`retry1`) the same run picked Quit |
| Titan Cup round 10's first clear (`cup-he09-titan10e.json`, same signals), `cer1`/`cer2` | PASS. Flag 0x1841, then he13. Its arrival entry gives rows 514 (item 145) and 541 (item 39), and its event 302 is not started in the unattended run. The two notices show from 379 (se #10): "Genji Shield" with its picture and description (capture 395). Each confirms (#24, at 401 and 441) |
| The ceremony's notices after event 302 plays (one-window host) | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The Retry run started from a round-10 room with the cup's flag set. The cup's later rounds after the Retry were
  not played.
- Seen in passing: round 10's Hercules now draws with his textures (T557 noted a white silhouette).

## Verdict

PASS at run level: Retry starts the cup again from its first round, and the ceremony's prizes show their notices.

## Next task

Next open issue.
