# T1275: the story walk records the outcomes it passes by (lose, quit, the other answer)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1275 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1274 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 84adc734 |

## Problem

After T1274, 50 story flags still had a setter that the walk never
reached. Most were the other outcome of a step the walk does take:
- a mission lost (MISSION_FAILED 8, or MISSION_EXIT 0xf after a game
  over);
- a minigame quit (0x8d);
- the other answer of a choice;
- the other door of a room.

The walk takes one outcome per step, the win, so these flags never
showed up on it.

## Change

`area::story_chain::walk` now records `Walk::branches`, a development
aid. When the walk takes an entry, it also records each other entry of
the same place and programs that is:
- live, with its own flag clear;
- not the entry it took.

These entries are not taken, so the walk's own path does not change. A
branch shows that the flag can be set from that exact state, by losing,
quitting or choosing the other way at that step.

`story_census --flag-table`:
- has a new class, "branch of the walk";
- shows such a flag's step as `b<hop> <signal>`.

## Evidence

Private, in kh2-story-flags-out:
- `flagtable21.tsv`, `flagtable21.out`.

The walk is the same 1239 hops as census41.

| | T1274 (flagtable20) | now (flagtable21) |
| --- | --- | --- |
| on the walk | 1099 | 1099 |
| branch of the walk | (counted with the next row) | 24 |
| setter off the walk | 50 | 26 |
| no setter found | 304 | 304 |

The 24 branches:
- **Lost missions:**
  - Day 4's Struggle: 406/408_LOSE_L;
  - the four Day 5 wonders: MISTERY_A–D_LOSE;
  - Olympus: ms104a/b_FAILED, 204_LOSE, 206_LOSE;
  - Port Royal: 402_END_L;
  - Pride Lands: the six lm*_failed;
  - Space Paranoids: tr01_ms101_EXIT.
- **The other door or exit:**
  - Hollow Bastion: FM_13TSUURO1/2_CLEAR_OUT, FM_TSUURO1_CLEAR_EXIT;
  - Agrabah: CARPET_05_OUT.
- **The other answer:** Hollow Bastion 203_END (0xa beside 0x9).
- **A medallion result:** Port Royal ca15_ms_ht (0x11).

The 26 left, which T1276 onward take up:
- 105_END_L, REAL_TT_FREE;
- Hollow Bastion 202_ON and 420_END;
- Beast's Castle 212_END;
- Olympus START2A, 201202_END, 125_OUT/In;
- Agrabah 212_END/212_OUT;
- Land of Dragons 0x2052;
- Port Royal FREE_ON/OFF;
- Disney Castle MINNIE_CANCEL and FM_NAZO_BTL_READY/CLEAR;
- Timeless River 105_END_A, 107_END_A, 109_END_B, 111_END_A;
- Halloween Town NM_EVENT_122_OUT/IN;
- the world map's TT8_CLEAR and HB2_CLEAR;
- EH_LASTBOSS_RESET.

## Checks

| Check | Result |
| --- | --- |
| rustfmt on the changed files | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| full test suite | NOT RUN (owner's rule) |
| A losing run in the game for each branch | NOT RUN here. t118b (T1271) lost TT12_WORK_BOX and set MISTERY_A_LOSE through signal 15, as the branch at b118 says |

## Uncertainty

- A branch records only the entry's own flag. What follows from it, such
  as the retry place after a loss or the scene after the other answer, is
  not walked.
- A sibling entry being live is the walk's reading of the area script. A
  lost mission also needs the game-over and Continue path to reach that
  entry, and game runs have shown that only for MISTERY_A.

## Verdict

PASS for the census: 24 of the 50 are reachable as the other outcome of a
walk step. FAIL for "every flag 1:1": 26 remain.

## Next

The 26 one-offs, then Day 2's jobs in the game.
