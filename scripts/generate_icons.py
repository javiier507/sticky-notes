#!/usr/bin/env python3
"""Regenerate every platform icon from assets/icons/sticky-notes.svg.

Outputs (all committed, so normal builds need no extra tools):
  assets/icons/png/sticky-notes-<N>.png   Linux hicolor sizes and window icon
  assets/icons/sticky-notes.ico           Windows executable icon
  assets/icons/sticky-notes.icns          macOS app bundle icon

Requires ImageMagick 7 (`magick`) with librsvg support. Usage:
  python3 scripts/generate_icons.py
"""

import shutil
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "assets" / "icons"
SOURCE = ICONS / "sticky-notes.svg"
PNG_DIR = ICONS / "png"

PNG_SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024]
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
# macOS icon types that hold PNG data, as (OSType, pixel size).
ICNS_TYPES = [
    (b"icp4", 16),
    (b"ic11", 32),  # 16x16@2x
    (b"icp5", 32),
    (b"ic12", 64),  # 32x32@2x
    (b"ic07", 128),
    (b"ic13", 256),  # 128x128@2x
    (b"ic08", 256),
    (b"ic14", 512),  # 256x256@2x
    (b"ic09", 512),
    (b"ic10", 1024),  # 512x512@2x
]


def png_path(size: int) -> Path:
    return PNG_DIR / f"sticky-notes-{size}.png"


def magick(*args: str) -> None:
    subprocess.run(["magick", *args], check=True)


def render_png(size: int) -> None:
    # Rasterize the vector directly at the target size (not by downscaling a
    # large bitmap) and strip timestamps so the output is reproducible.
    density = 72 * size / 256
    magick(
        "-background", "none",
        "-density", f"{density:.4f}",
        f"svg:{SOURCE}",
        "-resize", f"{size}x{size}!",
        "-strip",
        "-define", "png:exclude-chunks=date,time",
        f"png32:{png_path(size)}",
    )


def write_ico() -> None:
    # PNG-compressed entries (supported since Windows Vista) keep the 256 px
    # image small; ImageMagick would store every size as an uncompressed bitmap.
    images = [png_path(s).read_bytes() for s in ICO_SIZES]
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = len(header) + 16 * len(images)
    entries = b""
    for size, data in zip(ICO_SIZES, images):
        dim = 0 if size >= 256 else size  # 0 means 256 in an ICO directory.
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    (ICONS / "sticky-notes.ico").write_bytes(header + entries + b"".join(images))


def write_icns() -> None:
    chunks = []
    for ostype, size in ICNS_TYPES:
        data = png_path(size).read_bytes()
        chunks.append(ostype + struct.pack(">I", 8 + len(data)) + data)
    body = b"".join(chunks)
    (ICONS / "sticky-notes.icns").write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)


def main() -> int:
    if shutil.which("magick") is None:
        print("ImageMagick 7 (`magick`) is required.", file=sys.stderr)
        return 1
    PNG_DIR.mkdir(parents=True, exist_ok=True)
    for size in PNG_SIZES:
        render_png(size)
    write_ico()
    write_icns()
    print(f"Icons written to {ICONS.relative_to(ROOT)}/")
    return 0


if __name__ == "__main__":
    sys.exit(main())
