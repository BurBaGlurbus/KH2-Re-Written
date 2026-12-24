# T1264: the story walk takes the chains the game offers, then goes on after the ending

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1264 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1263 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after f9062c2f |

## Ask

Stage B of the owner's "all flags and story 1:1": close the gaps the T1263
census shows, biggest groups first. The census showed that the walk
(`area::story_chain::walk`, the census example and the F3 Story chain
page) guessed 13 flags itself. Because of those guesses it skipped Timeless
River, the Agrabah, Pride Lands and Space Paranoids second visits, Hollow
Bastion's last part and Twilight Town's Day 4 Struggle. It also stopped at
the ending.

## What changed

`source/game/area/src/story_chain.rs`:

- **No guess before the world map.** Before, the walk guessed the
  world's first unset flag ahead of the world map. Now it looks at the
  world map first, without guessing:
  1. a flagged entry still waiting in the world being left (Hollow
     Bastion's 601–607 talks, open only between its 507 and 516);
  2. a world whose landing or another area fires on arrival;
  3. a world with an entry waiting on a signal.

  Only then does it guess a flag. Disney Castle 108 now sends Sora back
  to Merlin (hb13, 802). Merlin's flag script writes dc04's event program,
  and 109/110 and Timeless River follow.
- **Final chain last.** Once eh's START (0x4800) is set, Twilight Town
  and eh go after every other world. Their chain runs to the ending, and
  the Pride Lands and Space Paranoids second visits and Hollow Bastion's
  last part come before it.
- **Failed missions last.** An entry waiting on MISSION_FAILED (signal 8)
  ranks after every other entry. The walk wins Day 4's first Struggle
  match (406_END_L) instead of taking the loss branch.
- **Port Royal medallions.** When the area that picks the last of a
  mission's own results also waits on MISSION_COMPLETE (signal 7) with an
  unset flag, the walk takes that entry instead. Port Royal's six
  medallion areas each raise 0x11; the one collected last raises
  mission_success (0x403d). ca05's 213 then fires and the second visit
  ends (216).
- **After the ending.** A kind 5/6 jump no longer stops the walk. It
  applies the clear that FUN_14039ac40 writes: flags 0x4848 and 0x4849,
  and the place eh18 entrance 99, the same values `main::ending` writes.
  The walk then goes on from there and guesses no flag. It reaches the
  Cavern of Remembrance, the Absent Silhouette and Data rematches (all
  the `FM_*_RE_CLEAR` flags), Roxas's mushroom, and the replays and
  minigames that are still open. `Walk::ending` holds the hop count at
  the ending.

`source/game/area/examples/story_census.rs` prints the hop where the
ending falls.

This is a development aid, not a game rule. No game behaviour changed.
Every `KH2RW_STORY_STEP` number after hop 300 now names a different hop.
Earlier step recipes must be read against a fresh census.

## Evidence

Private, outside the checkout:
- `kh2-story-flags-out/census14.txt` … `census21.txt` (walk listings);
- `flagtable5/6/8/9.tsv` (flag tables);
- `runs/tr802.*` (the game run).

| | T1263 (f9062c2f) | now |
| --- | --- | --- |
| hops | 816 | 1060 (the ending after 926) |
| story flags ever set on the walk (`--flag-table`) | 838 | 974 |
| story flags set at the walk's end | 805 | 954 of 1453 |
| flags the walk guessed (set itself) | 13 | 1 (0x0835, Day 2's job total) |
| setter exists, walk never reaches it | 308 | 173 |
| no setter in data or exe | 307 | 306 |

What is still off the walk (173), by group:
- Pooh's pages: po 49. FUN_14039aa80 needs the Torn Page item; the walk
  models no items.
- Atlantica: lm 47. FUN_14039a9c0's song rules.
- Coliseum cups: 8. Their programs 189–196 are entered from the cup
  menu, not from an entry.
- Twilight Town job counts: 5. Traps 0:14 in the TT06 mission scripts.
- Port Royal ship stages: 4. FUN_1403a5330, on entering an area.
- A few one-off branches: lose and fail entries, _OUT window closes, and
  the lone exe rule 0x1807.

The flag a medallion area sets when it is the last one collected (0x403c
here) is now off the walk. The walk raises mission_success there instead
of 0x11. Whether the game raises both is not known.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on both files | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| census walk and `--flag-table` on the installed data | PASS (counts above) |
| `cargo build --release -p main --locked` (private worktree, same `story_chain.rs`) | PASS |
| game run `KH2RW_STORY_STEP=332` (Merlin's 802, newly reached), 4500 frames | PASS for the hop: hb13 loads, entry fires, flag 0x1030 802_END is set, event 802 is named, jump to dc04. The event's hand-over to the next process is held in unattended runs by design, so dc04 is NOT RUN here |
| full test suite | NOT RUN (owner's rule: no full suite) |

## Uncertainty

The walk is still one player's order, chosen by a heuristic. The real
game lets the player choose; this order is one valid path, not the only
one. Item-gated content (Pooh pages) and Atlantica's song rules are not
modelled. The ending's place comes from FUN_14039ac40 (eh18, entrance 99).
The walk's continuation from that place was not run in the game.

## Verdict

PASS for the walk order (974 of 1453 story flags reached, guesses 13 → 1).
FAIL for "every flag 1:1": the groups listed above remain.

## Next

- T1265: the Torn Page gifts and FUN_14039aa80 in the walk (Pooh pages).
- Atlantica's song rules (FUN_14039a9c0).
- The Coliseum cup menu's programs.
- The Day 2 job total (0x0835) from the TT06 mission traps.
