# T1200 — The Light Cycle track's walls hold the cycle (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator ("work on issues"). Gate: the Light
Cycle race (#169); no gate moves. Prerequisites: T1174 (the track's streaming points make F_TR100). Build identity:
local `main` at `1461aa2c` plus this change, Rust 1.99.0 Windows MSVC, a release build (other threads' uncommitted
edits were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build,
validated at each run; the install was only read.

Private evidence (outside the checkout):
- `research\issues-20261207\out\colobj.txt` (the `collision_objects` example over the install);
- the T1174 run `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\lcs4` and the runs
  `%USERPROFILE%\kh2-issues-out\pass-20261207\runs\lw1` .. `lw4` (`room.sh`, `minigame-tr02.json`).

## What was left

T1174 made the walls stand but left "whether the walls stop the cycle (their collision wasn't traced)".

## What was found

- F_TR100's `obj/F_TR100.a.us` holds one collision mesh (BAR type 0x26, bone code 0x4000, 6 polygons). Its objentry
  +0x48 bit 6 is set, so the mesh pushes bodies from the start (FUN_1403da940 -> FUN_14040a2b0).
- The rewrite never joined that mesh. Each wall was refused as a battle actor ("combat collision entry absent or
  ambiguous" in `lcs4`), because its model has bones and no entry 23. Only a battle actor's meshes join the map
  (`enemy_battle`'s `add_colliders`). The exe has no such refusal.

## Changes

- `enemy_combat`: a field gimmick that takes part (`enemy_battle::field_gimmick`, types 8/13/23) may have no entry
  23 even with bones, as a script-only object already could. F_TR100 now joins its mesh as the room's other
  objects do (`object_colliders`). Boss-fight objects are left as they were.
- `tour_input`: tour aid `KH2RW_CYCLE_LEAN=<tick>:<x>` holds the stick's x on the Light Cycle from that tick.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --no-deps --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| release build | PASS |
| `lw1`: the race to 760, `KH2RW_AREA_ENEMIES=1` | PASS. 14 `object_colliders` for F_TR100 (1 mesh, solid, frames at the walls' places); no `enemy_battle_rejected`; the same Sora hits (1) as `lcs4` |
| `lw3` / `lw4`: the same with `KH2RW_CYCLE_LEAN=360:1` | PASS. The cycle drifts toward the wall at z 48000 and stops at 47890 from tick 459, riding along it to 600 (a graze: the push is sideways to the facing, so no crash). The capture at 470 shows Sora against the wall |
| Head-on crash into a wall; the later stretches of the track | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- [I] The stop 110 short of the wall is the cycle body's radius against the mesh. The installed game's distance
  was not measured.
- The mesh's polygons carry attribute bit 7 (attack polygons). Nothing in these runs hurt Sora from them.

## Verdict

PASS at run level: the walls hold the cycle; a head-on crash and the comparison with the installed game NOT RUN.

## Next

#169: the clear played by hand (round 18 recipe); F_TR110..F_TR130 on the later stretches.
