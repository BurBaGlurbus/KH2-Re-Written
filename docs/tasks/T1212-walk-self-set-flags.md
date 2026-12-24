# T1212: where the walk's 13 self-set story flags come from

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1212 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1201, T1209, T1211 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 7d1c9ed3 |

## Question

The story walk (`area::story_chain::walk`, census of 850 hops after T1209)
sets 13 flags itself. It does so when nothing it knows of fires: either it
takes the world's first unset flag after which an arrival fires, or it takes
a landing flag on the world map.

The 13 flags are:

| Flag | Name |
| --- | --- |
| 0x0835 | 207_END_L |
| 0x0869 | 502_END_L |
| 0x300e | WI_CLEAR |
| 0x2408 | PAGE_1 |
| 0x2410 | PAGE_2 |
| 0x2418 | PAGE_3 |
| 0x1009 | START1_2 |
| 0x4414 | Space Paranoids START2 |
| 0x102c | Hollow Bastion START2 |
| 0x3801 | Halloween Town START2 |
| 0x1c00 | Agrabah START |
| 0x3800 | Halloween Town START |
| 0x08bb | SCENARIO_10_OPEN |

If the exe sets any of these in code that the rewrite lacks, a later world
would never open in the field.

## Search

1. Plain Ghidra (`FindOpRe` over the whole program) for every instruction
   with one of these ids, or one of their alias flags, as an immediate.
   - The only hits are allocation sizes and unrelated structure fields.
   - The flags of world 4 that the exe tests directly are bit tests on
     `DAT_1409ab5c4` (word 0x21).
   - `XrefDecomp` over the flag words of 0x102c, 0x1062 and 0x3801 finds
     only `FUN_14039afc0`, `FUN_14039aa80` and `FUN_14039ac80`, which are
     all already ported.
2. Exe `.rdata`/`.data` for these ids as u16 or u32: only hash tables and
   GUIDs.
3. Every object script (`scripts\`, 600+) and every mission script the
   areas name (288, `msnscr\`) for the flag traps 0:14, 0:57, 0:19 and
   0:69 with these ids: none.
4. The data. The census `--setters` mode searches flag-script ops 7/12,
   program writes, area op 0x19 and entries. It now also searches
   00progress `link` records (this task's change to the example). Every
   flag has a setter in data:

| Flag | Setter |
| --- | --- |
| 0x0835 | tt08 evt programs 109-111 entry, signal 0 |
| 0x0869 | alias of 0x086a; tt02 evt program 68 entry |
| 0x300e | op 12 in 0x341b, which wi00 evt program 7's entry sets (alias 0x3427) |
| 0x2408, 0x2410, 0x2418 | the Torn Page rule (FUN_14039aa80, `Progress::check_torn_pages`, run on item 0x20 gained and after every flag) |
| 0x1009 | op 12 in 0x08b8 (tt08 evt program 116's entry) and its alias 0x1074 |
| 0x4414 | op 12 in 0x106e (hb05 event 519's entry; the walk reaches it at hop 653) |
| 0x102c | alias 0x1062, a link record: 2 of {0x1826, 0x2830}, which op 12 in 0x1877 and 0x2833 set |
| 0x3801 | alias 0x3835, a link record: 2 of {0x4050, 0x3834}, which op 12 in 0x4030 and 0x381a set |
| 0x1c00, 0x3800 | op 12 in 0x401e (ca08 evt program 4's entry; ca08's program 4 is written by 0x401d, which ca10 evt program 60's entry sets) |
| 0x08bb | alias 0x08ed; op 12 in 0x4800 (op 12 in 0x08ca and 0x482f; 0x482f is a link record) |

## Verdict

No exe-side setter is missing. All 13 come from flag scripts, link
records, entries and the Torn Page rule. The rewrite already runs all of
these in the field (`Progress::set` runs the flag script, then
`after_flag`, then `run_links`; `chest::sync_holdings` runs the Torn Page
check).

The walk sets these flags itself because of its own order. It guesses the
lowest flag in the current world before trying the other worlds. A player
finishes the other world first, and the link or entry then sets the flag.

The 13 are therefore walk artefacts, not field gaps. One effect is that
some census steps (for example hop 610, Space Paranoids' second visit at
hop 633, Hollow Bastion's 1000 Heartless start) come before the visits that
open them in play.

## Checks

| Check | Result |
| --- | --- |
| `cargo run -p area --release --example story_census --locked -- <steam> <manifest> --setters 0x1062,0x3835,0x1009` prints the link records | PASS |
| `cargo clippy -p area --examples --locked -- -D warnings` | PASS |
| Opening each world in the field by a person | NOT RUN |

## Evidence

Private, outside the checkout, in `%USERPROFILE%\kh2-story-flags-out\`:

- `gh\imm4.txt` and `gh\imm3.txt`: the immediate scan
- `gh\xr\`: the flag-word xrefs
- `gh\dec2\`: FUN_1403deb40, whose world-event ops set no story flag
- `flagscan.txt` and `flagscan_msn.txt`: the script trap scans
- `msnall\` and `msnscr\`: the mission BARs and their scripts
- `00progress.bin`: the link records

## Uncertainty

The setters are proven present in data. That the field sets each flag in
the order a player meets them has not been run end to end.

## Next

The field gaps the T1211 sweep found:

- the Beast's Castle ballroom places no boss (BB03_MS103);
- the auto player doesn't hit bosses;
- gimmick and gauge missions;
- hb21's signal 7.
