# T644 — King Mickey: every maker of "an event is playing", the override records on his deck rows, the message search order

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #187. Gate: development of the
test room's Mickey turn; no final gate is inferred. Prerequisites: T483, T602, T618, T622. Build identity: detached
worktree `kh2-pass3-b` from local `main` `8855460f`, package 0.1.2. Source: the selected Steam KH2FM build (Steam
build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t644\`
(`gh.cmd`, `batch*.cmd`; decompiles `out\d1`..`out\d3`; disassembly `out\a3`, `out\a4`; references `out\refs1.txt`..
`out\refs3.txt`; the sys.bar path string `out\dd1.txt`; logs `logs\`), and T618's `t618\out\d1`, `t618\out\d2`. Plain
Ghidra 12.1.4 headless on the read-only project copy `ghidra-kh2-t591`, no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t644\` (`run-al03.ps1`, `al03.jsonl`, `cap-al03\`); checks shared
with T643 in `..\t643\` (`test-full.txt`, `cargo-fmt.txt`, `cargo-clippy.txt`).

## What the executable does

- **One slot holds the current event** (DAT_142a11478; FUN_1403ac220 reads it for `event_is_exec`). FUN_1403ad2d0,
  and FUN_1403ac350 inline, end the event there and put a new one in; FUN_1403ac0e0 (area exit, FUN_14039c800),
  FUN_1403abe70 and the event task's end (FUN_1403ac000, once FUN_1403ac750 says it has played) clear it. Its makers,
  each a camera event built by FUN_1403abdc0:
  - FUN_1403db2f0 (kind 0xb): an object's event: Mickey's "00" / "10", a big chest's opening (T618).
  - FUN_1403fb000: a mission's overlay, with nothing made when the mission has none. Its callers are FUN_1403a3fd0
    (the mission's load: the start event, mission +0x68), FUN_1403a41e0 (the mission's end: the dead boss's, +0x98),
    FUN_1403a35c0 / FUN_1403a43e0 state 3 (the clear's or the completion's, +0xc8, from FUN_1403f4b10(1 or 2) when
    the mission names none) and FUN_1403a3800 (failure, +0xf8, then the game over through FUN_1403fcb10 /
    FUN_1403fcad0).
  - FUN_1403fc7a0 (kind 0xf), the game over, given an object: the battle file's first camera (FUN_1403f4b10(0),
    `re_gameover-0a`) on it. Sora's fall (FUN_1403fcd20 from FUN_140404d60) gives him; FUN_1403fcb10 (mode 1)
    gives none.
  - FUN_1403d8cf0 (kind 0xb), trap 2:50 (FUN_140432f00, `limit_camera_start`): a limit's camera, the type-22 entry
    of the limit's file its four-character name packs (FUN_1403a6480(file, 0x16, name)), the screen shake when its
    third argument is positive.
  - FUN_1403ac350: an area entry's event (FUN_1403f60d0 from FUN_1403aabe0's signals, FUN_1403f6280): the story
    events, which the room plays in the event player, not in the field.
- **Override records on a special deck's rows** (FUN_1403b19b0, which builds Mickey's deck from DAT_1405cc458 as it
  builds Trinity Limit's): for each row, a command whose byte +7 (the row icon) is 1 (the Attack kind) takes record
  0 (FUN_1403b2660(deck, 0)), else command 0x51 (Limit) takes record 2. A record that holds a command puts it in the
  row with the record's target (+0xc) and its +4 byte, and the row is marked overridden (+0x14 |= 1); an item
  command (+2 == 3) whose record's +4 is 0 gets row state 6. So Mickey's Attack row shows whatever record 0 holds (an
  enemy script's or a limit's `command_override` on record 0); his other two rows are never overridden.
- **The message search order** (FUN_1403ad9a0): three slots, 0x10 apart from DAT_142a11660 (+8 the table), searched
  0, 1, 2 for `id & ~0x8000`, then sys.bar's 0xadc. FUN_1403adbc0(name, slot) fills a slot from FUN_1403adb30's path
  (0x64 gumi, 0x65 jm, 0x66 title, else the world's code). Slot 1 is sys.bar, filled once at boot (FUN_1403ade10,
  "msg/%s/sys.bar" at 0x1405c4d20, from FUN_14039caf0); slot 2 is the world's file (FUN_14039ca10, world byte
  0x140717008), or gumi / title in those modes; slot 0 is jm.bar only while the journal has loaded it
  (FUN_1402f42a0, FUN_1402f5a40, FUN_1402f4bc0; freed by FUN_1403ad960(0)). In the field sys.bar comes first, then
  the world's file — the opposite of what T618 used.

## Changes

- `test_room::current_event` (new): FUN_1403ac220 for the room: Mickey's event, a big chest's camera, a mission
  overlay (start, boss, clear, completion), the game over's death event and a limit's camera. A limit's camera holds
  for its EndFrame (the limit file's type-22 entry), a new one taking the slot. Changes of the current event are
  logged (`current_event`, with the makers that hold it). Unit tests.
- `test_room::mickey::event_current` (what `event_is_exec`, his update and his messages read) now asks
  `current_event`. Hooks: `Game::current_event`; its tick after Sora's (`test_room.rs`); the game over sets its flag
  while the death event plays (`game_over.rs`); `party_limit.rs` starts the limit camera on `limit_camera_start`
  (`limit_camera_event` logged); `boss::Mission::overlay_running`.
- `test_room::mickey_deck`: `override_record` / `overrides` (FUN_1403b19b0); `test_room.rs` puts record 0's and 2's
  commands (a party limit's, a summon's or an enemy script's, as the main deck reads them) into his rows. Unit tests.
- `boss::mission_text` (Mickey's messages and the mission's objective): sys.bar, then the world's file, then sys.bar's
  0xadc (`message_files`, `MESSAGE_FALLBACK`). Unit test.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked --no-fail-fast` | PASS (every binary); new: the limit camera's hold, an unknown camera, the row overrides, the message order |
| `cargo build --locked --release -p main` | PASS |
| al03 tour (`al03`, `--boss-fight --frames 2460`, captures 300 / 400 / 2185; `KH2RW_TOUR_DEFEAT=240`, `KH2RW_TOUR_MICKEY=1`, `KH2RW_ENEMY_BOSSES=1`) | PASS: the current event goes on at 33 with the mission's start overlay and stays on through the fall (240), the game over and Mickey's arrival, going off at 358 when "00" ends (the start overlay had not ended by the fall: the field stood still from 255, its frame at 143; which maker held it in between is not logged); 0xbbc2 shows then, 0xbbc3 at the full light (2172), both found; his menu is D-Charge, Jump, Pearl, Attack (no record 0 in al03, so no override); the Lords act as in T618's run (27 actions and 31 hits against 29 and 32) |
| A limit's camera making the event current in a run | NOT RUN (unit tests only; no limit tour) |
| An override shown in his Attack row in a run | NOT RUN (no al03 script writes record 0) |
| Against the installed game, by hand | NOT RUN |

## Uncertainty and what is not built

- A script's own object camera (1:157 / 1:164 / 1:219) still counts only in its own script world, not for the
  others [not built]; the mission's failure overlay (+0xf8) is not read [not built]; the limit's camera itself is
  not played, only its time held.
- Limit Form's `limitform` cameras: its LoadedLimit has no type-22 entries here, so trap 2:50 there holds nothing.
- One slot in the exe: a new event ends the old one. The room ORs its makers instead; the overlap only matters
  if an ended event's own end work was traced, which it is not [I].
- The record's target (+0xc) and +4 byte, and the item row's state 6, are not modelled for his rows.
- Each message slot's file is the US one, as the room's other text.

## Verdict

PASS for the trace and the change: every maker of the current event is known and the room counts all but the
scripts' own object cameras across worlds; Mickey's Attack row takes record 0 the game's way; field messages are
looked for in sys.bar before the world's file. No hand play, no side-by-side.

## Next

#187: object cameras across script worlds; a side-by-side of Mickey's turn with the game.
