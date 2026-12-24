# T1428: T1277's ten off-walk story flags: four found, six without a reach in this build (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1428 |
| **Gate** | P11 story progression (#189), T1277's open list |
| **Owner** | Claude for burba (story thread, worktree story-189c) |
| **Prerequisites** | T1277 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main at 19c554c9 plus this change, worktree `story-189c` |

## Problem

T1277 left ten story flags whose setters the walk and its room revisits never reach:
- Olympus START2A and 201202_END;
- Hollow Bastion 420_END and Land of Dragons 0x2052;
- Port Royal FREE_OFF;
- Disney Castle FM_NAZO_BTL_READY and FM_NAZO_BTL_CLEAR;
- Timeless River 109_END_B;
- the world map's TT8_CLEAR and HB2_CLEAR.

## Change (development aid: `story_chain::walk_detours` and `story_census --flag-table`)

The walk's own path and `walk` (used by the game) are unchanged.

- **Room revisits go further.** After an entry is recorded, the walk now reads:
  - the room its jump takes the player to, when the jump is a program of the same world (kind 2);
  - then every room of the world, not only the same one, with that flag set;
  - and so on, up to three entries in a row (`DETOUR_DEPTH`).
  A flag first met too deep to follow is followed when it is met again nearer the walk.
- **The other order of the exe's 0x102b rule.** FUN_14039afc0's rule is in `Progress::set`: once
  0x102b (Hollow Bastion 418_END) is set with 0x1822, the next flag is 0x1809 (START2B) when
  Olympus's 0x1865 (201_END) is already set, else 0x1807 (START2A). The walk plays Olympus 201
  first. At that hop, `walk_detours` now also takes the state before it, sets 0x102b, and records
  START2A and the Olympus entries that state opens (`Walk::order_flags`, `Walk::other_order`).
  The census prints them as the class "other order", with the step `o<hop>`.

## Found

| Flag | How | Census step |
| --- | --- | --- |
| START2A (0x1807) | Hollow Bastion's 418 ending before Olympus's 201 (the 0x102b rule) | o455 order rule |
| 201202_END (0x1866) | START2A's script writes he03 = [3, 21, 11]; program 11's arrival entry | o455 he03 [3, 21, 11] 0x0 |
| FREE_OFF (0x2453) | FREE_ON's entry jumps to po09 program 72 (the minigame); quitting it (0x8d) | r1200 po09 [72, 72, 72] 0x8d |
| 109_END_B (0x3421) | Another window's A scene first (105/107/111_END_A write wi04 program 2) | r366 wi04 [0, 0, 2] 0x0 |

On the way, the revisits that T1277 had found (125_In, 212_OUT, NM_EVENT_122_IN, ...) are all still
found, some a hop or two earlier.

## Not reached, and what was checked

- **Hollow Bastion 420_END (hb01 program 92) and Land of Dragons 0x2052 (mu01 program 14).**
  - No flag script writes either program (`--setters 0x8004005c,0x8008000e`).
  - No area script's kind-2 jump names them (`--setters 0x4005c,0x8000e`).
  - The exe's jump redirect FUN_1403a46e0 lands only on:
    - world 2 program 0x7a (the wonders);
    - world 0x12 program 0x40;
    - Hollow Bastion area 0 entrance 0.
  - Neither flag is an operand in the exe (FindScalars: 0x1098 only as a stack offset, 0x2052
    none).
- **Disney Castle FM_NAZO_BTL_READY and FM_NAZO_BTL_CLEAR.** Both hang on FM_NAZO_ON (0x301f):
  - 0x301f's own script writes dc05 program 2, whose arrival entry is READY;
  - dc05 program 21 jumps (0xa1) to dc07 program 68, event 201, then program 67, whose 0x10 is
    CLEAR.

  Nothing found sets 0x301f:
  - no flag script, entry, link-table row or script trap (the census);
  - no exe operand (FindScalars);
  - no direct write to its flag word (RefsTo on 0x1409ab6c0): the words are only read, by
    FUN_14039a980 and FUN_14039ac90, written by FUN_14039afc0, and cleared all at once by the
    routine at 0x140434260;
  - the exe's flag setters that take a value (FUN_1403f0ea0 and FUN_1403f1200, the link table;
    FUN_140434720 and FUN_140434780, traps 0:14; FUN_14039a8e0, set-if) only pass on values from
    data the census reads;
  - no spawn record in any room carries 0x301f in its argument words (a one-off scan of every ARD,
    not kept).
- **World map TT8_CLEAR (0x3c00) and HB2_CLEAR (0x3c0b).** They are set by op 12 in the scripts of
  0x080f and 0x1057. Those two flags have no name and no setter. The checks were the same as for
  0x301f; 0x1057 is not even a 16-bit word anywhere in the exe's data. The world flag of the same
  name, TT8_CLEAR, is on the walk (step 204, trigger 0x08ad).

None of the six is reached in this build from New Game by anything the census reads. The ways
left are a loaded save that already holds them, or a script path the census does not parse.

## Evidence

Private, in `%USERPROFILE%\kh2-story-flags-out`:
- `flagtable25`–`27.tsv` with their `.out` files (27 is the final one).

Private, in `%USERPROFILE%\kh2-story-189-out`:
- `setters3.txt` and the `entries_*.txt` files;
- `gh/r3/`: FUN_1403a46e0, FUN_1403f0ea0, FUN_1403f1200, FUN_140434720, FUN_140434780,
  FUN_14039a8e0, the readers of the flag words, `scalars.txt`, `refs1.txt` and `refs2.txt`.

| | T1277 (flagtable24) | now (flagtable27) |
| --- | --- | --- |
| on the walk | 1101 | 1101 |
| branch of the walk | 24 | 24 |
| room revisit | 14 | 16 (FREE_OFF, 109_END_B) |
| other order | — | 2 (START2A, 201202_END) |
| setter off the walk | 10 | 6 |
| no setter found | 304 | 304 |

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p area -p player --no-deps --all-targets --locked -- -D warnings` | PASS |
| `story_census --flag-table` | PASS (7 m 44 s) |
| A revisit or the other order played in the game | NOT RUN |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Revisits three entries deep and every room of the world are generous. A recorded entry can need
  a door or a condition the census does not model, as T1277 said for one entry deep.
- The other order sets 0x102b on the state before Olympus 201. Its script's writes outside Olympus
  are ignored, because only Olympus is read.
- FM_NAZO_ON gates the Lingering Will's arena in Disney Castle. If the game reaches it, something
  the census does not read sets 0x301f.

## Verdict

PASS for four of the ten, now in the census with how they are reached. NOT RUN for the other six:
no reach was found, and each has its checks listed. FAIL for "every flag 1:1".

## Next

FM_NAZO_ON's setter: trace the Lingering Will's door (dc05) in the exe, or its flag test.
