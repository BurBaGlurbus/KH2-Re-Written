# T1277: the story walk records what rooms offer on a second visit; the last battle's reset flag counted

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1277 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1275, T1276 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 2e4deb77 |

## Problem

After T1276, 25 story flags still had a setter that the walk never
reached. Most are in a room the player can step back into: a door out
and back in, the other entrance, or a room whose program a flag changed
after the walk left it. The walk goes only forward, so it never sees
these.

Separately, EH_LASTBOSS_RESET (0x4849) is set by the clear
(FUN_14039ac40). Its own flag script clears it again straight away
(op 7 on itself), so no state between hops holds it.

## Change

- `story_chain::walk_detours` is a development aid. It is the walk with
  `Walk::detours` filled in:
  - after each hop, every room of that hop's world is read as it stands,
    with its stored programs;
  - each entry that is live with its flag clear is recorded, each flag
    only once, at the first hop where it is open;
  - after a recorded entry, the same room is read again once with that
    flag set (out and back in: he04's 125_OUT, then 125_In).

  The walk's own path does not change. `walk` is unchanged and still
  used by the game.
- `Walk::pulsed` records the clear's flags that the flag's own script
  clears again.
- `story_census --flag-table` now:
  - uses `walk_detours`;
  - shows a "room revisit" class, with the step as
    `r<hop> <place> <programs> <signal>`;
  - counts a pulsed flag as on the walk at its hop.

## Evidence

Private, in kh2-story-flags-out:
- `flagtable22`–`24.tsv` and their `.out` files.

| | T1275 (flagtable21) | now (flagtable24) |
| --- | --- | --- |
| on the walk | 1099 | 1101 (105_END_L, T1276; EH_LASTBOSS_RESET) |
| branch of the walk | 24 | 24 |
| room revisit | — | 14 |
| setter off the walk | 26 | 10 |
| no setter found | 304 | 304 |

The 14 room revisits:
- REAL_TT_FREE (tt21);
- Hollow Bastion 202_ON (hb10, after the 203_END answer);
- Beast's Castle 212_END (bb02);
- Olympus 125_OUT and 125_In (he04);
- Agrabah 212_END and 212_OUT (al00);
- Port Royal FREE_ON (po09);
- Disney Castle MINNIE_CANCEL (dc01);
- Timeless River 105_END_A, 107_END_A and 111_END_A (wi07/06/05 with
  program 1, the order the A scenes play in when the player takes those
  windows first);
- Halloween Town NM_EVENT_122_OUT and NM_EVENT_122_IN (nm01).

The 10 still off, and why:
- **Olympus START2A, then 201202_END.** The exe's 0x102b rule
  (FUN_14039afc0) sets START2A instead of 0x1809 when Hollow Bastion's
  418 ends before Olympus's 0x1865. The walk plays them in the other
  order.
- **Hollow Bastion 420_END (hb01 program 92) and Land of Dragons 0x2052
  (mu01 program 14).** No flag script writes these programs. They are
  reached only by a jump, which this census does not search for.
- **Port Royal FREE_OFF.** It is set by quitting (0x8d) the minigame of
  po09 program 72, after FREE_ON.
- **Disney Castle FM_NAZO_BTL_READY and FM_NAZO_BTL_CLEAR.** They need
  FM_NAZO_ON (0x301f). No script sets FM_NAZO_ON, and the exe's
  flag-set calls with a constant (FUN_14039afc0's callers) do not name
  it.
- **Timeless River 109_END_B (wi04 program 2).** The B scene, after the
  A order above.
- **World map TT8_CLEAR and HB2_CLEAR.** They are set by op 12 in the
  scripts of flags 0x080f and 0x1057, which have no setter in the
  scripts and no constant call in the exe.

## Checks

| Check | Result |
| --- | --- |
| rustfmt, `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| full test suite | NOT RUN (owner's rule) |
| A revisit played in the game | NOT RUN |

## Uncertainty

- A revisit reads the room at entrance 0, with its stored programs. A
  room whose entries need another entrance, or a script condition that
  only a play-through sets, may differ.
- The census cannot tell whether a revisit is open in the game at the
  moment it records, only that the room's script offers it from the
  walk's flags.

## Verdict

PASS for the census: of the 50 off-walk flags of T1274:
- 1 is now on the walk (105_END_L);
- 24 are branches;
- 14 are room revisits;
- 1 is pulsed (EH_LASTBOSS_RESET);
- 10 remain, each with a stated reason.

FAIL for "every flag 1:1".

## Next

- Disney Castle's FM_NAZO_ON and the world map's 0x080f/0x1057: find
  what sets them in the exe.
- The two jump-only programs.
