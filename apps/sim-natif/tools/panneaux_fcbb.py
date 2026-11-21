"""Panneaux de taxiway de Maya-Maya (FCBB), aux couleurs OACI (Annexe 14) :

- panneau de POSITION : lettres jaunes sur fond noir, liseré jaune
  (« vous êtes sur A2 ») ;
- panneau OBLIGATOIRE de point d'arrêt : lettres blanches sur fond rouge
  (« 05-23 » : ne pas franchir sans autorisation).

Désignation des voies : maison (A = parallèle, A1-A3 bretelles vers la piste,
B = taxiway de l'aire, B1-B3 entre A et B, C côté nord, C1-C2) — à remplacer
par la désignation officielle de la carte VAC si on l'obtient.

Produit assets/aerodrome/panneau_<nom>.png (police Inter, libre OFL).
Usage : python tools/panneaux_fcbb.py
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

RACINE = Path(__file__).resolve().parents[1]
POLICE = RACINE / "crates/sim-bevy/assets/fonts/Inter-SemiBold.ttf"
SORTIE = RACINE / "assets/aerodrome"
H = 256  # hauteur d'un panneau (px)
SUR = 2

NOIR = (12, 12, 12, 255)
JAUNE = (250, 200, 20, 255)
ROUGE = (200, 20, 20, 255)
BLANC = (250, 250, 250, 255)


def panneau(texte: str, style: str) -> Image.Image:
    police = ImageFont.truetype(str(POLICE), int(H * SUR * 0.62))
    # Largeur fixe selon le nombre de caractères (proportions connues du jeu).
    w = {1: 260, 2: 360, 5: 620}.get(len(texte), 360) * SUR
    img = Image.new("RGBA", (w, H * SUR), NOIR if style == "position" else ROUGE)
    d = ImageDraw.Draw(img)
    couleur = JAUNE if style == "position" else BLANC
    if style == "position":
        b = int(H * SUR * 0.06)
        d.rectangle([b, b, w - b - 1, H * SUR - b - 1], outline=JAUNE, width=b)
    d.text((w / 2, H * SUR * 0.52), texte, font=police, fill=couleur, anchor="mm")
    return img


def assembler(morceaux):
    imgs = [panneau(t, s) for s, t in morceaux]
    sep = 6 * SUR
    w = sum(i.width for i in imgs) + sep * (len(imgs) - 1)
    out = Image.new("RGBA", (w, H * SUR), (30, 30, 30, 255))  # 1 lettre : 260, 2 : 360, arrêt : 986
    x = 0
    for i in imgs:
        out.paste(i, (x, 0))
        x += i.width + sep
    return out.resize((w // SUR, H), Image.LANCZOS)


PANNEAUX = {
    # Points d'arrêt : position + obligatoire.
    "A1_arret": [("position", "A1"), ("obligatoire", "05-23")],
    "A2_arret": [("position", "A2"), ("obligatoire", "05-23")],
    "A3_arret": [("position", "A3"), ("obligatoire", "05-23")],
    "C1_arret": [("position", "C1"), ("obligatoire", "05-23")],
    "C2_arret": [("position", "C2"), ("obligatoire", "05-23")],
}
for nom in ["A", "B", "C", "A1", "A2", "A3", "B1", "B2", "B3", "C1", "C2"]:
    PANNEAUX[nom] = [("position", nom)]

if __name__ == "__main__":
    SORTIE.mkdir(parents=True, exist_ok=True)
    for nom, morceaux in PANNEAUX.items():
        assembler(morceaux).save(SORTIE / f"panneau_{nom}.png")
    print(len(PANNEAUX), "panneaux écrits dans", SORTIE)
