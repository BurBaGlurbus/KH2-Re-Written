# T818 — The Surveillance Robot rides Sora in Snag and lets go after his captures (#186)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T818 |
| **Gate** | G-SCRIPT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 7) |
| **Prerequisites** | T620, T643, T812 (the robot's grab, Sparkle Ray, Snag's jump) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125b` |

Private evidence (outside the checkout): FUN_14042c550, FUN_1403d9fe0, FUN_1403da250, FUN_1403b4980, FUN_1403ccb90, FUN_1403b50f0 and physics mode 3's table (vtable 0x1405cd340, slot +0x20 FUN_140409b00) in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r7a.txt\`, `r7d.txt`, `r7e\`, `r7f\`, `r7l\`; the readers of +0x6a6 in `r7b.txt`. Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\hb17c`, `hb17d`, `hb17f`.

## What the original does

- `obj_attach` (1:18, FUN_14042c550) passes its first argument as the carried object and its second as the holder to FUN_1403d9fe0. Snag's call is `obj_attach(robot, Sora, 0x4002, 1, 0, 0)`, so **the robot rides Sora**, not the other way round (T812 had the order reversed). A debug run confirmed it: carried object = the robot's own object, holder = Sora.
- While attached, FUN_1403ccb90 builds the carried object's matrix on the holder's anchor (FUN_1403b50f0; code 0x4002 is the holder's model matrix). The attach zeroes the carried object's own offset and turn without flag bit 1, so the robot stands on Sora's origin and takes his heading.
- Flag bit 0 (FUN_1403b4980, the head of every class's pre-update): the attach lasts only while the holder exists and the holder's motion has range 13 (+0x18c bit 15). Otherwise FUN_1403da250 lets the object go.
- `obj_sysjump` on Sora then jumps Sora. Sora is not attached to anything.

## Changes

- `enemy::object::Object::hold_or_let_go` now runs for every object, not only the friends.
- For a holder that is Sora it asks the host whether his motion holds range 13 now (`Env::player_motion_holds`). The room's battle actors answer from his clip (`player::Player::holds_attached`).
- Range 13 is now kept among a clip's windows (`clip_poses.rs`).
- An object attached to Sora at codes 0x4000/0x4002 without flag bit 1 takes his heading, whatever its class. That was friends only before.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo build --release -p main` | PASS |
| hb17 crowd sweep (`crowd-hb17.json`, `--crowd-tour`, `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_CROWD_SWEEP=1 KH2RW_TOUR_CROWD_END=600`) before the change (`hb17c`) | The robot stayed on Sora's spot after the release capture: (3070.56, 0, 659.95) for both, at ticks 510 and 563. |
| Same tour after the change (`hb17f`) | PASS: Snag, captures 252-256, the sweep (3 thrown), and the robot on Sora through the hold. After the release capture (256) the robot walks off: (2871.9, 0, 783.7) at 502, while Sora stands at (2942.9, 0, 809.1). |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The exact frame the robot is let go was not logged; only its position after the release was compared.
- [U] The routine an attach can be given (its fifth argument) is not run when the let-go comes from FUN_1403b4980 on an object other than a friend. It goes through `Object::detach`, as before, which does run it. Snag passes none.

## Verdict

PASS for the attach direction and the let-go. #186's crowd depth write stays open.

## Next

#186: the crowd's own depth write.
