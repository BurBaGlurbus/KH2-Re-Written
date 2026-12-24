# T1374 — Other players as real Soras in the room and Gummi ships on the world map (host API 1.7)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1374 |
| **Gate** | none moved (mod hooks; no game rule changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-16: use Kingdom Hearts: Connected's own code so the game understands two Soras walking around and meeting each other, and build what was not built yet; for the KH2 Multiplayer code mod, its record `MP-005` in that mod's repository) |
| **Prerequisites** | T1372 (host API 1.6: net, session), KHC's duel code (`rival_play.rs`, `duel_sync.rs`, `duel_wire.rs` in KHC's tree, read from a local backup of that repository), `test_room/rival.rs` |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; the main checkout on local `main` `e8c7f1ee` with that checkout's uncommitted work of other threads (not part of this change). |

Private evidence (private storage outside the checkout): two-game runs `f1` to `f4` (logs, room/world map/title captures), the test mods folders `party-host`, `party-guest`, the script `run-field.sh` that starts both whole games (launcher, title, world map, room).

## What changed

1. **`test_room/other_players.rs`** (new), KHC's way of showing the other Sora (`rival_play.rs`): each other player is a `Rival` with `Control::Remote`, made from a `Player` with this game's abilities and Drive, never simulated here. Its state comes in as bytes (format 1: KHC's `put_fighter` without the KH3 parts: position, yaw, action and its argument, age, frame, blend, HP, MP, Drive, form, armed, items) and is shown a few ticks behind (KHC's playhead: 4 ticks of delay, 30 at most), gliding between the states heard (KHC's `glided`, put there past 200 units). A form change rebuilds the rival's form kit, weapons and items (`swap`, `show_form`). Drawing copies Sora's own parts (GPU skin or CPU-posed), both hands' weapons and the shadow; the form body comes from the Drive kit's model. Local Sora is pushed out of other players (one-sided body push, `target_radius`).
2. **No lock-on on friends**: `enemy_target` leaves remote rivals out unless it is a duel (`game.versus`).
3. **World map** (`world_map/other_ships.rs`, new): three more cursor actors (`Kind::Other(slot)`), drawn only while a mod shows them, following the position heard (lerp 0.3, put there past 2000 units), fast motion while moving.
4. **`players` group** (`code_mods::players`, host API 1.7): `player_state` (this Sora's state bytes), `other_show(slot, tick, state)`, `other_hide`, `other_at` (position, yaw, top and screen point for a name), `ship_state`, `other_ship`, `other_ship_hide`. Group `session` gains `area_entrance` (world, area, entrance of the field now).
5. **`party_remove`** takes the last member when the mod manages the party (a party of other players has no Donald or Goofy).
6. **SDK** `API_MINOR` 7: `kh2mod::players`, `session::entrance`. **Docs**: `api-reference.md` (Players, `area_entrance`, `party_remove`), `compatibility.md`, `code-mods-design.md`, `FOR-AI.md` regenerated.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --locked` and the release build | PASS |
| `cargo test -p main --locked other_players` (state bytes round trip; glide between states, action not blended) | PASS (2) |
| `cargo test -p code_mods --locked` (`sdk_matches_host_api` with the new functions) | PASS (29) |
| `cargo clippy -p main -p code_mods --all-targets` | none in this change's files; others' existing findings remain |
| `rustfmt` on the changed files | PASS |
| Two whole games on one PC with the KH2 Multiplayer mod (`f3`): both reach the world map, the host's map lands in Twilight Town and the guest follows by the host's entrance; each room shows the other Sora (`other_player_spawn`) with the name over his head, his casting and Drive effects; Donald and Goofy leave (`party_drop`); the host's world map shows the guest's Gummi ship with the name | PASS |
| Body push and form change seen side by side by hand | NOT RUN (the soak script's Soras stand together) |
| Two PCs on a real LAN | NOT RUN |
| Full test suite | NOT RUN (by the project's rule) |

## Uncertainty

- Other players' spells, thrown Keyblades and summons are not shown, only their motions, forms and the effects their motions start.
- A form's body for another player is built when the form is first seen; the first frames of a new form may show the base body.
- The states are this build's own bytes: players on different game versions are not checked against each other.

## Verdict

PASS at build, unit and two-game field level; by hand and over a real LAN NOT RUN.

## Next task

Other players' projectiles and summons; a by-hand two-PC run.
