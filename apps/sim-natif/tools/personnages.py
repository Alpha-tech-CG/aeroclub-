"""Prépare les personnages du jeu à partir du pack Quaternius « Ultimate
Modular Men » (CC0 — domaine public, usage commercial libre).

Sources (téléchargées dans cache/quaternius/, hors dépôt) :
  Suit.gltf          → assets/personnages/pilote.gltf (uniforme de pilote)
  Casual_Hoodie.gltf → assets/personnages/eleve.gltf  (tenue de tous les jours)

On ne change que des couleurs de matériaux (teinte de peau, uniforme) et on
garde seulement les animations utiles au jeu (repos, marche, salut…).
Lancer : python -I tools/personnages.py
"""
import json
import os
import sys

ICI = os.path.dirname(os.path.abspath(__file__))
RACINE = os.path.dirname(ICI)
SOURCE = os.path.join(RACINE, "cache", "quaternius")
SORTIE = os.path.join(RACINE, "assets", "personnages")

# Couleurs linéaires (glTF baseColorFactor).
PEAU = [0.16, 0.085, 0.045, 1.0]
CHEVEUX = [0.010, 0.008, 0.007, 1.0]
SOURCILS = [0.012, 0.009, 0.008, 1.0]

PERSONNAGES = {
    "pilote": ("Suit.gltf", {
        "Skin": PEAU,
        "Hair": CHEVEUX,
        "Eyebrows": SOURCILS,
        # Veste et pantalon bleu marine, chemise blanche, cravate noire.
        "Suit": [0.010, 0.016, 0.045, 1.0],
        "White": [0.80, 0.81, 0.83, 1.0],
        "Tie": [0.012, 0.012, 0.014, 1.0],
    }),
    "eleve": ("Casual_Hoodie.gltf", {
        "Skin": PEAU,
        "Hair": CHEVEUX,
        "Eyebrows": SOURCILS,
        # Sweat bleu ciel de l'académie.
        "Purple": [0.035, 0.22, 0.45, 1.0],
    }),
}

ARMES = {"Pistol", "Sword", "Gun"}

ANIMATIONS = ["Idle", "Idle_Neutral", "Walk", "Run", "Wave", "Interact"]


def preparer(nom, source, couleurs):
    with open(os.path.join(SOURCE, source), encoding="utf-8") as f:
        g = json.load(f)
    for m in g["materials"]:
        if m["name"] in couleurs:
            m.setdefault("pbrMetallicRoughness", {})["baseColorFactor"] = couleurs[m["name"]]
            m["pbrMetallicRoughness"]["metallicFactor"] = 0.0
    # Pas d'arme : le nœud « Pistol » du pack perd son maillage.
    for n in g["nodes"]:
        if n.get("name") in ARMES:
            n.pop("mesh", None)
            n.pop("skin", None)
    # Animations gardées (les autres restent dans les accesseurs mais ne sont
    # plus référencées : poids négligeable, fichiers sources intacts).
    g["animations"] = [a for a in g["animations"] if a["name"] in ANIMATIONS]
    g["asset"]["copyright"] = "Quaternius (CC0 1.0) — recoloré pour APV Flight Academy"
    os.makedirs(SORTIE, exist_ok=True)
    chemin = os.path.join(SORTIE, f"{nom}.gltf")
    with open(chemin, "w", encoding="utf-8") as f:
        json.dump(g, f, separators=(",", ":"))
    print(chemin, [a["name"] for a in g["animations"]])


def main():
    for nom, (source, couleurs) in PERSONNAGES.items():
        if not os.path.exists(os.path.join(SOURCE, source)):
            sys.exit(f"manque {source} dans {SOURCE}")
        preparer(nom, source, couleurs)


if __name__ == "__main__":
    main()
