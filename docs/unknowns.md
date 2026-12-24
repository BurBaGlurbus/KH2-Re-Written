<h1 align="center">Open evidence and decisions</h1>

<p align="center">
  <b>What is still not known, who can answer it, and which gates it holds up.</b>
</p>

<p align="center">
  <a href="../README.md">README</a> ·
  <a href="README.md">Documentation</a> ·
  <a href="folder-guide.md">Folder guide</a> ·
  <a href="CURRENT-STATE.md">Current state</a> ·
  <a href="milestones.md">Roadmap</a> ·
  <a href="controls.md">Controls</a> ·
  <a href="mods.md">Mods</a>
</p>

Priority after user steering: use decoded room/character data to deliver a first playable scene; retain all required fidelity and source gates. Room collision response, movement/camera and animation need measured evidence before gameplay claims.

## Open questions

| ID | Unknown | Owner | Blocks | Resolution |
|---|---|---|---|---|
| U001 | Exact baseline edition and independent build integrity; Steam verification history | User + agent | Final P00/P02 | [Details](#u001) |
| U002 | Approved reference display, controller and visual/timing tolerances | User + agent | Final P00/P03/P09 | Identify devices/settings and measure captures |
| U003 | Vendor save import required? Alternative voice language? | User | Final P00/P23/P26 | Explicit choice; native saves/baseline audio remain required |
| U004 | English/Japanese message/font resources and lawful source for missing variant | Agent then user | P02/P07/P12/P25 | Inventory actual language dependencies without swapping source |
| U005 | Complete KH2/shared source closure and edition-qualified supported profile | Agent | P02/P06/P07/P08 | [Details](#u005) |
| U006 | Controlled reference settings/input/capture scenario | Agent + user | P03/P09/P10 | [Details](#u006) |
| U007 | Controller and second/restricted Windows environment | User | Final P03/P04/P30/P31 | Physical device and second machine/account test |
| U008 | Every campaign/optional route and language surface denominator | Agent | P00/P27/P28 | Discover from source/reference, preserve unknown records |
| U009 | Repository visibility and public/private release preference | User + agent | Any push/release | Check visibility; private research never pushed |
| U010 | Message command 0x17 record-reader/decoder length disagreement | Agent | P12/P25 command semantics | T017 preserves both interpretations; 485 source tokens observed, runtime behavior and future parameter-zero cases unresolved |
| U011 | Unsupported International-profile slot in 51 source records; public unsupported-value alias | Agent | P12/P25 text/glyph completeness | T018 retains source spans/public values; T020 qualifies candidate cells; T021 checks public re-encoding but leaves all 51 slots unknown and outside its text draw route; installed/HD glyph meaning required |
| U012 | HD font/text/icon layout and root internal-image dependency | Agent | P07/P12/P25 | [Details](#u012) |
| U013 | BC3 numerical reconstruction and packed HD glyph channels | Agent | P12/P14/P25 | [Details](#u013) |
| U014 | MDLX competing header interpretations, mesh and transform semantics | Agent | P12/P13/P14/P15 | [Details](#u014) |
| U015 | Inspection GPU raster/depth/edge agreement | Agent | P13/P14 inspection qualification | [Details](#u015) |
| U016 | Model indexed pixels, HD material routing and texture animation | Agent | P12/P13/P14/P15 | [Details](#u016) |
| U017 | Shared-parent raw/live executable-code relationship and function bounds | Agent | P02/P10 | [Details](#u017) |
| U018 | First-scene room geometry, collision response, spawn and actor integration | Agent | P12/P14/P16/P18/P21 | [Details](#u018) |
| U019 | Full skeletal animation evaluation and installed action/timing selection | Agent | P13/P15/P17/P18/P21 | [Details](#u019) |
| U020 | Sora parameter mapping, locomotion/jump/attack rules and reference access | Agent | P12/P17/P18/P19/P21 | [Details](#u020) |
| U021 | Test-room controller choices and scene handedness | Agent + user | P15/P16/P18/P19/P21 | [Details](#u021) |
| U022 | Interpolated-motion solver semantics | Agent | P15/P18/P21 | [Details](#u022) |

## What is known so far

Open a question for the evidence gathered and what is still needed.

<a id="u001"></a>
<details>
<summary><b>U001</b>: Exact baseline edition and independent build integrity; Steam verification history</summary>

- User reports never modded (2026-10-07); T043 matches all thirteen selected files against cached SHA1/size and fresh SHA256; both cache signatures are empty, so independent vendor authenticity, verification history and installed edition qualification remain open

</details>

<a id="u005"></a>
<details>
<summary><b>U005</b>: Complete KH2/shared source closure and edition-qualified supported profile</summary>

- T043 observes three source-root loaded module files in the KH2 child/collection parent, two outside the thirteen-file candidate; their live bytes match all cache candidates, with memory identity/full dependencies unqualified. T044 independently matches all finite static headers/536 imports/1299 exports and two shared-DLL edges/15 entries.
- T045 adds observed-shared export admission; parent raw-body decoding FAILs, and all eight source/process-bound live prefixes differ from the file while two observations agree. T046/T047 qualify bounded exception metadata, current range reads and separate memory-engine admission with 139 independently matched snapshot instructions.
- T048 independently matches 19 byte-derived reads, twelve repeated spans/81 bytes (76 unique) and three current named import/export address bindings. T049 independently matches one instruction-bound private-root/image-slot chain across twelve byte views, reaching executable memory mapped as steamclient64.dll.
- T050 independently matches all 91,057 destination exception records and complete repeated tables; no record covers the target, and whole-header equality FAILs with differences confined to the observed ImageBase field. Cause/full loaded identity, other chains, target code/bounds, object/ABI/interface behavior and dynamic closure remain unknown

</details>

<a id="u006"></a>
<details>
<summary><b>U006</b>: Controlled reference settings/input/capture scenario</summary>

- Fresh Steam-launched title/credits observed and four save/config files backed up (T002/T043). T043 retains input bounds but mouse/Escape did not produce settings; physical settings requested. A collection system file changes during startup; KH2 save/config copies remain intact, with no agent restore/overwrite.
- T044 observes title logo without settings and sends no inputs; current file hashes agree with the postlaunch snapshot and all prelaunch copies remain intact. Clocks, tolerances and user devices remain unqualified

</details>

<a id="u012"></a>
<details>
<summary><b>U012</b>: HD font/text/icon layout and root internal-image dependency</summary>

- T027 resolves the root type-24 lead as IMGD; T028 independently matches its explicit indexed-8 linear CPU profile over 32768 pixels/256 palette entries. Its HD dimensions are twice each axis; general scale/UV/advance rules and installed rendering remain unknown. Other original pixel/swizzle routes and font layout remain open; original cell coordinates do not qualify HD routing

</details>

<a id="u013"></a>
<details>
<summary><b>U013</b>: BC3 numerical reconstruction and packed HD glyph channels</summary>

- T025 integrates an explicit normalized CPU profile: actual-library output matches both boundary oracles on 2195456 generated pixels and fresh WIC on all four DDSs / 1867776 pixels. Legacy image-rs evidence still disagrees at 826282 source pixels. T026 matches 114 projected views / 81469440 visible pixels; T027 independently matches distributions/bit counts over all 14974976 selected image pixels.
- Overlap or low channel variation does not identify banks or meaning. Resolve installed rounding/filtering/shader channels and glyph presentation; no tolerance or runtime equivalence accepted

</details>

<a id="u014"></a>
<details>
<summary><b>U014</b>: MDLX competing header interpretations, mesh and transform semantics</summary>

- T029 independently matches three actual models/five linked blocks/235 bones/nine groups/2820 raw float words. Pinned legacy and modern readers disagree on model type labels and bone header fields; both byte views remain preserved. Shadow blocks can declare bones without a bone-table pointer. T030 matches 105 packet memories and 82 raw type-1 data views; 23 type-2 layouts remain outside geometry.
- T031 executes unchanged public association/preprocessing methods and matches 82 first-submodel parts/5427 bindings/4106 triangles and UV bits, including 89 cross-part triangle-corner references. T032 executes both public bind methods on independent inputs: all 235 matrices and 5415/5427 positions differ numerically, maximum position-component delta 0.000244140625 source units; no tolerance or installed route selected.
- T033 implements explicit Rust inspection profiles matching both public routes over 40082 float words without tolerance. Exact local .NET patch source was unavailable; finite comparisons use actual local execution. T034 renders actual geometry with independently matched Mesh attributes in 24 states; diagnostic unlit colors and fit remain inspection presentation only. Full model reader execution, installed bind/skin transforms, motion events and rendering remain unknown

</details>

<a id="u015"></a>
<details>
<summary><b>U015</b>: Inspection GPU raster/depth/edge agreement</summary>

- T034 matches all finite mesh inputs and WIC/readback hashes, but its owned complete-frame raster candidate differs at 2851 of 19440000 pixels, including nine coverage differences. Ten states are exact; fourteen remain non-exact. Preserve all boundaries/background, resolve float rasterization/depth/coplanar/draw ordering without accepting a tolerance; T040 retains all twenty-four prior view fields exactly but complete captures differ at seventy-four pixels in one state; its current owned raster remains FAIL at 2777 pixels with nine coverage differences.
- Textured native readback identity passes across ninety-six states, while textured screen/material comparison is NOT RUN. A second identical-binary/source/default tour preserves all logged inputs but changes 586 pixels in state 20, with no coverage change; repeat owned raster remains FAIL at 2365 pixels including nine coverage differences.
- T041 direct-drawing control produces two exact complete 24-state repeats/19440000 pixels, but its owned raster still FAILs at 2756 pixels including nine coverage differences. Pinned atomic indirect-command allocation is a hypothesis, not a verified observed-pixel cause; default/general repeat stability, draw ordering and installed rendering remain separately unqualified

</details>

<a id="u016"></a>
<details>
<summary><b>U016</b>: Model indexed pixels, HD material routing and texture animation</summary>

- T035 independently matches three original type-7 layouts, six environments, nine transfer records, 1536 CLUT indices/colors and ten footer spans. All six image views are indexed-8/upload-PSM-zero; stored spans total 303104 bytes. T036 independently matches the explicit public indexed CPU route over six images/303104 pixels/1212416 RGBA bytes, and 16 authored cases over 565382 packed bytes; all six private previews were inspected.
- Other inputs remain unqualified. T037 independently matches nine public RAW offset candidates, three bounded TEXA headers/spans totaling 142336 sprite bytes, 82 environment associations and 12318 global UV corners (89 crossing parts). Eight replacements match exactly; one additional high-bit offset remains unmatched and unmasked.
- The bounded footer profile intentionally excludes picture-data signature false positives. Legacy signed16/4096 and Kkdf2 truncated UV expressions differ on 6023 of 6037 independent strip records, with no installed route/tolerance selected. T038 qualifies those six BGRA8 DDS images/4440064 pixels with complete independent public scanline comparisons and six authored cases/70667 pixels; all six private previews were inspected.
- WIC rejects uncompressed DDS and is not counted as a pass. T039 qualifies that BC3 replacement at all eleven levels/1398101 pixels and two other single-level BC3 model images/1572864 pixels; complete source spans/pixels agree independently, with prior BGRA/geometry/routing fields preserved. T040 renders ninety-six states with independent exact finite position/UV/pixel/upload-input comparisons: fifteen images/twenty-five retained levels/7714133 pixels, 24636 independent UV corners, 298680 Mesh corners and 1908 upload bindings; eighty-four unresolved HD bindings stay visibly marked without fallback.
- Six representative captures were inspected. Source images/complete chains remain retained; fixed mip-zero nearest/clamp SRGB opaque diagnostic settings do not select installed sampling. Textured screen/material comparison and physical T/U controls remain NOT RUN. Installed mip selection/filtering remains unknown.
- No meaning is inferred for its coexisting high offset bit. T042 independently matches three TEXA headers, 166 signed slot words, 63 frame groups and 229 frame visits against the unchanged public constructor/getters, with six authored cases covering all control nibbles and signed extremes. These are bounded reader graphs; fixed eight-byte records, Jump/Stop traversal and unknown values do not qualify playback.
- Installed slot/event selection, timing, sprite/palette presentation and skeletal motion remain unqualified; no mapping is inferred from counts. Indexed-4/direct-upload, UVSC, high-field and disabled branches have authored controls only. Resolve pixels, geometry UV/environment association, alpha/filter/addressing and motion-driven texture events before claiming textured fidelity

</details>

<a id="u017"></a>
<details>
<summary><b>U017</b>: Shared-parent raw/live executable-code relationship and function bounds</summary>

- T045 compares eight executable export prefixes, all differing from raw files while two observations agree. T046 independently matches all 68 declared exception triples; two complete live tables equal the file, and seven declared export ranges/545 code bytes repeat exactly, differ from raw files and retain all seven prior prefixes.
- One export has no declared range and remains unbounded. Reads are source/process-bound and non-atomic, with no target modification. T047 qualifies isolated memory-engine admission with current source/process/byte checks and matches all seven complete listings/139 instructions/545 bytes independently.
- T048 adds twelve stable live slot spans, three named destination address bindings, four private-allocation candidates and two retained query-error candidates. T049 follows one instruction-bound chain with exact repeated bytes/regions and an independently matched executable-image destination in steamclient64.dll; destination code is unread.
- T050 independently matches complete repeated destination exception tables/91,057 records with no containing range; whole-header equality FAILs, while only the observed ImageBase field differs. Parent static decode remains FAIL; transformation cause, full loaded identity, complete logical functions, other chains, object/destination code/ABI, interface semantics and active callers remain unqualified

</details>

<a id="u018"></a>
<details>
<summary><b>U018</b>: First-scene room geometry, collision response, spawn and actor integration</summary>

- T051 independently matches one actual room candidate's complete COCT raw records: 33 nodes, 21 meshes, 30 polygons, 100 vertices, 27 planes, 13 boxes, 3 attributes and 57 explicit display triangles. T052 independently compares two visual map models/58525 vertices/34299 triangles and visibly renders original textures with a static character.
- Initial framing/occlusion failures are retained; close inspection placement/materials are explicit. Installed spawn/coordinate/flag/response semantics, material/culling/HD fidelity, skeletal props, character animation and measured movement/camera remain required; no playable KH2 scene yet

</details>

<a id="u019"></a>
<details>
<summary><b>U019</b>: Full skeletal animation evaluation and installed action/timing selection</summary>

- T053 independently matches complete reported raw fields from four interpolated motions and 24 basic public FK/skin samples, with one two-byte key alignment tail retained. Raw IK/helper/inverse/constraint/limiter/expression/root structures survive but the basic consumer does not evaluate them. Public clamping/Hermite behavior remains an explicit inspection profile.
- Eight grounded native captures visibly change pose; IK/root/weapon evaluation and reference pose/foot-placement comparison remain incomplete. Installed bone arithmetic, action/slot selection, scale, full IK/inverse/constraints/expressions/root/trigger behavior and animation clocks remain unqualified; no unrelated captured RAM is imported

</details>

<a id="u020"></a>
<details>
<summary><b>U020</b>: Sora parameter mapping, locomotion/jump/attack rules and reference access</summary>

- T054 independently matches 70 PRTY offsets, 34 distinct records and 442 raw words. One zero offset overlaps the header; public field/CharacterMap labels do not establish active actor selection, units or equations. Selected horizontal polygon height improves inspection placement without establishing spawn/collision response.
- KH2 title showed Load disabled; user confirms no existing Sora save. No Sora gameplay measurements or authoritative walking/jump/attack behavior yet

</details>

<a id="u021"></a>
<details>
<summary><b>U021</b>: Test-room controller choices and scene handedness</summary>

- T056 runs a playable room with data-backed speeds/jump/turn/fall cap/combo motions/windows/weapon joint. Gravity 0.8, step 24, walk threshold 0.6, body 30x140, combo ID order, 6-tick blend, PTYA Jump as lift height, objentry weapon-entry joint as the hand, and the X-mirrored presentation are choices or inferences.
- Root motion, IK, hit detection, enemies, effects and measured timing are absent. Requires a reference (Sora save) to compare speeds, airtime and combo cadence

</details>

<a id="u022"></a>
<details>
<summary><b>U022</b>: Interpolated-motion solver semantics</summary>

- T057 evaluates IK helpers, joint order, position/orientation/direction/limit constraints, two-joint IK and expressions from the motion data. Aim axis (+X), bend axis/sign, constraint order, activation default, expression list/condition semantics, Hermite tangent scaling and limiter damping are inferred and only visually checked against a user reference image; path/up-vector/two-point/scale/camera/int constraint types, scale channels and root rotation are not applied

</details>

## Updates

Newest first. Each links to its task record.

<details>
<summary><b>T170: Lock-on camera and Scan gauge</b> (2026-10-16)</summary>

T170 (2026-10-16): the lock-on camera (mode 2) and the Scan target gauge are translated from the executable's routines. The lock-on reticle sprite, the camera anchor keyed by the target record group, camera collision internals and installed side-by-side captures remain open. See [T170](tasks/T170-lock-camera-and-scan-gauge.md).

</details>

<details>
<summary><b>T125: Enemy AI and shared combat</b> (2026-10-14)</summary>

T125 (2026-10-14): ordinary Shadow/Dusk/Soldier AI and shared Sora combat now execute in the generated development arena. Stable lock-on and equipped Scan are implemented against fresh native holder/HP consumer evidence in the debug host. Every other required enemy, encounter, unsupported action service and controlled installed comparison remains open; this does not complete the enemy roster. See [T125](tasks/T125-enemy-ai-and-combat.md).

</details>

<details>
<summary><b>T124: Enemy action arguments and scheduler</b> (2026-10-14)</summary>

T124 (2026-10-14 action continuation) exposes additional named attack-animation candidates and corrects the Shadow action queue's capacity from sixteen to fifteen pending entries. Native stack/trap and bounded scheduler evidence is qualified for inspection; complete logical functions, actor context, motion-end/range flag producers, clock/PC adjustments, task children, effects/hits and full enemy behavior remain unqualified.

The finite catalog still retains 2,272 actions with dynamic requests. Installed comparisons remain NOT RUN. See [T124](tasks/T124-enemy-action-arguments-and-scheduler.md).

</details>

<details>
<summary><b>T123: Motion and model boundaries</b> (2026-10-14)</summary>

T123 (2026-10-14 continuation) resolves T122's fifteen raw endpoint failures and one model link boundary: 295/304 primary models and all 7,338 finite motion samples now load. Nine archives lack model entries; nineteen material profiles, linked presentation, species/encounter closure and full enemy behavior remain unqualified.

These results qualify inspection only; installed comparisons remain NOT RUN. See [T123](tasks/T123-enemy-motion-and-model-boundaries.md). The T122 paragraph below retains its historical audit result.

</details>

<details>
<summary><b>T122: Enemy summons and the larger arena</b> (2026-10-14)</summary>

T122 (2026-10-14): the expanded development arena and source-bound enemy summon/animation browser pass local build/tests and a three-actor renderer tour. Ten candidate models, fifteen raw motion timeline mappings, eighteen material profiles and 211 species classifications remain failed or unqualified.

Every discovered typed enemy and journal enemy remains a candidate, including unresolved variants and failed decodes. Named callback motion candidates preserve conditional/dynamic requests and native logical-to-variant mapping; they do not execute AI, select the native context, or establish a complete reachable roster.

Complete spawn/idle/attack behavior, linked models, effects, combat identities and paired reference comparisons remain required. See [T122](tasks/T122-enemy-summons-and-large-arena.md).

</details>

<details>
<summary><b>T121: Equipable growth abilities and combos</b> (2026-10-13)</summary>

T121 (2026-10-13): the source-derived development inventory and actual equip-menu tour resolve missing normal-Sora growth availability. All five families equip and High Jump activates in the rebuilt launcher. Campaign acquisition, remaining ability consumers and paired installed-game timing/pose/combo comparisons remain open; development AP/grants do not establish campaign equivalence. See [T121](tasks/T121-equipable-growth-and-combos.md).

</details>

<details>
<summary><b>T120: Abilities, growth and combo audit</b> (2026-10-13)</summary>

T120 (2026-10-13): ability/growth/combo construction and selected native branches have fresh static evidence, with equipment, slot persistence, boost arithmetic and Square routing corrections. Complete 1:1 remains open: controlled reference scenarios, animation-window/timing/pose/root comparisons, special-context growth, equipment/save population, Hyper Healing/Combination Boost consumers, summons and complete progression.

See [the evidence report](research/abilities-growth-combos.md). Historical T090/T108 private research directories were absent; T120 uses newly retained evidence. REA's Windows Ghidra provider rejects this mixed CLR/native target; its canonical managed inspection succeeded and native research used the existing direct read-only Ghidra route.

</details>
