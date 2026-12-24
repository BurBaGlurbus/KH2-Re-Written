# T1116 — A crowd makes its real enemies only within the area's capacity (#186)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) in the test room only; no gate moves. Prerequisites: T501 (event crowds), the M_EX660 charge
trace (#186 comment of 2026-12-03), `area_enemies`' used-capacity count (1:197 `trap_area_cost_rest`). Build identity:
local `main` at `3c9a2dcd` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder
outside the checkout (another thread's uncommitted edits were in the working tree; this change touches none of their
files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g186a\` .. `g186m\`: FUN_1403df930 and its disassembly at the gate,
FUN_1403a1f00 / FUN_1403a1f50, FUN_1403a24c0, FUN_140152430, the destroy paths FUN_1403c4f50 / FUN_1403c5030); the
runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\cup8` (before), `cup8b` and `cup8c`.

## What was left

#186: "How many Shadows the game keeps alive at once, compared with the room's 64. The size of the game's object pool
was not read."

## What the game does

- FUN_1403df930 makes an object of an objentry. Before it makes any kind but the few it lets through, it calls
  FUN_1403a1f00 with the objentry's byte +0x54 as a float. That returns true when the cost is no more than the area's
  capacity (DAT_142a0f7dc) less what its objects use (DAT_142a0f830). When it is false, no object is made.
- The capacity is set by the area script's op 4 (default 10000). Each object adds its +0x54 as it is made and takes
  it off as it goes (as `area_enemies` already counts for 1:197).
- There is no fixed count of objects. The heap the objects come from (FUN_140152430) is sized from the area script's
  ops 5 and 0x12, and its allocation can also fail.
- Pain and Panic Cup round 8 (he09, b_a8): capacity 78. M_EX660_RAW (the crowd's Shadow) costs 5. So at most 15 of
  them fit, with the round's own placed Shadow making 16 (80 used; the placed one is not gated here, see below).

## Changes

- `test_room::crowd`: a `Budget` per tick holds the area's capacity and what is used: the room's battle actors that
  are up, the actors asked for and not yet made or armed, and this tick's asks. `Host::spawn` makes an enemy only
  when its objentry +0x54 fits, then counts it. The room's own cap of 64 actors stays as a backstop.
- `EnemyGallery::pending_entries`: the entries of summons not made yet and of made actors still waiting to be armed.
- The `crowd_tick` log line carries `budget` (capacity, used, refused).

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Before: `issues-cup-he09-r8e.json`, `KH2RW_STORY_EVENTS=1`, `--enemy-combat-tour`, 3,000 ticks (`cup8`) | 64 Shadows alive from the first 500 ticks: `area_cost` used 320 against a capacity of 78 |
| First version, counting only armed actors (`cup8b`, 1,500 ticks) | FAIL, as found: a Shadow made and not yet armed was not counted, so used reached 80 after a kill |
| After (`cup8c`, 1,500 ticks) | PASS. 16 Shadows at tick 30 (the placed one and 15 from the crowd, used 80); the crowd's 16th ask is refused. After the first fall (75 used, 3 left) none is made; after the second (70) one is, back to 75. `area_cost` stays at 75-80 |
| The round played to its end | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

The runs' exit code 1 is the autoplay's frame limit: those runs asked for no captures.

## Uncertainty

- The room places the area's spawn records without this gate. Whether the game's spawn-record path also goes through
  FUN_1403df930's check was not followed; with it, round 8's placed Shadow would be the one refused, not the crowd's
  16th.
- Objects the room does not keep as battle actors (Sora, the party, magic threads, effects' objects) are not counted,
  as `area_enemies` does not count them. In the game they may use the same capacity.
- The heap's own failure (ops 5 / 0x12) is not built.

## Verdict

PASS for the change: a crowd's real enemies are made only while their cost fits in the area's capacity, so round 8
keeps about 15 Shadows alive instead of the room's 64.

## Next task

#186: the sweep seen in a run, mu09 118's townspeople in a capture, and eh20 140's effect texture.
