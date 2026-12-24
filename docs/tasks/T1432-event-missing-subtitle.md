# T1432: An event whose subtitle text is missing plays without it (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1432 |
| **Gate** | P11 story progression (#189), Stage C |
| **Owner** | Claude for burba (story thread, worktree story-189d) |
| **Prerequisites** | T1430 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at d289f824 plus this change, worktree `story-189d` |

## Question

On Day 3 the chained run stopped at tt08. The rewrite refused event 297 ("message not found"), so
the chain hung. Why?

## Finding

- Event 297's subtitles name message 0x47d3.
- No English message archive in the install holds 0x47d3. `message_find --id` over every
  `msg/us/*.bar` found none. The language folders were not compared.
- The event loader asked `hud::load_messages`, which fails when any one id is missing. That
  refused the whole event.

## Change

`cutscene::load` reads subtitles with `hud::load_messages_optional`. A missing text is left out,
and a line is printed: "subtitle message … not found; left out". The Theater's replay already does
the same. The event plays with the rest of its lines.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` | PASS |
| `cargo clippy -p main -p visual --no-deps --all-targets --locked -- -D warnings` | FAIL on three lints in files this change does not touch (`boss.rs` type_complexity, `reaction_command.rs` needless_update, `world_map/made.rs` unnecessary_lazy_evaluations), already on local main d289f824; none in the changed files |
| tt08 event 297 in the chained run (T1433) | PASS: the event played and handed over |
| Kept tests | NOT RUN: none covers it |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- [U] What the executable shows for a missing subtitle text is not traced. It may show an empty
  line, or the id may resolve in a message slot the rewrite does not search.

## Verdict

PASS for the event playing in the rewrite. The exe's handling is NOT RUN.

## Next

Trace the exe's subtitle lookup for a missing id (the event's subtitle opcode → message search).
