<h1 align="center">Running on Linux</h1>

<p align="center">
  <b>What to install, how to build it, and what still needs testing on a real desktop.</b>
</p>

<p align="center">
  <a href="../README.md">README</a> ·
  <a href="README.md">Documentation</a> ·
  <a href="folder-guide.md">Folder guide</a> ·
  <a href="CURRENT-STATE.md">Current state</a> ·
  <a href="milestones.md">Roadmap</a> ·
  <a href="controls.md">Controls</a> ·
  <a href="mods.md">Mods</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [1. System packages](#1-system-packages)
- [2. Game files](#2-game-files)
- [3. Build and run](#3-build-and-run)
- [If something goes wrong](#if-something-goes-wrong)
- [What works differently from Windows](#what-works-differently-from-windows)
- [What was changed, and what still blocks](#what-was-changed-and-what-still-blocks)
- [What to test first](#what-to-test-first)

</details>

> [!WARNING]
> KH2 Re:Written builds for Linux, and [T333](tasks/T333-linux-port.md) records how far that is proven. It builds and
> passes every test on Ubuntu (1191). `./build.sh` builds the launcher, the smoke test opens a
> window and exits cleanly, and the launcher opens with readable text. Those runs had a virtual X11 display and software
> Vulkan. **The game itself has never run on Linux:** no real KH2 install, real GPU, Wayland, sound or gamepad has been
> tried. Expect to find problems there; [what to test](#what-to-test-first) lists them in order.

> [!NOTE]
> No game files are distributed. You need your own Steam copy of Kingdom Hearts HD 1.5 + 2.5 ReMIX.

## 1. System packages

Debian or Ubuntu:

```bash
sudo apt install build-essential pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libx11-6 libxcursor1 libxrandr2 libxi6 libvulkan1 mesa-vulkan-drivers fonts-dejavu-core
```

Fedora:

```bash
sudo dnf install gcc gcc-c++ pkgconf-pkg-config alsa-lib-devel systemd-devel wayland-devel libxkbcommon-devel libxkbcommon-x11 libX11 libXcursor libXrandr libXi vulkan-loader mesa-vulkan-drivers dejavu-sans-fonts
```

Arch:

```bash
sudo pacman -S --needed base-devel pkgconf alsa-lib systemd-libs wayland libxkbcommon libxkbcommon-x11 libx11 libxcursor libxrandr libxi vulkan-icd-loader ttf-dejavu
```

The Fedora and Arch names come from those distributions' usual packaging and are not tested. Only the Debian/Ubuntu
development packages are exercised, by the CI job. With an NVIDIA
card, install its proprietary driver's Vulkan support instead of Mesa's; on Arch, also install your card's Vulkan driver
(`vulkan-radeon`, `vulkan-intel` or `nvidia-utils`).

Install Rust with [rustup](https://rustup.rs). `rust-toolchain.toml` then installs the pinned version on the first build.

## 2. Game files

Use either of these. Both work the same way, because the launcher checks the files themselves on every launch.

- **Steam on Linux.** Install the collection through Steam (Proton). The launcher looks in `~/.steam/steam`,
  `~/.local/share/Steam`, the Flatpak and Snap Steam folders, and every library they list.
- **A copy from Windows.** Copy the whole `KINGDOM HEARTS -HD 1.5+2.5 ReMIX-` folder to any Linux folder, then browse to
  it in the launcher. Keep the original file names and capitals. Only `KINGDOM HEARTS II FINAL MIX.exe` and
  `Image/dt/kh2_*.hed` / `.pkg` are required, but the launcher accepts the full folder.

Files copied from Windows are recognized as the same build, because a build's identity ignores the folder and file
times. The first launch on Linux still runs a full scan, because manifests are made per folder. It is read-only, like
the Windows scan. The game folder must stay outside the launcher's data folder.

## 3. Build and run

```bash
./build.sh
```

```bash
"target/release/KH2RW Launcher"
```

`./build.sh --debug` uses the faster development profile (`target/debug/`). If a
system package is missing, the script says which one before compiling.

The launcher's private files are in `~/.local/share/KH2FinalRewrite` (or under `XDG_DATA_HOME`), unless a
`.local/test-room` folder sits beside the checkout. Saves are in its `saves` folder. On first use, the original game's
save is read, never written, from the Proton prefix (`steamapps/compatdata/2552430/pfx/.../Documents/My Games/...`) or
from `~/Documents/My Games/...`. Key bindings from `config1525.dat` are found in the same places.

## If something goes wrong

| Problem | Try |
| --- | --- |
| No window, or a Wayland error | Run with `WAYLAND_DISPLAY` unset to use X11: `env -u WAYLAND_DISPLAY "target/release/KH2RW Launcher"` |
| No GPU adapter found | Install your card's Vulkan driver, then run `vulkaninfo --summary` (from `vulkan-tools`) to check it |
| "Sound output unavailable" in the output | Your sound server needs its ALSA route: `pipewire-alsa`, or `libasound2-plugins` for PulseAudio |
| "no usable system font found" | Install `fonts-dejavu-core`, or any `.ttf` under `/usr/share/fonts` or `~/.fonts` |
| Pad not seen | Your user needs read access to `/dev/input/event*`; most desktops grant it, and `input` group membership is the usual fix |

Run the launcher from a terminal to see these messages. A failed test's last lines also appear in the launcher.

## What works differently from Windows

- **Wayland:** the launcher cannot hide itself while a test runs, because winit's `set_visible` does nothing there, so
  it stays on screen. Dropping a folder on the window does not work either; use Browse. Both work under X11.
- **Memory:** the Windows trim after a load (T313) has no Linux counterpart, so the resident size stays higher after a
  load. The game runs the same otherwise.
- **Launcher text:** without Trebuchet and Segoe UI it uses the nearest installed fonts (Liberation, Noto, then DejaVu).
  Those are wider, so long rows may fit differently.

## What was changed, and what still blocks

| Was blocking | Fix | State |
| --- | --- | --- |
| Bevy had no X11 or Wayland backend, so no window could open | `x11` and `wayland` features on Linux only (`source/main/Cargo.toml`) | Window opens under X11; Wayland not run |
| Sound was waveOut only, so the game was silent | cpal device (`source/audio/src/cpal_device.rs`), ALSA on Linux | Builds on CI; not run |
| Launcher refused to start without Windows fonts | Searches Linux's font folders (`launcher/paint.rs`) | Launcher opens with readable text |
| Browse listed drive letters, so nothing appeared | Home, `/`, `/mnt`, `/media`, `/run/media` (`launcher.rs`) | Builds on CI; not run |
| `%LOCALAPPDATA%` lookups | `validation::host::local_data_root`, XDG on Linux | Path logic unit tested |
| Steam found only under Program Files | `validation::host::steam_roots`: native, Flatpak, Snap, XDG | Path logic unit tested |
| Saves and bindings found only under `%USERPROFILE%` | `install::game_documents`: Proton prefix, then `~/Documents` | Prefix path unit tested |
| `build.bat` and `tools/Build-Launcher.ps1` are Windows only | `build.sh` | Built the release launcher on Ubuntu 24.04 |
| Smoke test required `LOCALAPPDATA` | `local_data_root` | Smoke run exits cleanly on Ubuntu 24.04 |
| CI only ran on Windows | `linux` job in `.github/workflows/ci.yml` | Passes on Ubuntu ([run](https://github.com/BurBaGlurbus/KH2-Re-Written/actions/runs/41328482482)) |

These needed no change:

- **Rendering:** Bevy's default backend on Linux is Vulkan, the same backend it picks on the owner's Windows PC (T237,
  T313). No code selects DX12.
- **Gamepads:** gilrs is cross-platform, and no XInput code is reachable.
- **File names:** the install's 13 required names match the code's exact capitals, and every other game file is found
  inside the packages by hash, not on the filesystem. A check of 832 `include!`, `#[path]` and `mod` references found no
  wrong case.
- **Child programs:** the game's parts run in one process (`host.rs`); the developer test list and the viewers restart
  the launcher through `current_exe`, whatever the file is called. Its Windows flags are already behind `cfg(windows)`.

`tools/*.ps1` are private research tools and stay Windows only. `tools/progress.py` is cross-platform.
Kingdom Hearts: Connected has its own copy of the engine with the same blockers, and is not part of this work.

## What to test first

Already passed on Ubuntu 24.04, with a virtual X11 display (Xvfb, no window manager) and software Vulkan (Mesa llvmpipe):
`./build.sh`, `cargo test --locked`, the smoke run (`cargo run -p main --locked -- --frames 180`), and the launcher
opening on "Select the game folder" with readable text. The smoke run panics without `libxkbcommon-x11-0`, which the
package lists above include.

Still to test, on a real desktop:

1. `./build.sh` on your own machine, then open the launcher.
2. The launcher takes your keyboard and mouse: the folder browser and the quick start guide have never been used.
3. It finds your install or browses to it, and finishes the scan. No real KH2 install has been scanned on Linux.
4. The title screen and test room render correctly under Vulkan on your GPU. Compare colors, the HUD, effects and the
   glow pass with Windows.
5. The same on Wayland, if your desktop uses it.
6. Sound plays without crackling. If it crackles, the 512-frame period in `cpal_device.rs` is the first thing to raise.
7. A gamepad works, including its button layout.
8. A save written on Linux loads, and the Proton save is found.
