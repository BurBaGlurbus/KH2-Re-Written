# T1063 — Enemy reaction commands still open: traced and run

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba ("all enemy reaction commands", "EVERYTHING").
Gate: combat (P19 work); no gameplay gate moves. Prerequisites: T1060–T1062. Build: branch
`wt/enemy-react` (T1062) in the worktree `../KH2FinalRewrite-react`, release, with temporary
`eprintln!` probes that were removed before the commit. Source: the selected Steam KH2FM build
15194255, validated at each run; the install was only read. Script listings and runs in the
private folder `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\` (`lst/`, `runs/`); no Ghidra MCP.

No code changes; this records what each open command needs.

| Command | Finding | Run |
|---|---|---|
| Magnum Loader 309 Quick Blade | Offered and taken in its `atk_charge` (slot 203, group 5 frames 0..75), capture 252 played | `h1` |
| Gambler 323 / 312 | Its `atk_card` / `atk_dice` acts start but never reach slots 203 / 202 (the cards and dice are #163's open item) | `h1` |
| Lingering Will's deck (B_EX420, dc07 btl73) | The deck rows come from the thread at word 1430, started when his arrow (attack 1953 with hit callback 1245, made in TR16 for motion effect id 7 of slot 231, `atk_bow_single` / `atk_bow_fire`) hits Sora and captures him into 252 (`cap_arrow`); T448's guess of the bike acts was wrong. In the room the ten arrows of a run start at the arena origin and fly one fixed way, never near Sora, with or without Donald and Goofy (`KH2RW_PARTY=" "`); his own pose answers bone 188 (213 bones). Where the start point and the aim go wrong (the bone vector, `trap_vector_homing`'s 10° from his facing, or the facing) was not found [U] | `dc07B`, `dc07D`..`dc07H` |
| Merge 682 (B_EX400, hb33 btl148) | His OBJ_DAMAGE (TR6, word 2802) resets group 5 only when a finisher (original reaction 6/7/10/11) lands on one of the pair (unit argument 1 = 20 or 30) while the other is blown or in a damage motion; until then the script's own disable of group 5 wins over the blow motions' range-4 enable (FUN_1403ba550: script bits first, checked against FUN_1403f1fc0 / FUN_1403f1fe0). No run hit one while the other reeled | `hb33B`, `hb33D` |
| Xigbar 491 / 598 | No offer in a level-50 run | `eh10A` |
| Ranges 14 and 40 in Sora's press test (T1061) | Need the player crate's clip to keep them; BLOCKED here: another thread has uncommitted edits to `game/player/src/lib.rs` and `controller/commands.rs` in the main folder | — |

## Checks

- No code changed; fmt / clippy / tests NOT RUN for this record.

## Verdict

PARTIAL (traces). Magnum Loader's command works; Lingering Will's deck waits on his arrow's aim,
Merge on a run that hits the pair, Gambler on #163, the two ranges on the player crate.
