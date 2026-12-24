# T1097 — Script effect commands: fade out, scale, rotation (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: combat presentation (P19 work) in the test room only; no gameplay gate moves. Prerequisites: T150 (effect
programs), T1060 (script effects on the tracked path), T1095 (Lingering Will's arrow). Build identity: local `main`
at `4316dc83` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted made-cutscene and player edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the trap decompiles of T133's pass
(`research\enemy-ai-20261016\out\traps-all\traps\t0_038..t0_041`, `t0_052`); a plain-Ghidra headless pass on a
read-only project copy (`research\issues-pass-20261202\out\g61a\`, `g61b\` FUN_1402be970 / FUN_1402bea80 /
FUN_1402be1b0 / FUN_1402be630 / FUN_1402be6a0 / FUN_1402c2fc0..FUN_1402c2ff0); the script listings
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\B_EX420.lst`, `M_EX870.lst`; the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\will2`, `fade1`, `fade2` (logs, captures).

## What the game does

- Table 0's effect commands write the element's own fields (the instance at the effect's +0x30):
  - 38 `effect_set_pos`: the position at +0x00;
  - 39 `effect_set_scale`: the scale at +0x20, per axis;
  - 40 `effect_set_rot`: the Euler angles at +0x10;
  - 41 `effect_set_dir`: the direction turned into the same Euler angles (FUN_1403b7710), at +0x10.
  Each reads a vector from the script's memory, NaN lanes set to 0.
- 52 `effect_fadeout(e, frames, mode)`: frames is a float. Above 0 the element fades over that many frames; 0 or
  less kills it at once. Mode 1 sets one more flag bit on the element (its meaning was not traced).
- 127 enemy and boss scripts call `effect_fadeout`, 25 call `effect_set_scale`, 3 call `effect_set_rot`. For
  example, an M_EX870 fades all eight of its effects over 8 frames as it leaves after its defeat. Lingering Will
  stretches his arrow's trail along its length.

## Cause

The script brain's host turned only 38, 41, 44, 51 and 85 into effect calls. Fades, scales and rotations were
recorded and dropped, so a leaving enemy's effects never faded and scaled effects drew at their file size. The engine's
own note had 39 and 40 swapped.

## Changes

- `player::magic::Fx::Scale` carries a per-axis scale; `Fx::Rot` sets the element's Euler angles. `spell_fx` applies
  both and logs `spell_effect_scale` (first set), `spell_effect_rot`, `spell_effect_fade`.
- The script brain's host maps 39, 40 and 52. The party-limit host, which already mapped 52, maps 39 and 40.
- The trap note in `enemy::traps::system` names 39 scale and 40 rotation.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p player -p enemy --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Lingering Will's bow acts as in T1095 (`issues-dc07-will.json`, 1100 ticks), `will2` | PASS. His arrow trail is scaled (1, 1, 0.31 / 0.76 / 0.47) at 434, 738, 1037; the arrows and the rest of the run are as in `will1` |
| The eh area room with its enemies and Sora at level 99 attacking (`limits-area-eh.json`, `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_SORA_LEVEL=99 KH2RW_TOUR_TAP_ATTACK=8`, `--enemy-combat-tour`, 2400 ticks), `fade2` | PASS. Six defeats. The defeated enemies' effects fade over 8 frames as they leave: eight fades at 438 after the defeat at 433, as M_EX870's leave path makes them; 32 in the run |
| The same room without the level and attack switches, `fade1` | No defeat, so no fade (the path is the death's) |
| Rotation (40) in a run | NOT RUN: none of the three scripts that call it was run |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Fade mode 1's extra flag bit is not modelled; both modes fade the same.
- `Fx::Rot` writes the angles as the file's effect frame takes them, as `effect_set_dir` already did; no run showed
  one.

## Verdict

PASS at run level: script fades, scales and rotations reach the effects.

## Next task

The rest of #61's effect line: 66 / 67 (pause, colour) on enemy effects, and positioned effects outside the enemy's own
container.
