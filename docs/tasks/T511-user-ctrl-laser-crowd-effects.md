# T511 — The UserCtrl effect programs and the crowd of lasers' look

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project coordinator (GitHub issue #65).
Gate: effects (P20 work); no gameplay gate moves. Prerequisites: T150 (effect VM), T444 (the final
Xemnas's crowd of lasers), T510. Build: local `main` at `9a8e6333` plus T510 and this change, built
in a separate worktree and target folder; package 0.1.2, Rust 1.99.0 Windows MSVC, release for the
run. Source: the selected Steam KH2FM build 15194255, validated at the run; the install was only
read. Plain headless Ghidra 12.1.4 on a read-only project copy; no Ghidra MCP.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\lockon-ko-20261108\`
(decompiles `out\u1`, `out\u2`; program table records `d3.txt`, `d4.txt`; constants `d5.txt`;
references `r3.txt`), the T444 decompiles in `research\rc-enemies-20261107\out\x29`..`x32`, and the
run `%USERPROFILE%\kh2-lockon-out\eh20b` with its `.jsonl` log and captures.

## What the executable does

- The program table (record 0x50 bytes from 0x14077d970 for program 203) gives 239 a draw
  (FUN_1404db590) and a create (FUN_1404db5c0), 242 a draw (FUN_1404db660 → FUN_1404e2fe0) and a
  create (FUN_1404db6c0); neither has an update. The creates put the instance on draw layer 3.
- An object hands an element's instance a list: FUN_1402bebe0 (flag 0x40000) or FUN_1402bebd0
  (flag 0x80000), the list at +0x48 and its length at +0x50. Before the instance draws,
  FUN_1402bebf0 makes them current (DAT_140b60268 / +0x264 and DAT_140b60270 / +0x278).
- 239 draws one sprite at each 0x10-byte point; 242 draws each 0x40-byte segment as `copies`
  sprites spread over `length` along its direction (+0x20), from its position (+0x30) back by half
  the length. An entry's last four bytes are its look (alpha, flip-book frame, a turn about the
  view axis, size in tenths); the float 1.0 there means "never set" and draws plain at size 1. A
  looked entry steps its frame each draw, and a shape that does not loop clears the alpha at its
  end. The draws write into the object's own lists.
- The crowd of lasers (FUN_14053a3f0) starts element 0xe on its segments and 0x46, 0x45, 0x46 on
  its mark lists: +0 (10, where beams struck; FUN_140538920 writes alpha 0x80, a random turn, size
  3), +0xa0 (10, where Reflect turned them; no turn) and +0x140 (200, where beams went out;
  FUN_1405393e0, a random turn, size 6). A beam's segment starts as an identity matrix (look 1.0);
  its fade-in writes frame 0, turn 0, size 1 (FUN_140539ab0).

## What changed

| Change | Where |
|---|---|
| Programs 239 and 242: their draws, the look and its frame step, the create's layer; `Instance::user` holds the lists | `visual/effect/src/user_ctrl.rs` (new), `lib.rs`, `programs.rs` |
| The crowd keeps its beams' look bytes and its three mark lists, written as the executable writes them (the turns take steps of the crowd's random draw, as they take the shared one) | `game/enemy/src/traps/laser.rs` |
| The boss host reports the crowd; the room starts the four elements of the owner's container while a crowd exists, feeds them their lists in the scene's frame each frame, and hands the looks the draws wrote back to the crowd before its next update | `test_room/enemy_script.rs`, `enemy_battle.rs`, `test_room.rs`, `drive_fx.rs` |

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` (1549 passed; new: three UserCtrl draws, the crowd's looks and marks) | PASS |
| eh20, battle 74, `atk_crowd_laser` once (`KH2RW_AREA_ENEMIES=1`, `KH2RW_ENEMY_BOSSES=1`, `KH2RW_TOUR_RC_MASH=1`, `KH2RW_TOUR_ACTS=atk_crowd_laser`, `KH2RW_TOUR_ACT_ACTOR=1`, `KH2RW_TOUR_ACT_SWEEP=2000`, `KH2RW_TOUR_END=1500`): the crowd starts at 453 and its elements 14, 70, 69, 70 at 454 (DPDs 4, 5, 9, 5) with no unsupported program reported; 935 contacts; captures at 1100 and 1400 show the ring of beams, beams in flight and the flash where they strike | PASS (`eh20b`) |
| Against the installed game | NOT RUN |

## Uncertainty and what is not built

- The plain entries' matrix (`DAT_142b0ef60`) is taken as no rotation; the draw-state bits (key
  bytes +0x10 / +0x11, 242's +0x1c / +0x1d) and the alpha-0xff flag are not modelled.
- The lists' depth sort (FUN_14053a7b0) is not built: the marks draw in list order.
- The elements end when the crowd does ([I]: their end in the executable was not traced).
- The ribbon program's object space (14 elements in B_NM110, N_HB580, B_LK110 and N_CM000) still
  has no list: which native fills it was not traced.

## Verdict

PARTIAL for #65: 239 and 242 run on the only installed user of them, the final Xemnas's crowd,
and draw in the run above; the ribbon's object space and an in-game comparison remain.

## Next

Trace the native that fills the ribbon's object list for those four objects.
