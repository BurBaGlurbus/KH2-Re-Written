# T598 — The strike direction rule, the boss's motion effects on the tracked path, the map effects' light tint

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #156 (the strike direction, the
boss's motion-triggered and death effects, the map effects' tint). Gate: development of hits and boss effects in the
test room; no final gate is inferred.
Prerequisites: T206 (boss framework), T222 / T402 (map hit record, attack ray), T224 (boss script effects tracked),
T410 (body-centre codes), T434 (ATTACK+0x28). Build identity: detached worktree from local `main` `a59848fe`, package
0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4
headless on a project copy of its own.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t598\`
(`out\d1`: FUN_1403d1430, FUN_1404373e0, FUN_1403d1660, FUN_1403d1730, FUN_1403b5b40, FUN_1403b56e0; `out\d2`:
FUN_1403cca30; `out\d3`: FUN_1403d23c0; `out\d4`: FUN_140437520, FUN_14040f1c0; `out\d5`: FUN_1403c7db0, FUN_1403d8650,
FUN_1403e1840; `out\d6`: FUN_140406a90, FUN_1402be970, FUN_1402be780; `out\d7`, `d9`, `d10`: FUN_1401626f0,
FUN_140162240, FUN_140162420, FUN_140162460, FUN_1403f7040; `out\vt2.txt` the ATTACK vtables; `out\dd1.txt`,
`out\r1.txt`, `out\r2.txt`; `t598-notes.md`). FUN_1403cf830 and FUN_1403ce740 decompiles from earlier passes
(`research\enemy-ai-20261016\out\atk\`, `research\ghidra-kh2-a4\cb-07\`), the boss death in
`research\sephiroth-01\revenge-01\revenge-damage-death-spec.md`. Runs under
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t598\`.

## Which open items were already done

- The attack ray's polygon in the map hit record: T402. The body-centre codes 0x4001 / 0x4009 from the boss's own
  collision: T410. The mission-start overlay: it plays (`Mission::start_event` starts at frame 0 when the mission
  loads; the Sephiroth run logs `mission_start`). Opcode 0x41 and the Tags: T501.
- The boss's death effect was already started on the tracked path (`Sysobj::die` posts an `EffectStart`, which the
  script brain's effect bridge plays since T224; the run shows element 0 on bone 161 among the tracked starts). What
  was missing is the overlay following it (below).

## What the executable does

**Strike direction.** FUN_1403ce740 builds the damage record; its direction (+0x00) is the attack's vt+0x10, except
for an ATKP row of reaction 5, which takes the flat unit vector from the attack's vt+0x8 point to the target.

- `YS::ATTACK` and `YS::ATTACK_OBJ` (motion windows) share vt+0x10 FUN_1403d1430: from the world position (+0x888, the
  copy of +0x70 that FUN_1403cca30 keeps) of the object in ATTACK+0x10 to the target (FUN_1403b5b40), flat and unit;
  without that object, the target's heading (+0x680) reversed, not flattened. vt+0x8 (FUN_1403d1660) is the position
  of the owner in +0xc.
- `YS::ATTACK_MAGIC` (spells and every script attack) has FUN_1404373e0: a line (+0x8 bit 5) takes the target's
  heading reversed; one that moved (bit 2) its movement (+0xe4 − +0xf4); else from its position (+0xe4) to the
  target. With no x and z, the reversed heading again; then flat and unit. vt+0x8 (FUN_140437520) is +0xe4.
- FUN_1403cf830 fills +0x10 with the owner, or with Sora (DAT_142a105d0) when the ATKP row's team (+0x8) is 1 (150 of
  the 2713 rows). The owner is the object that plays the window's motion (T434): the Keyblade object for a Keyblade
  window.

**Motion effects.** FUN_14040dd70 case 1 starts element `id` of the object's own container bound to it
(FUN_1402c6b30(container, id, 1, 1)) and hands the handle to the script's trigger 0x10 (FUN_1403e1840), unless the id
is in the motion's list at +0x1b8 (FUN_1403c7db0) or the container is the running limit's (FUN_1403d8650).

**The dead boss's base.** FUN_1403f8c60 keeps the death effect's handle in DAT_142ae7d38. FUN_140406a90 state 4 takes
the dead boss's matrix (DAT_142ae7d30 +0x40); state 8 puts the death effect's position (FUN_1402be970) in it while
the effect lives (FUN_1402be780), else it stops following.

**Map effects' tint.** FUN_1403f7040 is a per-frame task: the lights' tint goes to FUN_1401626f0, which, when the map
has its effect container (DAT_140abcbd0, set by FUN_140162240), sets the instance colour (+0x30, FUN_1402be1e0) of
every live element of the map's 64 groups (DAT_140abcc08) to the tint × DAT_1405a9c98 (1/128).

## Changes

- `player::combat::strike_direction`, `StrikeFrom` (Object / Magic) and `strike_from_player`: FUN_1403ce740 with both
  vt+0x10 rules and reaction 5. `battle_tables::Attack::team` reads ATKP +0x8.
- `enemy_battle_hits`: every hit's direction goes through it. Sora's Keyblade windows measure from the Keyblade's place
  (its hand matrix, as `keyblade_origin`), his own kit windows from him, a member's windows from the member, team-1
  rows from Sora, spells and members' spells by the magic rule from their centre (no longer the swept contact point).
  The target is the struck object's place and heading: the actor's, a made object's (new `MadeTarget::position` /
  `yaw`), Sora's. Script attacks and `attack_strike` on Sora and the party use the magic rule with the attack's own
  flags, position and previous position (`ScriptAttack::strike`, `take_strikes`); the actor's motion windows use the
  object rule from the actor. The fallback to Sora's facing is gone. The party's hit and spark direction
  (`party_room::Blow::direction`) use the member's place and heading.
- `enemy_script`: `Event::MotionEffect` (the engine's frame trigger 1) starts the element on the tracked path under the
  handle trigger 0x10 gave the script, bound to its object; `enemy_motion_fx::scan` no longer starts type-1 elements for
  such a brain (they went through `drive_fx`'s actor anchor, untracked and blind to bone codes).
- `enemy::world::World::dead_boss_effect` (DAT_142ae7d38) set by `Sysobj::die`; `ScriptBrain::dead_boss_effect_key`;
  `boss.rs`: the dead-boss overlay takes the boss's place once, then the tracked death effect's position while it
  lives (it was the TARGET shape's centre every tick).
- `drive_fx`: each map element's instance colour is the scene tint / 128 every frame (`map_tint_colour`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked --release -p main` | PASS (`cargo-test-final.txt`: all suites pass) |
| Unit tests `an_object_attack_strikes_from_its_source_and_flattens`, `reaction_five_pulls_from_the_attacks_own_point`, `a_magic_attack_takes_its_line_motion_or_centre`, `only_team_one_rows_strike_from_sora`, `a_map_element_takes_the_scene_tint_and_keeps_its_alpha`, the death-effect handle in `only_a_can_kill_attack_takes_a_bosss_last_hp` (generated data) | PASS |
| `--sephiroth-tour`, 2400 ticks, HP 30 at tick 400, release builds before (`a59848fe`) and after (`death-before`, `death-after`) | PASS: exit 0, no faults, he died at tick 871 and the mission cleared in both. The 7 motion effects that went untracked before (elements 41–44, 53, 58, 63) start tracked at the same ticks, on their bones (161, 163, 382, 0x4000). The same 6 hits on him, 4 on made objects, 11 actions; the overlays' camera records are the same (the death effect sits on bone 161 like the TARGET shape the stand-in used) |
| `--enemy-combat-tour` (arena 07), release before and after (`combat-before`, `combat-after`) | PASS: both verdicts pass; the knock directions change from tick 383 (Keyblade-based), so the runs part from there (17 hits against 16, Sora hit twice in both) |
| Final build (with the map tint) on the Sephiroth tour (`death-final`) | PASS: the same effect starts, hits, actions and mission records as `death-after` |
| The map tint in a run | NOT RUN: hb01 and arena 07 have no map elements running; the rule is unit-tested only |
| Against the installed game | NOT RUN |

## Uncertainty

- [I] A Keyblade window's owner is taken as the Keyblade object (T434's container finding); its place is the slot's
  hand matrix of the shown frame. A member's windows are taken from the member, not a weapon object.
- [I] The made object's place is its object position; the struck HIT sphere is still where the spark goes.
- [U] The motion's effect list at +0x1b8 (FUN_1403c7db0) and the limit container branch (FUN_1403d8650) are not
  modelled; a made object's motion effect starts where it stands, not bound (as its script effects do).
- [U] Motion-linked elements ending when the actor's next motion starts (FUN_1403c7300) are not done for actors,
  before or after this change.
- [U] FUN_1403f7040's stop and restart of the map effects at a black tint, FUN_1401714d0.
- An enemy ATKP row of team 1 is not looked for on hits on party members (such a row is Sora's side).

## Verdict

PASS for the change: the hit direction follows FUN_1403ce740 and both vt+0x10 rules everywhere a hit lands; the boss's
motion effects and his death effect are on the tracked path, and the overlay follows the death effect; the map
elements take the scene tint. Nothing is compared with the installed game.

## Next

#156: the map hit record's dynamic collider (+0x18 is still always 0: the script's line test does not try the object
meshes), the F_* gimmicks as spawned objects, which callers install the Tag 0–99 callback (DAT_140b651d8), the
black-tint stop of the map effects, the motion effect list (+0x1b8).
