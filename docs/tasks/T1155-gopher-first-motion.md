# T1155 — Hunny Slider: the gopher and its balloon play their first motion before the knock (#198)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the 100 Acre Wood minigames in the test room only; no gate moves. Prerequisites: T1090 (the knocked gopher's
motion), T1108 (the object the gopher carries). Build identity: local `main` at `cae5bb98` plus this change, Rust
1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's
uncommitted edits were in the working tree; this change touches none of their files). Source: the selected Steam
KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\gopvt`):
  - MGHachimitsuGopher's four vtables, 20 slots each, decompiled;
- the gopher's and the balloon's objentry rows and motion sets, listed with local, uncommitted changes to the
  `objentry_row` and `bar_list` examples;
- the run `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\gop4` (`minigame-po07.json`, `KH2RW_POOH_TOUR=1`,
  captures at 3100, 3150 and 3190), and the crop `runs\gop4_crop2.png`.

## What was left

- T1090: "The gopher's motion before the knock (on the course, in the hold) is not traced; it stays the still model."
- T1108: the balloon "plays no motion".

## What the game does

- The knock (FUN_140561600) is the only place in the gopher's class that starts a motion.
- The class's other slots do not set one:
  - its step, FUN_14055ffc0 → FUN_1403d3730, and its flight;
  - its update, FUN_1405600c0 → FUN_1403b4460, and its hold;
  - its end, FUN_1405602b0.
- So before the knock, the generic object step plays the motion the gopher was made with. The balloon it carries
  (objentry 0x662, PO07_F_PO060_S) does the same.
- The motion sets:
  - the gopher's (PO07_N_PO090.mset) has one motion, entry 0 (`01A`);
  - the balloon's (PO07_F_PO060_S.mset) has one raw-format motion, entry 0.

## Changes

`pooh_room::present`: before the knock, the gopher and its balloon are drawn with the animated objects, each in its
motion 0 on the room's clock. Before, both were still models. An object whose motion 0 can't be read is still drawn
as a still model.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on `pooh_room.rs` | PASS |
| `perf-diag` release build | PASS |
| po07 with the slide tour (`gop4`), captures at 3150 and 3190 | PASS. The gopher sits on its red balloon ahead of Sora, drawn in its motion's pose (arms out), with the balloon's tied end below it |
| Which path the balloon took (animated, or still because its raw motion wasn't read) | NOT RUN: no log records it |
| The motion seen moving across frames | NOT RUN: the gopher is about 40 pixels tall in the captures |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] An object is made in motion 0. The objects' common start was not read again for this.
- [I] The motion's clock is the room's clock, not the gopher's spawn tick.
- While Sora holds the gopher, neither the gopher nor its balloon is drawn (the room's existing rule).

## Verdict

PASS for the change: the gopher plays its own motion before the knock. Whether the balloon's raw motion plays was
not confirmed.

## Next task

#198: props hitting each other, and the state that switches on PO06_PLAYER's attack groups.
