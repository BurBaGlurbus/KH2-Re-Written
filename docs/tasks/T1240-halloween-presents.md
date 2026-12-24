# T1240: Halloween Town's presents (NM00_MS202) play through

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1240 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1239, T709 (item boxes) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 84cfba9f |

## Problem

T1211 skipped NM00_MS202 (story step 762). The mission script's trigger
10 does three things:

- On signal 0x50 it subtracts the signal's argument from count 0.
- On signal 0x51 it adds the argument.
- On 0x7b (COUNTMAX) it completes the mission.

Four Heartless in the square (M_EX200_NM, set `b_99`) each carry one
present (spawn byte +0x31, already read into +0xd20). Nothing in the
rewrite raised 0x50 or 0x51. The Heartless died with their presents,
and the count stayed 0.

What the exe does:

- FUN_1403f8310(obj, n) drops up to `n` of the object's presents (+0xd20).
  - Each one is FUN_1403df930(0x883, place, 0), a `PRIZE_BOX_NM`.
  - When the object is the leader (+0x6c8 bit 7), it raises 0x50 with
    the number dropped.
- It is called in two places:
  - From BTLOBJ's reaction, FUN_1403d2fe0 case 4 (a blow), and from
    `enemy_exec_damage_blow` (FUN_1403d3f50), with 1. On Sora this
    costs him a present.
  - From the death handlers FUN_140419b40 and FUN_140419ec0 (dead mark
    set, FUN_1403baa80 false), with the whole count, alongside the
    medals.
- FUN_1403f8770 is the box class's take. For object 0x883 it raises 0x51
  with 1 (`mov edx, 1` at 1403f87a4) when the taker is the leader. It
  then adds 1 to the taker's +0xd20, in place of giving an item. The box
  then flies to the taker like an item box.

## Change

- `source/game/player/src/enemy_prizes.rs`: `PRESENT_BOX` (0x883),
  `ItemDrop::present` and `is_present`. A present falls as an item box
  does.
- `source/game/enemy/src/world.rs`: `Teamwork::presents`. It holds Sora's
  count (+0xd20) and the blows he took that are waiting to drop a
  present.
- `source/main/src/test_room/enemy_battle_hits.rs`:
  - A counted hit of reaction class 4 on Sora notes a blow.
  - A defeated script fighter lets its presents fall at its place (a
    `presents_fall` log line).
- `source/main/src/test_room/enemy_script.rs`: `take_presents`.
- `source/main/src/test_room/prize_room.rs`:
  - Each noted blow drops one present from Sora, if he has one, and
    raises 0x50 with the number dropped (`presents_lost`).
  - A present Sora takes raises 0x51 with 1 and adds to his count
    (`presents_taken`). It flies to him without giving an item or
    showing a name.
- `source/main/src/test_room/item_drop_view.rs`: draws `PRIZE_BOX_NM`
  for a present.
- `source/main/src/test_room/enemy_battle_tour.rs` [tour setup]: with
  `KH2RW_TOUR_FETCH` set, Sora steps onto the nearest box resting on the
  ground.

## Steps

1. Disassembled the NM00_MS202 mission script.
2. Read the signal names in `dbg/signal.bin`: 0x7b is COUNTMAX. 0x50
   and 0x51 have no names.
3. Headless Ghidra:
   - XrefDecomp of FUN_1403aabe0 (who raises 0x50 and 0x51), then of
     FUN_1403f8310 and FUN_1403d3f50.
   - DecompAt of FUN_1403f8950, FUN_1403f8170, FUN_1403b5cb0 and
     FUN_1403d3f50.
   - Disasm of FUN_1403f8770.
4. Ran story step 762 (combat tour): n762a and n762b before the change,
   n762c to n762e after it.

## Evidence

Private, outside the checkout: `kh2-story-flags-out/runs/n762a` to
`n762e`, `kh2-story-flags-out/gh/xraise`, `xdrop`, `xblow`, `decf895`,
`dis8770`.

- n762b (before): all seven Heartless died (DEAD_ALL at 4454). Counts
  stayed `[0,0,0]` to tick 6000.
- n762e (after, 7500 frames):
  - The carriers' presents fell when they died.
  - Sora took them, lost some when knocked down, and took them back.
  - Count 0 reached 4 and COUNTMAX completed the mission (code 7) at
    3749.
  - Story signal 7 for nm00_ms202 at 4749 took the field jump to 14/1.
  - Tour settings: `KH2RW_TOUR_DAMAGE=400`, `KH2RW_TOUR_KEEP=120`,
    `KH2RW_TOUR_FETCH=1`.
- n762c (6000 frames) is the same play. Its run ended while the end
  was still waiting.
- n762d (a debug build, since removed): the 1000 ticks between the end
  and the signal are the mission's boss overlay. It is 500 frames, at
  0.5 frames a tick. With flags 0x171 (bit 0x40), the end has no clear
  overlay (state 4), and state 4 waits for that overlay to finish.

## Checks

- `cargo clippy -p enemy -p player -p main --all-targets --locked -- -D
  warnings` in a clean worktree of 84cfba9f plus this change: PASS.
- `rustfmt --check` on the changed files: PASS.
- `cargo test`: NOT RUN.

## Uncertainty

- Where a present falls from: FUN_1403b5cb0 gives the object's place
  through FUN_1403bee60. Here it is the object's position, 20 up, as a
  kill's prizes use.
- The box's scale (+0xbb4) and heading on the FUN_1403df930 path are
  taken as 1 and 0. FUN_1403f8170 sets them only for item boxes.
- Area point 696 (kind 5) places one more `PRIZE_BOX_NM`. The rewrite
  does not make kind-5 points' objects, so it is not there. The count's
  maximum was reached with the four carried presents.
- The blow drop is noted on Sora's hits from fighters' windows
  (`sora_takes_hit`). Blows from other paths (traps, script attacks
  that `enemy_exec_damage_blow` sends to Sora) do not drop a present.
- FUN_140419b40's gate FUN_1403baa80 was not read. A fighter's
  `defeat_reward` stands in for its dead mark.
- The medals that the same death handlers drop (FUN_14040b5a0 with
  +0xd1c) are not added here. Port Royal's scripts scatter them.
- Whether a 500-frame boss overlay belongs to a mission with no boss
  was not traced. The rewrite plays the overlay the mission names.

## Verdict

PASS for the test run. P11 is not advanced.

## Next

Halloween Town NM10_MS203 (steps 766/767).
