# T1544: thrown props move, strike and can be struck

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1544 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1541, T1543 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 52efaa73 |
| **State** | built, and seen in the fight that shows it |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boat2` to `runs/boat6` (step 389); listings of F_WI400, F_WI410 and F_WI420 |

## What was wrong

Pete throws a drum, a tub and a crate at Sora from his boat (step 389). Each is an object with a
script and motions of its own, made by Pete's script. The rewrite drew such an object but never
played its motions: a script that waits for its motion waited for good, so the props hung about, and
the attack and the reaction command their motions carry never came.

## What the original does

The object table gives these props type 8. The engine makes any object with a motion set the same
way: the motion plays, its attack windows strike, and its reaction ranges offer their command,
whoever's script made it.

## Change

Props with a motion set (types 8, 10, 13 and 23 of the object table) are loaded with their motions.
Those with a script in a fight become fighters of their own, as T1541 does for a boss made by
another's script (`summon.rs`).

## Checks

| Check | Result |
| --- | --- |
| Before (`boat1`) | The props' scripts wait for good, Sora is never hit by one |
| After (`boat5`, `boat6`) | PASS: drum, tub and crate fly in turn, hurt Sora, and offer Juggle Parry |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no warning in the changed code) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

A prop with motions and no script is only given its motions. A prop made outside a fight keeps
living in its maker's world: it plays its motions but has no attack windows there.

## Verdict

PASS for the change. Not compared by hand beside the original.

## Next task

T1545.
