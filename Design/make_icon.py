"""Icône de Glypho : un G en tube brillant qui suit la forme d'une tuile d'icône.

Produit, depuis la racine du dépôt (python3 Design/make_icon.py) :
  - Design/Glypho-icon.svg         icône claire complète (README, site)
  - Design/Glypho-icon-pack.svg    version allégée, à copier dans le pack Trilium (custom/glypho.svg)
  - Design/Glypho-icon-dark.svg    variante sombre (README en mode sombre)
  - Design/icon.png                1024 × 1024 avec marge et ombre, pour `pnpm tauri icon`
  - Design/icon-dark.png           la même en variante sombre
  - Design/IconComposer/1-g.png    calque pour Icon Composer (macOS 26)
  - src-tauri/icons/AppIcon.icon/  icône Icon Composer claire / sombre (bundle.icon)
  - src/assets/app-icon.png        icône affichée dans l'app (À propos, accueil)

Prérequis : pip install cairosvg pillow
"""

import io
import json
import math
import os
import shutil

import cairosvg
from PIL import Image, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Fond nuit : la variante sombre descend presque au noir
LIGHT_FROM, LIGHT_TO = "#2B2D42", "#0B0C14"
DARK_FROM, DARK_TO = "#191A24", "#030305"

# Couleurs le long du G, de l'extrémité haute au bout de la barre
COLORS = [(0, "#35E0F2"), (0.3, "#4F7BFF"), (0.55, "#9B4DFF"), (0.78, "#F0479F"), (1, "#FF9A6B")]

# Tracé du G, dans le repère d'une icône de 824 px posée à 100 px du bord
LEFT, RIGHT, TOP, BOTTOM, CORNER = 292, 732, 292, 732, 150
BAR_END = 540
STEP = 1.6  # distance entre deux points du tracé
CHUNK = 12  # points par tronçon d'une même couleur
LAYERS = 22  # couches superposées qui donnent le volume du tube
WIDTH = 144  # diamètre du tube


def line(a, b):
    n = max(2, int(math.dist(a, b) / STEP))
    return [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n) for i in range(n + 1)]


def arc(cx, cy, r, start, end):
    n = max(2, int(abs(math.radians(end - start)) * r / STEP))
    angles = (math.radians(start + (end - start) * i / n) for i in range(n + 1))
    return [(cx + r * math.cos(a), cy + r * math.sin(a)) for a in angles]


def g_path():
    r = CORNER
    return (
        line((RIGHT - 40, TOP), (LEFT + r, TOP))
        + arc(LEFT + r, TOP + r, r, 270, 180)
        + line((LEFT, TOP + r), (LEFT, BOTTOM - r))
        + arc(LEFT + r, BOTTOM - r, r, 180, 90)
        + line((LEFT + r, BOTTOM), (RIGHT - r, BOTTOM))
        + arc(RIGHT - r, BOTTOM - r, r, 90, 0)
        + line((RIGHT, BOTTOM - r), (RIGHT, 512))
        + line((RIGHT, 512), (BAR_END, 512))
    )


def color_at(t):
    for (a, ca), (b, cb) in zip(COLORS, COLORS[1:]):
        if a <= t <= b:
            k = (t - a) / (b - a)
            x = [int(ca[i : i + 2], 16) for i in (1, 3, 5)]
            y = [int(cb[i : i + 2], 16) for i in (1, 3, 5)]
            return [x[j] + (y[j] - x[j]) * k for j in range(3)]
    raise ValueError(t)


def mixed(color, towards, k):
    return "#" + "".join(f"{round(v + (towards - v) * k):02x}" for v in color)


def chunks(size=CHUNK):
    """Tronçons (points « x,y », position de 0 à 1) qui se recouvrent d'un point."""
    points = g_path()
    total = len(points) - 1
    for i in range(0, total, size):
        part = points[i : i + size + 1]
        # Dans un tronçon long (version allégée), un point sur quatre suffit
        kept = part[::4] + [part[-1]] if size > CHUNK else part
        yield " ".join(f"{x:.1f},{y:.1f}" for x, y in kept), (i + (len(part) - 1) / 2) / total


def tube(layers=LAYERS, size=CHUNK):
    """Le G en volume : des traits de plus en plus fins et clairs, décalés vers la lumière.

    Un dégradé SVG ne peut pas suivre un tracé : la couleur change tronçon par tronçon.
    """
    parts = list(chunks(size))
    out = []
    for j in range(layers):
        t = j / (layers - 1)
        width = WIDTH - (WIDTH - 20) * t
        towards, k = (255, 0.62 * ((t - 0.4) / 0.6) ** 1.7) if t >= 0.4 else (0, 0.5 * (1 - t / 0.4))
        out.append(f'<g stroke-width="{width:.1f}" transform="translate({-18 * t:.1f} {-27 * t:.1f})">')
        out += [f'<polyline points="{pts}" stroke="{mixed(color_at(pos), towards, k)}"/>' for pts, pos in parts]
        out.append("</g>")
    return '<g fill="none" stroke-linecap="round" stroke-linejoin="round">' + "".join(out) + "</g>"


def drop_shadow():
    """Ombre portée du G sur le fond ; macOS 26 ajoute la sienne au calque Icon Composer."""
    pts = " ".join(f"{x:.1f},{y:.1f}" for x, y in g_path()[::5])
    return (
        f'<g opacity="0.35"><polyline points="{pts}" fill="none" stroke="#000000" stroke-width="124" '
        'stroke-linecap="round" stroke-linejoin="round" transform="translate(10 30)"/></g>'
    )


def full_bleed(body):
    """Passe du repère de l'icône de 824 px au canevas complet de 1024."""
    return f'<g transform="scale({1024 / 824:.6f}) translate(-100 -100)">{body}</g>'


def svg(body, defs=""):
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">'
        f"<defs>{defs}</defs>{body}</svg>"
    )


def full_icon(dark=False, inset=0, radius=230, body_g=None):
    """Icône complète, carré arrondi de (1024 - 2 × inset) px."""
    size = 1024 - 2 * inset
    top, bottom = (DARK_FROM, DARK_TO) if dark else (LIGHT_FROM, LIGHT_TO)
    defs = f'<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient>'
    scale = size / 1024
    body = (
        f'<rect x="{inset}" y="{inset}" width="{size}" height="{size}" rx="{radius * scale}" fill="url(#bg)"/>'
        f'<g transform="translate({inset} {inset}) scale({scale})">{full_bleed(drop_shadow() + (body_g or tube()))}</g>'
    )
    return svg(body, defs)


def render(s, size=1024):
    return Image.open(io.BytesIO(cairosvg.svg2png(bytestring=s.encode(), output_width=size, output_height=size))).convert("RGBA")


def with_shadow(icon):
    """Icône de 824 px centrée sur 1024, avec une ombre douce (comme les icônes du Mac)."""
    alpha = icon.getchannel("A").filter(ImageFilter.GaussianBlur(18)).point(lambda v: int(v * 0.35))
    shadow = Image.new("RGBA", icon.size, (0, 0, 0, 0))
    shadow.putalpha(alpha)
    out = Image.new("RGBA", icon.size, (0, 0, 0, 0))
    out.paste(shadow, (0, 12), shadow)
    out.alpha_composite(icon)
    return out


def p3(hex_color):
    h = hex_color.lstrip("#")
    r, g, b = (int(h[i : i + 2], 16) / 255 for i in (0, 2, 4))
    return f"display-p3:{r:.5f},{g:.5f},{b:.5f},1.00000"


def icon_json():
    return {
        "fill-specializations": [
            {"value": {"linear-gradient": [p3(LIGHT_FROM), p3(LIGHT_TO)]}},
            {"appearance": "dark", "value": {"linear-gradient": [p3(DARK_FROM), p3(DARK_TO)]}},
        ],
        "groups": [
            {
                # Pas de verre ni de translucidité : le calque porte déjà son relief et ses couleurs
                "layers": [{"image-name": "1-g.png", "name": "1-g", "glass": False}],
                "shadow": {"kind": "neutral", "opacity": 0.5},
                "translucency": {"enabled": False, "value": 0.3},
            }
        ],
        "supported-platforms": {"circles": ["watchOS"], "squares": "shared"},
    }


def main():
    design = os.path.join(ROOT, "Design")
    composer = os.path.join(design, "IconComposer")
    os.makedirs(composer, exist_ok=True)

    open(os.path.join(design, "Glypho-icon.svg"), "w").write(full_icon(dark=False))
    open(os.path.join(design, "Glypho-icon-dark.svg"), "w").write(full_icon(dark=True))

    # Version allégée pour le pack Trilium : convertie en police, elle s'affiche à 16 ou 24 px
    open(os.path.join(design, "Glypho-icon-pack.svg"), "w").write(full_icon(body_g=tube(layers=6, size=24)))

    # Forme des icônes du Mac : 824 px, coins de 185 px, sur un canevas de 1024
    mac = with_shadow(render(full_icon(dark=False, inset=100, radius=185 * 1024 / 824)))
    mac.save(os.path.join(design, "icon.png"))
    with_shadow(render(full_icon(dark=True, inset=100, radius=185 * 1024 / 824))).save(os.path.join(design, "icon-dark.png"))
    mac.resize((256, 256), Image.LANCZOS).save(os.path.join(ROOT, "src", "assets", "app-icon.png"))

    layer = os.path.join(composer, "1-g.png")
    render(svg(full_bleed(tube()))).save(layer)

    bundle = os.path.join(ROOT, "src-tauri", "icons", "AppIcon.icon")
    shutil.rmtree(bundle, ignore_errors=True)
    os.makedirs(os.path.join(bundle, "Assets"))
    shutil.copy(layer, os.path.join(bundle, "Assets", "1-g.png"))
    with open(os.path.join(bundle, "icon.json"), "w") as f:
        json.dump(icon_json(), f, indent=2)
        f.write("\n")
    print("Icônes écrites dans Design/, src/assets/ et src-tauri/icons/AppIcon.icon/")


if __name__ == "__main__":
    main()
