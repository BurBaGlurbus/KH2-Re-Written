# T886 — Final ride: only the Megalaser's beam can kill; the second phase's deadlock (#171)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T886 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 38) |
| **Prerequisites** | T884 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02 (no code change; a throwaway probe of 00battle.bin's `atkp` rows, not kept) |

## Findings

The ride's attack rows (`atkp`):

| ATKP | What | Power | Flags |
| --- | --- | --- | --- |
| 1342 | Laser shot | 100 | 0x0 |
| 1709 | Megalaser beam (two steps) | 65 | **0x20 (can kill)** |
| 1710 | — | 0 | 0x0 |
| 1711 | Megalaser core | 100 | 0x0 |
| 617 | Laser command (three steps) | 75 / 50 / 25 | 0x0 |
| 618 | Drain command | 200 | 0x0 |
| 655 | Megalaser command | 0 | 0x0 |

- So the gauge enemies, held at their floor by `Object::kill_veto` against attacks without 0x20, die only to the Megalaser beam. The Laser takes them to 1 HP and no further. That is the original's rule as written.
- In T884's level-50 run the one Megalaser swept along Sora's facing and hit only the dragon (actor 1). The next phase's gauge enemies filled the gauge to 30, then stopped shooting.
- With no Megalaser to clear them, that is a deadlock in the room. In the game something must still send shots or new waves: the dragon script's cue, or the gauge enemies' own script returning to fire. Neither was read this round.

## Checks

| Check | Result |
| --- | --- |
| The `atkp` rows read | PASS |
| An unforced run to the win | NOT RUN |

## Verdict

PASS for the finding. #171 stays open.

## Next

#171:
- read EH_G_EX290's script for when it fires again after its first volley (what it waits on);
- read the dragon script's cue for the next wave;
- then an unforced level-50 run.
