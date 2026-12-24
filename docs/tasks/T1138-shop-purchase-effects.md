# T1138 — Item shop: what a purchase gives beyond the stock (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the item shop's trades in the test room only; no gate moves. Prerequisites: T360 (the item shop). Build
identity: local `main` at `d89e311b` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a
target folder outside the checkout (another thread's uncommitted edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\ig1\` .. `ig4\`: FUN_1403c3fe0, FUN_1403c3f00, FUN_1403c3ce0, FUN_1403c47a0,
FUN_14039a9c0, FUN_14039aa80, FUN_1403b26b0, FUN_1403b27c0, and the references to `DAT_1409acf98` / `DAT_1409acfae`);
T360's shop spec; the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\sb3`, `sb4`.

## What was left

T360: "FUN_1403c3fe0's side effects on a purchase (flag-type items, the new-consumable queue, magic and ability
kinds) aren't run: a purchase only adds to the stock."

## What the game does

FUN_1403c3fe0 (the item give a trade calls) raises the count byte, or sets the item's bit for a one-bit item. Then,
by the item's type:

- Consumable (0): FUN_1403c47a0. While the list at save+0x36e8 (eight `u16`) is empty and shortcut 4 is free, the
  item's command (+0x10) takes shortcut 4. The item then joins the list unless the list already holds it. Only
  FUN_1403b26b0 and FUN_1403b27c0 read the list; what they use it for isn't traced.
- Spell (0x12): if the count was 0 before, the item's command takes the first free shortcut of the first three.
  FUN_14039a9c0 then runs the Atlantica checks.
- Form (0x15): Anti Form's counter starts again. For Valor, Master and Final with an empty Keyblade slot, the first
  Keyblade item in stock (item table order) goes into the slot and leaves the stock.
- Torn Page (0x20): FUN_14039aa80, the page checks.

Ability items (0x13) get no extra step: the bit is the whole gain.

## Changes

- `save::state::FIRST_CONSUMABLES` (save+0x36e8, eight entries).
- `shop_room::close` replays FUN_1403c3fe0's per-type steps for each item the screen's trades raised:
  - the consumable list and shortcut 4;
  - a first spell's shortcut, after which the owned spell tiers and the shortcuts' tiers follow the stock, as the
    camp's close does;
  - a form owned through `Forms::obtain`, with the Keyblade taken from the stock.
- The torn-page and Atlantica checks already follow the stock (`chest::sync_holdings`).
- Each step is logged as `shop_obtained`, and the result as `shop_obtained_done`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| tt06, Wantz's Item Shop (`KH2RW_TOUR_SHOP=100:6a:5000`, `--party-camp-tour`, keys OK, Buy, Potion, ×1, Yes, out; `sb4`) | PASS. `shop_obtained` item 1, kind 0, had 2. `first_consumables` [1, 0, ..]. Shortcuts unchanged: the room's shortcut 4 is taken. Munny 4960 |
| A spell or form item bought | NOT RUN: no shop in the data sells one (only a mod's shop could) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The screen's trades are replayed when the shop closes, item by item in id order, not in the order they were
  made. Only the consumable list's order can differ.
- The use of the first-consumables list isn't traced.

## Verdict

PASS for the change: a purchase now gives what FUN_1403c3fe0 gives besides the count.

## Next task

#164: the item shop's NEW badge, compared with the installed game.
