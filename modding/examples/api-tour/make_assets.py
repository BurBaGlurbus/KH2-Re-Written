"""Writes the tour's own three assets: a picture, a sound and a text.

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


(HERE / "images").mkdir(parents=True, exist_ok=True)
(HERE / "sounds").mkdir(parents=True, exist_ok=True)
(HERE / "data").mkdir(parents=True, exist_ok=True)
(HERE / "images" / "ring.png").write_bytes(picture())
(HERE / "sounds" / "beep.wav").write_bytes(sound())
(HERE / "data" / "hello.txt").write_bytes(b"hello from assets")
print("wrote", *(p.relative_to(HERE).as_posix() for p in sorted(HERE.rglob("*")) if p.is_file()))
