# T1160 — Graphics API choice on the Graphics page

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

**2026-12-04: OpenGL removed** by burba's order ("get rid of open gl entirely"); see "OpenGL removed" at the end.
The setting now offers Auto, DirectX 12 and Vulkan.

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("in settings menu make it so you
can change from directx, Vulkan, and opengl").
Gate: none moves; a PC convenience of the rewrite, not an exe option. Prerequisites: the early renderer (T433),
the camp Settings screen's Graphics page (T708/T710). Build identity: local `main` at `e0dd8a72` plus this change,
Rust 1.99.0 Windows MSVC, Bevy 0.19.1 on wgpu 29.0.4, a release build from `tools/Build-Launcher.ps1` (other
threads' uncommitted edits were in the working tree; this change touches none of their files). Source: the selected
Steam KH2FM build, validated at each run; the install was only read. GPU: NVIDIA GeForce RTX 2070 SUPER, Windows 11.

Evidence (outside the checkout): `%USERPROFILE%\kh2-issues-out\gapi-t1160` (`run.sh`: a 15 s unattended test-room
run, `--frames 900 --capture-at 600`; `minimize.ps1`, `resize.ps1`; each run's stderr, log and capture).

## Changes

- `visual::settings`: `graphics_api` (index into `GRAPHICS_APIS`: Auto, DirectX 12, Vulkan, OpenGL; 0 by default, so
  an old file keeps today's behaviour). `graphics_apis()` offers all four on Windows, Auto/Vulkan/OpenGL on Linux, and
  no row elsewhere (Android keeps its own Vulkan-then-OpenGL ES order). The Graphics page gains a last row,
  "Graphics API", whose help says it takes effect when the game next starts. A value the platform does not offer
  reads as Auto.
- `main::early_renderer`:
  - `saved_api` reads the setting before the device thread starts. It reads from the settings file the first part
    reads: `KH2RW_SETTINGS_FILE`, else beside the part's configuration, else the data folder. Unattended runs keep
    Auto unless that variable is set.
  - `WgpuSettings.backends` is set to the one chosen backend. `WGPU_BACKEND` still overrides it.
  - When the chosen backend has no adapter, fails to create a device, or lacks what the renderer needs (`missing`),
    the device is created again on Auto with a `GPU: <API> could not start (...); using Auto` line. The
    `GPU: <name> (<backend>, created during the load)` line stays.
- `MinimizedSwapchainPlugin` (DirectX 12 only): a minimized window's surface keeps its last size instead of being
  reconfigured to 1 x 1. Without it, minimizing the window on DirectX 12 quit the game (see Findings).
- `source/main/Cargo.toml`: `bevy_render` with `gles` on Windows and Linux, for wgpu's OpenGL backend (WGL / EGL).
  No version changed; `Cargo.lock` only lists the direct dependency.

## Findings

- **OpenGL cannot draw this game as it is built.** The cameras blend on sRGB values (`CompositingSpace::Srgb`, the
  PC's look, T229). Bevy draws that into an `Rgba8Unorm` texture read through an sRGB view. The HUD canvas also
  writes its sRGB image through a plain view. Both need texture view formats (`DownlevelFlags::VIEW_FORMATS`), and
  wgpu-hal 29's GL backend never reports that flag. With `WGPU_BACKEND=gl` Bevy quit on the first frame: a
  validation error in `Device::create_texture` for `main_texture_a`. Chosen from the setting, OpenGL now falls back
  to Auto (Vulkan here) with that reason printed. To run on OpenGL, every camera, the 2D sheets and the HUD canvas
  would need a linear-compositing path. That work is not done.
- **DirectX 12 quit when the window was minimized.** Bevy configures a minimized window's surface at 1 x 1, and
  `IDXGISwapChain::ResizeBuffers` returned DXGI_ERROR_INVALID_CALL there. Bevy then quit on the render error. This
  happened in 2 of 4 unattended runs (the window was minimized from outside) and in a scripted minimize. Ordinary
  resizes (1280x720 → 984x561 → 1284x721) and Vulkan were fine. Fixed by `MinimizedSwapchainPlugin`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt` (rustfmt --check on the changed files) | PASS |
| `cargo clippy -p visual -p main --lib --bins --locked -- -D warnings` | PASS |
| `cargo test -p visual --lib --locked graphics_api_steps_saves_and_loads` (new: step, save, load, clamp) | PASS |
| `tools/Build-Launcher.ps1` release build | PASS |
| Run, `WGPU_BACKEND=vulkan` | PASS: `GPU: NVIDIA GeForce RTX 2070 SUPER (Vulkan, created during the load)`, no errors |
| Run, `WGPU_BACKEND=dx12` | PASS: `GPU: NVIDIA GeForce RTX 2070 SUPER (Dx12, created during the load)`. Its capture matches Vulkan's (0 of 921,600 pixels differ by more than 8) |
| Run, setting DirectX 12 (`graphics_api: 1`) | PASS: Dx12 line |
| Run, setting DirectX 12 + Anti-Aliasing, with a scripted minimize/restore, twice | PASS after the fix: MSAA edges smoother, refraction and glow drawn (FAIL before it: quit at the minimize) |
| Run, `WGPU_BACKEND=dx12` with a scripted resize | PASS |
| Run, Vulkan with a scripted minimize | PASS |
| Run, setting OpenGL (`graphics_api: 3`) | PASS for the fallback: `GPU: OpenGL could not start (the device has no texture view formats); using Auto`, then the Vulkan line |
| Run, `WGPU_BACKEND=gl` | FAIL as expected: GPU line `NVIDIA GeForce RTX 2070 SUPER/PCIe/SSE2 (Gl, ...)`, Bevy quits on the first frame (no view formats) |
| Run, Auto (no setting) | PASS: Vulkan, as before |
| The row on the camp Graphics page seen by a person | NOT RUN |
| Linux (EGL) and Android | NOT RUN |

The full test suite was not run, by the project's rule.

## Uncertainty

- Only one GPU (NVIDIA, Windows 11) was tried. Other drivers' DirectX 12 adapters were not tried.
- Exclusive fullscreen on DirectX 12 was not tried, nor a V-Sync change made while minimized.
- On Linux the OpenGL choice should fall back the same way (the same wgpu GL backend has no view formats), but it
  was not run.

## Verdict

PASS for the Graphics API setting with Auto, DirectX 12 and Vulkan, and for OpenGL's fallback. OpenGL itself does
not run (see Findings).

## Next

- If OpenGL should really draw: a linear-compositing path for GL devices (cameras, overlay sheets, HUD canvas,
  effect blends), or hide the OpenGL choice. This is burba's decision.

## OpenGL removed (2026-12-04)

burba's words: "get rid of open gl entirely". The coordinator passed this on. Commits: `d61c6dd2` reverts T1161's
OpenGL colour path. The next commit removes the choice.

- `GRAPHICS_APIS` is Auto, DirectX 12, Vulkan. Windows offers all three, Linux offers Auto and Vulkan, and
  elsewhere there is still no row. OpenGL's old saved index 3 reads as Auto (the existing clamp). The row's help
  reads "DirectX 12 or Vulkan".
- `source/main/Cargo.toml` no longer turns on `bevy_render`'s `gles`, and `Cargo.lock` loses that line. wgpu's
  OpenGL backend is not built in on Windows or Linux. Android's own build is unchanged.
- `early_renderer`:
  - The view-format check (`missing`) is gone, as it only ever caught OpenGL.
  - When `WGPU_BACKEND` names a backend that does not start, the device is now made on Auto too, with
    `GPU: WGPU_BACKEND=<value> could not start; using Auto`. Before, Bevy stopped there.
  - The Auto retry and `RenderPlugin`'s own creation use every built-in backend whatever the variable says
    (`auto_settings`).
  - The DirectX 12 minimize fix stays.

| Check (OpenGL removed) | Result |
| --- | --- |
| `cargo fmt` (rustfmt --check on the changed files) | PASS |
| `cargo clippy -p visual -p main --lib --bins --locked -- -D warnings` | PASS |
| `cargo test -p visual --lib --locked graphics_api_steps_saves_and_loads` (now also: a saved 3, OpenGL, reads as Auto) | PASS |
| `tools/Build-Launcher.ps1` release build | PASS. Other threads' uncommitted edits were in the tree (fog, enemy scripts); this change touches none of their files |
| Run, Auto | PASS: `GPU: NVIDIA GeForce RTX 2070 SUPER (Vulkan, created during the load)`, no errors; capture identical to this record's first Auto capture (0 pixels) |
| Run, setting DirectX 12 | PASS: `GPU: NVIDIA GeForce RTX 2070 SUPER (Dx12, created during the load)`, no errors. Captures at ticks 300/450/600/750 match Vulkan's exactly; tick 600 matches the first DirectX 12 capture (0 pixels) |
| Run, `WGPU_BACKEND=gl` | PASS: `GPU: WGPU_BACKEND=gl could not start; using Auto`, then the Vulkan line, exit 0. Bevy's "no GPU" panic message is printed once from the caught first try |
| Run, a settings file that still says OpenGL (`graphics_api: 3`) | PASS: Vulkan line (Auto), no message |

One finding is unexplained. An earlier release build of the same source drew one sparkle of Donald's spell
differently at tick 600 on DirectX 12: 7,644 pixels in a 100 x 100 px box, seen in both of that build's runs.
Vulkan in that build matched. A build with `gles` back on matched again, and so did the final build without it.
No DirectX 12 code changes with that feature, so this reads as an ordering effect of the binary, not a drawing
difference. It was not chased further.
