# T1305 — "Preload nearby rooms" is a setting of its own, apart from the startup sweep

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1305 |
| **Gate** | none moved (launcher setting and background read-ahead; no gameplay rule, pixel of play or loaded file changes) |
| **Owner** | Claude (project thread, owner's confirmation 2026-12-15 of item 3 of the load-and-render review, T1304P) |
| **Prerequisites** | T435 (launcher quick start and Preload setting), T725/T727 (read-ahead during play) |
| **Build/source identity** | rewrite on local `main`; no installed-game run |

## What was wrong

The launcher's one "Preload all assets" switch decided two things: the startup sweep that reads every package once (`preload::start`) and the read-ahead during play (`preload::wanted`: the maps of the areas next door in `area::read_ahead`, sound bank and ambient bed warming, the world map's landing field). Turning the sweep off to start faster also turned door prefetch off, so doors held longer.

## What changed

- `launcher::install::Settings::nearby: Option<bool>` ("Preload nearby rooms"), read by `Settings::nearby_on`. Unset, it follows `preload`, so every existing settings file and both quick-start answers behave as before.
- The launcher sets `preload::wanted` from `nearby_on` (and passes it to developer child runs as `KH2RW_PRELOAD`, as before). The sweep still runs only from `preload`.
- Settings has a second row, "Preload nearby rooms", toggled like the Preload row (confirm, left or right). Turning "Preload all assets" off while the nearby setting is unset first fixes it at its current value, so doors keep their read-ahead.
- Doc comments in `preload.rs`, `area/read_ahead.rs`, `world_landing.rs`, `room_sound.rs` name the new setting.

## Checks

- `cargo check -p main --locked`: PASS (shared working tree with other threads' changes).
- `cargo clippy -p main --locked --no-deps -- -D warnings`: no finding in the changed files; four findings in files other threads are editing (`boss.rs`, `reaction_command.rs`, `room_simulate.rs`, `world_map/made.rs`), and the `data` crate's `worlds.rs` fails clippy the same way. Not this change's.
- `cargo fmt --all --check`: PASS.
- Tests: NOT RUN; none of the kept tests covers the launcher settings (suite trimmed, T706).
- Launcher run by sight: NOT RUN.

## Uncertainty

- The quick start's "No" still leaves nearby rooms off (the old behaviour, kept on purpose); a player who wants fast starts and door prefetch turns the second row on in Settings.

## Verdict

PASS at build level; the launcher and a door with the sweep off NOT RUN.

## Next

Run the launcher: sweep off, nearby on, and check `KH2RW_READ_AHEAD_LOG=1` shows the hand-overs at doors.
