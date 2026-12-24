# T1232: Gummi blueprints given at the result, and their notices (#164, #142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1232
- Gate: the Gummi flight's result; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass; coordinator's brief: start on the Gummi Garage's data)
- Prerequisites: T1222, T1231
- Build/source identity: local `main` at `e792da94` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g42`..`g54`
  (FUN_140205a40, FUN_140206040, FUN_14052d070, FUN_14052ce80, FUN_14052d140, FUN_140528fb0, FUN_140529070,
  FUN_140529210, FUN_140529340, FUN_1405293b0, FUN_1405293d0, FUN_1405294a0, FUN_140530080, FUN_1405300e0,
  FUN_1405301d0, the path strings at 0x140600bb8 and 0x140600668, DAT_140600488) and `files\` (gumiblockdata.bin,
  planinfo.bar, private copies); runs `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\t164h`, `t164i`; the test
  save `tb_blocks.sav` (a copy of a test save with a block stock)

## What the game does

- `gumimenu/gumiblockdata.bin` (FUN_1405294a0, FUN_1405293d0) holds a u32 count, then 0x80 bytes a block. The fields
  used here are:
  - +0: the id;
  - +0xc: the cost;
  - +0x32: the stock item that counts it.

  47 blocks name item 1. FUN_140529070(1) makes that the shared pool of plain blocks: items 1 to 4 counted as 1, 5,
  10 and 20 blocks.
- `gumimenu/<lang>/planinfo.bar` (FUN_14052d070, through "gumimenu/%s/%s") holds one BAR entry, itself a BAR:
  - The first "plan" entry pairs 82 plan ids with their entries.
  - The second lists 40 rows of 0x20 bytes:
    - +0: a kind;
    - +2, +4, +6: the ship's plan and its two Teeny ships' plans;
    - +8: a description message;
    - +0xc: the item.

  Kind 0 rows are the blueprints 0xd2..0xee. Kind 1 rows are items 180..191.
- At the result's start, FUN_140205a40 walks items 0xd2..0xef. For each one the stock holds none of, with a kind-0
  row and a ship plan, it runs FUN_14052d140. When that holds, it queues the item (FUN_140209290) and lists it at
  DAT_140af0690. FUN_14052d140's rules:
  - With a Teeny ship: the slots (two when item 0xac is held) minus the ship's abilities whose block counts item
    0x8f must leave one Teeny ship, or two when there is a second.
  - The plain blocks of all parts (plan +8), against the pool.
  - The other blocks (plan +0xa, first byte of each 4-byte entry from +0xd8's offset is the block's index), each
    block's count against its item.
  - Per part, the cost of all its blocks:
    - the ship against (item 0xaa + 6) × 100, plus (item 0xaf + 1) × 100 for each slot ability;
    - a Teeny ship against (item 0xaf + 1) × 100.
  - Each block's colour, taken from the 4-byte table at +0x10 by the byte at +0xe0's offset. Colours from 0x40 up
    need item 150 + (colour − 0x40) / 8 (DAT_140600488).
  - The ability blocks (up to 12 ids from +0xdc's offset, ending at one below 1): each as many times as listed
    against its item, and their cost against item 0xae × 4 + 8.
- gb::MENU_RESULT state 6 has kind 9 after 10 and before 11 (FUN_140238820's list 6, 7, 8, 10, 9, 11). Kind 9 shows
  the first kind-9 record once per listed item, counted by +0x1c8. FUN_14023c680 puts the item's name
  (FUN_1402093c0, item.bin) into the message (FUN_1403ae030). Message 0x4836 is the name code 0x0d, then
  " obtained!".

## Built

- `gummi::blueprint`:
  - the block table reader;
  - the stock count, including the pool;
  - the plan view and planinfo.bar's lookups;
  - `buildable` (FUN_14052d140 with its last argument 0);
  - `give_blueprints` (FUN_140205a40).
- The world map's result start runs it after the found items, so on the stock they left, and puts the given items
  into the save.
- `gummi::advice::result_notices` adds a kind-9 notice per given blueprint. `with_name` puts the name in its
  message. `GummiData` loads the block table and planinfo.bar.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p visual -p main --all-targets --no-deps -D warnings` | PASS |
| `t164h`: route 1 level 1 result on `tb_blocks.sav` (1200 plain blocks, 50 of every other block item, 20 of the colour items and 0xaa/0xae/0xaf, no 0xac) | PASS. The start gives 210, 211, 212, 220, 221, 230 and 231, the seven blueprints without Teeny ships. Those with Teeny ships fail for want of item 0xac, as the rules say. The notices came one after another. The capture shows "Obtained the Recommended Blueprint!" with its picture and "Highwind obtained!" |
| `t164i`: the same result on the plain test save (empty Gummi stock) | PASS. No blueprint is given and no notice shows |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] A plan id's entry is the pair's second short, read as an index into planinfo's inner BAR. FUN_1403a6420's
  arguments are lost in the decompile. The indices run from 2, matching the BAR's layout.
- [I] FUN_14052d070 picks the inner entry by a name built from FUN_14007c540's string. The file has one entry
  ("0000"), and the rewrite takes the first. The rewrite reads `gumimenu/us/`, as the rest of its Gummi text does.
- [I] FUN_1403ae030's message forms other than the 0x0d name code are not traced.
- A colour index past DAT_140600488's eight entries reads past the table in the exe. The rewrite counts it as not
  held.

## Verdict

PASS at run level for the blueprint check and its notices. #164 and #142 stay open for the rest of the Garage: the
ship built from blocks, ship select and the editor.
