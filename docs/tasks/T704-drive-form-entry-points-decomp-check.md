# T704 — Drive form entry points checked against the PS2 decomp's names

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, briefed by the project coordinator for burba (five decomp-guided briefs; T704 is Drive
forms and Limit Form, kept to entry points because another thread owns Drive forms work). Gate: development of the
test room's Drive forms; no final gate is inferred. Prerequisites: T108, T113, T560, T573. Build identity: local
`main` at `26d78e2b` plus this change, package 0.1.2, Rust 1.99.0 Windows MSVC, own `CARGO_TARGET_DIR`. Source:
no game run; the Steam exe was only read through plain Ghidra 12.1.4 headless (`analyzeHeadless`, read-only project
copies `ghidra-kh2-c4` and `ghidra-kh2-c5`); the Ghidra MCP was not used.

The zcroker/kh2 PS2 decomp (see [the tool notes](../research/tool-prerequisites.md)) was used only to find routines
by their mangled C++ names (`YS::SHEET`, `YS::FORM_LEVEL`, `YS::CHANGEFORM`, `YS::COMMAND_ELEM`, `YS::PROGRESS`,
`YS::MAGIC`, `YS::PARTY`, `YS::FORMRAM`). Its trap names, the header-only method names and its addresses were not
trusted; no decomp code or address is in this change. Every behaviour below is the PC exe's.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\decomp-guided-20261114\t704\`
(`gh.cmd`, `logs\`, `out\d1..d3\` decompiles, `out\flag_calls.txt`, `out\op_8aa.txt`). Check logs:
`.local\drive-entry-review\` in the checkout (ignored).

## Entry points

Each decomp routine was matched to its PC counterpart by control flow, then the PC body was compared with ours.

| Decomp name | What it does | PC | Ours | Status |
|---|---|---|---|---|
| `SHEET::change_form` | enter a form: HP and MP refilled, MP charge cancelled, Antiform's bars from SSTM +0x8c − 2, then the gauge entry | FUN_1403c17c0 | `drive::Gauge::enter_form`, `drive_room::finish_change` | matches |
| `SHEET::start_drive` | gauge mode, bars = level + 3, time = bars × SSTM +0x68 | FUN_1403c2740 | `Gauge::enter_form` / `enter_summon` | matches |
| `SHEET::set_form` / `FORMRAM` | the active form's save record | FUN_1403a1410 | `forms::Forms::record` | matches |
| `FORMRAM::set_ability` | add an ability to a form record | FUN_1403a1680 | `forms::FormRecord::add_ability` | **fixed**: empty is low 15 bits 0, always stored equipped |
| `FORM_LEVEL::CheckMaster` | Master's EXP only while in form 4 | FUN_1403e8760 | `prize_room` orb pickup → `drive_room::add_form_exp` | matches |
| (header-only) `CheckBrave`, `CheckWisdomAndFinal`, `CheckLimit` | Valor hit, Wisdom/Final kill, Limit command EXP | FUN_1403e86b0, FUN_1403e8780, FUN_1403e8730 | `forms::kill_exp`, `LIMIT_EXP_COMMANDS`, the hit paths | matches |
| (header-only) `FORM_LEVEL::AddExp` | EXP, level loop to the cap, growth swaps | FUN_1403e8380 | `Forms::add_exp` | matches |
| `COMMAND_ELEM::is_disable_form` | command's +0x2c bit for the form, through the +2 chain | FUN_1403b6cb0 | `reaction_command::form_masked`, `DriveRoom::masked` | matches |
| (header-only) `COMMAND_MENU::CanDrive` | Drive command colour | FUN_140401d60 case 4 | `forms::DriveCheck`, `DriveRoom::selectable` | matches but for one term (open) |
| Drive gain of damage taken (in `YS::PARTY`) | Damage Drive | FUN_1403a85f0 → FUN_1403a9cf0 | `Gauge::damaged` | **fixed**: MP-charge ×2 × Drive Boost now applies |
| `CHANGEFORM::CanCaptureForm`, capture traps | Luxord's capture form 0xc | — | trap forwarded, no host answer | not present (outside this brief) |
| `PROGRESS::CanDrive` | story-flag Drive gate | not found | — | can't verify |
| `MAGIC::MpDrive*`, `SHEET::mpdrive` | per-spell disable and MP Charge start ("MP drive" is MP Charge) | — | `magic::Mp` | not a Drive form entry point |
| `PARTY::is_drive_berserk` | an ability bit while MP charges (Berserk Charge) | — | — | not a Drive form entry point |
| `dk::GAUGE_PLAYER` drive methods | HUD gauge digit and locked state | — | `Gauge::form_digit` | not compared in detail |
| Antiform / forced Final roll | — (no decomp name) | FUN_140421d60 | `Forms::roll` | can't verify by decomp (PC-traced) |
| Party absorb | — (no decomp name) | FUN_140400b20 | `forms::absorbs`, `drive_room::start_change` | matches (PC checked) |
| Revert at time 0 | — (header-only `CHANGEFORM::End`) | FUN_140404a40 | `drive_room::tick` | matches (PC checked) |
| Gauge payment | — | FUN_1403c2780 | `Gauge::pay` | matches (PC checked) |
| Limit Form entry | same as `change_form` (form 3); no Limit Form name | FUN_1403c17c0, FUN_1403d88e0 | `limit_form`, `DriveRoom::limit_rows` | can't verify by decomp |

## Changes

- `player::drive::Gauge::damaged` takes the MP-charge state and Drive Boost. FUN_1403a85f0 hands the damage share to
  the common gain FUN_1403a9cf0, which multiplies by SSTM +0x78 (2.0) × Drive Boost while FUN_1403c1d10 (stats
  +0x1c0 > 0) holds; ours passed "not charging". The three callers (`boss`, `enemy_battle_hits`, `room_enemy`) pass
  `mp.charging()` and `abilities.drive_boost`. The PS2 build instead skips this gain during a charge; the PC wins.
- `player::forms::FormRecord::add_ability` follows FUN_1403a1680: a slot whose low 15 bits are 0 is free (a bare
  0x8000 counts as empty) and the stored id always has bit 15 set. Ours matched only a 0 slot and stored the id as
  given, so a plrp starting id without bit 15 went in unequipped.
- Tests: `hits_gain_by_drain_with_zako_and_charge_factors` gains the charged case;
  `an_added_form_ability_is_equipped_in_the_first_free_slot` is new.

## Checks

The shared checkout held other threads' uncommitted edits (one of them in `boss.rs`), so the checks ran on a
private export of `HEAD` with only this change's hunks applied.

- `cargo fmt --all --check`: PASS.
- `cargo clippy -p player -p main --all-targets --locked -- -D warnings`: PASS. (On the shared checkout it failed
  in another thread's uncommitted `enemy_target.rs`, `needless_lifetimes`; not this change.)
- `cargo test -p player --locked`: PASS, 375 tests.
- `cargo test -p main --locked --lib`: PASS, 313 passed, 1 ignored (the first try ended in a rustc
  crash, `STATUS_STACK_BUFFER_OVERRUN`, while building the dependency `bevy_sprite`; the rerun with `-j 4` passed).
- Workspace-wide `cargo test` / `cargo build` and the 180-frame smoke: NOT RUN (two crates touched; short runs).
- No game run: the changed rules are not seen in play.

## Uncertainty and open items

- FUN_140401d60 case 4 also greys Drive when the player's handle at +0xc resolves to an object whose +0xc bit 5 is
  set (the same bit FUN_1403d88e0 reads for limits). `DriveCheck` has no such term; what sets the bit is not traced,
  so it was not added.
- No PC routine pairs story flags 0x817 and 0x8aa the way the PS2 `PROGRESS::CanDrive` does: the flag reader
  FUN_14039a980 is called with 0x817 only beside 0x849 (two menu routines), and 0x8aa is never an immediate. The PC
  may read it through a table; not traced.
- `drive_room::execute` still fills `RollContext` with fixed values (`area_anti` 1, `final_story` false,
  `disabled` false); `DriveCheck`'s `limit_barred` and `locked` are false. These are plumbing gaps, not entry-point
  differences, and belong to the Drive forms thread.
- Whether any plrp form starting id lacks bit 15 (so whether the ability fix changes a starting form) was not
  checked against the data.
- Nothing was compared with the installed game.

## Verdict

PARTIAL. Of the decomp's Drive entry points, the form entry, gauge entry, form record, form EXP sources and level
loop, form command mask, absorb, payment and time-out revert match the PC exe; two differences were found in the PC
exe and fixed (the damage-taken gain during an MP charge and the form ability add). The Drive command's +0xc bit 5
term and the story-flag Drive gate stay open, the Antiform roll and Limit Form have no decomp counterpart to
compare, and nothing was compared with the installed game.

## Next

Trace the +0xc bit 5 gate and the PC's Drive story gate; feed the roll's area multiplier and story flag from the
area and save state (Drive forms thread).
