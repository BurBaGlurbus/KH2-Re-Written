# T1386 — Animated texture patches draw from their remaster strips (#219)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-19, requested through the project's coordinator (GitHub issue #219: 26 TEXA patches in 17 models
still drew the PS2 picture). Gate: development of model, field and event drawing; no gate moves. Prerequisites: T1193
(strip found by the chunk's place in the file), T1191 (model HD keys). Build identity: local `main` at `ee43beb5` plus
this change, Rust 1.99.0 Windows MSVC, checks in a private target folder. Source: the selected Steam KH2FM build,
validated by the census run; the install was only read.

Private evidence (outside the checkout):
- headless Ghidra decompiles (read-only project copy) of FUN_1401a26e0, FUN_1401bfd80, FUN_1401bffe0, FUN_1401bfd70,
  FUN_1401a2b90, FUN_1401bfa40, FUN_1401a2a10, FUN_1401d0320, FUN_1401cf5e0, FUN_14012a7c0, FUN_14012a4c0,
  FUN_14012b650, FUN_14012a200, FUN_140118a90, FUN_140125a30, FUN_140127260, FUN_1401aded0, FUN_1404aecd0 and their
  reference lists in `%LOCALAPPDATA%/KH2FinalRewrite/research/issue219-20261219/out/`;
- scratch tools `texa_strip_census.rs` and `texa_sheet.rs` (never committed) and their outputs
  (`texa_strips_219.txt`: every patch of 2,011 models; `sheets219/*.png`: each image of a patch as drawn, beside the
  PS2 image) in `%USERPROFILE%/kh2-hd-out/`.

## What the exe does

- Loading a model's TEXA chunk (FUN_1401a26e0), the PC makes one texture of all the chunk's images, `width` by
  `height * image count`, keyed at their pixels, through the HD-aware texture maker (FUN_1401a37a0 → FUN_14012a200 →
  FUN_14012a7c0), so the remaster picture there replaces the whole block. It sets bit 0x1000 of the header's x field
  and puts the texture's handle over the width/height fields; FUN_1401bfa40 undoes both when the model goes.
- The texture records two sizes: the real picture size at +0x7c/+0x7e (FUN_140118a90, from the DDS header) and the
  size it was asked for, the PS2 block's, at +0x94/+0x96 (FUN_14012b650). FUN_1401bffe0 gives the patch width as
  +0x94 and FUN_1401bfd80 the image height as +0x96 over the image count.
- Each frame the draw (FUN_1401d0320, FUN_1401cf5e0) sets up a GS local copy from `(0, n * height)`, `width` by
  `height`, into the patch's place on the page. A texture is bound with the +0x94/+0x96 size as its own
  (FUN_140127260 → FUN_140125a30), so coordinates in PS2 texels map onto the real picture by its real size over that
  size in each direction: image `n` is the `n`-th of image-count equal slices of the strip, its whole width.
- FUN_1401d0320 alone special-cases one strip: a texture 0xfc0 high named `G_MN800_mdlx7.` with 0x88-wide images gets
  its +0x94/+0x96 halved from its real size (272 by 2016), and images past 2048 rows of 144 move to the second column
  (x 136, row `n - 14`). G_MN800's strip is two columns of 14 images at twice the size.

## Change

- `data::model_texture_play::Patch::paint_strip` takes the strip's size and cuts image `n` as the exe does
  (`strip_place`: the logical size and corner, with G_MN800's layout), sampling the strip texel under each page
  texel's centre. A strip with a row for every image at a multiple of the patch is the same plain copy as before.
- `data::model_inspection_textures::read_one_set` gives every patch the picture made for its chunk, whatever its size,
  at the page's multiple (`InspectionTextures::page_multiple`), instead of only a column of whole multiples with a row
  for every image at the strip's own multiple.
- `test_room::face_animation`, `cutscene::texa` and `cutscene::made::faces` pass the strip's size.

## Checks

- Census over 2,011 models after the change (`texa_strips_219.txt`): 1,172 of 1,172 TEXA patches have a strip (T1193:
  1,146). 46 strips are not a plain column at the page's multiple: 22 hold fewer rows than images, 22 more, and
  ACTOR_SORA's two strips are at half the page's multiple (they had fallen back to the PS2 page). PASS at reader level.
- Sheets of each image as drawn beside the PS2 image (`sheets219/`): G_MN800's 24 Chip and Dale images match the PS2
  ones one for one; P_EX330 and N_MU050_RTN show the drift the exe's rule gives where a strip's rows do not match the
  image count. PASS for the cut as traced; the look of those drifting faces in the installed game was not seen.
- `cargo clippy -p data --all-targets --locked -- -D warnings`: PASS for the changed files, run with
  `-A clippy::manual_checked_ops -A clippy::chunks_exact_to_as_chunks` because `data::worlds` at `ee43beb5` already
  fails those two lints; `-p main` clippy stops on two existing `creator` lints, so `cargo check -p main --all-targets
  --locked`: PASS. `rustfmt --check` on the five changed files: PASS (the tree has other files' format diffs).
- No test covers these readers (the suite is two tests, T706); none added, none run, by the project's rule.
- In-game face captures: NOT RUN.

## Uncertain

- The per-direction mapping rests on FUN_140125a30 giving the bound texture the +0x94/+0x96 size; the GPU copy that
  consumes the 0x333 packet was not read. The other reading (one scale from the width) would leave strips with extra
  rows aligned and short strips correct up to their last row; the sheets show which images differ.
- The exe checks G_MN800 by the texture's name; the rewrite checks the 0xfc0 height and the 136 by 144 patch, which only
  G_MN800 has among the installed models (census).
- FUN_1401a26e0 also moves the patch by two offsets it is given (the x and y fields less `param_6`/`param_7`); the
  rewrite keeps the header's place. Which callers pass non-zero offsets was not traced.

Verdict: PASS at reader level for every installed TEXA patch and by sheet for G_MN800; the drawn faces in the game NOT
RUN, so #219's step 3 (look beside the installed game) is open. Next: capture P_EX330, P_MU000_RTN and N_MU050_RTN in
the installed game to confirm the drift.
