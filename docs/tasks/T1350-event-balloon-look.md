# T1350: Cutscene balloons take the world's colour and the talk window's font (#213)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #213; event balloons (T500, T1180). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | T1180 (the field talk window on program 5, the `event_font_rgba` image). |
| **Build/source identity** | local main after 2c733cc7; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- YS::WINDOW_BALLOON (FUN_1403bb270) builds its window through FUN_1403bb2d0 with font 3 and `ftst` colour id 5. The
  colour is looked up for the world, the same way WINDOW_TUTORIAL looks up id 6.
- The event font is drawn with program 5 (ps 027): the texel's red sets the alpha and the colour is the vertex colour
  times 128/255. The art's black edge drops out (T1180).

## What changed

- `cutscene::load`: the colour lookup reads both 6 (tutorial) and 5 (balloon) for the event's world.
  `Loaded::balloon_colour` is None where the table can't be read.
- `cutscene::stage::Balloons`:
  - `balloon_colour` and `event_font` are new. The balloon windows are made `with_event_font`, and
    `compose_balloons` draws their text from the event-font sheet.
  - `BALLOON_COLOUR` (Twilight Town's) is kept only as the fallback.
- `cutscene::setup`: the event-font sheet is registered from the overlay font, through `event_font_rgba`, when the
  event has balloon art.
- `visual::dialogue::TalkWindow::event_font()`.

## Runs

- bl1: `event al:00:108 --autoplay --captures 40,120,175` (release build, `KH2RW_EVENT_SKIP_AT=200`). Aladdin's
  balloons opened at frames 1, 95 and 147. The capture at 120 shows dark text with no black edge on Agrabah's balloon.

## Checks

- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- `cargo clippy -p visual -p main --lib --no-deps --locked`: no findings in the changed code.
- Compared with the installed game in two worlds: NOT RUN.

## Uncertainty

- The world is found by matching `area::world_code` with the event's world name, as for the tutorial colour. An event
  outside the 19 worlds falls back to Twilight Town's colour.

## Verdict

PASS at build and run level; NOT RUN against the installed game.

## Next

Hold a balloon beside the installed game's in Agrabah and Beast's Castle.
