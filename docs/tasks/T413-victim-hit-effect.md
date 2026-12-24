# T413 — A hit on Sora binds the attacker's victim element to him

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("fix issues on github until there's no issues", then "keep working on them"). Issue #155 (vt+0x38's battle work, which led here) and #67 (missing hit effects). Gate: development of combat presentation in the test room; no final gate is inferred.
Prerequisites: T150, T223, T224. Build identity: branch `issue-155-victim-fx` from local `main` at `9eb9e33` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy.

Private evidence (outside the checkout): `research\issues-20261106\out\` (`d6` the classes' vt+0x38, `d7`/`d8`/`d9` FUN_1403d24b0, FUN_1403d2850, FUN_1403d3730, FUN_1403d3dc0, `d10\1403d12c0_FUN_1403d12c0.c`, `d11` FUN_1402be6a0 / FUN_1402be780, `dd1.txt` DAT_140623bb4, `faac*.txt` and `d4` for +0xaac); the census `%USERPROFILE%\kh2-issues-out\census2.tsv`; runs `v1`, `v2` under `%USERPROFILE%\kh2-issues-out\i156\`.

## What the executable does

- The boss and field classes' vt+0x38 (FUN_1403f8ad0, FUN_1404193d0) is FUN_1403d36d0: it frees the battle part's eight attack slots (FUN_1403d24b0 marks those ATTACK objects freed, flag 0x800), kills the effect held at +0xd34 (FUN_1402be8a0), then runs the base removal (FUN_1403b4700, the same work as FUN_1403b2e10: free the script and motion, set +0x120 bit 28).
- +0xd34 is the victim element. FUN_1403d12c0, the hit routine, looks in the attack's container for a row of category `(1 << (32 + EffOnHit - 1)) | 0x400` for a player-character victim (+0x6c8 bit 7), `| 0x800` for any other, and FUN_1403d3dc0 starts it bound to the victim (FUN_1402c6b30(..., 1, 10000, victim)). The one it held fades out over 10 frames (FUN_1402be6a0 with `DAT_140623bb4` = 10.0). FUN_1403d3730, called from many mode routines, only lets go of a finished one (FUN_1402be780 tests the instance).
- FUN_1403bfd30's other removal condition, +0xaac equal to 0, is the object's scale factor (FUN_1403ccb90 multiplies the model's scale by it). FUN_1403b3200 sets it to 1.0 and FUN_1403cc730 steps it as a fade, but no routine in the exe starts that fade (every reference to +0xaac was listed), so it stays 1.0 and the condition never comes true. Nothing is ported for it.

The census lists 73 victim rows over 1060 containers: bosses such as B_EX110 (Axel), B_EX170 (Xemnas), B_AL100 (the Lords), B_LK110/120, B_EX160, N_HB630 (Sephiroth), the N_EX760 battle sets and seven map containers.

## Changes

- `EffectRequest::EnemyHit::sora`: the victim is Sora. On such a hit the attacker's 0x400 row starts bound to him (owner `VICTIM_OWNER`), and the one before fades out over 10 frames (`Game::fx_fade`, handled in `drive_fx`).
- `effect_census` lists the victim rows.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| `--sephiroth-tour` 3000 ticks (`v1`) | PASS: exit 0; his early attacks (1144, 1354) carry no victim row, and none started |
| `--sephiroth-tour` with `KH2RW_SEPH_TOUR_LOW=300:850`, 3600 ticks (`v2`) | PASS: exit 0; each of ATKP 1182's five hits on Sora started N_HB630 element 6 bound to his bone 67 (`victim_effect`, `drive_effect` owner 244) |
| How the element looks against the installed game | NOT RUN |

## Uncertainty

- A party member as victim (category 0x800): built in T414.
- An enemy as victim of Sora's hits gets nothing: the census finds no victim rows in his or the Keyblades' containers.
- The guard-state test before it (victim +0xd10..+0xd18 bit 13) is taken as met by every counted body hit [I].

## Verdict

PASS for Sora as the victim; the other victims are open.

## Next

#155: ranges at motion start, the rest of edge refusal, body pushes, riding platforms. The victim element on enemies and party members.
