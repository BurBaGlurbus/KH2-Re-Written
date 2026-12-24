# T1279: Cutscene first, one window for every hand-over

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1279 |
| **Gate** | P11 story progression (#189), presentation |
| **Owner** | Claude for burba |
| **Prerequisites** | T433 (one window host), T1207-T1210 (New Game, story entries) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 8ebc5885 plus this change |

## burba's reports

1. "When a cutscene happens the game loads first and for like 1 second you
   see in game then the cutscene plays. The cutscene needs to be first and
   in game shouldn't appear until you're actually supposed to be in game."
2. "When loading into world map or a world, the game window treats it as
   opening a new program ... I can see when the game doesn't cleanly fade
   out; it should be all in one thing."

## Causes

1. The field fired its arrival entry (signal 0) only once the area was
   fully up: `story_events::tick` waited for `transition.is_none()`, so the
   room's fade-in (the loading screen's 32-frame arrival fade, then the
   area's own 15-frame fade or iris) played first, with the HUD, and only
   then did the entry start its event and hand over to the event part.
   The original raises signal 0 as the area loads (FUN_140152cd0 ->
   FUN_1401561b0), before the screen opens, so the event comes first.
2. Inside the one process (T433) three things still looked like a new
   program:
   - every part renamed the window ("(event; rewrite)", "(world map;
     rewrite) | WASD ...", "(test room; quarantined source) | ..."), so the
     taskbar and title bar changed at each hand-over;
   - the window opened at 1280 x 720 for the launcher, title and world map
     and was resized to the player's Window Size only when the first field
     started (and every new room part set the size again);
   - a hand-over cut straight from the part's picture to the black loading
     screen unless the part had faded out itself (a field's event, the
     camp's World Map, others did not).

## Changes

- `story_events::tick`: as soon as the area has loaded (before its
  fade-in), `arrival_leaves` predicts whether the signal-0 entry will leave
  the field (an event it hands the screen to, or a jump straight away); if
  so the screen is held black (`loading_screen::hold`) until the hand-over.
  If the entry turns out not to leave (an unattended run that stops short
  of the event), the hold is let go and the field fades in as before.
  The entry still fires at the same tick as before.
- `loading_screen`: a held screen draws the full black over everything the
  part draws, HUD included; a new `set_leaving` black for the host's
  fade-out; developer check `KH2RW_FRAME_SHOTS=<dir>[:every]` (frames
  with part, load and black logged, screenshots every N frames).
- `host`: every hand-over fades the screen out over 30 frames (the
  world-level jump's fade, FUN_140152990 mode 1) with the leaving part
  standing still (its clock paused) while the next part already decodes;
  a part whose screen is already black is left at once. The window keeps
  the one title "Kingdom Hearts II Re:Written" (an extension's own title
  still shows). The window opens at the player's saved size and Screen
  Mode (`boot_window`), and `settings_room` remembers what was put on the
  window, so a new field no longer resizes it.
- `room_present::finish`: a field leaving from a black screen (a door's
  fade, a held arrival, a kind-6 fade) tells the host so it does not fade
  again.

## Paths checked for separate programs

In the game started from `KH2RW Launcher.exe` every hand-over (title,
New Game, Continue, Load, world map, landings, doors between worlds,
story events and movies, Gummi flight, ending, save point Title Screen)
goes through `save_files::start_next` / `host::handoff`, which stay in the
one process when the host runs. Still separate, left as they are:
- the developer test list (`--tests`), viewers and their chains
  (`launcher::spawn`), and `kh2fm sephiroth`: developer tools;
- the Mods screen's restart after mods change (`mods::screen::start_again`),
  which has to start the program again to apply them.

## Checks

- `cargo clippy -p main --locked --no-deps -- -D warnings` on the working
  copy: no finding in this change's files; two findings remain in other
  work in progress (`room_simulate.rs` argument count, `world_map/made.rs`
  closure), not this change's.
- Tests: no test in the trimmed suite covers the hand-over or the field's
  arrival; none run (NOT RUN). The check is the run below.
- Release launcher built with `tools/Build-Launcher.ps1` (build.bat's
  script).
- Unattended runs of the release build (`room`, `KH2RW_STORY_EVENTS=1
  KH2RW_CHAIN=1`, `KH2RW_FRAME_SHOTS` every 2 frames), private, in
  `kh2-handover-out`:
  - New Game image in Roxas's room (tt01), whose arrival plays event 401:
    before this change (an interim build where the hold still waited for
    the first tick) the field showed for 57 frames (`ng1-shots`, e.g.
    frame 140: the room's door); after it, all 61 field frames are black
    but for the loading heart (`ng2-shots`, frames 116-176, mean 0.0, the
    only lit box the heart's corner), then the event fades in from black
    (frames 342-382) and shows the scene (frame 400, Roxas asleep).
  - A door-style jump to another world (`KH2RW_TOUR_FIELD_JUMP`), which
    cut straight to the loading screen before: the field now fades to
    black over the HUD too (frames 347-370), loads, and the next field
    fades in over 32 frames (`fj3-shots`).
  - The arrival fade-in advances two frames per drawn frame at most: the
    slow first frames no longer skip it (frames 109-111 went 1.0 -> 0.66
    -> 0 before; now 32 steps).
- Not run: a person's play through New Game in the launcher (window
  title, size and Screen Mode kept across parts: by reading only; an
  unattended run keeps the default window), the save point's Title
  Screen, the world map's landing, the Gummi flight and the ending
  hand-overs (same host path, not run).

## Verdict

PASS at build, lint and unattended-run level for the arrival hold and the
hand-over fade-out; the window's title and size across parts PASS by
reading only, a person's run NOT RUN.

## Next

burba plays New Game from the launcher and says whether any field still
shows before a cutscene, and whether the window still looks like a new
program at any hand-over.
