# T558 — An area entry's event gifts (the Coliseum ceremony's prizes)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("continue working through", #175). Gate: development of the field's story entries in the test room; no final gate is inferred.
Prerequisites: T550 (cup rounds), T334-T339 (chests and trsr rows), the story-event switch (T364-T368). Build identity: branch `issues-choice` from local `main` at `6f235a2f` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\coliseum175-20261107\d\c4` (FUN_1403f61a0) and `coliseum-rounds-20261110\d\r37` (FUN_1403a1a60, FUN_1403a1b60). Run: `%USERPROFILE%\kh2-issues-out\cups\g1.jsonl` (Titan Cup round 10, first clear, `.local\test-room\cup-he09-titan10e.json`, `--enemy-combat-tour`).

## What the executable does

- An area event entry's sub-op 6 is a list of ids. When the entry fires (FUN_1403f61a0), each id names the `trsr` row of kind 1 (an event gift) whose +0 equals it (FUN_1403a1a60).
- FUN_1403a1b60 gives the row's item to the stock (FUN_1403c3f00) and sets the row's opened bit (save +0x23ac). It also queues a notice in an eight-entry ring (DAT_142a0f6d8), which the event shows.
- The he13 ceremony entries give the cups' prizes this way. The Titan Cup's two are rows 0x202 and 0x21d.

## Changes

- `data::journal_table::Treasure::id` (+0).
- `area::script::EventEntry::gifts`: sub-op 6 was read as a list called `preload`; it is the gift list.
- `main::area::Fired::gifts`: the rows found when the entry fires.
- `test_room::story_events::run_entry`: each gift's item into the stock, the item noted as obtained, the opened bit set, a `story_gift` log event. This happens before the event's save image is taken.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| `g1.jsonl`: Titan Cup round 10 → flag 0x1841 → he13 → its arrival entry gives rows 514 (item 145) and 541 (item 39), then hands over event 302 | PASS |
| The item names against the ceremony's text | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [Not built] The notice ring the gifts fill (shown by the event after the hand-over); the entry's unit list after the gifts (FUN_1403fdf60 / FUN_1403fdf00).
- Without a field stock (`game.items`), only the save's obtained note and the bit are written.

## Verdict

PARTIAL: entries give their gifts into the stock and the save; their notice is open.

## Next

The gifts' notice in the event; Retry from the repeat-clear list.
