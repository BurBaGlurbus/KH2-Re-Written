# T595 — The ending's questions in the game's window art, the BATTLE REPORT's own entry animation

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #180. Gate: development of the
ending screen; no final gate is inferred. Prerequisites: T500 (story, movies, Theater, ending; its four passes on
#180). Build identity: detached worktree from local `main` `19d99988`, package 0.1.2. Source: the selected Steam
KH2FM build (Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t595\`
(`ending-dialogs-spec.md`; decompiles `d1`, `d2`; table dump `data1.txt`; logs `logs\`), with the T500 notes in
`research\story-20261107\ending\` (`ending-spec.md`, `layd.txt`, `d1`..`d4`). Plain Ghidra 12.1.4 headless on a
private read-only project copy (`ghidra-kh2-t595`), no MCP. Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t595\`
(`ok1`, `end1`, `yes1`, `final`, `chain1`, `ev140`, `ev140b`, `fight1`..`fight5`, each with its `.err` / `.out`
or `.jsonl`).

## What the executable does

- **Which art.** FUN_140300620 (SpriteMessage), FUN_1402eb960 (through FUN_1402f74a0), FUN_1402f6610 (glove)
  and FUN_1402faf40 (LightCur) take the layout's sequence and image as their third and fourth arguments. The
  report's texts are `ending.2ld` sequence 1 on image 1; the questions, their items, the glove and the LightCur
  are sequence 0 on image 0. T500 took groups 0xa/0xc/0xb for the window; they are the LightCur's (table
  0x1405bbad8: start 10, close 12, then 11).
- **The question (FUN_14031b020).** The text is a SpriteMessage on group 4 → 5 (prio 0x753d, centred, no group
  position): group 4 is the window and its frame flipping open over 16 frames, with the text's anchor; group 6
  closes it. Its items come from FUN_1402eb960 with table 0x1405bbad0: a row appears on 1, closes on 3, rests on
  2, or on 0 under the cursor. OK is 0x9fcf; No (0x9fd1) is row 0 and Yes (0x9fd0) row 1. Each row is a child of
  the text at the text group's (LightPositionX, TextPositionY), stepped by the row group's pitch (−130, so Yes
  sits left of No). RIGHT steps back and LEFT on (FUN_1402f8eb0(list, 0x80, 0x40)); OK only decides, No / Yes
  also cancels (the masks FUN_1402eb960 and FUN_14031b020 clear).
- **The answer (FUN_14031b220).** A press before row 0 settles skips the opening; row 0 or cancel maps to 0,
  row 1 to 1; Save always accepts, End Game accepts only Yes. The box closes on 6, the rows on 3; once both are
  gone an accepted answer leaves, else the prompt returns.
- **Glove and LightCur (FUN_14031be80).** Once the rows settle the glove (group 8) and the LightCur (10 → 11,
  prio 0x754a) attach to the cursor row; a cursor change rests every row and re-attaches both; closing removes
  them (FUN_1402f6780, FUN_1402fb040).
- **The report's entry (FUN_14031c410).** Title 1 → 2, hint 7 → 8, labels 4 → 5 (stepped by the group's pitch),
  values on 10 as children of their labels (so they take the label's alpha), right-aligned at the label group's
  (204, 20). Each clears flag 8 (FUN_1401672c0), so the text takes the animation's whole colour: the title
  cyan, the values yellow. The entry groups are code-free layout data: the title fades in over frames 600–680,
  the labels over 780–960, the hint's bar slides up over 1200–1230. Input waits for the hint to reach group 8.

## Changes

- `main::ending`: the report is a `sprite_player::Sprites` of sequence 1 playing the entry groups; the questions
  are a second `Sprites` of sequence 0 (box, rows, glove, LightCur) with FUN_14031b220's list, sounds and
  outcomes; the hint's button icons draw from the font's icon plane. The hand-placed text, the plain shade and
  the 240-tick input wait are gone.
- Unattended checks: `--capture <png> [--at <tick>]` (repeatable), `--autoplay-keys decide,back,left,right,none`
  (one per 40 ticks from `--autoplay`), `--quit-at <tick>`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS (every binary; the known-flaky `frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` passed this time) |
| Smoke `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| New unit tests: OK only decides; No / Yes steps both ways, wraps, cancels; the autoplay keys | PASS |
| Entry animation (`ok1`, captures at 300..1300) | PASS: no text before 600, the title fading in at 720, labels and values up by 1000, the hint bar sliding at 1225, all held at 1300 |
| Save question (`ok1`, 1328..1375) | PASS: the window flips open, INFORMATION text, OK row with the glove and LightCur |
| End Game question (`end1`) | PASS: QUESTION text, Yes left and No right with the cursor on No; LEFT moves to Yes with the orb gliding; RIGHT back; cancel closes the box and the prompt returns |
| Yes leaves (`yes1`) | PASS: the box closes and the part ends on its own (~1500 ticks, before `--quit-at 1800`) |
| Event into the ending (`chain1`: `event … --event es:0:999 --ending`) | PASS: `sec` played to its end and the ending loaded in the same window |
| The eh20 fight won into the chain (second pass, `fight1`..`fight5`) | PASS in `fight5`: see "Second pass" |
| The title after Save (`--save-clear`, the save menu, the title's result) | NOT RUN: a run started outside the launcher has no hand-over flow, so `handoff_with("Title")` does nothing and the part ends |
| By hand, or against the installed game | NOT RUN |

## Second pass: the last fight into the ending (2026-11-11)

One unattended chain: `room … t595-eh20.json` (eh20, programs map 0, btl 74, evt 74) with `--enemy-combat-tour`,
`KH2RW_AREA_ENEMIES=1 KH2RW_ENEMY_BOSSES=1 KH2RW_TOUR_LOW=600 KH2RW_STORY_EVENTS=1 KH2RW_CHAIN=1
KH2RW_EVENT_SKIP_AT=120` and the ending's checks passed through `KH2RW_CHAIN_ARGS_ENDING` (autoplay decide twice,
captures, quit at 1500). The handed-over save was backed up first and put back after.

- `fight1`: EH20_MS113 cleared at tick 1842, signal 7 picked evt 74's entry (flag 0x4841, `eh_event_140`, jump
  es program 51), `ending_chain` started, but the room ended with code 1: a tour that has not reached its end
  exits as a failure, and the host only hands over on a successful exit. Fixed: a chain test's pending
  hand-over (`KH2RW_CHAIN` and `host::next_pending`) ends the tour as a success.
- `fight2`: the event part then rejected `eh_event_140` whole: its `event/effect/eh_event_140.pax` holds a
  texture outside the PSMT8 profile the DPD reader takes. Fixed: an event PAX the reader cannot decode is left
  out with a log line (`ev140b`: the event plays, its PAX effects not drawn).
- `fight3`, `fight4`: the tour did not land the last blow (Xemnas takes 0 damage outside his laser phase, which
  came at tick 7654 in `fight4`); no clear in 6000 / 9000 ticks.
- `fight5`: PASS from the fight to the clear data. Clear at 1842 → `eh_event_140` → `es_event_995` → `es_event_998`
  (`ena`, the staff roll) → the ending (Standard picture, the report, the OK question captured) → OK → the
  hand-over save holds flags 0x4841, 0x4848, 0x4849 and the place eh18 entrance 99 (`handoff-after.sav`). `sec`
  did not play: the image lacks its flags (0x1077, 0x2449, 0x2c3d). Each event was skipped at frame 120 by the
  new tour aid.
- Where it stops: after Save the part ends; the title with the save menu and its result was not reached in this
  run (no launcher flow).

New in this pass: `KH2RW_EVENT_SKIP_AT=<frame>` [tour aid] in the event part (Skip Scene at that frame), the
tour exit rule above, and the PAX fallback.

## Uncertainty

- The glove's own priority (DAT_140bee6d8 per slot) is not read; 0x754a is used, as in the New Game dialog.
- "Completion of Jiminy's Journal" runs a little past its label bar at the group's size 14; no width clamp was
  found (the text's +0x218 / +0x21c are 0 here) and it was not compared with the game.
- Layout frames are taken as one per 60 Hz tick, as in the other menus [I]; the report then takes about 20 s to
  accept input.
- The wipe into the save menu and the pause-menu-hosted ("wiped") variant are not ported.
- Which texture of `eh_event_140.pax` is outside the profile (format or size) was not looked at; the event plays
  without its PAX effects.
- The tour wins the last fight only some runs (2 of 5 here).

## Verdict

PASS for the change: the questions use `ending.2ld`'s own window, rows, glove and LightCur, and the report's
texts play their layout entry groups; both checked in captures. No hand play and no side-by-side.

## Next

#180: the title after Save (the launcher's flow, `--save-clear`, the save menu and the title's result) in one
run; `eh_event_140.pax`'s texture. A side-by-side remains unrun.
