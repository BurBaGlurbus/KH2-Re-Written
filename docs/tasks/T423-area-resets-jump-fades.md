# T423 — The area resets and a jump's fade word

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("yes do all of that", keeping #25 open to finish it). Issue #25 (`party_reset`, the fade flags). Gate: development of the story in the test room; no final gate is inferred.
Prerequisites: T364-T368. Build identity: branch `issue-25-resets` from local `main` at `89a6d68` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy.

Private evidence (outside the checkout): `research\issues-20261106\out\d21` (FUN_1403a5650, FUN_1403a46e0, FUN_140154dd0, FUN_140154e20, FUN_1402e4950), `d22` (FUN_140154ee0), `d23` (FUN_140152990, FUN_140156520), `d24` (FUN_14015f770, FUN_1401561b0); `%USERPROFILE%\kh2-ev25\g1` (FUN_1403c04c0, FUN_1403c07e0, FUN_1403c0860, FUN_1403c2040, FUN_140400830, FUN_1403a5790); `research\issues-20261101\events\events-spec.md`, `jumps_tt.txt`; run `d1` under `%USERPROFILE%\kh2-issues-out\i25\`.

## What the executable does

- **FUN_1403a5650(kind)**, the reset: every area load ends with kind 0xb, each area script op 0x1d asks for one, and an entry's sub-op 5 goes with its jump (FUN_140152990 keeps it, FUN_140152a90 runs it after the fade-out). By kind:
  - 0: nothing;
  - 1: as 2 when a form is on, else the heal;
  - 2 and 0xc: `DAT_142ae9790 = 0`, the form ends (FUN_1403a5790), and the heal;
  - 0xa: the form ends, and the heal;
  - 4 (and 5, which also sets `DAT_142a11400` bit 18): when a form is on, `DAT_142ae9790 = 0` and the form ends;
  - 6: `DAT_142ae9790 = 0` and the form ends;
  - 0xb: Antiform ends;
  - anything else: the heal.

  The heal fetches characters 1 to 15's stat records (FUN_1403c04c0), drops an MP Charge and fills MP (FUN_1403c2040), and fills HP (FUN_1403c0860 adds the maximum, clamped).
- **The fade word** (the jump's s5, FUN_1403a46e0). A word with bit 14 becomes bit 31, and a negative one becomes 0. FUN_140156520 then reads the mode: bit 31 only stores the arrival; 0 closes the iris (FUN_14015f770, the door's sequence); 1 fades to black and 2 to white over 15; 3 runs a task. The stored mode is the arrival FUN_1401561b0 plays: 0 opens the iris (FUN_14015f560), 1 fades in from black and 2 from white over 15. In tt's entries the words are 1 (400), -1 (67), 0x4002 (23), 0x4001 (19), 0 (6) and 2 (4).
- Kinds 5 and 6 of the jump: kind 5 opens menu 0xf (FUN_1402e4950); kind 6 starts FUN_140154ee0, which fades and ends the current game mode (vt+8 of FUN_140150a90's object). Neither is built here.

## Changes

- `test_room::area_reset`: `apply(kind)` as above, with the rewrite's `drive_room::end_form` for FUN_1403a5790 and the heal on Sora and the party members. It runs once per area load (kind 0xb, then each op 0x1d), whether or not story events are on.
- `story_events`: a jump with no event takes its fade word: an iris, a black or white fade, or a cut, and the matching arrival (`Transition::arrival`). The entry's reset kind runs with it.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| Unit test `the_jump_fade_word_picks_the_fade_out_and_the_arrival` | PASS |
| tt14 program 18 with `KH2RW_STORY_EVENTS=1`, autoplay to the nearest exit, release (`d1`) | PASS: as in T364, door point 41 raised signal 1, flag 0x8eb was set and the room went to tt03 (loaded by tick 181), and on to tt02 at its exit. No op 0x1d ran in these areas and no form was on, so no `area_reset` record |
| A reset with a form on, or an op 0x1d area, in a run | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- `DAT_142ae9790` and `DAT_142a11400` bit 18 have no traced reader; they're left out.
- The jump's reset runs as the jump starts rather than after the fade-out [I].
- A downed member's HP fills but its knock-out isn't undone, since FUN_1403c0860 writes only the stats [I].
- Mode 3 (a task's fade) is played as black [I]. Jump kinds 5 and 6 are not built.

## Verdict

PASS for the resets and the fade word; the form-on paths haven't been seen in a run.

## Next

#25: events with no jump (signal 0x4c), events over a running field, jump kinds 5 and 6, kind 4's special targets.
