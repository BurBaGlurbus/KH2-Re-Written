# T1434: A room's or event's 2D pictures are freed when it is left (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1434 |
| **Gate** | P11 story progression (#189), Stage C; one-window host (T433) |
| **Owner** | Claude for burba (story thread, worktree story-189d) |
| **Prerequisites** | T433, T1430, T1431 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 802e5465 plus this change, worktree `story-189d` |

## Question

The chained record run from New Game (T1433) quit on Day 6, in tt03 after step 136. The error was
"Out of Memory" while creating `view_depth_texture` for the next room. GPU memory had grown the
whole time. What grows?

## Finding

- I sampled the process's dedicated GPU memory every 30 s (`GPU Process Memory` counter): it grew
  867 → 5004 MB over 18 minutes of chaining.
- The GPU allocator report (`KH2RW_GPU_ALLOC_REPORT=1`, perf-diag) on a 7-minute chain from
  step 141 showed allocated memory climbing 181 → 1552 MiB. Nearly all of it was "Unlabeled
  texture" (Bevy images): 819 images and 1350 MiB after twelve parts.
- `visual::overlay::Ui2dFrame` holds the 2D sheets: HUD, menus, pictures, the camp, an event's
  layouts. The overlay plugin creates it once, so it is one of the host's kept resources. Every
  part added its sheets to it, and `host::leave` never emptied it. Each sheet's image stayed alive
  for the life of the process.

The same growth happens in play: each room change, event and world map visit added its sheets for
good.

## Change

- `Ui2dFrame::clear_sheets` drops the sheets, this frame's draws, and the per-sheet materials.
- `host::leave` calls it after removing the part's resources. The next part's sheets are added
  after `enter`, so none of them is lost.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` (host.rs, overlay.rs) | PASS |
| `cargo clippy -p main -p visual --no-deps --all-targets --locked -- -D warnings` | FAIL on the same three lints in untouched files as T1430 (`boss.rs`, `reaction_command.rs`, `world_map/made.rs`); none in the changed files |
| The same 7-minute chain from step 141, allocator report, before / after | before: 181 → 1552 MiB allocated, rising; after: 78-430 MiB, no rise over 24 reports |
| Host trace at each leave | 41 or 7 sheets dropped per part; 65-143 images left alive at the leave (the next part's and the engine's) |
| Kept tests | NOT RUN: none covers the host |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Only the 2D sheets were found. The reserved figure still varies with the room, and a slower leak
  elsewhere has not been ruled out over a whole game.
- A part that kept another part's sheet index across a hand-over would now draw the wrong sheet.
  None was found: every `add_sheet` caller is part-level.

## Verdict

PASS: the image growth is gone over the measured chain.

## Next

Measure a whole-world chain's GPU memory again after the next worlds.
