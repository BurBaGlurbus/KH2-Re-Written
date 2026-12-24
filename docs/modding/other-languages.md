<h1 align="center">Code mods in C and other languages</h1>

<p align="center">
  <b>What a module has to be, a C header for the whole host API, and a small mod in C.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="cookbook.md">Cookbook</a> ·
  <a href="api-reference.md">API reference</a> ·
  <a href="testing.md">Testing</a> ·
  <a href="publishing.md">Publishing</a> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

A code mod is a WebAssembly module. The game does not care what language made it: it
looks at what the module imports and exports, and nothing else. This page says what a
module has to be, gives a C header for the whole host API, and builds a small mod in C.

**The Rust SDK is still the supported, safe way to write a code mod**
([tutorial.md](tutorial.md)). It checks arguments, owns the buffers and turns the game's
blocks of bytes into types. The C header is raw: declarations and a few constants, no
wrappers and no checks. Use it when you want another language enough to do that work
yourself. The [terms](MOD-TERMS.md) are the same in every language: open source, always
free, no game files.

## What a module has to be (the ABI)

| Thing | Rule |
| --- | --- |
| Target | 32-bit WebAssembly with nothing under it: `wasm32-unknown-unknown` (Zig calls it `wasm32-freestanding`). No WASI, no Emscripten, no threads. |
| Imports | Functions of module `kh2` only, by the names and types of [api-reference.md](api-reference.md). A module that imports anything else (`env`, `wasi_snapshot_preview1`, ...) is not run. Only the functions a module really calls should be imported: each one's group must be in `mod.json` `"permissions"`. |
| Types | `i32`, `i64` and `f32` only. A pointer is an `i32`, a boolean an `i32` 0 or 1, a colour an `i32` holding `0xRRGGBBAA`. A function imported with other types than the game's is refused, with its name. |
| Memory | The module's own linear memory, exported as `memory`. One memory of its own, not imported. It may grow up to `limits.memory_mb` (256 MiB unless `mod.json` asks for more). |
| Pointers | Offsets into that memory. A pointer and length that reach outside it **trap**: the mod is turned off for the session. |
| Byte order | Little-endian, as WebAssembly's memory is. The blocks the reference lays out by offset (`event_next`'s 32 bytes, `enemy_get`'s, ...) are read and written that way. |
| Text in | UTF-8 bytes as a pointer and a length. No 0 at the end is needed or looked for. |
| Text and lists out | The mod gives a buffer and its size (`out`, `cap`). The function writes no more than `cap` and returns the full length, so a result above `cap` means "call again with a bigger buffer". |
| Fixed blocks out | The mod gives a pointer to room for the whole block (3 `f32` for a position, 16 for a matrix, 32 bytes for an event, as the reference says for each function). |
| Who allocates | Always the mod. The game never allocates in the mod's memory and calls no allocator of the mod's; it only reads and writes where the mod points. |
| Return codes | 0, a count or an id on success. `-1` bad argument, `-2` not available now, `-3` past a limit, `-4` not there, `-5` input/output failed. The reference's [Return values](api-reference.md#return-values) says which reads give 1 and which 0. |

What the module exports, each by exactly this name:

| Export | Type | |
| --- | --- | --- |
| `memory` | memory | Required. |
| `kh2_tick` | `() -> ()` | Required. Called 60 times a second. |
| `kh2_init` | `() -> i32` | Optional. Once before the first tick. Return 0 to run. |
| `kh2_stop` | `() -> ()` | Optional. When the game closes or reads the mods again. |
| `kh2_api` | `() -> i32` | Optional. The host API the module was built for, `major << 16 \| minor` (1.19 is `0x10013`). |

When each is called, and the time each has, is in
[What the mod exports](api-reference.md#what-the-mod-exports). The game calls nothing
else. If the module has a WebAssembly start function it runs as the game loads the
module, before `kh2_api` and `kh2_init` and inside `kh2_init`'s time; anything else a
language needs run first has to be called from `kh2_init`. An optional export with the
wrong type is treated as missing: a `kh2_init` that returns nothing is never called.

A module is never entered twice at once: an export is not called while another is
running, so a mod's state can be plain globals.

## The C header

[`modding/c/kh2mod.h`](../../modding/c/kh2mod.h) declares every host function for C and
C++, grouped as the SDK's `sys.rs` groups them. It needs clang (the import and export
attributes are clang's) and nothing but `<stdint.h>`.

- A function `name` of the reference is `kh2_name` in C, because C's own library
  already has a `log` and a `bind`. The name the game sees is the plain one.
- `KH2_API_MAJOR`, `KH2_API_MINOR` and `KH2_API_PACKED` (what `kh2_api` returns).
- `KH2_ERR_ARG`, `KH2_ERR_NONE`, `KH2_ERR_LIMIT`, `KH2_ERR_MISSING`, `KH2_ERR_IO`: the
  return codes -1 to -5.
- `KH2_EXPORT(name)`: put it before a function the game calls.
- A `/* 1.N */` above a function is the host API it came in, carried over from
  `sys.rs`. The reference marks every function added after 1.0 and is what to go by for
  `mod.json`'s `"api"`.

The header is written by a script from `modding/sdk/src/sys.rs`, so it has what the Rust
SDK has. Do not edit it. After `sys.rs` changes:

```powershell
python tools/modding_c_header.py            # writes modding/c/kh2mod.h
python tools/modding_c_header.py --check    # exit 1 when the header is out of date
```

The script stops with the file and line when `sys.rs` has something it does not
understand, and writes nothing.

## Build the C example

[`modding/examples/c-hello`](../../modding/examples/c-hello) logs a line when it starts
and draws one line of text each tick: `hello.c`, `mod.json` and `build.ps1`.

You need clang with the WebAssembly target and its linker `wasm-ld` (LLVM's own releases
have both). No C library is used.

```powershell
cd modding\examples\c-hello
.\build.ps1                                  # out\c-hello\ and out\c-hello.kh2mod
.\build.ps1 -Install "<game mods folder>"    # also copies it there as a folder mod
```

The build is one command, the same on Linux and macOS:

```
clang --target=wasm32-unknown-unknown -O2 -nostdlib -I ../../c -Wl,--no-entry -o mod.wasm hello.c
```

| Part | Why |
| --- | --- |
| `--target=wasm32-unknown-unknown` | WebAssembly with no system under it. |
| `-nostdlib` | No C library and no start files: this target has none. |
| `-Wl,--no-entry` | A mod has no `main`; the game calls its exports. |
| `KH2_EXPORT(kh2_tick)` in the source | What exports each function the game calls. The linker exports the memory as `memory` by itself. |

Do not pass `--allow-undefined`. With it a function the linker cannot find becomes an
import from `env`, and the game refuses the module. Without it the linker names the
function, which is what you want to know.

A mod is a folder (or a `.kh2mod`, which is that folder as a ZIP) holding `mod.json` and
the module under the name `mod.json`'s `"code"` gives, here `mod.wasm`, with `logo.png`
and the `assets\`, `files\` and `create\` folders when the mod has them. `pack.ps1`
builds with cargo, so it cannot build a C mod; `build.ps1` lays the same folder out
itself. Test it as any code mod ([testing.md](testing.md)): Shift+R in the game reads the
mods again, and the Mods screen says whether it runs.

To look at a built module:

```powershell
python tools/modding_c_header.py --wasm modding\examples\c-hello\out\c-hello\mod.wasm
```

lists its imports and exports, and says what the game would refuse: an import that is
not a host function, one with other types than the header's, a missing `memory` or
`kh2_tick`. `build.ps1` runs it when Python is there. The game's own check of a whole mod
is `mod_compat_check` ([compatibility.md](compatibility.md)).

### With no C library

- There is no `malloc`, `printf`, `strlen` or `memcpy`. Keep state in statics and fixed
  arrays, or write the few functions you need. A compiler may itself call `memcpy` or
  `memset` for a large copy or a cleared array; the linker then asks for it, and you
  supply it.
- Text for the game is bytes and a count. `hello.c` has a macro that turns a literal
  into both arguments; a `char *` has to be cast to `const uint8_t *`.
- The stack is small by default (the linker's choice, 64 KiB with `wasm-ld`); ask the
  linker for more before putting big arrays on it.
- For more memory than the module starts with, grow it (`memory.grow`; clang has
  `__builtin_wasm_memory_grow`) and manage it yourself, under `limits.memory_mb`.
- A crash has no message of its own. A trap turns the mod off and the game's log says
  where; log what you need with `kh2_log` before it.

## Other languages

Nothing in this section has been built and run with the game. It is what the rules above
ask of each language; check a first build with `--wasm` as above.

**C++.** The header has `extern "C"` guards. `KH2_EXPORT` gives a function its export
name whatever its C++ name is. Build as for C, without exceptions and run-time type
information (`-fno-exceptions -fno-rtti`), and without the C++ standard library: it
needs a C library and a system, and a module that imports either is not run. The game
runs no constructors for you beyond the module's start function, so see what your
toolchain does with global objects before relying on them.

**Zig.** Target `wasm32-freestanding`. Declare what you use as imports from `kh2` (Zig's
`extern "kh2" fn`), with the reference's types: `i32`, `i64`, `f32`, and a pointer for
each pointer. Export `kh2_tick` and the others with `export fn`. Build a module with no
entry point that keeps those exports; the flags for that have changed between Zig
versions, so look them up for yours. Zig slices are a pointer and a length already,
which is what the game takes for text.

**AssemblyScript.** Declare imports with `@external("kh2", "name")` and export the four
functions by name. Three things follow from the rules above. Its strings are UTF-16:
encode to UTF-8 and pass the bytes' pointer and length. It imports `env.abort` unless
told otherwise, and the game refuses that import, so replace `abort`. And pass pointers
into the module's memory that stay valid for the call (a managed object can move or be
freed; the game only reads and writes during the call).

**Anything else** that can produce a `wasm32` module with no system imports works the
same way: import from `kh2`, export `memory` and `kh2_tick`. A language whose runtime
insists on WASI, on JavaScript glue or on threads does not fit.

Whatever the language, `mod.json` is the same: `"code"`, `"api"`, `"permissions"`,
`"license"` and `"source"` ([compatibility.md](compatibility.md), and
[mod.schema.json](mod.schema.json)).
