# T1322: Ship select names the ship (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1316 (the stats box). |
| **Build/source identity** | local main after 4e0aa777; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

The stats box (FUN_14028ac40) sets item 0x33's text (FUN_140271870) to FUN_14052f180(plan) for a plan with blocks (+8 or
+0xa above 0), and to none otherwise. FUN_14052f180:
- A name count (+0x90) of 0 gives no text.
- In any language but regions 0 and 7 (FUN_1401501d0; the Japanese builds), it walks a table of name pointers from
  PTR_DAT_1407844a0 to a null. Each name is its count, then its characters, ended by 0. It compares that table name
  with the plan's +0x90 onwards up to the table name's end. The `k`th match gives message 0x5486 + k for k up to 0x38,
  and 0x8adc past those.
- Any other name is turned into message bytes (FUN_1403ad8c0):
  - 0 becomes 1;
  - a code below 0xe0 has 0x20 added;
  - a larger code becomes two bytes, `((c - 0xe0) >> 8) + 0x19` then `(c - 0xe0) & 0xff`.

## Changes [Rewrite]

- `gummi::blueprint`:
  - `ShipName` and `Plan::name`: the count at +0x90 and up to 35 characters from +0x92, up to the block offsets at
    +0xd8;
  - `ShipName::text` gives `NameText::{None, Message, Bytes}` as above.
- `gummi::menu::ship::Cell::name`: the first plan's name, kept only for a ship with blocks.
- `visual::gummi_menu`:
  - `GummiData::ship_names`;
  - `show_stats` sets item 0x33's text to the message from `gumi.bar` or to the bytes.
- `main::world_map::ui::ship_names`: reads the table from the bound executable at the Gummi menu's load (through
  `data::movie_cipher::image_bytes`, now public).

## Runs

Private run folder `kh2-issues-out/pass-20261215/runs`. Command:
`KH2RW_GUMMI_KEYS=450:4,520:4,600:1000 wm.sh <tag> --load-image ships.sav --all-worlds --at 5458,-5300 --decide`, with
capture 700.

| Run | Result |
|---|---|
| `nm1` | The stats box shows "Mushroom" over the chart for the test save's first saved ship. Empty cells show no name. |
| `nm2`/`nm3` (temporary logs, since removed) | 57 names were read from the executable. They are in the Japanese character codes; the first has count 8 with 8 katakana codes. The US `planinfo.bar` names are English, so none matched, and the ship's own name (`[26, 142, 140, …]`) was turned into bytes, as the exe does. |

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi --no-deps -- -D warnings: PASS.
- clippy of data, visual and main: BLOCKED. Another thread's uncommitted `data/src/worlds.rs` stops the data crate's
  lint.
- Compared with the installed game: NOT RUN.

## Uncertainty

- A matched name's texts 0x5486..0x54be are read from `gumi.bar` [I: not seen, since the US plans never match]. The
  game's message lookup FUN_1403ad9a0 may search another file.
- The name item's own font and colour come from its layout record, as for the other items.

## Verdict

PASS at run level for the US build's names. The matched-name path is NOT RUN.

## Next

None for the name on the US build. A non-US language would exercise the table path.
