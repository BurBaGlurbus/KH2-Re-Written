# T1539: What a fighter carries moves with its own motion (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1539 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fight that shows it), T1536, T1537, T1538 |
| **Build/source identity** | local main at e852b1bb plus T1536 to T1538 and this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | built, and played in the fight that shows it, which is now won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/hydra12` (before), `runs/hydra14` and later (after) (after); the routines in `dec6`; the Hydra's own script |

## Fault

"Phil One-Two" never hurt the Hydra of Olympus Coliseum (step 291). Its damage comes with a second
press (command 420) near the end of the swing. The script carries that command on an attack it moves
along with the pot Sora strikes, and the command reaches 1000 around it. In play the attack stayed on
the floor where the pot's object stands, with Sora some 1260 above it, so the command was never
offered. With the bones found, it stayed at the Hydra's feet: the pot, carried by the Hydra, never flew
up with Sora.

## What the original does

`trap_obj_apply_bone_matrix` (1:83) takes any object. `FUN_1403b50f0` gives the matrix of that
object's own skeleton, and for code 0x4001 its body centre: its first body shape whose group is on,
placed on its posed bone (`FUN_1403c9c00`).

A carried object stands on its holder's frame, moved by where its own motion's root is at that
moment and turned with the holder (`FUN_1403ccb90`, `FUN_1403c7b20`: by nothing while it blends).
Unless its attach says otherwise it faces as the holder does.

The rewrite runs each fighter's script in a world of its own, with the other fighters' objects lent
to it. A lent object came without its pose, so the script got the place the object stands at. A carried object stood on its holder, without its own
motion's root; only Sora had that.

## Change

- `source/main/src/test_room/enemy_script.rs`: a lent object brings the pose the host last gave it,
  and the bone lookup uses it.
- `source/main/src/test_room/enemy_battle.rs`: the pose holds the body centre on its posed bone,
  which code 0x4001 now takes.
- `source/game/enemy/src/world.rs` and `env.rs`: an object carried on another fighter's own frame
  (codes 0x4000 and 0x4002) is moved by its motion's root and faces with its holder.
- `source/main/src/test_room/reaction_command.rs`: `KH2RW_AREA_DEBUG` logs the commands attacks
  carry (a test aid).

## Checks

| Check | Result |
| --- | --- |
| `FUN_1403b50f0`, `FUN_1403c9c00`, `FUN_1403ccb90`, `FUN_1403c7b20`, `FUN_140407b40` and the script's part, read whole | PASS |
| The second press is offered (it stuns the necks) | PASS: offered and taken after every first press (20 of 20 in `runs/hydra14`) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (both; clippy's warnings are older code's) |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand, and beside the original | NOT RUN |

## Uncertainty

- An object a fighter's script made itself still has no pose of its own here; only fighters' objects
  do.
- A body carried at another object's bone still takes that object's place, without the bone's turn or
  its own motion's root.
- What Sora carries is placed by the host and was left as it is.

## Verdict

PASS for the change. Not compared by hand beside the original.
