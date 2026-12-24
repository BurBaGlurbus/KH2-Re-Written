# T1000 — Crowd members write depth (#186)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1000 |
| **Gate** | G-EFFECT, no gate advanced |
| **Owner** | Claude (enemies thread, 2026-11-26) |
| **Prerequisites** | T501, T620, T643 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/enemies-1000` off local main `919db751` |

## What the original does

From T643's reading of the program 203 draw (FUN_1404d7ed0 → FUN_1404ae220):
- a group whose parameter byte +0xb is 0xff sets draw flag 0x100;
- FUN_1404ae220 then hangs the depth-writing ZBUF (DAT_142b1f190, ZMSK clear) on the packet instead of DAT_142b1f100 (ZMSK set), unless the packet carries flag 0x10 (depth test off), which the program 203 flags never do;
- with more than 1000 records and every group 0xff, the batch path (FUN_1404d7b80) takes the same depth-writing ZBUF;
- FUN_1404733d0 writes depth for the pixels the alpha test keeps (TEST 0x7000d: alpha > 0).

So crowd members (and any program 203 point of such a group) hide the members behind them by distance. The rewrite tested depth but never wrote it, so overlapping members drew in list order.

## Changes

- `visual::effect_draw::EffectMaterial::depth_write` with a pipeline key (`EffectKey`): the effect pipeline writes depth when set. `writing_depth(on)` sets it.
- `fx_host::BatchKey::depth_write`: depth-writing quads batch apart from the rest.
- `effect::prize::Prize::writes_depth(group)`.
- `test_room::drive_fx`: every program 203 point (prizes, Balloon Bounce prizes, Struggle orbs, the area's crowds, a limit's shot pool) goes to the depth-writing list when its group's byte is 0xff (`Points`). The `crowd_draw` log line gains `depth_writing`.
- `cutscene::fx`: the event crowds (CROWD_EVENT) split the same way.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main -p visual -p effect --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Hollow Bastion crowd tour (`crowd-hb17.json`, `--crowd-tour`, `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_CROWD_SWEEP=1 KH2RW_TOUR_CROWD_END=600`, 600 frames, captures 120/240/330/450), base build vs this build | PASS: all of the M_EX760 crowd's quads write depth (`depth_writing` 612-618 of 612-618 each tick); in the captures the near members now cover the ones behind them, where before back members drew over front ones |
| Land of Dragons ending crowd (mu09 118, six 0xff groups by T643's log) | NOT RUN (build level only) |
| Prizes and orbs: whether PRIZE / PRIZE_PO / PRIZE_TT groups are 0xff | NOT RUN |
| Side by side with the installed game | NOT RUN |

Run outputs: `%USERPROFILE%\kh2-issues-out\enemies-1000\run1.sh`, `hb17-base\`, `hb17-new\` with their `.jsonl` logs.

## Uncertainty

- [I] Bevy draws the transparent phase per mesh, sorted by distance; inside one crowd mesh the quads keep the pool's order, as the original's per-record draws do. A depth-writing crowd mesh can now hide transparent effects drawn after it that stand behind it, as the original's ZBUF write does.

## Verdict

PASS for the field crowd; the event crowd is PASS at build level only.

## Next

#186: a frame-cost check against the original; a tour of the other crowd areas.
