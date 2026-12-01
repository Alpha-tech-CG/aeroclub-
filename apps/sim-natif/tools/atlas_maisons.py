"""Atlas de textures des maisons « type Congo » (tools/blender/maisons_congo.py).

    python tools/atlas_maisons.py

Écrit `assets/maisons/atlas_congo.png` (2048 × 2048, 8 × 8 cases de 256 px) et
`assets/maisons/atlas_congo.json` (rôle de chaque case). Tout est peint par
programme (bruit, rectangles) d'après les observations de rue à Brazzaville
(crépis pastel délavés, parpaing gris, tôle galvanisée ou rouillée, portes et
volets métalliques peints, grilles de défense, terre rouge en pied de mur) :
aucune photo n'est reproduite, l'atlas est une création originale.

Échelle : une case de mur = 3 m × 3 m (≈ 85 px/m), sol en bas de la case ;
une case de toit = 2 m × 2 m, ondes de la tôle verticales.
"""

import json
import os

import numpy as np
from PIL import Image

RACINE = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
SORTIE = os.path.join(RACINE, "assets", "maisons")
C = 256
PXM = C / 3.0
rng = np.random.default_rng(7)

# Crépis observés (sRGB) : couleurs délavées par le soleil et la pluie.
CREPIS = [
    ("blanc", (226, 222, 210)),
    ("creme", (222, 204, 164)),
    ("jaune", (226, 205, 130)),
    ("bleu", (150, 188, 206)),
    ("rose", (214, 162, 144)),
    ("vert", (170, 198, 160)),
    ("ciment", (170, 166, 158)),
]
# Peinture des portes et volets (souvent contrastée avec le mur).
MENUISERIES = [(48, 72, 110), (40, 96, 70), (110, 62, 40), (70, 70, 74), (150, 40, 36), (40, 96, 70), (48, 72, 110)]
TOLES = [
    ("galva", (168, 172, 174)),
    ("rouille", (128, 72, 44)),
    ("rouille_mixte", (150, 112, 88)),
    ("rouge", (146, 46, 38)),
    ("bleu", (52, 82, 128)),
    ("vert", (46, 96, 72)),
    ("brun", (92, 64, 48)),
    ("fibro", (184, 182, 176)),
]


def bruit(taille, echelles=(4, 8, 16, 32, 64), poids=(0.35, 0.25, 0.2, 0.12, 0.08)):
    """Bruit de valeur lissé dans [-1, 1], (taille, taille)."""
    out = np.zeros((taille, taille), np.float32)
    for e, p in zip(echelles, poids):
        g = rng.random((e + 1, e + 1)).astype(np.float32) * 2 - 1
        img = Image.fromarray(((g + 1) * 127.5).astype(np.uint8)).resize((taille, taille), Image.BICUBIC)
        out += (np.asarray(img, np.float32) / 127.5 - 1) * p
    return out


def case_unie(rgb, var=0.08):
    n = bruit(C)
    a = np.ones((C, C, 3), np.float32) * np.array(rgb, np.float32)
    return a * (1 + var * n[..., None])


def pied_de_mur(a, haut_m=0.45):
    """Terre rouge projetée par la pluie en bas du mur, coulures plus haut."""
    y = np.arange(C, dtype=np.float32)[:, None]
    sol = C - 1
    h = haut_m * PXM
    t = np.clip(1 - (sol - y) / h, 0, 1) ** 1.6
    n = (bruit(C) + 1) / 2
    t = np.clip(t * (0.6 + 0.8 * n), 0, 1)[..., None]
    terre = np.array((122, 74, 48), np.float32)
    a[:] = a * (1 - 0.65 * t) + terre * 0.65 * t
    # Coulures sombres verticales depuis le haut.
    for _ in range(6):
        x = rng.integers(0, C)
        w = rng.integers(2, 6)
        l = rng.integers(C // 6, C // 2)
        a[:l, x:x + w] *= 0.9


def rect(a, x0, y0, x1, y1, rgb, var=0.05):
    x0, y0, x1, y1 = map(int, (x0, y0, x1, y1))
    n = bruit(C)[y0:y1, x0:x1]
    a[y0:y1, x0:x1] = np.array(rgb, np.float32) * (1 + var * n[..., None])


def fenetre(a, menuiserie, style):
    """Fenêtre 1,2 × 1,2 m, appui à 1 m : volets, persiennes ou grille sur vitres."""
    l, h, appui = 1.2 * PXM, 1.2 * PXM, 1.0 * PXM
    x0, x1 = C / 2 - l / 2, C / 2 + l / 2
    y1 = C - appui
    y0 = y1 - h
    rect(a, x0 - 6, y0 - 6, x1 + 6, y1 + 8, (200, 198, 190))  # encadrement
    rect(a, x0, y0, x1, y1, (34, 36, 40))  # vide sombre
    if style == 0:  # volets battants pleins, lames
        rect(a, x0, y0, x1, y1, menuiserie)
        for k in range(1, 12):
            yy = int(y0 + k * h / 12)
            a[yy:yy + 2, int(x0):int(x1)] *= 0.7
        a[int(y0):int(y1), int(C / 2) - 1:int(C / 2) + 1] *= 0.5
    elif style == 1:  # persiennes en verre (naco) + grille
        for k in range(10):
            yy = int(y0 + k * h / 10)
            rect(a, x0 + 3, yy + 2, x1 - 3, yy + h / 10 - 2, (120, 140, 150))
        for k in range(1, 6):
            xx = int(x0 + k * l / 6)
            a[int(y0):int(y1), xx - 2:xx + 2] = menuiserie
    else:  # grille de défense (barreaux) devant vitre sombre
        rect(a, x0, y0, x1, y1, (58, 66, 72))
        for k in range(1, 8):
            xx = int(x0 + k * l / 8)
            a[int(y0):int(y1), xx - 2:xx + 2] = np.array(menuiserie) * 0.8
        for yy in (y0 + h / 3, y0 + 2 * h / 3):
            a[int(yy) - 2:int(yy) + 2, int(x0):int(x1)] = np.array(menuiserie) * 0.8
    rect(a, x0 - 8, y1, x1 + 8, y1 + 10, (190, 188, 180))  # appui


def porte(a, menuiserie):
    """Porte métallique 0,95 × 2,1 m, panneaux emboutis."""
    l, h = 0.95 * PXM, 2.1 * PXM
    x0, x1 = C / 2 - l / 2, C / 2 + l / 2
    y1 = C - 2
    y0 = y1 - h
    rect(a, x0 - 6, y0 - 6, x1 + 6, y1, (196, 194, 186))
    rect(a, x0, y0, x1, y1, menuiserie, 0.04)
    for (px0, py0, px1, py1) in ((0.12, 0.08, 0.88, 0.45), (0.12, 0.55, 0.88, 0.92)):
        xa, xb = x0 + px0 * l, x0 + px1 * l
        ya, yb = y0 + py0 * h, y0 + py1 * h
        a[int(ya):int(yb), int(xa):int(xa) + 2] *= 0.7
        a[int(ya):int(ya) + 2, int(xa):int(xb)] *= 0.7
        a[int(ya):int(yb), int(xb) - 2:int(xb)] *= 1.15
        a[int(yb) - 2:int(yb), int(xa):int(xb)] *= 1.15
    a[int(y0 + 0.5 * h):int(y0 + 0.5 * h) + 6, int(x1 - 14):int(x1 - 6)] = (40, 40, 40)  # poignée


def porte_fenetre(a, menuiserie):
    """Porte-fenêtre de balcon 1,4 × 2,2 m, vitrée avec grille."""
    l, h = 1.4 * PXM, 2.2 * PXM
    x0, x1 = C / 2 - l / 2, C / 2 + l / 2
    y1 = C - 2
    y0 = y1 - h
    rect(a, x0 - 6, y0 - 6, x1 + 6, y1, (200, 198, 190))
    rect(a, x0, y0, x1, y1, (62, 74, 82))
    for k in range(1, 6):
        xx = int(x0 + k * l / 6)
        a[int(y0):int(y1), xx - 2:xx + 2] = menuiserie
    a[int(y0):int(y1), int(C / 2) - 3:int(C / 2) + 3] = menuiserie


def parpaing(sale=True):
    """Parpaing gris non enduit, joints visibles (blocs 40 × 20 cm)."""
    a = case_unie((150, 148, 142), 0.1)
    bh, bl = int(0.2 * PXM), int(0.4 * PXM)
    for r, y in enumerate(range(C - 1, -1, -bh)):
        a[max(y - 2, 0):y, :] *= 0.72
        dec = (r % 2) * bl // 2
        for x in range(-dec, C, bl):
            if 0 <= x < C:
                a[max(y - bh, 0):y, x:x + 2] *= 0.72
            # Blocs un peu différents les uns des autres.
            a[max(y - bh, 0):y, max(x, 0):max(x + bl, 0)] *= 1 + 0.06 * (rng.random() - 0.5)
    if sale:
        pied_de_mur(a, 0.3)
    return a


def mur(rgb, menuiserie, sorte, style):
    a = case_unie(rgb)
    # Crépi délavé : plaques plus claires ou plus sombres.
    taches = bruit(C, (3, 6, 12), (0.5, 0.3, 0.2))
    a *= 1 + 0.07 * taches[..., None]
    if sorte == "fenetre":
        fenetre(a, menuiserie, style)
    elif sorte == "porte":
        porte(a, menuiserie)
    elif sorte == "balcon":
        porte_fenetre(a, menuiserie)
    pied_de_mur(a)
    return a


def tole(rgb, rouille=0.0):
    a = case_unie(rgb, 0.06)
    x = np.arange(C, dtype=np.float32)
    ondes = np.sin(x / C * 2 * np.pi * 26)  # ondes de 7,6 cm sur 2 m
    a *= (1 + 0.08 * ondes)[None, :, None]
    if rouille > 0:
        n = (bruit(C, (4, 12, 40), (0.4, 0.35, 0.25)) + 1) / 2
        t = np.clip((n - (1 - rouille)) * 3, 0, 1)[..., None]
        a[:] = a * (1 - t) + np.array((122, 66, 38), np.float32) * t * (1 + 0.08 * ondes)[None, :, None]
    # Recouvrement des feuilles (joint horizontal) et clous.
    a[C // 2 - 2:C // 2 + 2, :] *= 0.8
    for xx in range(8, C, 34):
        for yy in (20, C // 2 + 20, C - 20):
            a[yy - 2:yy + 2, xx - 2:xx + 2] *= 0.6
    return a


def beton(rgb=(168, 166, 160), brut=False):
    a = case_unie(rgb, 0.14 if brut else 0.08)
    if brut:  # traces de coffrage
        for y in range(0, C, int(0.5 * PXM)):
            a[y:y + 2, :] *= 0.85
        for _ in range(30):
            x, y = rng.integers(0, C, 2)
            a[y:y + 3, x:x + 3] *= 0.75
    return a


def claustra(rgb):
    """Garde-corps en claustra (motif de briques ajourées), 1 m de haut sur la case."""
    a = case_unie(rgb)
    pas = int(0.25 * PXM)
    for y in range(int(0.15 * PXM), C - int(0.1 * PXM), pas):
        for x in range(pas // 4, C, pas):
            a[y + 4:y + pas - 4, x + 4:x + pas - 4] = (40, 40, 42)
    a[:int(0.1 * PXM), :] = np.array(rgb) * 0.92
    return a


def rideau():
    """Rideau métallique de boutique (lames horizontales), haut de case = 3 m."""
    a = case_unie((150, 152, 150), 0.05)
    for y in range(int(0.6 * PXM), C, 8):
        a[y:y + 2, :] *= 0.7
    a[:int(0.6 * PXM), :] = case_unie((200, 60, 40))[:int(0.6 * PXM), :]  # bandeau peint
    pied_de_mur(a, 0.2)
    return a


def bandeau_boutique(rgb):
    a = mur((226, 222, 210), (70, 70, 74), "rien", 0)
    y0, y1 = int(0.2 * PXM), int(0.75 * PXM)
    a[y0:y1, :] = np.array(rgb, np.float32) * (1 + 0.05 * bruit(C)[:y1 - y0, :, None])
    return a


def sous_face():
    return case_unie((92, 88, 82), 0.05)


def citerne():
    """Réservoir d'eau en plastique noir (cuve à ondes horizontales)."""
    a = case_unie((30, 32, 34), 0.05)
    for y in range(0, C, 32):
        a[y:y + 6, :] *= 1.6
    return a


def main():
    os.makedirs(SORTIE, exist_ok=True)
    atlas = np.zeros((8 * C, 8 * C, 3), np.float32)
    roles = {}

    def poser(r, c, img, nom):
        atlas[r * C:(r + 1) * C, c * C:(c + 1) * C] = img
        roles[nom] = [r, c]

    for i, (nom, rgb) in enumerate(CREPIS):
        men = MENUISERIES[i]
        poser(0, i, mur(rgb, men, "rien", 0), f"mur_{nom}")
        poser(1, i, mur(rgb, men, "fenetre", i % 3), f"fenetre_{nom}")
        poser(2, i, mur(rgb, men, "porte", 0), f"porte_{nom}")
        poser(5, i, mur(rgb, men, "balcon", 0), f"balcon_{nom}")
        poser(6, i, claustra(rgb), f"claustra_{nom}")
    poser(0, 7, parpaing(), "mur_parpaing")
    a = parpaing()
    fenetre(a, (70, 70, 74), 2)
    poser(1, 7, a, "fenetre_parpaing")
    a = parpaing()
    porte(a, (70, 70, 74))
    poser(2, 7, a, "porte_parpaing")
    for i, (nom, rgb) in enumerate(TOLES):
        rouille = {"galva": 0.25, "rouille": 0.9, "rouille_mixte": 0.55, "rouge": 0.2, "bleu": 0.15, "vert": 0.2, "brun": 0.3}.get(nom, 0.0)
        poser(3, i, tole(rgb, rouille) if nom != "fibro" else beton((184, 182, 176)), f"toit_{nom}")
    poser(4, 0, beton(), "dalle")
    poser(4, 1, beton((150, 146, 138), brut=True), "beton_brut")
    poser(4, 2, rideau(), "rideau")
    poser(4, 3, bandeau_boutique((40, 110, 170)), "boutique_bleu")
    poser(4, 4, bandeau_boutique((210, 160, 30)), "boutique_jaune")
    poser(4, 5, sous_face(), "sous_face")
    poser(4, 6, citerne(), "citerne")
    poser(4, 7, case_unie((60, 58, 56), 0.1), "fer")
    poser(5, 7, bandeau_boutique((180, 40, 40)), "boutique_rouge")
    poser(6, 7, case_unie((110, 104, 96), 0.12), "sol_beton")
    # Ligne 7 : réserve (sol de cour, terre).
    for c in range(8):
        poser(7, c, case_unie((150, 104, 70), 0.15), f"terre_{c}")

    img = Image.fromarray(np.clip(atlas, 0, 255).astype(np.uint8))
    img.save(os.path.join(SORTIE, "atlas_congo.png"))
    json.dump({"case_px": C, "cases": 8, "roles": roles}, open(os.path.join(SORTIE, "atlas_congo.json"), "w"), indent=1)
    print(f"atlas : {len(roles)} cases → {SORTIE}")


if __name__ == "__main__":
    main()
