# T760 — Ability Builder: Presets tab (ready-made moves and pieces) and small quality-of-life things

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-21. Ask (owner, in the project thread): "continue on refining the studio with more qol
features and making some preset stuff people can use when making abilities". Gate: none advanced; rewrite design.
Prerequisites: T759. Build identity: branch `wip/creation-flow` from `1de7a835`, package 0.1.2, Rust 1.99.0.
Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the session's scratch folder (`tour11.py`, pictures `p0`..`p2`; the scratch project
`qs4\preset-test`; `qs5\presets`, every ready-made move written as a recipe by a throwaway test).

## Changes

1. **`creator_app/presets.rs`** (new): twelve ready-made moves (nine for the ground, three for the air) and seven
   ready-made pieces, as recipe entries.
2. **Presets tab** (`builder::items` tab 4, `add`, `apply_move`): a move is laid over the open one in one change; a
   piece's clips are pasted at the playhead and chosen. Toasts carry Undo.
3. **Small things** (`builder::bar`, `header`, `pointer`, `keys`, `frame_rows`, `stage`, `timeline`): frame steps
   and the playhead's place in the top bar, timeline zoom buttons, a clip's right-click menu, seconds beside a
   frame row's name, the Keys list, Esc closing the panel, Reset view, the empty timeline's hint. The library is
   wider for its five tabs.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `presets_read_as_recipes` (each move laid over the starter reads as an attack recipe with hits; each piece's clips are of their kinds with frames from 0) | PASS |
| Every ready-made move written as a recipe of a scratch mod (throwaway test), then `kh2create check` against the installed game | PASS: twelve recipes, "The mod is good" |
| Studio script: the Presets tab listed; Fire burst laid over a new ability (animation 166, a ring hit, fire, a whoosh, a shake); Thunder strike added at frame 50 (hit 54 to 66, lightning, a shake, all three chosen); the top bar's frame steps and readout, the zoom buttons, Keys, Reset view and "First frame · 0.90 s" on screen; `kh2create check` on the result | PASS (pictures `p0`..`p2`) |
| By hand: the right-click menu, the Keys list opened, Esc, the zoom and step buttons pressed, a preset dragged rather than clicked | NOT RUN (a scripted run has no right button or real keys here) |
| Each ready-made move played in the game | NOT RUN (their parts are the ones T754 to T759 ran: Keyblade and shaped hits, effects, pushes, states, camera, projectiles) |
| Full test suite (by instruction) | NOT RUN |

Verdict: PASS for the rows above; NOT RUN rows stay open. Next: the owner's reaction to the builder; then fitting
Roxas and Riku to Sora, the new states and nodes.
