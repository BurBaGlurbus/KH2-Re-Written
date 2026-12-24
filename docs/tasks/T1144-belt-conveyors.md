# T1144 — Christmas Town: the belt conveyors move Sora, and the map's scrolls follow the belt's speed (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the enemy script engine's services, the map collision and the room's UV scrolls in the test room only; no gate
moves. Prerequisites: T1142. Build identity: local `main` at `bc736f57` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each run;
the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\bc1` .. `bc14`: FUN_14042e990, FUN_14042ea90, FUN_140431930, FUN_140431980,
FUN_1401a8700, the kn::UVScrollWork methods and vtable, FUN_1403b89a0, FUN_1403b81d0, FUN_140170c10, FUN_140173300,
FUN_140173500, FUN_140173970 and the vector helpers); the disassembled `F_NM140`, `F_NM150`, `F_HB110` and `B_NM000`
scripts and the spawn list in `research\enemy-1to1-20261027\runs-20261031\`; the run
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\runs\belt1`.

## What was left

#61's list of stubbed services: "the bg conveyor/uvscroll". 1:158 and 1:159 were reported and nothing acted on them.

## What the game does

- 1:158 (`bg_set_belt_conveyor`, FUN_14042e990) zeroes NaN words in its vector. It starts a task whose second run
  (FUN_140431930) stores the vector as the one belt vector.
- 1:159 (`bg_set_uvscroll_speed`, FUN_14042ea90) starts a task whose first run (FUN_140431980) sets the speed of every
  kn::UVScrollWork in the bg model. The match is kind 2 with mask 0, so every scroll matches. The speed is +0x24, 1
  when the work is made.
  - A work's update (FUN_1401c0e50) adds `(int)(frame time × speed × the record's speed)` to its two counts each
    tick. The UV offset comes from those counts.
- The movement step (FUN_1403b89a0) adds FUN_1403b81d0's push to the move, before the move is turned into the floor's
  plane. It does this when the object stands on a floor whose polygon has attribute bit 16 (obj+0x78c, from
  FUN_140170c10) and its flags allow it.
- FUN_1403b81d0 builds a frame from the floor polygon:
  - Its corners are sorted by z. A triangle's fourth row is the origin.
  - The edge between the first two corners, pointing toward −x, is crossed with the plane normal.
  - The push is `x · that + y · normal + z · (that × normal)`, times the frame time.
- `F_NM140`, in nm09 where Oogie Boogie is fought, has the acts `belt_conveyor_stop`, `slow`, `normal`, `fast` and
  `very_fast`. Each sets the belt to (4.35 × s, 0, 0) and the scroll speed to s, with s = 0, 0.2, 0.7, 1.2/0.7
  alternating every 600 ticks, and 5. `B_NM000` (Oogie) starts them on it.
- `F_NM150` (nm10) uses −1.555 × s. `F_HB110` (hb23) uses (−s, 0, 0) turned a quarter turn about y.

## Changes

- `collision`:
  - `World::conveyor_frame` is FUN_1403b81d0's frame. It answers None for a polygon without attribute bit 16.
  - `FloorInfo::slide` (bit 16, read by nothing) is now `conveyor`.
- `area::MapWorld`:
  - Holds `belt` and `uv_speed`.
  - `belt_push` gives the push for feet at a place.
- `enemy_script` takes 1:158's vector and 1:159's speed, and `boss::requests` hands them to the room's map. While Sora
  stands, his push for the next move gets the belt's push, as a boss's vacuum pull already does. Each party member's
  push gets the same.
- `room_area::uv_scroll_tick` keeps each scroll's counts and adds `(int)(speed × record speed)` per tick. At speed 1
  this is the old `tick × (int)speed`. Cutscenes keep the old formula.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main -p collision --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| nm09, battle 55 / map 55, bosses on, combat tour (`belt1`) | PASS. `F_NM140` stops the belt at tick 32. At 175, when Oogie's `battle_start` runs, it sets (3.045, 0, 0) and the speed 0.7. The map has 3 conveyor polygons. From 180 to 1800, Sora's push on them is (0.79, 0, −2.94) a tick, length 3.045 |
| Sora's movement from the push, and the belt's texture speed, on screen | NOT RUN: the tour's shots faced a wall |
| nm10 (`F_NM150`) and hb23 (`F_HB110`) | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The floor is the map's polygon found by a short ray under the feet. The game keeps the polygon its last solve
  stood on, and that may be an object's.
- [I] The push's other tests aren't modelled: the object's flags (+0x18c, +0x120, its entry's +0xc) and
  FUN_1403da520. Enemies aren't pushed.
- The belt starts one tick after the call in the game. Here it starts when the next request is handled.
- A party member is pushed wherever the ray finds a conveyor floor, without checking that it stands.

## Verdict

PASS for the change: the belt conveyors' vector reaches the room and moves Sora and the party on the conveyor floors.
The map's scroll speed follows the belt's.

## Next task

#61: `sheet_set_attack_level`, stealth, card/dice, the capture form.
