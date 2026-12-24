# T727 — A world decoded ahead from the world map's landing menu

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-15, burba (through the project coordinator): "continue" after T725, whose open items
named world entry from the world map. Gate: none advanced (load-time work). Prerequisites: the one-window host
and its decode-ahead (T433), the world map's landing menu and field hand-over (#143), T725's Preload setting
scope. Build identity: local `main` after `d7532d1c`. Source: the selected Steam KH2FM build, validated by each
run; the install was only read.

Evidence, private and outside the checkout: `%USERPROFILE%\kh2-preload-out\runs\wm-off1`, `wm-off2`, `wm-on3`,
`wm-on4` (each `trace.txt` with `KH2RW_TRACE` marks, `stdout.txt`, `stderr.txt`, `summary.txt` with the peak
commit) and the script `wm.ps1` beside them; the runs keep their saves in their own folder (`KH2RW_SAVE_DIR`)
and start from a private test save of T705.

## Before

Landing in a world from the world map handed over to the field part, which then decoded everything (the room
part's prepare: models, area, battle tables, HUD, magic, limits, Sora's kit, sound banks, enemies): 2.6-2.8 s
from the hand-over to the field's first frame, on a black screen with the loading heart.

## Change

- `Landing::highlighted` (game/world_map): the target the landing menu would take now (the two-row menu's first
  row, the grid's point under the cursor; none for a blocked point, the episodes, a route menu or a closing menu).
- `world_landing::landing_ahead`: with the Preload setting, once the cursor has rested 45 frames on a point,
  the field for it is asked for ahead (`host::decode_ahead`) from its own save file (`handoff-ahead.sav`) and
  config (`test-room-wm-ahead.json`), with `--ahead-key`: a hash of the landing's save with the clocks set to
  zero and of the config. One field at a time (`host::ahead_busy`): a new point waits for the one decoding.
- `start_field`: when the landing's target is the one decoded ahead and its key is the same, the save is written
  again to the ahead file and the field starts with the same arguments, so the host takes the decoded part;
  otherwise the field starts as before (different arguments; the early part is dropped). A camp change, another
  point or a story change gives another key.
- The field part takes `--ahead-key` and, with it, reads the play time and the worlds' times from its save file
  again on entry (`game_save::refresh_clock`, as the world map's `refresh_clock` does for a part decoded ahead
  from a save point's menu).
- Test aid `KH2RW_WM_AUTOPLAY_LAND=1`: the world map's autoplay opens the landing menu and takes its first row
  or point.

## Checks

| Check | Result |
| --- | --- |
| Landing in Beast's Castle (bb01) from a test save, hand-over to the field's first frame, Preload off | 2,768 ms, 2,609 ms |
| Same, Preload on (`landing ahead bb01`, then `prefetched room` at the hand-over) | 409 ms, 352 ms; the field decoded in 2.7 s while the menu was up |
| Peak commit over the run | 2,956-2,973 MiB off, 3,040 MiB on; the decoded field is held while the menu is up and after a cancel (about +630 MiB beside the world map) until a landing or another point |
| `cargo fmt --all --check`, `cargo clippy -p main -p world_map --all-targets --locked -- -D warnings`, `cargo test -p world_map --lib highlighted` (1 test), release build with `skate3` | PASS |
| A landing after a camp change or another point (key mismatch path), the field's play time after a decoded-ahead landing, a person at the controls | NOT RUN |

Uncertainty: a part decoded ahead runs its prepare while the world map runs; the room's prepare is the same code
the host already runs ahead for the title and the save point, but global state it sets during prepare was not
audited for this pair. Verdict: PASS for the measured landing; the mismatch path and play time are unverified.
Next: drop a decoded field when the landing menu closes without landing if memory matters more; the area GPU
upload while the iris opens; the first summon's meshes.
