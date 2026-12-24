# T1075: code mod API catch-up (SDK version, docs, SDK/host guard)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1075 |
| **Gate** | none (modding kit; no gameplay gate moves) |
| **Owner** | Claude, for burba (project thread, 2026-11-29: "finish off the modding api and then ask me a bunch of questions if there is any holes") |
| **Prerequisites** | T1064 (code mods), T1071 (versions), T1073 (host API 1.1), T1074 (host API 1.2) |
| **Build / source identity** | local `main` at `5ae12a5c`, Rust toolchain pinned by the repo, Windows MSVC. No game source read: the change is the SDK, docs and one unit test. |

## What was there

Host API 1.2 with 90 functions in 14 groups. Every name in `code_mods::api::FUNCTIONS`
is linked in `api.rs`, declared in `modding/sdk/src/sys.rs` and described in
`docs/modding/api-reference.md`; every request a mod makes is applied by
`source/main/src/test_room/mod_hooks.rs`. No `todo!`, `unimplemented!` or empty host
function. Branch `claude/project-thread-1m2yyv` (`mesh_update`) has no difference from
`main`; no `mod-api-models-attacks` branch exists. The Skate 3 Riding mod (its own
repository) already asks for `"api": "1.2"`.

## What was wrong, and the change

1. The SDK said `kh2mod::API = "1.1"` while `API_MAJOR`/`API_MINOR` and the host were
   1.2. Now `"1.2"`.
2. The SDK prelude's doc comment sat on the `settings` module; the prelude held only
   some modules (no `mesh`, `camera`, `control`, `sound`, `world`, `enemies`, `needs`,
   `cache`). It now names every module.
3. The "Not in v1" lists (api-reference, code-mods-design) still said a mod cannot
   draw meshes; they now list what is really missing (posing a game model, lighting a
   mod mesh, sound decoding by the host, running other programs, ...).
4. `docs/modding/README.md` and `modding/sdk/README.md` did not mention attacks,
   models, meshes, settings or the mouse. Added.
5. The cookbook had no recipe for 1.0's `attack`/`models` or 1.1/1.2's settings, mouse
   look and meshes. Five recipes added; they were compiled as a scratch mod against the
   SDK (`wasm32-unknown-unknown`, release) and the scratch mod deleted.
6. `docs/modding/FOR-AI.md` regenerated (`python tools/modding_manual.py`).
7. New unit test `code_mods::tests::sdk_matches_host_api`: the SDK's `sys.rs` declares
   exactly `FUNCTIONS`, the newest `ADDED` minor is `HOST_API.minor`, and the SDK's
   three version constants say `HOST_API`. It fails on item 1 as it was.

## Checks

| Check | Result |
| --- | --- |
| `cargo test --locked -p code_mods sdk_matches_host_api` | PASS (1 test) |
| `modding/pack.ps1` for `examples/stamina`, `examples/hud-counter`; `cargo build --release -p my-code-mod` (template) | PASS |
| Cookbook recipes compiled as a scratch mod | PASS |
| `tools/Build-Launcher.ps1` (what `build.bat` runs) | PASS |
| `cargo run --release -p main --example mod_compat_check --locked -- modding/samples <both examples' .kh2mod> ../KH2RW-Skate3-Mod` | samples, both examples and every packed Skate 3 build OK; the Skate 3 source folder `ride` FAIL as expected (no `mod.wasm` until built) |
| Full test suite, clippy, fmt | NOT RUN (project rule: only the test covering the change) |
| Game run with an example mod | NOT RUN (no host code changed; the compat check compiles and links each module as the game does) |

## Uncertainty

- A module built with this SDK exports `kh2_api` 1.2 even when it uses only 1.0
  functions, so a game with host API 1.0 or 1.1 refuses it (both examples now say
  "built for host API 1.2" while their `mod.json` asks 1.0). Left as a question for
  burba (below).

## Verdict

PASS for the SDK/doc catch-up and the guard test. The API's remaining holes are design
questions, not unfinished functions.

## Next

The questions sent to burba with this record: the game's own sounds by id, a host
sound decoder (.wav/.ogg, as made cutscenes read), posed/animated game models, lit mod
meshes, mouse position for clickable mod menus, a key option kind for settings pages,
spawning enemies, inventory/munny/Drive access, richer hit events, running outside the
field, and the `kh2_api` minor check.
