# T1135 — Party: Mulan's second weapon object, Mushu (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: party presentation in the test room only; no gate moves. Prerequisites: T1124 (the guest limit runs in mu00),
the party member's weapon object (`party_room::bodies`, `loading`). Build identity: local `main` at `b7919488` plus
this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another
thread's uncommitted edits were in the working tree; this change touches none of their files). Source: the selected
Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\cmd_a7a\`, `cmd_d7c\`, `cmd_e0c\`, `sk1\` .. `sk6\`, `sk2.txt`, `sk4.txt`:
FUN_1403c2db0, FUN_1403d7c70, FUN_1403e0cc0, FUN_1403ef750, FUN_1403d7620, FUN_1403eaae0, FUN_1403d9fe0,
FUN_1403ccb90, FUN_1403b50f0); the extracted `03system.bin` `sklt`, `went`, `wmst` and `00objentry.bin`
(`research\issues-pass-20261111b\t602\data\`, `t591\data\`); the runs
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\mush1` .. `mush6`.

## What was left

#191: Mulan's second weapon slot object (`N_MU080_PLY`, Mushu) and its limit motions (key `0062`) were not loaded,
so her limit played without him.

## What the game does

- The member's constructor (FUN_1403c2db0) makes weapon objects for slots 0 and 1 (FUN_1403d7c70). Each takes its
  object from the WENT set the body's objentry names (+0x4e): Mulan's set holds W_MU000 then N_MU080_PLY. Each plays
  its owner's motion slot in its own `wmst` set (P_MU000: W_MU000 and N_MU080_PLY; P_MU010: the `_PIN` ones), and a
  weapon object whose set lacks the slot is hidden (FUN_1403efa60).
- FUN_1403ef750 attaches the object (FUN_1403d9fe0) at FUN_1403d7620's code: the SKLT row of the objentry's +7 byte,
  primary bone for slot 0, secondary for slot 1. Mulan's row (6) has primary 112 and secondary 0x4002. FUN_1403b50f0
  reads 0x4002 as the owner's object matrix (obj+0x808), not a bone: Mushu flies about her origin.
- A limit file keys a participant's motions `"%03d0"` of the +7 byte, the last digit raised by one per weapon slot
  (FUN_1403c64a0): Mulan `0060` (body), `0061` (sword), `0062` (Mushu).

## Changes

- `party_limit`: `LimitMotion` carries weapon slot 1's motion (`member_anb` takes the slot); Sora's lists drop it.
- `party_room::loading`: `PartyKind::weapon2` and `hand2_bone` (SKLT's secondary bone); `MotionData::weapon2_motion`,
  from the `wmst` slot-1 set at each clip's slot, or the limit's own key.
- `party_room::bodies`: weapon slot 1's parts spawn with the weapon (hidden), are posed each frame from their motion
  at the shown clip's key, hung from the secondary joint (0x4002: the member's own space), and shown only while the
  clip gives them a motion. Each change is logged as `party_weapon2`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Mulan's limit in mu00 (`limits-area-mu.json`, `KH2RW_GUEST_LIMIT_TOUR=1 KH2RW_TOUR_SORA_HP=999`, `mush2`, `mush3`, `mush6`) | PASS. The load reports `weapon slot 1 N_MU080_PLY, motion set N_MU080_PLY, 2 motions`. Mushu is hidden in the field until the limit starts (1002), then shown. His posed centre moves 150 .. 780 above her origin. The shots at 1650 and 1700 show the red dragon flying above Mulan |
| The first run (`mush1`) | FAIL before the attach fix: 0x4002 read as a bone index, so Mushu never posed |
| Mushu hidden again when the limit ends, and in Mulan's field motions | NOT RUN: the limit was still running at 1700; which two field slots his set holds was not checked |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Mushu is not blended across a motion switch, and does not follow slot 0's drawn / put-away state; he shows
  whenever his set has the clip's slot.
- His own triggers (sounds, attack windows, effects) are not read, and the limit's scene has no object for him, so a
  limit script that acts on weapon slot 1 does nothing.
- Other attach codes from 0x4000 (0x4000, 0x4001, 0x4003 ..) hide the object; no other member uses them for slot 1.

## Verdict

PASS for the change: Mulan's Mushu is loaded and flies with her limit.

## Next task

#191: the room's test enemy push; Mushu's own triggers and his object in the limit scene.
