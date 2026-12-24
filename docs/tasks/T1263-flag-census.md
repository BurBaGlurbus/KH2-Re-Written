# T1263: census of every story flag and world flag

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1263 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1201, T1204, T1212, T1261 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 97ab1ec1 |

## Ask

The owner asked for every flag and the whole story working 1:1. This is
stage A: for each of the 1453 story flags and the 151 world flags, find:
- whether the story walk sets it;
- if not, what sets it in the game's data or the exe;
- whether the rewrite has that setter;
- whether a field run has shown it set.

## What sets a story flag in the exe (headless Ghidra, private notes)

`FUN_14039afc0` is the only function that sets a story flag. Its callers:

| Caller | What it is | In the rewrite |
| --- | --- | --- |
| FUN_14039afc0 itself | op 12 chains in the flag scripts; the 0x102b rule (0x1807) | `Progress::run_flag_script`, `Progress::set` |
| FUN_1403f0ea0 | 00progress `link` count rules | `run_links` |
| FUN_1403f1200 | one link record | `run_links` |
| FUN_1403f61a0 (via FUN_1403f60d0, FUN_1403f5ef0) | an area entry's flag, when the entry fires | `script::run` entries, `story_events` |
| FUN_1403a24c0 case 0x19 | an area program's set-on-load flags | `script::run` |
| FUN_1403a5330 | Port Royal's ship stages on entering an area (0x4040, 0x4042, 0x4043, 0x4049) | `Progress` ship stage |
| FUN_140434720 / FUN_140434780 | script traps 0:14 | `trap progress_set_flag` |
| FUN_14039aa80 | Torn Pages (table 0x1405c3348) | `Progress::set` tail |
| FUN_14039a9c0 | Atlantica (0x2c26, 0x2c27, 0x2c28, 0x2c2d) | `check_atlantica` |
| FUN_14039ac40 (from FUN_14031b960) | the ending (0x4848, 0x4849) | `ending.rs` |
| FUN_14039a8e0 | set a if b holds | no caller found |

No code writes the flag words except through `FUN_14039afc0`. A scan of
every write into the flag array (0x1409ab540, 152 words) shows only
`FUN_14039afc0` (OR), its clear and the reset at 0x140434267.

The 31 named flags with no setter were searched as immediate operands in
the whole exe. Only 0x1809 (a read in the 0x102b rule) and 0x1808 (an
argument in FUN_14045fc50) turned up, neither a set.

## Tool

`story_census --flag-table <out.tsv>` (area crate example):

1. It walks the story once per hop, to find the census step that first
   sets each flag.
2. It collects every data setter:
   - flag-script op 12 (and op 7 clears);
   - area op 0x19;
   - area entry flags;
   - `link` records;
   - traps 0:14 and 0:19 in 1148 scripts: every object model's, the 302
     mission files', and every area BAR's.
3. It adds the exe rules above.

Three mission scripts (TT04_MS00..02) pass a computed value to 0:14.

A private join with the field runs then marks a flag as shown in the
field when either:
- a run fired it as an entry flag; or
- a run of its census step fired that hop.

Full table: [T1263-flag-census-table.md](T1263-flag-census-table.md).

## Counts

| Story flags (1453) | Count |
| --- | --- |
| Set by the story walk | 838 |
| With a setter, never set by the walk | 308 |
| No setter in data or exe: unnamed slots | 276 |
| No setter in data or exe: named | 31 |
| Shown set in a field run | 279 |

The 838 include the 13 flags the walk sets itself (T1212). Each of those
has a data setter that the walk's order passes by.

| Off-walk story flags with a setter (308) | Count | Worlds |
| --- | --- | --- |
| Story chains the walk skips | 224 | lm 47, wi 35, tt 19, po 19, lk 18, al 17, ca 17, nm 12, bb 9, eh 8, hb 7, wm 6, he 4, dc 4, mu 1, tr 1 |
| Final Mix extras (Absent Silhouette rematches, the Cavern's paths, mushrooms) | 44 | hb 22, eh 6, tt 4, and 12 more |
| Minigames, cups, job replays | 31 | al 11, tt 9, he 9, po 2 |
| Losing or failing branches | 9 | tt 5, he 4 |

| World flags (151) | Count |
| --- | --- |
| Set by the walk | 63 |
| With a setter (trigger flag, link, trap 0:19), off the walk | 88 |

## What this shows

- The rewrite has a setter for every kind of story-flag setter the exe has.
  The 31 named flags with no setter look like cut content (a cooking job,
  Atlantica replays, some unused event flags). This is not proven.
- The story walk reaches the ending without:
  - Timeless River: it sets WI_CLEAR itself;
  - Agrabah's and the Pride Lands' second visits;
  - 100 Acre Wood pages 4 and 5;
  - Atlantica, which is optional.
  The walk is the base for every field step run (`KH2RW_STORY_STEP`) and
  for F3 > Story chain, so these chains have never been run.
- Only 279 story flags have been seen set in a field run.
  - The runs were one step each, mostly missions.
  - The many story steps that are plain arrivals and talks were not run
    one by one.

## Checks

| Check | Result |
| --- | --- |
| `--flag-table` on the install (59 s) | PASS: 1453 + 151 rows |
| rustfmt on the example | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| `cargo test` | NOT RUN (no test covers the example) |
| Field runs for the off-walk flags | NOT RUN (stage B) |

## Uncertainty

- The script scan reads code linearly. The value of a trap is taken from
  the push right before it, so a flag pushed earlier is missed. Three
  computed values are known; others may hide.
- "Shown in the field" relies on run logs kept in private storage. Older
  sweeps whose logs were cleared do not count.
- The 31 named flags may be set by something outside the scanned data,
  such as cutscene files.

## Verdict

PASS for the census. FAIL for "all flags 1:1": 308 flags with a setter
were never reached, and 1174 were never shown in the field.

## Next

Stage B, biggest groups first:
1. Make the story walk take Timeless River, the second visits and the
   pages in the game's own order.
2. The Twilight Town jobs and their replays, and TT12_WORK_BOX.
3. The "go back" place after a load or a direct jump.
4. BB12's servants climbing to lamp 3.
5. Optional content.
