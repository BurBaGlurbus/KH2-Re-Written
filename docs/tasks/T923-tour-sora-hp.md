# T923 — `KH2RW_TOUR_SORA_HP` test setting (#171)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T923 |
| **Gate** | none (test aid) |
| **Owner** | Claude (thread for #171 / #169, 2026-11-26) |
| **Prerequisites** | T884 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `ride-phase2` off local main `919db751` |

## Why

- In `t920-h` the ride reached the dragon's napalm (atk_napalm, motion 202, ATKP 279) and ended in a game over at 4049.
- The room's Sora had 20 HP although `KH2RW_TOUR_SORA_LEVEL=50` had raised him to level 50. In KH2 levels raise strength, magic and defence; HP comes from the bonuses (`level_up` events show no HP).

## Change

- `KH2RW_TOUR_SORA_HP=<n>` [Tour setup; not a rule of the original]: at tick 1, Sora's maximum and current HP become `n` (`tour_sora_hp` in the log).

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| `t920-i` with `KH2RW_TOUR_SORA_HP=120` | No game over in 16000 ticks; Sora at 93 HP at the end |

## Verdict

PASS.
