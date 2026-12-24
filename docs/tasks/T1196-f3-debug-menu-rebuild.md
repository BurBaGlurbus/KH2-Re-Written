# T1196 — F3 debug menu rebuilt after the developers' own menu, with the dbg/ names, Unused and Tuning pages

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-06, requested by burba through the project's coordinator (the OpenKH report prompt document,
items 1 to 4). Gate: development aid in the test room; no gate moves and no game rule changes at their defaults.
Prerequisites: the debug menu as T183/T330/T716 left it, the package reader (`data::path_lookup`). Build identity: local
`main` at `8a98f3f1` plus this change, Rust 1.99.0 Windows MSVC. Source: the selected Steam KH2FM build, validated by
the session check; the install was only read.

Private evidence (outside the checkout):
- dumps of every `dbg/` file and the parse notes: `%USERPROFILE%/kh2-mods-out/dump-dbg/`;
- the OpenKH object list source page copy: `%USERPROFILE%/kh2-mods-out/openkh-obj/obj.md`.

## Findings: the `dbg/` name files

Read from the bytes of the installed files (no disassembly was needed). Every name is a NUL-padded ASCII field.

| File | Layout |
|---|---|
| `dbg/progress-<world>.dbg`, `dbg/worldflag.dbg`, `dbg/bonuslevel.dbg` | u32 count, then `{u32 id, char[32]}`; progress ids are the full flag ids (world × 0x400 + n) |
| `dbg/motion.bin` (kh2_first), `99motion.dbg` (kh2_second) | no count: `{u32 id, char[32]}` until a row with an empty name |
| `dbg/signal.bin` | u32 count, then `{u32 id, u32 kind, char[32]}` |
| `dbg/localset-<world>.bin` | u32 count, then `{u32 program, u32 area, char[32]}` |
| `dbg/mission-<world>.dbg` | u32 count, then `{char[24], u8[2], u8 world, u8 area (0xff none), u16[4]}`; with no area, word 1 is the program |
| `dbg/menuflag.bin` | u32 count, then `{u8 id, char[31]}` |
| `dbg/member.bin` | u32 count, then `{char[32], u32 id}` |
| `dbg/testentry.bin` (kh2_first) | u32 version 3, u32 count, 96-byte rows starting `{u32 object, u32 kind, char[32] name, char[32] motion set}` |

World files follow the `WORLDS` order (zz es tt di hb bb he al mu po lk lm dc wi nm wm ca tr eh). The install has no
`mission-di.dbg`, and `localset-wm.bin` has no rows. `dbg/friend_param.bin` was not decoded.

## Change

- `data::debug_names`: the readers above and `DebugNames::read(&mut Library)`, with lookups by flag, motion, signal
  and jump. `main::dev_names` reads them once when the first area source opens; story flags, mission signals and
  area changes in the event log now carry the developers' names.
- `player::debug_config`: CONFIG's settings, process-wide, at the game's behaviour by default (100 %, off): Sora's,
  the party's and the enemies' damage, EXP rate, move speed, Drive at any time, infinite items, button turbo. Hooked
  at the damage, EXP, item use, Drive selection, walk/run speed and pad paths.
- `test_room::debug_menu`: burba's tab layout is kept (Sora, Enemies, Warp, Help, plus a new System tab), and the
  original developers' menu (the E3 2014 KH2FM+ demo, after OpenKH's page) is folded into it rather than replacing it.
  burba first saw an all-new top list and asked to keep the layout, adding what was missing.
  - Sora: Status details (the original STATUS: gauges, level, form, motion with its `dbg/` name, position, area,
    programs, event jump name, memory), Edit settings (the original CONFIG/EDIT: the rates, move speed, Drive any
    time, infinite items, button turbo, Free ability, Reset), Items, Items by category (the original categories),
    then the existing rows.
  - Enemies: the battle enemy (Freeze enemies), Spawn objects (the original OBJENTRY: every 00objentry record under
    its 25 types, named from OpenKH's object list, spawned 1 to 50 at a time in a ring), Unused models, then the
    existing summon and preview rows.
  - Warp: this world's start, boss fights, Events (the original LOCALSET event jumps grouped missions / Theater /
    events, MISSION, PROGRESS story flags on and off, SIGNAL), then the worlds.
  - System: the original SYSTEM's game speed (0.1x to 3x) and play time presets, and Tuning.
- Unused: OpenKH's 51 unused models, read from the install; worn through Outfits where an outfit has the model, else
  spawned as a bind-pose prop; a model the install lacks says so, and one that fails to load says so.
- Tuning: PRTY, SSTM (fall limit, ledge search box, lock-on range), PLYR (target search), FMAB rows by level and MAGI
  rows, nudged 5 % (integers by one) in the session's copies; Reset puts back what the files held. The offsets are
  our exe-checked ones in `player`, not OpenKH's names.
- OpenKH's object list is bundled as `source/data/src/openkh_objects.tsv` (Apache-2.0), credited in CREDITS.md and
  NOTICE.

## Commits

The first version (the all-new top list) was swept into `ffc48c7c` (T1194's record commit) by another thread's
commit from the shared index; the layout change that keeps burba's tabs is the T1196 commit after it.

## Checks

- `cargo test -p data --lib --locked debug_names`: 1 passed (`name_files_read`, synthetic bytes). The only test run.
- `cargo build -p main --locked`: PASS. `cargo clippy -p main -p player -p data --lib --locked --no-deps -- -D
  warnings`: PASS. (Without `--no-deps`, another thread's pending change in `creator` fails clippy; not this task's.)
- `rustfmt --check` on every file this task touched: PASS. `cargo fmt --all --check` not run: other threads' files are
  mid-edit in the shared checkout.
- Release launcher (`tools/Build-Launcher.ps1`, the working tree after 07adeea7): PASS, `target/release/KH2RW Launcher.exe`.
- The dbg readers were checked against the installed files' counts (progress 18/8/230/2/161/55/92/61/59/63/47/67/24/
  39/61/17/72/54/72; 151 world flags, 63 bonus levels, 77 signals, 207 motions, 154 event motions, 119 menu flags,
  7 members, 152 test entries).
- The menu pages were NOT RUN in the game in this task: no capture of any page, no spawn, warp, flag or Tuning change
  tried live.

## Uncertain

- Free ability puts the growth abilities at their top level where Sora has a slot for them; it does not force them on
  every Drive form or make them cost no AP.
- Unused weapons (`W_EX0*`) spawn as props; they cannot be equipped from this page. The brief's count of 53 does not
  match the page, which lists 51.
- Only the SSTM values the rewrite reads live are on Tuning; the rest of SSTM is not shown.
- The original menu's CAPTURE page and FRIEND swap were not built; `friend_param.bin` is unread.
- MAGI words other than 25 and 28 are shown as floats; some may be integers or flags.
- A Tuning snapshot taken in one room is restored as is in another (the 03system values are global, but a room that
  reloaded them would be overwritten by Reset).

## Verdict

PASS at build and reader level; the game run NOT RUN.

## Next

Run the menu in the game: open each tab and page, spawn an OBJENTRY object and an Unused model, warp by LOCALSET and
MISSION, set and clear a flag, nudge and Reset a Tuning value; capture the pages for the record.
