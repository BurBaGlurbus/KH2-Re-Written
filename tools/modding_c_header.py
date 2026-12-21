"""Writes modding/c/kh2mod.h: the code mods' host API as C declarations, for
C, C++ and any language that can import C-style WebAssembly functions
(docs/modding/other-languages.md). Run after changing modding/sdk/src/sys.rs:

    python tools/modding_c_header.py            writes the header
    python tools/modding_c_header.py --check    writes nothing; exit 1 when the
                                                header on disk is not what it
                                                would write
    python tools/modding_c_header.py --wasm mod.wasm
                                                reads a built module: exit 1
                                                when it imports anything but
                                                these functions with these
                                                types, or lacks an export the
                                                game calls

Reads only authored files of this repository: modding/sdk/src/sys.rs (the
declarations, their groups and version marks), modding/sdk/src/lib.rs
(API_MAJOR, API_MINOR) and, where the game's source is beside the kit,
source/code_mods/src/lib.rs (its return codes, compared with the ones here).
Standard library only.

Everything in sys.rs must be understood. A line, a type or an attribute this
script does not know stops it with the file and line (exit 2), and no header
is written: teach the script the new form rather than leave a function out.
"""

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SYS = ROOT / "modding" / "sdk" / "src" / "sys.rs"
LIB = ROOT / "modding" / "sdk" / "src" / "lib.rs"
OUT = ROOT / "modding" / "c" / "kh2mod.h"
# The game's own copy of the return codes: compared when it is there.
HOST = ROOT / "source" / "code_mods" / "src" / "lib.rs"

MODULE = "kh2"
# Every C name starts with this: `log`, `bind` and others are C library names.
PREFIX = "kh2_"

# The return codes (docs/modding/api-reference.md, "Conventions").
CODES = [
    ("ARG", -1, "a bad argument"),
    ("NONE", -2, "nothing to give now (no field, no player)"),
    ("LIMIT", -3, "past a limit"),
    ("MISSING", -4, "not there (a file, a texture, a need not chosen)"),
    ("IO", -5, "reading or writing a file failed"),
]

# What the game calls in the mod (docs/modding/api-reference.md, "What the
# mod exports"; source/code_mods/src/lib.rs looks each up by name). A host
# function may not take one of these names.
EXPORTS = ["kh2_tick", "kh2_init", "kh2_stop", "kh2_api"]

SCALARS = {
    "i8": "int8_t",
    "u8": "uint8_t",
    "i16": "int16_t",
    "u16": "uint16_t",
    "i32": "int32_t",
    "u32": "uint32_t",
    "i64": "int64_t",
    "u64": "uint64_t",
    "isize": "intptr_t",
    "usize": "uintptr_t",
    "f32": "float",
    "f64": "double",
}
VOID = {"c_void", "core::ffi::c_void", "std::ffi::c_void"}

# Words a C or C++ compiler will not take as a parameter's name.
RESERVED = set(
    """
    alignas alignof and and_eq asm auto bitand bitor bool break case catch char
    char8_t char16_t char32_t class compl concept const consteval constexpr
    constinit const_cast continue co_await co_return co_yield decltype default
    delete do double dynamic_cast else enum explicit export extern false float
    for friend goto if inline int long mutable namespace new noexcept not not_eq
    nullptr operator or or_eq private protected public register reinterpret_cast
    requires restrict return short signed sizeof static static_assert static_cast
    struct switch template this thread_local throw true try typedef typeid
    typename typeof union unsigned using virtual void volatile wchar_t while xor
    xor_eq
    """.split()
)

IDENT = r"[A-Za-z_][A-Za-z0-9_]*"
WIDTH = 100


class Problem(Exception):
    """Something in the SDK's files this script does not understand."""


def stop(path: Path, line: int, why: str) -> "Problem":
    try:
        shown = path.relative_to(ROOT).as_posix()
    except ValueError:
        shown = str(path)
    return Problem(f"{shown}:{line}: {why}")


def c_type(rust: str, path: Path, line: int, pointer_ok: bool = True) -> str:
    """The C type of one Rust type of a declaration."""
    rust = " ".join(rust.split())
    if rust in SCALARS:
        return SCALARS[rust]
    for lead, const in (("*const ", True), ("*mut ", False)):
        if rust.startswith(lead) and pointer_ok:
            inner = rust[len(lead) :].strip()
            if inner in VOID:
                base = "void"
            elif inner in SCALARS:
                base = SCALARS[inner]
            else:
                raise stop(path, line, f"a pointer to `{inner}` has no C type here (`{rust}`)")
            return f"const {base} *" if const else f"{base} *"
    raise stop(path, line, f"the type `{rust}` has no C type here")


def split_params(text: str, path: Path, line: int) -> list:
    """`a: T, b: U,` as [(a, T), (b, U)]."""
    if any(c in text for c in "(<[{"):
        raise stop(path, line, f"parameters with `(`, `<`, `[` or `{{` are not understood: `{text}`")
    parts = [part.strip() for part in text.split(",")]
    if parts and not parts[-1]:
        parts.pop()  # a comma after the last one
    out = []
    for part in parts:
        found = re.fullmatch(rf"(?:r#)?({IDENT})\s*:\s*(.+)", part)
        if not found or found.group(1) == "_":
            raise stop(path, line, f"the parameter `{part}` is not `name: type`")
        out.append((found.group(1), found.group(2)))
    return out


def read_sys(path: Path) -> list:
    """Every host function sys.rs declares, in its order:
    {name, import, params [(name, c type)], result, group, docs, version, line}."""
    lines = path.read_text(encoding="utf-8").replace("\r\n", "\n").split("\n")
    functions = []
    inside = False
    linked = False  # the last attribute seen was the kh2 import module's
    blocks = 0
    group = None
    docs = []
    link_name = None
    at = 0
    while at < len(lines):
        number = at + 1
        text = lines[at].strip()
        at += 1
        if not text:
            continue
        if not inside:
            if text.startswith("//") or re.fullmatch(r"use\s+[\w:{}, *]+;", text):
                continue
            if text.startswith("#!["):
                continue
            found = re.fullmatch(r'#\[link\(wasm_import_module\s*=\s*"([^"]*)"\)\]', text)
            if found:
                if found.group(1) != MODULE:
                    raise stop(path, number, f'the import module is "{found.group(1)}", not "{MODULE}"')
                linked = True
                continue
            if re.fullmatch(r'(?:pub\s+)?(?:unsafe\s+)?extern\s+"C"\s*\{', text):
                if not linked:
                    raise stop(path, number, f'an extern block with no #[link(wasm_import_module = "{MODULE}")] above it')
                inside, linked, group, blocks = True, False, None, blocks + 1
                continue
            raise stop(path, number, f"outside the extern block, not understood: `{text}`")
        # Inside the extern block.
        if text == "}":
            if docs or link_name:
                raise stop(path, number, "a doc comment or attribute with no function after it")
            inside = False
            continue
        if text.startswith("///"):
            docs.append(text[3:].strip())
            continue
        if text.startswith("//"):
            if docs or link_name:
                raise stop(path, number, "a doc comment or attribute with no function after it")
            group = text[2:].strip() or None
            continue
        if text.startswith("#"):
            found = re.fullmatch(r'#\[link_name\s*=\s*"([^"]+)"\]', text)
            if not found:
                raise stop(path, number, f"the attribute `{text}` is not understood")
            link_name = found.group(1)
            continue
        if not text.startswith("pub "):
            raise stop(path, number, f"not a `pub fn` declaration, a comment or an attribute: `{text}`")
        # One declaration, to its `;` (it may run over several lines).
        whole = text
        while ";" not in whole:
            if at >= len(lines):
                raise stop(path, number, "a declaration with no `;`")
            more = lines[at].strip()
            at += 1
            if more.startswith(("//", "#", "pub ")) or more == "}":
                raise stop(path, number, f"a declaration with no `;` before `{more}`")
            whole += " " + more
        whole = " ".join(whole.split())
        found = re.fullmatch(
            rf"pub (?:(?:safe|unsafe) )?fn ({IDENT})\s*\((.*)\)\s*(?:->\s*(.+?))?\s*;",
            whole,
        )
        if not found:
            raise stop(path, number, f"not a declaration this script understands: `{whole}`")
        name, params, result = found.group(1), found.group(2), found.group(3)
        if "..." in params:
            raise stop(path, number, f"`{name}` takes a variable number of arguments")
        typed = []
        for param, rust in split_params(params, path, number):
            typed.append((param + "_" if param in RESERVED else param, c_type(rust, path, number)))
        if len({p for p, _ in typed}) != len(typed):
            raise stop(path, number, f"`{name}` has two parameters of one name")
        if result is None or result.strip() == "()":
            c_result = "void"
        else:
            c_result = c_type(result, path, number)
        version = None
        kept = []
        for doc in docs:
            mark = re.fullmatch(r"(\d+)\.(\d+)", doc)
            if mark and version is None:
                version = (int(mark.group(1)), int(mark.group(2)))
            elif mark:
                raise stop(path, number, f"`{name}` has two version marks")
            else:
                kept.append(doc)
        functions.append(
            {
                "name": name,
                "import": link_name or name,
                "params": typed,
                "result": c_result,
                "group": group,
                "docs": kept,
                "version": version,
                "line": number,
                "block": blocks,
            }
        )
        docs, link_name = [], None
    if inside:
        raise stop(path, len(lines), "the extern block is not closed")
    if not functions:
        raise stop(path, 1, "no host function found")

    # Nothing was passed over: every `fn` of the file is one read above (the
    # same count source/code_mods' own test of sys.rs makes).
    code = "\n".join(line.split("//")[0] for line in lines)
    written = re.findall(rf"\bfn\s+({IDENT})", code)
    if sorted(written) != sorted(f["name"] for f in functions):
        missed = sorted(set(written) - {f["name"] for f in functions})
        raise stop(path, 1, f"functions written but not read: {', '.join(missed) or 'a count differs'}")
    seen = {}
    for f in functions:
        for key in (f["name"], "import:" + f["import"]):
            if key in seen:
                raise stop(path, f["line"], f"`{f['name']}` is declared twice (line {seen[key]})")
            seen[key] = f["line"]
        if PREFIX + f["name"] in EXPORTS:
            raise stop(
                path,
                f["line"],
                f"`{f['name']}` would be `{PREFIX}{f['name']}` in C, which is a function the mod exports",
            )
    return functions


def read_api(path: Path) -> tuple:
    """(API_MAJOR, API_MINOR) of the SDK."""
    text = path.read_text(encoding="utf-8")
    out = []
    for name in ("API_MAJOR", "API_MINOR"):
        found = re.findall(rf"^pub const {name}: u32 = (\d+);", text, flags=re.M)
        if len(found) != 1:
            raise stop(path, 1, f"`pub const {name}: u32 = <number>;` is there {len(found)} times, not once")
        out.append(int(found[0]))
    return out[0], out[1]


def check_codes(path: Path) -> None:
    """The return codes here against the game's own, where the game's source is."""
    if not path.is_file():
        return
    text = path.read_text(encoding="utf-8")
    theirs = {n: int(v) for n, v in re.findall(r"^pub const ERR_(\w+): i32 = (-?\d+);", text, flags=re.M)}
    ours = {n: v for n, v, _ in CODES}
    if theirs != ours:
        raise stop(path, 1, f"the return codes are {theirs}; this script has {ours}: change CODES")


def comment(text: str) -> str:
    return text.replace("*/", "* /")


def declaration(f: dict) -> str:
    lines = []
    if f["version"]:
        lines.append(f"/* {f['version'][0]}.{f['version'][1]} */")
    for doc in f["docs"]:
        lines.append(f"/* {comment(doc)} */")
    lines.append(f'__attribute__((import_module("{MODULE}"), import_name("{f["import"]}")))')
    params = [f"{t}{'' if t.endswith('*') else ' '}{p}" for p, t in f["params"]] or ["void"]
    head = f"{f['result']}{'' if f['result'].endswith('*') else ' '}{PREFIX}{f['name']}("
    one = head + ", ".join(params) + ");"
    if len(one) <= WIDTH:
        lines.append(one)
    else:
        lines.append(head)
        lines += [f"    {p}," for p in params[:-1]]
        lines.append(f"    {params[-1]});")
    return "\n".join(lines)


def header(functions: list, major: int, minor: int, source: Path = SYS) -> str:
    for f in functions:
        if f["version"] and (f["version"][0] != major or f["version"][1] > minor):
            raise stop(
                source,
                f["line"],
                f"`{f['name']}` is marked {f['version'][0]}.{f['version'][1]}, but the SDK's "
                f"API_MAJOR.API_MINOR is {major}.{minor} (modding/sdk/src/lib.rs)",
            )
    out = [
        f"""/* kh2mod.h: the host API of Kingdom Hearts II Re:Written code mods, for C and C++.
 *
 * GENERATED by tools/modding_c_header.py from modding/sdk/src/sys.rs.
 * Do not edit it: change sys.rs, then run `python tools/modding_c_header.py`.
 *
 * Host API {major}.{minor}: {len(functions)} functions, each imported from WebAssembly module "{MODULE}".
 * Here the function `name` of the reference is `{PREFIX}name` (C's own library has a
 * `log` and a `bind`); the name the game sees is the one in import_name.
 *
 * This header is raw: declarations and a few constants, no wrappers and no
 * checks. What each function does, its units, limits and return values are in
 * docs/modding/api-reference.md; how to build a mod with it is in
 * docs/modding/other-languages.md. The Rust SDK (modding/sdk) is the
 * supported, safe way to write a code mod.
 *
 * The ABI:
 *   - Build for wasm32 with no WASI and no libc (wasm32-unknown-unknown). A
 *     module may import from "{MODULE}" only; only the functions it calls are
 *     imported, and mod.json "permissions" must list each one's group.
 *   - A pointer is an offset into the mod's own exported memory
 *     (little-endian). A pointer and length outside it traps: the mod is
 *     turned off for the session.
 *   - Text is UTF-8, a pointer and a length in bytes, with no 0 at its end.
 *     Text out: the mod gives a buffer and its size (`out`, `cap`); the
 *     function writes no more than `cap` bytes and returns the full length.
 *   - Every buffer is the mod's own. The game never allocates in the mod's
 *     memory and calls no allocator of the mod's: an `out` pointer must
 *     already point at enough room for what the reference says is written.
 *   - A boolean is an int32_t 0 or 1. A colour is 0xRRGGBBAA in an int32_t.
 *     Matrices are 16 floats, column-major.
 *   - A version above a function is the host API it came in, as sys.rs
 *     marks it; the reference marks every function added after 1.0. Write
 *     the highest one the mod uses as its mod.json "api".
 */
#ifndef KH2MOD_H
#define KH2MOD_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {{
#endif

/* The host API this header was made from. */
#define KH2_API_MAJOR {major}
#define KH2_API_MINOR {minor}
/* The same as `kh2_api` returns it: major << 16 | minor. */
#define KH2_API_PACKED ((KH2_API_MAJOR << 16) | KH2_API_MINOR)

/* Return codes. 0, a count or an id is success; which reads give 1 and which
 * 0 is in the reference ("Return values"). */"""
    ]
    wide = max(len(n) for n, _, _ in CODES)
    for name, value, what in CODES:
        out.append(f"#define KH2_ERR_{name.ljust(wide)} ({value}) /* {what} */")
    out.append(
        """
/* Marks a function the game calls: KH2_EXPORT(kh2_tick) void kh2_tick(void) { ... } */
#define KH2_EXPORT(name) __attribute__((export_name(#name)))

/* What the mod exports. The game looks these up by name; define the ones the
 * mod has, with exactly these signatures:
 *
 *   KH2_EXPORT(kh2_tick) void kh2_tick(void);
 *       Required. Every tick (60 a second), within limits.tick_ms.
 *
 *   KH2_EXPORT(kh2_init) int32_t kh2_init(void);
 *       Optional. Once, before the first tick, within limits.init_s. Return 0
 *       to run; anything else keeps the mod off.
 *
 *   KH2_EXPORT(kh2_stop) void kh2_stop(void);
 *       Optional. When the game closes normally or reads the mods again;
 *       about 100 ms.
 *
 *   KH2_EXPORT(kh2_api) int32_t kh2_api(void);
 *       Optional. The host API the module was built for: return
 *       KH2_API_PACKED. Checked as mod.json's "api" is, before kh2_init.
 *
 * The module must also export its memory as "memory" (wasm-ld does unless
 * told otherwise). The game calls nothing else in the mod. */"""
    )
    group, block = object(), None
    for f in functions:
        if f["group"] != group or f["block"] != block:
            group, block = f["group"], f["block"]
            if group:
                out.append(f"\n/* ---- {comment(group)} ---- */")
        out.append("")
        out.append(declaration(f))
    out.append(
        """
#ifdef __cplusplus
}
#endif

#endif /* KH2MOD_H */
"""
    )
    return "\n".join(out)

# How each C type of the header crosses into WebAssembly (wasm32).
LOWERED = {"int64_t": "i64", "uint64_t": "i64", "float": "f32", "double": "f64", "void": None}
VALUE_TYPES = {0x7F: "i32", 0x7E: "i64", 0x7D: "f32", 0x7C: "f64", 0x7B: "v128", 0x70: "funcref", 0x6F: "externref"}


def lowered(c: str):
    return "i32" if c.endswith("*") else LOWERED.get(c, "i32")


class Bytes:
    """A reader of a WebAssembly module's bytes."""

    def __init__(self, data: bytes, at: int = 0):
        self.data, self.at = data, at

    def byte(self) -> int:
        self.at += 1
        return self.data[self.at - 1]

    def leb(self) -> int:
        value = shift = 0
        while True:
            byte = self.byte()
            value |= (byte & 0x7F) << shift
            shift += 7
            if not byte & 0x80:
                return value

    def name(self) -> str:
        size = self.leb()
        self.at += size
        return self.data[self.at - size : self.at].decode("utf-8")

    def limits(self) -> None:
        flags = self.leb()
        self.leb()
        if flags & 1:
            self.leb()


def read_wasm(path: Path) -> tuple:
    """A module's (imports [(module, name, kind, type)], exports {name: (kind, type)}):
    kind is "func", "table", "memory", "global" or "tag", and type a function's
    (params, results), None for the rest."""
    data = path.read_bytes()
    if data[:8] != b"\0asm\x01\0\0\0":
        raise stop(path, 1, "not a WebAssembly module (version 1)")
    kinds = ["func", "table", "memory", "global", "tag"]
    types, imports, defined, exported = [], [], [], []
    r = Bytes(data, 8)
    while r.at < len(data):
        section, size = r.byte(), r.leb()
        end = r.at + size
        if section == 1:
            for _ in range(r.leb()):
                if r.byte() != 0x60:
                    raise stop(path, 1, "a type that is not a plain function type")
                params = [VALUE_TYPES.get(r.byte(), "?") for _ in range(r.leb())]
                results = [VALUE_TYPES.get(r.byte(), "?") for _ in range(r.leb())]
                types.append((tuple(params), tuple(results)))
        elif section == 2:
            for _ in range(r.leb()):
                module, name, kind = r.name(), r.name(), r.byte()
                if kind == 0:
                    imports.append((module, name, "func", types[r.leb()]))
                    continue
                if kind == 1:
                    r.byte()
                    r.limits()
                elif kind == 2:
                    r.limits()
                elif kind == 3:
                    r.byte()
                    r.byte()
                elif kind == 4:
                    r.byte()
                    r.leb()
                else:
                    raise stop(path, 1, f"an import of kind {kind}")
                imports.append((module, name, kinds[kind], None))
        elif section == 3:
            defined = [types[r.leb()] for _ in range(r.leb())]
        elif section == 7:
            for _ in range(r.leb()):
                name, kind, index = r.name(), r.byte(), r.leb()
                exported.append((name, kinds[kind] if kind < len(kinds) else "?", index))
        r.at = end
    functions = [t for _, _, k, t in imports if k == "func"] + defined
    exports = {n: (k, functions[i] if k == "func" else None) for n, k, i in exported}
    return imports, exports


def check_wasm(path: Path, functions: list) -> int:
    """Says what a built module imports and exports, and what the game would
    refuse of it: an import that is not a function of the header with the
    header's types, or an export the game needs that is missing or has other
    types (source/code_mods/src/lib.rs)."""

    def shown(t) -> str:
        return f"({', '.join(t[0])}) -> ({', '.join(t[1])})"

    imports, exports = read_wasm(path)
    known = {
        f["import"]: (tuple(lowered(t) for _, t in f["params"]), tuple(x for x in [lowered(f["result"])] if x))
        for f in functions
    }
    wrong = []
    for module, name, kind, ty in imports:
        if module != MODULE:
            wrong.append(f'it imports "{module}.{name}": only module "{MODULE}" is there (no WASI, no libc, no --allow-undefined)')
        elif kind != "func" or name not in known:
            wrong.append(f'it imports "{name}", which is not a function of the header')
        elif ty != known[name]:
            wrong.append(f'it imports "{name}" as {shown(ty)}; the header has {shown(known[name])}')
    if exports.get("memory", ("", None))[0] != "memory":
        wrong.append('it exports no memory named "memory"')
    nothing, number = ((), ()), ((), ("i32",))
    for name, want, required in (
        ("kh2_tick", nothing, True),
        ("kh2_init", number, False),
        ("kh2_stop", nothing, False),
        ("kh2_api", number, False),
    ):
        kind, ty = exports.get(name, (None, None))
        if kind is None:
            if required:
                wrong.append(f'it exports no "{name}"')
        elif kind != "func" or ty != want:
            wrong.append(f'its "{name}" is {shown(ty) if ty else kind}; the game calls it as {shown(want)}')
    print(f"{path.name}: {path.stat().st_size} bytes")
    print("  imports: " + (", ".join(f"{m}.{n}" for m, n, _, _ in imports) or "none"))
    print("  exports: " + (", ".join(f"{n} ({k})" for n, (k, _) in exports.items()) or "none"))
    for line in wrong:
        print(f"  WRONG: {line}")
    if not wrong:
        print("  every import is a host function with the header's types, and the exports are what the game calls")
    return 1 if wrong else 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Writes modding/c/kh2mod.h from modding/sdk/src/sys.rs.")
    parser.add_argument("--check", action="store_true", help="write nothing; exit 1 when the header on disk differs")
    parser.add_argument("--wasm", type=Path, help="read a built module instead: its imports against the header's functions, and its exports")
    parser.add_argument("--sys", type=Path, default=SYS, help="the declarations to read (default: the SDK's sys.rs)")
    parser.add_argument("--lib", type=Path, default=LIB, help="where API_MAJOR and API_MINOR are (default: the SDK's lib.rs)")
    parser.add_argument("--out", type=Path, default=OUT, help="the header (default: modding/c/kh2mod.h)")
    args = parser.parse_args()
    try:
        functions = read_sys(args.sys)
        major, minor = read_api(args.lib)
        check_codes(HOST)
        text = header(functions, major, minor, args.sys)
        if args.wasm:
            return check_wasm(args.wasm, functions)
    except Problem as problem:
        print(f"modding_c_header: {problem}", file=sys.stderr)
        return 2
    try:
        shown = args.out.resolve().relative_to(ROOT).as_posix()
    except ValueError:
        shown = str(args.out)
    if args.check:
        if not args.out.is_file():
            print(f"modding_c_header: {shown} is not there; run tools/modding_c_header.py", file=sys.stderr)
            return 1
        have = args.out.read_text(encoding="utf-8").replace("\r\n", "\n")
        if have != text:
            old, new = have.split("\n"), text.split("\n")
            first = next((i for i, (a, b) in enumerate(zip(old, new)) if a != b), min(len(old), len(new)))
            print(
                f"modding_c_header: {shown} is not what sys.rs gives now (first at line {first + 1}); "
                "run tools/modding_c_header.py",
                file=sys.stderr,
            )
            return 1
        print(f"{shown} is up to date ({len(functions)} functions, host API {major}.{minor})")
        return 0
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {shown} ({len(functions)} functions, host API {major}.{minor})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
