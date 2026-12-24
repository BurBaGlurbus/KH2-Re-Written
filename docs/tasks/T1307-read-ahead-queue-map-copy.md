# T1307 — Read-ahead keeps maps still queued; one copy of a map's HD pictures; door timing marks

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1307 |
| **Gate** | none moved (load scheduling, upload packing and diagnostics; no game rule, file choice or pixel changes) |
| **Owner** | Claude (project thread, owner's request 2026-12-15 via the project coordinator: the review's first and last items) |
| **Prerequisites** | T1304P (load and render review, sections 3, 7 and 13), T725 (area read-ahead), T1305 (nearby preload setting), T1306 (index opens on the worker, which adopted this task's `JobTimes`) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02); rewrite on local `main` (working copy of 2026-12-15, before T1306) |

Private evidence (outside the checkout): the four runs' logs, stderr and summaries, the before/after builds and the run script, in the pass's folder `kh2-doorload`.

## What was wrong

1. **A map still queued was dropped by the next `want`.** `read_ahead::want` built the new reader's queue from the keys it did not hold yet, and bumped the generation so the older reader stopped. A map the older reader had queued but not reached (it sleeps 2.5 s first) kept its `Queued` slot and was in neither queue: nobody read it, and its door decoded it. It happens when two areas load less than the settle time apart and share neighbours. A map being read when it dropped out of the list and then wanted again also lost its place in `order`, so its finished decode was thrown away.
2. **A map's HD picture was copied twice on the main thread.** `spawn_room` cloned the full-size RGBA picture and every smaller level into owned vectors, then `mipped_region_image` joined them with `concat()`, a second full copy, while the room still held the originals. Character (`model_texture`) and cutscene (`model_image`) textures did the same.
3. **A door's time could not be split.** `area_load` had the worker time and the main thread's total only; the asking frame's fork, how long the result waited for the screen to close and the room's spawn were not recorded. `perf_report.py` turned a missing `worker_ms` (an inline load) into 0.

## What changed

- `read_ahead::plan` (called by `want`): the new reader's queue is every wanted map still `Queued`, the ones an older reader never reached included; `order` becomes the wanted list, so a map being read that is wanted again keeps its result. One focused test (`a_new_want_keeps_the_maps_still_queued`) reproduces the review's sequence.
- `read_ahead::last_take`: what this thread's last `take` found (ready, waited, queued, missing, off).
- `visual::room::mipped_region_image` takes borrowed levels (`&[&[u8]]`) and copies them once, straight into the packed chain (full size first, then each smaller level: the same bytes `concat` made). The oversized and single-level fallback copies level 0 once as before. Its three callers pass slices.
- `room_area::JobTimes` replaces the job's bare worker time. `area_load` now has `fork_ms`, `start_ms`, `asked_to_ready_ms`, `ready_to_join_ms` (about 0 when the door held black for the worker), `asked_to_join_ms`, `read_ahead`, `spawn_room_ms`, and `worker_ms` is null for an inline load. After T1306, `fork_ms` is the index opens on the worker.
- `tools/perf_report.py` keeps a missing mark as null and lists the new marks.

## Checks

| Check | Result |
| --- | --- |
| `cargo build --release --locked -p main --bin KH2RW` (private copy of the working tree, with and without the two fixes) | PASS |
| `cargo fmt --all --check` | PASS |
| Test: `a_new_want_keeps_the_maps_still_queued` (new), on the working tree and on HEAD plus only this commit's files | PASS (1 passed). The full suite NOT RUN (by the project's rule) |
| `cargo clippy` | NOT RUN (a full clippy build was left out to keep the checks short) |
| Soak runs, `area-tt05-01.json`, `KH2RW_PRELOAD=1`, `--soak-ticks 2700 --soak-rooms 2:6,2:5,2:7,2:5,2:6,2:7 --soak-rooms-every 420`, old build, new build, old, new | PASS. `spawn_room_ms` median 39.2 ms (max 84.7) before, 27.9 ms (max 60.2) after, 12 loads each; `main_total_ms` median 45.5 → 34.1 ms. Peak commit 2153/2165 MiB before, 2146/2119 MiB after (within noise). The asking frame's fork was 7-9 ms in every build (moved off the frame by T1306 since) |
| Read-ahead in those runs | Neighbours decoded and handed over (`ready`/`waited`); tt05 shows `missing` because soak warps are not doors and tt05 is no exit of tt06/tt07 |
| The queue fix in the game | NOT RUN. The case needs two loads under 2.5 s apart; the soak warps were 7 s apart. The test covers the sequence |
| Pixels of the uploaded chain | Same bytes by construction (one `extend_from_slice` per level in the order `concat` used); no capture comparison made |

## Uncertainty

- Two runs per build on a PC with other sessions building; the spawn medians differ by about 11 ms, the run-to-run spread is several ms.
- The upload still makes one main-thread copy per picture (the room keeps its pixels); handing the chain over from the worker would remove it (T1304P section 13).
- How often two loads land inside the settle time in real play is unmeasured.

## Verdict

PASS for the queue fix (by test), the single copy (by runs) and the timing marks.

## Next task

Time a real door walk with quick back-and-forth (Station Plaza ↔ Tram Common) to see the `queued` outcomes go; then the worker-side packing of the HD chain.
