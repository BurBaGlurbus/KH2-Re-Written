# T843 — A stopped object's effect element: what stops and what keeps stepping (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T843 |
| **Gate** | G-EFFECT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 20) |
| **Prerequisites** | T645 (bound elements: hidden and stopped objects, the muted sound) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125o` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r20a`: FUN_1402be1c0 (the stop: element +0xc bit 22), FUN_1402c58f0, FUN_1402be840;
- `r20b.txt`, `r20c.txt`: the bit's readers in 0x1402b0000..0x1402d0000;
- `r20d`: FUN_1402bd190, the element manager's pass, and FUN_1402bd730;
- `r20e`: FUN_1402c3590 (instance +0xc1);
- `r20f`: FUN_1402c28e0, the instance step.

## What the original does

- FUN_1403baad0 → FUN_1402be1c0 sets an element's +0xc bit 22 while its object is stopped.
- Each frame FUN_1402bd190 hands the instance a hold flag (FUN_1402c3590: instance +0xc1). The flag is set when bit 22, bit 26 or bit 21 is set, or when DAT_142a11400 bit 5 is set and the element is not type 3. With the same bits it also skips the element's +0x38 += +0x3c × frame time ramp. Then it steps the instance (FUN_1402c28e0) as usual.
- In FUN_1402c28e0 the hold flag only stops the start wait (+0xbc) from counting down. An instance that has started keeps stepping its frames.
- FUN_1402bd730 skips the elements with bit 22 in its own pass.
- The element's sound is muted (T645).

So a stopped object's element does not stop: one still waiting to start waits, and one running goes on.

## Changes

- `effect::Instance::held` (+0xc1): while set, the start wait does not count down.
- `spell_fx` sets it from the bound object's stop each frame.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p effect -p main --all-targets --locked -- -D warnings` | PASS |
| A run with a stopped object's waiting element | NOT RUN (no tour stops an object with an element waiting) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The element's +0x38 / +0x3c ramp (held while stopped) is not modelled in the rewrite, so nothing else holds. Bits 21 and 26 and DAT_142a11400 bit 5 are not set here.
- What FUN_1402bd730's pass does for the elements it walks is not traced.

## Verdict

PASS by reading: #156's question on a stopped object's element stepping is answered, and the start wait holds.

## Next

#156: the black-tint stop's map parts, unbound script effects, the drive presenter's bound effects, Final Xemnas's object camera.
