# T836 — Light Cycle: a test aid that lets the autoplay reach the riders; the later waves (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T836 |
| **Gate** | G-AREA, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 16) |
| **Prerequisites** | T831, T834 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125k` |

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\tr-j` (brake reach 600), `tr-k` (20,000), `tr-l` (3,000, Cross every 4 ticks).

## Why an aid

As T834 found, a rider that ends up just behind Sora only steps sideways under the script's rules. The autoplay's swings never reach it, and the next wave waits for it.

## Changes

- `KH2RW_CYCLE_BRAKE=<units>` [Test], in `enemy_battle.rs`. While a live rider rides behind Sora within that distance, Sora's kept forward speed is dropped for the next step. The rider comes alongside, where the autoplay's swings reach it. It is not a rule of the original, and nothing changes without the variable.

## Checks

All runs: tr02 autoplay with `KH2RW_AREA_ENEMIES=1 KH2RW_CYCLE_TURN=left`.

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `tr-j`: brake 600, Cross every 8 | Three riders destroyed (399, 859, 1461). The second wave (point 565) spawned at 861 / 876, after the first wave's last rider. The count fell to 2. Sora rode into a wall at 7,511 (no turn prompt on that straight): game over. |
| `tr-k`: brake 20,000, Cross every 8 | Four riders destroyed (400, 857, 3452, 6151). The third wave (point 566) spawned at 6,152 / 6,167. The count fell to 1. Game over on the same wall at 7,490. |
| `tr-l`: brake 3,000, Cross every 4 | Two riders destroyed and the second wave spawned; the run reached only tick 3,601 in its 15 minutes. |
| The count reaching 0 and the clear | NOT RUN: no run destroyed the last rider before Sora reached the wall |
| Side by side with the installed game | NOT RUN |

## Findings

- **Waves.** Each wave spawns from the next group point (564, 565, 566) when the previous wave's riders are all destroyed (signal 0x4b, T811). The HUD count falls 5 → 4 → 3 → 2 → 1.
- **The wall.** With the brake, Sora rides slowly. After the second turn (1,369) no prompt came on that straight, and he reached its wall near (-17,100, 50,300).

## Uncertainty

- Whether a player in the original also has to bring a rider alongside, or whether the riders come up by themselves, is not known (T834).

## Verdict

PASS for the waves and the count to 1; the clear is NOT RUN.

## Next

#169: a run that destroys the last rider: brake only until the rider is alongside, so Sora keeps his speed and reaches the next turn; or take the last rider's wave earlier.
