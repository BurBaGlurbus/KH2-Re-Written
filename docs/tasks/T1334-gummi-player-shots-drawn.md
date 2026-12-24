# T1334: Gummi ship's own shots are drawn, with their hit sparks (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1330 (gun blocks), T1332 (search shots). |
| **Build/source identity** | local main after dc2bba64; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

- FUN_140201140 builds each single gun with its own shot kind: 0x1ed kind 0x41, 0x1ee 0x42, 0x1ef 0x43. The spreads
  0x1f0, 0x1f1 and 0x1f2 use 0x40 (FUN_140203330's last argument).
- FUN_140222100 sets up the player shots (gb::PLAYER_SHOT, vtable 0x1405b5d38):
  - One pool per kind: 0x40 and 0x56 have 0x100 slots, 0x41..0x43 have 0x80.
  - Each pool's matrix list is handed (FUN_1402bebd0) to one element of the third PAX of `60gb_effect.bar` (container
    DAT_140aea3b8, FUN_1401f0080). The element is the one with category 0x1_0000_0000 and the kind's bit
    (FUN_1401efea0: 0x40 is 0x1000, 0x41 is 1, 0x42 is 2, 0x43 is 4).
  - A 0x40-entry point list (DAT_140af8548) goes (FUN_1402bebe0) to the element of category 0x8_0000_0000 | 0x1000.
- FUN_140222c30 (draw) writes the shot's matrix entry. Its axes come from the direction and the world's up, as the
  enemy lasers'.
- FUN_1402234a0 sets the entry's look: alpha 0x80 and size byte 5 (DAT_1405b5d88). The draw adds a step of 0
  (DAT_1405b5da0) to the size byte, kept at most 5 (DAT_1405b5db8).
- The update (FUN_1402228b0) never changes +0x7c, so the draw's last-10-ticks alpha stays 0x80.
- FUN_1402233f0 (hit) takes the first point entry whose alpha is 0. It writes:
  - the hit's place;
  - alpha 0x80 and frame 0;
  - a turn byte from the shared random number (`DAT_140783ca0 *= 0x10dcd`, `/ 0x1010102`);
  - size 10.
- The gun's fire (FUN_1401f1110) starts its kind's flash element (category 0x2_0000_0000 and the bit; element 0,
  program 239). It hands that element no list, and FUN_1402bebf0 then gives the draw none, so the flash draws nothing.

## Changes [Rewrite]

- `gummi::ship::gun_blocks` returns each block's shot kind. The flight's `GunBlock` keeps the kind, and its shots
  carry it.
- `gummi::ship::Shot::player_beam` builds the matrix entry and look.
- `gummi_flight/fx.rs`:
  - It loads the archive's third PAX.
  - It starts the four pools' elements once and hands each the list of its kind's shots, placed in the world.
  - It keeps the 64 spark entries, fills one per hit, and reads back the looks the draw steps.
- No flash is started for the ship's guns, matching the game.

## Runs

Private run folder `kh2-issues-out/pass-20261215/runs`. Command: `EXTRA="--plan N" gummi.sh <tag> <ticks>`.

- `pd38` and `pf5`: the shots show as glowing blue-white sprites along each gun's way. Before this change nothing drew
  them.
- `pfa` and `pfb` (a temporary flash build, since removed): the flash element started (logged), and the captures with
  and without it were pixel for pixel the same. The point program got no list.
- `ps5`: white rings at enemies as the score rises, which are the sparks.

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi -p main --bins --no-deps: no finding in the changed files. Other threads' files still have four.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The spark's place is the shot's place at the hit; FUN_1402233f0 is passed a place, which is not traced further.
- [I] The random number starts at 1. The game shares it with other users.
- [I] Kind 0x56's pool (another ship class) is not built.
- The pools' slot limits are applied by taking the first shots of a kind.

## Verdict

PASS at run level; NOT RUN against the game.

## Next

The laser guns (0x1f3..0x1f5, gb::PLAYER_BOMB kinds 0x49..0x4b) and the missile guns (0x1f9/0x1fa,
gb::PLAYER_SEARCHING kinds 0x47/0x48).
