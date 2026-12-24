# T443 — Zexion's book: how it starts, its menu art and Turn in the room

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("start making all
reaction commands on enemies first then bosses 1:1 using ghidra"; "continue with per-boss work":
Zexion first); follows T440–T442. Gate: combat and HUD (P19/P20 work); no gameplay gate moves.
Prerequisites: T439 (deck rows), T440 (object menu art). Build: local `main` at `b461b3e` plus
this change, built in a private clone; package 0.1.2, Rust 1.99.0 Windows MSVC, release for the
runs. Source: the selected Steam KH2FM build 15194255, validated at each run; the install was only
read. Plain headless Ghidra (FUN_140432b00, FUN_1403cf830, a string search); no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`out/x25`, `x26`,
`out/str1.txt`, `reach.py`, runs `hb34D`, `hb34E`, `hb34F`, `hb34G` with its captures).

## What the script and the executable do

Zexion's (B_EX370) book is function L2290 of his script: a white-in, `obj_hook_command_image` (the
menu wears his own `comd` art, T440), then two threads, one of which offers Turn (714) on record 1
every tick while the book holds; at the end `obj_reset_command_image`. Two routes reach it:

- his OBJ_ATTACK trigger (15) when an attack whose +0x18 (FUN_140432b00; the id FUN_1403cf830 was
  given) is 2004 reaches a player object; no installed motion set or script makes attack 2004, so
  this route does not fire in this build;
- his `dic` act (L20900), which his AI never chose in the tours.

`success_capture` is registered in his act table and started nowhere (the string is not in the
executable either). The book's four rows come from his `command_override_top` (T439).

## Changes

| Change | Where |
|---|---|
| The HUD logs when it wears an object's own `comd` sheet (`menu_object_skin`) | `test_room.rs` |

## Runs

| Run | Result |
|---|---|
| `hb34E` (`KH2RW_TOUR_ACTS=dic`, every 900 ticks) | Turn (714) offered from tick 301 and taken on every press (record 1 outranks the held command, so it can be mashed) |
| `hb34F` | `menu_object_skin` object 2427 worn from tick 301 |
| `hb34G` (captures kept) | tick 601: the menu in Zexion's art with his rows Dupe, Wealth, Delusion and Mirage, Turn on Triangle |
| `hb34D` (`atk_dic_start` forced) | that act did not start (it never ran as an action) [U] |

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS (tests unchanged: a log line only) |
| `cargo build --locked --release -p main` | PASS |

## Uncertainty

- Nothing was compared with the installed game running.
- Which route the original takes into the book (the 2004 attack or the `dic` act) is not settled;
  the rewrite runs both as the script has them.
- The book rows' picks were not exercised (the tour holds Attack while a command shows).

## Verdict

PARTIAL. Zexion's book opens, wears his menu art and offers Turn in the room once its act runs;
reaching that act in his own fight is open.
