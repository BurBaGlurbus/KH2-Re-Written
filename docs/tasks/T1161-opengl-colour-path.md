# T1161 — OpenGL draws the game (linear compositing path)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

**Reverted 2026-12-04** (commit `d61c6dd2`): burba asked for OpenGL to be removed entirely. The code below is
gone, the OpenGL choice left the Graphics API setting and wgpu's OpenGL backend is no longer built in (see T1160,
"OpenGL removed"). This record is kept for what it found.

Owner Claude, 2026-12-04. burba chose to build OpenGL support instead of hiding the choice; it was passed on through
the project's coordinator ("Build OpenGL support"). Gate: none moves. This is a PC convenience of the rewrite. The
exe has no OpenGL renderer. Prerequisites: T1160 (the Graphics API setting), T229 (blending in the PC's gamma
space). Build identity: local `main` at `7bc8f840` plus this change, Rust 1.99.0 Windows MSVC, Bevy 0.19.1 on
wgpu 29.0.4, a release build from `tools/Build-Launcher.ps1`. Other threads' uncommitted edits were in the working
tree; this change touches none of their files. Source: the selected Steam KH2FM build, validated at each run; the
install was only read. GPU: NVIDIA GeForce RTX 2070 SUPER, Windows 11 (wgpu's WGL backend).

Evidence (outside the checkout): `%USERPROFILE%\kh2-issues-out\gapi-t1160`. `run.sh` does a 15 s unattended test-room
run (`--frames 900 --capture-at 600`, `CAP=` for other ticks). It holds each run's stderr, log and capture, plus the
side-by-side crops `cmp-vk-gl4.png`, `crop-vk-gl4.png` and `crop-shadow.png`.

## Changes

All of these switch on only when the device is OpenGL. On DirectX 12 and Vulkan the shaders get the same defines
and the pipelines the same descriptors as before. Their captures are byte-identical (see Checks).

- `visual::opengl`: one flag, set once from the device by `main::early_renderer` before any camera exists.
- Compositing:
  - Cameras on OpenGL composite in linear light. `effect_draw::compositing` and `scene_compositing` return
    `CompositingSpace::Linear` and drop the tone-mapping sRGB mark. Users: the scene cameras, the overlay sheets
    and the Drive afterimage.
  - The effect material and the overlay hand the blender exact sRGB-decoded values. The old `pow 2.2` branch was
    unused, since every caller asked for sRGB.
  - Reason: Bevy's sRGB compositing needs a texture view format (`Rgba8Unorm` stored, `Rgba8UnormSrgb` read), which
    wgpu's OpenGL backend never offers (T1160 Findings).
- HUD canvas: on OpenGL the canvas image has no view formats. The resolve writes the sRGB image itself and decodes
  first (`SRGB_TARGET`), so the stored bytes are the same.
- Glow and refraction: on an sRGB main texture (`SRGB_MAIN`) they convert at their edges. The glow's stencil copy
  reads gamma values and its add hands back linear ones. The refraction scales the gamma values by the vertex colour
  and then decodes. The blur and the tint therefore still work on the PC's values.
- Lens probe: GLSL cannot `textureLoad` a depth texture (WGSL-to-GLSL error at pipeline creation). On OpenGL the
  depth binds as an unfilterable float texture (`FLOAT_DEPTH`).
- `early_renderer::opengl_device`: an OpenGL device is created a second time, offering 4 storage textures per shader
  stage. Bevy's SSAO plugin needs 5, so it stays unloaded. Its depth preprocess gathers through a comparison
  sampler, which GLSL refuses, and Bevy quit while compiling it. The game never uses SSAO.
- Skinning: GPU skinning is off on OpenGL (`skin::enabled`). With it on, the arena floor's lines showed through
  Sora's body. `KH2RW_CPU_SKIN=1` cured that; `KH2RW_NO_SHADOWS` did not. The cause inside the GPU path was not
  found.
- Start-up prints `GPU: OpenGL: the cameras blend in linear light` after the GPU line. The T1160 fallback that
  rejected OpenGL for missing view formats is gone. A failed OpenGL device still falls back to Auto.

## What looks different on OpenGL

Compared with Vulkan at the same tick, 181,301 of 921,600 pixels differ and 74,856 differ by more than 8. The
opaque scene is the same: floor, walls, the HUD, the command menu, the party faces and text. The difference is in
blends, which now run on linear light instead of the PC's gamma values:

- Additive effects over dark ground are dimmer. Their soft edges almost vanish: Sora's halo and the hit flashes.
- Translucent dark things look lighter and greyer, such as the Shadow's body.
- The glow still blurs gamma values, but it is added in linear light.
- Sora is drawn by CPU skinning, which costs CPU in crowded rooms.

Matching the PC exactly on OpenGL would need an `Rgba8Unorm` main texture with gamma decoded by hand wherever Bevy
reads it (tone mapping, upscaling, its post passes). That is not done.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt` (rustfmt --check on the changed files) | PASS |
| `cargo clippy -p visual -p main --lib --bins --locked -- -D warnings` | PASS |
| `tools/Build-Launcher.ps1` release build | PASS |
| Run, `WGPU_BACKEND=gl` | PASS: `GPU: NVIDIA GeForce RTX 2070 SUPER/PCIe/SSE2 (Gl, created during the load)`, the OpenGL line, exit 0, capture made; Sora drawn whole |
| Run, setting OpenGL (`graphics_api: 3`) | PASS: same lines, exit 0 |
| Run, setting OpenGL + Anti-Aliasing | PASS: exit 0 |
| Run, Auto (Vulkan) | PASS: capture byte-identical to T1160's Auto capture (0 of 921,600 pixels differ) |
| Run, setting DirectX 12 | PASS: capture byte-identical to T1160's DirectX 12 capture and to Vulkan's (0 pixels) |
| Errors on OpenGL | About 1,320 wgpu-hal log lines per 15 s run, "heuristics assumed view dimension Cube rather than CubeArray" and "D2 rather than D2Array", from Bevy's light and shadow array bindings. They are logged at error level but are not fatal. Vulkan and DirectX 12: none |
| A person playing on OpenGL | NOT RUN |
| Linux (EGL), Android, other GPUs or drivers | NOT RUN |
| Cutscenes, world map, Gummi flight on OpenGL | NOT RUN (they use the same compositing calls) |

No new test was added: the change is shader and pipeline selection, which only a GPU run shows. The full test suite
was not run, by the project's rule.

## Uncertainty

- Why GPU skinning drew Sora see-through on OpenGL is not known. CPU skinning is a workaround, not a fix.
- The wgpu-hal "heuristics" lines suggest Bevy's shadow cube arrays may sample wrongly on OpenGL. Shadows looked
  right in the test room, but rooms with point-light shadows were not checked.
- `RenderCreation::Automatic` (the early device thread failing) does not set the OpenGL flag. If that path ever
  lands on OpenGL, Bevy would stop as in T1160.

## Verdict

Reverted. Before the revert: PASS: OpenGL starts and draws the test room from both the setting and `WGPU_BACKEND`, and DirectX 12 and Vulkan
are unchanged. Blends differ from the PC on OpenGL (see above). Play by a person is NOT RUN.

## Next

- If OpenGL should match the PC's blends: a gamma-stored main texture on OpenGL with hand decodes in Bevy's
  readers.
- Find the GPU-skinning fault on OpenGL, so the CPU path can be dropped there.
