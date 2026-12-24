<h1 align="center">Roadmap status and work queue</h1>

<p align="center">
  <b>Every gate on the road to a finished game, what has been shown so far, and what comes next.</b>
</p>

<p align="center">
  <a href="../README.md">README</a> ·
  <a href="README.md">Documentation</a> ·
  <a href="folder-guide.md">Folder guide</a> ·
  <a href="CURRENT-STATE.md">Current state</a> ·
  <b>Roadmap</b> ·
  <a href="controls.md">Controls</a> ·
  <a href="mods.md">Mods</a>
</p>

Updated 2026-10-08. The [user-supplied roadmap](https://docs.google.com/document/d/1lewKD-h2ZVOOES1qugUgj82QVMybWwb8sqK3ed-4wPI/edit?tab=t.0) is the acceptance authority. Core scope is confirmed: KH2FM only, installed Steam source. No final gate is represented as passed where user review, reference evidence or dependencies are missing. Source inspection/build/records below are the expressly allowed fallback while P00 is draft.

## Gates

| Gate | Objective | Status |
|---|---|---|
| P00 | Scope and fidelity contract | Draft authored; core scope confirmed; user reports never modded; display/controller/tolerances, vendor-save and voice decisions pending |
| P01 | Installed-source and release boundary | Policy authored; candidate scanner source/output isolation tested; launch/cache/release enforcement pending |
| P02 | Installed edition/build identity | [Details](#p02) |
| P03 | Windows/Rust/Bevy environment | Build/image/window/timed exit and interactive Escape passed; Steam reference title observed (T002/T043); T043 recovers a normally launched live KH2FM window; injected settings inputs remain unverified; controller/settings/second environment pending |
| P04 | Durable repository/evidence | Instructions/records/CI/provenance authored; external bundle restored, clean checkout built/tested and synthetic smoke passed (T001R); user review/visibility/second environment pending |
| P05 | Pinned tool/license audit | Six HEDs/47 plain originals/34 BAR tables checked (T003); 23 original storage + 8 HD samples match independent reference (T005); full closure/license audit gaps remain |
| P06 | Native folder picker and source validation | Not started; supported edition/file profile P02 must be qualified; do not enable play on filename evidence |
| P07 | Packages/archives/dependencies | [Details](#p07) |
| P08 | Read-only importer/source-bound cache | Not started; P06/P07 qualified input required |
| P09 | Reference capture/replay harness | Exploratory private credits/title screenshots and hashed save/config copies (T002/T043); T043 retains fresh source-bound reference/action evidence and prelaunch originals; physical settings/control, measured input/time/replay harness pending |
| P10 | Installed executable/runtime research | [Details](#p10) |
| P11 | Authoritative simulation boundary | Not started; measured time/input/state contract required |
| P12 | Traceable decoded representation | [Details](#p12) |
| P13 | Asset/animation inspection app | [Details](#p13) |
| P14 | PC rendering/presentation | T052 displays original indexed room textures and a static character together in a native scene; inspection placement/materials are explicit, and installed rendering/culling/HD/reference alignment remain unqualified |
| P15 | Animation/motion events | [Details](#p15) |
| P16 | Rooms/collision/streaming/actors | [Details](#p16) |
| P17 | Input/time/RNG/determinism | Not started; actual clock/input/RNG evidence required |
| P18 | Movement/camera/player states | [Details](#p18) |
| P19 | Combat/enemies/reactions | Not started; observed state rules required |
| P20 | Scripts/native services | Not started; decoded scripts and traced services required |
| P21 | Complete playable slice | Not started; movement/fight/script/save dependencies must be demonstrated |
| P22 | Progression/party/inventory/systems | Not started; authoritative rules/data required |
| P23 | Native saves/safe vendor import | Not started; measured state/schema and import scope required |
| P24 | Story/cutscenes/transitions | Not started; script/event/audio/streaming evidence required |
| P25 | Menus/HUD/settings/EN/JA/fonts | [Details](#p25) |
| P26 | Audio/music/synchronization | Not started; decoded sources and measured scheduling required |
| P27 | Every world/encounter/mode | Not started; complete discovered denominator and implementation required |
| P28 | Campaign and both text options | Not started; full P27 route ledger and user play/review required |
| P29 | Steam changes/recovery | Not started; complete profile/cache/save implementations required |
| P30 | Performance/Windows reliability | Not started; full candidate and measured hardware matrix required |
| P31 | Windows package/release qualification | Not started; all required gates and separate user release decision required |

## Status of the longer gates

Open a gate for its full evidence and what it still depends on.

<a id="p02"></a>
<details>
<summary><b>P02</b>: Installed edition/build identity</summary>

- Repeated complete scans of 13 files / 16.4 GB agree through T043's fresh inspection/reference admissions and full preflight/final hash/size/timestamp checks; user reports never modded; T043 matches all thirteen live files against local depot-cache SHA1/size plus fresh SHA256, with empty signatures and no vendor authenticity proof;
- three source-root runtime module files agree with cached metadata, two outside the thirteen-file candidate; T044 independently matches three static PE tables (536 imports/1299 exports), including two shared-DLL edges/15 entries, without qualifying active calls or dynamic closure; T045 source-bound read-only parent observations find eight stable live prefixes wholly different from the raw file, with the transformation cause/full loaded image unqualified; edition/integrity/shared/language closure unqualified

</details>

<a id="p07"></a>
<details>
<summary><b>P07</b>: Packages/archives/dependencies</summary>

- 46,076 headers/candidate names; 190 unique originals/35 HD samples after T029's three independently matched model originals/nine replacements; 171 BAR tables/417 records parsed, 161 tables/302 records independently compared; unsampled/semantic/shared/language closure pending

</details>

<a id="p10"></a>
<details>
<summary><b>P10</b>: Installed executable/runtime research</summary>

- Mixed-PE audit (T009); 597 declarations / 439 source-mapped CIL bodies (T010); native engine/getters (T011), bounded MCP/project qualification (T012), PE/CLR entry/profile (T013), startup branches (T014), static-slot application entry candidate (T015), initializer/getter structural linkage (T016);
- cumulative ten listings / 609 independent instructions; T044 independently matches finite headers/imports/exports for three observed module files; T045 qualifies narrow observed-shared-module export admission and a two-instruction initialization thunk, while parent static decoding FAILs and eight live prefixes differ from raw bytes;
- T046 independently matches 68 exception triples and two complete live tables; seven declared export ranges/545 code bytes repeat exactly while differing from raw files; T047 qualifies separate source/process-bound raw-range admission and independently matches seven complete live listings/139 instructions/545 bytes;
- T048 independently matches 19 RIP reads and twelve repeated live spans/81 bytes (76 unique), with three named import/export address bindings; T049 independently matches one instruction-bound indirect chain across twelve byte views, reaching executable memory in steamclient64.dll without reading destination code;
- T050 independently matches 91,057 destination exception records and complete repeated tables, finding no containing record; live headers differ only within the observed ImageBase field and whole-header equality remains FAIL; complete logical functions, other chains, object/ABI/interface behavior and dynamic closure remain unqualified; nested initialization/language meanings, live destinations, active callers and controlled runtime observations pending

</details>

<a id="p12"></a>
<details>
<summary><b>P12</b>: Traceable decoded representation</summary>

- Bounded readers; 81,272 records / 4,231,983 tokens (T017), explicit International profile / 4,092,396 scalars with 51 unknown slots (T018), font planes/cells (T008/T020), public byte-exact re-encoding (T021); 15 PNGs / 13,107,200 pixels match native decoding, default DDS comparisons FAIL (T023);
- explicit normalized BC3 profile matches both boundary oracles and fresh WIC for all 19 selected images (T025), legacy FAIL preserved; T027/T028 match root IMGD structure/linear CPU pixels; T029 independently matches five model blocks/235 raw bone records/nine group headers, retaining conflicting interpretations;
- T030 matches 105 DMA/VIF packets and 82 raw type-1 VU views, retaining 23 type-2 layouts outside geometry; T031 matches 82 first-submodel parts/5427 bindings/4106 triangles and UV bits; T032 observes competing bind routes differing at all 235 matrices/5415 positions, with no installed route/tolerance selected;
- T033 explicit Rust inspection routes match all 40082 finite float words across both profiles; T035 independently matches three model-texture layouts/six environments/nine transfers/1536 CLUT entries/ten footer spans; T036 independently matches six indexed textures/303104 pixels with complete index/palette/RGBA comparisons;
- T037 matches nine public offset candidates/three bounded TEXA spans and 12318 global UV corners, retaining one unmatched high-bit replacement offset and competing UV expressions; T038 matches six BGRA8 DDSs/4440064 pixels against unchanged public scanline branches; T039 matches a complete eleven-level BC3 chain/1398101 pixels plus two single-level model BC3 images/1572864 pixels, preserving prior pixels/fields; T042 matches three TEXA headers/166 slots/63 groups/229 visited frame records against the unchanged public constructor/getters; installed HD/animation routing and bind/skin transforms, command conflict, other formats and full corpus pending

</details>

<a id="p13"></a>
<details>
<summary><b>P13</b>: Asset/animation inspection app</summary>

- Started: T026 source-bound texture/channel viewer displays 19 actual images in 114 states; 81,469,440 visible pixels independently match. T028 privately inspects an independently matched original IMGD preview; T029/T030/T031/T033 supply qualified finite model structures, packets, topology and explicit CPU pose prerequisites.
- T034 adds actual source-bound native mesh viewing: 24 states, exact independent mesh attributes; full-frame raster candidate FAIL at 2851 pixels including nine coverage differences. T035 supplies original texture-layout/CLUT prerequisites; T036 decodes six original indexed textures with independent complete-byte comparisons and six private inspected previews;
- T037 supplies finite base/TEXA candidates and UV/environment associations, with eight exact replacement matches and one unmatched record; T038 qualifies all six BGRA8 replacement buffers and inspects their private previews; T039 qualifies all eleven mip levels/1398101 pixels and the two other single-level BC3 images, completing finite pixel prerequisites for these nine replacements; T040 renders ninety-six explicit textured states with exact independent position/UV/pixel/upload inputs; fifteen images/twenty-five levels/7714133 retained pixels qualify finitely.
- Native capture/readback identities agree; textured screen/material verdict remains NOT RUN. Omitted-opt-in view fields match; seventy-four pixels differ from T034 in one state, current untextured owned raster remains FAIL at 2777 pixels including nine coverage differences. A repeat with identical binary/source/view fields changes 586 pixels in another state, preserving nine raster coverage differences; capture stability remains open.
- T041 direct-drawing inspection repeats exactly over 24 complete states/19440000 pixels; both owned raster comparisons remain FAIL at 2756 pixels including nine coverage differences. Its 96-state textured input/readback route also passes finitely; textured repeat/installed screen remains NOT RUN. T042 adds independently matched finite TEXA slot/frame graphs without selecting playback.
- HD/animated runtime routing remains unqualified. Tall native atlases cropped; physical controls/fit/zoom and animation viewing pending

</details>

<a id="p15"></a>
<details>
<summary><b>P15</b>: Animation/motion events</summary>

- T053 independently matches four interpolated skeletal motions' complete reported raw fields and 24 basic public FK/skin samples over 377784 float words; retained legacy bind remains exact over 15741 words. Eight grounded native preview captures visibly change pose; IK/root/weapon evaluation and reference pose/foot-placement comparison remain incomplete.
- Full IK/inverse/constraint/expression/root/trigger behavior, installed action selection and measured timing remain unqualified. T042's TEXA graphs remain reader evidence only. T057 adds a data-driven evaluator for IK helpers, constraints, two-joint IK chains, expressions and root curves (solver rules inferred, visually checked against a user reference); installed equivalence NOT RUN

</details>

<a id="p16"></a>
<details>
<summary><b>P16</b>: Rooms/collision/streaming/actors</summary>

- T051 adds a Rust COCT v1 reader and explicit polygon display topology for one source-bound room candidate: 33 nodes, 21 meshes, 30 polygons, 100 vertices and 57 triangles independently compared; T052 independently compares two visual map blocks/1817 chunks/2133 VU stops/58525 vertices/34299 triangles and displays a source-bound textured room with a static character; animation, installed rendering/culling, collision response, actual spawn/streaming and authoritative actor integration remain required

</details>

<a id="p18"></a>
<details>
<summary><b>P18</b>: Movement/camera/player states</summary>

- T054 matches installed PRTY records. T056 adds a playable test-room controller (`player`) driven by Sora's PRTY walk/run/jump/turn, SSTM fall max, PTYA combo motions and ANB combo/blend triggers, with explicit gravity/step/body/blend choices; scripted autoplay verifies walk/run/jump/land/ground and air combos in a source-bound room. Interactive playtest and any measured reference comparison remain NOT RUN; the gate does not pass

</details>

<a id="p25"></a>
<details>
<summary><b>P25</b>: Menus/HUD/settings/EN/JA/fonts</summary>

- 30 font planes and 18 spacing tables checked (T008); 18 pairs/6,772 cells matched (T020); all 19 font replacements storage-verified (T022), 15 PNGs pixel-exact (T023); explicit normalized BC3 profile matches fresh WIC on all four DDSs (T025), default retains historical FAIL; installed packed channels/rounding, HD UV/advances, full languages and paired behavior pending

</details>

## Next tasks

Prioritize a real first playable KH2 scene following the user's concern about research time without gameplay. T051 supplies independently compared room collision records and polygon topology. T052 decodes and independently compares the selected room's visual geometry and displays the room and existing static character together.

T053 must decode/apply skeletal animation; measured movement/camera, collision response, input/time and a first encounter follow. Visible rendering discrepancies, installed comparison, spawn and culling remain open. Do not present an inspection viewer, guessed game rules or the smoke window as playable KH2.

Full campaign/optional content, both text options, source/language/shared closure and final acceptance remain required. Controlled reference settings/devices and P00 decisions remain pending; supported-source qualification is still required before gameplay admission.

Retain all prior discrepancies and unknowns in their task records and `unknowns.md`. T050 leaves external-client code bounds/behavior unqualified; revisit that branch only when needed for an observed gameplay/input discrepancy. Steam source stays read-only, fresh source validation is mandatory, and private research remains external.

## Earlier updates

Newest first. Each links to its task record.

<details>
<summary><b>T125: Enemy AI and shared combat</b> (2026-10-15)</summary>

2026-10-15 continuation: T125 adds ordinary Shadow/Dusk/Soldier source AI, shared multi-actor combat, stable lock-on and equipped Scan in the generated arena. Native motion/target/identity evidence and independent decision oracles support a passing three-actor combat/Scan/lock renderer tour and 556 passing test executions.

The local launcher is updated. Full roster/context, camera projection, installed comparisons and final gates remain open. See [T125](tasks/T125-enemy-ai-and-combat.md).

</details>

<details>
<summary><b>T124: Enemy action arguments and scheduler</b> (2026-10-14)</summary>

2026-10-14 action continuation: T124 recovers 407 additional literal source motion requests across the retained catalog, exposing dynamic-blend attack animations while preserving unknown helper/context requests. Fresh source reads, native stack/trap/scheduler research and an independent Dusk oracle support the change; the existing Shadow pending-action limit is corrected to fifteen.

All 520 test executions pass; the delivered launcher passes the four-actor render tour with Dusk source attack candidates visibly inspected. Full enemy AI and installed comparisons remain open. See [T124](tasks/T124-enemy-action-arguments-and-scheduler.md).

</details>

<details>
<summary><b>T123: Motion and model boundaries</b> (2026-10-14)</summary>

2026-10-14 continuation: T123 resolves the fifteen retained raw-motion endpoint failures and one model EOF-link failure. The finite source audit now retains 295/304 primary model loads and 7,338/7,338 sampled motion slots; nine archives have no model entry and nineteen material profiles remain unqualified.

All 516 test executions pass. These inspection checks do not advance full enemy AI or installed comparisons. See [T123](tasks/T123-enemy-motion-and-model-boundaries.md).

</details>

<details>
<summary><b>T122: Enemy summons and the larger arena</b> (2026-10-14)</summary>

2026-10-14 supplement: T122 delivers a larger generated development arena and source-derived enemy summon/animation inspection controls. The local release launcher passes the three-actor render tour; 513 tests pass. The finite corpus retains 294/304 primary model loads and 7,323/7,338 sampled motion slots, with every failure retained.

Full enemy AI, encounter activation, contextual animation selection and installed comparisons remain open; P15/P19/P21/P27 do not pass. See [T122](tasks/T122-enemy-summons-and-large-arena.md).

</details>

<details>
<summary><b>T121: Equipable growth abilities and combos</b> (2026-10-13)</summary>

2026-10-13 supplement: T121 replaces the incomplete development ability list with the source-derived Sora inventory, grants all five normal growth families and adds F3 growth-tier selection. The delivered local launcher passes an actual equip-menu/battle-state tour and High Jump activation; 488 workspace tests pass.

Magic combo continuation follows the traced unconditional dispatch rule. Paired reference timing, campaign acquisition and remaining ability consumers still block complete P18/P19/P22 acceptance. See [T121](tasks/T121-equipable-growth-and-combos.md).

</details>

<details>
<summary><b>T120: Abilities, growth and combo audit</b> (2026-10-13)</summary>

2026-10-13 supplement: T120 adds fresh REA mixed-CLR/native identity evidence and a separate read-only native ability/growth/combo audit. Rust now rebuilds equipment abilities, preserves member slots without the menu, and corrects boost bit gates/arithmetic, unsigned Defender and Square contact requirements.

See [T120](tasks/T120-abilities-growth-combo-audit.md) and [the rules/evidence report](research/abilities-growth-combos.md). P18/P19/P22 remain open: reference timing/gameplay comparisons and remaining ability/progression consumers are required. Earlier status rows below retain their original evidence boundaries.

</details>
