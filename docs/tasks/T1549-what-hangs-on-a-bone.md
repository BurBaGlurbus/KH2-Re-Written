# T1549: what hangs on a bone is placed and turned by that bone

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1549 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1539, T1548 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 52efaa73 |
| **State** | built; the fight that shows it is won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boat9` (before), `runs/boatE` (after, with T1551), step 389; routines in `dec8`, `dec6` and `dec4`; the boat's model and the crane's motions |

## What was wrong

A script can hang one object on a bone of another. The rewrite put such an object on its holder's
origin and left its heading alone, unless it hung on the holder's own frame (T1539). The crane of
Pete's boat hangs on the boat's bone 101, its mast. It stood in the middle of the boat, turned the
other way, and swung out over the far bank, 965 units from Sora.

## What the original does

- FUN_1403b50f0 gives the matrix of the bone the object hangs on.
- FUN_1401a7af0 gives a bone of the skeleton with its second and third axis turned round, and
  FUN_1403ccb90 turns the two back when it builds the object's matrix on it; for the codes of the
  holder's frame (bit 14) neither happens. So the hung model stands along the bone's own axes and
  looks down its third one (FUN_1403b56e0).

## Change

`follow_attachments` (`world.rs`) asks for the bone's matrix and takes the place and the heading from
it, when the holder's skeleton is posed. The way the object's own motion moves it (T1539) counts
there too.

## Checks

| Check | Result |
| --- | --- |
| Before (`boat9`) | the crane's hook hangs 965 units from Sora, over the other bank |
| Step 389 (`boatF`, all of T1549, T1551 and T1553) | PASS: the crane hangs over the bank, Sora takes it, and the fight is won on the first try with 45 of 45 HP, tick 7967 |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (one older unformatted line of `world.rs` left alone) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

An actor in the rewrite has a place and a heading, no lean: the bone's pitch and roll are left out.
What hangs on an object that is not posed by the host (one kept in its maker's world) stays on its
origin. A first version had the heading half a turn off (runs `boatA` to `boatC`).

## Verdict

PASS for the change and for the fight. Not compared by hand beside the original.

## Next task

T1550, T1551.
