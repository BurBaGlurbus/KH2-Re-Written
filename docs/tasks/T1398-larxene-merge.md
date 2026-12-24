# T1398: Larxene's Merge is offered, taken and thrown to its end (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #190 (boss reaction commands traced but never taken in a fight). |
| **Owner** | #190 thread 2026-12-19, through the project's coordinator. |
| **Prerequisites** | T1397; the boss script VM, its object list lending (`enemy_script::lend_objects`), the act sweep tour aid. |
| **Build/source identity** | local main at ee43beb5 (worktree `wt/issue-190`); the installed Steam KH2FM PC packages, selected source validated at each run. The install was only read. |

## Question

Larxene's script (`B_EX400`, the Garden of Assemblage data fight, hb 33) offers Merge (682) on one of the two copies
she splits into (unit argument 1 set to 20 and 30 by `atk_fdash_a` / `atk_fdash_b`). Its OBJ_DAMAGE turns the shape
group 5 on when the hit was a finisher (`damage_is_finish`, 2:92), the other copy exists
(`obj_search_by_unit_arg`, 1:292, with the other value) and that copy is blown, in a damage motion, or in motion 0,
2, 5, 48 or 49. A thread turns group 5 off again once the struck copy leaves its damage motion. Taken, TR11 shouts
`rc_throw` (the other copy vanishes), puts Sora in Larxene's capture 252, starts the struck copy's `rc_throw` (attached
to Sora at bone 0x4002, motion 151, vanish after its frame-300 trigger and its end) and makes a new copy appear with
unit argument 10 (`rc_throw_hit`, motion 152). Was it ever offered?

## Finding

1. It never was. A temporary trace of the script's services showed every finisher on the struck copy searching for
   its twin and finding nothing: the struck fighter's OBJ_DAMAGE ran with only its own objects in its world. The
   engine has one object list; the rewrite lends the other fighters' objects into a fighter's list while it ticks,
   but not while a hit lands on it.
2. Once the twin was found and Merge taken, the struck copy's motion 151 was replaced eight ticks later by 19, the
   landing of the finisher's blow, which kept flying after the grab. `obj_attach` (FUN_1403d9fe0) sets physics mode
   3 (FUN_1403b4da0(held, 3)), which replaces the blow's mode 4 and the flying blow's mode 8 (decompiled privately);
   the rewrite cleared the jump modes there but left the blow running.
3. The tour's act sweep cut the 300-frame throw short by forcing the next act while Sora was still captured.

## Change

- `enemy_battle_hits::actor_takes_hit`: while the struck fighter's OBJ_DAMAGE runs (`brain.hit`), the other fighters'
  objects are lent into its list and taken back after, as in its tick.
- `obj_attach` (1:18): `Sysobj::drop_blow` ends a blow in flight (modes 4 and 8, with its landing motion).
- [Tour aid] `KH2RW_TOUR_ACT_SWEEP` starts no act while Sora is held in a capture.

## Steps

Area-enemies combat tour on a private test-room config for hb 33 (programs 148), with
`KH2RW_TOUR_RC_SHAPE=682 KH2RW_TOUR_TAP_ATTACK=4 KH2RW_TOUR_KEEP=300 KH2RW_TOUR_SORA_HP=999`.

1. mg1-mg3 (`KH2RW_TOUR_ACT_SWEEP=300 KH2RW_TOUR_ACTS=atk_fdash_a_start`): finishers land on the copy with 30; with a
   temporary trace, its twin search finds nothing.
2. mg4-mg9, same aids, with the lending: the search finds the twin; mg5 offers and takes Merge (tick 993), the twin
   vanishes, the new copy plays 152, but the struck copy plays 19 at 1001 (traced to the blow's landing).
3. mg12-mg14 (`KH2RW_TOUR_ACT_SWEEP=250 KH2RW_TOUR_ACTS=atk_fdash_a_start,idle_long`, so the twin idles), with the
   attach fix and the sweep pause.

## Result (mg14)

| Tick | What happened |
|---|---|
| 957 | Merge offered and taken; struck copy (actor 7) starts `rc_throw`, motion 151 |
| 958 | Sora captured (Larxene's slot 252, 319 frames), placed at the arena's origin by the script's `obj_reset_pos` |
| 958 | the twin (actor 10) runs `vanish` (the `rc_throw` shout); reaped at 960 |
| 959 | a new copy (actor 11, unit argument 10) appears and plays 152 (`rc_throw_hit`) |
| 1275 | the struck copy runs `vanish` after 151's frame-300 trigger and end; reaped at 1276 |
| 1276 | Sora back to Idle; the new copy's unit argument back to 0, `mode_battle_boss` |

## Checks

- `cargo fmt --all`: my files clean (the pre-existing `test_room/summon.rs` diff left out).
- `cargo clippy -p enemy -p main --no-deps --all-targets --locked -- -D warnings`: `enemy` clean; `main` fails only on
  the three pre-existing lints in files this change does not touch (`boss.rs:59`, `reaction_command.rs:566`,
  `world_map/made.rs:222`).
- Tests: NOT RUN (the kept tests do not cover this).

## Uncertainty

- Runs are not tick-for-tick repeatable (mg10 and mg11 landed no finisher in the window with the same aids); mg12 and
  mg14 reached Merge with forced idles.
- Sora is placed at (0, 0, 0) by `obj_reset_pos` (1:153) with a zero vector; whether the exe reads that vector as a
  world place was not checked against the exe.
- The capture camera, the 14 bound effects at 151's trigger and the new copy's hit on Sora were not looked at.
- The lending during a hit covers Sora's and the party's hits on a fighter; hits from other paths (made objects,
  carried attacks) keep their own lending.

## Verdict

PASS for the offer, the take and the follow-up sequence (twin vanishes, new copy appears, struck copy throws and
vanishes, Sora free again) in run mg14.

## Next

Lingering Will's 722 "Fall" and 723 "Escape".
