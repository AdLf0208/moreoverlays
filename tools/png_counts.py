#!/usr/bin/env python3
"""Count overlay-coloured pixels in a `ctl screenshot` PNG (stdlib only).

The region is in fractions of the image, so the HUD (hearts, XP bar, hotbar) is
excluded: only the world in the middle of the frame is sampled. Colours follow
the jar's own config defaults: edge red 0xFF0000, grid green 0x00FF00, middle
yellow 0xFFFF00. Dominance rather than exact equality tolerates the game's
alpha blending and anti-aliasing.
"""
from __future__ import annotations

import json
import struct
import sys
import zlib


def read_png(path: str) -> tuple[int, int, bytearray]:
    raw = open(path, "rb").read()
    if raw[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: not a PNG")
    pos, idat, width, height, depth, colour, interlace = 8, bytearray(), 0, 0, 0, 0, 0
    while pos < len(raw):
        (n,) = struct.unpack(">I", raw[pos:pos + 4])
        kind = raw[pos + 4:pos + 8]
        body = raw[pos + 8:pos + 8 + n]
        pos += 12 + n
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat.extend(body)
        elif kind == b"IEND":
            break
    if depth != 8 or colour not in (2, 6) or interlace:
        raise ValueError(f"unsupported PNG depth={depth} colour={colour} interlace={interlace}")
    channels = 3 if colour == 2 else 4
    data = zlib.decompress(idat)
    stride = width * channels
    out = bytearray(stride * height)
    prev = bytearray(stride)
    at = 0
    for y in range(height):
        filt = data[at]
        at += 1
        row = bytearray(data[at:at + stride])
        at += stride
        for i in range(stride):
            a = row[i - channels] if i >= channels else 0
            b = prev[i]
            c = prev[i - channels] if i >= channels else 0
            if filt == 1:
                row[i] = (row[i] + a) & 0xFF
            elif filt == 2:
                row[i] = (row[i] + b) & 0xFF
            elif filt == 3:
                row[i] = (row[i] + ((a + b) >> 1)) & 0xFF
            elif filt == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                row[i] = (row[i] + pred) & 0xFF
            elif filt != 0:
                raise ValueError(f"bad PNG filter {filt}")
        out[y * stride:(y + 1) * stride] = row
        prev = row
    return width, height, out


def count(path: str, box: str = "") -> dict:
    width, height, pix = read_png(path)
    channels = 3 if len(pix) == width * height * 3 else 4
    x0, x1 = int(width * 0.20), int(width * 0.80)
    y0, y1 = int(height * 0.15), int(height * 0.65)
    if box == "light":
        # The light-room frames can carry a "New Recipe(s) Unlocked!" toast at
        # y 95..185 in the upper right. Its golden icon is counted as yellow by
        # the colour rule, so the light legs sample below it. The chunk legs use
        # the original box (their coloured lines sit higher in the frame).
        y0 = int(height * 0.30)
    if box == "bar":
        # The action-bar differential: the band above the hotbar that can hold
        # the overlay message at any GUI scale (the pin translates it to
        # `guiHeight - 68`, four pixels above that for the text itself), while
        # the top of the frame - where the "New Recipe(s) Unlocked!" toast
        # animates - is excluded. A frame pair (message shown vs expired) is
        # compared, so static world and HUD pixels cancel and the delta is the
        # text.
        x0, x1 = int(width * 0.15), int(width * 0.85)
        y0, y1 = int(height * 0.55), int(height * 0.95)
    if box == "low":
        # The sealed-cavity frames put their crosses below the light box (the
        # cavity is two blocks under the eye) while the hotbar and the held item
        # sit at the bottom and the right. Sample the middle-lower world region:
        # wide enough for the cavity field, clear of both.
        x1 = int(width * 0.70)
        y0 = int(height * 0.30)
        y1 = int(height * 0.90)
    red = green = yellow = blue = 0
    red_rows_seen: set[int] = set()
    red_cols_seen: set[int] = set()
    for y in range(y0, y1):
        row = y * width * channels
        for x in range(x0, x1):
            i = row + x * channels
            r, g, b = pix[i], pix[i + 1], pix[i + 2]
            a = pix[i + 3] if channels == 4 else 255
            if a < 64:
                continue
            if r > 120 and r > g + 60 and r > b + 60:
                red += 1
                red_rows_seen.add(y)
                red_cols_seen.add(x)
            elif g > 120 and g > r + 60 and g > b + 60:
                green += 1
            elif b > 120 and b > r + 60 and b > g + 60:
                blue += 1
            elif r > 120 and g > 120 and b < r - 60 and b < g - 60 and abs(r - g) < 90:
                yellow += 1
    # The red pixels' rows and columns: a plane that moves vertically moves
    # red_mean even when the count barely changes, and a vertical post covers
    # many rows of few columns where a horizontal band is the opposite.
    red_rows = sorted(red_rows_seen)
    red_cols = sorted(red_cols_seen)
    red_mean = round(sum(red_rows) / len(red_rows)) if red_rows else -1
    return {"width": width, "height": height, "region": [x0, y0, x1, y1],
            "red": red, "green": green, "yellow": yellow, "blue": blue,
            "red_rows": [red_rows[0], red_rows[-1]] if red_rows else [-1, -1],
            "red_row_count": len(red_rows),
            "red_cols": [red_cols[0], red_cols[-1]] if red_cols else [-1, -1],
            "red_col_count": len(red_cols),
            "red_mean": red_mean}


if __name__ == "__main__":
    print(json.dumps(count(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "")))
