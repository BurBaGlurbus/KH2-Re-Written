# T606 — Android: on-screen touch controls and Bluetooth controllers

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13. burba asked for touch controls and a controller option, and the coordinator briefed the
details. Milestone 4 of [docs/ANDROID.md](../ANDROID.md). Gate: none; no game rule changes. Prerequisite: T605 (the
engine in the app). Build identity: local `main` from `652b15d1`, package 0.1.2, Rust 1.99.0, NDK r28c. Source: the
selected Steam build, read only by the desktop preview run below, which was validated as usual.

Private evidence: `target\android\` (ignored); preview captures in this session's scratch folder (not kept).

## Why a patched android-activity

winit 0.30.13 (`platform_impl/android/mod.rs`, `handle_input_event`) handles Android input as follows:
- Every `MotionEvent` becomes a touch.
- A pad's buttons arrive as key presses with unidentified key codes.
- A pad's stick and trigger axes are never read. A joystick's motion even reaches Bevy as a stray touch.
- gilrs has no Android backend.

So no pad can work through Bevy as it is. Only one reader can take events from NativeActivity's input queue, and
winit is that reader. The fix is to vendor `android-activity` 0.6.1 (MIT OR Apache-2.0) in
`source/android/android-activity` and change two things:
- an input observer that sees each event first and may consume it;
- the call to that observer.

`PATCHED.md` there lists the changes. The GameActivity sources are left out. The workspace uses the copy through
`[patch.crates-io]` and excludes it from its members. android-activity is an Android-only dependency of winit, so
desktop builds never compile it.

## Changes

- `touch_controls` (new, `source/main`). One virtual gamepad is made at start, so it is the first pad the game finds
  and it stays across parts. Touch and the phone's real pad both feed it, merged: a button is down if either holds
  it, and each stick follows whichever is pushed further. The game reads it as any pad (`visual::input::read_devices`,
  unchanged).
  - **Touch layout** (landscape, sized by window height; 1 unit = 1% of the height):
    - a floating left stick, which starts where the thumb lands in the lower-left area and follows it past its rim;
    - a camera drag on the right side, turning as fast as the finger moves;
    - Cross, Circle, Square and Triangle in a diamond at the bottom right;
    - a D-pad at the left (a finger sliding between arrows moves to the next one);
    - L1 and L2 at the top left, R1 and R2 at the top right;
    - Select and Start at the top centre.
  - **Multi-touch:** each finger keeps the control it started on.
  - **Look:** dark discs with white symbols drawn on the CPU at start. The labels use the launcher's font search, which
    finds Roboto on Android. They are drawn by their own top camera (order 1000, render layer 29, alpha composited),
    as sprites, with no game data.
  - **Where they show:**
    - hidden in the launcher, where taps stay clicks, and while a part loads;
    - only Start, the D-pad, Cross and Circle during an event part (its skip menu);
    - everything else in the other parts.
  - **Auto mode:** using a pad, or a keyboard other than Back, hides them. Touching the screen brings them back.
  - **Desktop preview:** `KH2RW_TOUCH_PREVIEW=1` shows them on the desktop, with the mouse's left button as one finger.
    Without it, the plugin is not added on the desktop.
  - The virtual pad is marked `VirtualPad`, and the two rumble systems (`test_room::rumble_output`,
    `cutscene::stage::rumble`) skip it. bevy_gilrs warned on every frame for a pad it does not own.
- `android`: `observe_pad`, the input hook, reads a pad from Android's own events.
  - **Keys:** pad keys (gamepad or joystick source) map to the same buttons as a PC pad: A to Cross (south), B to
    Circle, X to Square, Y to Triangle, L1, R1, L2, R2, Select or Back to Select, Start or Mode to Start, the thumb
    buttons and the D-pad.
  - **Motion:** joystick motion gives X/Y and Z/Rz as the left and right sticks (Y flipped to point up), Ltrigger or
    Brake and Rtrigger or Gas as analog L2 and R2, and the hat as the D-pad.
  - Pad events are consumed. The touch screen, a keyboard and the phone's own Back key go on to winit as before.
  - `touch_as_pointer` gives up the screen while the touch controls are shown, and releases any click it held.
- The launcher's settings, on Android, are where the app opens. Its first row starts the game, and a phone has no
  Shift to hold. A new row, "Touch controls" (AUTO / ON / OFF), is saved in `launcher.json` and shown only where touch
  controls exist. The setting reaches the controls through `touch_controls::set_mode`.
- `host::HostView` gains the current part's name, so the controls can tell the launcher, an event and the field apart.
- `launcher::paint::load_font` is now public, so the controls can use the same font search.

Not done:
- Backgrounding still closes the game. Returning would need the window surface rebuilt and the sound paused, which is
  not attempted here.
- Controller rumble on Android is not done.
- A pad's real name is not read (that needs JNI), so prompts use the generic glyph family.

## Checks

| Check | Result |
| --- | --- |
| Desktop preview: `KH2RW_TOUCH_PREVIEW=1`, `KH2RW.exe room <install> <manifest> <config> --badge-tour <dir>` (dev build, 1280x720) | PASS: two captures show every control over the field's camp menu, labels readable; no rumble warnings after the `VirtualPad` filter (one earlier run showed a warning on every frame) |
| `touch_controls` unit tests: the layout fits and controls keep apart at 891x411, 1280x720 and 800x600; the event set; hit testing; the mode cycle and its JSON | PASS |
| `cargo clippy -p android -p main --lib --target aarch64-linux-android --release --locked -- -D warnings` (with the patched android-activity) | PASS |
| `tools/Build-Android.ps1` | PASS: 77,611,440 bytes (74.0 MiB); library stored on a 16 KB boundary; signed; exports `android_main`; needs only system libraries |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p android --all-targets --locked -- -D warnings` (Windows host) | PASS |
| `cargo test --locked` | PASS: 1689 passed, 0 failed, 1 ignored |
| `cargo build --locked` | PASS |
| `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| `--workspace --features main/skate3` clippy and test | NOT RUN: Skate 3 untouched |
| Touch controls and a Bluetooth pad on the A36 | NOT RUN: waiting for burba |

## Uncertainty

- Nothing in this record has run on a phone. These are untested:
  - the input observer on a real Samsung;
  - what axes a given Bluetooth pad reports (most use X/Y and Z/Rz, but some use Rx/Ry for the right stick, which is
    not read);
  - the sizes under a thumb;
  - touch positions on the A36;
  - whether the camera drag's speed feels right;
  - whether the D-pad and Start reach the game's command menu and pause as expected.
- The desktop preview ran the badge tour, which drives the game by itself, so no control was pressed by hand.

## Verdict

PASS for the build and the desktop preview: the controls draw over the game, and the desktop checks pass. NOT RUN on
the phone, both touch and controller.

## Next

burba tries the touch controls in the field, then a Bluetooth pad, and reports what each button does and anything
that feels wrong. Pads with Rx/Ry sticks, rumble, the pad's name, and resuming from the background come after.
