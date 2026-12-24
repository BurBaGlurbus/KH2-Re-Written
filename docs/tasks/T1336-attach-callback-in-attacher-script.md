# T1336: An attach's routine runs in the script that made the attach

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (Port Royal's B_CA030 and its bomb B_CA060; every `obj_attach` with a routine). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T1333 (roster sweep on that build). |
| **Build/source identity** | local main after T1335; installed Steam KH2FM PC exe. |

## Found

A roster of every enemy (`KH2RW_TOUR_ROSTER=1`, arena 07, 281 slots, 264 clean) showed B_CA030 failing with "made
object 0x5e6: script fault at word 538: StackUnderflow". It fails the same way in its own room (ca13, programs 1 and
21). 0x5e6 is B_CA060, the bomb B_CA030 makes and carries: `obj_attach(bomb, self, 49, 1, 527, self)`. When the bomb is
let go (flag bit 0: its holder's motion leaves range 13), the rewrite ran entry 527 in the bomb's own script, where 527
is the middle of its act table building, and the stack ran short at the next `act_table_add`.

## What the executable does

- 1:18 FUN_14042c550 -> FUN_1403d9fe0: after the attach, a nonzero routine stores the running thread
  (DAT_142a25048, the caller's) at +0x6b0, the entry at +0x6b8 and the AI object at +0x6c0.
- FUN_1403da250 (let go): when +0x6b0 is set, FUN_1403e2000 builds a thread from that stored thread's program and runs
  the entry with the AI object. The routine is the attaching script's, whoever lets go.

## Changes

- `sysobj::Attach::callback` keeps the attaching object as well (entry, AI object, by).
- `Ctx::attach_callback` (the `obj_detach`, `enemy_exec_damage` and friend start-limit lets-go): the caller's pending
  list when it made the attach, else at once in the attacher's script (`World::run_callback_on`, which also finds the
  maker held while its made objects tick).
- `Object::detach` (a hit, or the range-13 hold ending) runs the routine through the same lookup.

## Runs

| Run | Result |
|---|---|
| `ca13` before (1800 ticks, bosses on) | B_CA030 fault `made object 0x5e6: script fault at word 538: StackUnderflow` (twice). |
| `ca13b` after | No fault for B_CA020, B_CA030, B_CA040; B_CA030's acts include `atk_bomb` and `atk_knife`; 22 act starts (13 before). |

## Checks

- cargo build --release -p main --locked: PASS. rustfmt on the changed files: PASS. cargo clippy -p enemy --no-deps
  -- -D warnings: PASS.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The exe parents the routine's threads on the stored thread; here they belong to the attacher's object.
- An attacher that is gone or in another fighter's world runs nothing.

## Verdict

PASS at run level.

## Next

The roster's other failures need the objects their own rooms place (searches by entry find nothing in the arena):
run each in its room as T1331 did.
