# T557 — A cup cleared again: the Quit / Retry list

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("continue working through", #175). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T550 (mission end codes), T520 (pause definitions in the room). Build identity: branch `issues-choice` from local `main` at `c7337417` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\coliseum-rounds-20261110\d\r35` (FUN_14031dd70), `d\r36` (FUN_1403a3dd0); the `slct` row 0x1a of 14mission.bar read from the install. Run: `%USERPROFILE%\kh2-issues-out\cups\m2\` and `m2.jsonl` (Titan Cup round 10 with flag 0x1841 already set, `.local\test-room\cup-he09-titan10-again.json`); capture kept as `%USERPROFILE%\kh2-issues-out\hud\coliseum-repeat-clear-list.png`.

## What the executable does

- A repeat clear ends with 0x9c (T550), and FUN_1403a3540 opens pause definition 0x1a: two items, result 4 (sys.bar 0x0ab2, "Quit") and result 3 (0x0ab1, "Retry"), on panel group 13, exclusive.
- The result handler (FUN_14031dd70) sends results 3 and 4 to FUN_1403a3dd0. Result 3, for a Coliseum mission, first clears the world work (FUN_1403e68f0); it then takes the area's entry for 0x8b. Result 4 applies reset kind 9 and takes the entry for 0x8d. Both tear the mission down (FUN_1403a3460) and jump by the entry (FUN_1403f5ef0 → FUN_1403a46e0).
- he09's entries: 0x8b runs the cup again from round 1 (kind 2, same program, entrance 1); 0x8d leaves to he03 entrance 3 (the Paradox cups to he06).

## Changes

- `test_room::mission_choice`: the list for a requested definition (pause.2ld, sys.bar texts, system font), its pad and sounds; results 3 / 4 with their resets and world work, and the entry's signal raised to the area. It holds the field while up.
- `test_room::boss::raise_end`: the 0x1a request in place of the "not built" note.
- `test_room`: `Game::choice_wanted`, the systems, `field_running`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (1 new test) | PASS |
| `m2`: signal 2 at 300 → 0x9c (the clear overlay plays) → list at 1322 with Quit / Retry from the game's art → Quit at 1500 → 0x8d → he03 entrance 3 | PASS |
| Retry (result 3) back into round 1 | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The jump's own mode (0x40000000) is not used; the entry's jump runs as other story entries do.
- Seen in passing: in that room the round-10 Hercules (N_HE010_BTL_CLSM) draws as a white silhouette. This is not from this change and is not looked into here.

## Verdict

PARTIAL: the repeat clear's list opens and Quit leaves the Coliseum; Retry is unchecked.

## Next

Retry in a room; the he13 ceremony gifts.
