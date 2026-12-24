# T812 — `obj_sysjump` carried out on Sora (the Surveillance Robot's Snag) (#186)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T812 |
| **Gate** | G-SCRIPT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 3) |
| **Prerequisites** | T620, T643 (the robot's grab and Sparkle Ray) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): FUN_14042cc30 in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\sj\`; M_EX770's listing in `research\issues-pass-20261111b\t603\out\m_ex770.dis.txt` (words 0x87b-0x8b0). Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\hb17b*`.

## What the original does

Snag's routine (M_EX770 trigger 11 case 27): capture 253 on Sora, `obj_attach(Sora, robot, 0x4002, 1, 0, 0)`, `obj_sysjump(Sora, 10.0)`, fall motion none, land motion capture 254. `obj_sysjump` (1:128, FUN_14042cc30) calls the object's current action's slot +0x20 with the value: for an object on the ground that is the jump slot, a fall that starts going up at that speed. The engine side (`sys_jump`, `Sysobj::start_fall`) already did this for script objects; Sora's stand-in took it, but the room never carried it out on Sora (T620: "he lands from Snag's jump arc").

## Changes

- `enemy::world::World::player_sysjump`, set by `sys_jump` on Sora's stand-in; `ScriptBrain::sora_sysjumps` takes it with the other stand-in requests; the room starts `player::Player::script_fall(up)` (a fall from where he is that starts going up, no horizontal speed) and logs `boss_sora_sysjump`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main -p player --locked` | PASS |
| hb17 crowd sweep (`crowd-hb17.json`, `--crowd-tour`, `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_CROWD_SWEEP=1 KH2RW_TOUR_CROWD_END=600`) | PASS: Snag at 329 (capture 252), 253 and `boss_sora_sysjump` up 10 at 331, Sora lands at 341 into capture 254 (T643's run landed at 373 from the room's own arc), Sparkle Ray (255) at 343, release (256) at 462 |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The attach itself (`obj_attach` on Sora at bone code 0x4002 with flags 1) is still not carried out: what 0x4002 names (one of FUN_1403b5450's bone-pair anchors) and what flag 1 keeps are not traced, and the jump that follows it suggests the attach does not hold Sora in place.

## Verdict

PASS for the jump; the attach stays open.
