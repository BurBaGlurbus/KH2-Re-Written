# T1157 — The Gummi menu's World Map asks in the leave window first (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the world map's Gummi menu only; no gate moves. Prerequisites: the Gummi menu's top rows (#142 work). Build
identity: local `main` at `bb2aace3` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a
target folder outside the checkout (another thread's uncommitted edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\lw1` .. `lw10`), the Gummi menu's top
  decide and its alert window;
- the message ids, listed with `message_find` and a temporary `menuentry` example (not in the change);
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\lv1` .. `lv8` (`wm.sh`, `gummi-menu.sav`,
  `KH2RW_GUMMI_KEYS`). `lv1` .. `lv7` used temporary debug prints that are not in the change.

## What was left

#164: choosing "World Map" in the Gummi menu's top rows left at once. The game asks first.

## What the game does

- Deciding "World Map" opens an alert window over the top rows. The rows stay open behind it.
- The window:
  - its panel and its two answer plates come from the Gummi menu's layout (groups 0x238 panel, 0x239 plate,
    0x23a cursor);
  - its text is message 0x4ab0 ("NOTE / Leave the Gummi Menu and return to the World Map?");
  - its answers are 0x49ed (Yes) and 0x49ee (No), with No selected when it opens.
- Left and Right move between the answers and wrap on a fresh press. Decide takes the selected answer; Cancel is No.
- Yes closes the rows, the banner and the help line and leaves for the world map. No closes the window and returns to
  the top rows.

## Changes

- `gummi::menu`:
  - the pad's Left and Right bits;
  - the window's text and answer ids;
  - `Alert`, `alert_row` and `alert_step` (the window's input).
- `visual::gummi_menu`:
  - `LeaveWindow`: the panel, the two plates and the cursor, placed from the layout's groups;
  - the top decide on World Map opens the window (`Screen("leave")`);
  - `leave_tick`: move, decide and cancel, with their sounds; Yes ends the menu with `Chosen(Top(WorldMap))`, No
    returns to `Screen("top")`;
  - `Items::open_at`, `attach_at` and `current` for placing items at a point.
- `world_map::gummi_run`: the comment now says World Map asks first.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p visual -p gummi --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| `lv8`: down, down, decide (World Map), Left, Cancel, decide, Left, decide | PASS. `Screen("leave")` at 490, move sound at 600, cancel sound and `Screen("top")` at 720/738, the window again at 800, Yes at 850, `Chosen(Top(WorldMap))` at 868 and the menu closed at 888 |
| The window drawn (`lv8` captures 07, 08) | PASS for the panel, text and plates; the selected plate follows the cursor |
| The cursor arrow in every capture | FAIL. It shows in some captures (560, 815) and not in the one at 700. Debug prints (`lv7`) show its quads are made every frame, with alpha 1, so the loss is after the menu's draw list |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The text's vertical place is the generic text code's. The plates overlap the text's second line in the
  captures; the plates' offsets follow the layout data.
- [I] The window's open and close timing is the layout's own appear and close groups; it was not timed against the
  game.
- The cursor arrow's dropout (above) is not explained.

## Verdict

PASS for the change: World Map asks in the leave window first, and Yes or No do what the game does. The arrow's
dropout and the text overlap are open.

## Next task

#164: the cursor arrow's dropout and the text's place in the leave window.
