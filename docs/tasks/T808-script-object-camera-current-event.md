# T808 — A script's object camera is the current event for every script (#187)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T808 |
| **Gate** | G-SCRIPT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 2) |
| **Prerequisites** | T644 (the makers of the current event) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

## What the original does

FUN_1403db2f0 (an object's camera event) goes through FUN_1403ad2d0 into DAT_142a11478, the game's one "current event" slot, which every script's `event_is_exec` (1:34), King Mickey's update and his messages read. T644 left a script's own object camera (1:157 / 1:164 / 1:219) counting only inside that script's world.

## Changes

- `test_room::current_event::Holds::script_camera`: gathered each tick from every battle actor's script world and the mission script's (`ScriptBrain::camera_event_running`), so `is_current`, and with it every script's `event_is_exec` and Mickey, see it. The script that starts a camera sees it at once; the others from the next tick [I: the room ticks the scripts one after another].
- Also checked: a limit's camera is already shown (`room_camera`, `Game::limit_camera`), the other item T644 left.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --locked` | PASS |
| A run with a boss object camera and a second script asking `event_is_exec` | NOT RUN |

## Verdict

PASS at build level.
