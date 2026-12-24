# T726 — Android: the game files, settings and saves survive an uninstall

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-15. burba asked in the project thread: "when i uninstall the app it also uninstalls the game
files required to run it i dont want that to happen"; the coordinator briefed the details. Gate: none advanced; no
game rule changes. Prerequisites: T604-T606, T724 (the Android app). Build identity: worktree branch
`android-shared-storage` from local `main` at `cad9e252`, package 0.1.2, Rust 1.99.0, NDK r28c. Source: none read; the
change is about where the app looks, and validation of whatever it finds is unchanged.

Private evidence, outside Git: the check and build logs and the report in `.local\android-storage\` of the main
checkout.

## Why

The app read the game copy from its external files folder (`Internal storage/Android/data/io.github.kh2rewritten/
files/`) and kept settings, manifests and saves in its internal folder (`/data/user/0/io.github.kh2rewritten/files/
KH2FinalRewrite`). Android deletes both when the app is uninstalled, so a reinstall needed the 15 GiB copied again.

## Changes

- **One shared folder**, `Internal storage/KH2RW` (`/storage/emulated/0/KH2RW`, found as four folders above the app's
  external files folder). It holds the copied `KINGDOM HEARTS -HD 1.5+2.5 ReMIX-` folder, the engine's
  `KH2FinalRewrite` data folder (`launcher.json`, manifests, saves) and `KH2RW-log.txt`. Saves and settings went there
  too, so a reinstall keeps progress; nothing argued against it (the folder is the player's own phone storage, and
  the data is small).
- **Permission.** The manifest asks for `MANAGE_EXTERNAL_STORAGE` (All files access), which a sideloaded app needs to
  read `.hed`/`.pkg` files by plain path in shared storage on Android 11 and later. `android_main` asks
  `Environment.isExternalStorageManager()` through JNI (`jni` 0.22, the version android-activity already uses) at
  every start. Below Android 11 (`Build.VERSION.SDK_INT` < 30) there is no such permission and the app keeps its own
  folders.
- **The notice.** Without the permission, the launcher opens on a new GAME FILES screen (`Screen::Storage`): why the
  folder matters, what to tap, and Allow / Continue / Quit. Allow starts
  `Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` with `package:<package name>`, or the general
  `ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION` list if that fails. The app already closes whenever it leaves the screen
  (`leave_on_background`), so returning from Settings starts it again and the check at start is the re-check on
  resume. Continue uses the old folders for that run. The same screen also reports a failed move.
- **Moving old files** (`source/main/src/app_storage.rs`, `settle`), at every start with the permission:
  - Game: a game folder already in `KH2RW` wins and the old one is left alone. Otherwise a game folder in the old
    external folder is renamed into `KH2RW` under its own name, only if nothing of that name is there. No copy is ever
    made. If the rename fails, the app keeps using the old folder and the notice says how to move it with a PC over
    USB (My Files cannot open `Android/data` on Android 11 and later), or to copy it from the PC again. Files copied
    straight into the old folder, with no folder of their own, are not moved; the notice says the same.
  - Data: `KH2RW/KH2FinalRewrite` wins. If it does not exist, the old internal `KH2FinalRewrite` is copied (a
    different file system to Android, so a rename cannot work) into `KH2FinalRewrite.part`, then renamed into place.
    `launcher.json`'s remembered game folder and manifest are pointed at the new places. The old copies stay where
    they are. A failed copy keeps the data in the old folder for that run and says so.
  - The manifest's own record of the folder is not rewritten, so a moved folder gets one full scan, as a new copy
    would.
- **Reinstall.** A fresh install has empty own folders. Once the permission is on, `settle` finds `KH2RW`, uses it for
  data and games, copies nothing (nothing old exists), and `detect_installs` offers `KH2RW`'s game folder. The kept
  `launcher.json` names that folder and the kept manifest names the same canonical path, so the quick check binds it
  with no setup and no scan (read from the code; not run on a phone).
- **Second safety net:** `android:hasFragileUserData="true"`, so an uninstall from Settings asks whether to keep the
  app's own data.
- `tools/Build-Android.ps1`: `-Clippy` runs clippy for the Android target with the script's NDK settings, and
  `CARGO_TARGET_DIR` is honoured for the library path (a worktree can share the main checkout's Android build).
- `docs/ANDROID.md`: where to copy the files, the permission step, what happens to old files.

## Checks

Per the project's instruction, the full suite was not run; one small test was added.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p main --tests --locked -- -D warnings` | PASS |
| `tools/Build-Android.ps1 -Clippy` (`cargo clippy -p main -p android --lib --target aarch64-linux-android --locked -- -D warnings`) | PASS |
| `cargo test -p main --locked --lib app_storage` (synthetic folders: no permission keeps the old folders and asks; with it the old game folder is renamed, data copied, `launcher.json` repointed; with both present the shared ones win and the old ones are untouched; a move never replaces a folder) | PASS (1 test) |
| `tools/Build-Android.ps1` | PASS: `target\android\KH2RW-debug.apk`, 75.0 MiB, version 0.1.2 code 102; `aapt2 dump` shows `MANAGE_EXTERNAL_STORAGE` and `hasFragileUserData=true`; copied to the desktop |
| The permission check, the Settings page, the rename between `Android/data` and `KH2RW`, the copy from internal storage, the notice on screen | NOT RUN: needs the phone |
| `cargo test --locked` (full), `cargo build --locked`, smoke run | NOT RUN by the project's instruction |

## Uncertainty

- Whether `rename` from `Android/data/<package>/files` to `/storage/emulated/0/KH2RW` works on the A36. Android 11+
  may mount the app's `Android/data` folder separately, in which case the rename fails (cross-device) and the player
  moves the folder by PC. That path is handled but was not seen.
- The JNI calls were type-checked only (no phone): class and method names, signatures and the activity reference.
- Samsung's Settings may show the per-app All files access page differently; the fallback opens the general list.
- The GAME FILES screen's text length was fitted by estimate (about 90 characters a line), not seen on a capture.

## Verdict

PASS for the build and the checks above. NOT RUN on the phone.

## Next

burba installs the APK, taps Allow on the GAME FILES screen, turns on All files access and comes back. Then checks
that the game folder ended up in `Internal storage/KH2RW` (or follows the on-screen steps if it could not be moved),
that the game starts, and that uninstalling and reinstalling keeps the folder and the saves.
