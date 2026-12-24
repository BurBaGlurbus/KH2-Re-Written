# T840 — Light Cycle: a turn-sequence test aid; the clear left to a hand check (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T840 |
| **Gate** | G-AREA, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 18) |
| **Prerequisites** | T836, T838 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125m` |

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\tr-o`.

## Changes

- `KH2RW_CYCLE_TURN=left|right[,left|right...]` [Test]: the nth turn taken uses the nth entry, then the last entry for every turn after that. A single word works as before.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `tr-o`: `KH2RW_CYCLE_BRAKE=20000 KH2RW_AREA_ENEMIES=1 KH2RW_CYCLE_TURN=left,right KH2RW_CYCLE_ATTACK=8` | The left turn was taken at 800. The second prompt (1,369) offered only the left arrow (mask 1), so no turn was taken. Sora rode on without reaching a wall until the run ended at 9,400. Two riders were destroyed (400, 859), the second wave spawned (860 / 875) and the count stayed at 3. |
| The count reaching 0 and the clear | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Findings

- The second turn zone offers only a left turn, so the route after it is fixed. Leaving it untaken keeps Sora off the wall that ended `tr-j`/`tr-k`/`tr-m`.
- The unattended runs cannot destroy every rider: the swings' reach is not traced (T838). The round's cap on this was reached, so the clear is left to a hand check. The #169 comment gives the recipe.

## Verdict

NOT RUN for the clear; the aid is kept for later runs.

## Next

#169: burba plays the race by hand (recipe in the issue). Or trace the cycle swings' attack shapes (motions 0xb8 / 0xb5) for an aimed autoplay.
