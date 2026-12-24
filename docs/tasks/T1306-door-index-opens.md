# T1306 — A door's index opens move off the door frame

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1306 |
| **Gate** | none moved (load scheduling only; no game rule, file choice or pixel changes) |
| **Owner** | Claude (project thread, owner's request 2026-12-15 via the project coordinator) |
| **Prerequisites** | T1304P (load and render review, section 6 "Get file opens off the door frame"); the door timing marks (`JobTimes`, another thread's T1305 work in the same file) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02); rewrite on local `main` |

Private evidence (outside the checkout): both runs' logs (`before.jsonl`, `after.jsonl`) in the session scratch folder `door`.

## What was wrong

`start_area_job_with` called `AreaSource::fork` on the frame that asked for the area, before the worker thread started. The fork opened a new `Library`: six checked index opens (`ProbeSource::open_index`), each a whole read of a `.hed`, its comparison with the admitted bytes and the package's metadata checks. That cost was paid on the door's frame. The Scan's next-door capture worker (`boss.rs`) forked the same way on the frame Sora entered a room.

## What changed

- `AreaSource::fork` returns an `UnopenedFork`: the state the load changes (progress, object and kind tables, random state, music pair and the rest) is copied on the calling frame as before; `UnopenedFork::open` opens the six indexes and makes the fork, on the thread that loads with it.
- `start_area_job_with` opens the fork on the worker. An index that will not open leaves the area to load in place, as a failed fork did before (`AreaJob` is now `Result<Option<..>, String>`, `Ok(None)` for that case).
- The door timing marks (`JobTimes`, another thread's work in progress in `room_area.rs`, not in this commit): in the working copy `fork_ms` is the opens on the worker and `start_ms` is from the ask to the worker's first line (the state copy and the thread's start). This commit's `worker_ms` starts after the opens, as before it started after the fork.
- The next-door capture worker opens its fork inside its thread.

The same files are read in the same order by the same checks; only the thread doing the opens changed.

## Checks

| Check | Result |
| --- | --- |
| `cargo build --release --locked -p main --bin KH2RW` (working copy, with the timing marks) | PASS |
| `cargo check -p main --lib --locked` on HEAD plus only this commit's files | PASS |
| `rustfmt --check` on the changed files | PASS for this change's lines; older format differences elsewhere in `loading.rs` and `creator/src/area.rs` are not this task's |
| `cargo clippy -p main --lib --no-deps --locked -- -D warnings` | No finding in this change; 4 findings elsewhere (`boss.rs:59` already in HEAD, and other threads' uncommitted edits); without `--no-deps` 2 findings in `data/src/worlds.rs`, another thread's uncommitted edit |
| Tests | NOT RUN: no remaining test covers area loading (the project keeps two or three tests); the runs below are the check |
| Soak run, `area-hb04-n.json`, `--soak-ticks 2100 --soak-rooms 4:5,4:8,4:4,4:5,4:8 --soak-rooms-every 400`, old build then new build | PASS. Old: `fork_ms` 7.8-8.5 ms on the door frame, `start_ms` 31-60 ms. New: no index open on the door frame; `start_ms` 8-25 ms; the opens take 9-28 ms on the worker (one 612 ms, with the read-ahead reading at once). The five `area_load` and `area_transition` records match field for field apart from timings |

## Uncertainty

- The door frame's own length was not recorded (no `perf-diag` build); the drop is inferred from the removed `fork_ms` and the shorter `start_ms`. `start_ms` includes the thread's start, which varied by tens of ms in both runs.
- The state copy (object table, kind programs and the rest) still runs on the door frame; it was not timed separately.
- The worker's one 612 ms open lengthens that load's black hold; whether it was disk contention with the read-ahead was not checked.

## Verdict

PASS for moving the index opens off the door frame.

## Next task

Time the frame that asks for a door with `perf-diag` to see what of the state copy and thread start remains; consider sharing the unchanging tables (`objects`, `object_index`) instead of copying them (T1304P section 6).
