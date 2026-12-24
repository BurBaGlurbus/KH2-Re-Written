# T1430: Chained story runs hand over cleanly: skipped events end, late captures, the step aid once (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1430 |
| **Gate** | P11 story progression (#189), Stage C (continuous story runs) |
| **Owner** | Claude for burba (story thread, worktree story-189d) |
| **Prerequisites** | T1263 and later story census records, T1428, T1429 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at d289f824 plus this change, worktree `story-189d` |

## Question

Stage C runs the story as one chain: a room hands over to its event, the event to the next room
or the world map, all in one process (`KH2RW_CHAIN=1`). Where did such a chain stop on the way
through Twilight Town, and which stops were the rewrite's?

## Stops fixed here

1. **A skipped event never ended.** An unattended event skipped (`KH2RW_EVENT_SKIP_AT`, or Skip
   Scene) waited for its remaining capture frames, which never come once the event is skipped.
   `cutscene::finish` now counts the captures as done for a skipped event.
2. **A capture landing after the hand-over crashed.** A screenshot asked for in the last frame of
   a room or an event arrives after that part's resources are gone. The observer then failed
   validation (`ResMut<Game>` / `ResMut<Event>` missing) and the run crashed after tt23's event 410.
   Both observers now take the resource as optional and drop the late capture.
3. **The story-step aid fired in every part.** `KH2RW_STORY_STEP` jumped the story again in each
   room the chain handed over to, so the run kept going back to its start. It now runs once per
   process.

These are test-run plumbing. Stops 2 and 3 never happen in play (no captures, no step aid). Stop 1
needs an unattended capture run too.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p main -p visual --no-deps --all-targets --locked -- -D warnings` | FAIL on three lints in files this change does not touch (`boss.rs` type_complexity, `reaction_command.rs` needless_update, `world_map/made.rs` unnecessary_lazy_evaluations), already on local main d289f824; none in the changed files |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| Chained runs through Twilight Town and Hollow Bastion 1 with these fixes (T1433) | PASS (scripted run) |
| Kept tests | NOT RUN: none of the kept tests covers these paths |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Only the observers this run met were changed. Other capture observers may have the same
  late-landing problem.

## Verdict

PASS for the three stops: after the change the chained run went through them.

## Next

T1431 (the drive aid), T1432 (event 297's missing subtitle), T1433 (the run record).
