# T590 — Event actors drawn again, a turned head seen on screen, the balloon text fallback

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #177. Gate: development of the
event player; no final gate is inferred. Prerequisites: T500 (event opcodes), T580 (look-at). Build identity: a
detached worktree of local `main` at `6147db12`, package 0.1.2, with only this change on top. Source: the selected
Steam KH2FM build (Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t590\`
(`t590-notes.md`, decompiles `out\d1`..`out\d12`, plain Ghidra 12.1.4 headless on the read-only project copy
`ghidra-kh2-t590`, no MCP). Runs and captures: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t590\`.

## Findings

- **Event actors were invisible.** T580's captures showed no faces because no actor was drawn at all: the event
  motion code took the 0x02 placement's scale word as a uniform scale, and the records hold 0 there. The exe's 0x02
  handler (FUN_1402d0bd0) reads only the position and rotation; the scale word is never read. Since T500 every actor
  placed by such a record was drawn at scale 0.
- **The look-at works.** With actors back, the look bone turns the head and its subtree; the log gives 22–36° between
  the animated and the looked head axis at full weight, and the eased ramp in and out (see Checks).
- **A head turn slid the body.** The event player turns an actor about its body's centre (the mean of its skinned
  vertices), so the turned head moved the centre and the whole body a little. The centre is now taken from the pose
  without the look.
- **Balloon text 0x47d3.** A window's text comes from FUN_1403ad9a0: the id without bit 15 is searched in three
  message slots in turn (slot 0 jm.bar, only loaded for the journal; slot 1 sys.bar; slot 2 the current world's file,
  or gumi/title), matching only the low 16 bits of each entry's id. When no slot has it, the window gets sys.bar
  message 0xadc. No installed message file has 0x47d3 (checked with `message_find --id`), and sys 0xadc is the
  placeholder text "FAKE". In tt02 event 204 (and tt06 event 206) that window opens at frame 1 and closes at
  frame 2 under a black fade, and its wait (mode 2) is in the same frame as the opening, so it does not hold: a
  warm-up window nobody reads. The port now does the same search order and fallback.
- tt.bar message 12157 (event 204's second balloon) holds only a window-position code (0x13) and no text, so that
  balloon is empty by the data [D].

## Changes

- `event::actor_motion`: placements (0x02) no longer set the scale; only 0x28 and 0x3A do.
- `main::cutscene`: the body centre for the turn is taken without the look; a `look_at` stderr line every 5 event
  frames while a look holds (actor, bone, eased weight, turn in degrees); `KH2RW_NO_LOOK_AT=1` leaves out the look
  as a test aid.
- `main::cutscene::load`: balloon text from sys.bar first, then the world's file, else sys 0xadc
  (FUN_1403ad9a0).
- `data` examples: `event_census --look` lists every 0x36 record with its actor's model, `--dump <area>:<name>`
  prints one event's records; `message_find --id <n>` matches ids by their low 16 bits, and also reads gumi and
  title.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked --no-fail-fast` | PASS apart from `frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` (58 ticks in 61.9 tick times), the known wall-clock test; it failed alone too in this session while other threads loaded the machine. `source/visual` is not touched by this change. |
| New unit test: a placement with scale 0 leaves the scale at 1 | PASS |
| Look census (`census-look.txt`): 944 records in 244 events | PASS (matches the T580 spec's count) |
| tt04 event 712 frames 880–1640 and tt06 event 206 frames 1175–1760, with and without `KH2RW_NO_LOOK_AT=1` (`fix712`, `nolook712`, `look712b`, `fix206`, `nolook206`, `ab\`) | PASS: actors drawn; Sora's head tilts up at 1580/1640 (pitch -15), Roxas's head turns away at 1700/1760 (yaw -30); after the centre fix only the head differs between the two runs (`ab\ab712b-event-04.png`) |
| `look_at` log (`look102.err`, `look712b.err`): weight eases 0 → 1 over the record's frames and back on release; turn 0 → about 30° | PASS |
| tt02 event 204 (`ev204`): `balloon message 0x47d3 not found; sys 0xadc instead`; frames 1–2 black under the fade; the second balloon opens empty at 110 | PASS for the wiring |
| Turned heads or the 204 window side by side with the game | NOT RUN |

## Uncertainty

- Whether the exe draws event balloons above or below the event fade [U]; here the curtain covers them, so the
  warm-up window is not seen.
- FUN_14014f080(1.0) in the same-frame wait is read as "set game speed 1.0" [I]; the port only skips the hold.
- The exe's same-frame test compares with the latest opening of any window; the port compares with the latest
  opening of the same window [I: equal in the events seen].
- Slot 0 holding jm.bar during an event [U]; jm.bar has no 0x47d3 either way.
- The strong warm halo around actors in the tt04/tt06 captures is the same with and without the look, so it comes
  from the screen passes [I]; not checked against the game.
- The STRUGGLE poster in tt06 reads mirrored in the captures; whether the game's does was not checked.

## Verdict

PASS for the change: event actors are drawn again, the look-at is seen turning heads, and the balloon text follows
the exe's search and fallback. No side-by-side with the game.

## Next

A side-by-side of a look-at shot with the game; the NPC talk look (mode 1); the remaining event opcodes still only
decoded.
