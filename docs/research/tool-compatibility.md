<h1 align="center">P05 pinned tool and architecture audit</h1>

<p align="center">
  <b>The outside projects that were audited, at which commit, and what was taken from each.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="package-inspection.md">Packages</a> ·
  <a href="image-inspection.md">Images</a> ·
  <a href="model-inspection.md">Models</a> ·
  <a href="managed-inspection.md">Managed code</a> ·
  <a href="native-inspection.md">Native code</a> ·
  <a href="../../tools/README.md">Tools</a>
</p>

For the nine additional repositories requested on 2026-10-07, see [prerequisite checks](tool-prerequisites.md) and T009. Mixed native/CLR evidence prevents routing the Steam executable as a native-only target. T008's font oracle validates finite pixels/spacing bytes, not glyph or runtime behavior. No additional engine or MCP integration is claimed installed.

Static audit performed 2026-10-03. Private checkouts: `%USERPROFILE%/KH2FinalRewrite-private/research/`. Only the attributed public OpenKH package transform is adapted into the inspection library (T005); no complete research application is linked. Upstream claims are leads until independently measured.

## Projects

| Project / commit | Inspected operation | License / dependencies | Evidence and gap | Decision |
|---|---|---|---|---|
| OpenKH `7a3b945c538d32c6a285128c98aefba093f52ceb` | `Hed.cs`, `EgsHdAsset.cs`, `EgsEncryption.cs`, `Bar.cs`: index/table/storage layout and transform | Root Apache-2.0 with retained NOTICE; full Egs requires net8.0/Xe.BinaryMapper/resources | Six HEDs, 47 plain originals/34 BAR tables checked independently; 23 original storage samples and 8 replacement samples match pinned transform + .NET deflate (T005); names/dependencies/full extraction remain unknown | Adapt bounded storage decoder with attribution; no full extractor/writer integration |
| Skate 3 Rust Engine `7ae67f269c024ed0b1aa945701e04fa5bf419848` | `skate-game/src/replay.rs`: rolling presentation snapshots, explicit playhead, does not rewind live state; workspace isolates core/data/game | No top-level project LICENSE or workspace license found; vendored components have their own licenses; pins Bevy 0.18.1 with local patches | Actual code read; no KH2 format support or gameplay parity implied; user roadmap notes preceding reverse engineering | Learn presentation/simulation separation; do not copy source until project-wide permission/license resolved; do not adopt patched engine |
| iw4L `d352dbdfd8778f12b5f93908bb5ccbc55561acca` | `docs/SIM-STEP.md`, simulation carrier/replay commands: shared explicit input/time/snapshot path, launch identity bound artifacts | Root Apache-2.0 and NOTICE; embedded fonts have separate terms; dependencies and formats differ | README explicitly states incomplete gameplay/desyncs; inspected simulation/replay boundaries, not executed against KH2 | Learn identity-bound replay and state ownership; no code/font reuse |
| Bevy `0.19.1` | Minimal native window, synthetic image, keyboard/gamepad API | MIT OR Apache-2.0; registry MSRV 1.95 | Built with Rust 1.99; native smoke passed on local GPU; actual KH2 render path NOT RUN | Pin exact published stable crate; minimal features for foundation |

## Verdict

P05 gate verdict remains INCOMPLETE: full source/extraction closure and exact installed edition are missing. T005 validates finite transformed storage samples using the public OpenKH format transform; Steam/platform checks are not altered. T007 additionally compares 19 message/font originals, all 59 BAR records and 16,765 encoded messages against independent scalars and pinned Msg.Read.

Original/HD/message bytes stay in bounded memory; only private metadata/fingerprints are persisted. OpenKH's filename dictionary is not treated as engine truth; candidate matches do not eliminate semantic unknowns. flate2 1.1.10's cached source/API and MIT OR Apache-2.0 metadata were inspected; [upstream license](https://github.com/rust-lang/flate2-rs/blob/main/LICENSE-MIT) is a primary reference, with release license-text audit still pending.
