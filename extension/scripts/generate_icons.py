import os
import struct
import zlib
import math

OUT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "assets", "icons"))
os.makedirs(OUT_DIR, exist_ok=True)


def shield_sdf(nx, ny):
    x = abs(nx)
    y = ny
    if y < -0.78:
        return 1.0
    if y < -0.58:
        t = (y + 0.78) / 0.20
        half_w = 0.08 + 0.64 * (1.0 - (1.0 - t) ** 2.0)
        top_bump = -0.78 + 0.14 * (x / 0.72) ** 2 if x <= 0.72 else 1.0
        if y < top_bump:
            return 1.0
        return x - half_w
    if y < 0.08:
        t = (y + 0.58) / 0.66
        half_w = 0.72 - 0.06 * t
        return x - half_w
    if y <= 0.88:
        t = (y - 0.08) / 0.80
        half_w = 0.66 * (1.0 - t ** 1.45)
        return x - half_w
    return 1.0


def seg_dist(nx, ny, ax, ay, bx, by):
    vx, vy = bx - ax, by - ay
    wx, wy = nx - ax, ny - ay
    denom = vx * vx + vy * vy
    t = max(0.0, min(1.0, (wx * vx + wy * vy) / denom))
    px, py = ax + t * vx, ay + t * vy
    return math.hypot(nx - px, ny - py)


def mark_dist(nx, ny, active=True):
    if active:
        return min(
            seg_dist(nx, ny, -0.30, 0.02, -0.06, 0.26),
            seg_dist(nx, ny, -0.06, 0.26, 0.35, -0.22),
        )
    return min(
        seg_dist(nx, ny, -0.18, -0.24, -0.18, 0.24),
        seg_dist(nx, ny, 0.18, -0.24, 0.18, 0.24),
    )


def render(size, active=True):
    pixels = bytearray(size * size * 4)
    c1 = (118, 214, 138) if active else (156, 163, 175)
    c2 = (74, 156, 92) if active else (107, 114, 128)
    ss = 3 if size <= 32 else 2
    for py in range(size):
        for px in range(size):
            r_acc = g_acc = b_acc = a_acc = 0.0
            for sy in range(ss):
                for sx in range(ss):
                    u = (px + (sx + 0.5) / ss) / size * 2.0 - 1.0
                    v = (py + (sy + 0.5) / ss) / size * 2.0 - 1.0
                    d = shield_sdf(u, v)
                    if d <= 0.0:
                        t = max(0.0, min(1.0, (v + 0.8) / 1.65))
                        r = c1[0] * (1 - t) + c2[0] * t
                        g = c1[1] * (1 - t) + c2[1] * t
                        b = c1[2] * (1 - t) + c2[2] * t
                        if d > -0.075:
                            r = min(255.0, r * 1.08)
                            g = min(255.0, g * 1.08)
                            b = min(255.0, b * 1.08)
                        thickness = 0.135 if size <= 16 else 0.115
                        if mark_dist(u, v, active) < thickness:
                            r, g, b = 255.0, 255.0, 255.0
                        r_acc += r
                        g_acc += g
                        b_acc += b
                        a_acc += 255.0
            n = ss * ss
            idx = (py * size + px) * 4
            if a_acc > 0:
                cnt = a_acc / 255.0
                pixels[idx] = int(round(r_acc / cnt))
                pixels[idx + 1] = int(round(g_acc / cnt))
                pixels[idx + 2] = int(round(b_acc / cnt))
                pixels[idx + 3] = int(round(a_acc / n))
    return bytes(pixels)


def write_png(path, size, rgba):
    def chunk(tag, data):
        c = tag + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)

    raw = bytearray()
    stride = size * 4
    for y in range(size):
        raw.append(0)
        raw.extend(rgba[y * stride : (y + 1) * stride])
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )
    with open(path, "wb") as f:
        f.write(png)


for sz in (16, 32, 48, 128):
    write_png(os.path.join(OUT_DIR, f"icon-{sz}.png"), sz, render(sz, True))
    write_png(os.path.join(OUT_DIR, f"icon-paused-{sz}.png"), sz, render(sz, False))

print(f"Generated 8 MV3 shield icons in {OUT_DIR}")
