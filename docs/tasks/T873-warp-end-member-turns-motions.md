# T873 — Party: the warp state ends with the guard frames; scripts' turns and motion starts on a member's stand-in reach the member (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T873 |
| **Gate** | G-PARTY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 34) |
| **Prerequisites** | T869, T870 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126d` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r34h`, `r34i` (kn::Friend's vtable: PTR at 0x14071d7c0 → 0x1405b3880; +0x58 FUN_1401b0120, +0xb8 FUN_1401b0280);
- `r34j` (FUN_1401b0280 → FUN_1403d65a0, the "cannot be hit" test).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\warp-a.*` (hb08, `KH2RW_TOUR_WARP_DROP=200`) and `fr-b.*` (eh27, as T869).

## What the original does

While +0xe18 bit 0 (a warp under way) is set, FUN_1401b15f0 asks the friend's own +0xb8. For kn::Friend that is FUN_1401b0280 → FUN_1403d65a0: true while the member cannot be hit, which includes its +0xd70 guard frames. When that turns false, bits 0 and 15 clear. So the warp state lasts the 30 guard frames, and no new warp is tried meanwhile.

## Changes

- `player::party_warp::Member`:
  - `warping`, set by `warped`;
  - `settle(hittable)` ends it and clears `forced`;
  - `pick` refuses while warping.
- `test_room::party_warp` settles each member once its guard frames are out and logs `party_warp_end`.
- `World::member_of` (the list entry a stand-in stands for). `face_player` also records turns of member stand-ins (`members_faced`).
- The room:
  - notes each stand-in's motion serial before a tick and reports those that changed (`members_motions`);
  - `boss::requests` turns the member and plays the motion through the new `Follower::play_motion` (only a slot in the member's own set), logging `boss_member_motion`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p player -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| hb08 warp tour (`warp-a`) | PASS: warp at tick 239, `party_warp_end` at tick 270 (31 frames later) |
| eh27 (`fr-b`) | PASS for what it reaches: the placements are unchanged (ticks 712, 1368). F_EH050 neither turns nor starts motions on the members, so those paths were not exercised |
| A script's turn or motion on a member in a run | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] A motion start is noticed from the stand-in's serial. A start that the same tick undoes still counts; a queued motion (`motion_push`) is not passed on.
- [U] The other cases of FUN_1403d65a0 (FUN_1403d3570, +0x126 bit 0, DAT_142a11400 bit 1, FUN_1403ac260) are not read for members.

## Verdict

PASS for the slice. The turn and motion paths are unexercised.

## Next

#61: a script that turns or plays motions on members (to exercise the new paths).
