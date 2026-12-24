# T1062 — Enemy hit reactions: Magnet's hold, letting go, pull-in hits, finish-blow mark

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba ("all enemy reaction commands", then "EVERYTHING":
the hit reactions as well as the Triangle commands). Gate: combat (P19 work); no gameplay gate
moves. Prerequisites: T262 (every enemy on its script), T1060, T1061. Build: branch
`wt/enemy-react` (local `main` `f35d8b8e` + this change) in the worktree
`../KH2FinalRewrite-react` with its own target directory; release for the runs. Source: the
selected Steam KH2FM build 15194255, validated at each run; the install was only read. Plain
headless Ghidra on a private copy of the read-only project
(`%LOCALAPPDATA%\KH2FinalRewrite\research\enemy-rc-t1060\`: `out/d3`..`d6` decompiles,
`out/modes.txt` the physics-mode table, `out/vt2.txt` the mode vtables, `out/consts.txt`,
`out/disp_d08.txt`); no Ghidra MCP.

## What was compared

FUN_1403d2fe0 (the enemy classes' reaction, vt+0xc8) and its helpers against
`game/enemy/src/damage.rs`: FUN_14040a8e0, FUN_1403da520 / FUN_1403da250, FUN_1403cea00,
FUN_1403ceab0, FUN_1403cedc0, FUN_1403d43b0, FUN_1403d3840, FUN_1403d4800, FUN_1403d4960,
FUN_140410300, FUN_140409d30, FUN_1404036f0, FUN_14040fbf0, FUN_140410100, FUN_1403f8310.

Already matching: the knock slide (strength × 0.1, a negative strength flips it), the ground
flinch (10..13 by side and height), the aerial flinch (14/15 with motion 4 behind and the hop of
50 at HitBackToJump), the blow (16 / 18 by side, KB1/KB2 for a blow original, the system's
defaults otherwise, mode 4 or 8), the large hit (23 / 24, idle behind), the stop request and the
Struggle orb drops (FUN_140410100, `struggle_orbs.rs`).

## Differences found and ported

1. **Reaction class 5 (Magnet's pull) did nothing to a scripted enemy.** The host's
   `Brain::capture` answered false for script brains, so a Magnet hit set the actor's error ("this
   source brain's magic capture is unqualified") and stopped it. Since T262 every ordinary enemy
   runs on its script. FUN_14040fbf0: the object keeps the attack (`+0xcf8`), a hold radius
   between the ATKP's KB1 and KB2 (`+0xd00`), the ATKP's spin (`+0xd04`) and the motion
   (`+0xd08`: 20 with the attack before it, 21 behind), plays it, turns toward the centre
   (FUN_14040fa50) and enters physics mode 0xe (flags 0x311), or 0xf (0x112) when it flew or held
   its arc. The modes' slot 8 (FUN_1404097a0 / FUN_1404097f0 → FUN_14040f8e0) moves it by a pull
   of (distance − hold) × 0.1 within ±20 plus the direction turned a quarter about Y times the
   spin, over the two-frame step (× 2.0); slot 7 (FUN_14040fb60 / FUN_14040fb10) faces the centre
   and, once FUN_1403d22d0 let the attack go, mode 0xe hops by `rand × 20` (FUN_140409b00 →
   FUN_1403cbc30, mode 1) and changes to motion 4 over 8 frames, mode 0xf goes to mode 5 and
   motion 0 over 8. A small hit while held (mode flag bit 4) flinches in the air with the held
   motion behind it (`+0xd08`).
2. **A carried object is let go when hit** (FUN_1403da520 / FUN_1403da250) by any reaction whose
   class is not 0 or 2, before the reaction plays; from `enemy_exec_damage` the attach's routine
   is queued as `obj_detach` does.
3. **Original reactions 15 to 18** turn the record's direction to point from the object to the
   player (DAT_142a105d0), flattened, before the reaction: those hits push toward Sora.
4. **The finish-blow mark**: a blow clears `+0x124` bit 17 and sets it for an original reaction 6,
   7, 10 or 11 (FUN_1403cedc0), which `trap_obj_is_finish_blow` reads.

| Change | Where |
|---|---|
| `Magnet` hold state, modes 0xe / 0xf flags, `magnet_hold` / `magnet_follow` / `update_magnet` | `game/enemy/src/sysobj.rs`, `sysobj/air.rs`, `sysobj/frame.rs` |
| Held flinch goes back to the held motion; let go when hit; reactions 15..18 aimed at the player; finish-blow mark | `game/enemy/src/damage.rs`, `traps/service.rs` |
| Script brains take the hold and follow the volume; the release draws from the engine generator | `main/src/test_room/enemy_battle.rs`, `enemy_script.rs`, `enemy_battle_hits.rs` |
| `KH2RW_TOUR_CAST_MAGNET=1`: the tour's casts are Magnet [tour setup] | `main/src/test_room/enemy_battle_tour.rs` |

## Runs

Private run folder `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\`, roster tours in the debug
arena, `KH2RW_TOUR_CAST=90 KH2RW_TOUR_CAST_MAGNET=1`.

| Run | Build | Result |
|---|---|---|
| `m0` (Hook Bat, Soldier) | main `5a0a5b3d` | 7 casts, no Magnet hit landed in the run |
| `m1` (Hook Bat, Large Body, Soldier) | this change | 4 Magnet hits (ATKP 658), no actor error; Hook Bat held in 20/21 (ticks 199–393), Large Body held in 20 from 928 to 1055, then fall motion 4 and landing motion 5 |

## Checks

- `cargo fmt --all --check`: PASS.
- `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`: PASS.
- Tests: NOT RUN (the project keeps two tests; neither covers this).

## Uncertainty

- Nothing was compared with the installed game running.
- The hold radius is drawn by the room's generator between KB1 and KB2, not the engine's
  DAT_140783ca0 [I]; the release's rise is drawn from the engine generator when the host sees the
  volume end, a frame before the mode's own tick [I].
- The held object's path was not measured against the volume's centre in a run; only the motions
  and the release are logged.
- A Light Cycle rider's reactions (action 0x17, FUN_1404036f0) are not ported (#169's).
- FUN_1403da250's return to the mode it was caught in (`+0x6a8`) stays the ground mode [I].

## Verdict

PASS for the slice: Magnet holds and releases scripted enemies; the three smaller reaction rules
follow the executable.

Next: Magnum Loader and Gambler, Merge, Xigbar 491/598, Lingering Will's deck.
