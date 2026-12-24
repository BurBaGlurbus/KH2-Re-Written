# T763 — Mythril Studio: menu bar, closeable sidebar and test room panel, WASD in the builder, frame rate, box choosing, sound while scrubbing

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-22. Ask (owner, in the project thread, with a picture of the sidebar): "make it so the 3d view
is wasd controlled all the time, make the fps on the 3d view match ur hz and add that as a setting in the studio to
change the fps, make it an option to have audio scrubing too. make it so i can hold down left click to select
multiple things in the time line at once, some options on the left should be moved to the very top as seen in the
screenshot, and make smoother animations, make the test room prompt on the left closeable, add file, edit and other
stuff to the top to open drop down stuff like any other program." Gate: none advanced; rewrite design.
Prerequisites: T762. Build identity: branch `wip/creation-flow` from `89966c8b`, package 0.1.2, Rust 1.99.0.
Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the session's scratch folder (`menutest.py` on the `keys.py` harness; pictures `n1`
to `n5`, `b0` to `b3`, `w0` to `w2`, `p0` to `p3`, `set0`; scratch project `qs6\key-test`).

## Changes

1. **Menu bar** (`shell::menu_bar`, `drop_down`, `actions::open_menu`, `MENUS`, `menu_x`; `Ui::Menu`, `Quit`,
   `Chooser::menu`): File, Edit, View and Help drop-downs over every page but Home and the quickstart, the builder
   included (its layout moved down by the bar's height). Ctrl+N and Ctrl+O. The sidebar's places moved into File;
   the ribbon's View and Help tabs became menus.
2. **Folding**: the sidebar hides with its X (`Ui::ToggleSidebar`, `Store::sidebar_hidden`, `sizes::side_w` 0);
   the test room's panel closes with its X and opens from a Test room button (`Ui::RoomPanel`,
   `room_view::View::panel_hidden`; the room's mouse no longer stops at the closed panel's place).
3. **WASD in the builder** (`builder::keys`, `preview::View::pan`, `State::flying`): W A S D move the stage's camera
   on the ground plane from where it looks, Q and E down and up, Shift faster; Reset view clears it.
4. **Frame rate** (`pace`, `display_hz`, `view_fps`, `preview::set_rate`, `Store::view_fps`, `Ui::ViewFps`,
   `ViewFpsMenu`): what moves runs at the display's refresh rate (was 60, the preview 30) or the rate chosen in
   Settings or the View menu.
5. **Box choosing** (`Drag::Marquee`): a press on an empty part of the rows, held and dragged, chooses the clips
   the box touches (Ctrl or Shift adds); a press without a drag still moves the playhead and clears the choice. The
   box is drawn while it is dragged.
6. **Sound while scrubbing** (`Store::scrub_sound`, `Ui::ToggleScrubSound`; `builder::sync`): the sounds the
   playhead passes while it is dragged play.
7. Edit menu commands for the builder (`Do::Copy`, `Cut`, `Paste`, `DeleteChosen`, `SelectAll`), shared with the
   keys. Test harness: `key:<name>*N` holds a key N frames; `lane:<track>:<frame>` is on that track's first row.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`; `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| Real input: File, Edit and View open their drop-downs under their words; Esc closes (`n2` to `n5`) | PASS |
| Real input: box from the first hit's row at frame 4 to the camera row at frame 58 chooses all five clips (`b2`), Delete takes all but the hit an ability keeps | PASS |
| Real input: W held 40 frames moves the builder's camera in, D and E right and up (`w0` to `w2`) | PASS |
| Real input: the test room panel's X closes it, View > Sidebar hides the sidebar, the Test room button opens the panel, View > Sound While Scrubbing and the frame-rate menu set the store (`p0` to `p3`; store `sidebar_hidden` true, `scrub_sound` true) | PASS |
| Settings shows the frame-rate chips with the display's rate (240 Hz here) and the scrubbing switch (`set0`) | PASS |
| Sounds heard while scrubbing; the frame rate felt on a 240 Hz display by hand | NOT RUN (needs a person) |
| Full test suite (by instruction) | NOT RUN |

## Uncertainty

- The preview now renders at the display's rate while it moves; on a slow machine a high rate costs more. 60 can be
  chosen in Settings.
- WASD in the builder moves the camera's centre, not a free-flying eye (the stage still turns about it).

Verdict: PASS for the rows above; NOT RUN rows stay open.
