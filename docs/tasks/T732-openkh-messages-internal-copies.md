# T732 — OpenKH mods: `kh2msg`, `internal` sources and the `copy` fallback

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-18. burba asked in the project thread, after T731's list of what is not applied: "make
everything compatible so it works as easy as 1 2 3". Read as: every method of an OpenKH mod should apply. This is
the first part; the tables (`listpatch`, `synthpatch`), room data (`spawnpoint`, `areadatascript`), `bdscript` and
the picture methods are still to do. Gate: none advanced; no game rule changes. Prerequisites: T731. Build identity:
local `main` at `8cf1e421`, package 0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM, read
only. Primary source: OpenKH at `41ac7b5fc542e92aa56b6b9b89973360877a5d96` (`OpenKh.Kh2/Messages/MsgSerializer.cs`,
`MsgSerializer.Text.cs`, `Internals/InternationalSystemEncode.cs`, `InternationalSystemDecode.cs`, `Msg.cs`;
`OpenKh.Patcher/PatcherProcessor.cs` `PatchKh2Msg`, `CopyFile`, `PatchFile`).

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`mods-msg`, the capture sets `msg-base`, `msg-mod`,
`msg-mod2`, `msg-heading.png`).

## Changes

- `source/data/src/message_write.rs` (new): `encode_text` (OpenKH's message syntax: characters, `{symbol}`,
  `{:command arguments}` with the patcher's command names, argument forms and icon names) to the International
  system bytes, using `message_text`'s character table; `patch_messages` (messages replaced or added by id, the
  file written in id order; OpenKH's sharing of equal tails between messages is not done); `message_id`.
- `source/data/src/mod_files.rs`: a mod's change to a file or BAR entry is a `Change`: `Replace`, `Bar`,
  `Messages`; `apply_change`. `Source::Installed`: one of the game's own files, read as installed through
  `probe_source::read_installed` (the session's source bound and admitted again for this reader, with every mod set
  aside on that thread).
- `source/main/src/mods/openkh.rs`: `kh2msg` at any level (Japanese and Turkish text left out), `type: internal`
  sources, a method the patcher does not know taken as `copy` (its own fallback).
- `docs/mods.md`, `NOTICE`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib mods_folder` (now also a message with a colour command and a tab encoded, a message file written, a message replaced and one added, an unknown character and command refused) | PASS (1 test) |
| A test mod's `kh2msg` in the game: the New Game window's heading reads "MODDED HEADING OK", HEADING in the mod's colour, through `binarc` on `msg/us/sys.bar` entry `sys` (`msg-mod/title-07` against `msg-base/title-07`) | PASS |
| The same mod with a `type: internal` copy of `menu/us/title.2ld` onto itself and an unknown method: the title loads the same, no file skipped, three files changed (`msg-mod2`) | PASS |
| Every installed message decoded and encoded back to the same bytes | NOT RUN: there is no writer of OpenKH's text syntax here to make the input |
| A published OpenKH mod | NOT RUN |

## Uncertainty

- The first try used id `0xc32e` (the id the rewrite's code names) and changed nothing: the game's reader matches
  ids on their low 15 bits and the file holds `0x432e`, so the new message was added after the old one. Mods use the
  file's ids, as OpenKH's tools show them; the guide says so.
- The character table is the one `message_text` took from OpenKH at an earlier pin (`7a3b945c`); it was not
  compared entry by entry with the table at `41ac7b5f`.
- `{:delayandfade}` is written with two bytes as OpenKH writes it; `data::message`'s reader gives that command no
  bytes (a difference T-records already note), so a message using it is not read back the same here.

Next: `listpatch`.
