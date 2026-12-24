# T1284: the owner's Sora and Roxas art on the title screen

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | owner request (2026-12-13, project thread): "replace the menu art of sora and roxas with this custom art". |
| **Owner** | project thread, Sora and Roxas menu art. |
| **Prerequisites** | the title player (`source/main/src/title.rs`) and the owner's title edits (`visual::title_banner`). |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02). |

## What changed

- The menu art is the title screen's coloured Sora and Roxas picture:
  `menu/us/title.2ld`, HD replacement 4 (`US_title_2ld4.png`, 1024x1024 for
  a 512x512 IMGD). It is read from the install; nothing of the game's is
  stored in the repository.
- `source/visual/assets/title-art-sunset-crab.png`: the owner's upload (the
  same picture with a small crab on Sora's head, 1254x1254), scaled by 0.659
  and placed at (229, -2.5) in the 1024x1024 frame, Lanczos, white outside
  it. The placement was found by searching scale and offset for the least
  difference against the installed picture inside its drawn area, so the
  figures sit where the original's do.
- `title_banner::sunset_crab_art` swaps the picture in memory when the
  replacement is 1024x1024; `title.rs` calls it beside the banner edit and
  reports it among "Title edits not applied" otherwise.
- Follow-up (owner, same day: "the brackets ... should be closer to the
  word"): the banner's ornaments were spaced for the whole 314-pixel text
  picture, empty margins included, so they sat 51 pixels out on each side
  and the letters were off centre. `final_rewrite_banner` now cuts the
  picture to its lettered columns (210 pixels) first; the ornaments stay
  where the original's sit around "Final Mix" and the word is centred.
- Second follow-up ("the left one still isnt close enough"): the text
  picture holds a few near-invisible pixels (alpha 1 to 13) left of the
  "R", so the cut still began 49 columns early. Columns below alpha 32 are
  now left out (159 lettered columns), and each ornament moves, inward or
  outward, so its point stops 3 empty columns from the letters, its line
  stretched to keep its outer end.
- Not changed: the line-drawing intro (replacements 3, 5, 6) still draws
  Sora and Roxas without the crab, so the crab appears when the colour
  picture fades in.

## Evidence

- Private captures (scratchpad, outside the checkout): `title` with
  `--autoplay-settings`, `KH2RW_TITLE_CAPTURES=500,700`, before and after;
  the after capture shows the crab art in the original's place.

## Checks

- `cargo build --locked --release -p main`: PASS.
- `cargo fmt --check` on the changed files: PASS.
- Title run, unattended capture: PASS.
- Clippy and tests: NOT RUN (no test covers the title picture; project rule
  is to run only the tests that cover a change).

## Provenance

- The picture is the owner's upload in the project thread (an edit of the
  game's key art with a crab added), not bytes from the install. Like the
  project logo it is a picture the owner chose for the repository; the
  allow-list in `.gitignore` names it.

## Uncertainty

- Whether the art may go into a public push is the owner's call (the
  checkout is not pushed).

## Verdict

PASS at build and unattended-run level; a person's look NOT RUN.

## Next

- Add the crab to the line-drawing intro pictures if the owner wants it there
  too.
