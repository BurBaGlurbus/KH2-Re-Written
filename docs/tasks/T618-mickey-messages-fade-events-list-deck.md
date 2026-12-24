# T618 — King Mickey: his messages, the friends' fade-in, his events seen by scripts, his own list deck

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #187. Gate: development of the
test room's Mickey turn; no final gate is inferred. Prerequisites: T483, T501, T572, T591, T602. Build identity:
detached worktree from local `main` `e304eb4b`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build
15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t618\`
(`t618-notes.md`; decompiles `out\d1`, `out\d2`; the ring's disassembly `out\a2`; `out\dd1.txt`, `out\dd2.txt`;
`out\refs1.txt`). Plain Ghidra 12.1.4 headless on the private read-only project copy `ghidra-kh2-t591`, no MCP.
Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t618\` (`run.ps1`, `run1`/`cap-run1`, `run2`/`cap-run2`,
`fmt-618.txt`, `clippy-618.txt`, `test-618.txt`).

## What the executable does

- **The light's messages.** Mickey's object keeps a three-slot message ring at +0xe18. FUN_14042af30 clears it and
  queues a message, FUN_14042aec0 queues one more; each slot holds the message (FUN_1403ad9a0) and 60 (DAT_1405d6700)
  times 60 (DAT_140623bd4) = 3600 frames. FUN_14042ae10 runs at the end of each of his updates (FUN_140414eb0): with
  no event current (FUN_1403ac220) and the shown message's frames run out (the frame time, 1.0, comes off each frame;
  the times are floats, the decompiler's int casts are wrong), the next queued message goes to the information bar
  (FUN_14017b710 -> FUN_14018dcd0 / FUN_14018deb0); with none queued the shown one is shown again. His making
  (FUN_1404158c0) queues 0xbbc2; the first frame his light is full (+0xe10 still 0) the ring restarts on 0xbbc3, then
  0xbbc4.
- **The friends' fade-in.** FUN_140400440 makes each listed friend anew (FUN_1403c2fc0(objentry, 0, 100, 200, 300))
  and, when the new object's +0x9b8 bit 4 is clear, FUN_1403b7810(+0xa08, 0, DAT_140623a80 = 1.0, DAT_140623bc0 =
  15): alpha 0 to 1 over 15 frames. At the arrival FUN_140400a30(0) takes them off with a ramp of 0 frames, so they
  vanish at once (as the room already did).
- **The current event.** FUN_1403ac220 is DAT_142a11478 != 0. FUN_1403ad2d0 sets it for FUN_1403db2f0 (an object's
  event, Mickey's "00" and "10"), FUN_1403fc7a0 (the game over), FUN_1403fb000 and FUN_1403d8cf0. The scripts'
  `event_is_exec` (1:34, FUN_140430630) reads it.
- **Mickey's deck.** FUN_1404060e0 case 1 hands FUN_1403b19b0 the three rows of DAT_1405cc458 — (0x1c6, selector 1),
  (Pearl 0x1c4, 3), (Attack 1, 4) — the same path as case 3 (Trinity Limit, DAT_142ae9ab0). FUN_1403db140(obj, 1)
  hangs his archive's `comd` image and sequence (types 0x18/0x19) on the menu for mode 1 (FUN_1403b2a90 ->
  FUN_140406390); FUN_1403db100 takes it off when he leaves. FUN_1403b1590 takes the row whose selector's button is
  pressed: for 0x1c6 it sets deck +0xc bit 1, the flag logical bit 8 (0x100, the jump) also sets; other rows run
  their command (FUN_1403b21d0).

## Changes

- `player::mickey::messages` (new): the ring, FUN_14042af30 / FUN_14042aec0 / FUN_14042ae10; 3 unit tests. The
  `DECK` doc now says what 0x1c6's row does.
- `test_room::mickey`: the ring starts with 0xbbc2 at his making, restarts on 0xbbc3 and 0xbbc4 with the full light,
  and runs at the end of his tick; texts come from the place's message table then sys.bar (`boss::mission_text`,
  now public) into the information bar. The friends made anew after the revive fade in over 15 frames
  (`friends_fade`, a system after `party_room::present`: body alpha, the weapon's times its own).
  `event_current` (was the private `event_running`) is FUN_1403ac220 for his events.
- `test_room::mickey_deck` (new): his deck (rows, records, the row taken), his `comd` read at his making, and the
  menu skin while the list deck is drawn.
- `test_room.rs` hooks: the special deck takes his rows (list mode 1, record base 150); the top deck is saved and
  given back around his turn; a row label falls back to the command's own name; the HUD's object skin wears his
  `comd` while his list deck shows; `mickey_friends_fade` on `Game`; the new system's schedule line.
- `test_room::enemy_script`: `HostFacts::event_running`, answered by `BrainEnv::event_running`; set for battle
  actors (`enemy_battle`), the mission script (`boss`) and the summon's script (`summon`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (`fmt-618.txt`, `clippy-618.txt`) | PASS |
| `cargo test --locked` (`test-618.txt`) | PASS (every binary; the `frame_limit` test passed in the full run) |
| New unit tests: the ring waits for the event, repeats, restarts on the full light, shows nothing empty | PASS |
| `cargo build --locked --release -p main` | PASS |
| al03 tour `run2` (`mickey-al03.json`, `--boss-fight --frames 2460 --autoplay`, captures at 400, 520, 2185, 2300, 2418, 2423, 2445; `KH2RW_TOUR_DEFEAT=240`, `KH2RW_TOUR_MICKEY=1`, `KH2RW_ENEMY_BOSSES=1`) | PASS: his `comd` (23 groups) is worn from tick 283 to the revive (2413); the menu is his list deck — his header, the reaction slot, B Jump, X Pearl, A Attack (`cap-run2\test-room-00.png`); 0xbbc2 shows in the information bar when event "00" ends (358; "Fill the Drive gauge to …"); 0xbbc3 at the full light (2172; "Use Healing Light to save Sora", `test-room-02.png`); Sora's menu and art are back at the revive; both friends fade in from 2413 and are full at 2428 (`test-room-04/05.png` show Aladdin see-through, then more solid) |
| `run1` (before his `comd` was read from his own object entry) | The list deck drew on Sora's sheet with empty labels, and the skin was asked for each frame: fixed for `run2` |
| A boss script asking `event_is_exec` during his events | NOT RUN: no al03 script was seen asking; the answer is set |
| The rows taken through the list (Cross for Attack; Square still goes to Pearl before the menu as before) | NOT RUN: the tour presses Triangle and Square only |
| 0xbbc4 (60 s after 0xbbc3) and a message repeating | NOT RUN in a tour (unit tests only) |
| Any of this against the installed game; hand play | NOT RUN |

## Uncertainty and what is not built

- FUN_1403ad9a0's table order is [U]; the room looks in the place's table, then sys.bar, as for missions.
- The weapon fading with its owner is [I] (Sora's first-person fade does the same).
- Deck flag 2 being the jump is [I] from logical bit 8; the jump row adds nothing in the room, since the same
  button raises the room's jump.
- `event_current` counts Mickey's events only. The game over's event (FUN_1403fc7a0), FUN_1403fb000's and
  FUN_1403d8cf0's also make an event current; they are not counted here [not built].
- FUN_1403b19b0's overrides (a row whose command has +7 == 1 takes record 0's command, 0x51 record 2's) are not
  modelled for his deck.

## Verdict

PASS for the change: Mickey's messages show in the information bar at the game's moments, the friends fade in over
15 frames after the revive, scripts see his events through `event_is_exec`, and his own list deck shows on his
`comd` art while he plays. No hand play and no side-by-side with the game.

## Next

#187: the other makers of the current event for `event_is_exec`; a side-by-side of Mickey's turn with the game.
