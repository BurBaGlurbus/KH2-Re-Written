# T1093 — Agrabah's carpet pages (`al_ca.2ld`, signal 0x81) (#194)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: presentation in the test room only; no final gameplay acceptance is inferred. Prerequisites: T453 (the world
screens and their signal routing), T490 (the carpet spec's first look at `al_ca`). Build identity: local `main` at
`55136063` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted made-cutscene edits were in the working tree; this change touches none of
their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g194a\` FUN_1403199a0 / FUN_140319a70 / FUN_140319640 / FUN_140319fb0 /
FUN_140319e70 / FUN_140319930 / FUN_1402eb740, `g194c\` FUN_140300790 / FUN_1402ec250, `g194_data.txt` the tables
at 0x1405bba9c and 0x140744960); the research examples `reaction_inventory`, `ard_sets` (al00..al17) and
`message_find` (run, not changed); the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\alca1`, `alca2`
(logs, captures, `alca*-sheet.png`).

## What the game does

- Signal 0x81 is the world screens' tenth entry (table 0x1405ba140), FUN_1403199a0. It is raised by command 413
  "Examine" (execute 0x7f, argument 129). The one placement carrying that reaction is an F_EX000 in al14.
- The screen (FUN_140319a70) is not a list: it is a page player on `al_ca.2ld`'s layout.
  - Its scene list is the opening (0), then for each menu flag 0x3c, 0x3d, 0x3e that is set, that page's in, idle
    and out scenes ((2, 3, 4), (5, 6, 7), (8, 9, 10)), then the close (1).
  - Whenever no next scene is queued, the list's next one is queued (FUN_140319fb0).
  - On a page's idle scene, Decide plays the decide sound (FUN_1402eb740(2, 1)) and switches to the queued out at
    once (FUN_1402ec250).
  - The close scene ending closes the screen.
- The prompt (FUN_140319e70) is a SEQD 0 sprite, groups 0xd then 0xe:
  - It reads al bar 0x1004 "Next", or 0x1005 "End" on the last page.
  - It closes with group 0xf when the last page's out starts.
  - Its alignment is the group's TextPositionX % 10 (FUN_140300790).
- There is no glove (no hand is made).

## Changes

- `world_menu::PagesMenu` (signal 0x81, `Kind::Pages`): the scene list, the queueing, Decide on a page's idle, the
  prompt and its close, as above.
- `world_menu_room` loads `al_ca.2ld` with the al bar. With signal 0x81 now a world screen's, al14's Examine
  placement becomes a gate, as the other world screens' do (`places::gates`).
- `KH2RW_TOUR_MENU_FLAGS=<hex>,...`: a tour can open a screen with menu flags set that its room's story has not set.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| al14 with the pages opened at 200 (`minigame-al14.json`, `KH2RW_TOUR_WORLD_MENU=200:81`, `KH2RW_TOUR_MENU_FLAGS=3c,3d,3e`), Decide at 330, 400, 470 (`--party-camp-tour` keys), `alca1`, `alca2` | PASS. The three pages play in turn, each holding on its idle until Decide (decide sound at 331, 401, 471). The prompt reads "Next" on pages 1 and 2 (capture 320) and "End" on page 3 (capture 462). It is gone as the last page leaves (capture 500), and the screen closes at 537. The runs' exit code 1 is the camp tour's own end check (the camp was never opened) |
| The Examine gate in al14 taken by hand | NOT RUN: the escape room's spawned program has no gate (`gates: []`); the F_EX000 placement's set was not loaded in this run |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Which program of al14 places the Examine F_EX000, and when the story sets menu flags 0x3c..0x3e (presumably the
  escape's script), were not traced.
- The prompt's sprite priority (0x753c) is used only to order it among the screen's own sprites.

## Verdict

PASS at run level: the carpet pages open on signal 0x81, play their pages and close.

## Next task

The rest of #194: getting off the field carpet (no traced code path; T1092).
