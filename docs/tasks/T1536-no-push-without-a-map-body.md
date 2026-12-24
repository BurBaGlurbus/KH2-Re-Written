# T1536: A hit pushes only an enemy that has a body against the map (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1536 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fight that shows it), T1535 |
| **Build/source identity** | local main at 0f98c89f plus this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | built, and played in the fight that shows it, which is now won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/hydra6` (before), `runs/hydra7`, `runs/hydra8` (after) (after); the shapes in `hydra-col.txt`; the room's collision in `room` |

## Fault

Each blow Sora landed on the Hydra in Olympus Coliseum (step 291) slid it back about 115 units. In
380 ticks it went from (-88, -801) to (76, -1438), against the arena's wall. The command its stun
offers comes up 665 units behind the object's own place, which is where its body lies in the stun;
pushed back, that spot is past the wall, where nobody can stand.

## What the original does

`FUN_1403d4960` starts the slide only if `FUN_1403ba190` allows it, and the hop of an enemy hit in
the air (`FUN_1403d4800`) has the same gate. The object needs a body against the map (+0x9b8 bit 0:
a collision entry of kind 0 or 4), map collision not switched off (+0x120 bit 0) and nothing that
carries it, or +0x6c8 bit 27; and +0x120 bit 7 must be off. None of the Hydra's 122 shapes is of kind
0 or 4. `FUN_1403d4960` also adds the battle sheet's own amount (+0x1c8) to every strength; the
rewrite did so only where a script asked for the push.

T287 had noted that this gate was not modelled.

## Change

- `source/game/enemy`: `Sysobj::can_be_pushed` and `Sysobj::push`; the reactions to a hit, the hop
  and the script's own push use them.

This is for every enemy without such a body, not the Hydra alone.

## Checks

| Check | Result |
| --- | --- |
| The routines above, read whole; the Hydra's shapes, all of them | PASS |
| The Hydra's place after Sora's hits, before | 640 units from where it began |
| The same, after | 0 units in every run from `runs/hydra8` on (with T1537; in `runs/hydra7`, with this change alone, finishers still threw it 659) |
| Command 238 offered and taken | PASS from `runs/hydra8` on, with T1537: the first head is cut |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (both; clippy's warnings are older code's) |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand, and beside the original | NOT RUN |

## Uncertainty

- What sets +0x6c8 bit 27 was not found; the rewrite never sets it.

## Verdict

PASS for the change. Not compared by hand beside the original.
