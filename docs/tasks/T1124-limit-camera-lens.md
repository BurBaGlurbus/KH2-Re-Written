# T1124 — The field camera takes a limit view's field of view and roll, and eases them back (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the party limits and the field camera in the test room; no gate moves. Prerequisites: T1114 (the
field camera comes back from a limit's last view). Build identity: local `main` at `8312a87d` plus this change, Rust
1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted
edits were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build,
validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g191p\`: FUN_140165700; `out\g191q.txt`: DAT_1406239c4) with T1114's
(`g191a`, `g191c`, `g191f`: FUN_140177f20, FUN_14019d000, FUN_14019ce90, FUN_14019cfc0, FUN_140164d00); the run
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\lens1` (a build with a temporary per-tick print of the lens, not
kept).

## What T1114 left

"The two other kept words (+0x44 and +0x78 of the event camera, the field camera's +0x28 / +0x2c) are not handed
over. They are probably the roll and the field of view."

## What the game does

- The words kept at the event's end are the projection's first parameter (FUN_14019ce90: +0x44) and the view's
  roll (FUN_14019d000: +0x78).
- The field camera's ease (FUN_140165700) springs three lanes each update: the look point, the eye and a third
  vector at +0x28 whose first two words are the field of view and the roll. It then hands +0x28 to the projection
  (FUN_14019dde0) and +0x2c to the look-at as its roll (FUN_14019d3d0).
- The third lane eases toward its goal (+0xa4) with the eye's gain, the same spring and damping (2.5, 0.5) and a
  rest length of 0.001 (DAT_1406239c4).
- FUN_140164d00 writes the kept words into +0x28 and +0x2c, so after a limit the field of view and roll ease back
  from the event's last ones.

## Changes

- `player::follow_camera::FollowCamera::lens`: field of view and roll. They are eased toward the mode's field of view
  and no roll as the third spring; a warp takes them at once. `fov()`, `roll()` and `vertical_fov()` read the lens.
- `FollowCamera::take_lens`: a view's vertical field of view turned into the follow camera's horizontal sense, and
  its roll.
- `room_simulate`: the limit camera's hand-over gives the lens the view's field of view and roll as well; logged in
  `limit_camera_hand_over`.
- `room_camera`: the follow camera's view turns by the lens's roll, as an event view does. The summon host's focal
  length reads the lens.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Mulan's limit in mu00 (`limits-area-mu.json`, `KH2RW_GUEST_LIMIT_TOUR=1 KH2RW_TOUR_SORA_HP=999`, `lens1`) | PASS. Camera "00" ends at 1188 with a 0.273 vertical field of view, handed over. The lens then goes 0.46, 0.55, 0.64 .. 1.12 at 1199, 1.28 at 1205, 1.47 at 1229 and 1.497 at 1259, toward the mode's 1.5. Before, the view jumped to 1.5 at once |
| A limit event with a roll handed over | NOT RUN: Mulan's last view has none |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The event's field of view is taken as vertical, as the rewrite's event cameras already use it; the conversion to
  the follow camera's horizontal sense is the inverse of `vertical_fov`.
- The roll keeps the sign the event views use in the room (`boss::Overlay::camera`).
- Mode changes now ease the field of view too, as the game's ease does; before they were instant.

## Verdict

PASS for the change: a limit's last field of view is handed over and eases back.

## Next task

#191: Mulan's second weapon slot object (`0062` motions) and the room's test enemy push.
