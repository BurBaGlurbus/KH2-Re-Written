# T1085 — The guest limits' props are drawn and run their own scripts (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T721 (the guest
limits, the `Props` stand-in), T1081 (Simba's limit). Build identity: local `main` at `3a588e2b` plus this
change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another
thread's uncommitted made-cutscene edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the limit programs' listings from T721 (`%USERPROFILE%\kh2-limits\limt\`
`tron.limi.txt`, `riku.limi.txt`, `jack.limi.txt`, `list.txt`); the runs `runs\tron*`, `runs\riku*` in
`%USERPROFILE%\kh2-issues-out\pass-20261202\` (logs, captures).

## What the game does

- The `limt` rows name the prop at +0x24: Tron's 0x6db (P_TR010) and Riku's 0x861 (P_EH010), both objentry type 9.
  Jack Sparrow's row names none, and his program calls no `sysobj_appear`. T721's note of 0x61a for him was wrong.
- Tron's program (`tron.limi.txt`):
  - It makes eight P_TR010 units (`sysobj_appear` 0x6db) and places each one.
  - It sets their effects and plays effects on their motions' triggers.
  - It offers command 465 on the Limit row while a unit exists (`sysobj_is_exist`).
  - Command 465 shouts `tr_unit_stop` (`obj_act_shout`). The units' own scripts handle it and leave.
  - The program then waits on `limit_reference` and ends.
- Riku's program makes P_EH010 in command 572's branch, attaches it (`obj_attach`), fades it and starts its
  motion 0.

## What was wrong

- Each prop was a bare object (T721's `Props`): no model, motions or script.
- In Tron's limit the units never left, so 465 changed nothing. The limit never ended: the gauge ran below 0 and
  465 stayed on offer.
- The limit scene did not deliver the shouts its scripts made at all.

## Changes

- `party_limit`: the props come from the object table (`summon::Spawner`, with type 9 drawn). Each gets its
  entry's script, and its model and motions are read.
  - The scene's clip lookup falls back to the prop entry's motions.
  - The room poses and draws the props, through the summons' presenter. Their posing (`summon::MadeModels`) is
    now shared by the summons and the limits.
  - The log records each prop as it is first seen (`party_limit_prop`) and the props in `party_limit_tick`.
- `enemy::limit_scene`: a prop with a script gets its whole update (script included). A prop that is gone leaves
  the list, and the tick's shouts are delivered.
- `enemy_script::made_fighter` is the one test of a made object with a model to draw.
- Guest limit tour: once the reaction commands stop, it decides the Attack row's record, or the Limit row's when
  only that one has an offer (Tron's 465).

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p enemy --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Tron's limit in tr00 (`limits-area-tr.json`, `KH2RW_GUEST_LIMIT_TOUR=1`), `tron5` | PASS. The eight units are made at ticks 1067-1137 with their models read, rise to their place and play their motion, and are drawn (capture 1150). The finisher 465 at 1297 sends them off; none is left at 1320, and the limit ends at 1396 with 0 faults and 0 missing traps. Before the change (`tron1`) no prop was drawn, and the limit never ended (time −290 at tick 1590) |
| Riku's limit in eh (`limits-area-eh.json`), `riku3`-`riku6` | NOT REACHED. 570, 571 and 573 are taken, but 572, the command that makes the prop, was decided many times and never accepted (`Scene::can_decide`), so P_EH010 was never made. The gauge stays at 299 throughout (see Uncertainty) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- A prop is drawn at its place with its yaw. An attached prop's bone orientation is not applied, and Riku's
  attached prop has not been seen.
- The props' sounds and effects from their own motions' triggers are not scanned (as for a summon's made
  objects).
- Seen in passing, not traced:
  - Riku's limit gauge does not run (299 for 800 ticks), and his Attack-row 572 is never decidable.
  - In one eh run (`riku2`), Sora took enemy hits during Riku's limit and died at tick 1406.
  - After a limit ends, the command menu keeps the limit's reaction label (T296's open item).

## Verdict

PASS at run level for Tron's limit: its props are drawn, run their scripts, and leave on the finisher, and the
limit ends. Riku's prop is built on the same path but NOT REACHED in a run.

## Next task

Riku's limit: why 572 is not decidable and why the gauge holds at 299. Then see his prop attached.
