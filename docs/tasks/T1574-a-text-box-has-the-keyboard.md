# T1574 — A mod's text box has the keyboard (host API 1.22)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1574 |
| **Gate** | none of the roadmap's (KH2 Connected's messages, that mod's MP-020) |
| **Owner** | Claude for burba (chat thread) |
| **Prerequisites** | T1571 (host API 1.21) |
| **Build/source identity** | KH2RW from main at 80d81fd6; no exe reading in this task |

## What it is

A code mod could read what the player types (`text_typed`, host API 1.13) but could not keep it from
the game. `control_lock` and `control_block` hold Sora's buttons only. So a word typed in the field
opened the camp menu at its M, looked through Sora's eyes at its N and read the mods folder again at a
Shift+R, and Esc on the world map ended the game. A letter picked with a pad's D-pad moved the command
menu, and the South that sent it was an attack. Everything here is [rewrite design]: the original has
no text box in the field.

## What was changed

| Part | What it does |
| --- | --- |
| `text_capture(on)` | Host API 1.22, permission `input`; `kh2mod::input::capture_text` in the SDK, and in the C header. From the next frame the keyboard and the pads' buttons are the mods' alone, on every screen, until the mod says `false` |
| `mods/text_box.rs` | Right after the engine reads the keyboard and the pads, each frame: while a mod takes text the game's keys and buttons are emptied, and the mods read what they were. What is still down when the box closes stays hidden from the game until it is let go, or the Enter (which repeats) or the South that sent a text would be an attack |
| `mods/code.rs` | The hold is renewed on every tick and ends by itself half a second after the last, so a mod or a field that stands still never keeps the player's keys |
| The debug menu's window (F3) | The letters typed into its search line are no mod's shortcuts any more (`types`): the T of a word opened a mod's text box behind it. And what is typed into a mod's box is not the window's |
| `field_state`'s menu bit | A mission's slow motion (a boss's last blow) skips field steps, and each skipped one counted as a menu: the mods' HUD flickered and a line being written closed. It counts no more, like a mod's own slow motion |

The mouse and the pads' sticks are not held: a mod holds Sora with `control_lock` beside it.

1.22 is also the number the `online` functions have on the branch `claude/steam-invites`, which is not
on main. Whichever comes second takes the next number or joins them: the two share no name.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p code_mods`: a mod's call reaches the game and holds from tick to tick, a mod of an older API has no such function, and the SDK and the C header match the host | PASS (59) |
| Unit tests of the keyboard and of a pad (`main`, `mods::text_box`): what the box takes never reaches the game, the mods read all of it, and a key or a button held over the close is not pressed until it is let go | PASS (2) |
| A second reading of the whole change, each finding checked in the code | PASS: what was real is fixed |
| `api-tour`, which names every function of the API, checked for wasm with `-D warnings` | PASS |
| `cargo clippy` on `main` and `code_mods` with their tests, on Linux | No finding in this task's files. With `-D warnings` it FAILS on main already |
| `cargo fmt --all --check` | FAIL: `cutscene.rs` and `mods.rs`, on main already. The files of this task are formatted |
| The game, 2026-12-25, with KH2 Connected 0.20 (its MP-020), real keys and a virtual pad: letters, M, N, Shift+R, Enter tapped and held, Esc, the D-pad, A and B in the box do nothing in the game, nor while a room loads behind it; N, M, Enter, the D-pad, A, B and Start work as before after it | PASS |

## Uncertainty

- A system that reads the keyboard's messages itself, not the keys, still sees them. None does now but
  the mods' `text_typed`.
- A pad whose buttons Button Calibration mapped from its axes (some old triggers) still gives those to
  the game.

## Verdict

PASS at unit level and in the game. The debug menu's window (F3) and a mission's slow motion were not run.
