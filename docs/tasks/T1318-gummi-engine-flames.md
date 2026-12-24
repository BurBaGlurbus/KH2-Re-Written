# T1318: Gummi engine flames (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1314 (the flown ship's parts), T1315 (spinning parts), T871 (the flight's effects). |
| **Build/source identity** | local main after 23a6b228; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

gb::DECOGUMI_ENGINE's step (FUN_14023eba0, after the bone turn T1315 built) handles the engine flames.

- While the ship's state (+0x5d8) is 1 (FUN_1401ffe40) or 3, the goal (FUN_1401ffdf0), objects 0x247, 0x248 and 0x249
  each start one effect, once (kept at +0x560):
  - the effect is FUN_1402c6e00(container, n, start, 0, 0, 0), with n = 0, 1 and 2;
  - the container is FUN_1401f0090 = DAT_140aea3e8. FUN_1401f0180 fills DAT_140aea388, DAT_140aea3e8 and DAT_140aea3b8
    from `60gb_effect.bar`'s type-0x12 entries 0, 1 and 2, so this one is the archive's second PAX.
- In any other state, a running flame is ended (FUN_1402be8a0: flags 0x10001, instance freed).
- The start record (FUN_1402c6e00 copies it):
  - move (0, 0, 0, 1) (DAT_140623df0);
  - turn (0, -π/2, 0) (DAT_1405b2e48 at +0x14);
  - scale (1, 1, 1) (DAT_1405b51d0);
  - the object at +0x30: the part's model (+0x240);
  - its bone at +0x38: 5 for 0x249, 0 for the others.
- The ship's state 1 is set by FUN_1401fd1e0 and FUN_1401ffcb0. The flight's start (FUN_140200b50) sets 2.

## Changes [Rewrite]

- `gummi_flight::body`:
  - `flame(object)` and `Mount`: element, the part's place, and the bone's bind matrix, turning when it is the
    spinning bone;
  - `PartModel::bones`;
  - `engine_place`: the ship's matrix in the effects' space, the same place and bank/roll as the drawn body.
- `gummi_flight::fx`:
  - reads the second PAX;
  - `flames` starts each mount's element once in `Init` or `Goal` and stops them otherwise;
  - each frame each flame sits at ship × part × bone (× its turn) × the start's turn × the element's own transform.
- The 0x25b rate is written as FRAC_PI_6 (clippy).

## Runs

Private: `kh2-issues-out/pass-20261215/runs`. Command: `gummi.sh <tag> <captures>` (route 1-1, plan 0xd2: parts 0x242,
0x247 ×2, 0x1f6 ×2, 0x1ed, 0x1f0).

| Run | Result |
|---|---|
| `fl1` | `gummi_engine_flame` element 0 for both 0x247 engines at tick 1 (the opening). The second PAX has elements 0..18. |
| `fl2` / `fl3` | The flames stop when the flight starts and start again at tick 9491 (the goal). At 9494 a dark, tapering trail runs back from the engines (`fl3/crop1.png`). The goal's white flash then covers the screen. |

## Checks

- rustfmt; cargo clippy -p main --bins --no-deps -- -D warnings: no finding in the changed files. Other threads' files
  still have four.
- cargo build --release -p main --locked: PASS.
- Tests: none added; the runs are the check.
- Compared with the installed game: NOT RUN. The advice picture `Basic Controls` shows the ship's engines with bright
  rings at the back, so the flame's colour here is unconfirmed.

## Uncertainty

- [I] The rewrite's `Init` (the opening, before the flight starts) stands for the exe's state 1.
- [I] The order the exe composes the start's turn and the bone in (FUN_1402bd510 and the bound element's update were
  not read).
- The trail looks dark in the capture. The element's own blend and colour were not checked against the game.

## Verdict

PASS at build and unattended-run level for when and where the flames run. Their look is NOT RUN.

## Next

Read FUN_1402bd510 and the bound element's update to confirm how the start record composes. Then compare one goal
frame with the installed game.
