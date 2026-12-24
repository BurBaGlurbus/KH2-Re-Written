# T961 — An element's fade waits while its object is stopped (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T961 |
| **Gate** | G-EFFECT, no gate advanced |
| **Owner** | Claude (effects and crowds thread, 2026-11-27) |
| **Prerequisites** | T843, T960 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/effects-crowds` off local main `5a0a5b3d` |

## What the original does

Plain Ghidra 12.1.4, headless, read-only copy of the project:
- **FUN_1402be6a0** (an element's fade, the call behind `effect_fadeout` and FUN_1402c7300's flag 0x40 end): with frames > 0 it sets element +0xc bits 0x20001 and the rate +0x3c = (alpha +0x38 / frames) × DAT_140623c48. With 0 frames it ends the element at once (bit 0x10000, instance freed).
- **FUN_1402bd190** (the element manager's step), after the instance's own step (FUN_1402c28e0), and only while the element is not stopped (+0xc bit 22), not bit 26, and not under the global stop (DAT_142a11400 bit 5) unless the element's kind is 3:
  - alpha += rate × the frame time (DAT_140717480), clamped at 0;
  - while alpha > 0, it scales the instance colour's alpha (instance +0x3c) by it;
  - with bit 0x20000 and alpha ≤ 0, the element ends.
- The same function raises the instance's hold (FUN_1402c3590) when the element is stopped, bit 26, bit 21 or under the global stop.

So the fade ramp of a stopped object's element does not move: the element neither fades further nor ends until its object runs again.

The rewrite's `effect::Instance::fade_out` already models the ramp (level 1, step 1/(frames × 2)). It now waits while the instance is held, which the hosts set from the element's object's stop (`spell_fx` since T843, `drive_fx` since T960).

## Changes

- `effect::Instance::frame`: the fade level does not step while `held`.
- `Instance::held`'s note says it holds the start wait and the fade ramp.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main -p effect --all-targets --locked -- -D warnings`, `cargo build --locked --release -p main` | PASS |
| The T960 runs (hb08 fight, hb08 Drive tour) | PASS (no change): no object in them was stopped while its element faded |
| A stopped object's element seen mid-fade | NOT RUN (no unattended run stops an object while its element fades) |

## Uncertainty

- [I] While the ramp waits, the instance keeps its last alpha. Whether the original resets the instance colour each frame (which would show the element at full alpha while held) was not read.
- [I] The rewrite's hold comes only from the object's stop. Bit 26, bit 21 and the global stop are not modelled.
- [I] DAT_140623c48 and DAT_140717480 were not read. The step of 1/(frames × 2) per game frame is the rewrite's earlier reading.

## Verdict

PASS at build level; the held fade is NOT RUN.

## Next

Read who resets the instance colour (+0x30) each frame, and what sets element bit 26.
