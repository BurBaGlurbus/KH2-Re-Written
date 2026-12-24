# T422 — Enemies and the party meet the objects' meshes

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("tell everyone to keep on working and making everything 1:1"). Issues #155 and #156 (the follow-up T421 left open). Gate: development of map collision in the test room; no final gate is inferred.
Prerequisites: T421. Build identity: branch `issue-156-dynamic-enemies` from local `main` at `63c1a5f` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): T421's; runs `g4` (before) and `g6` (after) under `%USERPROFILE%\kh2-issues-out\i156\`.

## What the executable does

FUN_14016fec0 runs the colliders for every body's move, leaving out the meshes whose id is the body's own (CB+0x80). So enemies and party members are held up and pushed by other objects' meshes like Sora, and an object with meshes never meets its own.

## Changes

- `MapWorld::body_move` (the script objects' solve) runs `solve_with` over the meshes that are on, without the object's own. The host gives each script actor its collider id once its meshes have joined.
- The party members already move through `MapWorld::collide`, so they now meet the meshes too. What Sora rides is kept across their moves, since they share the same solver state.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| Groundshaker fight (lk area 15, programs 59/59), 2000 ticks, release, before (`g4`) and after (`g6`) | PASS: both B_LK120 objects take the same path (positions at ticks 31, 61, 600, 1200 and 1800 identical), so a body leaves out its own meshes |
| An enemy or member standing on another object's mesh, in a run | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- Enemies and members don't ride a mesh: only Sora's ride is kept. FUN_1403bab20's rider branch waits on that.
- The members' floor normal is still shared with Sora's in the one solver state, as before this change.

## Verdict

PASS for the meshes in every body's solve.

## Next

#155: enemies and members riding, ranges at motion start.
