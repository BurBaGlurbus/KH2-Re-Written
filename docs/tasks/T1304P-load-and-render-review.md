# T1304P — Faster loads, simpler Rust and sharper graphics

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

**Owner** Codex, 2026-12-14. **Gate** P30 engineering review with P06/P08, P14/P16 and P25/P26 constraints. No acceptance or coverage change.

**Prerequisites** [Fidelity contract](../fidelity-contract.md), [milestones](../milestones.md), [unknowns](../unknowns.md), [folder guide](../folder-guide.md), [performance history](../perf/results.md), T311, T357, T431, T650, T1066, T1083, T1290, T1300 and T1301. T1302 and T1303 arrived during the review. The P suffix identifies the separate performance report.

**Build and source identity** Working tree based on `ad8bd66bcc28`, with concurrent changes including application, data and mod code. Rust 1.99.0, Windows MSVC, Bevy 0.19.1, wgpu 29.0.4. Documentation review of the KH2 Final Mix Steam project. No selected install, game session, private assets, new gameplay captures or user saves used. Prior observations stay attributed to their original task records.

## Steps and evidence

1. Traced part preparation, source checks, first field, doors, prefetch, sound and camera composition. The [review](../perf/load_and_render_review.md) links the files, functions, historical timings, design choices, proposed code, caller dependencies and comparison plan. The ignored local reading copy is `.local/performance-review/load-and-render-review.html`.
2. Exercised the existing queue planner in isolation. In `source/main/src/area/read_ahead.rs` the cache definitions from `enum Slot` through `key` and the body of `want` up to thread launch were compiled with stub source and payload types. Recorded each nonempty queue instead of starting a worker. Two identical plans for A and B before any claim left generation 2 with two queued slots and zero eligible readers. The generation guard at the start of each iteration of `read` rejects the old queue. See review section 7. Actual field frequency is unknown.
3. Compiled the candidate reverse search and the checkout's `Library::find_all` with generated indexes and stub name hashes. Six-package masks 0 through 63, three names per mask including a mod fallback and duplicate ordinals. See section 9. Compared the current `Picture::bled` loop and the proposed mask reuse, chunk and division changes on synthetic buffers. See section 10.
4. Checked the graphics notes against the locked local crate sources listed at the end of the review. Type-checked `can_render_four` using `rustc --edition 2024 --emit metadata` and the workspace's wgpu 29.0.4 metadata. Ran the [standalone Rust tests](../perf/load_examples.rs) with the commands in section 15. These are illustrative policies, outside the Cargo workspace. Only the named synthetic source file was added to the Git allowlist.
5. Kept the code under review, project settings and the progress ledger unchanged. No proposed optimization was applied to the runtime.

## Checks

| Check | Outcome |
|---|---|
| Synthetic regression of the existing queue | FAIL for retained queued work under a repeated plan, reproduced in isolation |
| `rustfmt --edition 2024 --check docs/perf/load_examples.rs` and standalone `rustc --test -D warnings` | PASS, eight tests including generated mip-chain equivalence |
| Reverse lookup and image loop comparisons | PASS, 192 and 72 synthetic cases respectively |
| wgpu capability helper and lens sample loop | PASS at type-check level with wgpu 29.0.4. Naga 29.0.4 parsed and validated the WGSL with a synthetic depth predicate and fragment entry point. Actual device and render-pass checks NOT RUN |
| Markdown and HTML checks | PASS for local links and anchors, 15 sections, 18 tables and 32 listings in the reading copy, plus the attachment table arithmetic. The separate calculator passed all 24 resolution and scale combinations and state restoration in a simulated DOM |
| `tools/New-TaskIndex.ps1` | FAIL on the pre-existing heading in `T1074-mod-meshes.md`. The generator stopped before writing. The review is linked directly from [the documentation index](../README.md) |
| `cargo fmt --all --check` | FAIL in existing `source/main/src/mods.rs` formatting |
| `cargo clippy --all-targets --locked -- -D warnings` | FAIL in existing `source/data/src/worlds.rs` around lines 308 and 342, constant chunk size and manual checked division |
| `cargo test --locked` | PASS. Incremental hard-link fallback and unused-variable warnings were observed |
| `cargo build --locked` | PASS with incremental-cache hard-link fallback warnings |
| `cargo run -p main --locked -- --frames 180` with a unique `--log` | PASS. Sample loaded and clean exit at frame 180. Private log under the local app data directory at `KH2FinalRewrite/logs/T1302-smoke-e4e4108c42a543229cddbffb19c581d8.log`, named before the concurrent T1302 task was visible |
| Controlled installed/rewrite timings, GPU captures, memory and audio comparisons | NOT RUN |

## Uncertainty

The checkout changed during inspection. Counts and line hints are snapshots. Earlier timings do not establish performance today. The synthetic queue does not exercise mutexes, real worker cancellation, or integration. No new speed, pixel fidelity, hardware support or gameplay claims follow.

## Verdict

PASS for the engineering review and its eight standalone examples. The repeated queue plan exposes a failure in the existing logic. No performance or gameplay gate advances.

## Next

Instrument the complete request-to-control timeline and port the queued-plan case to a deterministic regression test in the real loader before changing the default preparation policy.
