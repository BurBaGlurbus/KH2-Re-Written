# T1273: the story walk sees areas and Port Royal's ship stages on arrival

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1273 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1269 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after aa03fcd7 |

## Problem

Port Royal's ship-stage flags were never set on the walk:
- ca01_on 0x4040
- ca08_on 0x4042
- ca14_on 0x4043
- ca16_on 0x4049

The exe sets them on entering the area: FUN_1403a5330 is
`Progress::enter_stage_area`. The room calls it, and also `see_area`
(save+0x22f8), each time Sora's place changes (`test_room::chest`). The
story walk called neither.

## Change

In `area::story_chain::walk_with`, each arrival in a field place (not the
world map) now calls `progress.see_area` and `progress.enter_stage_area`,
as the room does. This runs after the area's load-time writes and before
the walk picks an entry.

## Evidence

Private, in kh2-story-flags-out:
- `census40.txt`: the same 1233 hops as census39.
- `flagtable18.tsv`.

| | T1269 (flagtable17) | now (flagtable18) |
| --- | --- | --- |
| story flags ever set on the walk | 1090 | 1095 |
| setters off the walk | 57 | 52 |
| story flags set at the walk's end | 1083 | 1084 |

The five new ones:
- tt07_work_clean_END, from T1269's sixth job (step 41);
- ca01_on (409), ca08_on (424), ca14_on (784), ca16_on (1155).

Each stage flag clears the others (op 7), so only one is set at the end.

## Checks

| Check | Result |
| --- | --- |
| rustfmt on `story_chain.rs` | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| census walk unchanged apart from the flags | PASS (same hops) |
| full test suite | NOT RUN (owner's rule) |

## Uncertainty

- The walk calls the two at the start of every iteration on a field place,
  so also when it stays in the same area. Both are idempotent while the
  place is unchanged; the exe calls FUN_1403a5330 once per area entry.

## Verdict

PASS for the ship-stage flags on the walk. FAIL for "every flag 1:1":
52 setters are still off the walk, most of them lose and fail branches.

## Next

The Struggle replays' STRUGGLE_ON2/3, which TT04_MS00 sets through a work
variable (a computed trap 0:14).
