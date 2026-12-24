# T1096 — Story mode places the area's enemies (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the test room's story mode only; no gameplay gate moves. Prerequisites: T1041 (the Sandlot's
first fight, which needed `KH2RW_AREA_ENEMIES=1`), T638 (area enemies). Build identity: local `main` at `66199e63`
plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout
(another thread's uncommitted made-cutscene edits were in the working tree; this change touches none of their
files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Evidence (outside the checkout): the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\st04` (log, captures,
`st04-sheet.png`), `st04b`, `st78b`, `st14`; T1040's mission decoder `%USERPROFILE%\kh2-story-out\dis.py` on the
TT04_MS107 / MS108 and TT14_MS109 scripts.

## What the game does

The field always makes its area's spawn sets as it enters (FUN_140152cd0 / FUN_140152f40, T638). The enemies are
not a mode that a game turns on.

## Changes

`area_enemies::enabled` is also on in story mode (`story_events::enabled`: New Game, or `KH2RW_STORY_EVENTS=1`), as it
already was in boss fights and the sandbox. `KH2RW_AREA_ENEMIES=1` still turns them on in other rooms.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched file | PASS |
| `perf-diag` release build | PASS |
| T1041's Sandlot run without `KH2RW_AREA_ENEMIES` (`story-tt04-77.json`, `KH2RW_STORY_EVENTS=1 KH2RW_TOUR_SIGNAL=600:123:0`, `--autoplay`, captures 300 and 650, 800 frames), `st04` | PASS. Seifer (N_EX570_BTL, serial 87) is placed at tick 1 and fights. TT04_MS107 starts, and its end signal at 600 exits it at 613. Signal 15 then jumps to event 111 (flag 0x822) at 615, as in T1041 |
| The same room with Sora fighting (`--enemy-combat-tour`, no stand-in signal, 1800 ticks), `st04b` | PASS. Roxas's third hit on Seifer fills the mission's count (3): its signal 0x7b at 408 is Seifer's own end signal (T1040's open item), and TT04_MS107 exits to event 111 at 423 |
| TT04_MS108 (`story-tt04-78.json`: tt04 programs 78, flags to 0x822, `--enemy-combat-tour`, 2400 ticks), `st78b` | PASS. Seifer is placed with the boss gauge. His defeat at 1331 raises signal 2 and the mission completes; its signal 7 at 1362 jumps to event 112 (flag 0x823, tt13 programs 126). The unattended run stops at the hand-over, as the room does |
| TT14_MS109 (`story-tt14-127.json`, 2400 ticks), `st14` | One Dusk (M_EX990) is placed and the mission starts. Its end (signal 20 or a full count) was not reached by the tour |
| New Game played through Day 1 | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Story mode now places every area's enemies on its programs. Rooms of later worlds were not run in story mode.

## Verdict

PASS at run level: the story's first fight comes without the test switch.

## Next task

The rest of #189: TT14_MS109 / MS110 (the Woods and the Mansion), the 0x4421 window in tt07 program 97, a New
Game run through Day 1 with real input.
