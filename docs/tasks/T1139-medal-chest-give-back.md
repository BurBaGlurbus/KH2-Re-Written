# T1139 — Port Royal: the medal chest takes Sora's medals back (#163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the enemy script engine's natives in the test room only; no gate moves. Prerequisites: T321 (the medals), T1123
(the natives that still answered 0). Build identity: local `main` at `b96c6fd2` plus this change, Rust 1.99.0 Windows
MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in
the working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\pr1\`, `pr2\`, `pr3.txt`, `pr4.txt`: FUN_140431450, FUN_14040bb00,
FUN_14040b930, FUN_14040bd40, FUN_14040c1f0, FUN_14040b9e0 and their constants); the disassembled `F_CA690_BTL`
script and spawn list in `research\enemy-1to1-20261027\runs-20261031\tools\`; the runs
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\runs\mch1`, `mch2`.

## What was left

#163 (T1123's comment): "`prize_return_ca` (the Grim Reaper medallion) is still 0. It spawns the medallion's prize
return, which the room does not keep."

## What the game does

- F_CA690_BTL is the medal chest in ca01 (battle program 54, map program 92). Its command captures Sora (capture motion
  252). While that motion loops, the chest calls 1:338 each tick with (Sora, the chest, 10) until it answers true.
- 1:338 (FUN_140431450 → FUN_14040bb00) moves up to `n` medals from the first object's count (+0xd1c) to the second's,
  one at a time and at once. It answers true when the giver has none left.
- Each medal taken while the giver's count is odd is also shown as a prize: prize flag 4 (never collected), with
  FUN_14040b930 as its update. It starts at (0, -100, -80) through the giver's matrix. Its landing is the taker's (x, z)
  plus a random 100-wide x and 40-wide z (two draws of the shared stream). Each tick it covers 0.2 of the rest of the
  way in x and z. It rises at 4 per tick, slowing by 0.4 per tick, and is gone once it falls below height 0.

## Changes

- `enemy::traps::medal`: 1:338 `give_back`, which moves the counts and adds the shown medals (`Medal::returning`,
  `Medal::return_tick`). `Medal::back` holds a shown medal's landing. `traps::gimmick` no longer answers 0 for 1:338.
- `boss::medal_tick` flies the shown medals until they land. The periodic `medals` log adds the ones in flight (`back`)
  and the chest's count (`chest`).
- Tour aid `KH2RW_TOUR_MEDALS=<tick>:<n>`: at that tick Sora holds `n` medals and stands 150 in front of the chest.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main` and `-p enemy --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| ca01 54/92, bosses on, `KH2RW_TOUR_RC_MASH=1 KH2RW_TOUR_MEDALS=360:30` (`mch2`) | PASS. The chest's command (442, "Replace") is taken at 384, and captures 252 and 253 play. At 400 Sora holds 0 and the chest 716, up from 652: 30 given by the tour plus 34 Sora picked up on the way. 32 shown medals are in flight, half of 64. A second take at 443 moves the 7 Sora had gathered since (chest 723) |
| `mch1` (taken at 435) | PASS: Sora's 30-plus medals go to 0 the same way |
| The shown medals on screen | NOT RUN in effect: the shots at 398 to 416 face the chest's light, and no medal can be picked out in them |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] Which way the start point's local -z lies: it is taken as behind the giver's facing.
- The prize pool's limit (FUN_1403dc950 refusing a prize ends the call with true) isn't modelled.
- The chest's starting count (652) comes from the room's own setup, which this task did not check.

## Verdict

PASS for the change: the medal chest takes Sora's medals back, as the game's native does.

## Next task

#163: the stealth draw, once the colour's source is known; the Gambler's dice and cards.
