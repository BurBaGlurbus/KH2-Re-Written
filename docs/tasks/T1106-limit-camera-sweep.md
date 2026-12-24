# T1106 — A limit camera sweeps Sora out of the walls (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: party limits (P15 work) in the test room only; no gameplay gate moves. Prerequisites: T721 (limit cameras),
T1105, the map collision port (`collision::solve_with`). Build identity: local `main` at `546fe640` plus this change,
Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's
uncommitted made-cutscene and player edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g191h\` and `g191k\`: FUN_1403d8cf0, FUN_1403b9ac0, and the floats at
0x1405b4fe8 and 0x140623be4); the collision record's layout in the private collision spec (`collide-01`); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\mul7`, `riku11` and `riku12`.

## What the game does

When 2:50 starts a limit's camera and the limit file holds that event, FUN_1403d8cf0 calls FUN_1403b9ac0 on Sora
before it reads his place for the camera, with 500 (DAT_1405b4fe8) and 2:50's flag argument. FUN_1403b9ac0:

- copies his collision record (obj+0x6d0), sets its start to his position and its move to none;
- sets the record's mode bits (CB+0x70 bits 1-2) to 2, and bit 0 (airborne) to the flag;
- grows the record's radius (CB+0x20, and its copy at +0x28) by 100 (DAT_140623be4) up to 500, solving
  (FUN_14016fec0) at each step from the last step's result;
- for a grounded sweep, stops at the first step whose result has no floor (CB+0x74 bit 0); when that is the first
  step, Sora is not moved at all;
- otherwise places Sora at the last result (FUN_1403b6510).

The camera's base and the radius push (T1105) then use the new place.

## Changes

- `area::MapWorld::sweep_out`: FUN_1403b9ac0's growing solve on the map and the objects' meshes that are switched on.
  `RoomWorld::sweep_out` passes it on, and gives None on the flat test floor.
- `party_limit`: when 2:50's event is in the limit file, Sora is swept within 500 (`CAMERA_SWEEP`) before his place
  is read. The scene's player and the room's Sora are both moved. The sweep is logged as `limit_camera_sweep` with
  the floor under Sora's start.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Mulan's limit in mu00 (`limits-area-mu.json`, `KH2RW_GUEST_LIMIT_TOUR=1`, `KH2RW_TOUR_SORA_HP=999`), `mul7` | PASS. Camera "00" at 1001: a grounded sweep moves Sora 409, and the camera starts there. Camera "10" at 1380 has the flag set: an airborne sweep moves him 195. 0 faults |
| Riku's limit in eh (`limits-area-eh.json`, `--sandbox`), `riku12` (no autoplay) | PASS. Camera "10" at 1218: Sora on the floor (-900) is moved 378 by a grounded sweep |
| The same with `--autoplay`, `riku11` | PASS. At 1218 Sora is in a limit motion whose height changes tick to tick (-814 at 1170, -762 at 1200); the first step finds no floor under him, so he is not moved, as the exe's rule says |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The moves (195 to 409) are large. They follow from the solve port with a 500 radius; where the installed game puts
  Sora at these spots was not watched.
- FUN_1403b6510 is taken as a plain placement, as `obj_set_pos_trans` already treats it; its other effects were not
  read.
- The flat test floor has no walls, so no sweep is made there.

## Verdict

PASS for the change: Sora is swept out of the walls before a limit's camera starts, grounded or airborne.

## Next task

#191's last items: op 0x31's end and op 0x46's mode byte, Mulan's second-slot object.
