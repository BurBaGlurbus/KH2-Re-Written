# T1066 — Code mod API: hide HUD parts, hide the Keyblade, name the Keyblade

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba for the Skate 3 riding mod: the
command menu hidden while skating and Sora's own Keyblade as the board. Brief from the
project's coordinator session.

Gate: none (a rewrite addition; the original has no mods). No gameplay gate moves.
Prerequisites: T1064, T1065. Build: branch `mod-api-models-attacks` from `8600683a`,
Rust 1.99.0. Source: the selected Steam KH2FM install, read only, admitted by
`verify_session` for the model measurement below.

## What changed

- `source/code_mods`: `hud_hide(mask)` (group `hud`), `player_hide_weapon(on)` (group
  `control`), `player_weapon_model(out, cap) -> i32` (group `player`).
  `frame::hud::{COMMAND_MENU = 1, GAUGES = 2, OTHER = 4, ALL = 7}`;
  `Requests::hide_hud` is now those bits (`hud_hide_game(1)` sets `ALL`, `(0)` none;
  the last of the two calls wins) and `Requests::hide_weapon` is new; both are sticky
  like `control_lock` (held until changed, gone with the mod). `Player::weapon` is new.
- `test_room::room_hud`: the HUD list is cut by part: the command menu's draws, the
  gauges (Sora's, the party's, the target enemy's) and the rest (what `hud_hide_game`
  hid before, apart from those two). Each part is still drawn into its list, so its
  animations keep time; only the drawing is dropped. Input is untouched (as before).
- `room_present` (slot 0 hand), `drive_room` (slot 1 hand) and `weapon_trail`
  (slot 0 trail window) honour `mods::code::hides_weapon()`. The thrown Keyblade of a
  limit (`thrown_keyblade`) still shows.
- The slot 0 Keyblade's model name rides with the kit: `KitInputs/Kit::weapon_name`
  (base room: `config.object_model_name`; Drive and Keyblade kits: the WENT model of
  `weapons.main`), `drive_room::Stash::weapon_name`, `BodyDisplay::weapon_name`,
  swapped with the other kit fields.
- SDK `kh2mod::hud::{hide, COMMAND_MENU, GAUGES, OTHER, ALL}`,
  `kh2mod::control::hide_weapon`, `kh2mod::player::weapon_model`; api-reference;
  FOR-AI regenerated.

`model_show` needed no change for Keyblades: `read_model` poses every vertex of a
model's merged parts in its bind pose (`PoseProfile::Legacy`); for W_EX010 that pose
equals the model's own `poses[0]`, the one `room_spawn` places the hand's Keyblade
from. Its effect meshes (`.a.us` PAX) are not drawn.

## Keyblade geometry (model space, bind pose; private scratch probe, not kept)

| Model | Vertices / bones | Bounds lo | Bounds hi |
| --- | --- | --- | --- |
| W_EX010 (Kingdom Key) | 503 / 12 | −74.82, 103.72, −58.90 | −44.65, 112.28, 75.38 |
| W_EX010_10 | 550 / 12 | −83.23, 105.75, −62.80 | −42.34, 109.60, 78.76 |
| W_EX010_20 | 573 / 12 | −85.08, 103.47, −64.59 | −44.21, 112.53, 101.13 |

All three: root bone at (−59.72, 108.00, −2.52) with local axes x→model +Z,
y→model +Y, z→model +X. Length runs along model +Z (grip near z −2.5, tip at the +Z
end), the flat side's normal is model Y (thinnest extent), the teeth stand out toward
model −X from the shaft line x = −59.7. The model's origin is not on the blade: the
Keyblade sits about (−59.7, 108, −2.5) from it.

## Evidence

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked` | PASS, 6 tests (1 new: hide bits, weapon hide, weapon name) |
| `cargo clippy -p code_mods -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy --target wasm32-unknown-unknown --locked -p kh2mod -- -D warnings` in `modding/` | PASS |
| `cargo fmt --all --check` (root and `modding/`) | PASS |
| `cargo build --release --locked -p main` | PASS |
| Skate 3 mod `build.bat` (13a64a0) against this SDK | PASS with `WASM_CLANG` set; without it, "No clang found" (the NDK here is under `%USERPROFILE%\Android\Sdk`, not `%LOCALAPPDATA%`) |
| In-game run of a mod using the new functions | NOT RUN |

## Uncertainty

- The teeth side and grip position are read from vertex extents per tenth of the
  length, not from a picture.
- Which Keyblade a worn outfit's kit draws comes from its WENT set; only base Sora's
  name (W_EX010) was seen in a measurement, none in game.

Verdict: PASS at build and unit-test level; in-game behaviour NOT RUN.
Next: the Skate 3 mod hides the command menu and the hand's Keyblade while riding and
shows `player::weapon_model()` as the board.
