# T1207: the game's title offers New Game and Sandbox

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1207 |
| **Gate** | P11 story progression (#189); 1.1 title flow |
| **Owner** | Claude for burba |
| **Prerequisites** | T381 (sandbox title), T1040 / T1205 (New Game image and story mode) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 50a77a1e |

## Request

burba, 2026-12-07: "add a new button in the title screen thats called new
game and it tries to start the game exactly like the original. change
continue button to sandbox".

## Change

The title the launcher starts (the sandbox title) now has four rows on the
original four-row (Theater) layout, so its own cursor scenes light them:

1. NEW GAME: the original label and the original flow. It opens the New
   Game dialog (difficulty, vibration, confirm page; FUN_1402b7420), then
   plays the New Game sound and leaves as the original does. On confirm the
   process leaves the sandbox (`sandbox::disable`) and turns story mode on
   with the fresh image (`story::new_game`, T1205 applies its difficulty
   and config). The hand-over is the existing "NewGame" flow: the room at
   tt01, entrance 0, programs 52, story events on, event 100 first.
2. SANDBOX: the old Continue row (LOAD's place): the sandbox world map, as
   before.
3. CUTSCENES (THEATER's place) and 4. MODS (BACK's place), as before.

SANDBOX and CUTSCENES are spelled from title.2ld image 8's own letters
(S and X from the SQUARE ENIX line, the rest from the row labels), the way
T381 spelled CONTINUE. The THEATER label's band starts a texel above its
letters (80, not 81), so CUTSCENES is set one texel lower there.

A title started again later (a save point's Title Screen) clears the New
Game marks (`sandbox::restore`, `story::disable`), so its rows are the
sandbox title's again and Sandbox runs without story mode.

## Evidence (private, outside the checkout)

`%USERPROFILE%\kh2-story-flags-out\`: `title2`, `title4` (title captures,
four rows, cursor on row 3), `ng1` + `ng1.out` (whole game from the
launcher: New Game reached tt01 with `story_event` tt:1:100 and the `opn`
movie), `sb1` + `sb1.out` (whole game: Sandbox reached the world map with
every symbol open and no story).

## Checks

| Check | Result |
| --- | --- |
| cargo build (release) | PASS |
| fmt on the changed files | PASS |
| Title captures: NEW GAME / SANDBOX / CUTSCENES / MODS, cursor on each | PASS |
| Launcher > title > New Game > dialog > tt01, story event 100 starts | PASS (unattended chain run) |
| Launcher > title > Sandbox > sandbox world map | PASS (unattended chain run) |
| Title Screen from a story save point shows the sandbox title again | NOT RUN |
| Unit tests | NOT RUN (none cover the title rows) |

## Uncertainty

- The original title's rows are New Game, Load (and Theater), Back. This
  title keeps New Game first as the original does, but Load and Back are
  not on it (the sandbox title never had them).
- What follows event 100 is the story mode as T1040-T1205 left it; how far
  it plays is the story pass's business, not this task's.

## Verdict

PASS at run level for both rows.

## Next

Back to the story pass after Twilight Town Day 5 (#189).
