# T381 — The 1.0 sandbox: title, Continue, every world, no story flags

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread (the 1.0 update post: "the game just putting you in the title sequence instantly like a normal game ... just have a Continue button, and it drops you in the world map with every world accessible with all enemy spawns"; then "no story flags at all"). Gate: development of the launch flow and the field's spawns; no final gate is inferred. Prerequisites: T328, T347, T269-T273. Build identity: branch `claude/project-thread-w5rya3` from local `main` at `c9fea04` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): runs under `%USERPROFILE%\kh2-1.0-out\` (`t5` title captures, `w1` world map, `L1t`/`L1w`/`L1r.jsonl` the launcher chain, `r-*.jsonl` and `ct1` field areas, `end.txt` the story-end program table, `img\img8.png` the title's row image).

## What was asked, and the reading taken

- A double-click starts the game, not a test list: the launcher only shows for the first-launch guide, the folder choice, a long folder scan or a problem.
- The title has one row, Continue. It goes to the world map with every world open.
- "No story flags at all": the game state sets none. The map's open state and each area's programs are read from the installed story tables, not from flags kept in the game.
- "All enemy spawns": every field area whose story ever places enemies has them.

## Changes

- `sandbox` (new): the switch. The launcher turns it on for its children (`KH2RW_SANDBOX`); `--sandbox` turns it on for a program started by hand.
- `launcher`: without `--tests` (or `KH2RW_TESTS`) a checked folder starts the title at once; the title's `Continue` hand-off starts the world map (`wm --all-worlds --field ...`); a closed game closes the launcher; Problem screens offer "Try again". With a remembered folder past the guide the window starts hidden. `kh2fm --tests` is the old test list. The first-launch guide, Steam library detection, browsing and drop-a-folder are unchanged.
- `visual::title`: `Action::Continue` and `continue_only`. The row is drawn from title.2ld's own art: the NEW GAME label's quads are replaced by the letters C O N T I N U E cut from its other labels (I and U from SQUARE ENIX, scaled to the rows' cap height), and the other rows' band is not drawn. [rewrite design: title.2ld has no Continue label.]
- `Progress::open_sandbox`: runs `finish_story` on a copy and takes from it only the map/battle/event program table, the arif sets, the world map state, the areas seen and the ship stage; the flags stay clear. It also keeps every battle program the flag scripts wrote per area, in order (`sandbox_battles`).
- `AreaSource::open`: in the sandbox, no story range is set and `open_sandbox` runs. `AreaSource::load`: an area whose story-end battle program places no enemy (objentry types 4 and 21) takes the latest battle program the story gave it that does.
- The world map in the sandbox skips its default story range and `finish_story`. Area enemies are on in the sandbox; story events are off.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| Unit tests `the_sandbox_takes_the_story_end_programs_and_sets_no_flag`, `the_continue_row_replaces_the_new_game_label_and_drops_the_other_rows` (generated data) | PASS |
| Title, `--sandbox --autoplay` (`t5`) | PASS by eye: one row reading CONTINUE in the title's letters; decide leaves with `Continue` at tick 780, hand-off at 1032 |
| World map, `--sandbox --all-worlds` (`w1`) | PASS: 12 symbols drawn, landing grid opens, the landing targets tt area 9 |
| Launcher with no arguments, chain on (`L1`) | PASS: no launcher window; title (Continue), map, field in tt area 9 with `"flags":0`; the launcher closed with the room, exit 0, 69 s |
| Story-end programs (`end.txt`) against the areas that ever place ordinary enemies (137) | 93 have enemies at the story's end; with the fallback every area with an enemy-placing battle program gets one (hb08 2, al00 10, tt13 7, bb06 10 checked by log) |
| Beast's Castle entrance hall, `--enemy-combat-tour` (`ct1`) | PASS: Dragoons and Dusks pop in from group points as Sora enters their zones and fight |
| A person clicking through it | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- `finish_story` sets each world's flags in number order. A real playthrough interleaves worlds, so the story-end table may differ from a real cleared save for some areas. No cleared save exists on this PC to compare (#82).
- The fallback to the latest enemy-placing battle program is a rewrite rule. In the finished game those 44 areas may be empty.
- Sora starts the sandbox with the blank save's stats (level 1, 20 HP); the enemies use the area's battle level, 0 with no flags set.
- The I and U of CONTINUE are scaled from a smaller line and look slightly lighter than the other letters.

## Verdict

PASS for the flow and the spawns as described; the sandbox's content choices are rewrite design.

## Next

T382 (spawn arguments, the final Xemnas), the boss fights page, performance.
