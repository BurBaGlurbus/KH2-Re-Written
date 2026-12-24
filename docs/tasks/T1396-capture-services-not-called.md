# T1396: No installed script calls the capture services 1:308 and 1:253 (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #190 (boss reaction commands), #210 (script services with no handler). |
| **Owner** | #190 thread 2026-12-19, through the project's coordinator. |
| **Prerequisites** | T1351 (`trap_census`, the PC trap tables checked against `trap_table.rs`). |
| **Build/source identity** | local main at ee43beb5 (worktree `wt/issue-190`); the installed Steam KH2FM PC packages, selected source validated by the census run (`verify_full_source`). The install was only read. |

## Question

The 2026-12-16 parity sweep listed two capture services with no handler, 1:308 `obj_capture_command` and 1:253
`obj_can_capture_control`, as a possible reason some boss captures are never offered. A script that called either
would fault or read 0.

## Steps

1. `cargo run -p data --release --example trap_census --locked -- <Steam-root> <manifest> --names 1:308 1:253`
2. The same census with two services every capture script calls, as a control:
   `trap_census <Steam-root> <manifest> 1:308 1:253 1:29 1:238`.

## Result

| Service | Scripts calling it | Calls |
|---|---|---|
| 1:308 `obj_capture_command` | 0 | 0 |
| 1:253 `obj_can_capture_control` | 0 | 0 |
| 1:29 `obj_motion_capture` (control) | 171 | 295 |
| 1:238 `obj_motion_capture_id` (control) | 161 | 582 |

The census reads every BAR's type 3 entry (object, mission and event scripts) and sweeps their code linearly, so a
service passed as a callback number counts too. Neither service is called by any installed script, so neither can be
why a capture is not offered, and no handler is needed. They stay among T1351's 73 never-called slots.

## Checks

- Census over the selected source: PASS (both runs finished; the control services are found).
- No code changed.

## Uncertainty

- The census sees only script bytecode. A call from the executable's own code (not through the trap table) would not
  show, but such a call would not go through the missing script handler either.

## Verdict

PASS: neither service is called; no handler is needed for #190.

## Next

Jafar's carpet capture (Roll Up 640) in his own fight.
