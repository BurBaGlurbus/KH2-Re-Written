# T1490 — A code mod's own command in the deck's Party row, and other players posed by a mod (host API 1.10)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1490 |
| **Gate** | none moved (mod hooks for a rewrite-design multiplayer feature; no rule of the original changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-19, "yes start and dont stop", on the project's brief for emotes in the KH2 Multiplayer code mod: the second command deck's Party command becomes Emote; its record is `MP-008` in that mod's repository) |
| **Prerequisites** | T1374 (other players as real Soras, host API 1.7), T1455 (host API 1.9), T202-T204 (the second command deck), the code mods' `player_set_pose` (T1064) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; the main checkout on local `main` `98f4eabd` with that checkout's uncommitted work of other threads (not part of this change). |

Private evidence (private storage outside the checkout, the emotes scratch folder): the one-game runs `solo1` (the arena test room) and `solo2` (Twilight Town), the two-game runs `emo1` to `emo3` (logs, room logs, captures), the deck run `deck1`, the test mods folders `mods-solo`, `mods-host`, `mods-guest`, `mods-deck`, the scripts `run-solo.sh`, `run-field.sh`, `run-emotes.sh` and `run-deck.sh` and the exe they ran.

## What changed

1. **`deck_party`** (host API 1.10, group `control`): a mod puts its own command in the second command deck's Party row: its label (with Party's icon, greyed when it gives no rows) and its rows, which the row opens as a list in the game's own art and sounds (`visual::field_command_menu::MOD_LIST`, Party's sprite groups). Lists longer than the window scroll (`Sub::top`, eight rows shown). Choosing a row sends event 14 (`DECK_ROW`: a = the row, b = how many) and the game does nothing else with it. The label and rows are written in the game's font (`second_deck::mod_text`, one letter at a time through `message_write::encode_text`; a letter it has no picture for is a space). The request merges as the first running mod's (`mods::code::set_deck_party`); empty label gives Party back.
2. **`other_pose`** (host API 1.10, group `players`): a mod gives another player's shown Sora a pose (each bone in his root's space, as `player_set_pose` takes them, for the body the other players wear on Sora's skeleton); `other_players::present` draws it instead of his motion, blended in and out over 8 frames, and flag bit 0 puts his Keyblade away. A pose whose bone count is not his body's is not drawn. Kept in `code_mods::players` (`set_pose`, `pose`), cleared when the mods stop.
3. **This Sora's pose** (`mod_hooks.rs`): `player_set_pose` now blends in and out over 8 frames (`POSE_BLEND`, `blend_bones`) and writes the pose to the seat body too (`pose_display`), so a seat's body (Riku, Kairi, Roxas on Sora's skeleton) follows it.
4. SDK: `API_MINOR` 10, `deck::replace_party`, `deck::restore_party`, `Event::DeckRow { row }`, `players::pose`, `players::clear_pose`. Docs: `api-reference.md` (`deck_party`, event 14, `other_pose`), `compatibility.md`, `FOR-AI.md` regenerated.
5. Tour aid (`deck_tour.rs`): `KH2RW_TOUR_DECK_PRESSES="<tick> <press>,..."` (up, down, decide, back, left, right) runs those presses in `--command-deck-tour` in place of its own, with no L1 and no layouts, a capture 12 ticks after each and the end 60 ticks after the last.
6. The mod's list title (`field_command_menu.rs`, `second_deck.rs`): the list panel's title picture is left out for a mod's list and the mod's label is written there in capitals in the system font, white over a dark copy one unit down-right, centred, fading with the panel. The title's pieces are those Party's panel (group 36) draws and Summon's (group 73) does not: on zz0, tt0, hb0, lk0 and tr0 the two panels' pieces were the same but for the title (one piece, or two where a glow copy is drawn). The deck aid's `KH2RW_TOUR_DECK_LAYOUT=<code>` loads a world layout at tick 10.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main -p code_mods -p visual --locked`, the release build (`-p main`) | PASS |
| `cargo test -p code_mods --locked --lib` (`deck_party_rows_and_other_pose`: the label and rows with an empty row dropped, a label and a row too long refused, a pose kept with its weapon flag, a NaN pose and slot 0 refused, both cleared; `sdk_matches_host_api` at 1.10) | PASS (32) |
| `cargo clippy -p main -p code_mods -p visual --all-targets --locked --no-deps -- -D warnings` | none in this change's files; three others' existing findings (`boss.rs`, `reaction_command.rs`, `world_map/made.rs`) stop it, so it was run again with those three lints allowed: PASS |
| `cargo fmt --all --check` | this change's files PASS; two other threads' files (`imported_model.rs`, `summon.rs`) are not formatted |
| One game, KH2 Multiplayer 0.8, arena test room (`solo1`) and Twilight Town (`solo2`), quiet autoplay, the mod's script choosing each emote (event 14 as the deck sends it): Wave, Bow, Cheer, Clap on Sora with his Keyblade away, Bow ending by itself, emotes ended by Sora running, by an item and by the field stopping; 0.05 to 0.07 ms a mod tick, worst 0.90 ms | PASS |
| Two whole games on one PC (`emo1` to `emo3`, the KH2 Multiplayer mod's MP-008): in `emo3` each game drew the other player's emote (`other_pose`) on that player's seat body, from where the sender was | PASS (`emo1`, `emo2` failed on the test's own timing, recorded in MP-008) |
| The deck's Emote row and its list (`deck1`: `--command-deck-tour` with `KH2RW_TOUR_DECK_PRESSES="400 left,430 down,450 down,470 right,500 down,520 down,540 decide,700 up,900 up"`, the mod alone): the second deck shows Emote in the Party row, right opens the mod's five rows in Party's list art, down walks the cursor, decide on Cheer sends event 14 (`second_deck_command` with `mod_row` 2) and the mod plays Cheer on Sora, arms up, Keyblade away | PASS |
| The mod's list title (`deck2`: Summon's list opened and closed, then Emote's, `KH2RW_TOUR_DECK_PRESSES="400 left,430 down,450 decide,550 back,570 down,590 right,620 down,650 down,670 decide"`): Summon keeps its SUMMONS picture, the mod's list reads EMOTE in the system font where FRIENDS was; Cheer played | PASS |
| The title on world layouts (`title-zz0`, `-tt0`, `-hb0`, `-lk0`, `-tr0`, then `title2-*` with the shadow): Summon keeps its own picture on each; the mod's list reads EMOTE where Party's title was, readable on lk0's pale plate once shadowed | PASS (5 of 31 layouts) |
| Scrolling past eight rows, the menu sounds, a real pad, the other 26 layouts | NOT RUN |
| Full test suite | NOT RUN (by the project's rule) |

## Uncertainty

- The mod's title is in the system font, not the pictures the game's titles are. The title pieces are found as Party's panel's pieces Summon's lacks, seen on 5 of the 31 layouts; a layout whose Party panel has another piece of its own would lose that piece too. Scrolling past eight rows was not seen (the mod had five).
- The blend reads this Sora's bones as last drawn; a pose given during a Drive form's change may blend from the form's last frame.
- A pose for a Drive form's own skeleton (another bone count) is the mod's to make; the other players' poses are drawn only on the seat bodies (Sora's skeleton).

## Verdict

PASS at build, unit, one-game, two-game (one PC) and deck-tour level; a real pad, scrolling and two PCs NOT RUN.

## Next task

A long list (past eight rows); two PCs.
