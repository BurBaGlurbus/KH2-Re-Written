# T1064 — Code mods: sandboxed WebAssembly in a .kh2mod

Owner Claude, 2026-11-27, requested by burba: "this third way that we are doing is for
more experience modders to make extensive changes ... i want extensive documentation on
it and modders and point an ai to it and they can begin building mods. but the
requirement is that all mods made must be open source and NEVER paid for." Change the
same day: "dont make it so the mod wont load. just add it as a rule in documentation".

Gate: none (a rewrite addition; the original has no mods). No gameplay gate moves.
Prerequisites: the mods system (T729–T752). Build: local `main`, Rust 1.99.0, release.
Source: the selected Steam KH2FM install, validated at each game run; only read.
Scratch work (Skate 3 export, benchmarks, prepared Skate 3 data) in
`C:\kh2-codemods-scratch\`, outside the checkout and OneDrive; the owner's Skate 3 ISO
was only read.

Design: [docs/modding/code-mods-design.md](../modding/code-mods-design.md).

## Stage 1 — design

`docs/modding/code-mods-design.md`: mod.json fields (`code`, `api`, `license`,
`source`, `permissions`, `needs`, `limits`), permission groups, limits, life cycle,
tick order, coordinates, what v1 leaves out, and the runtime choice with numbers.

## Stage 2 — feasibility: Skate 3 under WebAssembly

Exported from `2ba200ee^` (the commit before Skate 3's removal): `skate-sim`,
`skate-disc` (GPL-3.0-only, SK8-ENGINE/skate-3-rust-engine `2e16697`) and the
rewrite's own `skate_source` disc reader, into `C:\kh2-codemods-scratch\skate\`.

- `skate-sim` (Bevy 0.19.1, default features off) compiles for `wasm32-unknown-unknown`
  and `wasm32-wasip1` with no source change. Two C dependencies need a C compiler for
  wasm: `zstd-sys` (from `skate-data`) and `blake3`; the Android NDK's clang
  (r28c, which has the WebAssembly target) builds both
  (`CC_wasm32_unknown_unknown=<ndk>\clang.exe`, `AR_...=llvm-ar.exe`). PASS.
- Riding data prepared natively from the owner's ISO with `skate-disc` (4.2 s, 164 MB).
- A WASI reactor (`skate-wasm`) wraps `Sim::load_with` on a 100 m host floor and one
  `Sim::tick` + `pose()` per call, with the pad pushing and steering. Run by a host
  harness (`runner`) with each runtime, the prepared folder preopened read-only:

| Runtime | Mean / tick | p50 | p99 | max | Load |
| --- | --- | --- | --- | --- | --- |
| native | 1.196 ms | 1.137 | 1.842 | 3.848 | 0.50 s |
| Wasmtime 50.0.0 | 2.161 ms | 2.109 | 2.905 | 5.756 | 1.19 s |
| Wasmtime, epoch interruption | 2.53–2.75 ms | 2.49–2.64 | 3.58–4.18 | 6.5–7.4 | 1.5–1.7 s |
| Wasmtime, fuel | 3.968 ms | 3.640 | 11.62 | 32.3 | 1.96 s |
| wasmi 2.0.3 | 24.70 ms (600 ticks) | 22.93 | 55.35 | 103.1 | 5.27 s |

  Every run ended at the same skater position (z 53.00971 after 1200 ticks; 75.54 after
  600 for wasmi's shorter run). Fuel per tick: p50 19.2 M, p99 28.5 M, max 62.8 M.
  Instance memory 75 MiB. PASS: Skate 3 fits a 16.7 ms frame under Wasmtime (about
  2.5 ms with the time limit); it does not under wasmi.
- The Wasmtime harness builds and links for `aarch64-linux-android` (NDK r28c,
  API 26): PASS (compile and link). Run on a phone: NOT RUN.
- What blocks a straight port into a code mod: `skate-sim` and its git dependencies read
  their prepared files with `std::fs` (about 43 call sites). A code mod has no file
  system, so the port reads through the mod cache instead (stage 7).

## Checks

Recorded per stage below as they are made.

## Verdict

IN PROGRESS.
