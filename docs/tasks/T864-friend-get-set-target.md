# T864 — `friend_get` and `friend_set_target` through the partner stand-in; motion sync merged into weapon.rs; the gap tool honours lookup order (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T864 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 31) |
| **Prerequisites** | T856, T863 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126a` |

Private evidence (outside the checkout):
- `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r31a` (FUN_1403c3270, FUN_14042fa10, FUN_1401b48d0, FUN_1401b4f00, FUN_1401b1b10);
- `research\enemy-ai-20261016\out\traps-all\traps\` t6_013, t6_014, t10_014, t10_056, t10_057.

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\xem-a.*` and `service-gaps-r31.txt`.

## What the original does

- **6:14 `friend_get`** (FUN_14053e600 → FUN_1403c3270(n)) answers the party list's entry `n` (DAT_142a239b0). Entry 0 is the first party member, the one `Env::partner` already describes.
- **10:14 `friend_set_target`** (FUN_140536750 → FUN_1401b8070(member, mode, place)) sets the member's target override at +0xbf8. Mode 1 takes a place and its +0x10 word; mode 3 clears it (FUN_1403bda50).
- **6:13 `friend_force_warp`** (FUN_1401b48d0) sets the member's +0xe18 bit 0x8000 and +0xf68 = 1000.
- **10:56 / 10:57** work on the 32-point warp trail (DAT_140ad6ae0). 10:57 adds a point (FUN_1401b3ea0). 10:56 (FUN_1401b4f00) moves every point farther than a radius from the given place onto that place, after adding it.
- The room's party members have no warp trail: the friend controller's teleport FUN_1401b7750 is not ported. So the warp calls stay unbuilt.

## Findings about the earlier work

- `traps::lookup` asks each module in turn (`traps/mod.rs`), and `weapon.rs` answers before `service.rs`:
  - **1:234 `party_get_weapon`** has been built there all along: it gives Sora's and the partner stand-in's weapon stand-ins. Rounds 26–29 listed it as missing because the gap tool did not see the order.
  - **1:126 / 1:236 (motion sync)** were also answered by `weapon.rs`, which marks the follower's `synced`. T856's version in `service.rs` never ran.
  - 4:35 / 4:36 / 4:38 in `service.rs` are likewise answered by `mission.rs` first.

## Changes

- `enemy`:
  - `friend_get` answers entry 0 with the partner stand-in (made where the host has its first member). Other entries answer 0.
  - `friend_set_target` hands on the member, the mode and, for mode 1, the place (in words 1..3 too).
  - `weapon.rs`'s motion sync / unsync now also keep `World::motion_syncs`, so the follower starts its leader's motions (T856's follower start). T856's shadowed copies in `service.rs` are removed.
- Room:
  - `boss::requests` sets `TargetState::party_forced` from mode 1 (engine frame to the room's) and clears it on mode 3.
  - `party_room` holds the first member's battle target at that place while it is set.
- `tools/enemy_service_gaps.py` leaves out the keys an earlier module answers.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| `python tools/enemy_service_gaps.py <survey> B_EX100 B_EX260` | 82 forwarded traps, 53 the room never names; 735 of 797 listings call none. Twilight Thorn (B_EX100) calls none. B_EX260 calls `friend_add_warp_point`, `friend_disable_follow_player`, `friend_force_warp` and `friend_invalidate_warp_point` (`service-gaps-r31.txt`) |
| eh24 btl 71, `--boss-fight`, `KH2RW_AREA_ENEMIES=1`, 3600 frames (`xem-a`) | B_EX260 (object 2140) and the other eight placed are enabled. No `friend_set_target` call was reached in those frames: NOT RUN for the friend calls |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] Only the first party member has a stand-in. `friend_get(1..)` answers 0, and a forced target reaches member 0 only.
- [U] `friend_set_target` mode 2 and the +0x10 word are not read.
- [I] Any non-Sora object named by `friend_set_target` is taken as the first member.

## Verdict

PASS by reading for `friend_get` / `friend_set_target` and the motion sync merge. The warp calls are not built.

## Next

#61:
- the party warp trail (FUN_1401b7750, FUN_1401b3ea0 / FUN_1401b4f00), then `friend_force_warp` and the warp points;
- stand-ins for the other party members;
- a run that reaches B_EX260's or Riku's friend calls.
