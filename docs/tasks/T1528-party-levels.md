# T1528: Donald, Goofy and the guests level up with Sora (#221)

- ID: T1528
- Gate: P11 story progression (#221)
- Owner: Claude for burba (story thread)
- Prerequisites: T1527 (the played fights that show it)
- Build/source identity: local main at 3943e5ab plus T1526, T1527 and this change; the supported
  Steam KH2 Final Mix exe for the reading
- State: PAUSED 2026-12-22 by the owner. Written and type-checked. NOT built as a game, NOT tried
  in play, NOT committed.

## Fault

In the game every character's record shares Sora's EXP and goes up by its own level table
(`FUN_1403ecf30`, `FUN_1403ed7d0`), and a boss's bonus rows go to each character they name
(`FUN_1403edca0`). In the rewrite the members stay at level 1. Seen in played fights: beside a
Sora of level 15 to 22, Goofy has Strength 5 and Donald 1.

## Change (uncommitted)

New `test_room/party_growth.rs`; changes in `game/player/src/party_members.rs` and in `test_room`:
`camp_load.rs`, `camp_menu.rs`, `chest.rs`, `game_save.rs`, `level_growth.rs`, `mickey.rs`,
`party_limit.rs`, `party_room.rs`, `party_room/loading.rs`, `prize_room.rs`, `room_enemy.rs`,
`room_launch.rs`, `room_load.rs`, and a `mod` line in `test_room.rs`. Also saved in the private
story folder as `paused-20261222/party-levels.patch` (the `mod` line is in `fight-aid.patch`).

## Checks

| Check | Result |
| --- | --- |
| `cargo check --locked -p main --bin KH2RW` | PASS |
| Release build | NOT RUN to the end (stopped at the pause) |
| Party levels in a played fight, camp pages, save and load | NOT RUN |
| `cargo clippy`; `rustfmt --check` on `party_limit.rs`, `room_enemy.rs`, `room_launch.rs` | NOT RUN |
| Test suite | NOT RUN (project rule) |

## Uncertainty

- Whether every guest has a new-game record of its own (Ping may not) was not checked.

## Verdict

BLOCKED: paused by the owner. Next: build, look for `party_level` in a played fight (step 414 has
Donald and Goofy), then commit.
