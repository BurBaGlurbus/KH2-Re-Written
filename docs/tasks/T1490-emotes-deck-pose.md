# T1490 — A code mod's own command in the deck's Party row, and other players posed by a mod (host API 1.10)

- **ID:** T1490
- **Gate:** none moved (mod hooks for a rewrite-design multiplayer feature; no rule of the original changes)
- **Owner:** Claude (project thread; the owner's order, 2026-12-19, "yes start and dont stop", on the project's brief for emotes in the KH2 Multiplayer code mod: the second command deck's Party command becomes Emote; its record is `MP-008` in that mod's repository)
- **Prerequisites:** T1374 (other players as real Soras, host API 1.7), T1455 (host API 1.9), T202-T204 (the second command deck), the code mods' `player_set_pose` (T1064)
- **Build/source identity:** installed Steam KH2FM PC build, selected-source validated at each run; the main checkout on local `main` `98f4eabd` with that checkout's uncommitted work of other threads (not part of this change).

Private evidence (private storage outside the checkout, the emotes scratch folder): the one-game runs `solo1` (the arena test room) and `solo2` (Twilight Town), the two-game run `emo1` (logs, room logs, captures), the test mods folders `mods-solo`, `mods-host`, `mods-guest`, the scripts `run-solo.sh` and `run-field.sh` and the exe they ran.

## What changed

1. **`deck_party`** (host API 1.10, group `control`): a mod puts its own command in the second command deck's Party row: its label (with Party's icon, greyed when it gives no rows) and its rows, which the row opens as a list in the game's own art and sounds (`visual::field_command_menu::MOD_LIST`, Party's sprite groups). Lists longer than the window scroll (`Sub::top`, eight rows shown). Choosing a row sends event 14 (`DECK_ROW`: a = the row, b = how many) and the game does nothing else with it. The label and rows are written in the game's font (`second_deck::mod_text`, one letter at a time through `message_write::encode_text`; a letter it has no picture for is a space). The request merges as the first running mod's (`mods::code::set_deck_party`); empty label gives Party back.
2. **`other_pose`** (host API 1.10, group `players`): a mod gives another player's shown Sora a pose (each bone in his root's space, as `player_set_pose` takes them, for the body the other players wear on Sora's skeleton); `other_players::present` draws it instead of his motion, blended in and out over 8 frames, and flag bit 0 puts his Keyblade away. A pose whose bone count is not his body's is not drawn. Kept in `code_mods::players` (`set_pose`, `pose`), cleared when the mods stop.
3. **This Sora's pose** (`mod_hooks.rs`): `player_set_pose` now blends in and out over 8 frames (`POSE_BLEND`, `blend_bones`) and writes the pose to the seat body too (`pose_display`), so a seat's body (Riku, Kairi, Roxas on Sora's skeleton) follows it.
4. SDK: `API_MINOR` 10, `deck::replace_party`, `deck::restore_party`, `Event::DeckRow { row }`, `players::pose`, `players::clear_pose`. Docs: `api-reference.md` (`deck_party`, event 14, `other_pose`), `compatibility.md`, `FOR-AI.md` regenerated.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main -p code_mods -p visual --locked`, the release build (`-p main`) | PASS |
| `cargo test -p code_mods --locked --lib` (`deck_party_rows_and_other_pose`: the label and rows with an empty row dropped, a label and a row too long refused, a pose kept with its weapon flag, a NaN pose and slot 0 refused, both cleared; `sdk_matches_host_api` at 1.10) | PASS (32) |
| `cargo clippy -p main -p code_mods -p visual --all-targets --locked --no-deps -- -D warnings` | none in this change's files; three others' existing findings (`boss.rs`, `reaction_command.rs`, `world_map/made.rs`) stop it, so it was run again with those three lints allowed: PASS |
| `cargo fmt --all --check` | this change's files PASS; two other threads' files (`imported_model.rs`, `summon.rs`) are not formatted |
| One game, KH2 Multiplayer 0.8, arena test room (`solo1`) and Twilight Town (`solo2`), quiet autoplay, the mod's script choosing each emote (event 14 as the deck sends it): Wave, Bow, Cheer, Clap on Sora with his Keyblade away, Bow ending by itself, emotes ended by Sora running, by an item and by the field stopping; 0.05 to 0.07 ms a mod tick, worst 0.90 ms | PASS |
| Two whole games on one PC (`emo1`) | see the run below |
| The deck's Emote row and its list by hand (art, scrolling, sounds) | NOT RUN |
| Full test suite | NOT RUN (by the project's rule) |

## Uncertainty

- The list's look (the label's icon, the greyed row, scrolling past eight) was not seen in a capture: no unattended aid opens the second deck's Party row.
- The blend reads this Sora's bones as last drawn; a pose given during a Drive form's change may blend from the form's last frame.
- A pose for a Drive form's own skeleton (another bone count) is the mod's to make; the other players' poses are drawn only on the seat bodies (Sora's skeleton).

## Verdict

PASS at build, unit and one-game run level; the deck by hand NOT RUN.

## Next task

A by-hand check of the deck's Emote list; two PCs.
