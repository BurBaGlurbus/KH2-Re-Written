# T859 — `area_cost_rest` from the area's object budget; `obj_star` sets Sora's invulnerability (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T859 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 28) |
| **Prerequisites** | T856 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125x` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r27k.txt`, `r27l`, `r27m.txt` (the cost cells and FUN_1403a24c0);
- `r28p` (the cost's users), `r28q.txt` (DAT_1405b22e4), `r28r.txt`, `r28s.txt` (the ARD jump table), `r28t` (FUN_1403b3200 / FUN_1403b2e10);
- `r28u.txt` (the budget's readers);
- `r28v` (FUN_1403d7e40), `r28w.txt` (the readers of +0xd70).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\cost-a.*`, `cost-b.*`.

## What the original does

**The area's object budget.**
- **The budget.** FUN_1403a2170 starts each area at DAT_1405b22e4 = 10000.0 in DAT_142a0f7dc and zeroes what is used (DAT_142a0f830). The area script's op 4 (FUN_1403a24c0, jump-table entry 4 at 0x1403a25f3) sets the budget to its short argument; `area::script` already decodes it as `capacity`.
- **What objects use.** An object adds its objentry +0x54 byte as it is made (FUN_1403b3200 at 0x1403b3ba3 → FUN_1403a1ee0) and takes it off as it goes (FUN_1403b2e10 / FUN_1403b4700). The `objentry` reader names that byte `spawn_limit`.
- **Magic threads.** 2:68 `trap_magic_set_cost` (FUN_1403c6130) adds a thread's cost, and the thread's end (FUN_1403c4f50 / FUN_1403c5030) takes it off.
- **Readers.**
  - 1:197 `area_cost_rest` (FUN_14042e4d0 → FUN_1403a1f50) answers `(int)(budget − used)`.
  - FUN_1403a1f00 (does a cost fit) is called only by FUN_1403df930 and FUN_140542030, not by the spawners. So enemies are placed whatever the budget, and the answer can go below 0.

**1:91 `obj_star`** (FUN_14042f9c0 → FUN_1403d7e40) writes the object's +0xd70. On Sora (the player class, FUN_1403d4cc0 … FUN_1403d6ad0) that is his invulnerability frames:
- FUN_1403d65a0, the "cannot be damaged" check, reads it;
- FUN_1403d4cc0 / FUN_1403d68b0 count it down;
- some routines set it to 80.

The room keeps it as `vitals.invulnerable`.

## Changes

- `area_enemies`: each tick the area's budget less the live battle actors' objentry +0x54 goes to `WorldSignals::area_cost_rest`, logged every 300 ticks (`area_cost`). It starts at 10000 (`room_launch::AREA_CAPACITY`).
- `enemy_script`: `HostFacts::area_cost_rest`, and `BrainEnv::service_value` answers `area_cost_rest` with it (it answered 0).
- `obj_star` goes to `boss::requests`, which sets Sora's `vitals.invulnerable` when the object named is Sora.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| hb08, `KH2RW_AREA_ENEMIES=1`, `--enemy-combat-tour`, 1300 frames (`cost-a`, `cost-b`) | PASS: the area's budget is 52 (its op 4). The four Shadows of the first group use 48 (rest 4). With the second group (three Shadows, two Soldiers) alive too, 100 (rest −48), then 156. The tour leaves the first wave alive, so the budget goes below 0, which the spawners allow. |
| `obj_star` in a run | NOT RUN (none of the run's scripts called it) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] Only the room's battle actors are counted. Sora, the party and the magic threads (2:68) are not.
- [I] An actor counts while it is alive and not gone. The original takes the cost off when the object is deleted.
- [U] `obj_star` on any object but Sora is not applied: another class's +0xd70 is something else.

## Verdict

PASS for both, checked in a run for the budget and by reading for `obj_star`.

## Next

#61:
- `party_get_weapon` (weapon objects in the script world);
- `camera_cancel` (needs enemy object cameras);
- the magic threads' costs;
- the next unhandled calls by count (`obj_effect_unbind` 10, `friend_set_target` 9).
