# T1373 — The MULTIPLAYER title row's letters stand level

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1373 |
| **Gate** | none moved (title presentation of a rewrite-design row; no game rule changes) |
| **Owner** | Claude (project thread; the owner's report, 2026-12-17, with a screenshot of the lit row: "the word multiplayer looks weird") |
| **Prerequisites** | T1370 (a code mod's row on the title), T381 (sandbox title rows) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` at `19714952` with this change (and other threads' uncommitted work in the checkout at build time). |

Private evidence (outside the checkout): the private `mpmod\runs\mp-look1` (before) and `mpmod\runs\mp-look2` (after) title runs, with the KH2 Multiplayer mod from the private `mpmod\mods` folder, `KH2RW_SANDBOX=1`, presses `200:decide,320:down,350:down`.

## What was wrong

The row is the game's, not the mod's: the mod only names the label (`title_entry`), and `visual::title::continue_row` spells it from letters cut out of the title picture's own labels. Measured on the captures (1280x720), the MULTIPLAYER row's T and R, the two letters cut from THEATER's band, stood a texel higher than its other letters (tops 558 against 560, bottoms 581 against 582, lit; the same when dim). THEATER's band was taken from texel row 81, but its letters lie in the band from 80 as NEW GAME's lie in theirs from 33. A second shift went the other way: every label read from THEATER's layout row (the MULTIPLAYER row always is) was moved a texel down, so the row stood a texel low. The two together made the rows step 39, 39, 43 px apart.

The grey copy under the lit word in the owner's screenshot is the drop shadow every lit row has (NEW GAME and LOAD lit show the same).

## What changed

1. `continue_row::THEATER` band is `(80, 100)`, the band `THEATER_UV` itself names, for the T, R and H a mod's row borrows and for the THEATER row drawn whole.
2. `respell` takes every label quad where it stands; the texel shift for THEATER's band is gone.
3. `a_mod_row_stands_after_load` checks the T's band and that the T and R stand level with the M.

## Checks

| Check | Result |
| --- | --- |
| `cargo test --locked -p visual --lib title` (3 tests) | PASS |
| `rustfmt --edition 2024 --check source/visual/src/title.rs` | PASS |
| `cargo build --locked --release -p main --bin KH2RW` | PASS |
| Title run after the change, letter boxes measured: lit MULTIPLAYER tops 558/559 for all 11 letters; dim rows' tops 562, 602, 643, 684 (steps 40, 41, 41) | PASS |
| `cargo clippy`, full `cargo test` | NOT RUN (other threads' uncommitted work in the checkout; only the covering tests, by the project's rule) |

## Uncertainty

- The letters' texel rows are read off captures, not off the picture itself.
- MULTIPLAYER is still the longest row (11 letters); it is spelled with the same letter gap as the game's own rows and was left at that width.
- The U, I, P and Y still come from the smaller SQUARE ENIX and DEVELOPED BY lines, scaled up; the title picture has no row-sized copies of them.

## Verdict

PASS at targeted test and title-run level; clippy and the full suite NOT RUN.

## Next task

None.
