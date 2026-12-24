# T1204: Story signal senders (world exit, medal pick-up)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1204 |
| **Gate** | P11 story progression (#189), stage 3 of the story port |
| **Owner** | Claude for burba |
| **Prerequisites** | T1201 (story walk), T1202 (F3 Story chain page) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 5e0c4ccc |

## Audit

Every call to FUN_1403aabe0 (the event-signal raise) in the PC exe was listed
by plain Ghidra (headless, read-only project). Each caller was matched
against the rewrite. These were already ported:

- the arrival signal 0
- the door's 1
- the event end 0x4c
- lock-on 0x9e
- window close 0x22
- reaction 0x1f
- mission ends 7/8/0x10/0xf and the repeat clear 0x9c
- talk-script signals and choice rows
- type-3 and type-4 point signals (zone tags)
- job boards
- minigame retry/quit 0x8b/0x8d

FUN_1403fefd0 and FUN_1403ff170 are inline copies of point types 3 and 4,
which are already ported.

Two senders that the story walk needs were missing:

1. **WORLD_EXIT 0x21.** FUN_140154e20, the world-map request, starts with
   FUN_1403aabe0(0x21, 0). Both the save point's World Map row
   (FUN_140151000) and an entry's kind-4 jump (FUN_1403a46e0) go through
   it. The story's answers set a flag with no event and no jump:
   - EH_OUT in The World That Never Was areas
   - 125_OUT at he04
   - MINNIE_CANCEL at dc01

   Now `area::story_chain::world_exit` fires that entry. The flag goes into
   the world map's hand-off image (`story_events::world_exit`, from
   `game_save::world_map_image` and from an event that ends on the map).
   The story walk raises it when it leaves for the map. It no longer
   treats 0x21 as a signal to stand in for.
2. **Medal pick-up 0x11.** FUN_14040b670 and FUN_14040b420 raise
   FUN_1403aabe0(0x11, 0) after a medal's count goes up. When Sora picks
   up a medal, `boss::medal_tick` now posts it. That sets Port Royal's
   first-medal hint flags (ca09, ca10, ca12, ca13, ca14 and ca15 `*_ms_ht`)
   and reaches the mission's trigger 10.

The story entries never wait on the remaining unported raisers:
FUN_1402d9a40 (99/0x12), FUN_1402dbc10 (0x87), FUN_1403f8ea0 (4),
FUN_140426380 (0x9d), FUN_140548f30 (0x15), FUN_1403a37a0 (0xf) and the
table one at FUN_140435380. They are listed for later.

## Steps run

1. `cargo clippy -p main -p area --all-targets --locked`: no warnings in
   these files. The two left are in another thread's
   `source/creator/src/area.rs`.
2. `rustfmt --edition 2024 --check` on the changed files
3. `story_census` on the install: 739 steps to the ending (was 772), the
   same 525 events, 687 of 1453 story flags. The 33 steps it no longer
   takes were stand-in raises of 0x21.
4. Release launcher build

## Evidence

The caller list and decompiles are in the private story-flags research
folder (`gh/`). Nothing from the game is in Git.

## Checks

| Check | Result |
| --- | --- |
| build, clippy, fmt | PASS |
| census walk reaches the ending | PASS |
| leaving a world from a save point sets its WORLD_EXIT flag in game | NOT RUN |
| picking up a medal in ca09 sets its hint flag in game | NOT RUN |

## Uncertainty

- The arg of 0x21 and 0x11 is 0 by the disassembly (`XOR EDX,EDX`). A
  WORLD_EXIT entry with an event or a jump would be left out [I]. No
  installed area has one.
- Only Sora's medal pick-up raises 0x11. In the rewrite, other objects do
  not collect free medals.

## Verdict

PASS at build and census level. In-game use is NOT RUN.

## Next

- The New Game image has no Sora record, so the chosen difficulty is not
  applied (open since T1040).
- Running later worlds in story mode on the field, using the F3 Story chain
  page.
