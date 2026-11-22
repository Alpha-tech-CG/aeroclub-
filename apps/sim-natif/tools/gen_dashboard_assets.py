"""Génère les images du tableau de bord du jeu (sim-bevy/assets/ui/*.png).

Reproduit le tableau de bord web « Alpha Academy » : icônes de trait (style
Lucide, licence ISC, redessinées ici en SVG), constellation « Holy Graph »,
grille du radar d'expertises, sphère de rang, avatar par défaut et émojis.

Dépendances (outillage seulement, pas le jeu) :
    python -m pip install --user resvg-py pillow

Usage :
    python apps/sim-natif/tools/gen_dashboard_assets.py

Les émojis (punaise, mégaphone, visage soulagé) sont dessinés ici en SVG :
création propre, sans police ni jeu d'émojis tiers (l'ancienne version passait
par Segoe UI Emoji de Microsoft, non redistribuable). Les tracés des icônes de
trait viennent de Lucide (https://lucide.dev, licence ISC) : la mention est
reprise dans LICENCES-TIERCES.txt (tools/licences_tierces.py).
"""

import io
import math
import os
import sys

import resvg_py
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "crates", "sim-bevy", "assets", "ui")
os.makedirs(OUT, exist_ok=True)


def svg_png(svg: str, w: int, h: int) -> Image.Image:
    data = resvg_py.svg_to_bytes(svg_string=svg, width=w, height=h)
    return Image.open(io.BytesIO(bytes(data))).convert("RGBA")


def save(img: Image.Image, name: str) -> None:
    img.save(os.path.join(OUT, name))
    print("  ", name, img.size)


# ---------------------------------------------------------------------------
# Icônes de trait (blanches : teintées dans le jeu). Grille 24×24, trait 2.
# ---------------------------------------------------------------------------
ICONS = {
    "house": '<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/>'
    '<path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    "book": '<path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20"/>',
    # Parcours (« route ») : boucle en bas à gauche, croix centrale, deux crochets.
    "route": '<path d="M8.5 17.2A3 3 0 1 0 6.6 20.9"/>'
    '<path d="m9.5 10 5 4"/><path d="m14.5 10-5 4"/>'
    '<path d="M15.2 4.2A2.4 2.4 0 1 1 17 8.4"/>'
    '<path d="M16.4 14.6a2.4 2.4 0 1 0 3.6 1.8"/>',
    "square_check": '<path d="M21 10.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h12.5"/><path d="m9 11 3 3L22 4"/>',
    "calendar": '<path d="M8 2v4"/><path d="M16 2v4"/><rect width="18" height="18" x="3" y="4" rx="2"/><path d="M3 10h18"/>',
    "user_check": '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><polyline points="16 11 18 13 22 9"/>',
    "file": '<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>',
    "award": '<path d="m15.477 12.89 1.515 8.526a.5.5 0 0 1-.81.47l-3.58-2.687a1 1 0 0 0-1.197 0l-3.586 2.686a.5.5 0 0 1-.81-.469l1.514-8.526"/><circle cx="12" cy="8" r="6"/>',
    "users": '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>',
    "life_buoy": '<circle cx="12" cy="12" r="10"/><path d="m4.93 4.93 4.24 4.24"/><path d="m14.83 9.17 4.24-4.24"/>'
    '<path d="m14.83 14.83 4.24 4.24"/><path d="m9.17 14.83-4.24 4.24"/><circle cx="12" cy="12" r="4"/>',
    "star": '<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z"/>',
    "search": '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
    "bell": '<path d="M10.268 21a2 2 0 0 0 3.464 0"/>'
    '<path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>',
    "globe": '<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>',
    "sun": '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/>'
    '<path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
    "message": '<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>',
    # Logo de l'académie (avion).
    "plane": '<path d="M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z"/>',
}


def icon(name: str, body: str, size: int = 96) -> None:
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" '
        f'fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</svg>'
    )
    save(svg_png(svg, size, size), f"icon_{name}.png")


# ---------------------------------------------------------------------------
# Illustrations.
# ---------------------------------------------------------------------------
def holy_graph() -> None:
    # Constellation de la carte « Holy Graph » (repère 120 × 110, rendu ×3).
    svg = """<svg xmlns="http://www.w3.org/2000/svg" width="120" height="110" viewBox="0 0 120 110">
  <g fill="none" stroke="#3b4c75" stroke-width="1.6" stroke-linecap="round" stroke-dasharray="0.1 5">
    <circle cx="66.5" cy="58.5" r="41"/>
    <circle cx="66.5" cy="58.5" r="27"/>
  </g>
  <line x1="66.5" y1="58.5" x2="94.5" y2="70.5" stroke="#3a4d82" stroke-width="1.6"/>
  <line x1="66.5" y1="58.5" x2="40" y2="42.5" stroke="#d4af37" stroke-width="1.6"/>
  <line x1="40" y1="42.5" x2="50.5" y2="23.5" stroke="#d4af37" stroke-width="1.6"/>
  <circle cx="66.5" cy="58.5" r="6.2" fill="#d4af37"/>
  <circle cx="40" cy="42.5" r="4" fill="#d4af37"/>
  <circle cx="50.5" cy="23.5" r="4" fill="#d4af37"/>
  <circle cx="88.5" cy="35.5" r="3.6" fill="#0b1730" stroke="#8c99b8" stroke-width="1.6"/>
  <circle cx="94.5" cy="70.5" r="3.6" fill="#0b1730" stroke="#8c99b8" stroke-width="1.6"/>
</svg>"""
    save(svg_png(svg, 360, 330), "holy_graph.png")


def radar() -> None:
    # Grille pentagonale (4 anneaux + rayons) + point de données au centre.
    w, h, cx, cy, r = 320, 260, 160, 128, 102
    def pt(k, s):
        a = -math.pi / 2 + k * 2 * math.pi / 5
        return cx + s * r * math.cos(a), cy + s * r * math.sin(a)
    parts = []
    for s in (0.25, 0.5, 0.75, 1.0):
        pts = " ".join(f"{x:.2f},{y:.2f}" for x, y in (pt(k, s) for k in range(5)))
        parts.append(f'<polygon points="{pts}" fill="none" stroke="#24365e" stroke-width="1.2"/>')
    for k in range(5):
        x, y = pt(k, 1.0)
        parts.append(f'<line x1="{cx}" y1="{cy}" x2="{x:.2f}" y2="{y:.2f}" stroke="#24365e" stroke-width="1.2"/>')
    # (Le polygone des compétences est dessiné par le jeu, selon la progression.)
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{"".join(parts)}</svg>'
    save(svg_png(svg, w * 2, h * 2), "radar.png")


def rank_orb() -> None:
    svg = """<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
  <defs><radialGradient id="g" cx="35%" cy="30%" r="75%">
    <stop offset="0" stop-color="#bbf7d0"/><stop offset="0.45" stop-color="#4ade80"/><stop offset="1" stop-color="#15803d"/>
  </radialGradient></defs>
  <circle cx="12" cy="12" r="11" fill="url(#g)"/>
</svg>"""
    save(svg_png(svg, 96, 96), "rank_orb.png")


def avatar() -> None:
    # Avatar par défaut (damier clair + croix brune) — remplaçable par la vraie photo.
    n = 256
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    tile = Image.new("RGBA", (n, n), (236, 236, 236, 255))
    td = ImageDraw.Draw(tile)
    for y in range(0, n, 12):
        for x in range(0, n, 12):
            if (x // 12 + y // 12) % 2 == 0:
                td.rectangle([x, y, x + 11, y + 11], fill=(214, 214, 214, 255))
    svg = """<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
  <g fill="#7a4a35" stroke="#4a2a1d" stroke-width="2.2" stroke-linejoin="round">
    <path d="M47 30 C40 30 38 22 42 17 C46 12 56 12 59 18 C62 24 58 31 52 32 L54 46 L80 40 C84 39 86 45 82 47 L55 55 L58 84 C58 89 51 90 50 85 L46 57 L20 64 C15 65 14 58 19 56 L45 48 Z"/>
  </g>
  <path d="M48 20 C49 17 54 17 55 20" fill="none" stroke="#c99878" stroke-width="2"/>
</svg>"""
    cross = svg_png(svg, n, n)
    tile.alpha_composite(cross)
    mask = Image.new("L", (n, n), 0)
    ImageDraw.Draw(mask).ellipse([0, 0, n - 1, n - 1], fill=255)
    img.paste(tile, (0, 0), mask)
    save(img, "avatar.png")


EMOJIS = {
    # Punaise rouge, piquée en biais.
    "pin": '<path d="M70 18 110 58 94 66 80 92 36 48 62 34Z" fill="#e5484d"/>'
    '<path d="M70 18 110 58 104 61 67 24Z" fill="#ff8a8f"/>'
    '<path d="M50 78 18 110" stroke="#9aa4b2" stroke-width="7" stroke-linecap="round"/>'
    '<path d="M36 48 80 92" stroke="#b4232a" stroke-width="6" stroke-linecap="round"/>',
    # Mégaphone orange.
    "megaphone": '<path d="M22 50h18l52-26v80L40 78H22a6 6 0 0 1-6-6V56a6 6 0 0 1 6-6Z" fill="#f5a524"/>'
    '<path d="M92 24v80" stroke="#c77700" stroke-width="10" stroke-linecap="round"/>'
    '<path d="M34 78 44 106h14L50 78Z" fill="#c77700"/>'
    '<path d="M104 50q10 14 0 28" fill="none" stroke="#f5a524" stroke-width="7" stroke-linecap="round"/>',
    # Visage soulagé : yeux fermés en arc, joues, sourire.
    "relieved": '<circle cx="64" cy="64" r="56" fill="#ffcc4d"/>'
    '<circle cx="64" cy="64" r="56" fill="none" stroke="#e6a817" stroke-width="3"/>'
    '<path d="M34 54q10 9 20 0M74 54q10 9 20 0" fill="none" stroke="#5b3a00" stroke-width="6" stroke-linecap="round"/>'
    '<circle cx="36" cy="74" r="9" fill="#ff9a6b" opacity="0.6"/><circle cx="92" cy="74" r="9" fill="#ff9a6b" opacity="0.6"/>'
    '<path d="M46 84q18 16 36 0" fill="none" stroke="#5b3a00" stroke-width="6" stroke-linecap="round"/>',
}


def emoji(name: str, size: int = 128) -> None:
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">{EMOJIS[name]}</svg>'
    save(svg_png(svg, size, size), f"emoji_{name}.png")


def main() -> None:
    print("Sortie :", os.path.normpath(OUT))
    for k, v in ICONS.items():
        icon(k, v)
    holy_graph()
    radar()
    rank_orb()
    avatar()
    for nom in EMOJIS:
        emoji(nom)


if __name__ == "__main__":
    sys.exit(main())
