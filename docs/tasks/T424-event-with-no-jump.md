# T424 — An event with no jump gives the field back and raises 0x4c

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("yes do all of that", keeping #25 open to finish it). Issue #25 (events with no jump). Gate: development of the story in the test room; no final gate is inferred.
Prerequisites: T364-T368, T423. Build identity: branch `issue-25-no-jump` from local `main` at `8c9cffe` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\issues-20261101\events\events-spec.md` §2.2-2.3, `ard_tt.txt` (tt04 program 76); runs `n1`, `n2` under `%USERPROFILE%\kh2-issues-out\i25\`.

## What the executable does

When an event's thread ends with jump kind 0, FUN_1403ac750 state 9 gives the field back in place: Sora is where he was and nothing reloads. If the event's `evtp` row has flags bit 0, which marks an event that took the field over, the thread task FUN_1403ac000 counts it (`DAT_142a11480`) and raises signal 0x4c. An entry waiting on 0x4c carries the chain on. With no target, FUN_1403a46e0 still runs the entry's reset kind (FUN_1403a5650). Tt has six such events, all mode 129. In tt04 program 76, signals 9, 10 and 11 play 110a, 110b and 110c (with reset kind 3), and their end raises 0x4c, whose entry plays event 110 and jumps to program 77.

## Changes

- `story_events`: an entry with an event and no jump is now playable (field-holding modes only, as before). The event program is started as usual and given `--resume x,y,z,yaw`, Sora's place. The entry's reset kind runs as the event starts.
- `cutscene` passes `--resume` on to the room it starts as `--story-resume`.
- The room's first arrival after `--story-resume` puts Sora back where he was and raises 0x4c in place of signal 0. The rewrite reloads the room where the exe never left it.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS apart from the wall-clock test `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time`, which failed in the full run and once in three reruns while other programs ran on the PC; `source/visual` has no change here |
| Unit tests `a_resume_place_reads_four_numbers`, `the_jump_fade_word_picks_the_fade_out_and_the_arrival` | PASS |
| tt04 program 76 with `KH2RW_STORY_EVENTS=1` and `KH2RW_TOUR_SIGNAL=120:9`, release (`n1`) | PASS: signal 9 fired the 110a entry (flag 0x821, no jump) and asked for event `tt:4:110a` with Sora's place as `resume` (an unattended run stops at the hand-over) |
| The same room with `--story-resume` at that place (`n2`) | PASS: Sora back at (-1027.6, -10, -842.5); 0x4c raised at tick 2 picked the signal-76 entry, event `tt:4:110` towards tt04 program 77 |
| The event program handing `--story-resume` on in one chain | NOT RUN: unattended runs stop at the hand-over |
| Against the installed game | NOT RUN |

## Uncertainty

- The field reloads at Sora's place instead of staying up. The area's objects and enemies start fresh [I].
- The reset kind runs as the event starts, not as it ends [I].
- Events over a running field (`evtp` bit 0 clear) still don't play.

## Verdict

PASS for the chain through an event with no jump.

## Next

#25: events over a running field, jump kinds 5 and 6, kind 4's special targets.
