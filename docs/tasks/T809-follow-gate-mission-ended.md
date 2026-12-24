# T809 — Camera mode 6's follow gate shuts while a mission has ended (#53)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T809 |
| **Gate** | G-CAMERA, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 2) |
| **Prerequisites** | T670 (the gate), T701 (the mission's +4 bits as `MissionLife`) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): FUN_1403a8e90, FUN_1403a3a70 and FUN_1403bfa40 in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\g53\`.

## What the original does

Sora's follow gate FUN_1403a8e90 is FUN_1403a3a70() && FUN_1403d6560(obj). FUN_1403a3a70 answers no while a mission exists with its +4 bit 4 set: the bit its end sequences set (FUN_1403a41e0, FUN_1403a3800, the exit FUN_1404334f0 all set bits 2 and 4) and `trap_mission_return` clears (FUN_1403a3ec0). T670 called this "the mission record's flag bit 4"; it is the mission object's runtime word, not the record.

## Changes

- `room_simulate`: the gate is also shut while `MissionLife::exists && ending`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --locked` | PASS |
| A ledge hang after a mission's end in a run | NOT RUN |

## Uncertainty

- [U] FUN_1403bfa40's other terms (the per-type control-off bit array DAT_142a171e8 and +0x124 bit 21) are still not modelled.

## Verdict

PASS at build level.
