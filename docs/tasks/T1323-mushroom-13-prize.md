# T1323: Mushroom XIII No. 13 gives its prize (`treasure_get`)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (enemy script services the rewrite dropped). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T700 (enemy script services), the story gifts of `story_events`. |
| **Build/source identity** | local main after 41c13159; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- `treasure_get` (trap 1:362, FUN_1404317f0) takes an event-gift row. FUN_1403a1a60 finds the trsr row of kind 1 with
  that id; FUN_1403a1e80 → FUN_1403a1b60 puts the row's item in the stock (FUN_1403c3f00), sets the row's opened bit
  and writes the notice ring (DAT_142a0f6d8); it does not check the opened bit first. FUN_1403b0cc0 then makes a task
  from the item record's +0x14 [U].
- Then FUN_1401595b0(FUN_1403a1ad0()) opens the big chest's OBTAINED window at once (FUN_1402e4950 state 7).
- Mushroom XIII No. 13 (M_EX350_13, hb02, battle program 212) calls it with rows 588 and 589 in its `present_end`
  act, then `signal_call` 7.

## Changes [Rewrite]

- `AreaSource::event_gift`: FUN_1403a1a60's look-up.
- `story_events`: `request_treasure` queues a script's row; the story tick gives each row as a story gift does
  (`give_gift`, shared with the event chain) and shows the gift window.
- `enemy_script` reports `treasure_get`; `enemy_battle` hands the rows over.

## Runs

| Run | Result |
|---|---|
| `ms13b` (hb02 program 212, forced act `present_end` on every copy, private run folder) | rows 588 → item 544 and 589 → item 595 given; `story_gift_notice` with both. |

## Checks

- cargo build --release -p main --locked: PASS.
- The prize from a won game of Mushroom XIII No. 13: NOT RUN (forced act).
- Compared with the installed game: NOT RUN.

## Uncertainty

- The forced run made all thirteen copies run `present_end`, so the rows were given once per copy; in the game only
  the found mushroom runs it. The exe gives again on each call, as the rewrite does.
- The task FUN_1403b0cc0 makes is not traced.

## Verdict

PASS at build and run level (forced act); a won game NOT RUN.

## Next

Win No. 13's game by hand and check the two items and the window.
