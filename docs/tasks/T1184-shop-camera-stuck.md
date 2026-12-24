# T1184 — The room's camera moves again after a Moogle's shop closes

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-05, requested by burba through the project's coordinator ("using the Moogle and then exiting it
leaves the camera fixed in one position permanently"). Gate: development of the test room's field camera and shop host
only; no gate moves. Prerequisites: T360 (the item shop), T1137 (the shop point's own model). Build identity: local
`main` at `08c6a9de` plus this change, Rust toolchain as pinned (other threads' uncommitted edits were in the working
tree, `room_state.rs` among them; only this change's lines were committed). Source: the selected Steam KH2FM build,
validated at each run; the install was only read.

Private evidence (outside the checkout):
- T360's shop spec, `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-20261102\shop33\shop-spec.md` §2 steps 3-7: the
  shop signal (FUN_1403a8b10 case 0x7f → FUN_1403aabe0 → FUN_1401518e0) only starts the overlay task; it reaches no
  script, object or camera, and the overlay's end (FUN_140151800) only clears the shop id. The field camera is simply
  not stepped while the overlay is up and goes on from where it was;
- this task's runs, listed under Checks.

## What was wrong

The shop screen shows its keeper's model (FUN_1402feb20) through the journal's model target, whose camera
(`JournalModelCamera`, a `Camera3d` rendering into an image) is made the first time a model is wanted and is kept for
the rest of the session. `CameraOnly`, the filter of every query for the room's own camera, left out the camp members'
model cameras (`MenuCamera`) and the talk snapshot camera but not this one. From the shop's first model on, two cameras
matched, `camera_control`'s `single_mut()` failed every frame, and the room's camera transform was never written again:
the view stood where it was when the shop opened, while the follow camera itself (and Sora) went on. The journal's
Character Files and a world screen's model (the Land of Dragons soldier) make the same camera, so they froze the view
the same way.

## Change

- `CameraOnly` (room_state.rs) also leaves out `JournalModelCamera`. Nothing else changes: as in the installed game, the
  shop never touches the field camera, and the follow camera goes on from its own state when the field steps again.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` on `room_state.rs` | PASS |
| `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo build --locked --release -p main` | PASS (`target/release/KH2RW.exe`, copied to `%USERPROFILE%\kh2-issues-out\t1184\bin` for the runs) |
| `t1184/after`: `area-mu00-s.json`, `KH2RW_TOUR_SHOP_POINT=400 --autoplay --capture-at 380,600,1840,1990` | Kupo's shop opens from its point (`shop_open` signal 0x70 at 401) and draws the Moogle in its model target (capture 2). The shop stays up behind its first notice, so the close is not reached in this run |
| `t1184/after3`: same area, `KH2RW_TOUR_SHOP=100:70`, `--party-camp-tour`, `KH2RW_TOUR_KEYS=200:4,260:4,320:4,400:8,460:8,520:8,580:8`, `KH2RW_TOUR_ZOOM=800-900`, captures 90/380/700/790/950 | PASS. `shop_open` 100, `shop_close` 478; the follow camera's zoom after the close (radius 420 → 500, `camera_zoom_lock` 810-900) shows on screen: capture 4 (950) is pulled back from capture 3 (790) |
| (`t1184/after2`, the same run: the window was minimized, captures 1x1; discarded) | — |
| The same runs before the change | NOT RUN (the cause is read from the query filter: `single_mut` on `CameraOnly` returns an error when two cameras match) |
| A person at the pad leaving a Moogle and turning the camera | NOT RUN |

## Uncertain

- The full suite was not run (standing rule); no unit test covers a Bevy query filter, so none was added.

## Verdict

PASS at build, lint and unattended-run level; a person at the pad NOT RUN. Next: burba leaves a Moogle's shop and
turns the camera; the journal's Character Files and the Land of Dragons soldier's screen should no longer freeze the
view either.
