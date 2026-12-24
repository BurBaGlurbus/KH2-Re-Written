# T480 — Puzzle pieces in the field (#185)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project coordinator (issue #185). Gate: field
objects and the Journal (P20/P24 work); no gameplay gate moves. Build: local `main` at `58415b5a` plus
this change, built in a private export of HEAD (the shared folder held other sessions' unfinished
work). Source: the selected Steam KH2FM build 15194255, validated at each run; the install was only
read. Plain Ghidra 12.1.4, headless, read-only project copy; no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-cmk\` (decompiles `out\d1`..`out\d4`,
the spawn scan `scan.txt`, runs `run-hb08b` and `hb08b.jsonl`).

## What the executable does

- The object factory FUN_1403df930 makes a YS::JIGSAWPIECE (FUN_14041b010) of every objentry of type
  0x18. The only one is F_EX260 (2440): it names no motion set and its archive holds no texture, so
  its look is its own effect 0.
- Init FUN_14041b1a0: the piece's `15jigsaw.bin` row is the first with this world, room and object
  argument 1 (FUN_1403e72c0). An owned piece removes itself at once; otherwise effect 0 starts.
- Per tick FUN_14041b070, while Sora can act (FUN_1403ba720): with `d` = Sora less the piece (engine
  frame, +Y down), `|d.y − 50| ≤ 90` and the flat length of `d` ≤ 80 take the piece. The owned bit is
  set (FUN_1403e7570: bit `piece & 31` of word `(piece >> 5) + puzzle·2` of save+0x24a0), the piece's
  name goes to the prize window (FUN_1403ad9a0 → FUN_1401595d0), effect 0 fades over 8 frames
  (FUN_1402be6a0, DAT_140623bac), effect 1 plays, and the piece removes itself.
- The native `jigsaw_get` (table 1, index 364, FUN_140431820; found at 0x140756a30 in the native table)
  sets the owned bit of `(puzzle, piece)` and nothing else.
- The spawn scan of every `ard/us/*.ard` finds pieces in 80+ areas, all in each area's `m_22` set; in
  hb08 map programs 0, 1, 52, 163, 165, 166 and 179 load it.

## What changed

- `source/main/src/pieces.rs`: the piece object, its row lookup and the reach test, with unit tests.
- `source/main/src/area.rs`: `15jigsaw.bin` is read once; each area builds its pieces from its spawns.
- `source/main/src/test_room/piece.rs`: init, the take, the effects, the owned set the Journal reads,
  the prize-window text, and `--piece-tour <dir>`. `test_room.rs` wires it beside the chests.
- `jigsaw_get` (1:364) is a service trap in `enemy::traps::service`; the host sets the piece owned.

## Checks

- `cargo fmt --all --check`, and `cargo clippy` / `cargo test` for `main` and `enemy`: PASS for these
  files (other sessions' unfinished code in the shared folder failed clippy in `visual`; not mine).
- `--piece-tour` in hb08 (`area-hb08-01.json`): the piece (puzzle 2, piece 6) is listed at its place,
  its effect stands, and Sora takes it at tick 59; the capture at tick 80 shows the take effect and
  "Obtained Duality Puzzle Piece". [Tour aid] The tour holds Sora at the height window's centre.

## Not run

Opening the Journal after the take in the same run (the owned set is the one the Puzzles pages read);
`jigsaw_get` from a real script; the FUN_1403ba720 flag bits are taken to be Sora's KO [I].

## Verdict

PASS for the trace and the field take in hb08; the Journal after a field take and play by hand are NOT
RUN.
