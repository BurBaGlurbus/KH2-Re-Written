# T761 — Ability Builder: keys, choosing and scrubbing checked with real input, three faults fixed

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-21. Ask (owner, in the project thread): "make sure all useful keyboard shortcuts work and
selecting stuff works, and time line scraping" (scrubbing). Gate: none advanced; rewrite design. Prerequisites:
T760. Build identity: branch `wip/creation-flow` from `0952188a`, package 0.1.2, Rust 1.99.0.

Private evidence, outside Git: the session's scratch folder (`keys.py`: a harness that plays script tokens on a
fresh copy of a fixture ability and prints what its recipe holds; `keys2.py`, `keys4.py`: the cases; their
printouts). Keys go through the window's own keyboard messages (`key:`); presses, drags and releases go through the
builder's pointer code (`hold:`, `release`). Where the playhead is shows as the first frame of a clip pasted there.

## Faults found and fixed

1. **A held arrow changed a setting.** Left or Right moved the playhead on the frame the key went down, and on the
   next frames the Studio's rows took the held key and stepped the settings panel's row under the cursor (two
   Rights with a hit chosen: its power 300 became 320). `builder::keys` now takes the arrows whole, with its own
   repeat.
2. **Enter with nothing chosen renamed the move.** The rows behind the closed panel still took Enter (Enter, `a`,
   Enter: "My Move" became "My Movea"). Enter is now the panel's only while it is in.
3. **A dragged clip jumped.** Pressing a clip chose it, the settings panel started sliding in and took its room
   from the timeline, and the drag's frame came from a timeline that was shrinking under the mouse (a drag of 20
   frames moved the clip 51). The panel now waits while anything is held. A click moves nothing: a drag starts
   after three pixels.

## Added

Up and Down choose the row above or below (scrolled into view); Shift with Left or Right steps ten frames; Alt
with them moves the chosen clips; Ctrl+A, Ctrl+X, Ctrl+S; M, L, F, 1 2 3, + and -; Shift-click chooses a run of
rows; `choose` is the one way a click chooses; scrubbing redraws the room; script place `ruler:<frame>`; more
names for `key:`; the Keys list says all of it.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| Before the fixes: two Rights with a hit chosen; Enter, a, Enter with nothing chosen; Down twice then Delete | FAIL as described above (power 320; name "My Movea"; Down chose nothing) |
| After: 19 cases with real keys (arrows leave settings alone; Enter does nothing with the panel away; Right three times, Shift+Right, End and Home each put the playhead where expected; Down and Up choose the next and previous row; Alt+Right moves the clip; Delete; Ctrl+D; Ctrl+X and Ctrl+V; Ctrl+A; Ctrl+Z; M; Esc; a drag on the ruler from 10 to 40; a click on a clip; a click on an empty part of a row; scrubbing keeps the choice) | PASS, 19 of 19 |
| After the drag fix: a click on a hit leaves its frames; a drag of it from frame 55 to 75 puts it at 70 to 80; the ruler drag; a click on an effect then Delete | PASS, 4 of 4 (the drag FAILED first: 101 to 111) |
| Ctrl-click and Shift-click with a real mouse, a held arrow's repeat seen, L, F, 1 2 3, + and -, Ctrl+S | NOT RUN (the script's mouse has no modifier keys; these were read in the code only) |
| Full test suite (by instruction) | NOT RUN |

Verdict: PASS for the rows above; NOT RUN rows stay open.
