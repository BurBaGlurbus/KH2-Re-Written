# T867 — Party: every member answers `friend_get`; the warp trail, out-of-reach warps and the scripts' warp-point calls (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T867 |
| **Gate** | G-PARTY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 32) |
| **Prerequisites** | T864 (`friend_get` for the first member) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126b` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r32q` (FUN_1401b1b10, FUN_1401b4f00, FUN_1401b48d0, FUN_1401b7750, FUN_1401b3ea0, FUN_1401b8070);
- `r32r` (who calls FUN_1401b7750 and reads the ring);
- `r32s` (FUN_1401b3030, FUN_140185f90, FUN_1401b5e30);
- `r32t` (FUN_1401b15f0, FUN_1401b8d40, FUN_1401b3e20);
- `r32u`, `r32x`, `r32y` (the constants);
- `r32v` (every write of +0xf68);
- `r32w` (FUN_1401b41a0, FUN_1401b53b0, FUN_1401b8ce0);
- `r32z` (FUN_1401b3030's start: the place is measured from Sora);
- `r32aa` (FUN_14019be90, FUN_1403abb20).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\fr-a.*` (eh27) and `warp-a.*` (hb08).

## What the original does

- **`friend_get(n)` (6:14)** returns party list entry `n`. F_EH050 (eh27 / eh28) asks for entries 0 and 1 in a loop after its reaction command's scene.
- **The trail.** DAT_140ad6ae0 is a ring of 32 places. FUN_1401b5e30 pushes Sora's place each frame unless his +0x18c bit 14 is set. FUN_1401b3ea0 takes a place once it is 45 units (squared 2025) from the head; an empty ring fills with it. When a place is taken, each member's +0xf70 goes to 0. A room's load empties the ring (FUN_1401b3e20). The mode is 1 in world 8 area 8 and world 13 area 3, where there is no warp during a battle, and 2 elsewhere.
- **Out of reach (+0xf68).** The counter goes up a frame at a time:
  - in the think (FUN_1401b53b0): obj+0x790 bit 2; Sora's +0x9d8 object; |height apart| > 400;
  - in the follow (FUN_1401b41a0): a step it cannot take (FUN_1403b7f10); Sora more than 250 above and under 8 across.
- **The warp (FUN_1401b7750).** There is none with an empty ring, during the wait (+0xf6c), under 40 frames out of reach, or while the member's box is seen.
  - A place fits (FUN_1401b3030) when:
    - its box is not seen;
    - Sora is not on his bit 14;
    - the place is not past Sora on the member's far side in height;
    - it is round Sora from the member (the dot at most 0, or −0.5 when 1000 apart in height);
    - the member's probe stands there.
  - Normally the warp makes eleven tries, every third place, from +0xf70 − 4 + rand(4).
  - After 6:13 (FUN_1401b48d0: +0xe18 bit 15, +0xf68 = 1000) it takes the fitting place nearest Sora.
  - After a warp (FUN_1401b15f0 / FUN_1401b8ce0): the member is moved; its controller's +0x58 starts; it gets 30 guard frames (FUN_1403d7e40); +0xf70 + 1, +0xf68 = 0 and +0xf6c = 480.
- **Script calls:**
  - 10:57 (FUN_1401b1b10) pushes a place.
  - 10:56 (FUN_1401b4f00) pushes a place, then sets every place further than the radius to it.
  - In both, lanes that are not numbers count as 0.

## Changes

- `enemy`:
  - `World::member_stand_in` and `member_proxies`: list entries after the first get their own stand-in;
  - `Env::party_member(n)`;
  - `friend_get(n)` answers every entry the host has (0 past the end).
  - The three warp calls are their own traps. They send the place (words 1..3), the radius (word 0), and, for 6:13, the list entry the object stands in for (word 4).
- The room:
  - `HostFacts.party_rest` (entries 1 and 2, kept placed each tick);
  - the warp calls reach `WorldSignals.warp_calls` through `boss::requests`.
- `player::party_warp`: `Trail` (push, invalidate, clear) and `Member` (count, pick, force, warped), with the constants above.
- `test_room::party_warp` (a new system after `party_change`):
  - pushes Sora's place and applies the calls;
  - counts the height rules;
  - tests boxes against the camera's view (FUN_140185f90, the crowds' box);
  - stands a place on the floor below it (within 100);
  - moves a free member to the chosen place and logs `party_warp`.
  - The ring empties with the room.
- Tour aid: `KH2RW_TOUR_WARP_DROP=<tick>` puts the first member 600 under its feet and 1500 behind the camera.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p player -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| hb08 autoplay with `KH2RW_TOUR_WARP_DROP=200` (`warp-a`) | PASS: Donald dropped at tick 200, counted out of reach (600 apart), unseen; warped at tick 239 (40 frames) to ring place 28 at Sora's height and out of view; the wait then ran (480). An earlier drop straight under its feet counted to 400+ but stayed in view and was not warped, as the rule says |
| eh27 btl 75 with `KH2RW_FIELD_GIMMICKS=1 KH2RW_TOUR_RC_MASH=1` (`fr-a`) | NOT REACHED: reaction command 625 ran F_EH050's scene twice (captures 255 / 257) but its hook did not get to the `friend_get` loop in 2400 frames (probably waiting on a motion end the host does not report) |
| A script's 10:56 / 10:57 / 6:13 in a run | NOT RUN (no run reached them) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The start place of the normal tries is read as the decompile gives it (+0xf70 with no head added).
- [I] The place's floor test is the room's floor within 100 below, not FUN_14016fec0's probe.
- [I] The member's box is the crowds' (FUN_14041eb30); the view is taken as 16:9.
- [U] Not read:
  - three of the out-of-reach counts (obj+0x790 bit 2, Sora's +0x9d8, the step probe);
  - Sora's bit 14;
  - the member's own warp state (+0x58 / +0xb8) and its 30 guard frames.
- [U] `friend_set_target` still only moves the first member's target.

## Verdict

PASS for the slice: members warp back when out of reach and unseen, and the scripts' calls reach the trail. The script calls were not seen in a run.

## Next

#61:
- reach F_EH050's `friend_get` loop (its hook's wait);
- the member's warp state;
- `friend_set_target` on later members.
