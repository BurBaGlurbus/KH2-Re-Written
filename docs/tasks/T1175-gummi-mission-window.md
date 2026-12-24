# T1175 — The Gummi flight's mission window during the opening (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: the Gummi flight's opening; no gate moves. Prerequisites: the opening
(T1173), the result panel (T903), the rank rules (T900). Build identity: local `main` at `a7817265` plus this change,
Rust 1.99.0 Windows MSVC, a release build (another thread's uncommitted edits were in the working tree; this change
touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_14020ff40, FUN_1402378a0, FUN_140239ca0, FUN_1402392f0,
  FUN_140238a30, FUN_14023af90, FUN_1402381c0, FUN_140239580, FUN_140211b30, FUN_140211b50, FUN_140211b60,
  FUN_140211b70, FUN_14023a950, FUN_14023a990, FUN_14023a9a0, FUN_140237570, FUN_1401ffe40, FUN_140151ae0,
  FUN_140151b30, FUN_140207650, FUN_140207660, FUN_140209980, FUN_140209950;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\gw0`, `gw1` and `gw3` (`gummi.sh` with `--load-image`, saves made from
  `gummi-menu.sav` by `rec.py`, which rewrites one mission record and re-seals the save).

## What was left

T1173 built the opening's camera, effect, sounds and fades, but not the window the game shows during it ("banner ...
not built").

## What the game does

- The opening (FUN_14020ff40) ends its state 1 (the look, or Decide) with FUN_140211b70, which puts the result panel
  object (gb::MENU_RESULT, DAT_14072c5e8) in its state 1. Both ways out of state 2, the launch and the skip, call
  FUN_140211b50 (state 9).
- The panel's update (FUN_1402378a0) in state 1 goes to state 4 while the ship idles (FUN_1401ffe40: its +0x5d8 is 1,
  as it is through the opening), else to the result's banner. State 4 builds the window (FUN_140239ca0), state 5 lays
  it each frame (FUN_1402392f0, FUN_140238a30), state 9 fades every part over 20 ticks (FUN_1402381c0,
  FUN_1401f38f0(part, DAT_1405b5738)).
- FUN_140239ca0 on SEQD 7 of `gumibattle/sprite/us/sprite.bar`:
  - on a record that is a level-1 one never cleared (FUN_140209980): only group 4 (the route's name), then sound
    0xf372c is not played while the ship idles;
  - otherwise the same parts as the result's left column (the EX mark 0xa8 when FUN_140151b30, the panel 1, the level
    0x2a / 0x2d / 0x30, 0x9d, the rank label 0x65 with the rank's letter, the record's value by the level's rank kind),
    shifted 85 left;
  - then, while the saved rank is below the level's top (6, or 16 on level 3), the next rank's target (FUN_140207660:
    the rank.bin threshold of the saved rank), unshifted: by kind (FUN_140207650) a medal label (0x80, or 0xaf for
    11..28, 0xb1 for 29 and 30) with the value's medal (SEQD 0, 3v + 1) and two digits (0x35.., blank 0x3f), a ships
    label 0x8d with four digits (6.., blank 0x10), or a score label 0x9a with seven digits (0x12.., blank 0x1c); and
    sound 0xf3736.

## Changes

- `gummi::goal::OpeningStep::Window`: state 1's end.
- `visual::gummi_result::ResultPanel::window` and `close`: the window's parts and its fade. `ResultInput::target`
  (none for the result).
- `gummi_flight`: the flight keeps the handed-over save's record (`saved`) and the window's state (`window`);
  `hud::window_tick` / `window_draw` build, step and draw it with the route's name (sys `route_name`) in the system
  font. The log has `gummi_window_open` and `gummi_window_closed`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p gummi -p visual -p main --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| release build | PASS |
| `gw1`: route 1 level 1, a save whose record is rank D (2), medal 12, cleared; captures 150..300 | PASS. `Window` 122 opens the window (kind 0, target 18); the capture at 200 shows the route's name, the record column (rank D, medal Lv 12) and "Next target" with the medal and Lv 18; `Launch` 243, closed 262, the capture at 262 shows none of it; `FadeOut` 395, `Play` 435 as before |
| `gw0`: no save | PASS. Only the route's name |
| `gw3`: level 3, a record of rank S+1 (7), score 2345678 | PASS. Kind 2: the record's score and the target score 3300000 |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The text box FUN_140238500 opens (message 0x184b, by pad bit 0x1b), which holds the opening while it is up (+0x169,
  FUN_140211b30), is not built.
- The target's parts are laid as the result's rows are (`row`), not re-derived from FUN_140238a30's own sums.
- Without a handed-over save the flight treats the record as never cleared and shows only the name.

## Verdict

PASS at run level for the window's three shapes; the text box and the installed game comparison NOT RUN.

## Next

#142: the text box; the party voice of the launch; state 5's return.
