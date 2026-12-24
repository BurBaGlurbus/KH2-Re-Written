# T1140 — Chests: a chest's item gets the same per-type steps as a purchase (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the field chests' item give in the test room only; no gate moves. Prerequisites: T338 (field chests), T1138 (the
purchase steps). Build identity: local `main` at `92094f92` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag`
release build in a target folder outside the checkout (another thread's uncommitted edits were in the working tree;
this change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install
was only read.

Private evidence (outside the checkout): T1138's plain-Ghidra pass (`research\issues-pass-20261202\out\ig1\`:
FUN_1403c3f00, FUN_1403c3fe0, FUN_1403c47a0); the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\ch1`, `ch2`,
`sb5`, `sb6`.

## What was left

#164's chest item lists, among the side cases still open, "item 0x20 and kinds 0x12/0x15". A chest's item went into
Sora's slots or the stock, and nothing else happened.

## What the game does

FUN_1403c3f00, the chest's item give, picks a place with FUN_1403c4d50. When the item goes to the stock, or is a
one-bit item, it runs FUN_1403c3fe0, the same per-type steps a purchase gets (T1138). When a consumable goes into Sora's
slots, it runs FUN_1403c47a0, the first-consumables list. Either way the item's obtained bit is set.

## Changes

- `shop_room::item_steps`: T1138's per-type steps for a list of (item, count before) pairs, shared by the shop's close
  and the chest:
  - the first-consumables list and shortcut 4;
  - a first spell's shortcut, with the owned tiers following the stock;
  - a form owned, with a Keyblade from the stock.
- The shortcuts start from Sora's record and are written back to it and the camp only when a step changed them.
- `chest::open` runs `item_steps` for its item, with the stock's count before the give.
- Torn pages (0x20) and the Atlantica checks already follow the stock (`chest::sync_holdings`).
- The log event is now `item_obtained`, for both callers.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| `--chest-tour` on `test-room-tt-a9.json` (`ch2`) | PASS. The chest gives item 131 (kind 1): `item_obtained` had 0, and there is no step for its kind |
| The shop again (`sb6`, T1138's run) | PASS. The Potion joins the list. The shortcuts stay [49, 51, 50, 52], as in T1138's run |
| `sb5`, the first version | FAIL: it wrote Sora's record's tiered shortcuts (120 ..) into the camp's copy with nothing changed. Fixed by writing back only on a change |
| A chest with a spell or form item | NOT RUN: no such chest in the rooms at hand |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- FUN_1403c4d50's choice of character record (1 or 0xe) isn't modelled. The room gives consumables to Sora's slots or
  the stock as before.

## Verdict

PASS for the change: a chest's item gets the same per-type steps as a purchase.

## Next task

#164: the chests' world freeze under the window, and op 0x10's fade-in.
