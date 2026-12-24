# T1380 — Three-player party fixes: sends during loads, late ticks, missing poses

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1380 |
| **Gate** | none moved (code-mod host and presentation) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-16, to polish the party mode) |
| **Prerequisites** | T1372, T1374, T1379 |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `56edcda3` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): three-game runs `t3` to `t8` on one PC (`run-field.sh`, `THIRD=1`; host, `Guest_Riku`, `Guest_Kairi`), their logs and captures.

## What was wrong and what changed

1. **A crash on another player's motion this game has no pose for** (`t3`: both guests panicked in `room_sound::sora_sounds`, `no entry found for key`, while the host did reaction-command motions `Scripted(29249/29250)`). His sounds and dust are skipped for such a motion (T1379's step).
2. **Sends refused while a screen loads** (`t5`: 263 `net_send` refusals on the host). The 64-sends cap counted by the game's tick, which stands still while a room loads while the mod keeps ticking. It now counts by the mod's own tick (`Sockets::begin_tick` each tick). (The mod also now passes on only each seat's newest state per tick.)
3. **One slow frame turned the mod off** (`t6`: `kh2_tick at tick 218: it ran past its time` on a guest with three games on one PC; that guest then never followed the host). A tick past its time is now given 250 ms more once (wasmtime's epoch deadline callback), while fewer than 3 of the mod's last 600 ticks needed it; the log says so. An endless loop still stops on its first tick (`faults_turn_only_that_mod_off` unchanged). [rewrite design]
4. **Other players stayed shown after the mod turned off** (`t6` captures: a frozen gauge). A mod allowed `players` that turns off now clears the other players.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --locked` and the release build | PASS |
| `cargo test -p code_mods --locked` (net loopback test now covers the per-tick cap) | PASS (29) |
| `cargo clippy -p code_mods -p main --all-targets` (no findings in these files), rustfmt | PASS |
| Three whole games (`t8`): no refusals, no panics; the host's mod was given more time 3 times (one tick took 162 ms) and kept running; both guests followed the host from area 2 to 4 and 6 | PASS |
| Two PCs on a real LAN, four players | NOT RUN |

## Uncertainty

- `t7` stopped with the host still loading the world map with three games open on one PC (timeout); `t8`, the same run again, passed. Not traced.
- A mod that needs the extra time more than 3 times in 600 ticks is still turned off on the next late tick.

## Verdict

PASS at build, unit and three-game run level; real LAN and four players NOT RUN.

## Next task

Shared enemies, if the owner wants them.
