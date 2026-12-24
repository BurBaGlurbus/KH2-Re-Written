# T1121 — The area's enemy archives are read with the area (#163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy presentation in the test room only; no gate moves. Prerequisites: T278 (each enemy's sound bank, voice
bank and effects read on first appearance), T432 (the area's enemies read ahead). Build identity: local `main` at
`731dedb1` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the room runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\cup8c`
(before) and `arc1` (after). No Ghidra pass: T278 and T432 already record that the game loads an area's enemies with
it.

## What was left

#163: "Enemy sounds and effects from before an enemy's archive has loaded are lost (T278). The game loads the
archive with the area." T432 reads the area's fighters (model, motions, script, tables) ahead, but their object
archive (`obj/<model>.a.us`: sound bank, voice bank, effects) was still read only once an actor appeared.

## Changes

- `enemy_prepare`: when an area's fighters are read ahead (`prepare`, and an area load's `area_loaded`), each one's
  object archive is asked of `enemy_assets` too, which reads it on a worker and registers the banks and effects as
  before.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched file | PASS |
| `perf-diag` release build | PASS |
| Before: Pain and Panic round 8 (`issues-cup-he09-r8e.json`, `cup8c`) | The Shadows appear at tick 30; their archive (bank 252, effects) is in at 31 |
| After: the same, 200 ticks (`arc1`) | PASS. The archive is in at tick 0; the Shadows appear at 30 |
| An area with several fighter kinds | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The archives of objects an area does not name in its spawn points (a summoner's call, made objects) are still read
  as they appear, as T432's other reads are.
- Archives read for an area stay registered after it is left, as T278's do.

## Verdict

PASS for the change: an area's fighters have their sounds and effects before they appear.

## Next task

#163: `obj_set_stealth`'s draw (traced in T1110), the `answer_zero` natives.
