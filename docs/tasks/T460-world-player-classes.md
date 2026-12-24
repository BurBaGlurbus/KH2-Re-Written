# T460 — Halloween Town, Christmas Town and Space Paranoids: which player class the exe builds

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07/08, requested by burba through the project thread (GitHub issue #168). Gate: player class choice; no final gate is inferred.
Prerequisites: T328 (world parties from `memt`), T330/T332 (world bodies). Build identity: local `main` at `6d3175e` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\world-players-20261107\` — `out\vt\` (every `YS::PLAYER`-level slot of SORA, NMPLAYER, TRPLAYER, LMPLAYER and the base class, decompiled), `out\vt_players.txt`, `out\actions.txt` (the action table), `out\dc1..dc5\`, the `memt` rows read from a private 03system dump.

## What the executable does

- The class is chosen by the player object's `objentry` id in FUN_1403a7cb0, not by the world: 0x3be (P_LM100, the merman) → `YS::LMPLAYER`; 0x3c8 (F_NM180, a Christmas Town field object) → `YS::NMPLAYER`; 0x5f5 (P_EX100_TR_LIGHTCYCLE) → `YS::TRPLAYER`; 0x35b..0x35d → the 100 Acre Wood minigame classes; every other object → `YS::SORA` (FUN_140405030).
- `memt` gives Halloween Town object 693 (P_EX100_NM), Christmas Town 2389 (P_EX100_XM, variant 2), Space Paranoids 1622 (P_EX100_TR), the Pride Lands 650 (P_LK100) and Atlantica 958 (P_LM100). So Halloween Town, Christmas Town and Space Paranoids Sora, and lion Sora, are all `YS::SORA`. The issue's premise that HT/CT/SP Sora have their own class does not hold: NMPLAYER is only the F_NM180 object's player, TRPLAYER only the Light Cycle rider (#169).
- The kind at obj+0xde0 (FUN_1403a7a40): LMPLAYER 8, NMPLAYER 0xb, TRPLAYER 0; `YS::SORA` takes the objentry's +0x57 (0 base, 1..6 forms, 7 lion).

Slot comparison against `YS::SORA` (vtables 0x1405cba28 SORA, 0x1405cb1b8 NM, 0x1405ca948 TR, 0x1405cc2b0 LM; 53 slots each):

| Slot | SORA | NMPLAYER | TRPLAYER | LMPLAYER |
| --- | --- | --- | --- | --- |
| 0 dtor | base | same | also frees obj+0xe1c | same |
| 1 init | FUN_140405630: Drive form arrival (motion 0x35), revert effects 15..27 | command set 10, action 0x1c (NMGUN), zero request | makes object 0x654 (F_TR140), motion 0x2c, action 0x17 (LIGHTCYCLE), command set 9 | action 0x1d (LM) |
| 3 | base | mission counter 1 picks effects 0xc/0xd, mesh groups, reaction commands 0x19b/0x19c | base | base |
| 4 update | Limit Form (kind 0xc) and auto-change checks | base | a pending push (obj+0xe18) | base |
| 6, 7 | form gauge / clears the Sora pointer | base | base | base |
| 20 | skips kind 6 (Antiform) | base | base | base |
| 22 death | form KO, Final/Limit Form handling | base | motion 0x1e, game over | base |
| 32 Square | FUN_1403a81f0 | returns 0 (no Square actions) | base | base |
| 37 move request | FUN_1403a8fa0 (stick) | the pad vector as it is | left or right only | base |
| 39 messages | Drive/Revert/summon/party limit (4, 5, 0x48, 0x49, 0x51, 0x13c, 0x2c3) | 0x19b, 0x19c | 0x191..0x193, 0x19a | 0x1a5 dolphin, 0x1a6 swim dash |

Slots 2, 5, 8–19, 21, 23–31, 33–36, 38, 40–52 are the same in all four (only the template's thunk addresses differ); they need no tracing again.

## Changes

- `player::player_class`: FUN_1403a7cb0's choice (`Class::of_object`), each class's kind, first action, command set, steering and whether it keeps `YS::SORA`'s Drive rules; `drive_usable` adds FUN_140401d60's rule that the Drive rows are unusable for kinds 7 (lion) and 0xc.
- `drive_room`: the Drive command is selectable only when the body on screen is a `YS::SORA` that may use it (`DriveRt::player_class`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --check` on the changed files; `cargo clippy -p main -p player --all-targets --locked -- -D warnings` in a private copy of `main` with only this change | PASS |
| `cargo test -p player --locked --lib` (with `player_class` tests) | PASS (325) |
| Unattended runs (`kh2-wp-out\lion4`, `lm1`, `tr2`): Pride Lands' body is `Sora` kind 7, Atlantica's `Merman` kind 8, the worn rider `LightCycle`; the Drive row is greyed for the lion and the merman | PASS |
| Halloween Town / Christmas Town / Space Paranoids rooms keep base Sora's rules | NOT RUN in a room for this change (it changes nothing for `YS::SORA` bodies) |
| Against the installed game | NOT RUN |

## Uncertainty

- NMPLAYER (F_NM180) is not built: who makes 968 the player object and what its mode does are traced in part only (#169's research).
- Kind 0xc's meaning (also barred from Drive) is not known.

## Verdict

PASS for the class choice and the slot record; the NMPLAYER and TRPLAYER bodies are not built here (TRPLAYER is #169).

## Next

#169 builds TRPLAYER (the Light Cycle). NMPLAYER needs the F_NM180 scene found first.
