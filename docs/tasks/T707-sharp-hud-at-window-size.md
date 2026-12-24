# T707 — The field HUD drawn at the window's resolution

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, briefed by the coordinator from burba's report: the HUD looks low resolution next to the
installed game's, which is much sharper. Gate: presentation only (P19 playable room); no gameplay gate moves.
Prerequisites: T237 (HD replacements), T420 (the HUD canvas on the GPU). Build identity: local `main` after
`490c99bb`, package 0.1.2. Source: the selected Steam KH2FM build, validated by each run; the install was only read.

Evidence (outside the checkout): two room runs in this session's scratch folder, borderless full screen on a
2560x1440 monitor (`KH2RW_SETTINGS_FILE` with display 1), `--autoplay --capture-at 400 --frames 500`, one with
`KH2RW_HUD_COMPARE` set (which keeps the old fixed canvas) and one without; crops of the command menu and the gauge
side by side.

## Cause

The field HUD is drawn into one canvas image which `compose_2d` then stretches over the whole window. The canvas
was sized once at room start from the first HUD sheet's HD texel scale: the remaster's HUD sheets are 2x, so the
canvas was 1366x832 whatever the window. At 1080p it was blown up 1.4x, at 1440p 1.7x (both bilinear), so every
edge and letter of the HD art came out soft. The HD sheets themselves were decoded at full size; the loss was only
in that second stretch.

## Change

- `screen_compose::resize_hud` (before `hud_present`): the canvas image follows the window's physical size, one
  canvas pixel per window pixel, and the 2D layer's sheet size with it. The HD sheets are now sampled straight at
  the screen's density.
- The canvas scale is per axis (`Hud::scale`, `hud_canvas::canvas_size`, `HudCanvas::draw` take `[f32; 2]`): the
  683x416 layout is stretched to 16:9, so one scale cannot be one to one on both axes.
- `hud_canvas::draw` waits a frame when the image and the frame's draws disagree in size (the frame of a resize),
  keeping the last picture.
- `KH2RW_HUD_COMPARE` keeps the fixed scale so the software canvas comparison still lines up.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main`, `cargo clippy -p visual -p main --all-targets --locked -- -D warnings`, rustfmt on the changed files | PASS |
| Release build, room run full screen at 2560x1440: log shows `HUD canvas resized to 2560x1440`; HUD art, menu text, gauge and faces visibly sharper than the old 1366x832 canvas in the side-by-side crops | PASS |
| Unit tests | NOT RUN: the HUD canvas tests went with T706; none cover this. |
| Installed-game comparison at the same resolution | NOT RUN (owner's report only). |

## Uncertainty

Below 1366x832 the 2x sheets are now minified straight into the canvas without mipmaps, as the old path did at the
compose stretch; the picture there is no worse but not checked. Camp and other full-screen menus draw through their
own paths and were not touched.

Verdict: PASS for the change. Next: compare against the installed game at the owner's resolution if any HUD part
still looks off.
