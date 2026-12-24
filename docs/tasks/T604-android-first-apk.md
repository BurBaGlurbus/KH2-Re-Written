# T604 — Android: survey, plan and a first test APK (built, not run)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-12, briefed by the coordinator for burba's Android port (Samsung Galaxy A36). Gate: none; this is
platform work outside the gameplay gates, and no gate moves. Prerequisites: T333 (Linux port, the precedent), T313,
T384, T420, T427, T431 (the memory, CPU and load numbers the plan uses). Build identity: local `main` from `f13e3443`,
package 0.1.2, Rust 1.99.0 with the `aarch64-linux-android` target. Source: none. The test app reads no game data, and
no install was opened.

Private evidence (outside the checkout): `.local\android-port\report.md` (ignored), the build output
`target\android\` (ignored). Android tools in `%USERPROFILE%\Android\Sdk` (outside the checkout and any synced folder): NDK
r28c (28.2.13676358), build-tools 36.0.0 and platform 35 from Google's SDK repository, SHA-1s checked against its
index; JDK 26 already installed.

## What blocks Android

Read-only survey of the code; the plan in [docs/ANDROID.md](../ANDROID.md) answers each one.

1. **No entry point.** The launcher is a command-line `main`; Android loads a shared library and calls
   `android_main`. winit refuses to build for Android unless one of Bevy's activity features is on.
2. **No data folders.** `validation::host::local_data_root`, `steam_roots` and `install::game_documents` use XDG or
   `home_dir()` off Windows. Android sets no usable `HOME`, so saves, manifests and logs have nowhere to go, and the
   desktop smoke program panics on its `expect`.
3. **No way to reach the game folder.** No folder dialog off Windows, the browser lists Linux mount points, and scoped
   storage closes most of the phone to apps.
4. **One full scan on the phone.** Copied files have new times, so the first session hashes the executable and the
   twelve packages in full.
5. **Launcher fonts.** `launcher/paint.rs` searches Windows and Linux font folders only; Android's are in
   `/system/fonts`.
6. **Input.** No touch handling; gilrs has only a stub on Android, and winit passes pad buttons as keys and drops axes.
7. **Movies.** Media Foundation only (the non-Windows stub returns "unsupported").
8. **Relaunching.** The developer test list, the viewers, the Sephiroth child runs and the out-of-host hand-over start
   `current_exe` again with a program name. The normal game path already stays in one process (`host::run`).
9. **Skate 3 sound.** A downloaded desktop vgmstream program; Android cannot run it. Left out.
10. **Memory.** About 1.0-1.3 GiB committed on Windows; the working-set trim is Windows-only; the preload budget is
    RAM minus 6 GiB.

Already fine: no code selects DX12, so wgpu uses Vulkan; `source/audio` uses cpal off Windows, and cpal 0.18 uses
AAudio through the `ndk` crate with no shared libc++; every `cfg` pair in our code is `windows`/`not(windows)`, so
Android takes the Linux branches; there are no `build.rs` files; BC3 pages are decoded on the CPU, so no BC texture
support is needed.

## Changes

- `source/android` (new package `android`, library `kh2rw_android`, `cdylib`): Bevy with `android-native-activity`
  and wgpu's GLES backend beside Vulkan. `android_main` reads the activity's external and internal files folders,
  then runs a full-screen window that shows the version, the folder the install would be read from (and whether the
  game's executable is there; nothing is opened), where saves would go, the GPU and backend, the last touch and the
  last key. It logs touches, keys and life-cycle changes to logcat, uses Android's own font from `/system/fonts`,
  redraws only on input or once a second, and closes on Back or when sent to the background, then leaves the process.
  The workspace forbids unsafe code; this package denies it instead, so the one exported `android_main` can opt out.
- `source/android/AndroidManifest.xml`: NativeActivity, no Java code, minSdk 26 (AAudio), target 35, landscape,
  libraries mapped from the APK (`extractNativeLibs="false"`), Vulkan optional, GLES 3 required.
- `tools/Build-Android.ps1`: finds the SDK, NDK, build-tools, platform and JDK; links with the NDK's clang through
  target-only environment variables; strips the library; `aapt2 link`; adds the library uncompressed; `zipalign -P 16`;
  signs with the standard debug key (made once in `~\.android`). `-Install` runs `adb install -r`.
- Workspace: `source/android` is a member, not a default member, so plain desktop builds never build it. On desktop
  targets its library is empty. `Cargo.lock` gains the package and wgpu's GLES crates (additions only).
- `.gitignore`, `docs/ANDROID.md`, `docs/folder-guide.md`, `tools/README.md`, `CONTRIBUTING.md`.

Not changed: `rust-toolchain.toml` (the Android target is added with rustup, so desktop installs do not download it),
the launcher, the engine crates, the smoke program.

## Checks

| Check | Result |
| --- | --- |
| `tools/Build-Android.ps1` | PASS: `target\android\KH2RW-debug.apk`, 48,402,864 bytes (46.2 MiB) after the fix, version 0.1.2 code 102 |
| Install on burba's A36 (My Files) | FAIL with the first APK: "App not installed" (cause and fix below). PASS with the fixed APK (`a24cff72`), 2026-11-13 |
| Opens and draws on the A36 | PASS, burba's report: the window opens with readable text; the GPU line reads "Adreno (TM) 710 (Vulkan)", so wgpu chose Vulkan, not GLES |
| Touch, keys, Back, background, logcat, frame rate on the A36 | NOT RUN: not yet reported |
| `aapt2 dump badging` | PASS: package `io.github.kh2rewritten`, minSdk 26, target 35, launchable `android.app.NativeActivity`, native code `arm64-v8a` only, GLES 3 required, Vulkan optional |
| APK listing | FAIL at first: the library was deflated, not stored (see the fix below). Now PASS: `AndroidManifest.xml`, `resources.arsc`, `lib/arm64-v8a/libkh2rw_android.so` (48,377,608 bytes, stored), signature files; nothing else |
| `zipalign -c -P 16 4` | PASS |
| `apksigner verify -v` | PASS: v2 and v3 schemes, one signer, the debug key |
| `llvm-readelf` on the library | PASS: ELF64 AArch64 shared object; four LOAD segments aligned 0x4000 (16 KB pages); exports `android_main` and `ANativeActivity_onCreate`; needs only `libdl`, `liblog`, `libandroid`, `libm`, `libc` |
| `cargo clippy -p android --target aarch64-linux-android --release --locked -- -D warnings` | PASS |
| `cargo clippy -p android --all-targets --locked -- -D warnings` (Windows host, empty library) | PASS |
| `cargo check -p main -p android --lib --target aarch64-linux-android --release --locked` | PASS: the engine's library type-checks for Android with no source change. Not linked, not run |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS: 1682 passed, 0 failed, 1 ignored |
| `cargo build --locked` | PASS |
| `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| `--workspace --features main/skate3` clippy and test | NOT RUN: Skate 3 files are untouched; the new member's Bevy features are a subset of the launcher's |
| Emulator | NOT RUN |

### Fix after burba's first install: "App not installed"

burba sideloaded the first APK through My Files on the A36 and got "App not installed". The cause was the packing
step. .NET's `ZipArchive` at `CompressionLevel.NoCompression` still writes zip method 8 (deflate), so the library was
compressed: 48,377,608 bytes stored as 48,384,993, starting at byte 1359. With `extractNativeLibs="false"`, Android
installs an APK only if its native libraries are stored (method 0) and page-aligned. `zipalign -c -P 16` and
`apksigner verify` both passed it anyway, because they check alignment only for libraries that are already stored.
`aapt add -0 so` was tried and also compresses. The script now adds the library with the JDK's
`jar --update --no-compress --no-manifest`. After signing, it checks from the zip's central directory that the
library is stored and starts on a 16 KB boundary, and stops if not.

| Check | Before | After |
| --- | --- | --- |
| Library entry | method 8, data at byte 1359 | method 0, data at byte 16384 (16384 mod 16384 = 0) |
| APK size | 48,394,665 bytes | 48,402,864 bytes (46.2 MiB) |
| `aapt2 dump badging` | same package, versions, NativeActivity, arm64-v8a, no `testOnly` | unchanged |
| `apksigner verify -v` | v2 + v3, one signer | v2 + v3, one signer |
| `zipalign -c -P 16 4` | passed (did not see the problem) | passes |

The other suspects were ruled out by the badging and the manifest:
- no `android:testOnly`;
- `hasCode="false"` is set;
- minSdk 26 and targetSdk 35;
- `android.app.lib_name` is `kh2rw_android`, which matches the library;
- the app was never installed before, so no old signature conflicts.

The fixed APK's SHA-256 is `21D0CA678D6A11E8BAEEA13D8A3CB36F6ADA592BF1A40F13E11917C49C5D164A`. It has still not been
installed on a device.

## Uncertainty

- Only burba's on-screen report confirms the first run; no log was captured. An emulator was not tried: on this x86_64 PC it runs x86_64 system
  images, which would run the arm64 library through Android's ARM translation, so a pass there would say little about
  the A36.
- How touch coordinates map, what a Bluetooth pad sends, and whether leaving the process on suspend is clean are
  unverified.
- The library is 46 MiB stripped at `opt-level = 3`; size options are untried.

## Verdict

PASS for the build and the first run: the fixed APK installs on burba's Galaxy A36, opens, draws its text and renders
on the Adreno 710 through Vulkan; desktop checks pass. NOT RUN: touch, keys, Back and closing in the background are
not yet reported.

## Next

On burba's phone: install, open, touch, press Back, send to the background; send `adb logcat` output. Then milestone 2
of `docs/ANDROID.md`: start the host from `android_main`, with folders from the activity, `/system/fonts`, and no
relaunching.
