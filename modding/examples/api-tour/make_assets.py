"""Writes the tour's own assets: a picture, two sounds, a text, a model and a font.

    python make_assets.py

Everything is made here from numbers; nothing comes from a game.
"""

import math
import struct
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent / "assets"


def chunk(kind: bytes, body: bytes) -> bytes:
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))


def picture() -> bytes:
    """8 x 8, RGBA: a yellow ring on a clear ground."""
    rows = b""
    for y in range(8):
        rows += b"\x00"
        for x in range(8):
            d = math.hypot(x - 3.5, y - 3.5)
            rows += bytes([255, 210, 90, 255]) if 2.0 <= d <= 3.6 else bytes([0, 0, 0, 0])
    head = struct.pack(">IIBBBBB", 8, 8, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def sound() -> bytes:
    """A tenth of a second of a 660 Hz tone that fades out: 16-bit mono, 22,050 Hz."""
    rate, frames = 22050, 2205
    pcm = b"".join(
        struct.pack("<h", int(9000 * (1 - i / frames) * math.sin(i * 660 * math.tau / rate)))
        for i in range(frames)
    )
    fmt = struct.pack("<HHIIHH", 1, 1, rate, rate * 2, 2, 16)
    body = b"WAVE" + b"fmt " + struct.pack("<I", len(fmt)) + fmt + b"data" + struct.pack("<I", len(pcm)) + pcm
    return b"RIFF" + struct.pack("<I", len(body)) + body


def hum() -> bytes:
    """A second of two soft tones that goes round with no click (whole cycles): the tour's music."""
    rate = 22050
    pcm = b"".join(
        struct.pack(
            "<h",
            int(5000 * math.sin(i * 220 * math.tau / rate) + 3000 * math.sin(i * 330 * math.tau / rate)),
        )
        for i in range(rate)
    )
    fmt = struct.pack("<HHIIHH", 1, 1, rate, rate * 2, 2, 16)
    body = b"WAVE" + b"fmt " + struct.pack("<I", len(fmt)) + fmt + b"data" + struct.pack("<I", len(pcm)) + pcm
    return b"RIFF" + struct.pack("<I", len(body)) + body


def gem_picture() -> bytes:
    """8 x 8, RGBA: bands of two blues, the gem's own picture."""
    rows = b""
    for y in range(8):
        rows += b"\x00" + (bytes([70, 180, 255, 255]) if y % 4 < 2 else bytes([30, 90, 200, 255])) * 8
    head = struct.pack(">IIBBBBB", 8, 8, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def gem() -> bytes:
    """A .glb: a blue gem of eight flat faces, 0.8 m tall, standing on the ground, with its own picture."""
    r, mid = 0.3, 0.4
    top, bottom = (0.0, mid + 0.4, 0.0), (0.0, mid - 0.4, 0.0)
    ring = [(r, mid, 0.0), (0.0, mid, r), (-r, mid, 0.0), (0.0, mid, -r)]
    positions, normals, uvs = [], [], []
    for i in range(4):
        a, b = ring[i], ring[(i + 1) % 4]
        # Counter-clockwise from outside: the top faces a, top, b; the bottom ones a, b, bottom.
        for tri in ((a, top, b), (a, b, bottom)):
            u = [tri[1][k] - tri[0][k] for k in range(3)]
            v = [tri[2][k] - tri[0][k] for k in range(3)]
            n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            size = math.sqrt(sum(c * c for c in n))
            n = [c / size for c in n]
            # Outward: away from the gem's middle.
            centre = [sum(p[k] for p in tri) / 3 - (0.0, mid, 0.0)[k] for k in range(3)]
            if sum(n[k] * centre[k] for k in range(3)) < 0:
                tri = (tri[0], tri[2], tri[1])
                n = [-c for c in n]
            positions += tri
            normals += [n] * 3
            uvs += [(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)]
    count = len(positions)
    data = b"".join(struct.pack("<3f", *p) for p in positions)
    data += b"".join(struct.pack("<3f", *n) for n in normals)
    data += b"".join(struct.pack("<H", i) for i in range(count))
    data += b"".join(struct.pack("<2f", *uv) for uv in uvs)
    skin_at = len(data)
    skin = gem_picture()
    data += skin
    data += b"\x00" * (-len(data) % 4)
    lo = [min(p[k] for p in positions) for k in range(3)]
    hi = [max(p[k] for p in positions) for k in range(3)]
    import json

    doc = {
        "asset": {"version": "2.0", "generator": "api-tour make_assets.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "gem", "mesh": 0}],
        "meshes": [{"name": "gem", "primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 3}, "indices": 2, "material": 0}]}],
        "materials": [{"name": "gem", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
        "textures": [{"source": 0}],
        "images": [{"bufferView": 4, "mimeType": "image/png"}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3", "min": lo, "max": hi},
            {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5123, "count": count, "type": "SCALAR"},
            {"bufferView": 3, "componentType": 5126, "count": count, "type": "VEC2"},
        ],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": count * 12},
            {"buffer": 0, "byteOffset": count * 12, "byteLength": count * 12},
            {"buffer": 0, "byteOffset": count * 24, "byteLength": count * 2},
            {"buffer": 0, "byteOffset": count * 26, "byteLength": count * 8},
            {"buffer": 0, "byteOffset": skin_at, "byteLength": len(skin)},
        ],
        "buffers": [{"byteLength": len(data)}],
    }
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    body = struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(data), 0x004E4942) + data
    return b"glTF" + struct.pack("<II", 2, 12 + len(body)) + body


# The font's letters, five dots wide and seven high (drawn here; no font's file is copied).
DOTS = {
    "A": ".###. #...# #...# ##### #...# #...# #...#",
    "B": "####. #...# #...# ####. #...# #...# ####.",
    "C": ".###. #...# #.... #.... #.... #...# .###.",
    "D": "####. #...# #...# #...# #...# #...# ####.",
    "E": "##### #.... #.... ####. #.... #.... #####",
    "F": "##### #.... #.... ####. #.... #.... #....",
    "G": ".###. #...# #.... #.### #...# #...# .###.",
    "H": "#...# #...# #...# ##### #...# #...# #...#",
    "I": ".###. ..#.. ..#.. ..#.. ..#.. ..#.. .###.",
    "J": "..### ...#. ...#. ...#. ...#. #..#. .##..",
    "K": "#...# #..#. #.#.. ##... #.#.. #..#. #...#",
    "L": "#.... #.... #.... #.... #.... #.... #####",
    "M": "#...# ##.## #.#.# #.#.# #...# #...# #...#",
    "N": "#...# ##..# #.#.# #..## #...# #...# #...#",
    "O": ".###. #...# #...# #...# #...# #...# .###.",
    "P": "####. #...# #...# ####. #.... #.... #....",
    "Q": ".###. #...# #...# #...# #.#.# #..#. .##.#",
    "R": "####. #...# #...# ####. #.#.. #..#. #...#",
    "S": ".#### #.... #.... .###. ....# ....# ####.",
    "T": "##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..",
    "U": "#...# #...# #...# #...# #...# #...# .###.",
    "V": "#...# #...# #...# #...# #...# .#.#. ..#..",
    "W": "#...# #...# #...# #.#.# #.#.# ##.## #...#",
    "X": "#...# #...# .#.#. ..#.. .#.#. #...# #...#",
    "Y": "#...# #...# .#.#. ..#.. ..#.. ..#.. ..#..",
    "Z": "##### ....# ...#. ..#.. .#... #.... #####",
    "0": ".###. #...# #..## #.#.# ##..# #...# .###.",
    "1": "..#.. .##.. ..#.. ..#.. ..#.. ..#.. .###.",
    "2": ".###. #...# ....# ...#. ..#.. .#... #####",
    "3": "####. ....# ....# .###. ....# ....# ####.",
    "4": "...#. ..##. .#.#. #..#. ##### ...#. ...#.",
    "5": "##### #.... ####. ....# ....# #...# .###.",
    "6": ".###. #.... #.... ####. #...# #...# .###.",
    "7": "##### ....# ...#. ..#.. .#... .#... .#...",
    "8": ".###. #...# #...# .###. #...# #...# .###.",
    "9": ".###. #...# #...# .#### ....# ....# .###.",
    ".": "..... ..... ..... ..... ..... ..... ..#..",
    ",": "..... ..... ..... ..... ..... ..#.. .#...",
    "!": "..#.. ..#.. ..#.. ..#.. ..#.. ..... ..#..",
    "?": ".###. #...# ....# ...#. ..#.. ..... ..#..",
    "-": "..... ..... ..... ##### ..... ..... .....",
    ":": "..... ..#.. ..... ..... ..... ..#.. .....",
}


def font() -> bytes:
    """A TrueType font of the letters above (small letters draw as capitals), each dot a square."""
    dot, advance, em = 100, 600, 800

    def outline(rows: str) -> bytes:
        boxes = []
        for r, row in enumerate(rows.split()):
            x = 0
            while x < 5:
                if row[x] == "#":
                    end = x
                    while end < 5 and row[end] == "#":
                        end += 1
                    boxes.append((x * dot, (6 - r) * dot, end * dot, (7 - r) * dot))
                    x = end
                else:
                    x += 1
        if not boxes:
            return b""
        points = []
        for x0, y0, x1, y1 in boxes:
            points += [(x0, y0), (x0, y1), (x1, y1), (x1, y0)]
        out = struct.pack(
            ">hhhhh",
            len(boxes),
            min(p[0] for p in points),
            min(p[1] for p in points),
            max(p[0] for p in points),
            max(p[1] for p in points),
        )
        out += b"".join(struct.pack(">H", i * 4 + 3) for i in range(len(boxes)))
        out += struct.pack(">H", 0) + b"\x01" * len(points)
        for axis in (0, 1):
            last = 0
            for p in points:
                out += struct.pack(">h", p[axis] - last)
                last = p[axis]
        return out + b"\x00" * (-len(out) % 4)

    # Glyph 0 is the empty one a missing letter gets; 1 is the space.
    glyphs = [b"", b""] + [outline(rows) for rows in DOTS.values()]
    codes = {32: 1}
    for i, letter in enumerate(DOTS):
        codes[ord(letter)] = i + 2
        if letter.isalpha():
            codes[ord(letter.lower())] = i + 2
    loca, glyf = b"", b""
    for g in glyphs:
        loca += struct.pack(">I", len(glyf))
        glyf += g
    loca += struct.pack(">I", len(glyf))
    count = len(glyphs)
    most = max((len(g) for g in glyphs), default=0)
    head = struct.pack(
        ">IIIIHHqqhhhhHHhhh", 0x00010000, 0x00010000, 0, 0x5F0F3CF5, 3, em, 0, 0, 0, 0, 5 * dot, 7 * dot, 0, 8, 2, 1, 0
    )
    hhea = struct.pack(">IhhhHhhhhhh4hhH", 0x00010000, em, -2 * dot, 0, advance, 0, 0, 5 * dot, 1, 0, 0, 0, 0, 0, 0, 0, count)
    maxp = struct.pack(">IH13H", 0x00010000, count, most, most // 4, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0)
    hmtx = struct.pack(">Hh", advance, 0) * count
    # One segment a character, then the closing one.
    ordered = sorted(codes)
    segments = len(ordered) + 1
    power = 1 << (segments.bit_length() - 1)
    sub = struct.pack(">HHHH", segments * 2, power * 2, power.bit_length() - 1, segments * 2 - power * 2)
    sub += b"".join(struct.pack(">H", c) for c in ordered) + struct.pack(">HH", 0xFFFF, 0)
    sub += b"".join(struct.pack(">H", c) for c in ordered) + struct.pack(">H", 0xFFFF)
    sub += b"".join(struct.pack(">H", (codes[c] - c) & 0xFFFF) for c in ordered) + struct.pack(">H", 1)
    sub += struct.pack(">H", 0) * segments
    sub = struct.pack(">HHH", 4, 6 + len(sub), 0) + sub
    cmap = struct.pack(">HHHHI", 0, 1, 3, 1, 12) + sub

    def total(b: bytes) -> int:
        b += b"\x00" * (-len(b) % 4)
        return sum(struct.unpack(f">{len(b) // 4}I", b)) & 0xFFFFFFFF

    tables = sorted({b"cmap": cmap, b"glyf": glyf, b"head": head, b"hhea": hhea, b"hmtx": hmtx, b"loca": loca, b"maxp": maxp}.items())
    n = len(tables)
    power = 1 << (n.bit_length() - 1)
    out = struct.pack(">IHHHH", 0x00010000, n, power * 16, power.bit_length() - 1, n * 16 - power * 16)
    at = 12 + 16 * n
    body = b""
    for tag, table in tables:
        out += tag + struct.pack(">III", total(table), at + len(body), len(table))
        body += table + b"\x00" * (-len(table) % 4)
    out += body
    # The head's own sum of the whole file.
    where = out.index(head) + 8
    fix = (0xB1B0AFBA - total(out)) & 0xFFFFFFFF
    return out[:where] + struct.pack(">I", fix) + out[where + 4 :]


FILES = {
    "images/ring.png": picture(),
    "sounds/beep.wav": sound(),
    "sounds/hum.wav": hum(),
    "data/hello.txt": b"hello from assets",
    "models/gem.glb": gem(),
    "fonts/dots.ttf": font(),
}
for name, content in FILES.items():
    path = HERE / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(content)
print("wrote", *(p.relative_to(HERE).as_posix() for p in sorted(HERE.rglob("*")) if p.is_file()))
