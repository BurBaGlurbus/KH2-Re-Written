# T1086 — An area entry's gifts show their notice (#197)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the field's story entries in the test room; no final gameplay acceptance is inferred.
Prerequisites: T558 (the entries' gifts), T334-T339 (the chests' windows). Build identity: local `main` at
`2adc6b0e` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the
checkout (another thread's uncommitted made-cutscene edits were in the working tree; this change touches none of
their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g197\`, `g197_refs*.txt`: the ring's writers and readers); the run
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\gift2` (log, captures). A throwaway listing of every area entry
with gifts (`area` example, deleted after the run) found al02's.

## What the game does

- FUN_1403a1b60, for each gift of an entry, puts a notice in an eight-entry ring (DAT_142a0f6d8). Each notice
  holds the item's name and description messages and a word of the item's record.
- The chests use the same ring. A small chest pops its notice at once (FUN_1404025c0 -> FUN_1403a1b20 ->
  FUN_140159550).
- FUN_1402cc0b0 runs as an event ends. If the ring is not empty (FUN_1403a1b10), it shows the notices in the big
  chest's window (`dk::TREASURE_EVENT_INFO`, FUN_1401595b0 with the count from FUN_1403a1ad0). Each window shows
  the name and description and waits for the confirm.
- The area loader clears the ring (FUN_14039c860 -> FUN_1403a1b00).

## Changes

- `story_events`: each gift of an entry is noted in a ring of eight (`GIFT_NOTICES`).
  - A field that is up shows the ring's items in the big chest's window (`treasure_events`), and logs
    `story_gift_notice`.
  - An event started from the field holds the ring until the next field's arrival. In the one-window host that
    is the field after the event, where the event's end would show them. An entry whose event does not start
    shows them in the same field.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on `story_events.rs` | PASS |
| `perf-diag` release build | PASS |
| al02 with evt program 1 (`gift-al02.json`, `KH2RW_STORY_EVENTS=1`, `--autoplay`), `gift2` | PASS. The arrival entry gives row 353 (item 120, the Agrabah Map) at tick 1, and its event is not started in the unattended run. At tick 2 the notice shows "Obtained / Agrabah Map / A map of the area." with se000 #10, and closes on the confirm at 300 (#24) |
| The notice after an event's hand-over (one-window host) | NOT RUN |
| The he13 ceremony's two prizes | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The window comes up as the next field arrives, not at the event's last frame. The event part has no field HUD.
- A part started as a process of its own (outside the one-window host) does not see the ring.
- The area loader's clearing of the ring is not built: the ring is emptied by being shown.
- The map item's window shows no picture. Whether the item has none was not checked.

## Verdict

PASS at run level: an entry's gifts show their notice window in the field.

## Next task

The Coliseum prizes' look and flight, and Retry from the repeat-clear list (#197).
