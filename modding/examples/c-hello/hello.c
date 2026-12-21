/* C hello: a code mod written in C. It logs a line when it starts and draws
 * one line of text on the HUD each tick, with nothing but the raw host API
 * (modding/c/kh2mod.h): no SDK, no C library.
 *
 * Example code mod for Kingdom Hearts II Re:Written (Apache-2.0). Terms for
 * every code mod: docs/modding/MOD-TERMS.md (open source, always free).
 * How it is built and what the ABI is: docs/modding/other-languages.md.
 */
#include "kh2mod.h"

/* A text literal as the two arguments the host takes for text: a pointer to
 * UTF-8 bytes and their count (the literal's closing 0 is not counted). */
#define TEXT(literal) (const uint8_t *)(literal), (int32_t)(sizeof(literal) - 1)

/* Log levels (docs/modding/api-reference.md, `log`). */
#define LOG_INFO 1

/* Ticks since the mod started. A module is never entered twice at once, so a
 * plain static is the mod's state; it lives in the module's own memory. */
static uint32_t ticks;

/* The host API this module was built for. The game checks it as it checks
 * mod.json's "api": only another major version is refused. */
KH2_EXPORT(kh2_api) int32_t kh2_api(void) {
    return KH2_API_PACKED;
}

/* Once, before the first tick. 0: run. */
KH2_EXPORT(kh2_init) int32_t kh2_init(void) {
    kh2_log(LOG_INFO, TEXT("Hello from a code mod written in C"));
    return 0;
}

/* 60 times a second. The HUD list is replaced each tick, so draw every tick. */
KH2_EXPORT(kh2_tick) void kh2_tick(void) {
    /* White, fading in over the first second: 0xRRGGBBAA. */
    uint32_t alpha = ticks < 60 ? ticks * 255 / 60 : 255;
    uint32_t rgba = 0xFFFFFF00u | alpha;
    ticks += 1;
    /* x, y, size, colour, align (0: starts at x), face (0: body), text. */
    kh2_hud_text(40.0f, 40.0f, 24.0f, (int32_t)rgba, 0.0f, 0, TEXT("Hello from C!"));
}
