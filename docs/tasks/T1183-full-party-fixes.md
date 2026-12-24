# T1183 — The KH3 Party mod's third member: join, gauge, voices, healing, Party command

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-05, requested by burba through the project's coordinator ("this doesnt work at all, and fix all
known gaps"), following the host API 1.4 `party_full` change of 2026-12-04 (no record was written for it then; this
record covers both). Gate: code mods (rewrite design, no original behaviour); no gate moves. Prerequisites: host API
1.4 (`party_full`, group `party`), the KH3 Party mod (`..\KH2RW-KH3-Party-Mod`). Build identity: the local working tree
as of 2026-12-04 (uncommitted; other threads' edits present), checked on Linux with Rust 1.99.0. Source: none read
(no game run).

## What was wrong

No run reproduced the report; these were found by reading the code with the mod on:
- a member coming back to the field (a world whose row holds it again) stood where it had left it, in another place;
- a world whose row the save does not hold yet (`[0; 4]`) made `keep_all` do nothing, so no guest joined there;
- `join_member` dropped a loaded member when the scene was not there yet;
- `Follower::spawn` multiplied the slot into its seed unchecked: slot 2 overflowed (a panic in debug builds);
- a joined or swapped-in member had no battle voices (and a swapped-in one kept the leaver's), and its weapon and body
  sound banks were never registered;
- the third member had no HP gauge and no face, and the heal choice (`heal_target`, `partner_in_need`, `item_pick`)
  read only Sora, Donald and Goofy, so the guest healed no one but Sora and its partner and no one healed it;
- with every member in the field the row's reserve is in the field, so Party and Auto Change did nothing;
- turning the mod off left three members (one maybe away), which blocked the original's guest swaps;
- a release build keeps no log, so a failure could not be told apart.

## Change

- `party_room/loading.rs`: `keep_all` takes the place's `friends` (an unset row adds the place's guest), skips the
  benched member, places a returning member with `forms::return_spot`, logs a type it cannot load once
  (`party_full_missing`), and logs what it sees when that changes (`party_full_state`). `load_member` reads the
  member's battle voice bank (this world's, else its home world's) on its thread (`PartyKind::voice_bank_bytes`).
- `party_room/weapons.rs`: `take_sounds` registers the weapon, body and voice banks of a joined or rebuilt kind;
  a replacement takes its own voices. `join_member` waits for the scene before taking the load. `drop_extra`: with
  `party_full` off and more than two members, the one the row leaves out goes (record to the save, meshes despawned,
  later numbers moved down), then `follow_party_table`.
- `party_room.rs`: `follow_party_table` skips the type-based `row_moves` while `party_full` is on; the heal vitals are
  four long and leave out away members.
- `player::party_members`: `Vitals` (Sora and three members) and `others(own)` (the original's other member first, a
  third after) in `partner_in_need`, `heal_target` and `item_pick`; `Follower::spawn`'s seed uses `wrapping_mul`
  (same values for slots 0 and 1).
- HUD: three friend gauges and faces (`room_state`, `room_load`, `camp_load`, `room_spawn`, `renumber`); the third
  gauge sits one pitch past the second, above Goofy's; `hud_faces` loads a face for a member that joined.
- `party_change.rs` / `second_deck.rs`: with `party_full` the Party list shows up to three entries, the benched member
  among them; choosing a member benches it (the change fade, then away), choosing the benched one calls it back, and a
  bench while one is benched trades them (`PartyState::benched`). Auto Change brings the benched member in for a
  fallen one. Sora's call motion and line as for a reserve.
- `mods/code.rs`: the party log `party-full-log.jsonl` in the data folder once a mod asked for `party_full` this
  session: `party_full` on/off and the field's membership events (`PARTY_EVENTS`), at most 4000 lines.
- Docs: `docs/modding/api-reference.md`, `FOR-AI.md` and the SDK's `party::keep_all` say what the mode does now. The
  mod: version 1.1, README.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` on the changed files | PASS |
| `cargo check -p main --lib --locked` (Linux) | PASS |
| `cargo clippy -p main -p player -p visual --all-targets --locked -- -D warnings` (Linux) | PASS |
| `cargo test -p player --lib --locked` (new: `others_keep_the_original_order`, `a_third_member_heals_and_is_healed`) | PASS (5 passed) |
| `cargo test -p main --lib --locked` | PASS (4 passed) |
| `cargo test -p visual --lib` | NOT RUN (its test build does not compile on Linux here: winit without a platform) |
| The mod's wasm build and `.kh2mod` pack | PASS (`out\kh3-party.kh2mod`, mod.json 1.1 + mod.wasm) |
| Windows release build | NOT RUN |
| A run in the Land of Dragons with the mod on (join, gauge, voices, Party bench, mod off) | NOT RUN |

## Uncertain

- No game run: the original report's cause is not confirmed; the party log is there to tell the next failure apart.
- A member benched while down comes back with a quarter of its HP: rewrite design, not traced.
- The third gauge's place (one pitch above Goofy's) is a choice; the original has two gauges.
- During a Drive form the third member stays in the field (`drive_room`'s slots are the first two).
- The bench is not kept in the save.

## Verdict

PASS at build, lint and unit level; the game run NOT RUN. Next: burba builds (`build.bat`), installs the 1.1
`.kh2mod`, enters the Land of Dragons, and sends `party-full-log.jsonl` if Mulan does not join.
