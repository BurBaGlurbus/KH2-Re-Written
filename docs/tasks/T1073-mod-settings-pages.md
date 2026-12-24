# T1073 — Code mods' settings pages in the camp menu

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-28, requested by burba in the project thread (a Skating and an MW2 option in the field camp menu's Abilities screen, each with its own options); brief from the project's coordinator. Gate: none (a rewrite addition; the original has no mods); no gameplay gate moves. Prerequisites: code mods (T1064), mod format versions (T1071). Build: worktree branch `mod-settings-menu` from local `main` `985b7be7`, Rust toolchain pinned by the repo, Windows MSVC. Source: the selected install read through `ProbeSource` for the Keyblade list only; the menu runs used the test room's selected source.

## Changes

- `mod.json` `"settings"` (`source/code_mods/src/settings.rs`, read by `spec.rs`): up to 8 pages of up to 32 toggle / choice / number options; ids `[a-z0-9_]{1,24}`; choices text or `{title, value}`; numbers `0 <= min <= max`, `step >= 1`; defaults brought into range. Anything wrong is a problem (the code does not run). New permission group `settings`, required with pages.
- Host API 1.1: `settings_get(id_ptr, id_len) -> i32` (-1 when absent), `settings_text(id_ptr, id_len, out, cap) -> i32` (a choice's value text, full length; -1 otherwise), recorded in `api::ADDED`. `HOST_API` 1.1; SDK `API_MINOR` 1 with `settings::{get, on, text}` in the prelude.
- Values shared between the mod's store and its slot (`Slot::settings`), kept in `<state dir>/mod-settings/<mod folder name>.json`, written on each change; kept values for options the mod no longer has or out of range fall back to defaults.
- Camp menu (`source/visual/src/pause_menu`): each settings page of a code mod that is starting or running is a row of the Abilities character list after the party; choosing it opens the page in the Config screen's look (title left, value right, page help at the bottom; Left/Right change, Decide steps, Cancel returns). Steps go back to the caller (`Data::mod_steps`), which applies them through `code_mods` (`camp_menu.rs`); the camp redraws changed rows.
- Docs: `api-reference.md` (functions, permission, schema), `code-mods-design.md`, `compatibility.md`, `mod.schema.json`, FOR-AI.md regenerated.
- Skate 3 mod (its repository, branch `mod-settings-menu`, `c4d3e1d`): every Keyblade Sora equips as a board choice (model names from the install's WENT / ITEM / objentry chain via `keyblade_model::Keyblades`), `"api": "1.1"`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p code_mods -p visual -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p code_mods` (5 new: parsing, problems, steps/clamping, persistence round trip, get/text from a module and a menu change seen next tick) | PASS, 11 of 11 |
| `cargo build -p main --release --bin KH2RW --locked` | PASS |
| Room run 1 (`--party-camp-tour` with `KH2RW_TOUR_KEYS`): Skating and MW2 rows, both pages, values changed | PASS: saved file holds every change |
| Room run 2 after restart: pages show the kept values; the mod loads the chosen board model | PASS |
| Room run 3: ride key set to K, a K key press in the field starts the ride | PASS |
| Full test suite | NOT RUN (project rule: only the tests that cover the change) |
| Coverage ledger | not changed (no reviewed evidence of original behaviour) |

## Uncertainty

- A `.kh2mod` file's mod id includes its extension (`skate3-ride.kh2mod`), so `mods.json` entries made for the folder mod `skate3-ride` do not apply to it.
- Help text is drawn on one line; a long `help` runs past the box (the docs say to keep it short).

## Verdict

PASS at build, unit and game-run level for the settings pages.

## Later on this branch

- Host API 1.1 also has `mouse_delta(out)` (the mouse's motion since the last tick) and `mouse_capture(on)` (the window holds and hides the pointer while the field runs), for the Skate 3 mod's MW2 mode (bf6f02fb). Documented in `api-reference.md` and `compatibility.md`.
- The record was T1072 at first; another thread's uncommitted record took that number, so this one is T1073.

## Next

MW2 mode itself (minimap with Sora and the Heartless, no MW2 maps, MW2 sounds), from the player's own legitimately obtained MW2 (2009).
