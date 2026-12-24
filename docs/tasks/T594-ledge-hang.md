# T594 — The ledge hang (YS::ACTION_HANG), so camera mode 6 runs

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #53. Gate: development of the
test room's movement and camera; no final gate is inferred. Prerequisites: T593 (camera mode 6), T105 (the jump
update FUN_1403cb680), T217/T219 (the map solver), T207 (obj+0x124 bit 14). Build identity: detached worktree from
local `main` `a9b128a6`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255), validated
each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t594\`
(`t594-spec.md`; decompiles, data dumps and operand searches `out\a1`..`out\a6`, `b1`, `c1`, `d1`..`d3`; logs `logs\`;
census scripts `scripts\`). Plain Ghidra 12.1.4 headless on the read-only project copy `ghidra-kh2-t593`, no MCP.
Runs and the map census: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t594\` (`hang-census.txt`, private
map copies `maps\`, runs `hang-hb08`, `hang-hb08b` with their `.jsonl`, `.out`, `.err` and captures, `dbg1`,
`dbg2`, `test.txt`, `smoke.*`).

## Is the hang reachable?

Yes. The gate before FUN_14040ea20 in the jump update FUN_1403cb680 is: a player-type object (obj+0x6c8 bit 2), an ANB range 0–2 active (obj+0x18c & 0x1c; FALL has one throughout), not (obj+0x6c8 bit 1 and obj+0x9b8 bit 2), and the arc's time past its rise + 6 (a plain fall: past 15). FUN_14040ea20 then needs the object's PRTY record (obj+0x148, stored by FUN_14040a480) with a nonzero word 5, and obj+0x124 bit 14 clear.

Sora's record has words 4/5 = 150/210, as do most player and form records. Only Chicken Little's limit (FUN_1401cb6c0) sets bit 14. The edge search takes only collision polygons with attribute bit 0x400 (FUN_1401745c0(W, 0x400, 0x400, 0, 0) in FUN_140184e30); 55 of the 278 installed maps have them (Agrabah, Beast's Castle, Port Royal, Disney Castle, The World That Never Was, Hollow Bastion, Olympus, Land of Dragons, Halloween Town, Space Paranoids, Twilight Town): narrow floor strips along platform edges.

## What the executable does

- **The search (FUN_14040ea20).** A point the PRTY hang height (150) above the feet; a box from 30 above it to 60
  below it and 20 + the body radius (90, obj+0x6f0) sideways (SSTM +0x08, +0x0c, +0x10). FUN_140184e30 gathers the
  bit-0x400 polygons in the box and, per polygon, projects the point on each edge (FUN_140185400); the pick
  scores distance + 10 × the miss of the facing. The ledge point must sit in the box's height, at least the PRTY
  margin (210) above the last floor unless the floor ray missed, and within the side reach flat. The facing turns
  to the edge's left normal, the feet go one body radius back and 150 below the ledge, and a still solve there
  (FUN_1403ba3b0) must move them less than 5. Then action 2.
- **The hang (vtable 0x1405cd7d0).** Enter FUN_14040efa0: motion 7 and camera mode 6 for the lead player. Update
  FUN_14040ee70: the stick up (FUN_1403a8fa0 sets the request's +0x14 = −1 for action 2; it survives only under a
  range 0–2) plays motion 8 with FALL queued and ends mode 6; a polygon whose mesh is switched off (FUN_140171480)
  lets go. A Jump press under a range 0–2 calls the action's slot +0x48 (FUN_14040ef40): a fall from here with
  FALL blended over 16. The climb's end (FUN_14040edf0) falls with the last tick's displacement as take-off speed.

## Changes

- `collision`: the gather takes FUN_1401745c0's filter (`Filter`); `World::ledge` (FUN_140184e30 with
  FUN_140185400 and FUN_140184310), `World::polygon_live` (FUN_140173e90), `Ledge`, `LEDGE_ATTRIBUTE`.
- `player::ledge_hang` (new): `find` (FUN_14040ea20), `arc_allows` (the jump update's time test), `hold`
  (FUN_14040ee70 with the Jump branch), `climb_exit_velocity` (FUN_14040edf0), the `Ledges` trait, motion and
  constant names.
- `player`: `Params::hang`, `Input::stick_up`, `World::ledges`, `Player::hang` / `Hang`, the hang tried before the
  tick's action, `tick_hang` (hold, climb by motion 8's root motion through the solver, let go), `hang_camera`,
  `tour_drop` [tour aid]. `actor_physics`: PRTY words 4/5 and SSTM +0x08..+0x10.
- `follow_camera::FollowCamera::mode_number` (for logs).
- `main`: `MapWorld` implements `Ledges` (its last solve's floor, the still-solve fit, Sora's radius); the room
  follows the hang with `enter_hang` / `leave_hang` and logs `ledge_hang` and `camera_mode` events; motions 7 and 8
  are loaded for Sora and the forms; `KH2RW_TOUR_HANG=x,y,z,yaw,drop,climb` [tour aid] drops Sora at a point and
  pushes the stick up for ten ticks.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` (`test.txt`) | PASS (every binary; the wall-clock `frame_limit` test passed this time) |
| Smoke `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| New unit tests: edge search and filter, switched-off mesh; window, margin, reach, placement; hold; climb exit speed; a fall catches the ledge, the climb, Jump and a dead ledge let go | PASS |
| hb08 tour (`hang-hb08b`, `KH2RW_TOUR_HANG=875,1000,910,3.14159,330,420`) | PASS: dropped at 330, hangs at 351 on polygon 371 at (875, 850, 940); `camera_mode` 6 logged at 360 and 390 (capture 00 at 360); the climb at 420 ends mode 6; the fall at 449 (y 1050), lands on the platform at 502 |
| Let-go by Jump or a switched-off mesh in a run | NOT RUN (unit tests only) |
| By hand, or against the installed game | NOT RUN |

## Uncertainty

- The hang is tried before the tick's other work (commands, the frame step); the exe runs it in the jump mode's
  update after the input dispatch [I].
- While hanging only Jump and the stick are read; the dispatch's other commands in action 2 are not traced [U].
- The climb's root motion goes through the solver as airborne; that FUN_1403b89a0 solves in action 2 is [I].
- The obj+0x6c8 bit 1 / obj+0x9b8 bit 2 test is taken as passing for Sora [I]. Lion Sora, the merman and the cycle
  keep their own ticks and do not hang.
- The kind-0x11 shape for mode 6's anchor is still not fed (T593).
- The run drops Sora by a tour aid instead of a jump a player would make; the climb's look and speed were not
  compared with the game.

## Verdict

PASS for the change: the hang is reachable in this build (data and gates), is ported from the traced routines, and
camera mode 6 runs in an unattended hb08 run. No hand play and no side-by-side.

## Next

The dispatch's other commands while hanging; a jump-in tour on another map (tt07, bb00); the kind-0x11 anchor shape.
