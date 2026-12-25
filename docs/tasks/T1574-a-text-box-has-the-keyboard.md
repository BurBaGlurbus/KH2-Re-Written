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
Shift+R, and Esc on the world map ended the game. Everything here is [rewrite design]: the original has
no text box in the field.

## What was changed

| Part | What it does |
| --- | --- |
| `text_capture(on)` | Host API 1.22, permission `input`; `kh2mod::input::capture_text` in the SDK, and in the C header. From the next frame the keyboard is the mods' alone, on every screen, until the mod says `false` |
| `mods/keyboard.rs` | Right after the engine reads the keyboard, each frame: while a mod takes text the game's keys are emptied, and the mods read a copy that goes on. A key still down when the box closes stays hidden from the game until it is let go, or the Enter that sent a text would repeat as Attack |
| `mods/code.rs` | The hold is renewed on every tick and ends by itself 30 frames after the last, so a mod or a field that stands still never keeps the player's keys |
| The debug menu's search (F3) | The letters typed there are no mod's shortcuts any more (`types`): the T of a word opened a mod's text box behind it |

The mouse and the pads are not held: a mod holds Sora with `control_lock` beside it.

1.22 is also the number the `online` functions have on the branch `claude/steam-invites`, which is not
on main. Whichever comes second takes the next number or joins them: the two share no name.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p code_mods`: a mod's call reaches the game and holds from tick to tick, a mod of an older API has no such function, and the SDK and the C header match the host | PASS (59) |
| Unit test of the keyboard (`main`, `what_a_text_box_takes_never_reaches_the_game`): what is typed never reaches the game, the mods read all of it, a key held over the close is not pressed | PASS |
| `api-tour`, which names every function of the API, checked for wasm with `-D warnings` | PASS |
| `cargo clippy` on `main` and `code_mods` with their tests, on Linux | No finding in this task's files. With `-D warnings` it FAILS on main already |
| `cargo fmt --all --check` | FAIL: `cutscene.rs` and `mods.rs`, on main already. The files of this task are formatted |
| The game: a text typed in the field | NOT RUN yet |

## Uncertainty

- A system that reads the keyboard's messages itself, not the keys, still sees them. None in the field
  does but the debug menu's search, which is closed while a mod writes.

## Verdict

VERDICT
