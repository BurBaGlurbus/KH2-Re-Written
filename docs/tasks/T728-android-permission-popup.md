# T728 — Android: All files access asked for in a popup; the APK is KH2RW-Android.apk

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-15. burba asked in the project thread: "make it so it asks you for permission as a prompt",
then "change the apk name to just KH2RW-Android"; the coordinator briefed the details. Gate: none advanced; no game
rule changes. Prerequisites: T726 (shared storage and the GAME FILES screen). Build identity: local `main` at
`1489ef29`, package 0.1.2, Rust 1.99.0, NDK r28c, JDK 26, build-tools 36.0.0. Source: none read.

Private evidence, outside Git: the logs in `.local\android-storage\` of the main checkout (`prompt-*.log`,
`build-mobile-prompt.log`).

## Can it be a real system prompt?

No. Android has no runtime dialog for `MANAGE_EXTERNAL_STORAGE`; it is granted only on the Settings page. The old
storage permission's dialog only gives file access to apps that target Android 10 with legacy storage. That was not
done, because it could not be tested here and a wrong guess would leave the app unable to read the game. The Storage
Access Framework's folder picker is a system prompt, but it hands out `content://` URIs that the readers cannot use.

## Changes

- `source/android/java/io/github/kh2rewritten/Prompt.java` (new, the app's only Java code): `show(activity, title,
  message, yes, no)` builds an `AlertDialog` on the UI thread (`runOnUiThread`) in the device's own dialog theme
  (`Theme_DeviceDefault_Dialog_Alert`, One UI on a Samsung), not cancellable; `answer()` returns 0 while it is up,
  1 or 2 for the button pressed.
- `source/android/src/lib.rs`: `show_prompt` / `prompt_answer` load that class through the activity's class loader.
  The native thread's default loader knows only Android's classes. The start's notice now carries a dialog:
  - without the permission: "Allow KH2RW to access your game files?", one line on Internal storage/KH2RW and what
    Allow does, with Allow and Not now;
  - a failed move: "Your game files were not moved", the same text as before, with OK.
- Launcher: `Screen::Storage` puts the dialog up and polls its answer each frame, drawing only its background
  meanwhile. Allow opens the All files access page as before (`open_all_files_settings`, per-app page with the
  general list as fallback). Not now / OK goes on as Continue did. If the dialog cannot be shown, the old GAME FILES
  screen with its rows comes back. The app still closes when Settings covers it and checks at every start, so coming
  back with the switch on goes on by itself, and with it off shows the popup again.
- `tools/Build-Android.ps1`: compiles `source/android/java` with `javac --release 11` against `android.jar`, turns it
  into `classes.dex` with `d8 --min-api 26`, and adds it to the APK. The manifest says `hasCode="true"`. The output is
  now `target\android\KH2RW-Android.apk`; `build-mobile.bat` copies that to the Desktop and deletes an old
  `KH2RW-debug.apk` there.
- `.gitignore` admits `source/android/java/**/*.java`; `docs/ANDROID.md` and `tools/README.md` updated.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p main --tests --locked -- -D warnings` | PASS |
| `tools/Build-Android.ps1 -Clippy` (Android target) | PASS |
| `cargo test -p main --locked --lib app_storage` (the T726 folder test, unchanged) | PASS (1 test) |
| `build-mobile.bat` | PASS in 137 s (cached build): `KH2RW-Android.apk` 75.1 MiB holds `classes.dex` (`Prompt`, `Prompt$1`, `Prompt$2`) and `hasCode=true`; copied to the desktop, old `KH2RW-debug.apk` deleted |
| The popup on the phone, its buttons, the class loading through JNI, Allow → Settings → back | NOT RUN: needs the phone |

## Uncertainty

- The JNI calls were type-checked only. The class is loaded with `Context.getClassLoader()`, on the assumption that
  it is the APK's own loader for a NativeActivity app with code.
- Whether a dialog over the NativeActivity window takes touches as expected; it should, since it is the activity's
  own sub-window.
- Not checked: whether an `AlertDialog` shown before the game's window is first drawn appears at once.

## Verdict

PASS for the build and the checks above. NOT RUN on the phone.

## Next

burba installs `KH2RW-Android.apk` (uninstall the old debug one first only if Android refuses the update). On start:
the popup, Allow, the switch, Back; the game should then go on from `Internal storage/KH2RW`.
