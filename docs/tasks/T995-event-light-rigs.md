# T995 — Cutscenes: the light rigs (0x4E) shade models that carry normals (#177)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T995 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T984 (event actors on the fog material) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-rest` off local main 2c1e7364 |

burba (2026-11-28): "continue". 0x4E was decoded and not played: 36 records, all in Port Royal's events.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\`:
- `cutsound-t980\out\find-8d8.txt`, `find-7f8.txt`, `find-128.txt`, `d70` (FUN_140188e60, FUN_1402d8420, FUN_1403b3200), `d71` (FUN_1401ac340, FUN_1402cec90), `dis-b3200.txt`;
- read again: `playable-room-20261008\shader-01\008_14058a980.asm` (and 015, 016, 021), `ghidra-kh2-a3\camp-30\` (FUN_1401af000), `ghidra-kh2-a1\out-03\` (FUN_1401cf5e0), `lighting-parity-20261124\g\d10` (FUN_1403cc3d0), `playable-room-20261008\tt-world-01\draw-01\draw-spec.md` 6.2.

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\rest-lit` (on), `rest-lit0` (`KH2RW_NO_LIGHT_RIGS=1`), `rest-lit-compare.jpg`, `rest-lit-sheet.jpg`.

## What the exe does

- **The record (FUN_1402d8520, per update FUN_1402d8420):** for each entry whose range holds the event frame, the actor's entity gets a per-actor work area (+0x7f8) and a pointer to the entry's 21 floats (+0x8d8). Nothing clears them after the range; an object is made with both 0.
- **The work area (FUN_140188e60 -> FUN_1401ac340, each draw submission, when both are set):** the object's matrix is inverted; each of the three positions (floats 0..8) goes through it, has y and z negated, w cleared, and is normalised; the three results fill three rows of four as columns (row i holds component i of each light). The three colours (floats 9..17) follow as rows with w 1, then the ambient colour (floats 18..20).
- **The draw (FUN_1401af000 -> FUN_1401cf5e0):** with a work area, the lit path (packet 0x323, part flag 0x4000). Without one, a model with flag 2 gets camera 1 x the model matrix for its environment mapping (packet 0x324), which is not lighting.
- **The lit vertex shaders (008, 015, 016, 021):** `I = max(LightMatrix x normal, 0)`, `C = ColorMatrix x I + its fourth row`, colour = `saturate(C x (vertex colour x ParamVector[1] + ParamVector[0]) x Ambient) x 1.992188`; 015 turns the normal by its bone first.
- **The normals (model packets):** a packet whose vertex offset is past its strips and colours has a count and an offset at +0x40; one four-word record per strip entry: a unit direction and, in the fourth word, four times a place in the packet's matrix list. 101 of the 1898 object models have such packets (`model_normals --all`): Port Royal's people (B_CA, H_CA, P_CA, N_CA), some objects of The World That Never Was, and a few others.

## Changes

- `data::model_geometry::CornerNormal`; `GeometryPart::normals`; `InspectionPart::corner_normals` (kept in step with the corners through `merge_by_texture`).
- `cutscene`: `Light` (the work area for an object's placement and a corner's colour), `light_rig` (the entry an object holds at a frame), `ActorRuntime::light_rigs`. A lit object's corners with normals get the colour as the mesh's vertex colour each frame, the normal turned by its bone's posed matrix. `KH2RW_NO_LIGHT_RIGS=1` draws everything unshaded.
- `data` example `model_normals` (counts only).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked`, `cargo check --workspace --locked` | PASS |
| `rest-lit` (ca01 102 to frame 420) against `rest-lit0` at frame 250 (`rest-lit-compare.jpg`) | PASS: Barbossa and his crew are shaded from one side and dark on the other; without the rigs they are flat and bright. Pete, whose model has no normals, is the same in both |
| The other 35 events | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] The PC back end's handling of packet 0x323 is not traced: the work area's first three rows are taken as the shader's LightMatrix and its last four as ColorMatrix, which is their layout and the shader's use.
- [I] The vertex colour and model colour of a lit draw are taken as neutral, so the corner's colour is the sum itself up to 1.992188. The floor's light tint (T769) is not applied to event actors, lit or not.
- [I] The fourth word of a normal as a place in the matrix list: read from H_CA010's packets (0, 4, 8 on three matrices; up to 24 on seven).
- The gate FUN_1402cfba0 on an entry's first frame (an event played at once) is not modelled.
- Not built: the environment mapping of flag-2 models without a rig (packet 0x324), in events and in rooms.

## Verdict

PASS at build and run level.

## Next

- 0x4D (field objects during an event): the map program's sets (chests, save points, the room's objects) stay drawn in the exe unless the record hides them; the event player has no spawner for them.
