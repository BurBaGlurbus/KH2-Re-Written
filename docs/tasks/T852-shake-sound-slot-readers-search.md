# T852 — Readers of the camera shake and the sound-slot override: whole-code search (#61, #163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T852 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 25) |
| **Prerequisites** | T841 (6:0 camera shake and range 0x33 traced; readers not found) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125u` (no code change) |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- instruction-text searches over 0x140001000–0x140580000: `r25g.txt` ("140abc6"), `r25i.txt` ("140abc5"), `r25m.txt`, `r25n.txt`, `r25p.txt` ("*4 + 0xbe8]", "+ 0xbe8]", "+ 0xfe]");
- `r25k*.txt` ("0xbdc", "0xbe8", "0xbec", "0xbf0" over 0x1403c0000–0x140440000);
- `r25v.txt` (every reference Ghidra holds to 0x140abc618 … 0x140abc624);
- `r25j` (FUN_14015ec70 / ed20 / edd0 / ee10), `r25l` (FUN_1403fd4c0 … FUN_1403fd830), `r25o.txt` (FUN_1403db080 disassembly).

## What was searched

**#61, the camera shake (6:0).** It writes two shorts, DAT_140abc620 and DAT_140abc624.
- Every instruction in the code that names an address 0x140abc5xx or 0x140abc6xx was listed.
- The two cells are written by FUN_14015efb0 (the shake's offsets) and FUN_14015ef90 (cleared), and nothing reads them by address.
- The neighbours DAT_140abc5b0 … DAT_140abc610 are two worker-thread slots (FUN_14015ec70 starts one: a function, its argument and a thread handle, run by FUN_14015ed20), not the shake.

**#163, the sound-slot override (range 0x33).** FUN_1403db080 writes `bank × 1000 + id` at obj + (0xfe + slot) × 0xc. It forms that address with `LEA RAX,[RSI + 0xfe]`, `LEA RAX,[RAX + RAX*2]` and `[RBX + RAX*4]`.
- No other instruction in the code adds 0xfe that way.
- The `+ 0xbe8` operands found belong to another object class (FUN_1403fd4c0 … FUN_1403fd830, the object at DAT_142ae80a0). Its +0xbe8 is a sub-object handed to FUN_1403dd510 / FUN_1403dd280 / FUN_1403dd5a0, not this table.

## Findings

- Neither table is read by a fixed address or by the writer's own indexing. A reader, if there is one, reaches them through a pointer: the shake's cells through a data pointer or a structure base, the slot table through a slot's address taken elsewhere.
- The shake's cells also have no data reference: Ghidra's references to 0x140abc618 … 0x140abc624 are only the four writes (`r25v.txt`). [I] The PC build may write the shake and never read it (a PS2 leftover), or it reads it through a base Ghidra did not resolve. A watch on the cells in the running game would tell.

## Checks

| Check | Result |
| --- | --- |
| Whole-code instruction search | PASS (done; no reader) |
| Data-reference search on the shake's cells | PASS (only the writes) |
| Live watch on the cells | NOT RUN |

## Verdict

PASS as a negative finding: no direct reader exists. Both stay unbuilt.

## Next

#61: whether the PS2 code reads the shake (the decomp's camera). #163: the sound player's callers that take an object and a slot.
