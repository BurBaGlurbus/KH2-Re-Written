# T1441: Party bodies stay on their own members after a loaded save reorders the party (talk crash)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1441 |
| **Gate** | owner bug report (a player's crash in the 1.1.0 build); no roadmap gate advances |
| **Owner** | Claude for burba (worktree `fix/panic-talk-crash`) |
| **Prerequisites** | T325 (party table), T427 (GPU skinning), T1342 (Steam save import) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at d289f824 plus this change. The report named ee43beb54e73 plus local changes; the code involved is the same there. |

## Report

`index out of bounds: the len is 3 but the index is 5 |
source\main\src\test_room\party_room\bodies.rs:684:52`, on talking to Panic in Olympus Coliseum to
open the cup menu, with a Steam save brought in by the save import.

## Cause

A member's meshes carry its party index (`PartyRoot`, `PartyPart::member`).
`follow_party_table` reorders `game.party` at once and leaves the meshes to `renumber`, a system
that runs next frame and moves every mesh number by the stored order.

A loaded save runs `follow_party_table` inside `apply_game`, while the room is still being
prepared. The room's spawn (`room_spawn::setup`) then makes the members' meshes numbered by the
party already reordered. The first frame's `renumber` moves those numbers a second time. Whenever
the save's row for the world orders the members differently from the room's starting party, each
body ends up on the other member.

- With GPU skinning (the default) the wrong pairing hardly shows: the bone counts differ, so the
  bodies stop updating. Each part's ordinal is checked against its member's model in only one
  place, the posed-bounds call while a body fades (`alpha < 1`). A field talk fades every member
  (`talk_alpha`), so talking to Panic was the first time that line ran. Auron's six-part body
  sat on a three-part member (Goofy), and index 5 overran the model's 3 parts.
- With CPU skinning the same mismatch indexes the parts every frame.
- A later replacement (`keep_actors` -> `start_replace` -> `swap_weapons`) finds the root by
  the same wrong number. It then puts the newcomer's body in the other member's root.

Two other gaps of the same kind, closed here:

- A second `follow_party_table` before `renumber` replaced the stored order, so the first reorder
  was lost. The orders are now composed (`compose_orders`).
- `remove_member` and `swap_weapons` matched meshes by the new index while a reorder was still
  pending.

## Change

- `party_room::mesh_number`: the number member `k`'s meshes carry. That is `k`, or while a reorder
  waits for `renumber`, its index before the reorder (which `renumber` then turns into `k`).
  Used by the room's spawn, by `swap_weapons` (root lookup, part despawn, new body and weapon),
  and by `remove_member` (which also drops the leaver from the pending order,
  `drop_from_order`).
- `follow_party_table` composes with a pending order. An order that composes back to the
  identity leaves nothing pending.
- `renumber` swaps the HUD gauges and camp models only for the order [1, 0]. The old test was
  "two entries", which an identity order from composition would also have met.
- `bodies::present` never indexes `parts[ordinal]`. A part whose ordinal its member's model lacks
  is skipped, and the first one is logged as `party_part_mismatch`. This covers five sites: body,
  weapon, thrown shield, weapon slot 1 and CPU vertices. [rewrite design]
- One unit test, `party_room::tests::meshes_follow_party_reorders`.

Behaviour is otherwise unchanged. Without a pending reorder every number is the index, as before.

## Evidence

Private runs in `%USERPROFILE%\kh2-issues-out\panic-crash\` (`room.ps1`, `row.py`, `runs\`).
The saves are copies of the earlier Steam-import test saves, placed in Olympus (world 6) and
re-sealed. The runs use the `room` program with `--load-image`, config `area-he05-n.json`, 300
frames and `KH2RW_CPU_SKIN=1`, so that the mismatch shows without a talk.

| Run | Build | Party, save row | Result |
| --- | --- | --- | --- |
| before-cpu | before | Donald+Goofy, row Goofy first | runs, but Donald's body stands in Goofy's place without its head |
| before-auron-cpu | before | Donald+Goofy, row Auron, Goofy | Auron's body appears in Goofy's root and Donald's headless body stays in Goofy's place |
| before-ga-cpu | before | `KH2RW_PARTY=P_EX030,P_HE000`, row Auron first | panic `bodies.rs:697:36: the len is 3 but the index is 3` |
| after-cpu | after | as before-cpu | Donald and Goofy are whole, each in its own place; 300 frames |
| after-auron-cpu2 | after | as before-auron-cpu, 900 frames | Auron replaces Donald at tick 375 and stands whole beside Goofy |
| after-ga-cpu | after | as before-ga-cpu | no panic; 300 frames to the end |

No `party_part_mismatch` event was logged in any after run. "before" is a copy of the launcher
built on local main earlier today. "after" is this branch built with `cargo build -p main --bin
KH2RW --release`.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main --locked` | PASS |
| `cargo clippy -p main --no-deps --all-targets --locked -- -D warnings` | PASS for the changed files. FAIL on three lints already on main in files not touched here (`boss.rs:59`, `reaction_command.rs:570`, `world_map/made.rs:222`); the `data` crate's two lints (`worlds.rs`) also stop the run without `--no-deps` |
| `cargo fmt --all --check` | PASS for the changed files; `summon.rs` was already unformatted on main |
| `cargo test -p main --lib meshes_follow_party_reorders` | PASS |
| The three save runs above (before and after) | PASS: the panic is reproduced before and gone after |
| A talk to Panic in he03 with the default GPU skinning (the reported path, `bodies.rs:684`) | NOT RUN: the same mismatch is shown through the CPU path's index instead |
| The player's own save | NOT RUN (not available) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- The player's save and the exact steps before the talk are unknown. The reported numbers (a
  3-part member, ordinal 5) match Auron's six-part body on Goofy's three-part model, which is
  what a startup reorder of a Goofy+Auron party gives. Other orders reach the same mismatch.
- A pending reorder can still make `present` and `drive_room::party_visibility` read one frame of
  stale numbers if a reorder ever lands between `renumber` and them. `present` now skips such
  parts instead of panicking.

## Verdict

PASS for the cause found, fixed and shown with before/after runs. NOT RUN for the talk itself and
for the player's own save.

## Next task

None required. If the player still sees members in each other's places or a
`party_part_mismatch` line in the log, ask for that log.
