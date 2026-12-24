# T626 — Drive: a kit rebuild asked before a form change no longer swaps the old kit back over the form

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. No open issue fits (searched the open
list; none covers Drive forms or the test room's kit swaps). Gate: development of Drive forms in the test room; no
gameplay gate moves. Prerequisites: T108/T113 (forms), T573 (the Drive tour), T623 (the crash found). Build identity:
detached worktree from local `main` `504a97c8`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build
15194255), validated each run; the install was only read.

Private evidence (outside the checkout): none beyond the runs; no Ghidra work was needed (the cause is the
rewrite's own kit bookkeeping). Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t626\` (`run.ps1`; `d1`,
`d2`, `d3`, each with `.jsonl`, `.out`, `.err`, `cap-*`; `fmt.txt`, `clippy.txt`, `test.txt`). The crash:
`..\t623\b1-drive-crash.err` / `.jsonl`.

## Cause

Neither a missing clip set nor a key Limit Form lacks. Limit Form's kit has its drive-in (motion 0x35) under
`(DriveIn, armed)`. The panic came from the base kit being swapped back in over the form one tick after the change:

- hb08's captures (`capture_kit` at tick 0, `boss::area_captures`) call `DriveRt::base_kit_changed`, which drops
  every kit and asks for the kit on screen (base Sora, form 0) to be rebuilt (`reweapon = Some(0)`).
- The Drive tour asks for Limit Form at tick 57. When the base rebuild has not landed by then (`b1`: it had not; the
  timing follows the machine's load), the change runs first: `rebuild_weapons` waits while a change runs, the form's
  load takes the loader, and at the change's end (tick 215) `swap_kit` stashes the outgoing base kit, the very one
  the rebuild was asked to replace.
- At tick 216 the still-pending `reweapon = Some(0)` found that stale kit in the stash and swapped it in
  (`keyblade_kit` form 0 in `b1-drive-crash.jsonl`), while Sora was in Limit Form playing `DriveIn`. Base Sora's
  table has no `DriveIn`, so `sora_sounds`' `game.poses[&pose_key()]` panicked. Any of the other indexing sites
  (`test_room.rs` near 15180, `drive_room::present`) would have panicked the same way.

## What the executable does

The exe has no kit to rebuild: the change task makes the new player object from the equipment and area of the
moment (FUN_14040d000), and the weapon-change list replaces weapon objects on the live object. The rewrite's
prebuilt kits are its own bookkeeping, so the fix keeps that bookkeeping consistent instead of hiding the lookup.

## Change

- `test_room::drive_room::finish_change` calls the new `rebuild_met_by_change` after the swap: a rebuild still asked
  for the replaced kit is met (both requests drop every kit built before them, so the incoming form kit already holds
  the new Keyblades, captures and body); the stale outgoing kit is dropped from the stash, and a pending outfit is
  marked on. Logged as `kit_rebuild_met`. A later revert builds base Sora afresh, as any unstashed form loads.
- The `game.poses[...]` lookups stay indexing: a missing key is still a bug to see, not a frame to skip.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS (see `test.txt`) |
| `cargo build --locked --release -p main` | PASS |
| `d1`: hb08 (`area-hb08-01.json`, `--enemy-combat-tour`, `KH2RW_AREA_ENEMIES=1`, `KH2RW_PARTY_COMBAT=1`, `KH2RW_TOUR_DRIVE=3`, `KH2RW_TOUR_DRIVE_FILL=1`, `--frames 900`) | PASS, but the race did not occur: the base rebuild landed at 42, before the change at 57 |
| `d2`, `d3`: the same, two at once (`--frames 600`) so the loads run slower | PASS: both took the race path (`kit_rebuild_met` at 215: asked 0, dropped 0, form 3); Limit Form from 215, no swap back, the limit menu at 491, a limit (698) started at 508, Sora in `Scripted(212)` at 600, no panic |
| A revert after the fix (base Sora built afresh) | NOT RUN (the form outlasts the short runs) |
| A Keyblade change or a place's body asked during a change | NOT RUN (same code path; only the captures' request was driven) |
| By hand; side by side with the installed game | NOT RUN |

## Uncertainty

- The race depends on load timing; `d2`/`d3` provoked it by running two rooms at once, not by a fixed schedule.
- The revert after a met rebuild waits for base Sora's build like a form's first load (about a second here) [I].

## Verdict

PASS for the fix: the Drive tour runs through Limit Form on the path that crashed, with the kit on screen staying
Limit Form's.

## Next

A revert in a short run after a met rebuild; the start of a change while another kit's load holds the loader
(`DriveRt::start_load` replaces it and the replaced load is built again later).
