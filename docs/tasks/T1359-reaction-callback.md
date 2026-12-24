# T1359: `obj_reaction_callback` (#210)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #210; script services (T1351, T1355-T1358). |
| **Owner** | issues pass 2026-12-16, round 2. |
| **Prerequisites** | script triggers (`enemy::object::Object::fire`), target records (`traps::target`), the made-object tick (`ScriptBrain::tick_made`). |
| **Build/source identity** | local main after T1358; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- 1:325 FUN_14042c0d0 takes `(object, other, value, target)`.
  - It makes a target record on `target` with FUN_1403bda50, then FUN_1403bee60 with group 0.
  - It then calls FUN_1403b5fa0(object, other, value, record).
- FUN_1403b5fa0 runs only when the object has a script (+0x5b0). It runs the script's trigger 0xb (FUN_1403e1840)
  with four words: the other object's handle, the value, the record's handle and the word 0x4126.
- Trigger 11 is the one a taken reaction command runs; the skateboards' Hop On is an example. So the service lets a
  script run another object's reaction as if it had been taken.
- The callers are the skateboard scripts (al00, ca02, hb09, nm09 and tt07 `*_skate_01`) and Twilight Town's letter
  scripts (`tt06_free_lette`, `tt06_work_lette`).

## What changed

- `enemy::traps::gimmick`:
  - 1:325 writes the target record into a static cell of the object.
  - It queues trigger 11 with the four words in `World::reaction_calls`.
- `World::deliver_reaction_calls` runs the queue on the objects. The host's own object is lent in, as for shouts.
  `ScriptBrain::tick_made` calls it after the shouts.
- [I] The executable runs the trigger at once, on a record on its stack. Here it runs when the calling object's tick
  is over.

## Runs

- rc1: `t615-tt06-letter.json` (tt06 program 195), 900 frames. TT06_LETTER_02 started, with no faults and no panic.
- The rewrite does not run the callers' scripts in that room. The skateboards are carried out by the host
  (`skateboard_room`). So the trigger was not seen to run.

## Checks

- `cargo clippy -p enemy -p main --lib --no-deps --locked`: no findings in the changed code.
- `rustfmt --check` on the changed files: PASS.
- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- The callback running in a room: NOT RUN.

## Verdict

PASS at build level; the service's run is NOT RUN, because no room runs its callers.
