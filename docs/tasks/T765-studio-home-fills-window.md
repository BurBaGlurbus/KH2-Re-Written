# T765 — Mythril Studio: the Home page fills the window

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-22. Ask (owner, in the project thread): "remake the launcher page because theres alot of empy
space make thjing bigger and fill in space". Gate: none advanced; rewrite design. Prerequisites: T764. Build identity:
branch `wip/creation-flow`, package 0.1.2, Rust 1.99.0.

Private evidence, outside Git: the session's scratch folder (pictures `h0` 1600x900 with eight projects, `h1`
1920x1080, `h2` 1000x700 with one, `h3` after a Start from tile).

## Changes (`creator_app/home.rs`)

- Margins grow with the window (5%, 20 to 96 px); the logo is 22% of the height (96 to 230 px).
- Tutorials, Documentation and Community are buttons on the right of the logo's band (were small links at the bottom);
  the files being read ahead are noted under them.
- The three choices are a third of the width (300 to 460 px) and 11% of the height (72 to 112 px), their icon tile,
  title and line sized from it.
- **Start from** (new): Attack, Spell, Keyblade tweak and Menu text tiles under the choices, each a new project from
  that template (`Ui::Use`); the icon beside the words when a tile is short.
- Recent projects are a grid of cards: about 240 px columns, as many rows as fit at 150 px sharing the height, at most
  12, each with the cover kept in its shape, the name, when edited and how many parts; a **New project** card follows
  while there is room; with none, a panel says how to make one.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`; `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| Pictures at 1000x700, 1600x900 and 1920x1080: nothing overlaps, the page is filled to its margins | PASS |
| Real input: a click on the Attack tile makes `My first attack.msp` | PASS |
| Full test suite (by instruction) | NOT RUN |

Verdict: PASS for the rows above.
