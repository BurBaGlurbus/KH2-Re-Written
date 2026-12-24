# T1127 — `obj_set_bg_collision_type` sets the object's map collision class (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) in the test room only; no gate moves. Prerequisites: the enemy map body
(`enemy::env::MapBody`, its class), T850 (field gimmicks in the room). Build identity: local `main` at `ef0af8c1`
plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout
(another thread's uncommitted edits were in the working tree; this change touches none of their files). Source: the
selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the trap body `research\enemy-ai-20261016\out\traps-all\traps\
t1_200_*`; the class switch of the map query as `collision` already has it (FUN_1401741c0's); the script listings
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\` (F_HE030_*, F_WI400/410/420); the room runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\bg1` .. `bg8` (`bg8` a build with a temporary print and a tour
sweep that may start `dead`, neither kept).

## What was left

#61, the forwarded services no host handles: `obj_set_bg_collision_type` (1:200), called by seven scripts, was
reported and dropped.

## What the game does

- 1:200 (FUN_14042da80) writes the argument's low four bits into the object's map collision record at +0x740
  bits 3-6: the class its body and its map-line queries pass to the map (class 2 meets only polygons with
  attribute bit 6; the rewrite's `collision` crate already switches on it).
- Callers: the Coliseum's floating pots (F_HE030_S / _L and their `_FREE` forms), in their `dead` act after they go
  idle, so a broken pot's pieces meet only those polygons; and F_WI400/410/420 in wi02 when their unit argument
  is 99.

## Changes

- `enemy::traps::service`: 1:200 sets the object's class (`SysObj::map_class`) and its current map body's class,
  instead of forwarding the request.
- `enemy_script::ScriptBrain::set_map_body`: the class a script set stays over the class the model's body gives
  (the host sets the body each tick).

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| he00 btl 35 (`gim-he00-35.json`, `KH2RW_AREA_ENEMIES=1 KH2RW_FIELD_GIMMICKS=F_HE030_S`, `--enemy-combat-tour`), each pot's `dead` started at 300 (`bg8`, temporary build) | PASS for the call: all twenty F_HE030_S objects of the run (ids 1-20) reach it and take class 2. The pots have no map body in the room (none is given to them), so nothing they do changes yet |
| Ordinary room runs without the tour (`bg1` .. `bg7`) | The pots never die there; no call |
| A body with the class set meeting the map | NOT RUN (no object in a run has both) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The pots' map body: the room gives F_HE030_S none, so whether their pieces then fall through or stand on the
  floor in the game was not compared.

## Verdict

PASS for the change as read from the trap body; reached in a run, its effect not seen.

## Next task

#61: `obj_action_lightcycle` (4 scripts), the scope camera's natives (1:281/283/312-314).
