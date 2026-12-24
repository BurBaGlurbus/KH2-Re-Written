# T735 — OpenKH mods: `areadatascript`, `bdscript`, `imgd` / `imgz` / `fac`; Lua stated as out of reach

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. Last part of burba's "make everything compatible so it works as easy as 1 2 3" (T732 to T734 before it), on branch `wt/openkh-mods`. Gate: none advanced; no game rule changes: game data is changed only by a mod the player turned on. Prerequisites: T734. Build identity: `wt/openkh-mods` at `a9c6ab20`, package 0.1.2, Rust 1.99.0.

Source: the owner's Steam KH2FM, read only. Primary source: OpenKH at `41ac7b5fc542e92aa56b6b9b89973360877a5d96`: `OpenKh.Kh2/Ard/AreaDataScript.cs`; `OpenKh.Command.Bdxio` (`Antlr4/BdxScript.g4`, `Utils/BdxEncoder.cs`, `Utils/BdxAsciiModel.cs`, `Models/BdxHeader.cs`, `Models/BdxInstruction.cs`, `Models/BdxInstructionDescs.cs`); `OpenKh.Imaging/PngImage.cs`, `OpenKh.Kh2/{Imgd,Imgd.Create,Imgz}.cs`, `OpenKh.Kh2/Ps2.{Reform4,Reform8,Reform32,Repl,Utility}.cs`; `OpenKh.Patcher/PatcherProcessor.cs` (`PatchAreaDataScript`, `PatchBdscript`, `CreateImageImd`, `PatchImageImz`, the `fac` arm), `docs/tool/GUI.ModsManager/creatingMods.md`.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`dump-ard`, `dump-ard2`: the entries of 48 areas;
`dump-obj`: 19 enemy models; `dump-files`, `dump-files3`: `70landing.bar`, `10font.bar`, `menu/us/title.2ld`).

## Changes

- `source/data/src/area_script_write.rs` (new): OpenKH's spawn script text (`Program`, the 30 commands,
  `If Entrance` blocks with tab-indented commands, `AreaSettings` with its nine settings) compiled to the game's
  bytes; a script entry's programs with the same ids replaced, others added. `decompile` writes an entry back as
  that text, for checking.
- `source/data/src/bdscript_write.rs` (new): OpenKH's bdscript assembler: the YAML header between `---` lines
  (name, sizes, triggers), `section .text` / `.bss`, labels, `equ`, `db` / `dw` / `resb` / `resw` and the 72
  instructions (old names too), in OpenKH's three passes with its number rules. `disassemble` writes a script as
  text the assembler reads back, for checking.
- `source/data/src/imgd_write.rs` (new): PNG reading as OpenKH reads it (4- and 8-bit palette, 8-bit RGBA, not
  interlaced), IMGD writing (palettes in PS2 order with alpha halved, 4-bit pixel order, `isSwizzled` with the
  PS2 swizzles), an IMGD source rewritten as OpenKH rewrites it, IMGZ packs patched by place, `fac` on 0x800-byte
  steps. `picture` reads an IMGD back to what OpenKH's image classes give, for checking.
- `source/data/src/mod_files.rs`: `Change::Scripts`, `Change::Bdscript`, `Change::Pictures`.
- `source/main/src/mods/openkh.rs`: the five methods applied; only the other games' methods (`bbsarc`,
  `kh1ardresource`) are still counted as not built.
- Examples `area_script_roundtrip`, `bdscript_roundtrip`, `imgd_roundtrip`.
- `source/main/src/mods.rs`: the one mods test also compiles a room script program, assembles a script with a
  backward branch and makes an IMGD from a tiny palette PNG.
- `docs/mods.md` (the OpenKH table now lists every method as applied, and a section on why Lua mods cannot work
  here), `NOTICE`.

Differences from OpenKH that are this project's own: the programs, messages and IMGZ pictures a mod leaves alone
keep their bytes (OpenKH reads and writes them all again, and fails on a program with a command it does not
know); a script text with no `Program` line adds nothing (OpenKH adds an empty program 0); `%include` is refused
(OpenKH's patcher reads the file's name as its text, so it cannot work there either). OpenKH's own quirks are
kept so a mod comes out as OpenKH builds it: a float where a whole number is expected is refused, a negative
decimal `dw` keeps its low byte, a label in `dw` must be from -127 to 255, an `AreaSettings` whose bytes are not
whole words is counted short, a 32-bit picture's alpha is written as the PNG has it. The instruction name `seqz`
stands for code 0x105 only, as in OpenKH; the second code OpenKH also calls `seqz` (0x205) has to be written as
`dw`.

## Lua

OpenKH mods made of Lua scripts (`scripts/`, run by LuaBackend in the original game) read and write the original
exe's memory at its addresses. This rewrite is a different program, so those scripts cannot apply, and nothing
in a mod is ever run. This is stated in `docs/mods.md`; no attempt was made to support them.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p data -p main --all-targets --locked -- -D warnings` | PASS |
| `area_script_roundtrip`: all 114 type-13 script entries of 48 areas decompiled to OpenKH's text, compiled and put back byte for byte | PASS |
| `bdscript_roundtrip`: 34 installed AI scripts (15 area scripts, 19 enemies) disassembled and assembled back byte for byte | PASS |
| `imgd_roundtrip`: 62 of 63 installed pictures (IMGD entries of `70landing.bar` and `10font.bar`, the pictures of the title's IMGZ pack, swizzled and not) read as OpenKH hands them over and written back byte for byte; the other differs only in palette alphas above the PS2's 128, which OpenKH's own picture export clamps the same way | PASS |
| `cargo test -p main --locked --lib mods_folder` | PASS (1 test) |
| A mod using each method seen in the game | NOT RUN |
| OpenKH's own output for the same sources | NOT RUN: OpenKH was not run (no .NET SDK here) |
| A published OpenKH mod | NOT RUN |

## Uncertainty

- The writers are proven against the installed files through their own reverse (decompile, disassemble, read
  back), which shows the byte layouts; the text grammars are read from OpenKH's sources, not run against OpenKH.
- A PNG OpenKH refuses (16-bit, grey, RGB without alpha, interlaced) is refused here too, with a message.
- Whether a changed script or picture shows depends on this rewrite reading that file; not every file is read
  by the rewrite yet.

Next: try published OpenKH mods of each method in the game.
