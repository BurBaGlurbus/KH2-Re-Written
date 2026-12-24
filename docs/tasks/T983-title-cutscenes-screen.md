# T983 — Title: a Cutscenes row with in-engine scenes and the movies [rewrite design]

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T983 |
| **Gate** | none (a rewrite-design screen, burba's request 2026-11-27) |
| **Owner** | Claude (cutscenes and sound thread) |
| **Prerequisites** | T500 (event player, movies, Theater), the sandbox title's Continue / Mods rows, the Mods screen's look |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-menu` off local main 28295058 |

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\` (`menu-a` .. `menu-d`, `mov-a`). Movie census: `list-44.txt` (`event_census --list 44`).

## What burba asked for

A new option on the main menu, under Continue, called "Cutscenes". It offers the in-engine cutscenes or the video cutscenes. While a video plays it can be paused, with the Skip Scene screen.

## Changes

- **`visual::title::continue_row`:** the sandbox title has three rows: CONTINUE (NEW GAME's place), CUTSCENES (LOAD's) and MODS (BACK's, the three-row layout's third row). They use the layout's own three cursor scenes.
  - CUTSCENES is spelled from image 8's letters, the same way CONTINUE and MODS are.
  - The band that hid the third row is gone, so MODS has its row bar.
- **`cutscene_menu` (new):** the Cutscenes screen, in the Mods screen's look.
  - "In-engine cutscenes" opens the game's own Theater (eventviewer.bar chapters and scenes, Play all) in its place.
  - "Video cutscenes" lists the 12 installed movies. Each one plays through the event whose 0x44 record plays it in the game:
    - opn tt01 100; me2 tt01 200; me3 tt21 300; me4 tt01 400; me6 tt01 600;
    - hca hb08 409; hcb hb02 416; mea hb05 421;
    - ena es00 998; sec es00 999; sec2 es00 993; lop es01 994.
  - Row titles name where each movie plays [rewrite design].
- **`theater::Screen::load(.., all)`:** in the sandbox every flag counts as set, so every chapter and scene is there. The title's own Theater row still follows the saved files.
- **`title`:**
  - the Theater loads in the sandbox too;
  - a movie pick hands off to the event part with `--cutscenes <row> --then-title`;
  - `--cutscenes-resume <row>` opens the screen again on that movie afterwards;
  - the sandbox title keeps its three-row layout even when a save has cleared the game.
- **`cutscene`:**
  - `--cutscenes <row>` goes back to the title with `--cutscenes-resume`;
  - the pad opens the pause list (Start) and uses it (D-pad, South to decide, East to cancel). The keys already did (Esc / Tab, arrows, Enter).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p visual -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `menu-a` (sandbox title, down, decide; screen presses) | PASS: the rows read CONTINUE / CUTSCENES / MODS; the screen opens on its two kinds; Video cutscenes lists the 12 movies (12 installed) |
| `menu-b` (cursor on MODS) | PASS: the third row has its bar and lights |
| `menu-c` (`--cutscenes-resume 2`) | PASS: the screen opens on the movie list at Twilight Town 2 |
| `menu-d` (In-engine cutscenes) | PASS: the Theater opens with every chapter named and available |
| `mov-a` (event tt:01:100 `--cutscenes 0`, scripted pause at frame 90) | PASS: Continue / Skip Scene over the movie; Continue resumes it (frame 200 capture). The run was cut by its 300 s timeout before the movie ended, so the hand-back to the title was not seen |
| A movie picked from the screen in the game's own window, and back | NOT RUN (unattended runs do not chain parts) |
| Pad presses in the pause list | NOT RUN |

## Uncertainty

- The resumed screen opens at once, over the title's intro.
- Theater scenes are resolved with every flag set. Where an area's event program picks by flags, it is the pick of a file that has seen everything.

## Verdict

PASS at build and unattended-run level.
