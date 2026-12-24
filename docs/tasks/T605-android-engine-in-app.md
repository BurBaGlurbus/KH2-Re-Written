# T605 — Android: the game's launcher and engine inside the app (built, not yet run on the phone)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's Android port (Samsung Galaxy A36). Milestone 2 of
[docs/ANDROID.md](../ANDROID.md). Gate: none. Prerequisite: T604, whose test app runs on the A36 (Adreno 710,
Vulkan). Build identity: local `main` from `b50a00fb`, package 0.1.2, Rust 1.99.0, `aarch64-linux-android`, NDK r28c.
Source: none was read. The minimal-file survey below measured file sizes in the selected Steam install without
opening any file.

Private evidence: the build output `target\android\` (ignored).

## Which files a phone needs

The code reads only the files `validation::required_files()` lists: `KINGDOM HEARTS II FINAL MIX.exe` (hashed, never
run) and `Image/dt/kh2_{first..sixth}.{hed,pkg}`. These 13 files total 15.28 GiB, against a 71.87 GiB install, and
`kh2_fifth.pkg` alone is 10.1 GiB.

Some other files are read only when present:
- `Image/SettingMenu.hed/.pkg` (928 MiB): the collection launcher's own menu look.
- `STEAM/juefigs/KH2ReSource/zmovie/<lang>/*.mp4` (1.5 GiB for `en`): movies, which have no Android player.
- the Steam `appmanifest_2552430.acf` beside the library: only observed, not required.

Validation hashes those 13 files and nothing else, and a build's identity comes from their contents, not from paths or
times. So a phone copy of just those files is the same supported build, with nothing faked. Going below 15.28 GiB would
need optional packages in validation and in every reader; that is a decision for burba and is not done here.

## Changes

- `validation::host`: `AppFolders { data, games }`, set once by the Android app. `local_data_root()` returns `data`
  when it is set, so settings, manifests, saves and logs go in the app's internal files folder instead of a home
  folder Android does not have.
- `launcher::install::detect_installs`: also offers the game folder copied into `games`, or `games` itself when the
  files were copied straight in. The quick start then checks it as it would a Steam install. Browsing starts at
  `games`.
- `launcher::paint`: on Android it also searches `/system/fonts`, with Roboto and Droid Sans added at the end of each
  face's list.
- `kh2rw::android` (new, Android only): `run(data, games)` sets the folders and runs the host from the launcher in
  this process. It does not relaunch an executable. `AndroidPlugin`, added by `host::app` on Android only, works as
  follows:
  - The first finger down acts as the mouse's left button and pointer, which the launcher and menus already read.
  - Android's Back key acts as Escape.
  - The game closes when it is sent to the background (nothing yet rebuilds the surface on return).
- `preload`: reads nothing ahead on Android, until a phone's memory limit is measured.
- The `android` package now runs the engine (`main`, without Skate 3) instead of T604's status screen. It sends
  printed output and panics to logcat (tag `KH2RW`) and to `KH2RW-log.txt` in the app's external files folder, which
  a player can copy off over USB.
- Android-only lint fixes: `movie`'s player-feeding items are allowed as dead code off Windows (only the Windows
  decoder uses them), and `test_room::RoomWorld`'s variant-size lint is allowed on Android, the only layout that
  crosses it.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p android -p main --lib --target aarch64-linux-android --release --locked -- -D warnings` | PASS |
| `tools/Build-Android.ps1` | PASS: `target\android\KH2RW-debug.apk`, 77,533,616 bytes (73.9 MiB) |
| APK checks | PASS: library stored, 77,507,224 bytes, data on a 16 KB boundary (the script's check and `zipalign -c -P 16`); `apksigner verify` passes; LOAD segments aligned 0x4000; exports `android_main`; needs only `libdl`, `liblog`, `libandroid`, `libaaudio`, `libm`, `libc` |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p android --all-targets --locked -- -D warnings` (Windows host, empty library) | PASS |
| `cargo test --locked` | PASS: 1682 passed, 0 failed, 1 ignored |
| `cargo build --locked` | PASS |
| `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| `--workspace --features main/skate3` clippy and test | NOT RUN: Skate 3 untouched |
| Run on the A36 | NOT RUN: waiting for burba |

## Uncertainty

- Nothing in this record has run on a phone. These are untested:
  - whether the early GPU device works there before the window surface exists;
  - the cpal/AAudio sound;
  - the first full scan's time on phone storage;
  - memory use;
  - frame rate;
  - whether taps hit the launcher's rows where the finger is.
- The title screen and the field need a pad or keyboard; there are no touch controls yet.

## Verdict

PASS for the build: the whole engine links into the APK and the desktop checks pass. NOT RUN on the phone.

## Next

burba copies the 13 files, then opens the app and goes through the quick start (answer No to preloading). Then send
`KH2RW-log.txt`. After that, milestone 4 (controls).
