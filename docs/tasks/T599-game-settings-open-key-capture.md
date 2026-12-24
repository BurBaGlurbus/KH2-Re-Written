# T599 — Game Settings: what opens it, Key Configuration with real key presses, keys saved in config1525.dat's layout

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for GitHub issue #188 (requested by burba). Gate: PC settings;
no final gate is inferred. Prerequisites: T521 (the overlay), T256 (PC controls, config1525.dat), T570 (key caps
in prompts). Build identity: local `main` from `0b86ae2a` plus this change, package 0.1.2, Rust 1.99.0 Windows
MSVC. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run; the install and the
player's own `config1525.dat` were only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t599\`
(`t599-settings-open-keys-spec.md`; Ghidra outputs `out\d1`..`d5`, `v2`, `f1`/`f2`, `r1`, `fc1`, `dd1`), plain
headless Ghidra 12.1.4 on the read-only project copy `ghidra-kh2-t599`, no MCP. Earlier decompiles of CKeyConfig
in `menus-sound-20261108\out\dc_key`, `dc_f`. Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t599\`
(`k1`, `k2`: logs, captures, the config copy before and after).

## What the executable does

- **What opens the overlay.** The app's frame (`FUN_14014eb70`, MyApp slot 4) raises the open request on an Esc
  edge or a new press of pad 0's mask 0x8000 (PS2 Square, DAT_140782758; on keyboard the keys bound to that
  button), only while DAT_14079cee0 is set, or when the widget's first-run flag is set. `FUN_140101f60` sets
  that flag: the title menu (`FUN_1402b35a0`) while it takes input, the camp at its start and on its top page
  (`FUN_140304ea0`, `FUN_140306790`, with the Quit question's "unsaved progress" kind 2); the camp clears it on
  any other page (`FUN_140303260`) and when it closes (`FUN_140304750`). So Esc or Square opens Game Settings on
  the title menu and the camp's top page, not on the field. The camp's own art shows the Esc key next to a
  gear at its top left.
- **The game stands still.** `FUN_140103440` then runs the overlay in a loop of its own (the widget's tick until
  it ends) in place of the game's frame, and afterwards re-applies the bindings and the confirm swap
  (`FUN_14014f010`).
- **Key Configuration (FUN_140522410, FUN_140521ab0, FUN_140521440).** Row bits: 0x10 a Main is Unassigned, 0x40 /
  0x80 a Main / Sub that had a key when the page opened lost it to another cell. Assigning first takes the key
  from every cell (those bits), then sets the target; a key set into a Main clears its 0x10 and 0x40, into a Sub
  its 0x80. Delete is the same call with key 0: a Main gets 0x10 only, a Sub nothing; on a locked cell it is
  silent. Leaving asks 0x358104 (a Main Unassigned: Yes leaves unsaved, No stays), else 0x358103 (a key taken),
  else 0x358102 (any change). Insert asks 0x358101 only when the table is not the layout's defaults; Yes
  restores and saves at once. Decide on a cell waits 4 frames and until decide is let go; the capture then takes
  exactly one new key or mouse button (numpad Enter as Enter, Left Ctrl + Right Alt as Right Alt), keeps waiting
  on a refused key without testing cancel that frame (so Esc never cancels), and otherwise ends on the menu's
  cancel input; 4 frames after. `FUN_140521440` gives the key cap per layout and refuses keys without one,
  including `[` and `]`.
- **The file.** The save writes each row into its record slot, the custom-keys flag (record +0x22, file 0x36) = the
  table differs from the defaults, then CSaveTask. At boot (CSettingMenu state 3) the file's keys are kept only
  with that flag set and no Main or camera code 0; otherwise they are the defaults with the layout's movement
  keys (`FUN_1405064b0`).

## What changed

- `visual::key_config`: the row bits and rules above (`assign`, `clear`, `leave`, `warning`, `restore_asks`),
  `key_cap` (FUN_140521440 translated, layout-aware), `capture` (one frame of state 3), `key_name_in` (the
  layout's swapped caps). `[` and `]` are now refused; a deleted Sub no longer asks "unassigned".
- `visual::input`: `Bindings::from_config` applies the boot rule (custom flag, Mains, layout movement keys);
  `Bindings::write_config` writes the table, layout and custom flag into a config image and keeps every other
  byte; `input::just_pressed`.
- `main::pc_controls`: `KH2RW_CONFIG_FILE` names a copy of a config1525.dat that a run reads its keys from (also
  unattended) and the overlay's save writes into (`save_keys`). The player's own file is never written.
- `main::game_settings`: opens with Esc or Square (pad West, or the keys bound to Square) only on the camp's top
  page (`Camp::top_page_up`); Esc on the field no longer opens it. The capture runs the waits and `capture` on
  real key and mouse presses; Delete / Insert / restore follow the exe; the hint line shows 0x348306 while a
  cell waits; key names follow the layout. `KH2RW_GAME_SETTINGS` gains `esc`, `square`, `delete`, `insert` and
  `key=<code>` (a key the capture sees as newly pressed). Log events `game_settings_open`, `key_config_open`,
  `key_config_assign`, `key_config_delete`, `key_config_saved`.
- `test_room::camp_tick`: the camp under the overlay takes no press, and a button held when it closes is no new
  press.
- The overlay's yes/no questions are drawn on `setting_1525.l2d` layout 650 (dim node 0, window 651, message
  661, Yes 663 on the left, No 662, the light at 683 / 684's place on the chosen button) in place of the loose
  text over the rows. A long message is set smaller until it fits three lines [rewrite].

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| New unit tests: steal and marks, a Main set again, Delete on Main/Sub, locks, Insert's ask, the capture (single, AltGr, refused keys skip cancel, two keys, cancel), key caps per layout, the boot rule, a written table read back with other bytes kept, the script's names, the capture's waits | PASS |
| `k1`: camp top page, Esc → overlay; Keyboard → Key Configuration; decide on Confirm/Main, `key=0x01` (Esc) refused, `key=0x10` → Q; Cancel/Sub takes Q (Confirm's Main Unassigned, warning, leave = CannotSave); back asks 0x358104, No stays; Confirm/Main gets left click back; Delete on Block/Sub (leave = Save); back, Yes → saved | PASS: events in `k1.jsonl`; captures `k1\test-room-01` (waiting cell, help 0x348306), `-03` (the question), `-06` (the camp again) |
| The config copy after `k1` against the copy before | PASS: only file 0x36 (custom 0 → 1), 0x50 (Cancel Sub → Q) and 0x60 (Block Sub → 0) changed |
| `k2`: Esc on the field at tick 1000 (no open), Square on the camp's top page opens; the Key Configuration table read back from the copy; Insert → Yes restores and saves | PASS: no `game_settings_open` before 1838; `key_config_open` shows the saved table; after the restore the copy equals the original byte for byte |
| `q5` (second commit): the 0x358104 and 0x358102 questions on layout 650 | PASS: `q5\test-room-00`, `-01` (window, message in three / one lines, Yes / No, light on the chosen button) |
| Real key presses, mouse clicks and a pad on the page by hand | NOT RUN (the owner's desktop is not driven from here; the capture reads Bevy's key and mouse edges, the runs inject codes) |
| Against the installed game's overlay | NOT RUN |

## Uncertainty and what is not built

- The rewrite's title screen does not open the overlay (the exe's title menu does); the first run's automatic
  open is not built; whether anything else raises the open request was not searched [U].
- The camp keeps drawing and animating under the overlay; on PC nothing under it is updated [rewrite].
- The cancel input during the capture is the overlay's back input (pad East, Esc or Backspace); Esc and
  Backspace reach the key scan first (refused / taken), so only a pad or two keys at once cancel, as the exe's
  order gives [I: the exe's keyboard cancel is the Circle slot's keys].
- The warning band (+0xbc) is not drawn (its text was not read); the "unassigned" state shows in the rows.
- The dialog's default answer and what cancel on a dialog means are [U]; cancel closes the question here. Layout
  650's dim (node 0) ends fully black after its appear animation, as the art plays here; whether the exe shows
  the page through it is [U]. The question's light does not glide [rewrite].
- Saving still goes to the rewrite's settings file for normal play; writing the player's own config1525.dat
  needs burba's go-ahead.
- Not built: the pages' own layouts (550 brightness, 1020 colour filter, 250/850 keyboard layout, 300 key
  table; their nodes are listed in the private notes), Button Calibration (CPadCalibration maps DirectInput buttons; the rewrite reads pads through
  gilrs and has no raw button index), Before You Stream....

## Verdict

PASS for the change: the overlay opens where the exe lets it, the Key Configuration page assigns, steals,
deletes, restores and asks as the exe does, and its save reads back from a config1525.dat copy byte-exact. No
hand play and no side-by-side with the game.

## Next

Draw the pages on their own layouts (550, 1020, 250/850, 300); open the overlay from the title menu; a player's
check with real keys and a pad.
