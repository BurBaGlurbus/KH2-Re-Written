# T627 — A loaded save's place keeps the room config's "stay": the "arrival run" into an exit was the tour's walk

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. No open issue fits (searched the open
list). Gate: development of area changes and saves in the test room; no gameplay gate moves. Prerequisites: T623
(the runs that found it, `jump_to_field` and `--load-image`), T323-T329 (saves). Build identity: detached worktree
from local `main` `504a97c8`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255),
validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t627\`
(`gh.cmd`, decompiles `dec\` of the zone task, the zone hit, the exit test and its direction test, the point
activation, the save's place and the jump; `logs\d1.log`). Plain Ghidra 12.1.4 headless, read-only, on the
`ghidra-kh2-t591` copy, no MCP. Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t627\` (`run.ps1`; `e1`,
`e2`, `f1`, `f2`, each with `.jsonl`, `.out`, `.err`, `cap-*`). The config `area-tt06-walk.json` (in the ignored
`.local\test-room\`) is `area-tt06-s.json` with `"stay": false`.

## What the executable does

- **Placement.** The area's point activation (FUN_1403ff550) makes each entity of an active point; an entity of
  spawn type 1 is made only when its argument is the current entrance (DAT_14071700a). Sora is that entrance's player
  entity, at its record's position and turn. Nothing in the activation, the save's place (FUN_1403a05f0) or the jump
  (FUN_140152990) starts a walk or a motion for him: no arrival walk was found.
- **Exits.** The zone task (FUN_1403a4f90 -> FUN_1403ff000 -> FUN_1403fe320 -> FUN_1403ffb40) tests each active
  point's zones against Sora every frame. An exit fires while he is inside its zone, the point not yet fired (bit 0):
  a zone of direction mode 0 at once, modes 1 and 2 only while he moves along the zone's facing (FUN_140421330 ->
  FUN_1403ba9e0, both dots at least a constant the rewrite takes as 0.7). There is no "leave the entrance first" arming. The rewrite's
  `area::Area::tick` / `exit` / `direction_ok` already follow this.

## Cause

Not the game: the test room's tour aid. In an unattended run whose config has no `"stay": true`, the room's
explore walk (`AreaRes::explore`, `area::exit_target`) steers Sora at the nearest exit that does not lead back, so
each run walks a chain of areas. `test_room::load` rebuilt the area config for a loaded save image with
`stay: false`, dropping the config's choice, so every `--load-image` tour walked Sora out (T623's `q1`..`q3`, `b3`,
`b4`: tick 0 already `Run`, the exit 18 to 64 ticks later). Hand play has no explore walk, and a door's jump in the
rewrite places Sora standing (T623's own `q1` shows him idle on tt04's entrance until the walk resumed at 186).

## Change

- `test_room::load`: a loaded save's place keeps the room config's `stay` (`config.area`'s, false without one).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS (see T626's `test.txt`, same tree) |
| `cargo build --locked --release -p main` | PASS |
| `f1`: T623's `b2.sav` (tt06 entrance 0) loaded, `area-tt06-s.json`, `--enemy-tour` (no stick of its own), `--frames 400` | PASS: Sora `Idle` from tick 0 to the end; moved 9.6 units in the first ticks by the party members' body push, then still at (-1116, 0, -300); no exit |
| `f2`: the same with `area-tt06-walk.json` (explore walk on) | PASS for the door: the walk takes Sora to exit point 59 at tick 64, the area changes to tt03 entrance 2 (`area_enter`), he stands there, then the walk goes on |
| `e1`, `e2`: the same pair under `--party-camp-tour` | The camp opens at 40 and holds both; `e1` idle until then, `e2` running. Not used for the verdict |
| A save at tt06 entrances 1 to 3, tt03 entrance 2 | NOT RUN (same code path) |
| A door to another world in hand play; side by side with the installed game | NOT RUN |

## Uncertainty

- No arrival walk was found in the routines read; that the game has none anywhere else (an event, a script) is not
  proved [I].
- In `f2` Sora is already 100 units from the entrance at the first logged tick: the explore walk runs before the
  first `state` record. Not followed up (tour aid only).

## Verdict

PASS for the cause and the change: a loaded save placed in tt06 leaves Sora standing at the entrance in a run with
`"stay": true`; walking into an exit still changes the area.

## Next

Nothing for the game here. A config meant to walk area chains from a loaded save should leave `"stay"` false.
