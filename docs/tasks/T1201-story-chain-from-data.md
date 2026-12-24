# T1201 — The whole story from the game's data: the story-chain walk, story-mode blocks, FUN_1403a46e0's rules in `Progress`

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator ("lets start work on putting all
story events, missions and flags into the game, use ghidra and openkh and the report to get it all ported"). Gate:
the story chain (#189, #25); no gate moves. Prerequisites: T344 (story events from the field), T500 (New Game start),
T813 (script progress flags), T1040..T1179 (Twilight Town's chain in runs), T1196/T1198 (dbg/ names). Build identity:
local `main` at `5838e816` plus this change, Rust 1.99.0 Windows MSVC. Source: the selected Steam KH2FM build,
validated by each census run; the install was only read.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-story-flags-out\` — `survey.md` (what exists, the gap
list), the census outputs `census1.txt` .. `census10.txt`, the tt10 ARD and four Day 5 mission BARs dumped by the
census, their script listings.

## Survey: what already existed

The brief's picture (New Game stops before tt07) was out of date. Already in the rewrite and not redone: the story
flag store with every 00progress flag-script op and FUN_14039afc0's tail (`area::progress`), the world flags (world map
event bits, queue, symbols, episodes, menu flags, `area::world_state`), the save-backed story state
(`test_room::game_save`), the area scripts' entries, set-on-load flags and missions (`area::script`), the field's story
events with jump kinds 1 to 6 (`test_room::story_events`, `main::area::places`), New Game's start (`main::story`), the
missions and their result signals (`test_room::boss`, `enemy` traps), and the developers' names (`data::debug_names`).
Runs in T1040..T1179 carried Twilight Town's chain to Day 5 (event 505).

## Change

- `area::story_chain`: a walk from New Game's start over the area entries with the rewrite's own `Progress` and
  `script::run`. Arrival (signal 0) entries fire as FUN_1403f61a0 fires them and their jumps are followed with
  FUN_1403a46e0's redirects; an entry with no jump raises 0x4c. Where the player would act, the walk guesses in a fixed
  order: a waiting entry of the place (it raises the signal), an area of the world whose arrival fires, a waiting
  entry elsewhere in the world, the world's first unset flag that opens an arrival, the world map's landing
  (FUN_1403e4190) or the first flag that opens one. `walk(.., until)` returns the story state before any hop. A
  development aid, not a game rule.
- `story_census` example (area crate): prints every hop with how it was reached, the developers' flag and program names,
  the flag-script ops not carried out, the flags the walk set itself and the signals it raised. Research modes
  `--entries`, `--setters`, `--dump-ard`, `--zz`.
- `Progress::wonders_redirect`, `Progress::world_map_redirect` (`MapRedirect`), `WONDERS_PROGRAM`: FUN_1403a46e0's rules
  moved from `main::area::places` so the field and the walk share one translation. `Progress::fresh`: a New Game copy
  of a loaded progress (same scripts, tables, `btlv` rows and 'dsa' list; world event 0 run).
- `AreaSource::open` no longer lifts the story's destination blocks in New Game's story (`crate::story::on()`): world
  0x10's flag table (FUN_1403a53a0) stands as in the game. Rooms and the sandbox outside the story keep every area open.

## Census result

| Check | Result |
|---|---|
| Walk from New Game | 772 hops to the ending (jump kind 5/6), 525 events, 16 worlds, 688 of 1453 story flags; 0.1 s |
| Flag-script ops not carried out | none |
| Flags the walk set itself | 21 (world starts, Torn Pages, a few TT steps); `--setters` finds a flag script (op 12) or an entry setting each one, so none is an exe-only write |
| Day 5 (tt10 program 122, event 506) | reached through FUN_1403a46e0's wonders redirect; nothing in the data jumps there |
| Signals the walk raised | mission results 7/8/15/16, talk/event rows 9..0xc, area exit 1, job boards 0x3c..0x41, world exit 0x21, 0x26/0x25 tutorial, 0x11 Port Royal medals, 0x2e/0x2f cups, 0xa1 Final Mix silhouettes, 0x52, 0x8b/0x8d minigames |
| `cargo clippy -p area --all-targets --locked -D warnings`, `cargo check -p main --locked` | PASS |
| A game run | NOT RUN |

## Uncertainty

- The walk's order of worlds and of player choices is a guess (lowest flag first); it takes side content (free jobs,
  Final Mix absent silhouettes) where the player may not. It shows which signals each hop needs, not that the field
  raises them in each world: only Twilight Town's were run (T1040..T1179).
- New Game's image has no Sora record, so `apply_game` still skips the chosen difficulty and vibration (open since
  T1040).

## Verdict

PASS at build and census level for the walk and the moved rules; the story-mode block change NOT RUN in game.

## Next

T1202: the F3 Warp page that puts any hop of the walk in the room (replayed from New Game).
