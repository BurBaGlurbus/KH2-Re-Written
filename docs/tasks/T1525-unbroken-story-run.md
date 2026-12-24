# T1525: The unbroken story run, first step to the second ending (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1525 |
| **Gate** | P11 story progression (#221: one unbroken run to the walk's last step) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1513, T1515, T1521 to T1524 |
| **Build/source identity** | the Steam build the session validates; the launcher built from local main at 6edbf545, with other threads' uncommitted work in the checkout (cutscenes, actor shadows, code mods, Creator Kit, imported models, effects, room spawns, summons) |

## Steps

One process, one window, unattended, `KH2RW_STORY_SPEED=max`, `KH2RW_TEST_NO_HD=1`, events
skipped after half a second, checkpoints on, the test room's Shadow kept out.

1. `pieceA`: from step 971 to the second ending, 17 minutes.
2. `ung20`: from the walk's first step to the second ending, 8698 s (2 h 25 min) with another
   program using part of the PC. The runs before at real time took 5 to 6 hours and stood at
   step 1222.
3. `resD`: resumed from `ung20`'s checkpoint at step 241, to step 269.

Private evidence: the run folders of those names, outside the checkout.

## Result of `ung20`

- Through step 973 (the last fight), the ending, the Ending save, the title's load, the
  after-game, the last fights again (steps 1223 to 1237) and the ending a second time, which
  left for the title. Steps 1238 and 1239 are that ending's own programs (its film and the
  staff roll); they set no flag, so the evidence for them is that the ending ran and ended.
- 562 rooms, 551 events, 34 world map visits, 7 Gummi flights. No panic or rejected part.
- Party at the start of each room: two members in 491, one in 6, none in 64.

| How the test did it | Count |
| --- | --- |
| Actions played by input (fights 648, exits 273, lock-ons 222, gates 91, talks 39, zones 23) | 1296 |
| Actions scripted (defeats 247, signals raised 137, warps 93, objects 13, flags 4) | 494 |
| Steps it acted on: only played / only scripted / both | 269 / 85 / 234 |
| Fights where the defeat was scripted in the end | 198 of the 220 steps with a lock-on |

So the run shows that the story's chain of rooms, events, flags and saves holds from end to
end. It does not show that its fights can be won by play: most were ended by the stand-in.

## Checks

| Check | Result |
| --- | --- |
| One unbroken run to the walk's last step | PASS |
| The last fights replayed from the clear save (T1513's open check) | PASS (`pieceA`, `ung20`) |
| Resume from a checkpoint of this run: story flags at step 267 | PASS, 0 bytes differ (12 other bytes do) |
| The title's own New Game row as the start | NOT RUN: the test enters at the first story step |
| Events watched to their end, remaster textures, sound heard | NOT RUN: skipped or left out in the test |
| Fights won by play, bosses among them | FAIL for most: 198 of 220 needed the stand-in |
| Compared with the installed game | NOT RUN |
| Test suite | NOT RUN (project rule) |

## Uncertainty

- 61 engine warnings of a command on an entity already gone (56 and 43 in the older full runs)
  and 451 lines of an object with no script or type left out of the fight; neither stopped
  anything. Not looked into.
- Which rooms should have one or no member was not compared with the game.

## Verdict

PASS for the unbroken chain. Next: the fights the stand-in ends, and T1515's open steps (the
exits at 191 and 234, the gate at 573).
