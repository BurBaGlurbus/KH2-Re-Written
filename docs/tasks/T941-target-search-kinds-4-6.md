# T941 — Target search kinds 4 and 6 (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T941 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (enemy scripts thread, 2026-11-26) |
| **Prerequisites** | T700 (the searcher's TARGET shapes), T940 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/enemy-scripts-940` off local main 919db751 |

Private evidence: plain headless Ghidra decompiles and listings in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t940\` (`b`, `c`, `d`, `e.txt`, `f.txt`) and `%LOCALAPPDATA%\KH2FinalRewrite\research\enemy-scripts-t940\` (`g`, `r`), from a copy of the analysed project (the shared one was locked by another thread). The kind census over the 797 script listings came from a scratch script and is not kept.

## What the original does

`target_search(record, ai, kind)` (1:121, FUN_1404303a0) calls FUN_1403be2b0(record, kind, sysobj). By kind:

| Kind | Function | What it writes |
| --- | --- | --- |
| 0, 1 | battle target table | already translated |
| 2 | FUN_1403bee60 | Sora (the default answer already) |
| 3, 5 | FUN_1403be7f0 | already translated (nearest enemy shape, kind 5 with the preferred-target bias) |
| 4 | FUN_1403bea30 | the nearest TARGET shape by distance less its radius; shapes beyond DAT_142a1141c × SSTM +0x4c (the lock-on range) are skipped unless the object is a preferred target (+0x6c8 bit 10) and the scale is at least 1 |
| 6 | FUN_1403be4b0 with obj+0x150's +0x5c × DAT_142a1141c | the automatic-target chooser Sora's targeting already uses (`player::targeting::choose`); nothing at all when obj+0x150 is null |

- Kind 4 measures the range from a point the owner's vt+0x140 gives, and the distance from FUN_1403b5cb0's point (the object's own target position).
- FUN_1403bea30 does not apply FUN_1403ba900 (the live-HP test) that kind 3 applies.
- SSTM is DAT_142ae5760 (03system `pref`/`sstm`), and DAT_142a1141c is `player::targeting::SCALE`.

Census of literal kinds before the call or before the scripts' one-line wrapper:
- kind 4: F_WI360, F_WI360_PETE, M_EX780, M_EX780_HB, N_HE010_BTL, P_TR010;
- kind 6: none (45 scripts pass the kind in a variable).

## Before

Kinds 4 and 6 answered Sora.

## Changes

- `enemy::traps::target`:
  - kind 4 is `nearest_in_lock_range`;
  - kind 6 is `automatic_target` (through `player::targeting::choose`, with the object's position and heading);
  - both read the enemy-class objects' posed TARGET shapes (`searcher::posed_shapes`).
- `Env::lock_range` (SSTM +0x4c) and `Env::target_params` (an object's +0x150 targeting record). Both default to `None`, and a kind without its input still answers Sora.
- The room's `HostFacts::lock_range` comes from `EnemyGallery::lock_range` (already read from SSTM for Sora's lock-on). No host gives `target_params` yet.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings` | PASS |
| Roster run with M_EX780 (Aerial Knocker, a kind-4 caller): `run1.sh` in `%USERPROFILE%\kh2-issues-out\enemy-scripts-t940\` (`KH2RW_TOUR_ROSTER=1 KH2RW_TOUR_MODELS=M_EX060,M_EX780 KH2RW_TOUR_SLOT=900`, arena 07, 1800 frames) | PASS as a smoke run: no fault, no unsupported call, appear to death in 850 ticks. Which target its kind-4 search picked was not logged. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] Both of kind 4's origins are taken as the object's position (vt+0x140's point was not traced).
- [I] FUN_1403ba260's object tests are stood in for by kind 3's existing ones (alive, not withdrawn, enemy class). Kind 4 still drops 0-HP objects, which FUN_1403bea30 does not.
- [U] Kind 6 needs the object's +0x150 record. Which objects have one other than Sora was not traced, so without the host's parameters it answers Sora. The game would leave the record unchanged when the object has none.
- [I] TARGET shape heights (+0x12) are not kept, so kind 6's height band counts them as 0.

## Verdict

PASS at build level. The run is NOT RUN. #61's "search kinds 4 and 6" box is done in code for kind 4. Kind 6 is wired but waits on the +0x150 record.

## Next

- #61: obj+0x150 for kind 6, then the gap list (`tools/enemy_service_gaps.py`).
