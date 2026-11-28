"""Writes the samples' tiny code mod modules (mod.wasm), byte by byte.

The samples need a WebAssembly module each, and building one with the SDK
needs Rust's wasm32 target; these are a few dozen bytes written here
instead, so the compatibility check runs anywhere. Each module's text form
is in the comment above it. Run from anywhere:

    python modding/samples/make_wasm.py

The files are synthetic: no game data, nothing built from another program.
"""

from pathlib import Path

HERE = Path(__file__).resolve().parent

I32, I64 = 0x7F, 0x7E


def leb(n: int) -> bytes:
    """Unsigned LEB128."""
    out = bytearray()
    while True:
        byte = n & 0x7F
        n >>= 7
        if n:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def sleb(n: int) -> bytes:
    """Signed LEB128."""
    out = bytearray()
    while True:
        byte = n & 0x7F
        n >>= 7
        done = (n == 0 and not byte & 0x40) or (n == -1 and byte & 0x40)
        out.append(byte if done else byte | 0x80)
        if done:
            return bytes(out)


def name(text: str) -> bytes:
    raw = text.encode()
    return leb(len(raw)) + raw


def vec(items) -> bytes:
    items = list(items)
    return leb(len(items)) + b"".join(items)


def section(kind: int, body: bytes) -> bytes:
    return bytes([kind]) + leb(len(body)) + body


def functype(params, results) -> bytes:
    return b"\x60" + vec(bytes([p]) for p in params) + vec(bytes([r]) for r in results)


def module(import_name: str, import_type: int, api: int | None, tick_body: bytes) -> bytes:
    """One import from "kh2", an exported memory, `kh2_tick` (and `kh2_api`
    when `api` is given, as the SDK's export_mod! adds it)."""
    types = [functype([], [I64]), functype([], [I32]), functype([], [])]
    imports = [name("kh2") + name(import_name) + b"\x00" + leb(import_type)]
    defined = []  # (export name, type, body)
    if api is not None:
        defined.append(("kh2_api", 1, b"\x41" + sleb(api) + b"\x0b"))
    defined.append(("kh2_tick", 2, tick_body + b"\x0b"))
    exports = [name("memory") + b"\x02" + leb(0)]
    for i, (export, _, _) in enumerate(defined):
        exports.append(name(export) + b"\x00" + leb(len(imports) + i))
    codes = []
    for _, _, body in defined:
        code = b"\x00" + body  # no locals
        codes.append(leb(len(code)) + code)
    return (
        b"\x00asm\x01\x00\x00\x00"
        + section(1, vec(types))
        + section(2, vec(imports))
        + section(3, vec(leb(t) for _, t, _ in defined))
        + section(5, vec([b"\x00" + leb(1)]))
        + section(7, vec(exports))
        + section(10, vec(codes))
    )


CALL_0_DROP = b"\x10\x00\x1a"  # call 0; drop
CALL_0 = b"\x10\x00"  # call 0

MODULES = {
    # (module
    #   (import "kh2" "tick_count" (func (result i64)))
    #   (memory (export "memory") 1)
    #   (func (export "kh2_api") (result i32) i32.const 0x10000)  ;; 1.0
    #   (func (export "kh2_tick") call 0 drop))
    "load/code-mod/mod.wasm": module("tick_count", 0, 0x10000, CALL_0_DROP),
    # The same, built before the SDK exported kh2_api.
    "load/code-mod-v1-integer-api/mod.wasm": module("tick_count", 0, None, CALL_0_DROP),
    # Says 2.0 in its mod.json and in kh2_api: refused.
    "refuse/code-mod-future-api/mod.wasm": module("tick_count", 0, 0x20000, CALL_0_DROP),
    # Imports a host function no game has: refused, the function named.
    "refuse/code-mod-missing-import/mod.wasm": module("summon_the_moon", 2, 0x10000, CALL_0),
    # Imports tick_count as giving an i32 (the host's gives an i64).
    "refuse/code-mod-wrong-signature/mod.wasm": module("tick_count", 1, 0x10000, CALL_0_DROP),
}

if __name__ == "__main__":
    for path, data in MODULES.items():
        target = HERE / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        print(f"{path}: {len(data)} bytes")
