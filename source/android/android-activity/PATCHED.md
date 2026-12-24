<h1 align="center">android-activity 0.6.1, patched for KH2 Re:Written</h1>

<p align="center">
  <b>What this copy changes, and why.</b>
</p>

This is the published `android-activity` 0.6.1 crate (MIT OR Apache-2.0, see the
LICENSE files), used through `[patch.crates-io]` in the workspace's `Cargo.toml`.
It is built only for Android.

## Changes from the published crate

- `src/lib.rs`: `set_input_observer`, a function that sees each input event before
  the app's handler and may consume it. winit 0.30 passes Android gamepad buttons
  on as keys and drops stick and trigger axes; the observer lets the game read
  them (`source/main/src/android.rs`).
- `src/native_activity/mod.rs`: calls the observer before the handler.
- `src/game_activity/` and `android-games-sdk/` are left out: only the
  NativeActivity backend is used.
