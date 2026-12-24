# T870 — Party: 30 guard frames after a warp; `friend_set_target` holds each member's target (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T870 |
| **Gate** | G-PARTY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 33) |
| **Prerequisites** | T867, T869 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126c` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r33a` (FUN_1403d7e40 writes +0xd70; FUN_1403d65a0, no hit while it is above 0);
- `r33b` (the +0xd70 writes and readers);
- `r33c` (FUN_1401b06e0, the personality per character: Donald FUN_1401ce770, Goofy FUN_1401ce820);
- `r33d`, `r33e`, `r33f` (kn::Donald's vtable at 0x1405b4248: +0x58 is FUN_1401cd1e0);
- `r33g` (FUN_1401cd1e0 returns at once).

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\warp-a.*` (hb08, `KH2RW_TOUR_WARP_DROP=200`).

## What the original does

- **A warp** (FUN_1401b15f0's tail / FUN_1401b8ce0):
  - calls the personality's +0x58, which is empty for Donald and Goofy (FUN_1401cd1e0);
  - sets the member's +0xd70 to 30 (FUN_1403d7e40);
  - then waits on its actor's +0xb8 before clearing the warp bit.
- **+0xd70 is the battle object's guard time.** FUN_1403d65a0 lets nothing hit the object while it is above 0, and FUN_1403d4cc0 runs it down.
- **`friend_set_target` (10:14)** works on whichever member's object it is given (FUN_1401b8070, +0xbf8).

## Changes

- `MemberRt::guard_frames` (+0xd70):
  - set to 30 by a warp;
  - run down a frame at a time in `party_warp::tick`;
  - while it runs, `party_room::hits::receive` takes no hit.
- `friend_set_target` sends the member's list entry (word 4, from its stand-in). `TargetState::party_forced` holds a place per member, and each member's target follows its own. An object that is no stand-in is still taken as the first member.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| hb08 warp tour (`warp-a`) | PASS: the warp is unchanged (tick 239, point 28). No hit fell in the 30 frames after it, so the skip itself was not exercised |
| A script's `friend_set_target` on the second member in a run | NOT RUN (no run reached one) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The actor's +0xb8 (the end of the warp state) and the other personalities' +0x58 are not read. The member is only moved.

## Verdict

PASS for the slice.

## Next

#61: the actor's +0xb8 warp state.
