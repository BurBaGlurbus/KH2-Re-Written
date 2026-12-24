# T602 — King Mickey: his events, Sora's body under him, the friends after the revive, his abilities

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-12, briefed by the coordinator for burba's issue pass. Issue #187. Gate: development of the
test room's Mickey turn; no final gate is inferred. Prerequisites: T483, T501, T572, T591. Build identity: detached
worktree from local `main` `22bd9d56`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255),
validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t602\`
(`t602-notes.md`; decompiles `out\d1`..`out\d10`; `out\refs1..5.txt`; `out\dd1.txt`, `out\dd2.txt`; the decoded events
`out\ev00.txt`, `out\ev10.txt`, `out\ev20.txt`; a file_dump of `03system.bin` in `data\`). Plain Ghidra 12.1.4
headless on the private read-only project copy `ghidra-kh2-t591`, no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t602\`.

## What the executable does

- **Event "10" at the revive.** FUN_1403db2f0(mickey, "10", sora) takes the type-22 entry "10" of Mickey's own
  archive (P_EX200.a.us, `re_p_ex200-10`) and makes it the current event (FUN_1403abdc0 kind 0xb, FUN_1403ad2d0).
  With an object given, FUN_1403ad270 bases it on that object (FUN_140406bc0 state 3 for camera type 2: its matrix
  once, then its place), as the mission overlays are. The event is a camera only: 140 event frames, one camera, the
  map's camera collision, and op 0x31 at the end (back to the field camera). 03system `evtp` row 0xb has flags 0x6c:
  no control-off bits and no HUD change, so the player keeps control. Mickey's update offers no light command (0x1c7)
  while an event is current (FUN_1403ac220); the revive's offer has no such test.
- **Mickey's init.** YS::MICKEY's slot 1 (FUN_140414e30, the init as YS::SORA's FUN_140405630 is) plays his motion
  0xbf (blend 0) with 0 behind it and starts his event "00" on himself (38 frames, a camera and a 15-frame white
  fade-in, `re_p_ex200-00`). It also calls FUN_1403db140(mickey, 1): his archive's `comd` image and sequence for the
  command menu (FUN_1403b2a90).
- **Sora under Mickey.** Sora's object is never unloaded: FUN_1404158c0 captures it into Mickey's slot 0xfc with
  blend 0 (FUN_1403c6cc0), and FUN_140416100 plays slot 0xfd on the same object. Mickey's object is loaded while
  the prompt is up (FUN_140415880, game-over step 4).
- **The friends after the revive.** FUN_140400a30 lists the friends it fades out. FUN_1403a5650(10) fills every
  record's HP and MP and keeps that list. When Mickey's object is freed (his slot 0, FUN_140414dd0, after
  FUN_1403b4700 marks him gone at the hand-back), FUN_140400440 makes each listed friend anew from its record
  (FUN_1403c2fc0 -> FUN_1401b06e0): standing, not knocked out, round Sora 200 to 300 out, facing him, fading in over
  15 frames.
- **Mickey's abilities.** FUN_1403c1d90 -> FUN_1404014a0 on his record: his gear's rows, then his equipped slots.
  His plrp new-game row holds two equipped ids, 0xa3 (Air Combo Plus) and 0x8a.

## Changes

- `test_room::drive_room`: `DriveRt::prefetch` builds base Sora's kit with a body worn (or none) off the main thread;
  `set_outfit` takes a fitting one as its load; a capture change drops it. `place_returning` is FUN_140400440's
  placement, shared with the form revert. The kit models' actor is an `Arc`. Mickey's new-game record takes the
  plrp row's ids (`fill_new_game`, a unit test).
- `test_room::mickey`: his kit is built from the roll and swaps in at the arrival; his init plays motion 0xbf and
  event "00"; Sora's body is drawn lying in slot 0xfc for the whole turn (`Lying`, `present`, a second body skinned on
  the GPU like his own); Sora's kit is built ahead during the turn, so at the revive his own body is back and the
  stand-up starts on the same tick; event "10" plays on Sora; the friends are made anew, standing at full HP and MP
  round Sora; Mickey's abilities stand in Sora's while he plays; no light offer while his event runs. Tour aid: an
  `--autoplay` run with `KH2RW_TOUR_MICKEY=1` opens no camp.
- `test_room::boss`: `Overlay::follow`, `is_running`, `fade`. The room's camera takes Mickey's event camera after a
  mission overlay's; the screen fade draws its fades.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` (`clippy-602.txt`, `build-602.txt` in the run folder) | PASS |
| `cargo test --locked` (`test-602.txt` in the run folder) | PASS (the `frame_limit` test passed in the full run) |
| New unit test: the new-game ids into items and ability slots | PASS |
| al03 tour, log only (`run2.jsonl`: `mickey-al03.json`, `--boss-fight`, `--frames 3400`, `KH2RW_TOUR_DEFEAT=240`, `KH2RW_TOUR_MICKEY=1`, `KH2RW_ENEMY_BOSSES=1`) | PASS: Mickey's kit is on at the arrival tick (282, was 334 in T591); abilities 163 and 138; motion 0xbf and event "00" (282 to 358); at the revive (2713) Sora's kit was built ahead, the stand-up starts the same tick, event "10" runs 2713 to 2993, both friends come back at full HP |
| al03 tour with captures (`run3`/`cap3`, `run5`/`cap5`, `run6`/`cap6`, `--autoplay`; the last two with no camp) | PASS: Sora lies on the floor while Mickey plays (`cap3\test-room-05.png`); the arrival camera looks over Mickey at Sora (`cap3\test-room-03/04.png`) with the white fade (`cap3\test-room-02.png`); one tick after the revive Sora's own body stands up (`cap6\test-room-02.png`); the revive camera circles him and ends behind him (`run5.jsonl` `mickey_event_camera`); Goofy and Aladdin standing after it (`cap5\test-room-06.png`) |
| The look of both events, the lying body and the friends' return against the game | NOT RUN |

## Uncertainty and what is not built

- Event kind 0xb's task flag 2, the callback's states 1 and 2 (FUN_1403ac630) and op 0x31's mode-0 camera return
  are [U]; here the field camera takes over at the end frame. The event's `Start` fade-in is not drawn, as for the
  mission overlays [I].
- Slot 1 is taken to be Mickey's init by its likeness to YS::SORA's [I]; it runs once his kit is on.
- The friends come back on the hand-back's tick [I: the object list frees Mickey on its next pass]; their 15-frame
  fade-in is not drawn (the room has no member fade).
- Without a kit built ahead (a capture change late in the turn) the stand-up still waits for the rebuilt kit.
- The lying body is drawn only when Sora fell as base Sora with no other body worn; it is presentation only (not
  hit, not a target) [I].
- Not built: Mickey's list-deck art. FUN_1403db140(mickey, 1) gives the command menu his `comd` (a 23-sequence
  layout for deck mode 1); the room's whole-menu skin cannot draw it (tried: it indexes past the sequence), so it
  needs the list deck path. Also not built: scripts seeing Mickey's events through `event_is_exec`, the light's
  messages.
- The mid-run Pearl presses were refused for MP in the log-only run: with Mickey on from the arrival tick, the tour's
  early presses spent his MP sooner than in T591.

## Verdict

PASS for the change: events "00" and "10" play on Mickey and Sora; Sora's body lies under Mickey and his own body
is back for the stand-up on the revive's tick; the friends come back standing with full HP and MP; Mickey's own
abilities apply. No hand play and no side-by-side with the game.

## Next

Mickey's list-deck art (deck mode 1 with his `comd`); scripts seeing his events (`event_is_exec`).
