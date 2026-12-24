# T1191 — Characters, weapons and summons draw their textures' cut-outs and the remaster pictures as the PC does

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-06, requested by burba through the project's coordinator ("the games rigs like roxas hair or
organzation 13s robes, rig realistic eyes and keyblades have square boxes on them ... all rigs should be rendered
properly and using the hd version of textures at all times"). Gate: development of the test room, field and event
drawing; no gate moves. Prerequisites: T037 (model texture routing), T237 (map HD region crops), T1190 (map mip chains
and the exe's sampler). Build identity: local `main` at `a105ae86` plus this change, in a separate worktree, Rust
1.99.0 Windows MSVC, release builds in a private target folder (`KH2RW-base.exe` from a clean `a105ae86` checkout,
`KH2RW-after.exe` with the change). Source: the selected Steam KH2FM build, validated at each run; the install was only
read.

Private evidence (outside the checkout):
- the draw specs already on file: `%LOCALAPPDATA%/KH2FinalRewrite/research/playable-room-20261008/tt-world-01/draw-01/draw-spec.md`
  (§1.2, §4.2, §4.6) and `draw-02` §2, pixel shader 039 in `.../shader-01/`;
- headless Ghidra outputs for FUN_14012cd80, FUN_140107760 and the actor pass gate FUN_1401d0320 in
  `%LOCALAPPDATA%/KH2FinalRewrite/research/texture-quality-20261205/out/rig1/`;
- a scratch census tool, its output (`census.txt`: every installed P_, W_, B_, M_, H_, F_, N_ model) and per-model
  texture dumps in `%USERPROFILE%/kh2-rig-out/`; captures in `%USERPROFILE%/kh2-lighting-out/rig-{before,after}-*/` and
  `%USERPROFILE%/kh2-rig-out/ev-{before,after}/`.

## Findings

- Boxes: the PC draws an actor in two passes (draw-01 §1.2/§4.2). Phase 7 alpha-tests every texel (GS TEST 0x5078d,
  GREATER than AREF 0x78 of 0x80; PS 039 discards below `alphaRef` 239.5/255); phase 0xb blends (TEST 0x5000d,
  SRC_ALPHA/INV_SRC_ALPHA, no depth write). FUN_1401d0320 draws a part whose mesh group word 0 has bit 0 clear in the
  first pass only and a part with bit 0 set in both; below full object alpha every part goes to the blended pass only.
  The rewrite drew every character, weapon, NPC and summon part opaque, so a texture's transparent texels showed their
  colour as a box: Roxas's hair tips (P_EX110 environment 1), the Kingdom Key's chain (W_EX010, 3% of its texels
  alpha 0), the coats' trims (B_EX100 environment 6), eye and crown parts. Events drew bit-0 parts with a 0.5 cut-off
  and the rest opaque.
- Sampling: the PC samples model textures with program 11's anisotropic 4x sampler (FUN_140124060, FUN_1401121d0,
  T1190) through the DDS file's mip chain; the rewrite sampled them nearest, one level, which shows texel squares and
  shimmer on the remaster's hair and cloth.
- HD left out: the exe keys a replacement by its offset's low 24 bits (FUN_14012cd80: `ReplaceEntry +0x54 = offset &
  0xffffff`); the rewrite compared all 32 bits, so pictures whose record carries flag 0x4000_0000 or 0x6000_0000 never
  bound. The census found 27 environments in 18 models drawn from their PS2 texture for that reason: B_EX170, B_EX180,
  B_EX260, B_EX270, B_EX330 (7 environments), B_EX350, M_EX600, M_EX610, M_EX680, H_EX530, H_EX570, H_EX580, H_EX670,
  H_EX690, H_EX740, H_EX770, F_EX570. (T037 had chosen the exact compare.)
- HD bound wrong: a remaster picture made for an environment's CLAMP region only (Sora's crown P_EX100 environment 2,
  B_EX240 environment 4, M_EX680 environment 3) was bound as a whole page, so the model's UVs read the wrong part. Only
  map objects had their regions fitted.

## Change

- `visual::actor_alpha` (new): `REST` (Mask 239.5/255) for the first pass, `at(alpha)` for faded actors, and the
  `AlphaPass` component: a child of a bit-0 part that shares its mesh and draws the blended pass. Its plugin gives it a
  blended copy of the part's material, keeps that copy in step when the part's material changes (texture animation,
  colour, tint), copies the part's render layers, and hides it while the part itself blends (a fade).
- `test_room::room_spawn::spawn_parts` (unshaded: characters, weapons, summons, NPCs, enemies): materials start at
  `REST`; bit-0 parts get their `AlphaPass` child. `model_texture` uploads every level of the picture on the
  anisotropic 4x sampler (`visual::room::mipped_region_image`); a tiling part gets the same sampler with wrap.
- `cutscene`: event actors start at `REST`, bit-0 parts get the `AlphaPass` child, the fade returns to `REST`, and
  textures use the same sampler (a TEXA-painted page keeps one level, on the same sampler).
- The fades that returned to opaque (enemy gallery, field NPCs, Mickey, party bodies, first-person camera) return to
  `REST`.
- `data::model_texture_routing`: replacements match on the offset's low 24 bits.
- `data::model_texture::Environment::region_crop` and `InspectionTextures::fit_hd_regions` now run for every model's
  texture set as it is read (moved from `visual::scenery`, which did it for map objects only); an environment that
  reads its whole page keeps its picture whole at any scale.

## Checks

- tt07 Station Heights, Roxas body, framed as burba's installed-game picture (`.local/lighting-parity/original-tt-shops.png`),
  base against after, same config, settings and tick: the hair's box pattern is gone and matches the original's look;
  the keychain chain is cut out. PASS at run level by capture.
- Test room (combined config) with Sora, Donald, Goofy and Axel (B_EX100): the pictures render with filtering; no part
  missing. PASS at run level by capture.
- Event 613 (Roxas and Axel), frames 150/400/700/1000, base against after: no part lost; the cut-outs and sampling as
  above. The head's look-at differs between runs (not texture related). PASS at run level by capture.
- `cargo fmt --all --check`: PASS (an unrelated line in `room_launch.rs` that HEAD leaves unformatted was put back as
  it was). `cargo clippy -p data -p visual -p main --all-targets --locked -- -D warnings` (private target): PASS. `cargo build --release -p main --locked` (private target): PASS.
- No unit test covers model texture routing or the actor passes (the suite was cut to two tests in T706); none added,
  none run.
- The 18 models whose HD now binds, the region-fitted crowns and enemies, menu and journal models: NOT RUN in the game
  one by one (the reader census covers their binding).

## Uncertain

- The blended pass's depth: Bevy sorts the copy as a transparent mesh with depth test and no depth write, as phase 0xb;
  the exact sort order among an actor's own blended parts was not compared with the PC.
- The exe's texture upload was not traced: that every DDS level is uploaded is inferred from the files' chains, as in
  T1190.
- A picture's mip levels add about a third to its GPU memory.

Verdict: PASS at run level by capture for Roxas (tt07), the test room party and Axel, and event 613. Next: compare the
newly bound HD enemies (B_EX330, M_EX680) in their rooms.
