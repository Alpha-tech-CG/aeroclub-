"""Logo de la marque Diam's (constructeur du Diam's PI 01) — dessin original.

Emblème : un diamant taillé (couronne + pavillon à facettes, dégradés or)
flanqué de deux ailes en trois plumes, au-dessus ou à gauche du nom
« DIAM'S » en Inter SemiBold (police libre OFL, déjà dans le jeu).
Couleurs de la marque : bleu marine, blanc, or.

Produit dans assets/aircraft/C172/ :
  logo_diams_derive.png  — version marine (texte) pour la dérive blanche ;
  logo_diams_manche.png  — version claire pour le moyeu noir du volant.

Usage : python tools/logo_diams.py
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

RACINE = Path(__file__).resolve().parents[1]
POLICE = RACINE / "crates/sim-bevy/assets/fonts/Inter-SemiBold.ttf"
SORTIE = RACINE / "assets/aircraft/C172"

MARINE = (18, 32, 66, 255)
OR_CLAIR = (247, 214, 120, 255)
OR = (214, 168, 58, 255)
OR_FONCE = (150, 108, 28, 255)
BLANC = (250, 250, 247, 255)
SUR = 4  # suréchantillonnage (bords lisses après réduction)


def diamant(d: ImageDraw.ImageDraw, cx: float, cy: float, w: float, filet):
    """Diamant taillé centré en (cx, cy), largeur w : couronne + pavillon."""
    h_cour = w * 0.28
    h_pav = w * 0.62
    haut = cy - (h_cour + h_pav) / 2
    ceinture = haut + h_cour
    pointe = (cx, ceinture + h_pav)
    table_g, table_d = cx - w * 0.24, cx + w * 0.24
    g, dr = cx - w / 2, cx + w / 2
    # Couronne : table + deux facettes latérales.
    d.polygon([(table_g, haut), (table_d, haut), (cx + w * 0.12, ceinture), (cx - w * 0.12, ceinture)], fill=OR_CLAIR)
    d.polygon([(g, ceinture), (table_g, haut), (cx - w * 0.12, ceinture)], fill=OR)
    d.polygon([(dr, ceinture), (table_d, haut), (cx + w * 0.12, ceinture)], fill=OR_FONCE)
    # Pavillon : trois facettes vers la pointe.
    d.polygon([(g, ceinture), (cx - w * 0.12, ceinture), pointe], fill=OR_FONCE)
    d.polygon([(cx - w * 0.12, ceinture), (cx + w * 0.12, ceinture), pointe], fill=OR)
    d.polygon([(cx + w * 0.12, ceinture), (dr, ceinture), pointe], fill=OR_CLAIR)
    # Filets entre facettes.
    e = max(2, int(w * 0.018))
    for a, b in [((g, ceinture), (dr, ceinture)), ((table_g, haut), (cx - w * 0.12, ceinture)),
                 ((table_d, haut), (cx + w * 0.12, ceinture)), ((cx - w * 0.12, ceinture), pointe),
                 ((cx + w * 0.12, ceinture), pointe)]:
        d.line([a, b], fill=filet, width=e)
    d.polygon([(table_g, haut), (table_d, haut), (dr, ceinture), pointe, (g, ceinture)], outline=filet, width=e)
    return ceinture


def ailes(d: ImageDraw.ImageDraw, cx: float, cy: float, w: float, couleur):
    """Deux ailes de trois plumes effilées, de part et d'autre du diamant."""
    for s in (-1, 1):
        for k in range(3):
            y = cy - w * 0.10 + k * w * 0.13
            x0 = cx + s * w * 0.58
            long = w * (0.95 - k * 0.22)
            ep = w * 0.085
            pts = [(x0, y), (x0 + s * long, y - w * 0.16 + k * w * 0.05), (x0 + s * long * 0.9, y - w * 0.16 + k * w * 0.05 + ep * 0.5), (x0, y + ep)]
            d.polygon(pts, fill=couleur)


def texte(d: ImageDraw.ImageDraw, x: float, y: float, taille: int, couleur, espace: float, centre=True):
    police = ImageFont.truetype(str(POLICE), taille)
    mot = "DIAM'S"
    largeurs = [d.textlength(c, font=police) for c in mot]
    total = sum(largeurs) + espace * (len(mot) - 1)
    cx = x - total / 2 if centre else x
    for c, l in zip(mot, largeurs):
        d.text((cx, y), c, font=police, fill=couleur, anchor="ls")
        cx += l + espace
    return total


def empile(nom: str, W: int, H: int, couleur, filet):
    """Emblème au-dessus du nom, fond transparent."""
    W, H = W * SUR, H * SUR
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    w = min(W * 0.24, H * 0.38)
    cx, cy = W / 2, H * 0.34
    ailes(d, cx, cy, w, couleur)
    diamant(d, cx, cy, w, filet)
    texte(d, cx, H * 0.86, int(H * 0.25), couleur, espace=W * 0.012)
    img.resize((W // SUR, H // SUR), Image.LANCZOS).save(SORTIE / nom)


def derive():
    """Texte et ailes marine, pour la dérive blanche."""
    empile("logo_diams_derive.png", 1024, 640, MARINE, MARINE)


def manche():
    """Texte et ailes blancs, pour le moyeu noir du volant (plaque 8 × 4,5 cm)."""
    empile("logo_diams_manche.png", 1024, 576, BLANC, (40, 30, 10, 255))


if __name__ == "__main__":
    derive()
    manche()
    print("logos écrits dans", SORTIE)
