<h1 align="center">Model structure inspection</h1>

<p align="center">
  <b>Reading models, textures and motion from the game files, and how each reader was checked.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="package-inspection.md">Packages</a> ·
  <a href="image-inspection.md">Images</a> ·
  <b>Models</b> ·
  <a href="managed-inspection.md">Managed code</a> ·
  <a href="native-inspection.md">Native code</a> ·
  <a href="../../tools/README.md">Tools</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [Skeletons (T029)](#skeletons-t029)
- [Packets (T030)](#packets-t030)
- [Topology (T031 to T033)](#topology-t031-to-t033)
- [Model viewer (T034)](#model-viewer-t034)
- [Texture layouts (T035)](#texture-layouts-t035)
- [Texture pixels (T036)](#texture-pixels-t036)
- [Texture routing (T037)](#texture-routing-t037)
- [Uncompressed DDS images (T038)](#uncompressed-dds-images-t038)
- [Mip chains (T039)](#mip-chains-t039)
- [Textured viewing (T040)](#textured-viewing-t040)
- [Direct drawing (T041)](#direct-drawing-t041)
- [Texture animation (T042)](#texture-animation-t042)

</details>

## Skeletons (T029)

The existing `original_probe` accepts `inspect_model_skeletons: true` in a schema-1 explicit private selection bound to the selected source identity, index, ordinal and name hash. It freshly rehashes the complete candidate before model reads; quarantine remains in force. Output is new private metadata. No source writer, asset-file export or game session is involved. Omitted opt-in preserves ordinary probe fields/behavior.

`mdlx_legacy_3_4_structure_v1` reads type-4 BAR payloads with a type-3 root at reserved offset `0x90` and forward relative links to type-3/type-4 blocks. Limits are 32 MiB per payload, 16 blocks, 2,048 declared bones and 4,096 groups per block; ordinary selection/aggregate/report limits also apply.

It retains all eight header words, both halves of the packed count word, eight words per group, and a fingerprint of the legacy reader's fixed 288-byte unknown region. A zero bone pointer yields no records even when the header declares bones.

Each 64-byte bone retains four signed 32-bit header words, eight signed 16-bit views of those same bytes, and twelve raw float-bit words. Pinned `Mdlx.Model.cs` and `Models/ModelCommon.cs` disagree on bone header fields and model type labels. Neither interpretation becomes authoritative simulation data.

Legacy index/parent observations report roots, missing parents, duplicate indices, ordering and chains reaching a cycle. Duplicate indices make cycle accounting ambiguous (`null`); records stay intact. Rust chain accounting is linear in the bounded bone count.

`tools/Verify-ModelSkeleton.ps1` independently reconstructs selected originals and every replacement with the existing pinned transform/.NET deflate oracle, reads all BAR scalars, and compares model fields using an owned BinaryReader adapter guided by the pinned public layout. It records new private evidence and rejects discrepancies.

Full OpenKH model reading, VIF/DMA decoding, mesh assembly, transform multiplication, bind poses, animation and installed rendering do not execute in this route.

T029 qualifies finite structural observations over three selected models. Mesh and motion decoding, additional format profiles, semantic identity and a model viewer remain required. Names are candidate selectors; they do not prove character identity or installed behavior. Source stability and raw field agreement do not establish supported gameplay input or whole-game equivalence.

## Packets (T030)

T030 adds `inspect_model_packets: true`, requiring explicit skeleton inspection. Named `openkh_legacy_dma_vif_first_run_v1` reconstructs matrix lists/separators, DMA runs through a zero-QWC terminator, referenced VIF ranges and raw tags. Limits per model are 4,096 packets, 65,536 total tags, 4,096 tags/list entries per run/list and 32 MiB cumulative VIF reads.

`openkh_vif_first_run_zero_tops_v1` uses fresh 16 KiB memory, at most 1 MiB code/65,536 commands, and the unchanged public reader's first stop with TOPS zero. Cycle/row/column operands have no later memory effect in this public route; sign polarity, zero-count handling, vector fill/peek and suppressed masked writes reproduce its CPU observations. These do not qualify hardware semantics. Unknown commands and truncated/out-of-range operands reject.

The type-1 representation retains strip words, coordinate float bits, colors, normal words/bits, matrix counts and aligned weight-list indices. The public weight-list read continues after its count array; no alternate meaning is assigned to the retained vertex-index pointer.

Type-2/other layouts retain complete memory fingerprints/header observations with no typed geometry. No bind transforms, skinning or triangles are synthesized. `Verify-ModelPackets.ps1` independently reconstructs source/DMA fields, executes the whole pinned unchanged VifUnpacker class with its unchanged extracted alignment helper, and compares memory fingerprints, stop/counter and raw type-1 ranges.

Its explicit preflight route records observations only. Full model/VpuPacket/renderer execution remains separate.

The corrected T029 group count is nine. T030 matches those groups' 105 packets, including 82 type-1 data views and 23 type-2 layouts. Multiweight and normals are absent from this finite corpus; generated tests exercise their range/bit handling, without claiming installed coverage. Next resolve matrix/vertex associations, triangle assembly, type-2 shadow data and bind conventions before extending the viewer.

## Topology (T031 to T033)

T031 qualifies finite first-submodel/type-1 associations, UV bits and triangle references, including global corners that cross packet/part boundaries. T032 preserves disagreement between two public bind routes. T033 implements those as explicit `openkh_legacy_bind_fma_v1` and `openkh_modern_bind_fma_v1` inspection profiles, with finite bit comparisons and no installed-route choice.

## Model viewer (T034)

T034 supplies `model_inspector` in `main`; it runs inside the launcher as `"KH2RW Launcher.exe" model_inspector` (T228). Its arguments are the selected install root, bound private source manifest, private model selection and new private JSONL log, optionally followed by `--tour`, `--capture-dir <existing-private-directory>` and `--frames <180..100000>`.

The selection uses schema 1, the bound `source_content_identity`, ordinary index/ordinal/name-hash selections, `inspect_model_geometry: true` and a required `model_pose_profiles` array with one or two distinct profiles above. It rehashes all selected source files before decoding originals; prior reports and HD replacements are not model inputs. All output remains private and quarantine remains visible.

Arrow keys select models, P selects the explicit pose, Space cycles part isolation, 1/2/3 select axis views, I/J/K/L orbit, +/- zoom, F resets fit and Escape exits. The native mesh view uses a common fit across the selected profiles and diagnostic unlit part colors, with no textures/source normals/materials or installed renderer claim.

Global triangle references resolve against the whole model; isolation never silently rebases them. A tour visits both selected profiles' complete axis views and one isolated part per model; unfinished captures return failure. The finite capture verifier currently qualifies only the two-profile 900x900 axis tour described in T034.

All compared finite Mesh attributes agree independently. The complete-frame screen candidate retains 2,851 differing pixels, including nine foreground/background differences, over 24 states; no tolerance is accepted. Physical controls, animation, source materials/shadows and installed behavior remain unqualified. See [T034](../tasks/T034-source-model-inspector.md) and U015 for exact evidence and next work.

## Texture layouts (T035)

T035 adds an independent `inspect_model_textures: true` probe opt-in. It freshly validates the complete bound candidate, selects original BAR/type-7 entries and emits `openkh_model_texture_layout_clut_v1` metadata. Skeleton/packet/geometry/pose inspection is optional for this probe route.

Omitting the flag preserves previous report fields. The layout reader requires ordered nonoverlapping header/map/transfer/environment/picture/palette ranges, bounded pointers and indexed-4/indexed-8 texture environments. Other PSM values reject in this profile; no supported-build admission follows from a successful inspection.

Bounds are 32 MiB per payload, 1,048,576 palette colors, 4,096 texture transfers/environments/footer chunks and 128 MiB cumulative indexed-image reads per layout. It retains nine header words, 36 words per transfer (including the first CLUT transfer), 20 words per environment, TEX0/CLAMP scalar views, environment-to-transfer mapping, consumed image spans/hashes and every addressed CLUT index/color.

Consumed image length follows public constructor dimensions and indexed depth; QWC remains separate raw metadata. Alpha conversion saturates at 255. Disabled magic -1 retains the header and reads no offsets; active magic must be zero. These are explicit inspection exclusions and bounds, not complete format or hardware rules.

Footer records retain tags, exact spans and payload fingerprints; UVSC preserves three raw words without interpreting float bits. TEXA, dummy and final unknown data stay opaque. `Verify-ModelTextures.ps1` currently accepts a combined texture/skeleton probe so the existing independent storage/BAR/scalar preflight can be reused.

It compiles unchanged pinned public register/CLUT methods privately alongside an owned bounded scalar reader; neither full ModelTexture reading nor pixel swizzle, target code or writer methods execute. T035 compares three layouts, six environments, nine transfers, 1,536 CLUT entries and ten footer chunks.

Indexed-4/UVSC/disabled and high-field branches have authored controls but are absent from the actual finite corpus. Next qualify indexed pixels and HD/animated texture routing before extending native textured model viewing. See [T035](../tasks/T035-model-texture-layout.md) and U016.

## Texture pixels (T036)

T036 adds `inspect_model_texture_pixels: true`, requiring the texture-layout opt-in and an existing private directory as the probe's fifth argument. `openkh_model_indexed_getdata_v1` revalidates original layouts and decodes each environment's indexed span with its own CLUT.

For upload PSM zero, the public CPU route rearranges bytes with Encode32 and decodes indexed8/indexed4 pages; complete 128x64 or 128x128 pages respectively are required. Nonzero uploads preserve the public direct byte path, without asserting those values are valid hardware modes.

Dimensions are bounded to 4096 per axis, exact packed lengths and even indexed4 pixel counts are required, RGBA is at most 64 MiB per image and 128 MiB per layout/probe; the probe allows at most 64 decoded images. Indexed4 retains high nibble first. Straight RGBA preserves hidden RGB under zero alpha; no color-profile, premultiplication or shader transform is inferred.

New private files use deterministic sample/BAR/environment stems with `.indices` (public packed output), `.clut` (RGBA palette), `.rgba` (RGBA marker, two little-endian dimensions, then straight pixels) and a checkerboard-composited inspection BMP. All are CREATE_NEW and outside source/Git.

Separate pixel markers leave T035's raw layout fields intact. `Verify-ModelTexturePixels.ps1` independently reconstructs originals/layouts and executes the unchanged pinned Texture.GetData and Ps2 reform methods in private minimal input shapes, then performs owned high-first RGBA expansion and complete byte comparisons.

Full model-texture reading, target code, source-file writers, GS microprograms and footer animation do not execute.

All six selected indexed8/upload-zero images match over 303,104 pixels and 1,212,416 RGBA bytes; all six previews were visually inspected. Sixteen authored cases independently compare 565,382 packed bytes across both indexed depths, several page arrangements and four direct-upload cases; these add no installed coverage.

Altered index bytes reject. HD replacement/environment/UV routing, TEXA semantics, installed alpha/filter/addressing and native textured mesh viewing remain next prerequisites. See [T036](../tasks/T036-model-texture-pixels.md).

## Texture routing (T037)

T037 adds `inspect_model_texture_routing: true`, requiring explicit layout and geometry inspection. It selects exactly one type-7 `tim_` BAR entry and revalidates layouts and geometry from original bytes. `openkh_egs_raw_bounded_footer_links_v1` retains all 16 TEXA header words and bounded sprite spans/hashes, applies the pinned public RAW base/TEXA offset formulas, and preserves all exact replacement matches, duplicate candidates and unmatched records.

Candidate order interleaves each environment's base and its recognized TEXA chunks. Matching never clears unknown high bits or chooses an ambiguous match. TEXA slots, frame groups, events and sprite pixel interpretation remain undecoded.

Limits inherit the 32 MiB original/payload/layout profile and add 64 replacement records with unique ordinals. Each TEXA sprite span must fit its own footer chunk and use indexed4 or indexed8 stride; this is a stricter inspection exclusion than the public reader.

Geometry routing allows 4,096 environments, 262,144 finite global UV records and 524,288 triangles. It retains raw texture indices, applies the public render expression's 16-bit mask and rejects unknown environments. Global UV corners resolve against the whole model, including references to earlier parts; negative/out-of-unit coordinates are preserved without clamping.

The public renderer may retain a previous texture for an invalid index; this bounded inspection route rejects such inputs explicitly.

`Verify-ModelTextureRouting.ps1` independently reconstructs storage, BAR, texture layouts and topology in separate processes, then executes unchanged pinned RAW/IndexOfByteArray and TextureAnimation.SpriteStride privately with owned scalar/input shims. All nine finite public offsets, three TEXA headers/spans totaling 142,336 sprite bytes, 82 part associations and 12,318 triangle UV corners agree; 89 corners cross part boundaries.

Eight replacement records match exactly. One stored offset has an additional high bit and remains unmatched; its meaning is unqualified. A generated signature inside picture data makes the public scanner add a spurious fourth target while bounded footer routing returns three.

General scanner equivalence is explicitly false. Altered candidate offsets and missing opt-ins reject; all prior T035 fields are recursively preserved.

ObjectEntity's public MeshLoader consumer chooses legacy MdlxParser, while this explicit geometry profile follows Kkdf2MdlxParser. Evaluating their signed16/4096 and integer-truncated /16/256 UV expressions on 6,037 independently reconstructed strip records gives 6,023 differing records / 11,520 differing component words, maximum component delta 0.003662109375.

This expression comparison does not execute the full legacy reader or qualify equivalent associations, installed route or tolerance. No installed UV convention is selected.

## Uncompressed DDS images (T038)

Nine independently storage-qualified replacement header leads include three DXT5 images and six uncompressed DDS images, outside the current HD decoder's accepted formats. The three TEXA-associated HD headers have atlas dimensions consistent with four times sprite width and four times the vertically stacked sprite height; that lead does not qualify pixels or runtime animation.

Next T038 qualifies the uncompressed DDS format before native HD textured viewing, retaining the unmatched offset, competing UV/bind routes and U015 raster failure. Original static texture viewing can use the explicitly named inspection profile without claiming installed fidelity. See [T037](../tasks/T037-model-texture-routing.md).

T038 qualifies those six uncompressed images with `dds_bgra8` / `legacy_dds_bgra8_straight_rgba8_v1` in the shared HD decoder. It admits only bounded single-level legacy 2D DDSs with exact 32-bit A8R8G8B8 masks, RGB/alpha flags, zero FourCC, tightly packed width-times-four row pitch and complete logical payload.

Other masks, padded rows, extra surfaces/levels, extended formats and unknown flags reject in this named inspection profile. The existing 32 MiB input, 4096-per-axis, logical length and opaque storage-alignment bounds remain. Only red and blue byte positions swap; alpha, hidden RGB, row order and every source byte channel are preserved.

The actual decoder profile is always reported; selecting the BGRA profile for BC3 rejects, while PNG retains its pinned decoder.

`Verify-OriginalSamples.ps1` optionally exports independently reconstructed replacement bytes to an existing guarded private `ReplacementInspectionDirectory`, using numeric identities and CREATE_NEW. Its default route is unchanged. `Build-BgraReference.ps1` enforces the pinned public conversion-file hash and privately extracts complete unchanged BGRA-load/RGBA-store switch cases and bias declarations.

`Verify-BgraImages.ps1` checks private binary/build provenance, reconstructs current replacement storage again, executes those public branches and compares complete RGBA buffers and report dimensions/lengths/fingerprints. Full DirectXTex import, gamma conversion, WIC success and installed rendering are not claimed.

All six source images / 4,440,064 pixels / 17,760,256 RGBA bytes match completely; all six private checkerboard previews were inspected. Six authored cases / 70,667 pixels cover each channel's full byte domain, hidden RGB, odd-width/narrow rows and the maximum admitted row width.

Altered output pixels, malformed native input, existing output and a corrupt public pin reject without overwriting evidence. The selected original's T037 fields agree recursively. The installed WIC DDS decoder rejects the uncompressed sample; that backend limitation is retained separately from the public-branch PASS.

## Mip chains (T039)

T038 left an eleven-level DXT5 replacement outside the ordinary single-image decoder. T039 adds explicit `legacy_dds_bc3_mip_chain_v1` admission and `decode_bc3_mip_chain`, retaining the existing normalized CPU pixel profile. Complete DDS header words, each logical width/height and contiguous physical block span remain metadata.

Dimensions halve with a minimum of one; partial 4x4 blocks clip only their out-of-image texels. No mip generation or filtering occurs. Input is at most 32 MiB, dimensions at most 4096, declared levels at most the dimension-derived maximum (13), and cumulative RGBA at most 64 MiB before pixel allocation.

Exact legacy flags/FourCC/linear size/2D caps/count/complete payload are required; excessive counts reject rather than clamp. Reserved unused words remain uninterpreted. The ordinary single-image route still rejects mip chains and partial blocks.

`inspect_hd_mip_chains: true` in the private probe selection requires `inspect_hd_images: true` and `bc3_normalized_nearest_rgba8_v1` before inspection. It freshly hashes the complete bound source, admits the complete chain before allocating or exporting pixels, and accounts every mip against the probe's 128 MiB pixel bound.

Base image fields remain available for existing preview consumers; `decoded_image.mip_chain` retains full layout and per-level fingerprints. Its optional new private `.mips` file contains `MIPS`, a little-endian u32 count, then each level's u32 width/height, u64 source offset/length and complete row-major straight RGBA.

The base `.rgba`/checkerboard BMP remains separate. All outputs are CREATE_NEW; previous non-HD fields and omitted-opt-in behavior are preserved.

`Build-Bc3Reference.ps1 -MipChains -PitchSourceDirectory <private-pinned-public-source>` privately compiles the existing unchanged public block decoders plus the complete unchanged normal ComputePitch branch body and MulOverflow inside owned bounded scaffolding. Its default single-level adapter stays available.

`Verify-Bc3MipImages.ps1` freshly reconstructs independent replacement storage, verifies binary/extract provenance and compares every complete source-span/pixel envelope, retained raw header and per-level fingerprint. It does not execute the whole public DDS importer or installed code.

One source chain matches at all eleven levels / 1,398,101 pixels / 5,592,404 RGBA bytes, including 2x2 and 1x1 tails. Ten authored chains / 56 levels / 100,551 pixels match completely, covering odd/rectangular/narrow/partial chains and truncation to a declared prefix.

The two other sampled single-level BC3 images independently match over 1,572,864 pixels, and all six previously qualified BGRA buffers are unchanged. A copied final tail byte rejects; native malformed inputs/existing output and changed public pins reject. The base chain preview was inspected; no draw, material or character semantics follows from its shapes. See [T039](../tasks/T039-model-bc3-mip-chain.md).

## Textured viewing (T040)

T040 adds source-bound textured mesh viewing. An explicit private model selection requires `inspect_model_textures: true`, distinct `model_texture_modes` and distinct `model_uv_profiles`. Modes are `part_colors`, `original_indexed` and `exact_hd_base`. UV profiles are `openkh_kkdf2_integer_truncated_uv_v1` and `openkh_legacy_signed16_uv_on_kkdf2_topology_v1`: only the UV expression changes on qualified Kkdf2 topology.

The second profile does not execute the complete legacy reader. Missing/ambiguous exact HD base links receive no texture or ordinal fallback and appear magenta. TEXA targets and complete source mip chains stay retained without selecting animation frames. Cumulative retained RGBA is bounded at 128 MiB before pixel allocation; selection images are bounded at sixty-four. Texture sets are shared across models from one original.

The native inspector logs actual Mesh UV attributes, CPU Image upload-input fingerprints and the uploaded mip descriptor separately from screenshot readback. Diagnostic presentation is SRGB input, base mip zero, nearest/clamp, opaque/unlit/double-sided with the existing common pose fit.

Locked Bevy 0.19.1 image/shader members were checked against exact package archives and VCS pin `b56fc29d3016e641754765244b5ba3f9cc504671`. These are inspection settings, without installed-game qualification. Interactive T/U choose texture/UV; physical controls remain NOT RUN.

`Verify-TexturedModelInputs.ps1` compares all fifteen source images/twenty-five levels/7,714,133 retained pixels against prior complete independent indexed/HD proofs, builds both UV pools from independent raw packet words and checks 24,636 expanded reference UV corners, 298,680 actual Mesh corners, 1,908 exact image upload bindings and 84 explicitly unresolved bindings across ninety-six views. `Verify-ModelInspector.ps1 -Textured` preserves independent position/topology/common-fit checks and verifies every 900x900 capture against native readback.

Its untextured raster oracle cannot qualify textured shading; textured screen verdict is NOT RUN. Six representative actual captures were visually inspected. Complete finite input agreement does not establish character/material identity or installed rendering.

The omitted-opt-in twenty-four-state untextured tour retains every prior view field exactly. Complete captures differ from T034 at seventy-four pixels in one state; current owned raster comparison remains FAIL at 2,777 pixels including nine coverage differences.

A same-binary/source repeat changes 586 pixels in another state with identical view fields and no coverage change; its raster comparison remains FAIL at 2365 pixels including nine coverage differences. Capture stability is unresolved. No tolerance is accepted or cause inferred.

T037's unmatched high-bit offset remains raw, unknown and unmasked. TEXA animation/frame choice, installed UV/material/sampling, authoritative simulation and U015 raster agreement remain open. See [T040](../tasks/T040-textured-model-inspector.md) for source identities, checks and exact private evidence locations.

## Direct drawing (T041)

T041 adds optional `--direct-draw` for a diagnostic comparison using Bevy's existing `NoIndirectDrawing` camera component. Default drawing stays available. Admission names the option; each view separately records/asserts the actual camera component. Pinned Bevy sources show atomic indirect-command allocation and distinguish this camera route from GPU culling, motivating the control without identifying the observed pixel cause.

Both direct untextured tours repeat exactly at all 24 states/19,440,000 complete pixels; the owned raster still FAILs at 2,756 pixels including nine coverage differences. One direct textured tour preserves all 96 states' independent Mesh/UV/image/upload-input/readback qualification; textured repeat and screen/material equivalence remain NOT RUN. Two representative direct textured captures were inspected.

`Verify-ModelCaptureRepeat.ps1` checks complete source/profile/admission/exit/state/camera evidence and every logged view, then compares entire independently decoded 900x900 RGBA frames after checking their native readback identities. Background, edges and alpha stay in the comparison.

Altered final alpha bytes and Mesh words reject without modifying original evidence or writing a PASS report. Finite repeat agreement does not qualify all hardware/process behavior or installed rendering. See [T041](../tasks/T041-model-direct-draw.md); next source motion/TEXA inspection retains the raster uncertainty.

## Texture animation (T042)

T042 adds explicit `inspect_model_texture_animations: true`, requiring texture-layout inspection and a fresh complete selected-source scan. `openkh_texa_bounded_frame_graph_v1` retains signed slot words, raw group offsets and every visited four-u16 frame, including its logical index, body offset, control nibble, signed twelve-bit relative delta, next index and repeated index.

The pinned public constructor advances Jump and Stop by their relative delta and other controls sequentially; these are reader observations without playback interpretation. Fixed eight-byte records follow that constructor while the header's FrameStride stays raw.

Negative logical indices, aliased groups, unknown control nibbles and unqualified duration/sprite values remain visible. Every range is bounded inside its TEXA body; cumulative limits are 262,144 slots, 4,096 groups and 65,536 frame visits, with 16,384 visits per group.

The probe applies selection-wide limits before report conversion. No slot, animation, timer or sprite is selected for rendering.

`Verify-ModelTextureAnimations.ps1` independently reconstructs current storage, validates the complete BAR table/layout and requires every type-7 payload, including those without TEXA. It executes the unchanged pinned footer constructor and frame getters in private owned scalar scaffolding, then compares every finite raw/derived field and sprite-span identity.

Full Xe.BinaryMapper, the full model reader and installed runtime do not execute. Three headers, 166 slots, 63 groups and 229 frame visits match. Six authored payloads also match, covering signed delta extremes, all sixteen control nibbles, negative indices, aliases, ignored FrameStride and the full signed slot-word domain.

Changed frame words, omitted empty payloads and missing opt-ins reject; original evidence remains unchanged. Prior T037 fields and omitted-opt-in behavior match exactly. See [T042](../tasks/T042-model-texa-records.md). Installed slot/event selection, timing, sprite/palette rendering and skeletal motion remain unqualified.
