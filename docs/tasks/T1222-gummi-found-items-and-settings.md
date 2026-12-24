# T1222: Gummi found items go into the save, and the pause settings are kept (#142, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1222
- Gate: the Gummi save write; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass: "keep working on github issues until they are all closed")
- Prerequisites: T1199 (the pause menu), T1219, T1221
- Build/source identity: local `main` at `4a4eeb3c` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g6`
  (FUN_1402080f0, FUN_1402081e0) and `g24` (FUN_140209410, FUN_140209290, FUN_1402092a0, FUN_140205a40); run
  `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\t142g*`

## What the game does

- Finding a treasure row (FUN_1402081e0) puts it on the found list and queues its item: FUN_140209290 adds one to a
  queue of 256 bytes (DAT_140af57c0). Item 0x62 also queues 0x6a, 0x6b, 0x6c and 0x6d.
- The save write (FUN_140210730 state 4) runs FUN_1402080f0:
  - It sets the found rows' bits (DAT_1409ba810, save +0x10f60).
  - When every row of treasure.bin has its bit and the stock holds no 0x58 (FUN_140209410), it queues 0x58.
  - FUN_1402092a0 then adds the queue into the stock and clears the queue. The stock is DAT_1409ba710, save +0x10e60,
    one byte per item.
- FUN_140205a40 runs between two FUN_1402092a0 calls and queues more items by a check of its own (FUN_14052ce80 /
  FUN_14052d140 over a list 0xd2..0xef). It is not traced further.
- The pause menu's Rapid Fire, Y Axis and Camera choices are bits 0..2 of DAT_1409ba860 (save +0x10fb0). The menu
  copies them in at its open and back at its close (FUN_1401e2080).

## Built

- `gummi::record::write_found` replaces the world map's own bit loop. It sets the bits, queues the found rows'
  items (and 0x62's four), queues 0x58 when every row has its bit and the stock has none, then adds them to the
  stock. A byte that passes 255 wraps, as the exe's char add does.
- `gummi::record::settings` / `set_settings` read and write the three bits.
- The flight starts its pause settings and the ship's Y axis from the save it was handed. It hands the settings back
  as `--gummi-settings`. The world map applies them to its loaded save, so the next flight's hand-over carries them.
- The save write's log adds `given` and `settings`.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p visual -p main --all-targets --no-deps -D warnings` | PASS |
| `t142g`: world map, `--gummi-result 1:1:0:12794:2:40:3:1:0`, `--gummi-found 6,317,319`, `--gummi-settings 5`, the test save, Decide at 1040 | PASS. The save write gave items 56, 59 and 53 (the three rows' items) and reads settings 5 back from the image |
| A flight reading saved settings, and handing them back | NOT RUN: unattended flights don't hand back |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [Not built] FUN_140205a40's items.
- [I] The vibration choice is the config's (+0x41a4), not the save's. It still lasts one flight.
- There is no Gummi stock screen yet (Garage, editor), so nothing shows the counts.

## Verdict

PASS at run level for the found items and the settings word in the save write. #142 stays open.

## Next

FUN_140205a40; the advice unlock bits (DAT_1409ba868, save +0x10fb8).
