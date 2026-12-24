# T825 — The battle state holds while a party member's act script runs (#163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T825 |
| **Gate** | G-AUDIO/G-PARTY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 10) |
| **Prerequisites** | T816 (the limit term) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125e` |

Private evidence (outside the checkout): FUN_1403c5bd0, FUN_1403c5440, FUN_1403c55f0, FUN_1403c5750, FUN_1403c4e90, FUN_1403c4f50 and FUN_1403c5030 in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r10c\`; the references in `r10b.txt`, `r10d.txt`, `r10e.txt` and `r10g.txt`; FUN_1403c5170 and FUN_1403c5ec0 in `r10f\`.

## What the original does

DAT_142a23a70 is a list of running script programs.
- FUN_1403c4e90 appends a record: the program, its owner, a timer, and the next record.
- FUN_1403c5170, a special command's runner reached from FUN_1403a9dd0, plays the command's motion and appends the special's act there. FUN_1403c5ec0, from trap FUN_140432cd0, appends a script it starts.
- FUN_1403c55f0 drops the finished programs (FUN_1403e1c80 == 1), unless status bit 5 is set. FUN_1403c5440 empties the list.
- FUN_1403c5bd0, the battle-state term T816 left open, answers yes when a record without +0x38 bit 2 has a live owner of the party class: +0x6c8 bit 14 set, bit 22 clear.

## Changes

- `party_members::Member::act_running`: the member's attack is a special with a script act, and the member is not KO'd.
- `room_music::battle_target` holds the battle state while any party member's act runs, beside T816's limit term.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p player -p main --all-targets --locked` | PASS |
| A run with a member's act special against the music's battle switch | NOT RUN |

## Uncertainty

- [I] +0x6c8 bit 22 is read as the member's KO, and record +0x38 bit 2 is not modelled.
- [U] The scripts that trap FUN_140432cd0 starts are not counted. Only the members' specials are.

## Verdict

PASS at build level.

## Next

#163: ranges 0x17 and 0x33, stealth, the Gambler's Sora side.
