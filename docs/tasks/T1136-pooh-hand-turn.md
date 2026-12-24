# T1136 — 100 Acre Wood: Pooh turns with Sora's hand (#198)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the 100 Acre Wood minigames' presentation in the test room only; no gate moves. Prerequisites: T490 (the
games in the room), T1108 (the gopher's carried object). Build identity: local `main` at `5ad23445` plus this
change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another
thread's uncommitted edits were in the working tree; this change touches none of their files). Source: the selected
Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): T490's notes on FUN_14055f800, FUN_14055ed70, FUN_14055c5e0, FUN_14055cd00
and DAT_1406057a0; the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\pt1` (po06) and `pt2` (po07).

## What was left

#198: "Pooh's turn while held isn't drawn". Pooh hangs from Sora's bone 0x43 in A Blustery Rescue (holding his
hand) and in Hunny Slider (riding), but the room drew him at the bone's place, upright, without the bone's turn or
his own.

## What the game does

FUN_14055f800 (A Blustery Rescue) and FUN_14055cd00 (Hunny Slider) attach Pooh to Sora at bone 0x43 (FUN_1403d9fe0).
FUN_14055ed70 / FUN_14055c5e0 zero his local place and turn him by DAT_1406057a0 = (-π/2, -π/2, 0). His world matrix
is the bone's times that local turn.

## Changes

- `drive_fx::sora_bone_matrix`: Sora's bone's whole matrix in scene coordinates.
- `pooh_room`: while Pooh hangs from the hand, his turn is the bone's rotation, then DAT_1406057a0 (x first). Models
  share the scene's axes, so the game's y/z flip cancels out. It applies to the Rescue's held Pooh and to the
  slide's riding Pooh, and is cleared while he is knocked off the sled. Every other drawn object keeps no turn.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| A Blustery Rescue, `KH2RW_POOH_TOUR=1` with `minigame-po06.json` (`pt1`) | PASS. At 1600 and 2400, holding Sora's hand, Pooh lies along Sora's flight, belly down with his head forward, as Sora does. Before, he was drawn upright |
| Hunny Slider, `minigame-po07.json` (`pt2`) | PASS. Riding, Pooh sits upright on Sora's shoulders at 700 and 1500. Knocked off at 2300, he is drawn without the hand's turn |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The order of the local turn's axes (x, then y) is [I]. The pictures look right for it, but the other order was not
  tried.
- Any scale in the bone's matrix is dropped.

## Verdict

PASS for the change: Pooh turns with Sora's hand.

## Next task

#198: the state that switches on PO06_PLAYER's attack groups, the knocked props' pushes, and props hitting each
other.
