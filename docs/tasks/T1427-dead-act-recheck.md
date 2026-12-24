# T1427: Re-check of the `dead`-act rule in two other rooms (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1427 |
| **Gate** | P11 story progression (#189), regression check for T1393 |
| **Owner** | Claude for burba (story thread, worktree story-189b) |
| **Prerequisites** | T1393 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at 17462a8b plus T1425 and T1426, worktree `story-189b` |

## Why

T1393 made an object that ends itself with `obj_dead` (1:209) play its `dead` act, as
FUN_140410af0 does, instead of vanishing at once. Other rooms' objects were not toured then.

## Which scripts it touches

58 installed scripts call 1:209, by `trap_census --names 1:209`. A one-off scan (not kept) found
the string `dead` in each of them, so every one has a `dead` act to run. They include:
- Port Royal's pirates (B_CA020/030/040/060);
- Nobodies and Heartless (M_EX120, M_EX200, M_EX350_*, M_EX550, M_EX590, M_EX880_DANCER, M_EX900);
- Agrabah, End of the World, Coliseum, Halloween Town and Pride Lands objects;
- the Hundred Acre Wood pots (F_PO090*);
- Junk Sweep's junk (F_TT040).

## Runs

`--enemy-combat-tour` with `KH2RW_AREA_ENEMIES=1`, `KH2RW_TOUR_END=3000`, `KH2RW_TOUR_TAP_ATTACK=6`
and a `KH2RW_TOUR_CHASE` list of those models, 3000 frames each (`room.sh` in the private folder):

| Room (config) | Model | Actors | Died | Reaped | Faults |
| --- | --- | --- | --- | --- | --- |
| Port Royal (`enemy1to1-ca02.json`) | B_CA040 | 3 | 3 | 3 | none |
| Hollow Bastion (`area-hb04-n.json`) | M_EX880_DANCER | 37 | 36 | 35 | none |

Private: `runs/dca02.jsonl`, `runs/dhb04.jsonl`.

## Checks

| Check | Result |
| --- | --- |
| Self-ending enemies die and are removed, no script faults (scripted, two rooms) | PASS |
| Compared against a build without T1393 | NOT RUN |
| Other rooms of the 58 | NOT RUN |

## Uncertainty

- These enemies may die by HP (their `dead` act then calls 1:209 with the dead mark set, the old
  path), so the runs show no regression without showing the new path in each.
- The dancer still alive at the end and the one died but not yet reaped were in mid-fight at
  frame 3000.

## Verdict

PASS for no regression seen in two rooms. Not a full survey.

## Next

None for this rule unless a room shows an object left behind.
