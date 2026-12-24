# T552 — Twilight Town: the Struggle's orbs are knocked out and picked up

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("keep working", issue #174). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T551 (Struggle counts), T550 (mission counts). Build identity: branch `issues-struggle-orbs` from local `main` at `d6ea25b0` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\coliseum-rounds-20261110\` (`vt-prizeobj.txt`, `refs-prizett.txt`, `refs-ttdrop.txt`, decompiles `d\r23`, `d\r25`, `d\r27`). Run: `%USERPROFILE%\kh2-issues-out\struggle\h4.jsonl` (config `.local\test-room\struggle-tt04-hayner.json`, `--enemy-combat-tour`, `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_END=1800`).

## What the executable does

- `YS::PRIZE_TT` (objentry 0x5f4) is a prize class with its own singleton (DAT_142aea190, constructor FUN_140410030).
- The damage routine FUN_1403d2fe0 calls FUN_140410100 with each damage record: the struck object's side is `~(+0x6c8 >> 7) & 1` (0 for the leader, Sora; 1 for anyone else). The record's reaction (+0x26) through FUN_1403ce980 picks how many orbs come out: 3 for classes 0, 2 and 3, 15 for 4, 5 and 0xe, none otherwise, at most what that side's count holds. The count drops by that many (FUN_1403fb2b0) and the orbs are made at the struck object (template 0x1405ce6e0 + 2·side, pickup centre 27.9 up).
- Each landed orb (slot 44, FUN_14040ff50) goes to the first battle object of the list in reach (FUN_1403dc500 from its centre) that is not in motion states 10..39 or 0x8c..0x96 and not flagged +0x194 bit 6; that object's side gains one.

## Changes

- `test_room::struggle_orbs`: the knock-out count, the drop on a hit, the orbs' fall and the pickup (Sora first, then the standing opponents), `PRIZE_TT` found in the place's sets.
- `test_room::enemy_battle_hits`: a hit on an opponent and a counted hit on Sora knock orbs out when the place has a `PRIZE_TT`.
- `test_room`: `Game::struggle_prize` and `struggle_orbs`, set and cleared as a place becomes current.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (2 new tests) | PASS |
| TT04_MS00 with the combat tour (`h4.jsonl`): counts 100/100 → 97/103 (tick 300) → 130/70 → 172/25 → 200/0; 103 orbs out of Hayner, 6 out of Sora; Sora took 106, Hayner 3; the full count won the match (`mission_complete(-1)` at tick 1177) | PASS |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The battle list's order is taken as Sora, then the opponents; the opponents' reeling and +0x194 tests are not applied.
- [I] The orbs fall as the ordinary prizes do (FUN_1404132d0's factors are not traced for this template).
- [Not built] The orbs are not drawn; the counters and timer on screen; the round / countdown banner; FUN_140410090 (a second maker, reached only by data references).

## Verdict

PARTIAL: a Struggle match can be played to its result in the room by the orbs; what is on screen for them is open.

## Next

Draw the orbs (the template's prize model) and the `ct_t` / `ti_t` counters.
