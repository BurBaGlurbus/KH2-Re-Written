# T409 — Xemnas's skyscraper fight in eh19: zone tags and his reaction command

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba through the coordinator ("fix the boss fight issue for Xemnas in the skyscraper room eh19, where Sora's hits do 0 damage", after T404). Gate: development of boss fights; no final gate is inferred. Prerequisites: T383, T404, T405. Build identity: branch `fix/xemnas-eh19-damage` from local `main` at `14c3848`, rebased onto local `main` at `95092c1` (T418), release. Source: the selected Steam KH2FM build; the install was only read. Ghidra 12.1.4 headless on a read-only project copy (plain Ghidra, no MCP).

Private evidence (outside the checkout): decompiles under `%LOCALAPPDATA%\KH2FinalRewrite\research\xemnas-20261106\out\` (`d1` element rate and damage, `d2` zone task, `d3` signal and helpers, `cf4.txt` the users of +0xcf4); tours `x1` to `x6` under `%USERPROFILE%\kh2-xemnas-out\runs\` (`bossrun.sh eh 19 59 208 <name> <ticks>`, `KH2RW_TOUR_LOW=1500`); T404's `s-xemnas` under `%USERPROFILE%\kh2-1.0-out\runs\`; B_EX170's script listing in `research\enemy-1to1-20261027\runs-20261031\tools\lst`.

## Was the 0 damage a bug or the test?

Both. The 0 itself is the game's rule. The fight could not leave that state because of two gaps in the rewrite.

- FUN_1403c12f0 multiplies every hit by the sheet's byte +0x1ae, the "general" element rate (rate index 6). `trap_sheet_set_element_rate` (FUN_140431200 -> FUN_1403c2650) writes +0x1a8 + index. B_EX170 sets rate 6 to 0 at the start of each warp and of `atk_dark`, and back to 100 at the end of each warp and in `rc_invitation_to_dark`. While its dark grab holds Sora (work +108 set on motion effect 26, the thread that drains 1 HP every 40 ticks), warps change nothing. So once the grab lands, Xemnas takes 0 until the reaction command. The rewrite already did this the same way.
- The command (561) is offered only by OBJ_MAIN, with `trap_command_override` on record 1. It needs Xemnas at the building front (work +148) and Sora's `trap_obj_touch_zone` to be 48. That trap reads +0xcf4. Every frame the area's zone task (FUN_1403a4f90 -> FUN_1403ff000, spawn points of type 4) writes into +0xcf4 the id of the type-4 point holding each battle object, or 0xffffffff. A changed tag also posts the point's +0x1c word as an event signal (FUN_1403aabe0, argument the object's spawn serial, FUN_1403b5bf0). The rewrite skipped type-4 points, so Sora's tag was always 0. eh19's points are 47 (no zones), 48 (the skyscraper's base, signal 82) and 49 (the arena, signal 83).
- A battle actor's `command_override` offers were recorded but never reached the reaction search. Only party limits and summons fed the manager's record 1.

## Changes

- `area::Area::zone_tag`: the type-4 pass for one object, with the signal codes, and `NO_ZONE`. Unit test `a_zone_tag_point_tags_objects_inside_and_signals_on_entry`.
- The room's zone task tags Sora and every script battle actor each tick (`Game::sora_zone`, `Game::actor_zones`). Each actor's +0xcf4 (`rtn_time[7]`; FUN_140418820 confirms that `set_rtn_time_param` covers +0xcd8..+0xcfc) and Sora's stand-in (`Env::player_zone_tag`) get the tag. New tags post their signals to the mission queue. The `zone_tag` and `zone_tag_points` events log them. An object starts with tag 0xffffffff, as in FUN_1403d2da0.
- `reaction_command`: a battle actor's record-1 offer joins the search as `Source::Offered` with the actor as the target. Taking it runs the actor's trigger 11 (FUN_1403b5fa0), as a shape's command does. The area tour presses it the way it presses shapes.
- Pushing: while testing, the grab after 561 pushed Sora 83 units a tick with Xemnas following, and the pair reached x −140000 by the end of `x3`. A stop-gap rule fixed it for `x4` to `x6`. It was dropped when the branch was rebased onto T407, whose traced rule (no push between a carried object and its holder, nor with +0x120 bit 1 set) covers the case: Xemnas rides on Sora's bone 16386.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` | PASS: 1284 passed, 1 ignored on T418's base, 1283 on T407's (once earlier, on T417's, the real-time `visual::frame_limit` test failed under load: 58 ticks in 66 tick times; it passed in every other run) |
| Smoke, `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| eh19 before (`s-xemnas`, T404) | 44 hits, all 0; no reaction offer; Sora drained the whole run |
| Zone tags only (`x1`, `x2`) | Sora and Xemnas tagged 49 in the arena; Sora 48 at the skyscraper's base; signal 83 posted; still no offer (the actor's offer was dropped) |
| With the actor offer (`x3`) | 561 offered at tick 2984 and taken at 2990; afterwards the pair drifted away (the push) |
| With the push rule (`x4`, `x5`) | `x5`: 561 taken at 2990; Sora's hit at 4268 does 6 (Xemnas held at 1 HP by the tour, now 0); mission clears at 4456 |
| Rebased onto T405 (`x6`, 4800 ticks) | PASS: same as `x5` (561 at 2984 and 2990, hit for 6 at 4268, clear at 4456) |
| Rebased onto T420 (`x7`, 4800 ticks) | Did not clear: as in `x1`, Sora reached Xemnas before his warp. His combo knocked Xemnas down at 0 damage every time he started the warp, so neither reached the skyscraper. The tour's timing decides which way a run goes; with both fixes, 3 of 6 runs (`x5`, `x6`, `x8`) clear |
| Rebased onto T407 (`x8` on T417, `x9` on T407) | `x8` PASS: 561 taken at 2990, hit for 6 at 4268, clear at 4456. `x9` did not clear: Xemnas was knocked down the skyscraper's face by Sora's air combos and his warp to the front never finished, so the command's condition (work +148) never held while Sora stood in zone 48 |
| Against the installed game | NOT RUN |
| By hand | NOT RUN |

## Uncertainty

- After 561, Sora stays in Xemnas's capture motion for about 1000 ticks (2991 to 4007), and the follow-up commands 562 to 564 (TR11 branches, motions 253-255 / 214-216) are never offered. The rewrite does not yet carry out the run up the skyscraper that the game plays there. Hook 525 on Sora and the detach were not traced.
- Party members and the objects scripts make are not tagged. Sora's spawn serial in his zone signals is taken as 0. The player gate of FUN_1403a4f90 (+0x9b8 bit 2) is not modelled.
- `trap_sheet_set_element_rate` stores the given rate. The game scales it by the ENMP row's own weakness (`base * rate / 100`, truncated to a byte). This is the same for B_EX170, whose rates are all 100, but not for every enemy.
- In `x1` and `x7`, Sora's combo knocked Xemnas down at 0 damage before he could warp, and the tour never reached the skyscraper's base. FUN_140410d60 has no zero-damage test before the reaction (vt+200), so a player who keeps attacking probably can hold him down too. The reaction routine itself was not read.

## Verdict

PASS for the zone tags, for the actor's reaction command and for this fight's clear in the 1-HP tour. The rest of the skyscraper sequence after 561 is open.

## Next

Xemnas's reaction chain after 561: the follow-up offers, Sora's run up the building and the detach. Then the element-rate scaling for every enemy.
