"""Writes the tour's own assets: a picture, two sounds, a text, two models, a font,
two languages' text, a music file and a video.

    python make_assets.py

Everything is made here from numbers; nothing comes from a game. The music file
(Ogg Vorbis) and the video (MP4) are packed by ffmpeg from numbers made here; with
no ffmpeg on the PATH those two files are left as they are.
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


def flag() -> bytes:
    """A .glb with a skin and one animation: a red strip 1 m tall on two bones, whose tip sways once a second."""
    import json

    rows = [0.0, 0.5, 1.0]
    positions = [(x, y, 0.0) for y in rows for x in (-0.1, 0.1)]
    normals = [(0.0, 0.0, 1.0)] * 6
    indices = [0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4]
    # Bone 0 holds the foot, bone 1 the top, the middle is shared.
    weights = [(1.0, 0.0, 0.0, 0.0)] * 2 + [(0.5, 0.5, 0.0, 0.0)] * 2 + [(0.0, 1.0, 0.0, 0.0)] * 2
    binds = [
        (1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1),
        (1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -0.5, 0, 1),
    ]
    times = [0.0, 0.5, 1.0]
    places = [(0.0, 0.5, 0.0), (0.4, 0.5, 0.0), (0.0, 0.5, 0.0)]
    blocks = [
        b"".join(struct.pack("<3f", *p) for p in positions),
        b"".join(struct.pack("<3f", *n) for n in normals),
        b"".join(struct.pack("<H", i) for i in indices),
        b"".join(struct.pack("<4H", 0, 1, 0, 0) for _ in positions),
        b"".join(struct.pack("<4f", *w) for w in weights),
        b"".join(struct.pack("<16f", *m) for m in binds),
        b"".join(struct.pack("<f", t) for t in times),
        b"".join(struct.pack("<3f", *p) for p in places),
    ]
    data, views = b"", []
    for block in blocks:
        data += b"\x00" * (-len(data) % 4)
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(block)})
        data += block
    data += b"\x00" * (-len(data) % 4)
    doc = {
        "asset": {"version": "2.0", "generator": "api-tour make_assets.py"},
        "scene": 0,
        "scenes": [{"nodes": [0, 1]}],
        "nodes": [
            {"name": "flag", "mesh": 0, "skin": 0},
            {"name": "base", "children": [2]},
            {"name": "tip", "translation": [0.0, 0.5, 0.0]},
        ],
        "skins": [{"joints": [1, 2], "inverseBindMatrices": 5, "skeleton": 1}],
        "meshes": [
            {
                "name": "flag",
                "primitives": [
                    {
                        "attributes": {"POSITION": 0, "NORMAL": 1, "JOINTS_0": 3, "WEIGHTS_0": 4},
                        "indices": 2,
                        "material": 0,
                    }
                ],
            }
        ],
        "materials": [{"name": "flag", "doubleSided": True, "pbrMetallicRoughness": {"baseColorFactor": [0.9, 0.2, 0.2, 1.0]}}],
        "animations": [
            {
                "name": "sway",
                "samplers": [{"input": 6, "output": 7, "interpolation": "LINEAR"}],
                "channels": [{"sampler": 0, "target": {"node": 2, "path": "translation"}}],
            }
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 6, "type": "VEC3", "min": [-0.1, 0.0, 0.0], "max": [0.1, 1.0, 0.0]},
            {"bufferView": 1, "componentType": 5126, "count": 6, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5123, "count": 12, "type": "SCALAR"},
            {"bufferView": 3, "componentType": 5123, "count": 6, "type": "VEC4"},
            {"bufferView": 4, "componentType": 5126, "count": 6, "type": "VEC4"},
            {"bufferView": 5, "componentType": 5126, "count": 2, "type": "MAT4"},
            {"bufferView": 6, "componentType": 5126, "count": 3, "type": "SCALAR", "min": [0.0], "max": [1.0]},
            {"bufferView": 7, "componentType": 5126, "count": 3, "type": "VEC3"},
        ],
        "bufferViews": views,
        "buffers": [{"byteLength": len(data)}],
    }
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    body = struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(data), 0x004E4942) + data
    return b"glTF" + struct.pack("<II", 2, 12 + len(body)) + body


def tones(seconds: float, rate: int, left: float, right: float) -> bytes:
    """A stereo WAV of one tone a side that fades in and out."""
    frames = int(seconds * rate)
    pcm = b""
    for i in range(frames):
        edge = min(1.0, i / 2000, (frames - i) / 2000)
        pcm += struct.pack(
            "<hh",
            int(7000 * edge * math.sin(i * left * math.tau / rate)),
            int(7000 * edge * math.sin(i * right * math.tau / rate)),
        )
    fmt = struct.pack("<HHIIHH", 1, 2, rate, rate * 4, 4, 16)
    body = b"WAVE" + b"fmt " + struct.pack("<I", len(fmt)) + fmt + b"data" + struct.pack("<I", len(pcm)) + pcm
    return b"RIFF" + struct.pack("<I", len(body)) + body


def packed(inputs: list[tuple[list[str], bytes]], options: list[str], ending: str) -> bytes | None:
    """What ffmpeg makes of `inputs` (each its options and its bytes); None with no ffmpeg."""
    import shutil
    import subprocess
    import tempfile

    if not shutil.which("ffmpeg"):
        return None
    with tempfile.TemporaryDirectory() as folder:
        command = ["ffmpeg", "-v", "error", "-y"]
        for n, (before, content) in enumerate(inputs):
            source = Path(folder) / f"in{n}"
            source.write_bytes(content)
            command += [*before, "-i", str(source)]
        out = Path(folder) / f"out{ending}"
        subprocess.run([*command, *options, "-map_metadata", "-1", "-bitexact", str(out)], check=True)
        return out.read_bytes()


def tune() -> bytes | None:
    """Two seconds of two tones, 44,100 Hz stereo, as Ogg Vorbis: the tour's streamed music."""
    return packed([([], tones(2.0, 44100, 262.0, 392.0))], ["-c:a", "libvorbis", "-q:a", "1"], ".ogg")


def bars() -> bytes | None:
    """Two seconds of a bar crossing a 128 x 72 picture with a tone, as MP4 (H.264 and AAC): the tour's video."""
    width, height, rate, count = 128, 72, 30, 60
    frames = b""
    for n in range(count):
        at = n * width // count
        row = b"".join(
            bytes([250, 210, 90]) if at <= x < at + 12 else bytes([20, 40 + x, 120]) for x in range(width)
        )
        frames += row * height
    video = (["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{width}x{height}", "-r", str(rate)], frames)
    sound = ([], tones(2.0, 48000, 440.0, 440.0))
    options = ["-c:v", "libx264", "-profile:v", "main", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "64k"]
    return packed([video, sound], [*options, "-movflags", "+faststart"], ".mp4")


FILES = {
    "text/us.txt": b"# The tour's own words (host API 1.19).\ntitle = API Tour\nround = Round {n} of {total}\nonly_english = English only\n",
    "text/fr.txt": "title = Visite de l'API\nround = Manche {n} sur {total}\n".encode(),
    "models/flag.glb": flag(),
    "sounds/tune.ogg": tune(),
    "videos/bars.mp4": bars(),
    "images/ring.png": picture(),
    "sounds/beep.wav": sound(),
    "sounds/hum.wav": hum(),
    "data/hello.txt": b"hello from assets",
    "models/gem.glb": gem(),
    "fonts/dots.ttf": font(),
}
for name, content in FILES.items():
    if content is None:
        print("no ffmpeg: left as it is:", name)
        continue
    path = HERE / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(content)
print("wrote", *(p.relative_to(HERE).as_posix() for p in sorted(HERE.rglob("*")) if p.is_file()))
