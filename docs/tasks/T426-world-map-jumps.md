# T426 — Kind 4 jumps: the world map after an event, and its special places

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("yes do all of that", keeping #25 open to finish it). Issue #25 (jump kind 4's special targets). Gate: development of the story in the test room; no final gate is inferred.
Prerequisites: T423-T425, T214. Build identity: branch `issue-25-kind4` from local `main` at `d38a8bc` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\issues-20261106\out\d21\1403a46e0_FUN_1403a46e0.c` and `140154e20_FUN_140154e20.c`; `research\issues-20261101\events\ard_tt.txt`; run `k1` under `%USERPROFILE%\kh2-issues-out\i25\`.

## What the executable does

FUN_1403a46e0's kind 4:
- With flag 0x1071 set, 0x1072 clear and one of 0x140f, 0x1822 or 0x200b set, the target is world 4 with area and entrance 0xff.
- Otherwise, with 0x8cd clear and 0x3834 or 0x1c1c set, the target is program 0x40 of world 0x12. Either target then passes the 0x7a redirect like any other.
- Otherwise there's no target, and FUN_140154e20 opens the world map beside the record's world, using `DAT_142a0ffc0` if it holds one. The fade mode is forced to 1.

In tt the two kind-4 entries play an event first: 901 (tt02 program 71) and 810 (tt28).

## Changes

- `AreaSource`'s entry and signal jumps resolve kind 4's program-0x40 place before the redirect (`world_map_place`).
- `story_events`: a kind-4 jump with no event goes to the world map as a gate's does (`game_save::jump_to_world_map`). With an event, the event program gets `--then-map <field config>` and a hand-off save at the map's entrance beside the world, and it starts the world map when the event ends (`cutscene`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS apart from the wall-clock test `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time`, which fails in full runs on this PC while other programs run; `source/visual` has no change here |
| tt02 program 71 with `KH2RW_STORY_EVENTS=1`, release (`k1`) | PASS: the arrival's signal 0 fired 0x8ae's entry, event `tt:2:901` with `then_map`, the save set to world 15 area 0 entrance 1 (the map beside Twilight Town). An unattended run stops at the hand-over |
| The event program starting the map in one chain, or the program-0x40 place, in a run | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- World 4 with area and entrance 0xff isn't built: what FUN_140152be0 does with area 0xff isn't traced, so the world map stays for it [U].
- `DAT_142a0ffc0`, the world the map remembers, isn't kept.
- Jump kinds 5 (menu 0xf, FUN_1402e4950) and 6 (FUN_140154dd0, which ends the current game mode) are not built.

## Verdict

PASS for the world-map jumps.

## Next

#25: kinds 5 and 6, and a whole chain played through.
