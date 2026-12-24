# T708 — Every window shape and resolution: ultrawide view, 16:9 layout, bars on tall windows

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, briefed by the coordinator from burba's report: on a new 1440p monitor the game does not
scale correctly in full screen; fix it at every resolution. burba then asked for ultrawide support. Gate:
presentation only (P19 playable room); no gameplay gate moves. Prerequisites: T433 (one window host), T707 (the HUD
canvas at the window's resolution). Build identity: local `main` after `eb1e4463`, package 0.1.2. Source: the
selected Steam KH2FM build, validated by each run; the install was only read.

Evidence (outside the checkout, `%USERPROFILE%\kh2-fullscreen-out`): room runs of the arena config on a 2560x1440
monitor. Before: the 10:58 release build in Fullscreen and Borderless (both filled the screen at 2560x1440) and a
maximized 2560x1369 window (HUD and menus stretched sideways). After: an unattended run resized live through
1280x720, 2400x1000, 1280x800 and 2560x1080 (`--capture-at 240,900,1560,2220`), and a Borderless 2560x1440 run at
the 200% Resolution setting.

## Cause

The 2D layer (HUD canvas, menus, launcher, layouts) is made for 16:9 and was mapped onto the whole window with a
fixed 683x416 projection, so any other window shape stretched it: a maximized window under the taskbar, 16:10, or
21:9 and wider. The 3D scene followed the window's shape, so the two disagreed. Three smaller faults: the scene
target was clamped to 8192 per axis, which squashes the picture's shape at very high resolutions with the 200%
setting; the talk dissolve's snapshot stayed 1280x720; the event player's scene target kept its starting size after
a window or mode change. At 2560x1440 itself the field filled the screen correctly in both full-screen modes; the
soft HUD there was T707's fixed-size canvas.

## Change

- `visual::overlay::picture_rect` / `picture_size`: the largest 16:9 rectangle centred in the window (the whole
  window within a pixel of 16:9). `view_rect` / `view_size`: the whole window when it is wider than 16:9, else the
  picture.
- `letterbox` (Ui2dPlugin, before `CameraUpdateSystems`): every camera drawing to the primary window gets the view
  as its viewport (none when the view is the whole window), and the 2D layer's projection widens to the view, so
  the 16:9 layout keeps its proportions in the centre. `FullWindow` opts a camera out (the touch controls).
  `Ui2dFrame::widen`, `full_view` and `view_width`; `fill` covers the whole view.
- The 2D camera writes black outside the view (the room's clear colour is its sky).
- Field (`resize_scene`): the scene and afterimage targets follow the view times the Resolution setting
  (`scaled_target`, one scale for both sides under the 8192 limit), drawn with `full_view`; the dissolve snapshot
  follows the view. `resize_hud` sizes the HUD canvas to the picture.
- Event player: the scene target starts at and follows the view (`cutscene::resize_scene`), drawn across the view.
- Launcher: mouse positions map through the picture rectangle.

Ultrawide is Hor+: the scene keeps its vertical field of view and shows more at the sides; projected markers keep
their places because the layout's units are unchanged across the centre.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p visual -p main --locked -- -D warnings`, rustfmt on the changed files | PASS |
| Release build, live-resized room run: 2400x1000 and 2560x1080 fill the window with the HUD unstretched in the centre 16:9; 1280x800 shows 1280x720 with black bars above and below; log sizes agree | PASS |
| Borderless 2560x1440 at 200%: scene 5120x2880, HUD 2560x1440, same framing as the old build | PASS |
| Exclusive Fullscreen with the new build | NOT RUN: an unattended (always-on-bottom) window panics in winit when made exclusive full screen (old build too); the old build's attended run filled 2560x1440 |
| Unit tests | NOT RUN: the two remaining tests (T706) do not cover presentation |
| 4K, real ultrawide and 16:10 monitors; world map, event player, launcher and title at other shapes | NOT RUN |

## Uncertainty

Whether the PC original pillarboxes or letterboxes other shapes was not checked against the exe; the ultrawide view
follows the owner's request rather than the original. On ultrawide, the HUD canvas covers only the centre 16:9, so
lock-on and other HUD-canvas marks on targets beyond it are not drawn; the area-change iris covers only the centre;
movies and title layouts show black at the sides. The exe's own culling, where the rewrite follows it, may leave
objects missing at the far sides. The world map's 3D view now widens the same way (Hor+); not run.

Verdict: PASS for the checked shapes. Next: burba's check on the 1440p monitor in each mode; a run of the world map
and an event at 21:9.
