# T551 — Twilight Town: a Struggle match runs on its mission's counts

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("work on more issues on the github", issue #174). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T550 (mission counts, no-game-over fall), T455 (`struggle_increment`). Build identity: branch `issues-coliseum-struggle` from local `main` at `e8268a11` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): T455's `%LOCALAPPDATA%\KH2FinalRewrite\research\twilight174-20261107\twilight-spec.md` (§1.3, §1.4) and `coliseum-rounds-20261110\d\r21` (FUN_14041e870). Runs: `%USERPROFILE%\kh2-issues-out\struggle\h2.jsonl` (KO), `h3.jsonl` (win); config `.local\test-room\struggle-tt04-hayner.json` (tt04, programs 182).

## What the executable does

- A Struggle mission's two kind-5 records make count 0 (the player's orbs) and count 1 (the opponent's), each starting at 100 with a maximum of 200. A count reaching its maximum raises 0x7b with its number: 0 is a win, 1 a loss. At time-up (74) the larger count wins.
- The mission sets no-game-over: Sora's fall raises 0x5a, which loses the match (signal 160).
- `trap_menuflag_check` (0:89, FUN_14041e870) reads a menu flag bit (FUN_1403e38f0); the rematches set menu flags 28, 67 and 98 on their challenge wins with 0:69, which runs the link table (FUN_1403f0ea0).

## Changes

- `enemy::world::Teamwork::set_count`: the count's number is the signal's argument (was the value).
- `enemy::traps::gimmick`: 0:89.
- `test_room::boss`: the mission script reads the area's menu flags and its writes go back through the progress (`set_menu_flag` / `clear_menu_flag`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| TT04_MS00 (Hayner rematch) in the room: counts 100 / 100; KO at tick 700 → 0x5a → `mission_failed` → 160, no game over (`h2.jsonl`), no script fault | PASS |
| The same with 0x7b / 0 forced at tick 400 → `mission_complete(-1)` → 159 (`h3.jsonl`) | PASS |
| Orbs dropped, picked up and moved between the counts | NOT RUN (not built) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The 0x7b / 0xe argument is the count's number, read from how the Struggle scripts use it; the decompiler shows one argument.
- [Not built] The orbs: `PRIZE_TT` (objentry 0x5f4), the opponents' `obj_scatter_prize(self, 122)`, pickup by either side and the transfer between the counts; the counters and timer on screen (`ct_t`, `ti_t`); the round / countdown banner.

## Verdict

PARTIAL: a match starts with its counts and ends on a KO or a full count with the right result; the orbs and the HUD are open.

## Next

`PRIZE_TT`'s touch handler (its vtable at 0x1405ce728, slot 44) and the opponents' pickup; the count widgets.
