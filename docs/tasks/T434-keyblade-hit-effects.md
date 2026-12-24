# T434 — Keyblade hit effects follow the original's hit routine

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba in the project thread ("make all the keyblade hit effects 1:1 using ghidra"). Gate: combat effects in the test room; no final gate is inferred.
Prerequisites: T150, T228, T296, T403, T411, T413. Build identity: local `main` at `a0f3f55` plus this change, built in a private clone (the shared checkout held other threads' unfinished edits). Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): decompiles and the installed-data census under `%LOCALAPPDATA%\KH2FinalRewrite\research\hitfx-20261107\` (`out\b1`..`b6`, `census.tsv`); live runs `live1`, `live2` (+ `.jsonl` logs) under `%USERPROFILE%\kh2-hitfx-out\`. Review screenshots in `.local\hit-fx-review\` (ignored).

## What the executable does

Traced with headless Ghidra on the installed exe:

- FUN_1403cff40 / FUN_1403d0ac0 walk every battle object against every live ATTACK volume; a volume that passes FUN_1403d2060 (the record bit, FUN_1403cf7d0) and meets a hit shape goes to FUN_1403d1730.
- FUN_1403d1730 picks the spark's **context**: 1 when the victim's vt+0xb8 ("cannot be damaged", FUN_1403d3570) is false and the record counts the hit (FUN_1403cf770), else 4. It skips the spark when the victim's pattern bit 13 is on (`(+0xd10 | +0xd14) & ~+0xd18`).
- FUN_1403d23c0 → FUN_1403d12c0 → FUN_1403ce740 builds the hit record. FUN_1403ce740 sets flag bit 2 when the victim's resist to the ATKP element (status `+0x1a8 + element`) times its general resist (`+0x1ae`) is 0. With bit 2, FUN_1403d12c0 plays no ATKP sound and binds no victim element, and FUN_140410d60 plays no victim sound.
- FUN_1403d1b40, when ATKP +0xb (hit effect) is not 0:
  - contact point: the volume centre's offset from the shape centre, height clamped to ±h, carried out to the surface (`r·sqrt(1 − (y/h)²)`);
  - flag bit 2: 00effect element 0x12 (FUN_1402c6b30 on DAT_142ae7508);
  - otherwise `pick = hitEffect − 1`, plus a uniform draw from the shared LCG `DAT_140783ca0` (×0x10dcd, 1 at load) when ATKP +0x2d (random count) is set; the mask `(0x100000000 << pick) | context` picks the first element of ATTACK+0x28's container holding all bits (FUN_1402c6730);
  - the instance takes the contact as translation and FUN_1403b7710's pitch/yaw of the hit direction as rotation (scale stays the element's); FUN_1403d9be0 keeps it in the ring of 8;
  - the victim's own **damage effect**: ATKP +0x24 (DamageEffect) on the victim's container, mask `(0x100000000 << (n − 1)) | 0x200`, at the contact + (0, DAT_140623c48 = −1, 0) in engine space, unless bit 2 is set or the victim's +0x120 bit 9 is on.
- ATTACK+0x28 (FUN_1403cf830): the object playing the window's motion (+0x80). ATKP flags bit 1 switches it to the running limit's container (FUN_1403d8a40: the limit file's, or Sora's when the `limt` row's +0x2a is 0); bit 3 to the owner's partner (+0x2b0).
- FUN_1403d1960 (a swing meeting the map) uses the same ATTACK+0x28 container, with no random pick.

Installed data (census tool `hit_effect_census`): every Keyblade container (W_EX010 and its variants) holds elements for hit effects 1 and 2 with context 1 and a wall element with 0x100/2; none holds a context-4 element, so a blocked Keyblade hit shows no spark in the original either. Sora's combo rows (ATKP 126-134) carry DamageEffect 1; bosses such as B_BB110, B_BB120, B_BB130, B_MU120, B_LK120, B_HE020, B_EX100, B_EX330 hold a `0x1_00000200` element. Only ATKP rows 230 and 1490 use a random count.

## Changes

- `EffectRequest::Hit` carries a `HitContainer` (Keyblade, second Keyblade, Sora's shown kit, or a named PAX), the context bits and the zero flag; `hit_pick` / `hit_bits` port the pick and the shift. The handler starts 00effect element 0x12 for a zero hit.
- New `EffectRequest::Damage`: the victim's damage effect on its own container.
- `enemy_battle::HitGate` reads pattern bit 13, the "cannot be damaged" test, the resists and +0x120 bit 9 from a script actor (`ScriptBrain::hit_gate`, `made_hit_gate`); the hand ports give their resists.
- `enemy_battle_hits`: the sound, victim sound, spark and damage effect follow the gate, counted or not, instead of only a damaging hit (`hit_feedback`). Objects a script made get sparks too (`made_targets`). An enemy's attack on Sora now sparks with context 4 while Sora cannot be damaged, plays its sound, and starts element 0x12 against a zero resist (`sora_hit_feedback`); `EnemyHit` carries the context.
- A limit's attacks with ATKP flags bit 1 take the limit file's container (`OutVolume::container`, `party_limit::land_attacks`).
- A wall spark uses the swinging Keyblade's container (`EffectRequest::Wall::second`).
- `battle_tables::Attack::damage_effect` (+0x24). Spell sparks (`magic_room::spark`, `party_room::spell_spark`) take the context.
- `examples/hit_effect_census.rs`: lists the hit elements, element 0x12, the ATKP hit fields and zero resists of the installed game.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS (private clone) |
| `cargo test --locked -p main -p data` | PASS (private clone), new tests for the pick, the shift, the gate and the contact point |
| Full `cargo test --locked` / `cargo build --locked` in the shared checkout | NOT RUN: the shared checkout does not build with other threads' unfinished edits |
| Live launcher-path run, Dark Thorn (bb05, programs 114/79), release build with a local-only screenshot hook | PASS: Sora's combo (ATKP 126, 128, 147) starts W_EX010 element 1, the finisher (129) element 2; every hit also starts B_BB110's damage element 17 one unit above the contact, with ATKP sound 500000 and victim sound 241000; Dark Thorn's attack 412 on invincible Sora starts its context-4 element 5 |
| Random pick, zero-resist spark, limit container, made-object sparks, second-Keyblade wall spark in play | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- The LCG is the original's draw, but its state is shared by more than a hundred routines, so the value at a given hit is not the original's.
- ATKP flags bit 3 (the partner's container) is not modelled; the hit falls back to the attacker's container.
- A made object's own victim sound and damage effect are not started: its object entry is not tracked.
- The legacy Shadow paths keep context 1 and spark only on a counted, damaging hit.
- The element's sound still plays when the effect starts rather than when its start wait elapses (FUN_1402c58f0), as before.

## Verdict

PASS for the build and tests in the private clone and for the live run's main paths; the rare paths above are NOT RUN.

## Next

The partner container (bit 3), made objects' entries, and a side-by-side capture against the installed game.
