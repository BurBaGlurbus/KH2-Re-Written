# T1431: The story drive aid: an unattended chained run plays on from New Game (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1431 |
| **Gate** | P11 story progression (#189), Stage C |
| **Owner** | Claude for burba (story thread, worktree story-189d) |
| **Prerequisites** | T1430, the job recipes of T1390-T1394, T1425 and T1426 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at d289f824 plus this change, worktree `story-189d` |

## Question

Stage C asks for one chained run, not jumps from step to step. What does a run need to get from
New Game through Twilight Town and on to the next worlds with no one at the pad? It must also log
which steps were played and which were stood in for.

## The aid (`KH2RW_STORY_DRIVE=1`, test room, tour aid)

`test_room/story_drive.rs` reads the story walk (`AreaSource::story_walk`). The next step is the
first one whose flag is still clear. If the room matches a flagless step before it (the job board,
the three recap doors in tt27), that step comes first. Each flagless step is raised only once.

When the field has stood idle for 300 ticks, the aid does the plainest thing a player would, one
action every 300 ticks:

- **The step is in another room:**
  - Sora walks into the room's exit to it. He is placed 150 units before the exit's zone, facing
    in, and the tour walk takes him through. Logged as `exit`.
  - With no such exit, the place is warped to once. Logged as `warp`, scripted.
- **The step waits on a signal:**
  - Sora stands in each enabled zone that posts one (`zone`).
  - If that does not fire it, the room's counted enemies go down (`defeat`, scripted, through
    `tour_defeat`).
  - If it still has not fired, the signal itself is raised (`raise`, scripted).
- **Arrival steps** fire by themselves, and the aid waits for them.
- **A mission whose end is on its way** holds the aid for up to 1200 ticks, so the mission ends by
  its own code.
- **Twilight Town's jobs:** the aid switches on the tour aids that play each one (`JOB_AIDS`: the
  T1390-T1394 and T1425-T1426 recipes; `visual::env::set` changes the cached aid values for this).
  It waits 7000 ticks before any step of its own.

Each action logs `{"event":"story_drive","step","how","scripted",...}`.

Under the drive, the autoplay's own scripted extras are off:
- the camp menu at tick 2600, which froze Sora mid exit-walk;
- the menu presses;
- the opening walk, which took him out by a door near his start.

The drive's attack presses stay on. A camp the story opens (a party notice, tt14 on Day 6) is
answered with Cancel and closed with START.

World map, `KH2RW_WM_AUTOPLAY_LAND=1` with `KH2RW_CHAIN=1`:
- The map tour now ends at the landing's jump, not at its fixed tick 1060. The arrival scenes
  (502, 1837) took longer than that.
- The cursor starts beside the world the story's next landing step names, where a player would
  fly. This is printed as scripted.

## What it is not

The aid changes no game rule. Everything it stands in for is logged. A `defeat` or `raise` step
means the story was not played there.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p main -p visual --no-deps --all-targets --locked -- -D warnings` | FAIL on three lints in files this change does not touch (`boss.rs` type_complexity, `reaction_command.rs` needless_update, `world_map/made.rs` unnecessary_lazy_evaluations), already on local main d289f824; none in the changed files |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| Chained runs with the aid through Twilight Town and Hollow Bastion 1 (T1433) | PASS (scripted run) |
| Kept tests | NOT RUN: none covers a tour aid |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Talk and lock-on signals (Hayner's, Seifer's, the Twilight Thorn's) are raised. The drive has no
  talk or lock-on step.
- Cargo Climb and Poster Duty did not finish within 7000 ticks in the chain. The drive moves on
  without their pay.
- Day 2 ends only once the jobs' pay reaches 2000 munny (0x8df), and one round of six jobs cannot
  earn that. The drive warps past that step.

## Verdict

PASS as a test aid: the chained run went from New Game to Hollow Bastion 1's end with every
stand-in logged.

## Next

T1433, the run record. Then talk/lock-on steps and repeat jobs for Day 2, so that fewer steps are
stood in for.
