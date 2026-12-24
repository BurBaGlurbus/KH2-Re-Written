# T1421: Gummi ship's bank and dodge roll follow the view mode (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | Gummi finish thread, 2026-12-19. |
| **Prerequisites** | T541 (the ship's move, dodge and bank), T1326 (the field's view modes), T1420 (scripted turns). |
| **Build/source identity** | worktree branch `gummi-finish` (after a52a0cd7); installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- **FUN_1401fd930 (the bank, ship +0x5cc).** The bank leans against the stick (+0x438) only in field modes 0 and 2
  (FUN_1401e9aa0 / FUN_1401e9a90). In modes 1 and 3 its target is 0. While the ship rolls (+0x140c bit 14) the
  target is 0 too. In mode 2 the target is multiplied by DAT_140623c48 = -1.0.
- **The dodge (FUN_1401fe860's start, also FUN_1401fe060 and FUN_1401ff630).** The roll speed +0x5d0 is playerparam
  +0x48 × one degree, negated (DAT_140623c48) when the dodge's way +0x458 is not below 0. In mode 2
  (FUN_1401e9a90) it is negated again.

These are the "dodge's mirror" T1326 left open. FUN_1401e9a90 has five callers: FUN_1401ee3f0 (T1420's camera cue),
FUN_1401fd930, FUN_1401fe060, FUN_1401fe860 and FUN_1401ff630. This record covers the last four.

**The "enemy routines that read the view mode".** T1326 listed FUN_14022d0b0, FUN_14022d520 and others as these. They
are not enemy routines:

- FUN_14022cef0 (called from FUN_1401ff840, the ship's family) switches on its +0x88 to FUN_14022f100, FUN_14022d520,
  FUN_14022e8a0, FUN_14022d0b0, FUN_14022dfa0, FUN_14022ef20, FUN_14022ec70 and FUN_14022d970. Each follows the main
  ship (+0x90) and takes the ship's x in modes 0/2 and its z in modes 1/3 (FUN_14022ce80). These are the Teeny ships'
  formations.
- FUN_140228900 / 930 / 960 / 990 answer the scripts whether the mode is 0 / 2 / … (an INT, tag 0x544e4940). They are
  enemy-script calls of table 3.

## Changes [Rewrite]

- `gummi::ship::Ship::tick` takes the field's mode:
  - the bank's target is 0 outside modes 0 and 2, and negated in mode 2;
  - the dodge's roll speed is negated in mode 2.
- `gummi_flight` passes `f.field.mode`.
- Tour aids:
  - `KH2RW_GUMMI_STICK=<from>-<to>:<x>:<y>,...` holds the stick over those ticks of play;
  - `KH2RW_GUMMI_DODGE=<tick>,...` presses the dodge.

## Runs

| Run | Result |
|---|---|
| `bank2` (route 1-1, `KH2RW_GUMMI_STICK=1000-1100:1:0,3900-4000:1:0 KH2RW_GUMMI_DODGE=1150,4050`) | Mode 0 (tick 1640): bank -1.047, and the dodge's roll first goes negative (-0.853). Mode 2 (tick 4540, after the scripted turn at 4371): bank +1.047 and roll +0.853, the mirror. |

## Checks

- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- clippy (`-p gummi -p visual -p main --no-deps`): no finding in the changed files.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The stick's move itself is not mirrored here. FUN_1401ffe80 was not re-read for the modes.
- FUN_1401fe060 / FUN_1401ff630 (other dodge starts: playerparam flag bit 10 on FUN_1401fe060) are not reached by
  anything built.

## Verdict

PASS at build and unattended-run level. NOT RUN against the game.

## Next

The Teeny ships (their formations FUN_14022cef0) and the table-3 view-mode calls (FUN_140228900..990) with the other
enemy-script calls the later routes need.
