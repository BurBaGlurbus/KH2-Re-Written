# T1171 — A spawn set's player entity becomes Sora's body: the carpet in the Jafar fight (#194)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: the field carpet (#194); no gate moves. Prerequisites: the carpet
ride (T1092, T1093), the area's spawn sets (T638). Build identity: local `main` at `c705c376` plus this change, Rust
1.99.0 Windows MSVC, a release build (another thread's uncommitted edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_1403ff550, FUN_1403fe590, FUN_1403df930, FUN_1403a7cb0,
  FUN_140405190;
- a scan of `03system.bin`'s `memt` (no row names 0x4ff) and of every area's sets and event files for object 0x4ff;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\al5a` (before) and `al5b` (after), with
  `KH2RW_AREA_ENEMIES=1` and a test-room config for al05, entrance 0, program 62 (ignored output in `.local`).

## What was left

#194: how Sora gets on and off the field carpet. No routine in the game leaves the ride except the jump and the blow,
and no script was found that changes the body.

## What the game does

- No `memt` row gives 0x4ff (P_EX100_AL_CARPET), so no place's own body is the carpet. Outside cutscene files it is
  named only by al05's set `b_60` and al14's sets.
- al05's program 62 is AL05_MS203 (the Jafar fight). It spawns `b_60`, whose entities are 0x4ff, 0x168 and 0x15c.
- A set's entities are made through FUN_1403ff550 → FUN_1403fe590 → FUN_1403df930. There:
  - 0x319, 0x31a and 0x3ee make nothing;
  - 0x236 makes the player from the place's `memt` row (FUN_140405190);
  - any other entity whose objentry type is 0 makes the player as that object (FUN_1403a7cb0).
- So the fight's set puts Sora on the carpet. Getting off is the reverse: the next place's enter makes the player
  from its own `memt` row again. Nothing in the ride itself leaves it.

## Changes

- `test_room::area_enemies`: when a room places its sets, a player entity of the kind above (objentry type 0, not
  0x236, 0x319, 0x31a or 0x3ee) is worn as Sora's body (`drive_room::set_outfit`). The log is `area_player_body`.
  The next place's enter (`wear_place`) already wears that place's own body, which ends the ride.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --locked -- -D warnings`; `rustfmt --check` on the touched file | PASS |
| release build | PASS |
| `al5a` (before): al05 program 62 | AL05_MS203 starts; 1279 (0x4ff) is left out as type 0, and Sora stays in his own body |
| `al5b` (after): the same | PASS. `area_player_body` 1279 at 30, `outfit_on` 1279 at 75; the carpet reads its tuning (walk 12, boost 80) and the ride starts (`carpet_motion` Ride at 31) |
| Getting off through the next place's enter in this run | NOT RUN (the fight was not finished) |
| Compared with the installed game | NOT RUN |

## Uncertainty

- In both runs the room's camera looks down on the palace from above, and Sora is not in frame. This was already so
  before the change. The fight's own camera is not built here.
- FUN_1403a7cb0 also places the player at the entity's position and turn. Here Sora keeps the entrance's place.
- FUN_1403df930 also checks FUN_1403a1f00 before the switch; what it tests was not read.

## Verdict

PASS at run level for getting on. Getting off follows the existing place change; no run showed it.

## Next

#194: a run through the end of AL05_MS203 into the next place, to see the ride end.
