#!/usr/bin/env python3
"""Convert a PNG icon into a valid Windows ICO file (PNG-in-ICO format).

Zero external dependencies are required: when Pillow is unavailable, this script
embeds the source PNG directly into a Microsoft-compliant PNG-in-ICO container
(supported by Windows Vista/7/8/10/11 and WiX Toolset). When Pillow is
installed, it additionally generates crisp downscaled sizes (up to 256x256)
inside the ICO container.

Usage:
    python packaging/scripts/make-ico.py [input.png] [output.ico]

Defaults:
    input.png  -> assets/app_icon.png
    output.ico -> assets/app_icon.ico
"""

from __future__ import annotations

import argparse
import io
import struct
import sys
from pathlib import Path

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
ICON_SIZES = (256, 128, 64, 48, 32, 16)


def parse_png_dimensions(png_bytes: bytes) -> tuple[int, int]:
    """Validate PNG header and return (width, height) from the IHDR chunk."""
    if len(png_bytes) < 24 or png_bytes[:8] != PNG_SIGNATURE:
        raise ValueError("Input file is not a valid PNG image.")
    if png_bytes[12:16] != b"IHDR":
        raise ValueError("PNG file is missing a leading IHDR chunk.")
    width, height = struct.unpack(">II", png_bytes[16:24])
    if width == 0 or height == 0:
        raise ValueError(f"Invalid PNG dimensions: {width}x{height}")
    return width, height


def build_ico_from_png_frames(frames: list[tuple[int, int, bytes]]) -> bytes:
    """Pack one or more (width, height, png_bytes) tuples into an ICO binary."""
    if not frames:
        raise ValueError("At least one PNG frame is required.")

    count = len(frames)
    # ICONDIR: reserved (0), type (1 = ICO), image count
    header = struct.pack("<HHH", 0, 1, count)

    entries = bytearray()
    payload = bytearray()
    offset = 6 + 16 * count

    for width, height, data in frames:
        # Per Microsoft ICO spec, 0 represents 256 pixels.
        b_width = 0 if width >= 256 else width
        b_height = 0 if height >= 256 else height
        entry = struct.pack(
            "<BBBBHHII",
            b_width,
            b_height,
            0,          # bColorCount (0 = truecolor / PNG)
            0,          # bReserved
            1,          # wPlanes
            32,         # wBitCount (RGBA)
            len(data),  # dwBytesInRes
            offset,     # dwImageOffset
        )
        entries.extend(entry)
        payload.extend(data)
        offset += len(data)

    return bytes(header + entries + payload)


def generate_frames_with_pillow(input_path: Path) -> list[tuple[int, int, bytes]] | None:
    """If Pillow is installed, build multi-resolution PNG frames up to 256x256."""
    try:
        from PIL import Image  # type: ignore[import-not-found]
    except ImportError:
        return None

    with Image.open(input_path) as img:
        rgba = img.convert("RGBA")
        max_dim = max(rgba.width, rgba.height)
        target_sizes = [s for s in ICON_SIZES if s <= max_dim]
        if not target_sizes:
            target_sizes = [min(max_dim, 256)]

        resampling = getattr(Image, "Resampling", Image).LANCZOS
        frames: list[tuple[int, int, bytes]] = []
        for size in target_sizes:
            resized = rgba.resize((size, size), resampling)
            buf = io.BytesIO()
            resized.save(buf, format="PNG", optimize=True)
            frames.append((size, size, buf.getvalue()))
        return frames


def convert_png_to_ico(input_path: Path, output_path: Path) -> None:
    if not input_path.is_file():
        raise FileNotFoundError(f"Source PNG not found: {input_path}")

    raw_png = input_path.read_bytes()
    width, height = parse_png_dimensions(raw_png)

    frames = generate_frames_with_pillow(input_path)
    if frames is None:
        if width > 256 or height > 256:
            print(
                f"[make-ico] Warning: {input_path} is {width}x{height} (>256px) and Pillow is not installed; "
                "embedding raw PNG into ICO container.",
                file=sys.stderr,
            )
        frames = [(width, height, raw_png)]

    ico_bytes = build_ico_from_png_frames(frames)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_bytes(ico_bytes)
    print(
        f"[make-ico] Generated {output_path} ({len(ico_bytes)} bytes, {len(frames)} frame(s)) from {input_path}",
        file=sys.stderr,
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Convert a PNG icon into a valid Windows .ico file (zero-dependency PNG-in-ICO)."
    )
    parser.add_argument(
        "input",
        nargs="?",
        default="assets/app_icon.png",
        help="Input PNG path (default: assets/app_icon.png)",
    )
    parser.add_argument(
        "output",
        nargs="?",
        default="assets/app_icon.ico",
        help="Output ICO path (default: assets/app_icon.ico)",
    )
    args = parser.parse_args(argv)

    try:
        convert_png_to_ico(Path(args.input), Path(args.output))
    except Exception as exc:  # noqa: BLE001
        print(f"[make-ico] ERROR: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
