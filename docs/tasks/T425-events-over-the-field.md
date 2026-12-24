# T425 — Events over a running field play, and their end raises nothing

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("yes do all of that", keeping #25 open to finish it). Issue #25 (events over a running field). Gate: development of the story in the test room; no final gate is inferred.
Prerequisites: T424. Build identity: branch `issue-25-over-field` from local `main` at `d94d3d7` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\issues-20261101\events\events-spec.md` §1.5 and §2.3; the ARD entry dumps `%USERPROFILE%\kh2-ev25\ard\ard_*.txt` (every world).

## What the executable does

An `evtp` row whose flags bit 0 is clear (modes 11 to 15 and 17) plays over the running field: FUN_1403ac750 goes straight to state 4 without freezing it. When the event ends, FUN_1403ac000 raises 0x4c only for a row with bit 0 set, so such an event's end raises nothing.

A census of every installed ARD's event entries finds no entry with one of those modes (`mode & 0x3f` is 2, 1, 8, 3, 19, 9, 18, 6, 5 or 4). The modes reach the field only through other callers of FUN_1403ac350, which aren't traced.

## Changes

- `story_events`: an entry with an over-the-field event is no longer left unfired. It plays like the others [I]: the field stops while the event program runs and comes back in place. `--story-resume` gains a fifth number saying whether the end raises 0x4c, which is 0 for these.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS apart from the wall-clock test `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time`, which fails in full runs on this PC while other programs run; `source/visual` has no change here |
| Unit test `a_resume_place_reads_four_numbers` (now also the five-number form) | PASS |
| An over-the-field event in a run | NOT RUN: no installed ARD entry has one |

## Uncertainty

- In the game the field keeps running under such an event, and here it stops [I]. Doing that needs the event player inside the room.

## Verdict

PASS for the rule; no installed entry exercises it.

## Next

#25: jump kinds 5 and 6, kind 4's special targets, a whole chain played through.
