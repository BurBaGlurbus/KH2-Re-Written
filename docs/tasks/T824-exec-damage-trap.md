# T824 — `trap_enemy_exec_damage` (2:0) runs the object's reaction (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T824 |
| **Gate** | G-SCRIPT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 10) |
| **Prerequisites** | the enemy damage record (T262-era `damage.rs`) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125e` |

Private evidence (outside the checkout): FUN_140431b10 in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r10a\`; the damage-record notes in `research\sephiroth-01\revenge-01\revenge-damage-death-spec.md` §2.4.

## What the original does

2:0 FUN_140431b10 takes the object (argument 0) and the damage record (argument 2) and calls the object's vt+0xc8. For a battle object that is FUN_1403d2fe0, the reaction to the record. It returns at once when the record already had its reaction (flags bit 0). The installed scripts call it from F_MU030.

## Changes

- 2:0 was only reported. Now `Object::exec_damage` runs the reaction unless the record had it.
- The reaction (`Object::react`) now reads the damage record kept on the object, instead of the hit in hand. The record already held the direction; it now keeps the attack's knockback values too (`Sysobj::damage_knockback`, ATKP +0xc / +0xe).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy --all-targets --locked` | PASS |
| A room where F_MU030's script calls it | NOT RUN |

## Uncertainty

- [I] The record is taken as the object's own last one. The trap's record argument is not read, because the scripts pass the record their damage trigger handed them.

## Verdict

PASS at build level.

## Next

#61's other reported-only calls.
