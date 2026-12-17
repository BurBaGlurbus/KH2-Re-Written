# Testing and debugging a code mod

## The loop

1. `.\pack.ps1 mods\my-mod -Install "<game mods folder>"` builds the mod and copies it
   into the game's mods folder as a folder mod (`<mods>\my-mod\mod.json` +
   `mod.wasm`).
2. Press **Shift+R** in the game (the title, the world map or the field): the mods
   folder is read again and the code mods start again from the new build. A restart
   is needed only when the notice says so.
3. Open **MODS** on the title screen, select your mod and read its lines.
4. Play, watch the log.

## What the Mods screen tells you

| Line | Means |
| --- | --- |
| Code mod (beside "Changes ... files") | `mod.json` has `"code"`. |
| License / Source | As written in `mod.json` (shown for players; never checked). |
| It may ... | The `permissions` you listed, in words. |
| Limits: ... | Shown only when you raised them. |
| Needs ...: the game asks for it when it starts | A `needs` file the player has not been asked for yet. |
| Needs ...: skipped | The player skipped it when asked (Settings changes it). |
| Runs from the next start | On, and will start at the next start. |
| Starting... | Compiling, or in `kh2_init`. |
| Running (0.4 ms a tick) | Running; the mean time of its last 60 ticks. |
| Turned off: ... | It stopped for this session (below). |
| Its code is not run: ... (orange) | It cannot run at all (below). |

## Why a mod is not run, or turned off

| Message | Fix |
| --- | --- |
| `"api" must say which host API ...` | Add `"api": 1`. |
| `made for host API 2; this game has API 1` | The mod needs a newer game. |
| `Its code "mod.wasm" is not in the mod.` | The file named by `"code"` is missing; `pack.ps1` copies it. |
| `It imports "wasi_snapshot_preview1...."` / `"env...."` | Built for the wrong target, or a crate wants the OS. Build for `wasm32-unknown-unknown` (the kit does); drop crates that need files, threads or the clock. |
| `... it called "__wbindgen_placeholder__...." (wasm-bindgen)` | A crate that links wasm-bindgen (Bevy does on wasm32) called into JavaScript. Such imports are accepted so these crates load, but they only trap: keep the code path that calls them out of the mod. |
| `It uses "camera_set_look" of the "camera" group, which its mod.json "permissions" does not list.` | Add the group to `"permissions"`. |
| `It uses "x", which host API 1 does not have.` | A function from a newer SDK, or a typo in your own bindings. |
| `It has no "kh2_tick" function` | Forgot `export_mod!(YourType);`. |
| `kh2_init said it cannot run (code 1)` | Your `init` returned `Err`; its text is in the log. |
| `kh2_tick at tick N: it ran past its time` | One tick took longer than `limits.tick_ms` (16 ms) and the 250 ms more a late tick is given once (no more than 3 times in 600 ticks): an endless loop, or too much work. Move setup to `init`, spread work over ticks, or raise `tick_ms` (up to 50). `ran past its time at tick N ... given more this once` is a warning: the tick finished. |
| `... it stopped itself (a panic or abort in the mod)` | A Rust panic. The log has `panic: <message> at <file>:<line>` just before. |
| `... outside the mod's memory` | A raw pointer bug (only when calling `kh2mod::sys` yourself). |
| `... memory ... grow` / `unreachable` after an allocation | Out of memory: past `limits.memory_mb` (256). Raise it, or use less. |

A mod turned off releases everything it held: Sora's control, the camera, the pose, the
hidden HUD. Its HUD disappears. The rest of the game and the other mods go on.

## The log

Lines from your mod appear as:

```
[mod My Mod] info: My code mod is ready: hold F7 (or Select).
[mod My Mod] error: panic: index out of bounds: the len is 3 but the index is 7, src\lib.rs:41:13
Code mod "My Mod" turned off: kh2_tick at tick 5120: it stopped itself (a panic or abort in the mod)
```

Where the log is: the console window when the game is started from a terminal
(`KH2RW.exe` writes to standard error), or the launcher's log file next to its other
files. Use `log::info`, `log::warn`, `kh2mod::info!` freely: 200 lines a second at most.

## Testing without the game

The game's runtime is a plain Rust package, `source/code_mods`, with no engine in it.
Its tests (`cargo test -p code_mods`) load modules, feed them a snapshot and check what
they ask for. To check your own mod's logic, keep it in plain functions you can call
from ordinary `#[test]`s built for your PC (`cargo test --target x86_64-pc-windows-msvc
-p my-mod` with the host-API calls kept out of those functions).

## Scripted runs (for the game's own developers)

Unattended field runs load no mods unless `KH2RW_MODS_DIR` names a mods folder. With it,
a run's log has the code mods' start, their log lines and any turn-off:

```powershell
$env:KH2RW_MODS_DIR = "C:\path\to\test-mods"
target\release\KH2RW.exe room <steam root> <manifest> <config> --autoplay <empty dir> --frames 1800 --capture-at 400,1600 --log run.jsonl
```
