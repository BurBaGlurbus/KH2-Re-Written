# T769 — Characters lit by the area's light table; the shadow scaled by the light

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-25, burba through the project coordinator (round 2 of T768: "keep going toward 1:1, use
Ghidra"). Gate: presentation only (no rule changes). Prerequisites: T768. Build identity: local `main` after
`646b4c42` plus this change, release build of the shared folder. Source: the selected Steam KH2FM build, validated by
each run; the install was only read.

Reference and runs as T768 (`.local\lighting-parity\original-tt-shops.png`, tt07 Station Heights, burba's settings),
now framed closer to the original: `lighting-tt07-field.json` (the tt07-95 config out of battle mode),
`KH2RW_TOUR_VIEWS=-1990,200,780,0.40` three times, `KH2RW_TOUR_ZOOM=380-382` (two ticks of zoom-out: the original's
camera sits higher and looks down more than the follow camera's default), `KH2RW_TOUR_BODY=P_EX110`. Ghidra (plain
headless, read-only project copy) outputs: `research\lighting-parity-20261124\g\d8..d12`.

## What the executable does (new evidence)

- Every frame FUN_1403b9090 calls FUN_140170c10 for the object's body (`+0x6d0`) into a record at `+0x758`. It
  gathers the COL_ collision's polygons (BAR type 15, `DAT_140abd458`) around the feet (FUN_140173f50), keeps the one
  whose plane lies nearest a point 100 above the feet with that point on its front side and inside its outline
  (FUN_140173610; `+0x6c` = 100 for field objects, `DAT_140623be4` in FUN_140170b00) and takes its first byte as an
  index into the light table (FUN_14016f650: `DAT_140719864`, the type-14 record's +0x04, 16 RGBA entries; all
  0x80808080 without a record, FUN_14016f690). No polygon or no COL_ is entry 0. FUN_140171850 then scales the colour
  by type-27 point lights (no tt07 map has type 27; not ported).
- FUN_1403b9090 eases the object's colour `+0xa98` toward that entry by at most 16 per channel per frame (a direct
  copy when flag `+0x120` bit 21 is set; 0x80808080 with bit 13).
- FUN_1403cc3d0 makes the model colour `+0x8b0` = light × object colour (`+0x4d8`) >> 7 per channel; it reaches the
  vertex shader as cbShaderParam[1] (VS 015: `o1 = … × cb3[1] × 1.992`), so it multiplies the stored texel and can
  exceed 1. The same routine makes the shadow's alpha byte from the light's alpha: `(lightA × objA >> 7) / 128 ×
  +0xb8c × fade`, the fade being `actor_shadow`'s height fade. So a shadow under a light of alpha
  0x41 is about 25% dark, not 50%.

## Change

- `visual::actor_light`: `AreaLight` (light table + COL_ polygons) and `LitActor` on each field character root
  (`room_spawn::spawn_skinned_model`, beside its `ShadowCaster`); a system steps the eased colour at 60 Hz, puts
  it on the model's materials (`FogExt::tint`, multiplied on the stored colour in `fog.wgsl`, with the vertex
  colours) and its alpha on `ShadowCaster::light`.
- `visual::room`: the type-14 light table (`Environment::lights`) and the COL_ collision (`LoadedRoom::light_floor`);
  `spawn_room` inserts the area's `AreaLight`.
- `actor_shadow`: the alpha byte is `+0xb8c × light alpha / 128`.
- The event's fog swap keeps a material's tint.

## Measurements (mean RGB at the same features; framing now matched to the original's camera)

| Region | Original | Before T768 | After T768+T769 |
| --- | --- | --- | --- |
| Shop wall | 60, 38, 35 | 93, 60, 49 | 60, 39, 36 |
| Plaza floor, lit | 149, 70, 39 | 166, 89, 56 | 153, 77, 44 |
| Shadow band | 74, 41, 31 | 126, 67, 52 | 84, 42, 37 |
| Roxas's shirt | 191, 161, 104 | 172, 167, 126 (unlit) | 190, 161, 103 |
| Shadow between the feet, vs lit floor | ~20% darker | 50% darker | ~25% darker |

## Not changed, measured

- **Sky:** at the matched framing the original shows almost no sky (the shop's top meets the frame); the orange
  clouds in earlier captures came from our camera sitting lower. No tt07 program tried (1, 95, 100, 101) gives
  another sky.
- **Floor lamps:** ours keep a halo of about 12 px at 2560x1440 (glow on vs `KH2RW_GLOW_OFF`); the original's tiles
  show none past 2 px, while its round lamp has a tail to the right and down. Open: whether the tiles are class 1
  in the exe, and the exact quad placement below.
- **The glow quads' offset:** cbConstantVS's offset (dev `+0x138`) is the GS XYOFFSET register over 16
  (FUN_140473300 stores the register per context, FUN_1404726b0 writes the constant). No packed XYOFFSET constant is
  in the code; its value during dk::Glow comes from the packet stream at run time and needs a capture of the
  running game. T768's placement stays [I].
- **Shadow edge (checked 2026-11-25):** the silhouette size is right. Sora and Roxas (P_EX100, P_EX110) have objentry
  +0x56 = 2; FUN_1403cd820 passes type − 1 to FUN_1403cd500 (model flag bit 9), and FUN_1401ac690 draws class 0/1/2
  at 64/128/256 texels, so 128, as `ShadowCaster::texels`. With the light's alpha the edge at Resolution 100% and
  200% (`final-feet.png`) reads as soft as the original's; no change. The original game was not launched (burba
  skipped the runtime capture), so the glow XYOFFSET and the lamp tiles' stencil stay as traced.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p visual -p main --all-targets --locked -- -D warnings` | PASS |
| Release runs at the shops (Roxas body, Sora body, before binary), burba's settings, AA on | PASS (no validation errors) |
| Tests | NOT RUN (none cover these; none added) |

Pictures (ignored, `.local\lighting-parity\`): `r2-compare.png`, `r2-crops.png`, `r2-before-sora.png`,
`r2-after-sora.png`, `r2-after-roxas.png`.

## Verdict

PASS for character colour and shadow strength at this spot; the lamp halo, the glow offset's source and the shadow
edge stay open. Next: a runtime capture of the glow's XYOFFSET, then the lamp tiles' class.
