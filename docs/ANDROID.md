<h1 align="center">Android port plan</h1>

<p align="center">
  <b>Playing KH2 Re:Written on an Android phone, starting with a Samsung Galaxy A36.</b>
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

- [Route](#route)
- [Where the game files go on the phone](#where-the-game-files-go-on-the-phone)
- [Controls](#controls)
- [Sound](#sound)
- [Launcher](#launcher)
- [Performance budget for the A36](#performance-budget-for-the-a36)
- [Milestones](#milestones)
- [Installing the test APK](#installing-the-test-apk)

</details>

Goal: play KH2 Re:Written on an Android phone, first a Samsung Galaxy A36 (Snapdragon 6 Gen 3, Adreno 710, Vulkan,
6-8 GB RAM), reading the player's own copy of the game. [T604](tasks/T604-android-first-apk.md) records the survey
and the first build. The test app installs and runs on burba's A36 and renders through Vulkan on the Adreno 710.
[T605](tasks/T605-android-engine-in-app.md): the app now runs the game's launcher and engine in its own process.
That build has not run on the phone yet.

> [!IMPORTANT]
> No game files go into the APK or into Git. The app reads the player's copy at runtime, as on Windows and Linux.

## Route

`source/android` is a `cdylib` package: the app's native library, `libkh2rw_android.so`. It uses Android's **NativeActivity** through Bevy's `android-native-activity` feature. The only Java code is one small class for the permission popup (`source/android/java`), which the script compiles with the JDK's `javac` and the SDK's `d8`.

`tools/Build-Android.ps1` builds it with plain `cargo build --target aarch64-linux-android`, linking with the NDK's clang. It then links the manifest with `aapt2`, adds the library uncompressed, runs `zipalign -P 16` (16 KB pages), and signs with the usual Android debug key. The output is `target\android\KH2RW-Android.apk`.

Why this route:

- **No Gradle.** Bevy's default GameActivity needs AndroidX Java classes, which means Gradle, the Android
  Gradle Plugin and Maven downloads, and a JDK version that plugin supports. NativeActivity needs only SDK command-line
  tools, so the build stays one PowerShell script like `Build-Launcher.ps1`.
- **No cargo-ndk or xbuild.** Four environment variables do what cargo-ndk does, and they apply only to the Android
  target. Desktop build scripts and proc macros keep their cached builds.
- **No desktop change.** The package is a workspace member but not a default member, its dependencies are under
  `cfg(target_os = "android")`, and on other targets the library is empty. Plain `cargo build`/`test`/`clippy` never
  build it.

We may move to GameActivity later if NativeActivity's input is not enough. GameActivity gives better text input and
the Paddleboat controller library, but it needs a Gradle project.

Tools needed, outside the checkout (`Build-Android.ps1` lists them): `rustup target add aarch64-linux-android`, an SDK
folder with `ndk\<version>` (r28c used), `build-tools\<version>` (36.0.0 used) and `platforms\android-35`, and a JDK.
The toolchain file is unchanged, so desktop installs do not download the Android standard library.

## Where the game files go on the phone

Since [T726](tasks/T726-android-shared-storage.md) the app keeps everything in one folder that uninstalling leaves
alone: **`Internal storage/KH2RW`** (`/storage/emulated/0/KH2RW`). It shows in My Files and in Windows Explorer over
USB. Copy the whole `KINGDOM HEARTS -HD 1.5+2.5 ReMIX-` folder from the PC into it:

```
Internal storage/KH2RW/
  KINGDOM HEARTS -HD 1.5+2.5 ReMIX-/       (copied from the PC)
    KINGDOM HEARTS II FINAL MIX.exe        (hashed to identify the build; never run)
    Image/dt/kh2_first.hed  kh2_first.pkg
    Image/dt/kh2_second.hed kh2_second.pkg
    ...through kh2_sixth.hed kh2_sixth.pkg
  KH2FinalRewrite/                         (made by the app: launcher.json, manifests, saves)
  KH2RW-log.txt                            (made by the app: its printed messages)
```

Only 13 files are needed, 15.3 GiB of the 71.9 GiB install (T605). The game folder must keep their names and places.
`Image/SettingMenu.hed/.pkg` (928 MiB) is optional; it gives the launcher the collection's own menus. Movies are not
used on Android. Settings and saves live in the same folder, so a reinstall keeps progress, and Android's
"keep app data?" question on uninstall (`hasFragileUserData`) is only a second safety net.

**The permission.** Reading the game's packages there by plain file path needs **All files access** (`MANAGE_EXTERNAL_STORAGE`). Android has no one-tap system dialog for this permission, only its own settings page. So on a start without it, the app puts up a system-styled popup (an `AlertDialog`, from the small Java class in `source/android/java`): "Allow KH2RW to access your game files?", with **Allow** and **Not now**.

Allow opens Settings > Apps > Special access > All files access for KH2 Re:Written: turn on "Allow access to manage all files" and press Back. The app closes whenever it leaves the screen, so coming back starts it again, and it checks the permission at every start and goes on by itself once it is on.

**Not now** goes on with the app's own folders (below) for that run; the popup comes back at the next start until the permission is on. If the popup cannot be shown, the launcher shows the same text as a GAME FILES screen with Allow / Continue / Quit. A failed move (below) is reported in a popup with OK.

A fresh install, once the permission is on, finds `KH2RW` with its game folder, settings and manifest and needs no setup. Android 10 and older have no such permission; there the app keeps its own folders.

**Files from older builds.** Before T726 the game copy went in the app's external files folder
(`Internal storage/Android/data/io.github.kh2rewritten/files/`), which uninstalling deletes, and settings and saves in
its internal folder (`/data/user/0/io.github.kh2rewritten/files/KH2FinalRewrite`). At every start with the permission:

- the game folder in `KH2RW` wins. If there is none and the old folder holds one, the app renames it into `KH2RW`. It
  never copies the 15 GiB and never replaces a folder of the same name. If the rename fails (Android may treat
  `Android/data` as another disk), the app keeps using the old folder and says how to move it: My Files cannot open
  `Android/data` on Android 11 and later, so use a PC over USB, or copy the folder from the PC into `KH2RW` again;
- `KH2RW/KH2FinalRewrite` wins too. If it does not exist yet, the old internal `KH2FinalRewrite` is copied there
  (through a `.part` folder renamed when complete), and `launcher.json`'s remembered folder and manifest are pointed
  at the new places. The old copies are left where they are.

A moved or copied game folder has new file times or a new path, so the first launch runs one full SHA-256 scan, as
before. The code is `source/main/src/app_storage.rs` (choice and moves) and `source/android/src/lib.rs` (the
permission check and the settings page, through JNI).

Later, a picker using Android's Storage Access Framework could choose another folder. It hands out `content://` URIs
rather than file paths, so the readers would need a file-descriptor route. Copying is simpler and faster, so it comes
first.

**Validation stays on.** Copying changes file times, so the first launch runs one full SHA-256 scan of the executable
and the twelve packages (several GB). Expect tens of seconds on phone storage; it has not been measured. Later
sessions use the manifest's quick check and the per-chunk checks as on Windows.

## Controls

Built in [T606](tasks/T606-android-touch-controls-pad.md), not yet tried on the phone:

- **Bluetooth controller.** gilrs has no Android backend, and winit passes pad buttons on as keys and drops sticks and
  triggers. So the app reads pads from Android's own input events, through a small patch to android-activity
  (`source/android/android-activity/PATCHED.md`), and feeds a virtual gamepad.
- **Touch.** The touch controls feed the same virtual gamepad, so the game reads them as a pad. They are:
  - a floating left stick and a right-side camera drag;
  - Cross, Circle, Square and Triangle;
  - a D-pad, L1/L2/R1/R2, and Start/Select.

  The launcher's "Touch controls" setting chooses Auto (hidden while a pad or keyboard is used), On or Off. Preview
  them on the desktop with `KH2RW_TOUCH_PREVIEW=1`.

[T724](tasks/T724-mobile-touch-layouts-menus-camera.md) added, also not yet tried on the phone:

- **Two layouts.** Easy (the default) has a big move stick, a big Attack in the corner with Jump, Action (Triangle:
  reaction commands and talk) and Guard round it, Lock (R1), Magic (L1) and Menu (Start). Emulator is the whole pad
  as above. Both scale with Button Size and fade with Button Opacity, and keep clear of the screen's bars and edges.
- **Taps in menus.** A tap on a row moves the cursor there; a tap on the cursor's row decides. This covers the command
  deck and its submenus, the reaction slot (a tap is Triangle), the camp menu's lists (Items, Equipment, Config,
  Settings and the rest), the title's rows, and talk (a tap anywhere goes on). While a menu is open only OK, Back,
  Menu and Prev/Next page (L2/R2, the Settings pages) are shown, and a swipe steps the D-pad (up and down, or across on a setting). In the launcher a tap picks a
  row, a second tap on it decides, and a drag scrolls.
- **Camera.** Touch Camera is Drag (the field uses the PC version's mouse-look, so a fast drag turns fast) or Stick
  (a floating right stick). Drag Speed, Drag Vertical Speed, Stick Camera Speed and Invert X/Y set them; the stick
  speed and inversion also apply to a Bluetooth pad's right stick on the phone.
- **Where the settings are.** The launcher's settings and the camp's Settings > Controls page, only on Android (or
  with `KH2RW_TOUCH_PREVIEW=1`). They are saved in `launcher.json` with the launcher's other settings. Preview the
  Emulator layout with `KH2RW_TOUCH_LAYOUT=emulator`, and the tap zones with `KH2RW_TOUCH_ZONES=1`.

## Sound

`source/audio` already uses cpal outside Windows. cpal 0.18 uses AAudio on Android (API 26+, so minSdk is 26), needs
no shared libc++, and gets the activity's context from android-activity. Its 512-frame period may need raising on
phones.

## Launcher

For now a tap is a left click and Back is Escape, so the launcher's rows work by touch (T605). Android cannot start a
program again with a program name, so the app goes straight into the one-window host
(`source/main/src/host.rs`). The launcher's checks (find the folder, validate, settings) become a first screen inside
the app. The developer test list and the viewers, which relaunch the executable, stay desktop-only. The Windows-only
parts (Media Foundation movies, the folder dialog, the working-set trim) already have non-Windows stubs. Movies would
need Android's `AMediaCodec`.

## Performance budget for the A36

Measured on Windows (T384, T420, T431): about 1.0-1.3 GiB committed, a heap of 350-420 MiB after a load, a field
working set of about 94-141 MiB, and 10-12 s of CPU time for a load. A phone has far less CPU and GPU headroom, and
Android stops apps that use too much memory.

| Item | Start with |
| --- | --- |
| Frame rate | 30 FPS by default, with a 60 FPS option; menus redraw only when something changes |
| Render scale | 0.67 of the panel's 1080p height, upscaled; the HUD stays at full resolution |
| Skinning | GPU skinning (already the default, T427) |
| Passes | MSAA, glow and refraction off by default; tile GPUs pay for every extra pass and full-screen copy |
| Textures | The game's BC3 pages are decoded to RGBA8 on the CPU, which is 4x their size; later, recompress to ETC2/ASTC or keep BC where the driver offers it |
| Memory | Under 1.5 GiB for the whole app; the preload budget (RAM minus 6 GiB) must get a fixed Android limit |
| Loads | One worker thread is already used; keep reads sequential; cache decoded pages on the phone |
| Battery and heat | 30 FPS cap, no busy waits, stop drawing when in the background |

## Milestones

1. **Test APK (runs on the A36; touch, Back and background not yet reported).** Full-screen window, version, the folder it would read, touch and key logging, closes
   when sent to the background or on Back. No game data.
2. **The engine runs inside the app (built, not yet run).** `android_main` starts the host from the launcher in this
   process. Folders come from the activity, fonts from `/system/fonts`, taps act as the mouse and Back as Escape, and
   preloading is off.
3. **Title screen on the phone** from the copied folder, after validation; time the first scan.
4. **Controls (built, not yet run on the phone):** the Bluetooth pad's axes and buttons, and the touch controls.
5. **Field play** in the test room with sound; measure FPS, memory and heat; tune the budget above.
6. **Life cycle:** pause instead of closing in the background, recreate the window surface on return, save safely.
7. **The rest:** movies through `AMediaCodec`, a first-run screen in place of the launcher, a Storage Access Framework
   picker.

## Installing the test APK

`build-mobile.bat` in the checkout's root runs `tools/Build-Android.ps1` and copies `KH2RW-Android.apk` to the Desktop
(the OneDrive one when there is one). `build-mobile install` also installs it with adb; other arguments go to the
script (for example `-Sdk <folder>`). Double-clicked, it waits for a key at the end so errors stay on screen.

1. On the phone: Settings > About phone > Software information, tap Build number seven times. Then Settings >
   Developer options > USB debugging on.
2. Connect it by USB and accept the prompt on the phone.
3. `adb install -r target\android\KH2RW-Android.apk`, or run `tools/Build-Android.ps1 -Install`.

Without adb: copy the APK to the phone, open it in My Files, and allow that app to install unknown apps when asked. On
a Samsung phone, Auto Blocker (Settings > Security and privacy > Auto Blocker) must be off for this. If "App not
installed" appears after an earlier copy was installed, uninstall that one first, because a debug key from another PC
does not match. The first APK (before the T604 fix) always failed this way: its library was compressed.

To read its log while it runs (PowerShell): `adb logcat --pid=(adb shell pidof -s io.github.kh2rewritten)`. Bevy
tags each line with the source line that wrote it.
