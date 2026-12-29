"""
Generates 100% original procedural pixel-art textures and launcher icon.png for
Essence Crops (`essence_crops`), replacing every texture flagged as copied or
recolored from vanilla Minecraft in horizon-rust/horizon-mods PR #4385.

Zero external dependencies (pure Python stdlib `struct`, `zlib`, `math`, `random`).
"""

import math
import random
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEX = ROOT / "mod" / "assets" / "essence_crops" / "textures"
ICON_PATH = ROOT / "mod" / "icon.png"

# Tier palettes: (dark, mid, light, highlight, accent)
PALETTES = {
    "inferium": (
        (0x36, 0x45, 0x00),
        (0x64, 0x7D, 0x00),
        (0x8E, 0xB3, 0x16),
        (0xC5, 0xE6, 0x4D),
        (0xE8, 0xFF, 0x8A),
    ),
    "prudentium": (
        (0x0D, 0x3D, 0x14),
        (0x1D, 0x7A, 0x26),
        (0x36, 0xB0, 0x42),
        (0x75, 0xE0, 0x7D),
        (0xB8, 0xFF, 0xBE),
    ),
    "tertium": (
        (0x52, 0x21, 0x00),
        (0xA6, 0x44, 0x00),
        (0xE3, 0x6B, 0x14),
        (0xFF, 0xA4, 0x47),
        (0xFF, 0xD7, 0x96),
    ),
    "imperium": (
        (0x00, 0x34, 0x52),
        (0x00, 0x6E, 0xA8),
        (0x17, 0xA8, 0xE8),
        (0x6E, 0xD2, 0xFF),
        (0xBF, 0xEC, 0xFF),
    ),
    "supremium": (
        (0x4D, 0x08, 0x08),
        (0x9C, 0x14, 0x14),
        (0xD9, 0x2E, 0x2E),
        (0xFF, 0x6E, 0x6E),
        (0xFF, 0xB8, 0xB8),
    ),
    "awakened_supremium": (
        (0x59, 0x09, 0x14),
        (0xB8, 0x1B, 0x28),
        (0xED, 0x45, 0x3E),
        (0xFF, 0xB0, 0x2E),
        (0xFF, 0xEC, 0x85),
    ),
    "prosperity": (
        (0x2D, 0x5E, 0x63),
        (0x56, 0x9E, 0xA6),
        (0x88, 0xCF, 0xD6),
        (0xC2, 0xF2, 0xF7),
        (0xEA, 0xFF, 0xFF),
    ),
    "soulium": (
        (0x2B, 0x19, 0x12),
        (0x57, 0x35, 0x27),
        (0x87, 0x56, 0x40),
        (0xB5, 0x7D, 0x62),
        (0xE0, 0xB0, 0x94),
    ),
    "air": (
        (0x6E, 0x63, 0x14),
        (0xB8, 0xAA, 0x2C),
        (0xE6, 0xDD, 0x5C),
        (0xFF, 0xFA, 0xA6),
        (0xFF, 0xFF, 0xE0),
    ),
    "earth": (
        (0x14, 0x4D, 0x1A),
        (0x2E, 0x8F, 0x32),
        (0x54, 0xCC, 0x4B),
        (0x8F, 0xF0, 0x86),
        (0xD2, 0xFF, 0xCB),
    ),
    "water": (
        (0x10, 0x28, 0x5E),
        (0x24, 0x55, 0xAD),
        (0x47, 0x88, 0xE8),
        (0x8A, 0xBD, 0xFF),
        (0xCF, 0xE5, 0xFF),
    ),
    "fire": (
        (0x5E, 0x11, 0x0A),
        (0xAD, 0x2A, 0x13),
        (0xEB, 0x5B, 0x26),
        (0xFF, 0xA0, 0x3D),
        (0xFF, 0xE2, 0x7A),
    ),
    "fertilized": (
        (0x26, 0x4A, 0x14),
        (0x4E, 0x8F, 0x24),
        (0x8F, 0xCC, 0x33),
        (0xD4, 0xF0, 0x60),
        (0xFF, 0xFA, 0xB8),
    ),
    "nature": ((0x1A, 0x4D, 0x17), (0x36, 0x87, 0x29), (0x5E, 0xBD, 0x44), (0xA4, 0xE8, 0x7D), (0xDE, 0xFF, 0xBF)),
    "nether": ((0x3B, 0x0E, 0x0E), (0x75, 0x1F, 0x1F), (0xB0, 0x33, 0x2A), (0xE8, 0x6A, 0x3F), (0xFF, 0xBA, 0x7A)),
    "honey": ((0x6B, 0x3D, 0x00), (0xB8, 0x74, 0x00), (0xED, 0xA8, 0x1A), (0xFF, 0xD2, 0x5C), (0xFF, 0xF0, 0xB3)),
    "prismarine": ((0x18, 0x4A, 0x47), (0x34, 0x8A, 0x82), (0x5C, 0xBA, 0xAD), (0x99, 0xE6, 0xD9), (0xD4, 0xFF, 0xF7)),
    "dye": ((0x47, 0x18, 0x5E), (0x8F, 0x2E, 0x9E), (0xD1, 0x47, 0xD9), (0xF7, 0x94, 0xE8), (0xFF, 0xDB, 0xFA)),
    "coral": ((0x5E, 0x1E, 0x3D), (0xA8, 0x39, 0x68), (0xE6, 0x65, 0x94), (0xFF, 0xA6, 0xC4), (0xFF, 0xDC, 0xE8)),
    "mystical_flower": ((0x22, 0x40, 0x52), (0x3F, 0x7E, 0x96), (0x6B, 0xC4, 0xD6), (0xAD, 0xF0, 0xF5), (0xFF, 0xF5, 0xBA)),
    "end": ((0x4D, 0x54, 0x2A), (0x8B, 0x94, 0x52), (0xC9, 0xCF, 0x82), (0xEB, 0xED, 0xB8), (0xFF, 0xFF, 0xE6)),
    "blank": ((0x45, 0x4A, 0x52), (0x78, 0x80, 0x8C), (0xAD, 0xB5, 0xC2), (0xD8, 0xDF, 0xE8), (0xF5, 0xF7, 0xFA)),
    "soul_dust": ((0x26, 0x1A, 0x2E), (0x4D, 0x36, 0x59), (0x7A, 0x5C, 0x8A), (0xB0, 0x91, 0xC2), (0xE2, 0xD1, 0xF0)),
    "cognizant": ((0x21, 0x2A, 0x3B), (0x42, 0x56, 0x73), (0x70, 0x90, 0xB5), (0xA8, 0xC8, 0xE6), (0xDE, 0xF0, 0xFF)),
    "slime": ((0x1E, 0x4F, 0x1C), (0x3C, 0x91, 0x34), (0x6C, 0xCC, 0x58), (0xA3, 0xED, 0x8C), (0xDC, 0xFF, 0xCF)),
    "armadillo": ((0x3D, 0x2A, 0x24), (0x6E, 0x50, 0x46), (0x9E, 0x78, 0x6B), (0xC9, 0xA8, 0x9B), (0xED, 0xD8, 0xCF)),
    "xp": ((0x24, 0x4A, 0x0A), (0x54, 0x9E, 0x12), (0x99, 0xE0, 0x22), (0xD8, 0xFF, 0x5C), (0xF5, 0xFF, 0xC4)),
    "record": ((0x14, 0x17, 0x24), (0x28, 0x30, 0x4A), (0x45, 0x53, 0x7A), (0x7A, 0x8C, 0xBD), (0xC4, 0xD4, 0xFF)),
}


def write_png_rgba(path: Path, w: int, h: int, px: bytearray):
    def chunk(ctype: bytes, body: bytes) -> bytes:
        return (
            struct.pack(">I", len(body))
            + ctype
            + body
            + struct.pack(">I", zlib.crc32(ctype + body) & 0xFFFFFFFF)
        )

    raw = bytearray()
    for y in range(h):
        raw.append(0)
        row = y * w * 4
        raw.extend(px[row : row + w * 4])
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    data = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def canvas(w=16, h=16):
    return bytearray(w * h * 4)


def put(px, w, x, y, rgb, a=255):
    if 0 <= x < w and 0 <= y < (len(px) // (4 * w)):
        i = (y * w + x) * 4
        px[i] = rgb[0]
        px[i + 1] = rgb[1]
        px[i + 2] = rgb[2]
        px[i + 3] = a


def lerp_rgb(c1, c2, t):
    t = max(0.0, min(1.0, t))
    return (
        int(c1[0] + (c2[0] - c1[0]) * t),
        int(c1[1] + (c2[1] - c1[1]) * t),
        int(c1[2] + (c2[2] - c1[2]) * t),
    )


def hash_noise(x, y, seed):
    n = (x * 374761393 + y * 668265263 + seed * 1442695041) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFF) / 255.0


# ---- Block textures ----

def make_essence_block(pal, seed=1):
    """Woven crystal-lattice essence storage block with glowing core seams."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    for y in range(16):
        for x in range(16):
            border = x == 0 or y == 0 or x == 15 or y == 15
            inner_b = x == 1 or y == 1 or x == 14 or y == 14
            dx = abs(x - 7.5)
            dy = abs(y - 7.5)
            man = dx + dy
            n = hash_noise(x, y, seed)
            if border:
                col = dark if (x + y) > 15 else lerp_rgb(dark, mid, 0.5)
            elif inner_b:
                col = lerp_rgb(mid, light, 0.65)
            elif abs(man - 4.5) < 0.8:
                col = hi
            elif man < 2.5:
                col = acc if n > 0.4 else hi
            elif (x + y) % 4 == 0 or (x - y) % 4 == 0:
                col = lerp_rgb(mid, light, 0.45 + 0.3 * n)
            else:
                col = lerp_rgb(dark, mid, 0.35 + 0.55 * n)
            put(px, 16, x, y, col)
    return px


def make_gemstone_block(pal, seed=2):
    """Faceted mosaic prism block (4x4 diamond-cut quadrants)."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    for y in range(16):
        for x in range(16):
            lx = x % 8
            ly = y % 8
            border = x == 0 or y == 0 or x == 15 or y == 15
            seam = lx == 0 or ly == 0
            d = abs(lx - 3.5) + abs(ly - 3.5)
            if border:
                col = dark
            elif seam:
                col = lerp_rgb(dark, mid, 0.35)
            elif d < 1.6:
                col = acc if (lx < 4 and ly < 4) else hi
            elif d < 3.0:
                col = hi if ly < lx else light
            else:
                col = mid if (lx + ly) < 7 else lerp_rgb(dark, mid, 0.7)
            put(px, 16, x, y, col)
    return px


def make_ingot_block(pal, seed=3):
    """Stacked chamfered horizontal metallic ingots with recessed rivets."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    for y in range(16):
        for x in range(16):
            row = y // 4
            ly = y % 4
            off = 4 if row % 2 else 0
            lx = (x + off) % 8
            if x in (0, 15) or y in (0, 15):
                col = dark
            elif ly == 0:
                col = hi
            elif ly == 3:
                col = dark
            elif lx == 0:
                col = lerp_rgb(dark, mid, 0.4)
            elif lx == 7:
                col = lerp_rgb(mid, light, 0.5)
            elif ly == 1 and lx in (2, 5):
                col = acc
            else:
                col = lerp_rgb(mid, light, 0.3 + 0.35 * hash_noise(x, y, seed))
            put(px, 16, x, y, col)
    return px


def make_ore(pal, seed=4):
    """Original striated slate-stone with diagonal glowing crystal veins."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    stone_d = (0x54, 0x57, 0x5E)
    stone_m = (0x72, 0x76, 0x7F)
    stone_l = (0x8D, 0x92, 0x9B)
    veins = [
        (3, 2), (4, 2), (4, 3), (5, 3), (3, 3),
        (10, 4), (11, 4), (11, 5), (12, 5), (10, 5),
        (6, 8), (7, 8), (7, 9), (8, 9), (8, 10),
        (2, 11), (3, 11), (3, 12), (4, 12),
        (11, 11), (12, 11), (12, 12), (11, 12),
    ]
    vein_set = {(vx, vy) for vx, vy in veins}
    for y in range(16):
        for x in range(16):
            n = hash_noise(x, y, seed)
            band = math.sin((x * 0.45 + y * 0.65) + n * 1.4) * 0.5 + 0.5
            s_col = lerp_rgb(stone_d, stone_m, band) if n < 0.72 else lerp_rgb(stone_m, stone_l, (n - 0.72) / 0.28)
            if (x, y) in vein_set:
                col = acc if n > 0.72 else (hi if n > 0.45 else light)
            elif any((x + dx, y + dy) in vein_set for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))) and n > 0.55:
                col = dark
            else:
                col = s_col
            put(px, 16, x, y, col)
    return px


def make_carved_masonry(base_pal, trim_pal, top_style=False, side_band=False, seed=10):
    """Original carved dark-slate masonry with arcane inlaid trim (tinkering table / altars / pedestals)."""
    bd, bm, bl = base_pal
    td, tm, tl, th = trim_pal
    px = canvas(16, 16)
    for y in range(16):
        for x in range(16):
            n = hash_noise(x, y, seed)
            border = x == 0 or y == 0 or x == 15 or y == 15
            inner = x == 1 or y == 1 or x == 14 or y == 14
            dx, dy = abs(x - 7.5), abs(y - 7.5)
            if top_style:
                if border:
                    col = td
                elif inner:
                    col = tl if (x < 8 and y < 8) else tm
                elif abs(dx - dy) < 0.6 and dx > 2.0 and dx < 5.5:
                    col = th
                elif dx + dy < 2.8:
                    col = th if n > 0.45 else tl
                elif x in (4, 11) and y in (4, 11):
                    col = th
                else:
                    col = lerp_rgb(bd, bm, 0.35 + 0.5 * n)
            elif side_band:
                if y in (0, 1, 14, 15):
                    col = td if y in (0, 15) else tm
                elif y == 2:
                    col = tl if x % 2 == 0 else tm
                elif y == 3:
                    col = th if x in (3, 7, 8, 12) else td
                elif y in (6, 7) and x in (6, 7, 8, 9):
                    col = th if (x in (7, 8) and y == 6) else tm
                elif x in (0, 15):
                    col = td
                else:
                    col = lerp_rgb(bd, bl, 0.2 + 0.5 * n)
            else:
                if border:
                    col = td
                elif x in (3, 12) or y in (3, 12):
                    col = tm
                else:
                    col = lerp_rgb(bd, bm, 0.3 + 0.55 * n)
            put(px, 16, x, y, col)
    return px


# ---- Item textures ----

def make_essence_item(pal):
    """Original 4-point arcane blooming petal sigil (zero resemblance to vanilla dust/flames)."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    cx, cy = 7.5, 7.5
    for y in range(16):
        for x in range(16):
            dx = x - cx
            dy = y - cy
            ang = math.atan2(dy, dx)
            r = math.hypot(dx, dy)
            # 4-petal rose curve silhouette + gentle inner halo
            petal_r = 4.2 + 2.3 * abs(math.cos(2.0 * ang))
            if r <= petal_r:
                if r < 1.8:
                    col = acc
                elif r < 3.0:
                    col = hi
                elif r < petal_r - 1.1:
                    col = light if (dx + dy) < 1.0 else mid
                else:
                    col = dark
                put(px, 16, x, y, col, 255)
    # Four crisp cardinal sparkles
    for sx, sy in ((7, 1), (8, 14), (1, 8), (14, 7)):
        put(px, 16, sx, sy, acc, 220)
    return px


def make_ingot(pal):
    """Sleek tapered hexagonal arcane bar with central rune groove."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    rows = [
        (4, 11, 5),
        (3, 12, 6),
        (2, 13, 7),
        (2, 13, 8),
        (2, 13, 9),
        (3, 12, 10),
        (4, 11, 11),
    ]
    for x0, x1, y in rows:
        for x in range(x0, x1 + 1):
            if y == 5 or y == 11 or x == x0 or x == x1:
                col = dark
            elif y == 6:
                col = hi if x0 + 1 <= x <= x1 - 2 else light
            elif y == 8 and 5 <= x <= 10:
                col = acc if x in (7, 8) else dark
            elif y == 7:
                col = light
            else:
                col = mid if x < 10 else dark
            put(px, 16, x, y, col, 255)
    return px


def make_nugget(pal):
    """Angular crystal shard cluster."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    for y in range(16):
        for x in range(16):
            d1 = abs(x - 6.5) * 1.15 + abs(y - 8.5) * 0.9
            d2 = abs(x - 10.0) * 1.2 + abs(y - 6.5) * 1.0
            d = min(d1, d2)
            if d < 3.6:
                if d < 1.1:
                    col = acc
                elif d < 2.1:
                    col = hi if y < 8 else light
                elif d < 2.9:
                    col = mid
                else:
                    col = dark
                put(px, 16, x, y, col, 255)
    return px


def make_gemstone(pal):
    """Tall octagonal cut arcane crystal with crisp specular facet."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    for y in range(2, 14):
        if y in (2, 13):
            w = 1
        elif y in (3, 12):
            w = 2
        elif y in (4, 11):
            w = 3
        else:
            w = 4
        for x in range(8 - w, 8 + w):
            if y in (2, 13) or x == 8 - w or x == 7 + w:
                col = dark
            elif x <= 7 and y <= 7:
                col = acc if (x == 6 and y == 5) else hi
            elif x <= 7:
                col = light
            elif y <= 7:
                col = mid
            else:
                col = lerp_rgb(dark, mid, 0.55)
            put(px, 16, x, y, col, 255)
    return px


def make_agglomeratio(pal, seed=5):
    """Swirling triangular alchemical mote cluster."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    centers = [(5.0, 5.5, 2.7), (10.5, 6.5, 2.6), (7.5, 10.8, 2.9)]
    for y in range(16):
        for x in range(16):
            best = 99.0
            for cx, cy, rad in centers:
                d = math.hypot(x - cx, y - cy) / rad
                best = min(best, d)
            if best <= 1.0:
                n = hash_noise(x, y, seed)
                if best < 0.38:
                    col = acc
                elif best < 0.65:
                    col = hi if n > 0.35 else light
                elif best < 0.85:
                    col = mid
                else:
                    col = dark
                put(px, 16, x, y, col, 255)
    return px


def make_slime_essence():
    """Stylized translucent bouncy droplet orb."""
    pal = PALETTES["slime"]
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    for y in range(16):
        for x in range(16):
            dx = x - 7.5
            dy = (y - 8.5) * 0.92
            r = math.hypot(dx, dy)
            if r <= 5.2:
                if r > 4.2:
                    col = dark
                elif (x - 5.5) ** 2 + (y - 6.0) ** 2 < 2.5:
                    col = acc
                elif r < 2.8:
                    col = hi
                else:
                    col = light if y < 9 else mid
                put(px, 16, x, y, col, 255)
    return px


def make_armadillo_essence():
    """Layered curved crescent shell plate."""
    dark, mid, light, hi, acc = PALETTES["armadillo"]
    px = canvas(16, 16)
    for y in range(4, 13):
        for x in range(3, 13):
            dx = (x - 7.5) / 4.8
            dy = (y - 9.0) / 4.2
            r = math.hypot(dx, dy)
            if r <= 1.0 and y <= 11:
                band = (y - 4) % 3
                if r > 0.85 or y == 11:
                    col = dark
                elif band == 0:
                    col = hi
                elif band == 1:
                    col = light
                else:
                    col = mid
                put(px, 16, x, y, col, 255)
    put(px, 16, 6, 5, acc, 255)
    put(px, 16, 7, 5, acc, 255)
    return px


def make_xp_droplet():
    """Luminous glowing teardrop orb."""
    dark, mid, light, hi, acc = PALETTES["xp"]
    px = canvas(16, 16)
    for y in range(2, 14):
        t = (y - 2) / 11.0
        half_w = 0.6 + 4.4 * math.sin(min(1.0, t * 1.15) * math.pi * 0.62)
        if y > 10:
            half_w *= max(0.0, 1.0 - (y - 10) / 3.5)
        for x in range(16):
            d = abs(x - 7.5)
            if d <= half_w:
                if d > half_w - 1.0 or y in (2, 13):
                    col = dark
                elif x <= 6 and y >= 7 and y <= 9:
                    col = acc
                elif d < half_w * 0.45:
                    col = hi
                else:
                    col = light if y < 9 else mid
                put(px, 16, x, y, col, 255)
    return px


def make_mystical_fertilizer():
    """Golden starburst arcane powder sigil."""
    pal = PALETTES["fertilized"]
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    cx, cy = 7.5, 7.5
    for y in range(16):
        for x in range(16):
            dx, dy = x - cx, y - cy
            ang = math.atan2(dy, dx)
            r = math.hypot(dx, dy)
            star = 3.2 + 3.0 * (abs(math.cos(2.5 * ang)) ** 1.5)
            if r <= star:
                if r < 1.5:
                    col = acc
                elif r < star - 1.1:
                    col = hi if (dx < 0) else light
                else:
                    col = dark
                put(px, 16, x, y, col, 255)
    return px


def make_blank_record():
    """Octagonal arcane vinyl rune disc."""
    dark, mid, light, hi, acc = PALETTES["record"]
    px = canvas(16, 16)
    for y in range(16):
        for x in range(16):
            dx, dy = abs(x - 7.5), abs(y - 7.5)
            r = max(dx, dy, (dx + dy) * 0.72)
            if 1.0 < r <= 6.2:
                if r > 5.3:
                    col = dark
                elif r < 2.2:
                    col = acc if (x == 7 and y == 6) else hi
                elif int(r * 2) % 2 == 0:
                    col = mid
                else:
                    col = light if (x + y) < 15 else dark
                put(px, 16, x, y, col, 255)
    return px


# ---- Gear (bows, crossbows, fishing rods) ----

def make_bow(pal, pull_stage=0):
    """Original recurve arcane bow with glowing string & energy arrow."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    # Curved stave arc
    pts = [
        (3, 13), (4, 12), (5, 11), (5, 9), (6, 8), (6, 6), (7, 5), (8, 4), (9, 3), (11, 2), (12, 2),
        (4, 13), (5, 12), (6, 11), (6, 9), (7, 8), (7, 6), (8, 5), (9, 4), (10, 3), (11, 3),
    ]
    for i, (x, y) in enumerate(pts):
        col = dark if (i < 3 or i > 17) else (hi if y < 6 else (light if y < 10 else mid))
        put(px, 16, x, y, col, 255)
    # Grip accent
    put(px, 16, 6, 7, acc, 255)
    put(px, 16, 7, 7, acc, 255)
    # String
    pull_x = 11 - pull_stage * 2
    pull_y = 11 + pull_stage
    for t in range(11):
        u = t / 10.0
        if u < 0.5:
            f = u * 2.0
            sx = int(round(12 + (pull_x - 12) * f))
            sy = int(round(2 + (pull_y - 2) * f))
        else:
            f = (u - 0.5) * 2.0
            sx = int(round(pull_x + (3 - pull_x) * f))
            sy = int(round(pull_y + (13 - pull_y) * f))
        put(px, 16, sx, sy, (230, 235, 245), 255)
    # Energy arrow when pulling
    if pull_stage > 0:
        for k in range(4 + pull_stage * 2):
            ax = 3 + k
            ay = 12 - k
            col = acc if k >= 3 + pull_stage else hi
            put(px, 16, ax, ay, col, 255)
    return px


def make_crossbow(pal, state="standby"):
    """Original angular composite crossbow."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    # Central stock diagonal
    for k in range(9):
        x = 3 + k
        y = 12 - k
        put(px, 16, x, y, dark if k in (0, 8) else mid, 255)
        put(px, 16, x + 1, y, light if k > 3 else mid, 255)
    # Front limbs (V-shape)
    limbs = [(7, 2), (8, 3), (9, 4), (10, 5), (11, 6), (12, 7), (13, 8), (14, 9)]
    for x, y in limbs:
        put(px, 16, x, y, hi if y in (4, 5, 6) else dark, 255)
    # String
    pull = 2 if state in ("pulling_1", "pulling_2", "arrow", "firework") else 0
    for k in range(6):
        put(px, 16, 7 - pull + k, 3 + k, (225, 230, 240), 255)
    if state == "arrow":
        for k in range(5):
            put(px, 16, 9 + k, 6 - k, acc, 255)
    elif state == "firework":
        for ox, oy in ((11, 4), (12, 3), (12, 4), (13, 2)):
            put(px, 16, ox, oy, (255, 110, 80) if ox % 2 else (255, 230, 90), 255)
    return px


def make_fishing_rod(pal, cast=False):
    """Original telescopic arcane fishing rod."""
    dark, mid, light, hi, acc = pal
    px = canvas(16, 16)
    for k in range(11):
        x = 2 + k
        y = 13 - k
        col = dark if k < 3 else (hi if k > 8 else (light if k > 5 else mid))
        put(px, 16, x, y, col, 255)
        if k < 4:
            put(px, 16, x + 1, y, dark, 255)
    put(px, 16, 12, 3, acc, 255)
    if not cast:
        for y in range(4, 12):
            put(px, 16, 12, y, (220, 230, 240), 255)
        put(px, 16, 11, 11, acc, 255)
        put(px, 16, 12, 12, hi, 255)
    return px


# ---- Armor layers (64x32) ----

def make_armor_layer(pal, layer=1):
    """Original geometric plate armor layer (64x32) with dark trim & rune cores."""
    dark, mid, light, hi, acc = pal
    px = canvas(64, 32)

    def fill_rect(x0, y0, w, h, border_col=dark, fill_col=mid, hi_col=light):
        for y in range(y0, y0 + h):
            for x in range(x0, x0 + w):
                b = x == x0 or y == y0 or x == x0 + w - 1 or y == y0 + h - 1
                if b:
                    put(px, 64, x, y, border_col, 255)
                elif y == y0 + 1:
                    put(px, 64, x, y, hi_col, 255)
                else:
                    put(px, 64, x, y, fill_col, 255)

    if layer == 1:
        # Helmet (top 8x8..32x16)
        fill_rect(0, 8, 32, 8, dark, mid, light)
        fill_rect(8, 0, 16, 8, dark, light, hi)
        # Helmet visor accent
        for x in range(10, 14):
            put(px, 64, x, 11, acc, 255)
        # Chestplate torso
        fill_rect(16, 20, 24, 12, dark, mid, light)
        fill_rect(20, 16, 16, 4, dark, light, hi)
        # Glowing chest rune core
        for x in (23, 24):
            for y in (23, 24, 25):
                put(px, 64, x, y, acc if y == 24 else hi, 255)
        # Shoulder pauldrons / arms
        fill_rect(40, 20, 16, 8, dark, mid, hi)
        fill_rect(44, 16, 8, 4, dark, light, acc)
        # Boots
        fill_rect(0, 26, 16, 6, dark, mid, light)
        fill_rect(4, 20, 8, 2, dark, light, hi)
    else:
        # Leggings layer
        fill_rect(16, 27, 24, 5, dark, mid, light)
        for x in (23, 24):
            put(px, 64, x, 28, acc, 255)
        fill_rect(0, 16, 16, 14, dark, mid, light)
        for x in range(0, 16, 4):
            put(px, 64, x + 2, 22, hi, 255)
    return px


# ---- Launcher icon (256x256) ----

def make_original_icon(out_path: Path):
    """Original 256x256 rounded-square icon: glowing sprouting crystal gem."""
    size = 256
    radius = 40
    px = canvas(size, size)
    cx, cy = 128.0, 134.0
    for y in range(size):
        for x in range(size):
            dx = max(radius - x, 0, x - (size - 1 - radius))
            dy = max(radius - y, 0, y - (size - 1 - radius))
            dist = math.hypot(dx, dy) - radius
            if dist > 1.0:
                continue
            alpha = max(0.0, min(1.0, 0.5 - dist))
            t = y / (size - 1)
            # Deep emerald-indigo backdrop
            r = int(14 + 22 * (1.0 - t))
            g = int(28 + 38 * t)
            b = int(34 + 30 * (1.0 - t))
            # Soft radial aura behind gem
            rad = math.hypot(x - cx, y - cy)
            aura = max(0.0, 1.0 - rad / 118.0) ** 2.2
            r = min(255, int(r + aura * 70))
            g = min(255, int(g + aura * 165))
            b = min(255, int(b + aura * 75))
            # Subtle glowing border
            if dist > -7.0:
                r = min(255, r + 95)
                g = min(255, g + 165)
                b = min(255, b + 55)
            # Faceted octagonal crystal center
            gx = abs(x - cx)
            gy = abs(y - cy)
            gem_d = gx * 1.15 + gy * 0.85
            if gem_d < 66.0 and gx < 48.0 and gy < 72.0:
                if gem_d > 58.0:
                    r, g, b = 0x16, 0x38, 0x12
                elif x < cx and y < cy:
                    r, g, b = 0xC8, 0xFF, 0x7A
                elif x < cx:
                    r, g, b = 0x62, 0xD9, 0x3B
                elif y < cy:
                    r, g, b = 0x8F, 0xE8, 0x4E
                else:
                    r, g, b = 0x2B, 0x99, 0x2C
                if gem_d < 22.0:
                    r, g, b = 0xF0, 0xFF, 0xC2
            # Two sprouting golden leaves above crystal
            for side in (-1.0, 1.0):
                lx = (x - (cx + side * 26.0)) * 0.9
                ly = (y - 62.0) * 1.35 + side * (x - cx) * 0.28
                if math.hypot(lx, ly) < 22.0:
                    if math.hypot(lx, ly) > 18.0:
                        r, g, b = 0x24, 0x4D, 0x14
                    else:
                        r, g, b = (0xE8, 0xFF, 0x6E) if y < 60 else (0x74, 0xCC, 0x2E)
            i = (y * size + x) * 4
            px[i] = r
            px[i + 1] = g
            px[i + 2] = b
            px[i + 3] = int(255 * alpha)
    write_png_rgba(out_path, size, size, px)


def main():
    count = 0
    tiers = ["inferium", "prudentium", "tertium", "imperium", "supremium", "awakened_supremium"]

    # 1. Blocks
    for t in tiers:
        pal = PALETTES[t]
        write_png_rgba(TEX / "block" / f"{t}_block.png", 16, 16, make_essence_block(pal, seed=hash(t) & 0xFF))
        write_png_rgba(TEX / "block" / f"{t}_gemstone_block.png", 16, 16, make_gemstone_block(pal, seed=hash(t) & 0xFF))
        write_png_rgba(TEX / "block" / f"{t}_ingot_block.png", 16, 16, make_ingot_block(pal, seed=hash(t) & 0xFF))
        count += 3

    for extra in ("prosperity", "soulium"):
        pal = PALETTES[extra]
        write_png_rgba(TEX / "block" / f"{extra}_block.png", 16, 16, make_essence_block(pal, seed=hash(extra) & 0xFF))
        write_png_rgba(TEX / "block" / f"{extra}_gemstone_block.png", 16, 16, make_gemstone_block(pal, seed=hash(extra) & 0xFF))
        write_png_rgba(TEX / "block" / f"{extra}_ingot_block.png", 16, 16, make_ingot_block(pal, seed=hash(extra) & 0xFF))
        count += 3

    write_png_rgba(TEX / "block" / "essence_vessel_contents.png", 16, 16, make_essence_block(PALETTES["prosperity"], seed=42))
    count += 1

    # Ores
    for ore, pal_key, sd in [("inferium_ore", "inferium", 11), ("prosperity_ore", "prosperity", 22), ("soulium_ore", "soulium", 33)]:
        write_png_rgba(TEX / "block" / f"{ore}.png", 16, 16, make_ore(PALETTES[pal_key], seed=sd))
        count += 1

    # Tinkering Table & Altars / Pedestals (zero vanilla stone/wool)
    slate = ((0x26, 0x29, 0x33), (0x3A, 0x3F, 0x4D), (0x54, 0x5B, 0x6E))
    gold_trim = ((0x6E, 0x52, 0x16), (0xB8, 0x8B, 0x28), (0xE8, 0xBC, 0x45), (0xFF, 0xE6, 0x8A))
    red_trim = ((0x4D, 0x12, 0x16), (0x8F, 0x1F, 0x26), (0xC9, 0x32, 0x3B), (0xFF, 0x7A, 0x6B))
    orange_trim = ((0x59, 0x25, 0x0A), (0xA8, 0x49, 0x14), (0xE3, 0x75, 0x20), (0xFF, 0xBC, 0x5C))

    write_png_rgba(TEX / "block" / "tinkering_table_top.png", 16, 16, make_carved_masonry(slate, gold_trim, top_style=True, seed=1))
    write_png_rgba(TEX / "block" / "tinkering_table_side.png", 16, 16, make_carved_masonry(slate, gold_trim, side_band=True, seed=2))
    write_png_rgba(TEX / "block" / "tinkering_table_bottom.png", 16, 16, make_carved_masonry(slate, gold_trim, seed=3))
    write_png_rgba(TEX / "block" / "tinkering_table_bottom_2.png", 16, 16, make_carved_masonry(slate, gold_trim, seed=4))
    write_png_rgba(TEX / "block" / "infusion_altar_side.png", 16, 16, make_carved_masonry(slate, red_trim, side_band=True, seed=5))
    write_png_rgba(TEX / "block" / "infusion_altar_bottom.png", 16, 16, make_carved_masonry(slate, red_trim, seed=6))
    write_png_rgba(TEX / "block" / "infusion_pedestal_top.png", 16, 16, make_carved_masonry(slate, red_trim, top_style=True, seed=7))
    write_png_rgba(TEX / "block" / "awakening_altar_side.png", 16, 16, make_carved_masonry(slate, orange_trim, side_band=True, seed=8))
    write_png_rgba(TEX / "block" / "awakening_altar_bottom.png", 16, 16, make_carved_masonry(slate, orange_trim, seed=9))
    write_png_rgba(TEX / "block" / "awakening_pedestal_top.png", 16, 16, make_carved_masonry(slate, orange_trim, top_style=True, seed=10))
    count += 10

    # 2. Items: ingots (not essence_ingot), nuggets, gemstones
    for t in tiers + ["prosperity", "soulium"]:
        pal = PALETTES[t]
        write_png_rgba(TEX / "item" / f"{t}_ingot.png", 16, 16, make_ingot(pal))
        write_png_rgba(TEX / "item" / f"{t}_nugget.png", 16, 16, make_nugget(pal))
        write_png_rgba(TEX / "item" / f"{t}_gemstone.png", 16, 16, make_gemstone(pal))
        count += 3

    # 3. Essences (tier + fertilized + elemental + slime + armadillo)
    for t in tiers:
        write_png_rgba(TEX / "item" / f"{t}_essence.png", 16, 16, make_essence_item(PALETTES[t]))
        count += 1
    write_png_rgba(TEX / "item" / "fertilized_essence.png", 16, 16, make_essence_item(PALETTES["fertilized"]))
    count += 1
    for elem in ("air", "earth", "fire", "water"):
        write_png_rgba(TEX / "item" / "essence" / f"{elem}_essence.png", 16, 16, make_essence_item(PALETTES[elem]))
        count += 1
    write_png_rgba(TEX / "item" / "essence" / "slime_essence.png", 16, 16, make_slime_essence())
    write_png_rgba(TEX / "item" / "essence" / "armadillo_essence.png", 16, 16, make_armadillo_essence())
    count += 2

    # 4. Agglomeratios & dusts
    for agg in ("blank", "nature", "nether", "honey", "prismarine", "dye", "coral", "mystical_flower", "end"):
        write_png_rgba(TEX / "item" / f"{agg}_agglomeratio.png", 16, 16, make_agglomeratio(PALETTES[agg], seed=hash(agg) & 0xFF))
        count += 1
    for dname, pkey in [("soulium_dust", "soulium"), ("soul_dust", "soul_dust"), ("cognizant_dust", "cognizant")]:
        write_png_rgba(TEX / "item" / f"{dname}.png", 16, 16, make_agglomeratio(PALETTES[pkey], seed=hash(dname) & 0xFF))
        count += 1

    # 5. Experience droplet, mystical fertilizer, blank record
    write_png_rgba(TEX / "item" / "experience_droplet.png", 16, 16, make_xp_droplet())
    write_png_rgba(TEX / "item" / "mystical_fertilizer.png", 16, 16, make_mystical_fertilizer())
    write_png_rgba(TEX / "item" / "blank_record.png", 16, 16, make_blank_record())
    count += 3

    # 6. Bows, crossbows, fishing rods (all stages, all 6 tiers)
    for t in tiers:
        pal = PALETTES[t]
        write_png_rgba(TEX / "item" / "gear" / f"{t}_bow.png", 16, 16, make_bow(pal, 0))
        for st in range(3):
            write_png_rgba(TEX / "item" / "gear" / f"{t}_bow_pulling_{st}.png", 16, 16, make_bow(pal, st + 1))
        for cst in ("standby", "pulling_0", "pulling_1", "pulling_2", "arrow", "firework"):
            write_png_rgba(TEX / "item" / "gear" / f"{t}_crossbow_{cst}.png", 16, 16, make_crossbow(pal, cst))
        write_png_rgba(TEX / "item" / "gear" / f"{t}_fishing_rod.png", 16, 16, make_fishing_rod(pal, False))
        write_png_rgba(TEX / "item" / "gear" / f"{t}_fishing_rod_cast.png", 16, 16, make_fishing_rod(pal, True))
        count += 12

    # 7. Armor layers (6 tiers * 2 layers)
    for t in tiers:
        pal = PALETTES[t]
        write_png_rgba(TEX / "models" / "armor" / f"{t}_layer_1.png", 64, 32, make_armor_layer(pal, 1))
        write_png_rgba(TEX / "models" / "armor" / f"{t}_layer_2.png", 64, 32, make_armor_layer(pal, 2))
        count += 2

    # 8. Original launcher icon.png
    make_original_icon(ICON_PATH)
    count += 1

    print(f"Generated {count} 100% original procedural PNG textures (including icon.png).")


if __name__ == "__main__":
    main()
