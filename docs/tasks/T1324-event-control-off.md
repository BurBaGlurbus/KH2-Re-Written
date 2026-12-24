# T1324: Scripts turn control off for an event, and Luxord keeps it off past one

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (enemy script services the rewrite dropped). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T1321; the control-off bits of `enemy::world` and `current_event`. |
| **Build/source identity** | local main after 495602fd; installed Steam KH2FM PC exe. |

## What the executable does

- `event_control_off` (trap 1:293, FUN_140430670) calls FUN_1403bf2c0(0) and FUN_1403bf2c0(1): control bits 0 and 1
  off in DAT_142a171e8, as an event's start (FUN_1403ad2d0) does. F_AL030 calls it before `signal_call` 10 or 11.
- `event_continue_control_off` (4:56, FUN_1404334a0) sets bit 0x20 on the current event's record (DAT_142a11478;
  nothing when no event is current). An event's end (FUN_1403acde0) turns bits 0 and 1 back on (FUN_1403bf2e0) only
  when that bit is clear.
- Luxord (B_EX150, B_EX150_LV99) turns bit 0 off (1:42), sets 4:56 when an event is running (1:34), and turns bit 0
  back on (1:43) after his dice turn.

## Changes [Rewrite]

- `enemy::traps::state`: 1:293 sets bits 0 and 1 through the world's control bits; 4:56 marks the current event
  (`enemy::world::continue_control_off`). Both were forwarded to the host, which did nothing with them.
- `current_event::tick`: at an event's start the mark is dropped (a new record); at its end a marked event leaves
  bits 0 and 1 off.

## Checks

- cargo clippy -p enemy --locked -- -D warnings: PASS. cargo build --release -p main --locked: PASS.
- A run with F_AL030 or Luxord's dice turn during an event: NOT RUN.
- Compared with the installed game: NOT RUN.

## Uncertainty

- The record's +2 bit 3 at the start is still taken as clear (as before).
- If an F_AL030 signal does not start an event in the rewrite, Sora stays without control until one ends, as in the
  exe when no event follows.

## Verdict

PASS at build level; the behaviour NOT RUN.

## Next

The Luxord fight with his dice turn during an event, and the room that places F_AL030.
