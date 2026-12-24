# T1187 — The party API: general calls in the rewrite, the KH3 Party rules in the mod

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-05, requested by burba through the project's coordinator ("mods should bring the changes to the
rewrite using the rewirtes code mod api. and all the code should be on the kh2mod"). Gate: code mods (rewrite design,
no original behaviour); no gate moves. Prerequisites: T1183 (the third member's gauge, voices, healing). Build identity:
the local working tree as of 2026-12-05 (uncommitted; other threads' edits present), checked on Linux with Rust 1.99.0.
Source: none read (no game run).

## What was wrong

Host API 1.4's `party_full` switched on KH3 Party behaviour that lived in the game (`keep_all`, the bench, the party
log): the mod only turned it on. The rule is that a mod brings its changes through the code mod API, and its logic
lives in its `.kh2mod`; the game gets only general primitives.

## Change

- Host API 1.4, group `party` (`source/code_mods`, `modding/sdk`): `party_full` is gone (it was never released). New:
  `party_manage`, `party_count`, `party_member` (44 bytes: character, object, HP, MP, flags out / held / busy / down,
  position, yaw), `party_row`, `party_place`, `party_place_friends`, `party_object_character`, `party_join`,
  `party_remove`, `party_out`, `party_call`; events 8 `PARTY_COMMAND`, 9 `PARTY_AUTO_CHANGE`, 10 `PARTY_JOINED`,
  11 `PARTY_REMOVED`. The snapshot carries a `PartyView` (`party_room::mod_view`); changes queue as `PartyOp`s
  (at most 16 a tick) and run in order as the party can take them (`party_room::apply_mod_ops`).
- Game side, kept general: `mods::code::party_managed()` (any mod asking) stops `keep_actors` and `follow_party_table`
  moving members by the row, loads up to three of the place's members, lists every member in the Party list
  (`second_deck::Room::managed`), and turns the Party list's choice and Auto Change into events. `party_change`:
  `send_out` (the change fade, then out), `come_back`, `call_out`. `weapons.rs`: `remove_member` (record to the
  save, meshes despawned, numbers moved down) for `party_remove` and for the third member when no mod manages;
  `join_member` reports `PARTY_JOINED`.
- Removed from the game: `keep_all`, `fits`-based joins, the bench (`PartyState::benched`, `bench_request`, `bench`,
  `bench_free`), the party log `party-full-log.jsonl`.
- Kept (general support, any mod or a later party feature uses them): three HP gauges (the third above Goofy's), four
  faces, the four-long heal vitals, a joined member's voices and sound banks.
- The KH3 Party mod 1.2 (`..\KH2RW-KH3-Party-Mod\src\lib.rs`) holds all of its rules: the wanted member types (the
  row, else the place's friends), a member no type wants goes out, a returning one comes back, a newcomer takes the
  place of one out of the field (`remove` then `join`) or joins as a third; the Party command benches, calls back or
  trades; Auto Change trades with the benched member. It logs to `kh3-party-log.jsonl` in its cache folder
  (permission `cache`).
- Docs: `api-reference.md` (Party section, events 8 to 11), `FOR-AI.md` (mirror and SDK source), `compatibility.md`,
  `code-mods-design.md`, the SDK README; the mod's README.

## Checks

| Check | Result |
|---|---|
| `cargo check -p main --lib` (Linux) | PASS |
| `cargo clippy -p main -p player -p visual -p code_mods --all-targets --locked -- -D warnings` (Linux) | PASS |
| `cargo test -p code_mods --locked` (`party_reads_and_changes`, `sdk_matches_host_api`) | PASS (25 passed) |
| `cargo test -p player --lib --locked` | PASS (5 passed) |
| `cargo test -p main --lib --locked` | PASS (4 passed) |
| The mod: clippy `-D warnings`, wasm release build, `.kh2mod` pack | PASS |
| Windows release build | NOT RUN |
| A run with the mod (Land of Dragons join, world change, Party bench and trade, Auto Change, mod off) | NOT RUN |

## Uncertain

- No game run. The mod's decisions are in its log (`kh3-party-log.jsonl`) for the first failure.
- A newcomer that takes the place of a departed member now comes in as a new last member (remove, then join), so the
  gauges' order can change where the old in-place replacement kept it.
- A benched member comes back near Sora (`return_spot`), not where the leaver stood.
- The bench is the mod's own state: not kept in the save, lost when the game closes.

## Verdict

PASS at build, lint and unit level; the game run NOT RUN. Next: burba builds (`build.bat`), keeps the installed 1.2
`.kh2mod`, enters the Land of Dragons, and sends the mod's log if Mulan does not join.
