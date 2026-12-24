# T1573 — The player's Steam in the game, for private tests

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1573 |
| **Gate** | none of the roadmap's (the KH2 Connected mod's party over the internet, its MP-019) |
| **Owner** | Claude for burba (Steam invites thread) |
| **Prerequisites** | T1571 |
| **Build/source identity** | KH2RW from main at 80d81fd2 plus this change; no exe reading in this task |

## What it is

burba, 2026-12-24, to a plan for joining a friend's party by a Steam invite: "do this". This is its
second step: Steam starts with the game, a mod can show the player's name there, and the game plays
as before when Steam is closed. Nothing is sent over Steam yet. Everything here is [rewrite design]:
KH2 has no network play.

## What was changed

| Part | Change |
| --- | --- |
| `steam`, a feature of `main` | Off by default, so a build from `build.bat`, CI, a release and the Android app have no Steam in them. With it, `source/main/src/steam.rs` starts Steam as Valve's test app (App ID 480), which every account may run, and runs its callbacks every frame. Steam closed, or nobody signed in: one line on stderr, and the game goes on |
| When it starts | First of all (`host.rs` `run_with`): before the mods, which may ask for it as they start, and before the graphics device is made. Steam's window over the game, which a later step opens for an invite, hooks into the device as it is made |
| Unattended runs | They leave Steam alone, or friends would see the player in a game for every capture. `KH2RW_STEAM=1` starts it there too, and `KH2RW_STEAM=0` keeps it off anywhere: the launcher's own captures (`KH2RW_LAUNCHER_SHOT_AT` and the like) and `--load-only` count as the player's runs |
| Host API 1.22 | A new permission, `online`: "see whether your Steam is on and your name there". `steam_state` says on, off or not built, and `steam_name` gives the name (`code_mods` `online.rs`, `api/v1_22.rs`). `kh2mod::online::steam()` in the SDK, and both in the C header |
| `build.bat -Steam` | Builds with the feature and puts Steam's library, `steam_api64.dll`, beside the launcher, which does not start without it. A build without `-Steam` takes the library away again, and `Prepare-Release.ps1` refuses a launcher with it beside it |
| Names | The player's Steam name goes to the mods that ask for it and nowhere else: not to the log, and not to a crash report, which says only "on" or "off". Steam's own library writes one line with the account's number to stderr as it starts ("Caching Steam ID"). It does not reach the launcher's error screen, but a log made with `2>` has it: take it out before such a log is passed on |

New crates, all through `steamworks`: `steamworks` 0.13.1 and `steamworks-sys` 0.13.0 (MIT or
Apache-2.0) and `paste` 1.0.15. `steamworks-sys` carries Valve's own library, whose terms are Valve's:
another reason why it is not in a build that is handed out. An App ID of the game's own is needed
before that.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p code_mods`: a mod sees the three states and the name, the SDK and the C header match the host | PASS |
| `api-tour`, which names every function of the API, checked for wasm with `-D warnings` | PASS |
| `cargo clippy` on `main` (with `steam`) and `code_mods` with their tests, on Linux | No finding in this task's files. With `-D warnings` it FAILS on main already: eleven findings in `data`, `creator`, `crash_report` and `main` |
| The unit test of when Steam is started (`main`, `steam.rs`) | PASS |
| A second reading of the whole change, each finding checked in the code | PASS: what was real is fixed or written down here |
| `cargo fmt --all --check` | FAIL: `cutscene.rs` and `mods.rs`, on main already. The files of this task are formatted |
| `tools/Build-Launcher.ps1` on Windows with and without `-Steam`: the library is beside the launcher, and gone again | PASS |
| The game with Steam open: the name in the mod's menu; the title, the world map, a room and a match as before; a start straight into the title and a room; Steam stops showing the game within 3 seconds of its end | PASS |
| `KH2RW_STEAM=0`, and the build without `-Steam`: the game plays, and the mod says "off" and nothing | PASS |
| `crash log.txt` with Steam on has neither the name nor the account's number | PASS (two looked at) |
| Steam closed: `init_app` on a Linux PC with no Steam running gives an error and the program goes on | PASS |
| The game on Windows with Steam closed | NOT RUN: Steam was in use on the PC of the test |
| Steam's window over the game (Shift+Tab) | NOT RUN: its library is loaded in the game |

## Uncertainty

- Friends see the player in "Spacewar", the test app's name, for as long as the game runs.
- Steam that is opened or closed after the game started is not noticed until it starts again. The
  step that sends messages has to notice.
- With Vulkan, Steam also records the game's pipelines into its shader cache for the test app (4 MB
  in one evening). What that costs in frame time was not measured.
- Steam's own window over the game belongs to the step that sends an invite.

## Verdict

PASS with Steam open and with it switched off, in the game. Not yet started on Windows with Steam closed.

Next: that start, then messages between two Steam accounts (step 3 of the plan). It needs two PCs and
waits until there is a second.
