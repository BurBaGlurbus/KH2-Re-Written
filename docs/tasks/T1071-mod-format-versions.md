# T1071 — Mod formats versioned: a mod made today keeps loading

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba in the project thread ("fully future proof all modding stuff in the repo: legacy mods like OpenKH mod compatibility, Mythril Studio mods, and code mods (CM)"), brief from the project's coordinator. Gate: none (a rewrite addition; the original has no mods); no gameplay gate moves. Prerequisites: the mods system (T729–T752), Mythril Studio (T744–T766), code mods (T1064). Build: worktree branch `mod-future-proofing` from local `main` `b756982e`, Rust 1.99.0 Windows MSVC; Mythril Studio on its own branch `mod-future-proofing` from its `main` `3477e93`. Source: none read; every check here uses synthetic samples, the owner's own built mods and the mods folder, read only.

## Changes

- **One definition of the mod format**, `source/data/src/mod_format.rs`, used by the game and by Mythril Studio: `MOD_FORMAT` 1, `OLDEST_MOD_FORMAT` 1, the `format_version` key, the messages, `migrate_manifest` and `migrate_recipe` (the one place a later format's steps go; none yet), `check_manifest` for a tool that must refuse a newer mod before it changes it, `new_manifest` (the new `mod.json` the Studio and `kh2create new` write) and `STUDIO_KEYS`.
- **The game** (`source/main/src/mods.rs`): a `mod.json` with no `format_version` is format 1 and reads exactly as before; a newer one is refused whole ("This mod needs a newer Kingdom Hearts II Re:Written (mod format N; this build reads format 1)…"); a value that is not a whole number is refused with what was written. `Mod::format` records it. `read_path` reads one mod (folder, `.kh2mod`, `.zip`, `.kh2pcpatch`, or for a check a `.mspproj`) as the mods folder does.
- **Code mods** (`source/code_mods`): `ApiVersion` and `HOST_API` 1.0; `"api"` takes `1` (= 1.0), `"1.2"` or `1.2` (with a warning to write text). Same major and a minor no higher than the game's runs; otherwise the mod's files load and its code does not, with a message. Every missing host function is named at once (never a link error); a host function imported with the wrong signature is named with both signatures; `api::ADDED` and `since` give each later function its version; the SDK's `kh2_api` export is checked too. `code_mods::check` compiles and links a module as the game does without running it. The load was split into `prepare` and `kh2_init` for that.
- **SDK** (`modding/sdk`): `API_MAJOR`, `API_MINOR`, `API`; `export_mod!` exports `kh2_api`. Template and examples keep `"api": 1`, which every game build reads.
- **OpenKH**: already ignored unknown keys and left out unsupported assets with a note; a `mod.yml` the YAML reader refuses now says which YAML it reads. The supported features are listed in the docs.
- **Mythril Studio** (its repository, same branch name): `kh2create new` writes `data::mod_format::new_manifest`; `kh2create check` names a `format_version` this build does not read; recipes are read through `migrate_recipe` (`kit::recipes`); a `.mspproj` or `.kh2mod` in a newer format is not opened (saving it would drop what this build does not understand). `Cargo.lock` brought up to the game's current dependencies.
- **Check and samples**: `cargo run -p main --example mod_compat_check --locked` (no install needed) and `modding/samples/{load,refuse}` (a data mod in format 1, the same with no version, an OpenKH mod, a code mod for `"1.0"` with `kh2_api`, one with `"api": 1` and no export; refused: format 99, API 2.0, a missing function, a wrong signature). The modules are written by `modding/samples/make_wasm.py`.
- **Docs**: `docs/modding/compatibility.md` (formats, versions, what happens to old and new mods, the stability rules, the OpenKH table, the check, what can still break), `mod.schema.json` (`format_version`, `api` as text, the Studio's keys), `mods.md`, `api-reference.md`, `code-mods-design.md`, the modding README and FOR-AI.md (regenerated with the new page).

No format change breaks an existing mod: a mod with no `format_version` is format 1, and `"api": 1` is 1.0.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p code_mods -p data -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p code_mods` (its two runtime tests, which load modules through the split `prepare`) | PASS, 2 of 2 |
| `mod_compat_check` on `modding/samples` | PASS: 25 reads (each folder mod also as `.kh2mod` and `.mspproj`), 0 not as expected |
| `mod_compat_check` on `hud-counter` rebuilt with the new SDK | PASS: links, `kh2_api` reads 1.0 |
| `mod_compat_check` on the owner's mods folder and built mods | 7 load as before (OpenKH mods with notes for their Lua and DLL parts); **Skate 3 Riding FAIL**: it imports `model_show`, `model_bounds`, `attack_sphere` (and `hud_hide`, `player_hide_weapon`, `player_weapon_model` in its newer build) and lists groups `attack` and `models`, which are on branch `mod-api-models-attacks` (T1065) and not on `main`. The check names them; on `main` before this change it was refused too, with the first name only. |
| Mythril Studio `cargo check --workspace --all-targets` against this branch (its branch `005cccf`, with the owner's one-line `bus` fix) | PASS |
| Mythril Studio `project_file::tests::a_project_file_round_trips` | PASS |
| Full test suite | NOT RUN (project rule: only the tests that cover the change) |
| Game run with mods | NOT RUN (the loading path is the same function the check calls) |

## Uncertainty

- The branch `mod-api-models-attacks` (T1065/T1066 code mod functions) adds host functions and two permission groups without a version: when it is merged, its functions belong in `api::ADDED` with minor 1 and `HOST_API` becomes 1.1, the SDK's `API_MINOR` 1, and the Skate 3 mod should say `"api": "1.1"`. Until then a mod using them says `"api": 1` and is refused by a build without them, by name.
- `migrate_manifest` and `migrate_recipe` have no step yet: their shape is proven only by the identity path.

## Verdict

PASS at build and check level for the three systems; a game run NOT RUN.

## Next

Merge `mod-api-models-attacks` with its additions recorded as host API 1.1 (above); then the Skate 3 mod's `mod.json`.
