# T1190 — Map remaster pictures load in every room, with their mip chains and the exe's anisotropic filter

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-05, requested by burba through the project's coordinator ("textures in the rewrite are lower
quality than the original PC version", with two screenshots of the Old Mansion's wall, rewrite and installed game).
Gate: development of the test room only; no gate moves. Prerequisites: T237 (map HD region crops), T637 (texture side
limit). Build identity: local `main` at `d18afdb2` plus this change, Rust 1.99.0 Windows MSVC, a release build in a
private target folder (other threads' uncommitted edits were in the working tree; this change touches only the lines
named below). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain headless Ghidra 12.1.4 on the installed executable (read-only project copy `ghidra-kh2-tq1`), outputs in
  `%LOCALAPPDATA%/KH2FinalRewrite/research/texture-quality-20261205/out` (`dec1`..`dec6`, `lea1.txt`, `refs1..3.txt`);
- a scratch census/probe tool, the per-map scan (`scan.txt`), texture dumps and captures in `%USERPROFILE%/kh2-texq-out`
  (`base-tt14/`, `fix-tt14/`, `compare-wall.png`).

## Findings

- The rewrite's wall at tt14 (the Old Mansion's gate) is the PS2 picture: the remaster's cracked bricks (tt14 MAP
  environment 3, a 512 x 512 DXT5 file) were never used. `read_map_replacements` failed for the whole file, and the
  room loader's `unwrap_or_default` then drew every environment from its PS2 texture.
- The failure: 5 of tt14's 75 pictures inflate to 12 bytes more than their record's declared length (1398240 for
  1398228, 349664 for 349652; plain-pixel DDS files). `decode_payload_limited` rejected any stream not ending exactly
  at the declared length.
- The exe: FUN_140107760 (a package's remastered asset n) allocates the declared length rounded up to 256, zero-fills
  it and calls zlib 1.2.5 `uncompress` (FUN_1404696f0, which wraps inflate FUN_14046bfb0) with that length; the result
  is not checked and the output length it compares is its own copy. The original payload's reader FUN_140107620 also
  ignores the result. So a longer stream keeps its first declared bytes.
- Scan of every installed map name (19 world codes x 46 numbers; 275 maps exist): 156 maps hold at least one such
  picture (15075 pictures inflated, none shorter than declared). All 156 drew no HD at all before this change.
- Sampler: FUN_140124060 makes 8 D3D12 samplers: address U and V each WRAP or CLAMP, and filter 0x15
  (MIN_MAG_MIP_LINEAR, anisotropy 0) or 0x55 (ANISOTROPIC, MaxAnisotropy 4); bias 0, MinLOD 0, MaxLOD DAT_1405a9cd0.
  FUN_1401121d0 picks `(u * 2 | v) * 2 | !(program flags >> 1) & 1` (flags = program record +0x14, filled in
  FUN_14011e1d0). Program 13 (the map, draw-01 §4.5) and 14 have flags 1, so the map is drawn with the 4x
  anisotropic sampler. The map DDS files carry full mip chains (header mip count 9 to 11, caps MIPMAP|COMPLEX).
- The rewrite drew map pictures with one level and plain bilinear filtering.

## Change

- `data::original_payload`: a zlib stream longer than its header keeps the header's length (the exe's rule); a short
  or broken stream is still rejected.
- `visual::room`: each HD environment keeps its mip levels (`Room::hd_mips`): the DDS file's own chain where
  `decode_bc3_mip_chain` reads it, otherwise box-filtered levels from the full one (`box_mips`, an approximation for
  the plain-pixel files). `mipped_region_image` uploads the chain on `map_sampler` (anisotropic 4x, linear min/mag/mip,
  the region's wrap or clamp). PS2 textures and TEXA-animated ones keep the old single-level path.
- `test_room::room_spawn` uploads HD map environments through `mipped_region_image`; `area::read_ahead` counts the
  mip bytes in its memory estimate.

## Checks

- tt14 entrance capture, same config, settings and tick, old build against new (`compare-wall.png`): the wall shows
  the remaster's bricks and cracks as in burba's installed-game screenshot. PASS at run level by capture.
- Reader census on tt14 with the change: 75 of 75 pictures read, every MAP environment routed to one picture.
- `rustfmt --check` on the changed files: PASS. `cargo clippy -p data -p visual -p main --locked -- -D warnings`
  (private target): PASS. `cargo build --release -p main --locked` (private target): PASS.
- No unit test covers the payload reader or the room textures (the suite was cut to two tests in T706); none added,
  none run.
- The other 155 affected maps: NOT RUN in the game (the reader census covers only tt14).

## Uncertain

- The exe's texture creation was not traced: that it uploads every DDS level is inferred from the files' mip chains
  and the sampler's open MaxLOD.
- Plain-pixel DDS files get box-filtered levels instead of the file's own [rewrite approximation].
- Map objects (BOBs), models and effects get their pictures through the same reader, so the reader fix reaches them,
  but they keep one level and their old samplers here. Program 11 (skinned models) also picks the anisotropic sampler.
- Texture memory on the GPU grows by about a third for HD map pictures (the mip levels).

Verdict: PASS at run level for tt14 by capture; the other affected maps NOT RUN in the game. Next: mip chains and the
anisotropic sampler for map objects and models.
