# T1094 — Atlantica's song select (`lm_al.2ld`, signal 0x64) (#192)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: presentation in the test room only; no final gameplay acceptance is inferred. Prerequisites: T453 (the world
screens' row template and their signal routing), T462 (Atlantica's musicals). Build identity: local `main` at
`e99bf64c` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted made-cutscene edits were in the working tree; this change touches none of
their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g192b\` .. `g192f\` FUN_1403164c0 / FUN_140316890 / FUN_1403169d0 /
FUN_140315b70 / FUN_1403159b0 / FUN_140315f60 / FUN_140316f40 / FUN_14036bad0, `g192_tab.txt` / `g192_menus.txt` the
tables at 0x1405bb7a0.. and 0x1405ba020); the research example `message_find` (run, not changed); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\lmal1`, `lmal2` (logs, captures, `lmal1-sheet.png`).

## What the game does

- Signal 0x64 is a world screen's (table 0x1405ba140), `lm_al.2ld` on the lm bar: "Musical Album". It is the row
  template the other world screens use, with its own tables.
  - Five songs. Swim This Way is always listed and is the default; the other four need menu flags 0x1d, 0x1e, 0x1f,
    0x20 in turn.
  - Each song has its picture (in, out, idle) and three info lines. The footer reads "Select a song.", and on the
    Yes / No confirm "Perform this song?".
  - The info window's lines and footer are layout groups (0x33..0x3b) and (0x1f..0x21). The title text is blank.
  - The opening sound is 12022.
- The NEW badges are block 6 of the seen bits (save+0x49d8, bit 48 + song) in groups 0x23 (new) and 0x22 (seen).
  The song under the cursor is marked seen (FUN_140316f40).
- Yes raises the song's answer (0x3c..0x40) as the other screens do. It also sets the song's menu flag
  (0x17..0x1b) when it is clear.

## Changes

- `world_menu::LM_AL`, opened by signal 0x64, on the row template.
- The row template's specs carry their own badge groups and, for this screen, the flags Yes sets.
- `world_menu_room` writes the flags a closed screen set to the save on the next frame (the camp's tick holds no
  area). The close event logs them.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| The song select opened in al14 at 200 (`minigame-al14.json`, `KH2RW_TOUR_WORLD_MENU=200:64`, `KH2RW_TOUR_MENU_FLAGS=1d,1e,1f,20`), Down 330, Decide 380, Right 430, Cancel 470, Decide 520, Decide 570 (`--party-camp-tour` keys), `lmal1` | PASS. "Musical Album" lists the five songs with NEW badges, and the opening sound 12022 plays. Down moves to Part of Your World: its picture, lines and seen badge follow. Decide opens Yes / No on No with "Perform this song?"; Right on No does nothing; Cancel and No go back to the list |
| Yes on Part of Your World (Down 330, Decide 380, Left 430, Decide 480), `lmal2` | PASS. The screen closes at 521 with answer 0x3d and menu flag 0x18 set |
| The answer starting the song in an Atlantica room | NOT RUN: no Atlantica room config; the screen was opened over al14 |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Which Atlantica placement or script raises signal 0x64 was not traced here.
- The flags Yes sets are written to the save one frame after the close.

## Verdict

PASS at run level: the song select opens, lists the songs the story has given, and answers with the chosen song.

## Next task

The rest of #192: the swim dash and dolphin triggers, the note prompts at the bone with their glyph, the rings'
countdown, GAUGE3 / GAUGE4, the field signals 0x12 / 99.
