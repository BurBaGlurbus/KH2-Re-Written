# T1193 — Whole-game sweep for drawings that leave the remaster's pictures unused

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator (a full-game sweep for places where HD
textures are not used, and switching those to HD). Gate: development of field, event, menu and effect drawing; no gate
moves. Prerequisites: T237 (HD region crops), T1190 (map pictures and samplers), T1191 (model HD keys and passes),
T1192 (back faces). Build identity: local `main` at `f67ffa35` plus this change, in a separate worktree, Rust 1.99.0
Windows MSVC, release builds in a private target folder (`KH2RW-base.exe` from a clean `f67ffa35` checkout,
`KH2RW-after.exe` with the change). Source: the selected Steam KH2FM build, validated at each run; the install was only
read.

Private evidence (outside the checkout):
- scratch census tools (`hd_census.rs`, `model_census.rs`, `effect_census.rs`, `ard_names.rs`, never committed) and
  their outputs in `%USERPROFILE%/kh2-hd-out/` (`census.tsv`: every installed file of the OpenKH name list that holds
  remaster pictures, with its count and whether each reader takes it; `models.txt` / `models_after.txt`: every model's
  environments and texture-animation strips before and after; `fx_out.txt`: every effect texture);
- headless Ghidra decompiles of FUN_1401bfe60, FUN_1401bff60, FUN_1401c0130, FUN_1401c0310, FUN_1401c0750,
  FUN_1401d2410, FUN_1401cf5e0, FUN_1401a05a0, FUN_14012aa20 in
  `%LOCALAPPDATA%/KH2FinalRewrite/research/texture-quality-20261205/out/texa1..texa5/`;
- captures in `%USERPROFILE%/kh2-hd-out/ev-base*` and `ev-after*`.

## Method

The name list (OpenKH `kh2idx.txt`, 111,681 names) was run against the installed packages: 8,365 installed files hold remaster pictures. Each file was read with the general reader and the map reader; each model (2,011 `obj/*.mdlx` with pictures) was bound environment by environment with the game's own binding (`bind_hd_or_original`), its texture animation (TEXA) chunks matched to their strips; each effect (1,735 files, every PAX of a `.pax` file or a BAR's type 18 entries) had its DPD textures given their pages as the game does (`Pax::attach_hd`).

Menus, the HUD, mission and item pictures, room-name pictures and the journal draw only from remaster pictures by construction (`visual::menu_screen`, `visual::hud` reject a file without them), so the reader census covers them. The world map, cutscene rooms and Gummi stages use the room reader T1190 fixed; cutscene and world map models and effects use the model and effect paths counted here.

## Findings

- General reader cap: `read_all_replacements` rejected a file with more than 64 pictures or 128 MiB of them, and every
  caller then drew the whole file from its PS2 pictures. The exe has no such count. 14 installed files exceed it
  (`menu/fm/title.2ld` 84, `menu/fm/titlejf.2ld` 314, `menu/jmface_heart.2ld` 70, `npack/worldobj.bar` 131,
  `gumiblock/tex.bar` 132, `gumimenu/fm/gumiedit.bar` 156, six `limit/fm/*.bar`, `gumibattle/gm08.map`,
  `file/eh_lb.2ld` 140 MiB). The rewrite reads few of them today (the journal faces and Gummi stages already took the
  map reader), so this is a guard for what reads them next.
- Models: 5,866 of 5,876 environments bound their picture. The other 10 (Barbossa, B_CA040 and its three variants)
  were left on the PS2 picture because the file records each of their pictures twice at one offset, which the binder
  called ambiguous. FUN_14012aa20 walks its list and takes the first entry keyed there.
- Animated faces: the exe uploads TEXA image `n` from its pointer in the chunk (FUN_1401bfe60 →
  FUN_1401a05a0's GS image transfer) and finds a remaster picture by that pointer's file offset (FUN_14012aa20); the
  remaster's strip for a chunk is recorded at the chunk's pixel data plus 16 × the environment
  (`model_texture_routing` already derives that key). The rewrite instead took the first picture of the strip's size.
  Of 1,172 patches, 50 took another patch's strip (two eyes or mouths of one size: Barbossa, Jack Sparrow's low model,
  the pirates B_CA030, Chicken Little M_EX700, Christmas Goofy, Tron Donald, Hercules B_HE100...), and 19 found none
  because their strip holds one image more than the PS2 chunk (Belle N_BB010_RTN, Sora P_EX100_SIDECAR, Jack
  P_CA000_SKL_RTN...), so the whole face page went back to the PS2 picture.
- Effects: 9,575 of 9,575 DPD textures get a page. Nothing to change.
- Maps: T1190's census stands (all 275 maps read).

## Change

- `data::replacement_payload::read_all_replacements` takes the map reader's bounds (1024 pictures, 1 GiB).
- `data::model_inspection_textures::bind`: a base target whose offset two records name binds the first of them.
- `data::model_texture_play::Patch::chunk` records where a TEXA chunk lies in its texture; `TexturePlay::strip` is the
  picture made for a place inside the patch's own chunk, taken when it is a column of whole multiples of the patch with
  a row for every image (`read_one_set`). `test_room::face_animation` and `cutscene::texa` use it in place of the size
  guess.

## Checks

- Census after the change (`models_after.txt`): 5,876 of 5,876 environments bind their picture; 1,146 of 1,172 TEXA
  patches have their strip. PASS at reader level.
- Event `ca:17:113` (Isla de Muerta, the pirates around the treasure), frames 100/250/400/550/700/850, base against
  after, same settings: frame 550 shows the skeleton pirates (B_CA040_SKL_OKA) drawn from their remaster pictures in
  place of the PS2 ones; the other frames differ only where heads look around (run-to-run). PASS at run level by
  capture.
- `cargo fmt --all --check`: PASS for the changed files (HEAD's unformatted line in `room_launch.rs` left as it was).
  `cargo clippy -p data -p main --all-targets --locked -- -D warnings` (private target): PASS.
  `cargo build --release -p main --locked` (private target): PASS.
- No unit test covers these readers (the suite was cut to two tests in T706); none added, none run.

## Uncertain

- 26 TEXA patches in 17 models still have no strip, and a face page with one such patch is drawn from the PS2 picture
  (as before): most strips hold fewer rows than the chunk's images (G_MN800 7 for 24, N_BB080_TSURU 6 for 19 and 2 for
  24, P_EX330 8 for 9, P_MU000_RTN 12 for 13, N_MU010_QSATO...), a few are not a column of the patch (N_EX660_TSURU,
  N_EX700_HB_WEAPON_RTN) and N_DC010_RTN's is at the original size. How the exe draws an image past a strip's last row
  was not traced.
- Which of two records at one offset the exe's list holds first was not traced (both are the same picture size).
- The first-picture rule for doubled records was checked by binding, not on screen against the installed game.

Verdict: PASS at reader level for every installed model and effect, PASS at run level by capture for the pirates of
event ca:17:113; faces fixed by the strip rule NOT RUN one by one in the game. Next: trace how the exe picks a strip row for the 19 short strips.
