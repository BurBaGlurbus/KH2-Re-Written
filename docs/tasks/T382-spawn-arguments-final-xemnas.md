# T382 — Spawn arguments reach the objects; the final Xemnas fights

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("make sure enemy spawns in like the normal game use ghidra", "I want all organization 13 bosses working 1:1 and sephiroth and lingering will ai"). Gate: development of enemy AI in the field; no final gate is inferred. Prerequisites: T269, T317-T322, T381. Build identity: branch `claude/project-thread-w5rya3` from local `main` at `c9fea04` plus T381 and this change, package 0.1.2. Source: the selected Steam KH2FM build; the install was only read. Ghidra 12.1.4 headless on a read-only project copy (plain Ghidra, no MCP).

Private evidence (outside the checkout): decompiles and displacement scans in `%LOCALAPPDATA%\KH2FinalRewrite\research\sandbox-20261106\` (`disp9f4.txt`, `d1`, `d2`, `traps6`); tours `eh20-74`, `eh20-74b..d` under `%USERPROFILE%\kh2-1.0-out\runs\`; script listings in `research\enemy-1to1-20261027\runs-20261031\tools\lst`.

## What the executable does

- FUN_1403b3080 and FUN_1403b4bd0 (an object made from a spawn entity) copy the entity's +0x20 and +0x24 words into the object's unit arguments 1 and 2 (+0x9f8, +0x9fc), the cells `trap_obj_unit_arg` (FUN_1403b5df0) reads. The rewrite never set them, so every script reading a unit argument read 0.
- Trap 6:59 `xemnas_get_obj` (FUN_14053ed70 -> FUN_14053ab50) walks the object list for character 0xfa7 (B_EX170_LAST): argument 0 asks for the one whose unit argument 1 is 1, any other argument for one whose unit argument 1 is not. It returns the object's engine handle (FUN_1404ad240), which the script wraps in an AI object.
- The final Xemnas' OBJ_MAIN (word 10088) starts `mode_battle_boss` only when its unit argument 1 is 1; the other copy waits for the first to enter its dark mode.

## Changes

- `area_enemies` passes the spawn record's arguments 1 and 2 (`queue_spawn_with`) through the gallery and `enemy_battle::Spawned` to `ScriptSetup::spawn_args`, which fill `spawn_args[1]` and `[2]`.
- `traps::service::xemnas_get_obj` is the routine above, no longer a forwarded request that returned null.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| eh20 battle program 74, boss tour, 900 ticks, before (`eh20-74`) | Both copies idle at word 10236 for the whole run |
| Same, with the spawn arguments (`eh20-74b`) | The first copy starts; script fault at word 24562 (trap 6:59 returned null) |
| Same, with trap 6:59 (`eh20-74d`, 3000 ticks) | PASS: 15 acts, no fault; hits both ways; the second copy waits as its script says |
| Ordinary enemies' behaviour with real unit arguments | NOT RUN as a sweep: every script that reads them now reads the record's values |
| Against the installed game | NOT RUN |

## Uncertainty

- Unit argument 0 (+0x9f4) is not written by these routines; it stays 0.
- The entity's +0x28 (into +0x620) and +0x31 (Halloween Town and Port Royal objects) that the same routines copy are not carried over.
- The fight's dark phase and its end were not reached in the tour.

## Verdict

PASS for the two fixes; the final Xemnas fight as a whole is not verified.

## Next

The boss fights page in the debug menu, the remaining Organization XIII fights, Sephiroth and Lingering Will.
