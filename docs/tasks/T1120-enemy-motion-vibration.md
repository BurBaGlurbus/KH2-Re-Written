# T1120 — Enemies' motions shake the pad (frame event 31) (#163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy presentation in the test room only; no gate moves. Prerequisites: T190 (controller vibration: the `vbrt`
waves and Sora's frame event 31). Build identity: local `main` at `1a7fcee0` plus this change, Rust 1.99.0 Windows
MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in
the working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g163a\` .. `g163c\`: FUN_1403eefc0, FUN_1403a6420, FUN_14019ae60, and the
references to FUN_1403eefc0 and DAT_142ae59e0); a census of frame event 31 over the enemy and object motion sets made
with a throwaway example (not kept), `%USERPROFILE%\kh2-issues-out\pass-20261202\vib31.txt`; the roster runs
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\runs\vib1` .. `vib3`.

## What was left

#163, engine pieces: "frame event 31 (`FUN_1403eefc0`)". T190 ported it for Sora only. An enemy's frame event 31 was
reported as an unhandled motion event.

## What the game does

- The motion player's frame events (FUN_14040dd70) call FUN_1403eefc0 for event 31 with its parameter, for any
  object; that is its only call.
- FUN_1403eefc0 looks the id up in the battle archive's vibration table (DAT_142ae59e0, stored at load by
  FUN_1403eef80), finds the wave (FUN_1403a6420) and starts it (FUN_14019ae60), replacing a wave already running.
- Census: 229 frame events 31 in the motion sets of the objects that have script listings (797 names, Sora's forms
  among them), for example 29 in B_HE100 (Cerberus: its
  bites and rushes), 24 in B_EX130, 20 in B_LK120, 19 in B_EX170_LAST.

## Changes

- `enemy_script`: a script object's frame event 31 records its id (the parameter after the motion slot);
  `ScriptReports::vibrations` hands them over.
- `enemy_battle`: each id starts its wave from the battle archive's vibration library, as Sora's frame event does.
  Logged as `vibration_start` with the actor.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Roster of six bosses with no act forced (`vib1`) | Only Sora's waves: none of the enemies played a motion with the event |
| Roster B_HE100 with `call_dark_zako` forced (`vib2`) | None: motion 207 has no event 31 |
| Roster B_HE100 with `atk_bite` forced (`vib3`) | PASS. Motion 203 starts at 500; wave 7 starts at 524, 532, 536, 564, 568 and 576, its event frames 24, 32, 36, 64, 68 and 76; again from 700. Each id is found in the library |
| The pad felt in hand | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Only script brains report the event; the room's own Shadow, Dusk and Soldier brains (not scripts) do not.
- Objects that are not the room's battle actors (script-only objects, the party) are not covered.

## Verdict

PASS for the change: an enemy's frame event 31 starts its vibration wave.

## Next task

#163: `obj_set_stealth`'s draw (traced in T1110).
