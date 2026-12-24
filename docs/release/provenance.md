<h1 align="center">Foundation provenance</h1>

<p align="center">
  <b>Where the project's code, tools and dependencies come from, task by task.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="../fidelity-contract.md">Fidelity contract</a> ·
  <a href="../research/source-and-release-policy.md">Source policy</a> ·
  <a href="../research/supported-builds.md">Supported builds</a> ·
  <b>Provenance</b> ·
  <a href="publishing.md">Publishing</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [Own work and dependencies](#own-work-and-dependencies)
- [Readers and research tools (T010 to T016)](#readers-and-research-tools-t010-to-t016)
- [Text and fonts (T017 to T022)](#text-and-fonts-t017-to-t022)
- [Images (T023 to T028)](#images-t023-to-t028)
- [Models and motion (T029 to T036)](#models-and-motion-t029-to-t036)
- [Later dependencies (T076 onward)](#later-dependencies-t076-onward)

</details>

## Own work and dependencies

Own source, documentation, and the generated 8x8 development checker BMP are authored for this project except for the attributed package transform/message/font format readers. No game content is used in the smoke app. Existing Apache-2.0 repository license retained.

Bevy 0.19.1 is MIT OR Apache-2.0. serde/serde_json, sha2 and flate2 1.1.10 are pinned through Cargo.lock. OpenKH's public EgsEncryption algorithm/constants, Msg record/command arities, and RawBitmap/FontContext/Ps2 pixel/palette rules are adapted into bounded Rust inspection readers; source pin, modifications and upstream copyright/NOTICE are retained in the root `NOTICE`. No original game executable code is copied.

The resolved Windows dependency metadata is in `dependency-inventory.csv` (273 reachable workspace packages at T023). Codec features enable flate2's pure Rust zlib-rs backend alongside the enabled miniz_oxide feature, with no native product toolchain addition.

SPDX labels are metadata evidence, not the final license-text/attribution audit; release packaging still needs all applicable license texts and notices. No font or code from Skate3/iw4L is copied. The PowerShell comparison script compiles audited OpenKH transform/Msg/RawBitmap/Ps2/interface methods privately in memory and does not invoke source-writing tools; using directives and minimal stream/standalone helper bindings are adapted for compilation.

See the pinned tool audit and `docs/research/tool-prerequisites.md` for distinct license dispositions. Requested repository material remains in ignored research staging; universal-modder's exact read-only header function was executed there, without copying it into the product. No PS5 relinker/runtime is copied or linked.

## Readers and research tools (T010 to T016)

T010 adds original PowerShell static-reader tooling and an authored C# conformance fixture. ILSpy's MIT-licensed decompiler library stays in external private tool storage; it is neither linked into the Rust product nor copied into Git. Version/hash/finite-oracle evidence is in `docs/research/managed-inspection.md`.

Package signature verification and full transitive attribution remain uncompleted. Proprietary method inventories and pseudocode stay outside Git; no target executable code or extracts are introduced into the product.

No release package exists. Finite storage decoding samples and a running reference title do not establish whole-game compatibility, full license audit, fresh-machine verification or fidelity. Candidate source manifests, actual hashes, decoded game bytes, saves and reference captures remain outside Git.

T011 adds original Java/PowerShell static-native inspection tools and an authored C fixture. Ghidra 12.1.4 and its bundled notices/SBOM remain external; none is linked/copied into the Rust product. Its core engine prerequisite is qualified on finite authored cases; the requested MCP bridge is still unqualified.

Target pseudocode, disassembly, addresses, values, source identities and engine projects/cache outputs remain excluded from Git/distribution. The authored fixture models no game rules. See `docs/research/native-inspection.md` and T011 for hash/host/source controls and limitations.

T012 separately qualifies the pinned Apache-2.0 bridge on finite authored and selected-source reads; its unchanged source, built JAR, locked Python environment and Maven build dependencies remain external. The launcher adds optional private project retention using the existing guards.

No bridge/decompiler code, vendor pseudocode or proprietary project is copied/linked into the Rust product or repository recovery bundle. Maven's published archive digest was checked; PGP verification and complete transitive license audit remain unfinished. See `docs/research/bridge-inspection.md` and T012 for scope, source boundaries and lifecycle results.

T013 repairs the original native reader using the external engine's public function-body API and disables separate ordinal lookup. No engine source is copied into the product. Authored regression scripts/bytes and independently checked target startup listings remain private research outputs; repository changes contain only original reader adjustments and evidence documentation.

Target-derived imports, addresses, bytes, values, pseudocode and projects remain excluded from Git/distribution. The finite 48-instruction comparison establishes no whole-game or full-decompiler equivalence.

T014 adds original PowerShell rel32/PE mapping helpers, generated-byte checks and qualified-parent admission. The observed branch encoding is decoded using platform scalar reads; no external implementation or target code is copied. Synthetic fixture modifications and mocked parent/inventory records remain explicitly test data in private storage. Two additional startup listings and indirect-slot observations remain private; no new Rust/product dependency or game rule is introduced.

T015 extends those original helpers for strictly bounded static indirect slots and generated tests. Pinned public x86 semantics and independent observations guide verification without copying engine or target implementations. Actual pointer values, candidate entry code and initialization leads remain private. File-slot qualification establishes no live destination or gameplay behavior; no Rust dependency or game data is added.

## Text and fonts (T017 to T022)

T017 extends the attributed OpenKH-based message reader with borrowed lossless command boundaries from public model lengths, explicitly preserving a record-reader/decoder disagreement. Its independent adapter compiles unchanged public model sources privately; no glyph dictionary or vendor text enters the product.

All candidate names, per-record IDs/offsets/hashes, token fingerprints and source reports remain external. Generated tests contain no game bytes, no new Rust dependency is added, and text/runtime equivalence remains unqualified.

T018 adds the attributed Apache-2.0 public International-system character/complex-symbol table and grouping rules, retaining original spans and unsupported model values separately. This public implementation data is distinct from proprietary game text; no installed strings or source-derived dictionaries are shipped.

The independent oracle executes unchanged public decoding privately. Golden test fingerprints come only from authored synthetic bytes. No new dependency, font asset, vendor text, source identity or private record enters Git/distribution; full glyph/runtime/language equivalence remains unresolved.

T020 adds attributed public font-cell geometry with stricter bounds and original source-code candidate identities, plus an owned read-only pair probe and comparison adapter. Exact pinned draw methods/constants are compiled privately for comparison, alongside the existing independently verified public RawBitmap reader.

Generated boundary/crop tests contain no vendor data. Actual font/spacing bytes, cells, hashes and source pair selections remain external; no image asset, game code or new dependency enters Git/distribution. Candidate cell agreement does not establish glyph meaning, runtime pairing or installed advances.

T021 extends the attributed public profile with source-paired re-encoding, separating plain/complex categories and retaining canonical unsupported aliases without replacing originals. Its independent adapter compiles unchanged public encoder/model sources privately; opaque source bytes and IDs are represented only by private counts/hashes.

Exhaustive encoding golden hashes use authored bytes/public code. No game string, target implementation, new dependency or source identity enters Git/distribution; record round-trip agreement does not establish runtime glyph or gameplay equivalence.

T022 extends the existing public storage alignment reader to bounded complete replacement lists and exact private selections. Authored synthetic fixtures cover the previously uninspected tail. The independent adapter reuses unchanged public transformation and native Windows PNG decoding for private derived inspection previews.

Actual prefixes, source linkage observations and images remain external; no PNG/DDS payload, bitmap, vendor glyph map, target code or new dependency enters Git/distribution. Header/preview observations do not establish installed rendering or HD UV semantics.

## Images (T023 to T028)

T023 reuses image 0.25.10 and crc32fast 1.5.2 directly; PNG/DDS features add png 0.18.1, fdeflate 0.3.7, miniz_oxide 0.8.9 and zlib-rs 0.6.8 without changing existing package versions. Public package revisions/checksums and license metadata are inspected; the zlib-rs notice is retained with trailing whitespace normalized in `zlib-rs-LICENSE.txt`.

Image conversion is delegated to the licensed library, with owned source-bound checks and explicit stored-channel profile. Owned native WIC oracle/first-divergence tools introduce no target code or vendor fixture; native binaries, copied source images and all pixel evidence stay private.

PNG byte agreement and DDS disagreements are recorded separately, with no installed-rendering or tolerance claim. Windows codec DLLs are system components used locally, not shipped. The regenerated dependency inventory omits filesystem paths.

T024 adds an owned authored BC3 scalar corpus and arithmetic diagnostic, plus an owned adapter/builder for unchanged Microsoft DirectXTex methods at `1acf4ebe6330e06b7eb52e8db63d4f824ad77427`. Three public source hashes are enforced before extraction/compilation.

Public MIT-licensed headers/methods/license and all native build products stay private; installed Windows SDK DirectXMath is used locally, with input hashes recorded. Git contains owned tooling and synthetic expectations only. No new product dependency, selected runtime profile, target code or vendor fixture is added.

Exact finite CPU comparisons do not establish installed shader/font behavior or permit distribution of private evidence.

T025 integrates an owned bounded integer BC3 CPU profile from public format relationships, T024's pinned public implementations and independent scalar/source observations. Profile selection is explicit; legacy library output and PNG behavior remain available with actual per-image identity.

New tests contain authored format bytes/expected values; no installed image, engine code or vendor glyph map enters Git. No dependency is added. Fresh source-bound storage/pixel evidence and all derived previews remain private. Finite CPU equality establishes no installed shader/channel/filtering or whole-game equivalence.

T026 adds owned source-bound texture inspection/channel projections and an independent visible-region capture verifier. Bevy/image/serde_json/sha2 versions are unchanged; four direct dependency edges to existing packages/crates are added. No new external package or asset is introduced.

Bevy CPU-upload/readback APIs are resolved at revision `b56fc29d3016e641754765244b5ba3f9cc504671`; private captures preserve source/readback fingerprints and full-validation context. Synthetic tests/control pixels are authored. Every actual image, RGBA frame, source selection/identity and capture stays outside Git/distribution.

Quarantined viewing and finite projected-pixel agreement do not enable gameplay or qualify installed shader/font semantics. Development hash-path optimization changes no source bytes or simulation profile.

T027 adds owned bounded IMGD header/range observation, channel statistics and independent scalar/distribution checks, using existing locked dependencies. Format layout is resolved against unchanged OpenKH Imgd/EgsTools at the existing audited pin; only public transform code executes for independent storage reconstruction.

Actual headers, bitmap/CLUT bytes, histograms, source identities and linkage coordinates remain private. Tests use authored bytes. Header and statistical agreement establish no installed shader/glyph semantics or full format/gameplay equivalence.

T028 adds an owned explicit indexed-8 linear IMGD CPU profile and private inspection output, reusing existing dependencies/preview routines. The verifier executes only the unchanged public GetClut8/Ps2.Repl/Ps2.FromPs2Alpha methods at the audited OpenKH pin, with an owned invocation adapter; no target executable or writer is loaded.

Public code, all original indices/palettes/pixels and failed/successful oracle outputs stay private. Git tests use authored bytes. Finite CPU equality and paired dimensions qualify no installed glyph/channel/UV rule or gameplay source.

## Models and motion (T029 to T036)

T029 adds an owned bounded model-structure reader guided by public BAR/legacy MDLX layouts at the same audited OpenKH pin, retaining competing header views and raw float bits. An owned BinaryReader adapter independently checks scalar reads and graph observations; full OpenKH model code, target code and writer methods do not execute.

Existing storage oracles reconstruct original/replacement bytes privately. No new dependency, game rule, vendor mesh/skeleton/transform, source identity or personal path enters Git/distribution. Tests are authored synthetic bytes. Finite field agreement qualifies no transform convention, installed rendering, animation or gameplay equivalence.

T030 adapts the attributed pinned public VifUnpacker CPU behavior and DMA/VpuPacket layouts into bounded Rust first-run/raw-data readers; root NOTICE records the additions. The verifier compiles the whole unchanged public VifUnpacker class privately with its unchanged extracted Align helper and an owned bounded DMA/scalar adapter.

No full model/VpuPacket reader, target code, microprogram or writer executes. Public source hashes, source-derived packets/VU memories/coordinates and all oracle evidence stay private. Tests are generated synthetic bytes. No new dependency, installed transform rule or game data is introduced.

T029's private summary counting error is corrected to nine group headers while preserving its original reports and failed summary.

T031 adapts attributed public matrix association and preprocessing topology into an explicit bounded first-submodel/type-1 CPU profile. The independent verifier compiles unchanged public extension/preprocessing methods, support classes and enum at the audited pin; owned minimal shapes bridge independently reconstructed source packets and normalize outputs.

Full model/VPU readers, numerical skinning and target code do not execute. Public integer UV truncation and persistent strip-ring behavior remain explicit. No new dependency, bind/renderer/gameplay rule or vendor fixture enters Git; tests are authored synthetic structures.

Actual geometry, source identities, failed control copies and public extraction fingerprints stay private. Finite topology equality qualifies no installed transform convention or whole-game fidelity.

T032 adds owned research tooling that compiles two unchanged public bind methods at the audited OpenKH pin into private minimal input shapes. Its owned coordinate comparison follows the public Kkdf2 single/multi expressions using recorded .NET arithmetic, with authored synthetic controls.

Full model/readers, full skinning methods, target code, microprograms and writer routes do not execute. No product dependency, bind profile, renderer choice or vendor fixture is introduced. Actual scalar inputs, competing matrices/positions, numerical differences, runtime assembly fingerprints and source identities remain private. Disagreement is retained without a tolerance or installed-route selection.

T033 adds explicit bounded Rust inspection bind/coordinate profiles following the attributed OpenKH routes and MIT .NET math ordering at `60629d14374c56f1cb51819049ad1fa529307f8d`. NOTICE and the full `dotnet-runtime-LICENSE.txt` retain attribution. No package dependency is added.

Public release source guides arithmetic; exact installed .NET patch-source retrieval failed and remains unqualified. Independent public method execution and owned .NET coordinate expressions verify each finite bit stream without a tolerance or installed-game route choice.

Tests contain authored scalar/quaternion examples only; actual poses, source identities, reference hashes and altered-evidence failures stay private. Full public readers/skin methods, target code, renderer and writer routes do not execute; no authoritative simulation or game data is introduced.

T034 adds owned bounded source-model inspection and native untextured geometry viewing, using explicit public pose choices and freshly validated originals. Enabling Bevy's pinned native 3D material feature adds `bevy_pbr` 0.19.1 (MIT OR Apache-2.0) and required `bevy_mikktspace` 1.0.0 (Zlib AND (MIT OR Apache-2.0)); full tangent-library Zlib/MIT notices are retained, and no tangent method is invoked.

Registry archive hashes/VCS metadata were checked against the lock. No other external version changes. Mesh-attribute comparisons use independently reconstructed public inputs and owned normalization, while WIC capture checks retain an explicit failed full-frame raster candidate comparison.

Tests are authored synthetic data; actual mesh/pose words, source identities, pixels and failed/successful capture evidence stay external. No installed material, shadow, animation, gameplay rule or whole-game equivalence is asserted.

T035 adapts attributed OpenKH ModelTexture/Tm2/Ps2 register, indexed span and CLUT behavior into an explicit bounded inspection profile, retaining raw words and opaque footer spans. NOTICE records the same audited OpenKH pin; no dependency changes. The verifier compiles unchanged extracted public register/CLUT methods privately with an owned BinaryReader adapter, reusing independent storage/BAR/scalar checks.

Full ModelTexture reading, pixel swizzle, target code, texture-animation and writer methods do not execute. Authored synthetic tests cover bounds, high fields, disabled headers, indexed-4 and UVSC; actual layouts, palettes, spans, identities, failures and reference fingerprints remain external. No installed material/HD mapping, gameplay rule or new unique asset is claimed.

T036 adapts attributed OpenKH Texture.GetData and Ps2.Reform32/8/4 CPU rearrangements at the existing audited pin. NOTICE records the additional adaptation; no dependency changes. Lookup tables are public constants, and tests/case inputs are authored synthetic bytes.

The verifier compiles unchanged public GetData/reform methods privately with minimal owned input shapes and independently reconstructed original/layout/CLUT data; owned high-first expansion compares every index, palette and RGBA byte. Encode32 operates only on memory buffers; full model readers, target code, source-file writers, microprograms and footer animation do not execute.

Actual pixels/previews, identities, control copies and reference extraction evidence remain external. No installed shader, material/HD mapping, gameplay rule or new unique original asset is claimed.

## Later dependencies (T076 onward)

T076 (amended on the user's instruction "use lewton"): the music SCDs' Ogg Vorbis audio is decoded with lewton 0.10.2 (MIT OR Apache-2.0, pinned, default features off, so no ogg/async dependencies); its dependencies byteorder and tinyvec were already in the graph. Ogg page reassembly and the SCD wrapper are this project's own code.

An in-house Vorbis decoder written first was checked against lewton on music118/119 (identical length and loop points, max difference 1 LSB, 99.8–99.9 % of samples identical) and then removed.

T333 adds Linux-only dependencies, none of them compiled into the Windows build: cpal 0.18.2 (Apache-2.0, pinned, default features off) with alsa 0.11.0 and alsa-sys 0.4.0, and Bevy's `x11` and `wayland` features, which bring winit's X11 and Wayland crates. `dependency-inventory.csv` stays the Windows inventory and does not list them, so a Linux release needs its own inventory and licence audit.

T1064 adds the code mod sandbox (`source/code_mods`): Wasmtime 50.0.3 with Cranelift (Apache-2.0 WITH LLVM-exception; default features off: runtime, cranelift, std, parallel-compilation, backtrace) and the crates it brings (cranelift-*, wasmparser, gimli, object, regalloc2, target-lexicon and others; `Cargo.lock` lists them). `dependency-inventory.csv` was not regenerated for them.

The code mod SDK and examples (`modding/`, Apache-2.0) are a separate WebAssembly workspace with no dependencies, not part of the game's build. The Skate 3 code mod made with T1064 is GPL-3.0 and lives in its own repository, `BurBaGlurbus/KH2RW-Skate3-Mod`.
