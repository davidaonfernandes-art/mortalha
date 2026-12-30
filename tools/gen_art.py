#!/usr/bin/env python3
"""Gera as artes do launcher Mortalha (hero.png e icon.png) em pixel art procedural.

Uso: python3 tools/gen_art.py
Saída: launcher/assets/art/hero.png (1816x720) e launcher/assets/art/icon.png (256x256)
"""
import math
import os
import random

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ART = os.path.join(ROOT, "launcher", "assets", "art")
os.makedirs(ART, exist_ok=True)

LW, LH = 454, 180  # "pixels" lógicos do cenário
SCALE = 4


def lerp(a, b, t):
    return a + (b - a) * t


def hexc(s):
    s = s.lstrip("#")
    return np.array([int(s[i : i + 2], 16) for i in (0, 2, 4)], dtype=np.float64)


def add_glow(arr, cx, cy, radius, color, strength=1.0, power=2.0):
    """Brilho radial aditivo sobre um array float RGB (H, W, 3)."""
    h, w, _ = arr.shape
    ys, xs = np.mgrid[0:h, 0:w]
    d = np.sqrt((xs - cx) ** 2 + (ys - cy) ** 2) / radius
    fall = np.clip(1.0 - d, 0.0, 1.0) ** power * strength
    arr += fall[..., None] * color[None, None, :]


def draw_ghost(img, x, y, scale=1, tint=(205, 236, 226), alpha=200):
    """Fantasminha (mortalha) simples em pixel art."""
    overlay = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(overlay)
    px = [(0, 2), (1, 1), (2, 1), (3, 0), (4, 0), (5, 1), (6, 1), (7, 2),
          (7, 6), (6, 7), (6, 6), (5, 8), (4, 7), (3, 8), (2, 6), (1, 7), (0, 6)]
    for (dx, dy) in px:
        d.rectangle([x + dx * scale, y + dy * scale, x + (dx + 1) * scale - 1, y + (dy + 1) * scale - 1],
                    fill=tint + (alpha,))
    # olhos
    for ex in (2, 5):
        d.rectangle([x + ex * scale, y + 3 * scale, x + (ex + 1) * scale - 1, y + 4 * scale - 1],
                    fill=(20, 14, 34, 230))
    img.alpha_composite(overlay)


def draw_tree(draw, x, y, length, angle, depth, color, rng, width=1):
    if depth <= 0 or length < 2:
        return
    x2 = x + math.cos(angle) * length
    y2 = y + math.sin(angle) * length
    draw.line([(x, y), (x2, y2)], fill=color, width=width)
    n = 2 if depth > 1 else rng.choice([1, 2])
    for i in range(n):
        spread = rng.uniform(0.35, 0.8) * (1 if i % 2 == 0 else -1)
        draw_tree(draw, x2, y2, length * rng.uniform(0.62, 0.8), angle + spread, depth - 1, color, rng, width)
    if rng.random() < 0.35:
        draw_tree(draw, x2, y2, length * 0.6, angle + rng.uniform(-0.2, 0.2), depth - 1, color, rng, width)


def build_hero():
    rng = random.Random(20261229)
    W, H = LW, LH
    ys = np.arange(H, dtype=np.float64)
    t = ys / (H - 1)

    # ---------- céu ----------
    stops = [
        (0.00, "#070611"),
        (0.30, "#120c24"),
        (0.52, "#2a1034"),
        (0.66, "#4d1738"),
        (0.74, "#7a2338"),
        (0.80, "#3a1229"),
        (1.00, "#120b18"),
    ]
    sky = np.zeros((H, 3))
    for i in range(len(stops) - 1):
        t0, c0 = stops[i]
        t1, c1 = stops[i + 1]
        m = (t >= t0) & (t <= t1)
        k = (t[m] - t0) / (t1 - t0)
        sky[m] = hexc(c0)[None, :] * (1 - k[:, None]) + hexc(c1)[None, :] * k[:, None]
    arr = np.repeat(sky[:, None, :], W, axis=1).astype(np.float64)

    # estrelas
    for _ in range(230):
        sx, sy = rng.randrange(0, W), rng.randrange(0, 112)
        b = rng.uniform(0.25, 1.0) * (1 - sy / 150)
        col = np.array([255, 232, 214]) if rng.random() < 0.7 else np.array([190, 210, 255])
        arr[sy, sx] += col * b
        if rng.random() < 0.04:
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                if 0 <= sx + dx < W and 0 <= sy + dy < H:
                    arr[sy + dy, sx + dx] += col * b * 0.35

    # ---------- lua de sangue ----------
    mx, my, mr = 336, 50, 30
    # halo
    for r, s in ((mr + 26, 0.10), (mr + 16, 0.13), (mr + 8, 0.18)):
        add_glow(arr, mx, my, r + 14, hexc("#ff4d5a"), 0.55, 2.4)
    yy, xx = np.mgrid[0:H, 0:W]
    dist = np.sqrt((xx - mx) ** 2 + (yy - my) ** 2)
    inside = dist <= mr
    # corpo da lua com sombreado (mais clara à esquerda/topo)
    light = np.clip(1.0 - ((xx - (mx - 9)) ** 2 + (yy - (my - 9)) ** 2) / (mr * mr * 2.1), 0.0, 1.0)
    body_a = hexc("#c23a4b")
    body_b = hexc("#ffc2a8")
    moon_rgb = body_a[None, None, :] * (1 - light[..., None]) + body_b[None, None, :] * light[..., None]
    # borda suave
    edge = np.clip((mr - dist) / 1.6, 0.0, 1.0)[..., None]
    arr = arr * (1 - edge) + moon_rgb * edge
    # crateras
    for (cx, cy, cr, dark) in [(-9, -6, 6, 0.35), (6, 4, 8, 0.30), (-3, 12, 4, 0.28), (14, -10, 4, 0.32),
                               (-15, 7, 3, 0.25), (2, -14, 3, 0.3), (-1, 0, 2, 0.22)]:
        dd = np.sqrt((xx - (mx + cx)) ** 2 + (yy - (my + cy)) ** 2) / cr
        m = np.clip(1.0 - dd, 0.0, 1.0) * inside
        arr -= m[..., None] * np.array([70, 40, 50]) * dark * 2.2
        # realce inferior
        dd2 = np.sqrt((xx - (mx + cx + 1)) ** 2 + (yy - (my + cy + 1.5)) ** 2) / (cr * 0.8)
        m2 = np.clip(1.0 - dd2, 0.0, 1.0) * inside * 0.35
        arr += m2[..., None] * np.array([60, 30, 25]) * dark

    # nuvens finas cruzando a lua
    cloud_layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    cd = ImageDraw.Draw(cloud_layer)
    for (cx, cy, cw, ch, a) in [(300, 62, 120, 2, 120), (322, 68, 90, 1, 100), (268, 40, 70, 2, 70),
                                (350, 82, 130, 2, 80), (240, 86, 150, 1, 60)]:
        cd.rectangle([cx, cy, cx + cw, cy + ch], fill=(26, 15, 42, a))
    arr_img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), "RGB").convert("RGBA")
    arr_img.alpha_composite(cloud_layer)
    img = arr_img

    # ---------- montanhas distantes ----------
    d = ImageDraw.Draw(img)
    base1 = 112
    pts = [(0, 132)]
    x = 0
    y = base1
    while x <= W:
        pts.append((x, y))
        x += rng.randint(8, 22)
        y = max(96, min(124, y + rng.randint(-9, 8)))
    pts += [(W, 132), (W, H), (0, H)]
    d.polygon(pts, fill=(38, 22, 66, 255))
    # neve/realce nas cristas
    for i in range(1, len(pts) - 3):
        if rng.random() < 0.5:
            x0, y0 = pts[i]
            d.line([(x0, y0 + 1), (x0 + rng.randint(4, 9), y0 + 2)], fill=(88, 52, 112, 255))

    pts2 = [(0, 136)]
    x = 0
    y = 124
    while x <= W:
        pts2.append((x, y))
        x += rng.randint(10, 26)
        y = max(114, min(134, y + rng.randint(-6, 6)))
    pts2 += [(W, 136), (W, H), (0, H)]
    d.polygon(pts2, fill=(24, 14, 44, 255))

    # ---------- fortaleza gótica ao longe ----------
    fx, fy = 372, 118
    d.polygon([(fx - 26, 128), (fx - 8, 118), (fx + 18, 116), (fx + 40, 130)], fill=(16, 10, 30, 255))
    towers = [(fx - 2, 100, 5, 22), (fx + 6, 92, 6, 30), (fx + 15, 102, 5, 20), (fx - 10, 106, 4, 16)]
    for (tx, ty, tw, th) in towers:
        d.rectangle([tx, ty, tx + tw, ty + th], fill=(14, 9, 27, 255))
        d.polygon([(tx - 1, ty), (tx + tw / 2, ty - 9), (tx + tw + 1, ty)], fill=(14, 9, 27, 255))
        # janelas acesas
        for k in range(max(1, th // 9)):
            if rng.random() < 0.8:
                wx = tx + rng.randint(1, max(1, tw - 2))
                wy = ty + 4 + k * 7
                d.point((wx, wy), fill=(255, 176, 84, 255))
                d.point((wx, wy + 1), fill=(255, 120, 60, 255))

    # ---------- árvores retorcidas (silhueta) ----------
    trees = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    td = ImageDraw.Draw(trees)
    for (tx, ty, ln, ang, depth) in [(196, 130, 15, -math.pi / 2 - 0.12, 5), (42, 131, 18, -math.pi / 2 + 0.18, 5),
                                     (286, 129, 13, -math.pi / 2 + 0.2, 4), (432, 134, 20, -math.pi / 2 - 0.22, 5),
                                     (150, 131, 11, -math.pi / 2 - 0.05, 4)]:
        draw_tree(td, tx, ty, ln, ang, depth, (11, 7, 20, 255), rng, 1)
    img.alpha_composite(trees)

    # ---------- névoa ----------
    fog = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    fd = ImageDraw.Draw(fog)
    for (fx0, fy0, fw, fh, col, a) in [(0, 120, 200, 3, (120, 80, 150), 46), (150, 125, 240, 3, (150, 80, 130), 40),
                                       (260, 130, 190, 2, (200, 100, 120), 36), (60, 135, 300, 3, (90, 70, 140), 30)]:
        fd.rectangle([fx0, fy0, fx0 + fw, fy0 + fh], fill=col + (a,))
    fog = fog.filter(ImageFilter.GaussianBlur(1.6))
    img.alpha_composite(fog)

    # ---------- fantasmas ----------
    for (gx, gy, sc, al) in [(246, 56, 1, 150), (292, 84, 1, 120), (398, 70, 1, 110), (212, 92, 1, 90),
                             (356, 44, 1, 100)]:
        draw_ghost(img, gx, gy, sc, alpha=al)

    # ---------- rocha / subsolo (corte lateral) ----------
    d = ImageDraw.Draw(img)
    ground_top = []
    for x in range(0, W + 1, 1):
        yy = 133 + int(2.2 * math.sin(x * 0.045) + 1.4 * math.sin(x * 0.13 + 1.2))
        ground_top.append((x, yy))
    poly = ground_top + [(W, H), (0, H)]
    d.polygon(poly, fill=(20, 14, 28, 255))

    # camadas de terra
    for layer, (off, col) in enumerate([(8, (28, 20, 38)), (22, (24, 17, 34)), (40, (30, 18, 32))]):
        pts = [(x, yy + off + int(2 * math.sin(x * 0.06 + layer))) for x, yy in ground_top]
        pts += [(W, H), (0, H)]
        d.polygon(pts, fill=col + (255,))
    # pedras / detalhes
    for _ in range(260):
        px = rng.randrange(0, W)
        py = rng.randrange(140, H)
        c = rng.choice([(44, 33, 58), (36, 26, 48), (52, 34, 50), (30, 22, 40)])
        d.point((px, py), fill=c + (255,))
        if rng.random() < 0.25:
            d.line([(px, py), (px + rng.randint(1, 3), py)], fill=c + (255,))

    # caverna do inferno (corte no canto inferior direito)
    cave = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    cdw = ImageDraw.Draw(cave)
    cdw.pieslice([300, 132, 500, 240], 180, 360, fill=(0, 0, 0, 0))
    # teto da caverna (arco)
    cdw.polygon([(316, H), (322, 156), (340, 148), (362, 150), (382, 143), (404, 149), (424, 146), (444, 153), (462, 150), (470, H)],
                fill=(12, 8, 18, 255))
    img.alpha_composite(cave)
    # interior da caverna (lava) recortado
    interior = np.zeros((H, W), dtype=np.float64)
    yy, xx = np.mgrid[0:H, 0:W]
    # região abaixo do arco
    arch_y = np.interp(xx[0], [316, 322, 340, 362, 382, 404, 424, 444, 462, 470], [H, 156, 148, 150, 143, 149, 146, 153, 150, H])
    reg = (xx >= 322) & (xx <= 462) & (yy >= arch_y[None, :])
    lava_level = 168 + 1.5 * np.sin(xx * 0.25)
    lava = reg & (yy >= lava_level)
    glowmask = reg & (~lava)
    base = np.array(img.convert("RGB")).astype(np.float64)
    # interior da caverna: rocha escura com brilho quente
    cave_rgb = np.zeros((H, W, 3)) + np.array([34.0, 14.0, 18.0])[None, None, :]
    add_glow(cave_rgb, 392, 166, 64, np.array([150, 44, 16]), 0.75, 1.8)
    base[reg] = cave_rgb[reg]
    # lava: vermelho-alaranjado profundo com núcleo amarelo
    lava_rgb = np.zeros((H, W, 3))
    depth = np.clip((yy - lava_level) / 14.0, 0, 1)
    lava_rgb[..., 0] = lerp(255, 158, depth)
    lava_rgb[..., 1] = lerp(104, 30, depth)
    lava_rgb[..., 2] = lerp(26, 12, depth)
    hot = np.clip(1.0 - np.abs(yy - lava_level - 2.0) / 3.0, 0, 1)
    lava_rgb[..., 1] += hot * 80
    lava_rgb[..., 2] += hot * 22
    # ondulação da superfície
    ripple = np.sin(xx * 0.35 + yy * 0.6) * 8
    lava_rgb[..., 1] += ripple
    base[lava] = lava_rgb[lava]
    # reflexo quente nas bordas da caverna
    add_glow(base, 392, 168, 90, np.array([190, 70, 24]), 0.18, 2.4)
    # estalactites
    d = ImageDraw.Draw(Image.fromarray(np.clip(base, 0, 255).astype(np.uint8)))
    img = Image.fromarray(np.clip(base, 0, 255).astype(np.uint8), "RGB").convert("RGBA")
    d = ImageDraw.Draw(img)
    for (sx, sl) in [(334, 9), (350, 6), (372, 8), (398, 5), (414, 10), (438, 7), (452, 6)]:
        top = int(np.interp(sx, [322, 340, 362, 382, 404, 424, 444, 462], [156, 148, 150, 143, 149, 146, 153, 150])) - 1
        d.polygon([(sx - 2, top), (sx + 2, top), (sx, top + sl)], fill=(12, 8, 18, 255))
    # brasas / faíscas
    for _ in range(26):
        ex = rng.randrange(330, 452)
        ey = rng.randrange(146, 170)
        if ey < 168:
            d.point((ex, ey), fill=(255, rng.randrange(150, 230), 80, 255))
            if rng.random() < 0.3:
                d.point((ex + 1, ey), fill=(255, 120, 50, 255))

    # ---------- cristais vermelhos no solo ----------
    for (cx, cy, sz) in [(258, 142, 6), (266, 139, 4), (276, 143, 4), (60, 142, 4), (70, 139, 3), (134, 142, 5),
                         (142, 139, 3), (226, 144, 3), (206, 141, 4)]:
        d.polygon([(cx, cy - sz), (cx + 2, cy), (cx, cy + sz // 2), (cx - 2, cy)], fill=(176, 40, 70, 255))
        d.line([(cx, cy - sz + 1), (cx, cy + 1)], fill=(255, 140, 160, 255))
        d.point((cx + 1, cy), fill=(255, 80, 110, 255))

    # ---------- herói com tocha ----------
    hx, hy = 232, 133  # pés
    # brilho da tocha (antes do sprite)
    base = np.array(img.convert("RGB")).astype(np.float64)
    add_glow(base, hx + 12, hy - 11, 26, np.array([255, 150, 60]), 0.38, 2.0)
    add_glow(base, hx + 12, hy - 11, 9, np.array([255, 214, 130]), 0.55, 2.2)
    img = Image.fromarray(np.clip(base, 0, 255).astype(np.uint8), "RGB").convert("RGBA")
    d = ImageDraw.Draw(img)
    # capa / corpo
    d.polygon([(hx - 4, hy), (hx - 3, hy - 9), (hx, hy - 14), (hx + 3, hy - 10), (hx + 4, hy)], fill=(22, 15, 34, 255))
    d.line([(hx + 3, hy - 9), (hx + 4, hy - 1)], fill=(120, 58, 84, 255))  # luz da lua na capa
    # capuz
    d.polygon([(hx - 3, hy - 12), (hx, hy - 18), (hx + 3, hy - 12), (hx + 2, hy - 10), (hx - 2, hy - 10)], fill=(28, 19, 42, 255))
    d.line([(hx + 3, hy - 16), (hx + 3, hy - 11)], fill=(150, 74, 96, 255))
    # rosto pálido
    d.rectangle([hx - 1, hy - 14, hx + 1, hy - 12], fill=(224, 208, 198, 255))
    # cachecol carmesim
    d.line([(hx - 3, hy - 10), (hx + 2, hy - 10)], fill=(196, 56, 70, 255))
    d.line([(hx - 4, hy - 9), (hx - 6, hy - 7)], fill=(160, 40, 56, 255))
    # braço e tocha
    d.line([(hx + 2, hy - 9), (hx + 7, hy - 10)], fill=(30, 20, 44, 255))
    d.line([(hx + 8, hy - 15), (hx + 8, hy - 6)], fill=(92, 62, 44, 255))
    d.rectangle([hx + 6, hy - 19, hx + 10, hy - 15], fill=(255, 120, 40, 255))
    d.rectangle([hx + 7, hy - 21, hx + 9, hy - 16], fill=(255, 196, 84, 255))
    d.point((hx + 8, hy - 23), fill=(255, 240, 170, 255))
    # pernas
    d.line([(hx - 2, hy - 1), (hx - 2, hy)], fill=(14, 10, 22, 255))
    d.line([(hx + 2, hy - 1), (hx + 2, hy)], fill=(14, 10, 22, 255))

    # tufos de grama morta / viva
    for _ in range(110):
        gx = rng.randrange(0, W)
        gy = 133 + int(2.2 * math.sin(gx * 0.045) + 1.4 * math.sin(gx * 0.13 + 1.2))
        col = rng.choice([(50, 96, 78), (38, 76, 66), (74, 112, 86), (88, 70, 96)])
        d.line([(gx, gy), (gx + rng.choice([-1, 0, 1]), gy - rng.randint(1, 3))], fill=col + (255,))

    # vaga-lumes
    base = np.array(img.convert("RGB")).astype(np.float64)
    for _ in range(18):
        fx = rng.randrange(170, 440)
        fy = rng.randrange(70, 150)
        add_glow(base, fx, fy, 5, np.array([255, 196, 90]), 0.5, 2.2)
        base[int(fy), int(fx)] = [255, 240, 180]
    arr = np.clip(base, 0, 255)

    # vinheta
    yy, xx = np.mgrid[0:H, 0:W]
    vig = 1.0 - 0.35 * (((xx - W * 0.56) / (W * 0.62)) ** 2 + ((yy - H * 0.42) / (H * 0.75)) ** 2)
    arr = arr * np.clip(vig, 0.45, 1.0)[..., None]

    # ---------- upscale pixelado ----------
    big = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), "RGB").resize((W * SCALE, H * SCALE), Image.NEAREST)
    BW, BH = W * SCALE, H * SCALE
    b = np.array(big).astype(np.float64)
    yb, xb = np.mgrid[0:BH, 0:BW]
    u = xb / (BW - 1)
    v = yb / (BH - 1)
    # escurece a esquerda para o texto da interface
    left = np.interp(u, [0.0, 0.20, 0.36, 0.50, 0.66], [0.955, 0.90, 0.70, 0.28, 0.0])
    left = np.clip(left, 0, 1)[..., None]
    panel = np.array([11.0, 9.0, 17.0])[None, None, :]
    b = b * (1 - left) + panel * left
    # escurece topo (badge) e base (botão)
    top = np.interp(v, [0.0, 0.16, 0.30], [0.55, 0.25, 0.0])[..., None]
    bot = np.interp(v, [0.62, 0.82, 1.0], [0.0, 0.30, 0.78])[..., None]
    dark = np.clip(top + bot, 0, 1)
    b = b * (1 - dark) + panel * dark
    rgb = Image.fromarray(np.clip(b, 0, 255).astype(np.uint8), "RGB").convert("RGBA")
    # máscara de cantos arredondados (supersampling)
    r = 20 * SCALE
    ss = 4
    mask = Image.new("L", (BW * ss, BH * ss), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle([0, 0, BW * ss - 1, BH * ss - 1], radius=r * ss, fill=255)
    mask = mask.resize((BW, BH), Image.LANCZOS)
    rgb.putalpha(mask)
    rgb.save(os.path.join(ART, "hero.png"))
    print("hero.png", rgb.size)


def build_icon():
    """Emblema: capuz com caveira e brilho carmesim, 24x24 pixels lógicos -> 256x256."""
    grid = [
        "........................",
        ".........HHHHHH.........",
        ".......HHHHHHHHHH.......",
        "......HHHHHHHHHHHH......",
        ".....HHHHHHHHHHHHHH.....",
        ".....HHHHHSSSSHHHHH.....",
        "....HHHHSSSSSSSSHHHH....",
        "....HHHSSSSSSSSSSHHH....",
        "....HHHSSSSSSSSSSHHH....",
        "....HHHSSEEESSEEEHHH....",
        "....HHHSSEEESSEEEHHH....",
        "....HHHSSSSSSSSSSHHH....",
        "....HHHSSSSSSSSSSHHH....",
        "....HHHHSSSMMSSSHHHH....",
        ".....HHHSSSSSSSSHHH.....",
        ".....HHHHSSSSSSHHHH.....",
        "....CCCCCHHHHHCCCCC.....",
        "...CCCCCCCHHHCCCCCCC....",
        "..CCCCCCCCCHCCCCCCCCC...",
        "..CCCCCCCCCCCCCCCCCCC...",
        ".CCCCCCCCCCCCCCCCCCCCC..",
        ".CCCCCCCCCCCCCCCCCCCCC..",
        "........................",
        "........................",
    ]
    palette = {
        "H": (64, 34, 78),  # capuz
        "C": (44, 24, 58),  # manto
        "S": (232, 222, 208),  # caveira
        "E": (22, 12, 30),  # órbitas
        "M": (150, 120, 124),  # mandíbula
    }
    S = 10
    W = 24 * S
    img = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # fundo com gradiente vertical
    for y in range(W):
        t = y / (W - 1)
        col = (int(lerp(26, 15, t)), int(lerp(18, 10, t)), int(lerp(38, 24, t)), 255)
        d.line([(0, y), (W, y)], fill=col)
    # moldura dourada
    gold = (214, 170, 96, 255)
    gold_d = (138, 96, 52, 255)
    d.rectangle([7, 7, W - 9, W - 9], outline=gold, width=6)
    d.rectangle([15, 15, W - 17, W - 17], outline=gold_d, width=2)
    # cantos ornamentais
    for cx, cy in ((7, 7), (W - 13, 7), (7, W - 13), (W - 13, W - 13)):
        d.rectangle([cx, cy, cx + 5, cy + 5], fill=gold)
    # brilho avermelhado atrás do emblema
    glow = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse([W * 0.18, W * 0.20, W * 0.82, W * 0.84], fill=(150, 36, 54, 150))
    glow = glow.filter(ImageFilter.GaussianBlur(26))
    # recorta o brilho para dentro da moldura
    clip = Image.new("L", (W, W), 0)
    ImageDraw.Draw(clip).rectangle([17, 17, W - 18, W - 18], fill=255)
    img.paste(glow, (0, 0), Image.composite(glow.split()[3], Image.new("L", (W, W), 0), clip))
    d = ImageDraw.Draw(img)
    # emblema ampliado
    ox, oy = (24 - 22) // 2, 0
    for iy, row in enumerate(grid):
        for ix, ch in enumerate(row):
            if ch == ".":
                continue
            x0, y0 = (ox + ix) * S, (oy + iy) * S
            base = palette[ch]
            d.rectangle([x0, y0, x0 + S - 1, y0 + S - 1], fill=base + (255,))
            if ch == "H":
                # realce no topo esquerdo do capuz
                if iy < 8 and ix < 13:
                    d.rectangle([x0, y0, x0 + S - 1, y0 + S - 1], fill=(84, 46, 100, 255))
                if iy >= 12:
                    d.rectangle([x0, y0, x0 + S - 1, y0 + S - 1], fill=(50, 26, 62, 255))
            if ch == "S":
                if ix > 13:
                    d.rectangle([x0, y0, x0 + S - 1, y0 + S - 1], fill=(248, 242, 232, 255))
                elif ix < 9:
                    d.rectangle([x0, y0, x0 + S - 1, y0 + S - 1], fill=(200, 188, 176, 255))
            if ch == "C":
                d.rectangle([x0, y0, x0 + S - 1, y0 + S - 1], fill=(52, 28, 68, 255))
    # olhos brilhando em vermelho
    for ix in (8, 15):
        x0, y0 = (ox + ix) * S, 10 * S
        d.rectangle([x0 + 1, y0 + 1, x0 + S - 2, y0 + S - 2], fill=(255, 90, 90, 255))
        d.rectangle([x0 + 2, y0 + 2, x0 + S - 3, y0 + S - 3], fill=(255, 220, 170, 255))
    glow2 = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    g2 = ImageDraw.Draw(glow2)
    for ix in (8, 15):
        g2.ellipse([(ox + ix) * S - 4, 10 * S - 2, (ox + ix) * S + S + 4, 10 * S + S + 2], fill=(255, 70, 70, 130))
    glow2 = glow2.filter(ImageFilter.GaussianBlur(10))
    img.alpha_composite(glow2)
    # máscara externa arredondada
    ss = 4
    mask = Image.new("L", (W * ss, W * ss), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, W * ss - 1, W * ss - 1], radius=54 * ss, fill=255)
    mask = mask.resize((W, W), Image.LANCZOS)
    # como o alpha original é 255 dentro do quadrado, aplicamos a máscara
    a = np.array(img)
    a[..., 3] = np.minimum(a[..., 3], np.array(mask))
    out = Image.fromarray(a, "RGBA")
    out.save(os.path.join(ART, "icon.png"))
    print("icon.png", out.size)


if __name__ == "__main__":
    build_hero()
    build_icon()
