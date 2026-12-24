# T985 — Cutscenes: scene sounds and voices wait out the picture's lag at low frame rates (#182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T985 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-27) |
| **Prerequisites** | T984 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-sync` off local main 0dea111b |

burba (2026-11-27, after T984): some cutscene sounds are still a little out of step, perhaps with the frame rate.

## What was checked

- **No slow drift.** The event clock runs on `Time<Virtual>` at 60 fixed ticks a second, 0.5 event frames each (`stage::step`). The mixer runs on the output device at 48 kHz. Both keep real time, and since T984 a long frame is caught up, not dropped.
- **A fixed offset that grows as the frame rate drops.** With `multi_threaded` on (`source/main/Cargo.toml`), Bevy renders a frame one frame after it is simulated, and the swap chain adds another. A picture reaches the screen about two frame times after the tick that started its sound. That sound reaches the speakers after the output's queue: 4 × 512 frames on Windows (waveOut), about 43 ms.
  - At 60 FPS the two are about equal.
  - At 30 FPS the picture is about 24 ms later than the sound, and at 20 FPS about 57 ms.

## Changes

- `audio::output_latency()`: the frames the output keeps queued (`winmm::QUEUED_FRAMES`, `cpal_device::QUEUED_FRAMES`) as seconds.
- `cutscene`:
  - voices and 0x2B sound records start when their frame is reached on the clock less `sound_delay`, which is 2 × the smoothed frame time − `output_latency()`, kept between 0 and 0.15 s;
  - the delay is logged once a second (`sound_delay`);
  - music cues and the ambient bed are not delayed.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p audio -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `sync-a` (hb:05:402@98, to frame 300, this PC at 60 FPS) | PASS: frame time 16.6–16.9 ms, delay 0, sounds at frames 0 and 295 as before |
| A run below 60 FPS | NOT RUN |
| Listening check against the original | NOT RUN |

## Uncertainty

- [I] The picture's lag is taken as two frame times. Vsync queueing and the system mixer's own latency are not measured.

## Verdict

PASS at build and run level. Whether it is the step burba hears is NOT RUN.
