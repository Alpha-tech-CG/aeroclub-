"""Paquet Windows portable du jeu (dossier + zip), prêt à jouer.

    cargo build --release -p sim-bevy
    python tools/paquet_windows.py            # → dist/APV-<version>-windows/ et .zip
    python tools/paquet_windows.py --sans-zip  # dossier seulement (essais)

Contenu : `APV.exe` (le jeu), `assets/` (avions, aérodrome, régions avec leurs
chunks 3D, personnages, monuments distribuables…), `LISEZMOI.txt` et les
licences des données. Le jeu y lit ses fichiers en priorité (`fleet::asset_root`).

N'entre JAMAIS dans le paquet : `assets/dev-only/` (modèles et imagerie sous
licence non commerciale), les caches de téléchargement, les sauvegardes
`*.sauvegarde.*`. La carrière du joueur reste dans %APPDATA%\\academie-pilotage.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import sys
import zipfile

RACINE = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
EXE = os.path.join(RACINE, "target", "release", "sim-bevy.exe")
ASSETS = os.path.join(RACINE, "assets")

# Dossiers (relatifs à assets/) jamais distribués.
EXCLUS_DOSSIERS = {"dev-only", "_dev-only-mesure"}
EXCLUS_NOMS = {"cache", "packs", "__pycache__", "_mnt_cache", "_sentinel_cache"}
EXCLUS_MOTIFS = [re.compile(r"\.sauvegarde\."), re.compile(r"\.tmp$"), re.compile(r"~$")]


def hors_flotte():
    """Avions retirés de la flotte (`fleet::HORS_FLOTTE`) : noms de marque ou modèles tiers,
    gardés dans le dépôt pour les tests du moteur de vol mais jamais distribués."""
    src = open(os.path.join(RACINE, "crates", "sim-bevy", "src", "fleet.rs"), encoding="utf-8").read()
    m = re.search(r"const HORS_FLOTTE:[^=]*=\s*&\[([^\]]*)\]", src)
    if not m:
        sys.exit("fleet::HORS_FLOTTE introuvable")
    return {c.upper() for c in re.findall(r'"([^"]+)"', m.group(1))}


AVIONS_EXCLUS = hors_flotte()

LISEZMOI = """Académie de Pilotage Virtuelle — version {version}

Jouer : double-cliquez sur APV.exe.
- Première fois : « Jouer hors ligne » suffit (aucun compte nécessaire).
- Carrière, réglages et situations enregistrées : %APPDATA%\\academie-pilotage
- Commandes clavier et manette : %APPDATA%\\academie-pilotage\\controls.toml
- Graphismes : le jeu choisit seul un réglage fluide (Options pour changer).

Configuration minimale mesurée : Ryzen 7 7730U, carte graphique intégrée
(Radeon, 512 Mo) : environ 40 images/s en réglage Bas.

IMPORTANT — ce jeu est un logiciel de loisir et d'initiation. Il n'est pas un
simulateur certifié et ne remplace pas une formation dans un organisme agréé : les
heures de vol n'y comptent pour aucune licence (ANAC ou autre). Les cartes, les
fréquences et les procédures sont dessinées pour le jeu et ne doivent jamais servir
à un vol réel. Le jeu n'est ni associé à l'ANAC, à l'ASECNA ou à l'aéroport de
Maya-Maya, ni approuvé par eux.

Les avions Diam's PI 01 et PI 02 sont des créations originales ; ils ne reproduisent
aucun avion d'un constructeur existant.

Données : © contributeurs OpenStreetMap (ODbL 1.0), Google Open Buildings v3
(ODbL 1.0, bâtiments absents d'OSM), Copernicus Sentinel-2 et
DEM (© ESA/Copernicus), voir assets/regions/*/LICENCE.md.
Bibliothèques, polices et autres composants tiers : voir LICENCES-TIERCES.txt.
"""


def version():
    toml = open(os.path.join(RACINE, "crates", "sim-bevy", "Cargo.toml"), encoding="utf-8").read()
    m = re.search(r'^version\s*=\s*"([^"]+)"', toml, re.M)
    return m.group(1) if m else "0.0.0"


def exclu(rel):
    parts = rel.replace("\\", "/").split("/")
    if parts[0] in EXCLUS_DOSSIERS or any(p in EXCLUS_NOMS for p in parts):
        return True
    if len(parts) >= 2 and parts[0] == "aircraft" and parts[1].upper() in AVIONS_EXCLUS:
        return True
    return any(m.search(parts[-1]) for m in EXCLUS_MOTIFS)


def fichiers_a_copier():
    for d, sous, noms in os.walk(ASSETS):
        rel_d = os.path.relpath(d, ASSETS)
        sous[:] = [s for s in sous if not exclu(os.path.normpath(os.path.join(rel_d, s)))]
        for n in noms:
            rel = os.path.normpath(os.path.join(rel_d, n))
            if not exclu(rel):
                yield rel


def sha256(chemin):
    h = hashlib.sha256()
    with open(chemin, "rb") as f:
        for bloc in iter(lambda: f.read(1 << 20), b""):
            h.update(bloc)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--sortie", default=os.path.join(RACINE, "dist"))
    ap.add_argument("--sans-zip", action="store_true")
    a = ap.parse_args()

    if not os.path.isfile(EXE):
        sys.exit(f"Programme introuvable : {EXE}\nCompilez d'abord : cargo build --release -p sim-bevy")
    v = version()
    nom = f"APV-{v}-windows"
    dossier = os.path.join(a.sortie, nom)
    if os.path.isdir(dossier):
        shutil.rmtree(dossier)
    os.makedirs(dossier)

    shutil.copy2(EXE, os.path.join(dossier, "APV.exe"))
    liste = sorted(fichiers_a_copier())
    total = 0
    manifeste = []
    for rel in liste:
        src = os.path.join(ASSETS, rel)
        dst = os.path.join(dossier, "assets", rel)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copy2(src, dst)
        taille = os.path.getsize(src)
        total += taille
        manifeste.append({"fichier": "assets/" + rel.replace("\\", "/"), "taille": taille})
    manifeste.insert(0, {"fichier": "APV.exe", "taille": os.path.getsize(EXE), "sha256": sha256(EXE)})
    with open(os.path.join(dossier, "LISEZMOI.txt"), "w", encoding="utf-8") as f:
        f.write(LISEZMOI.format(version=v))
    with open(os.path.join(dossier, "manifeste.json"), "w", encoding="utf-8") as f:
        json.dump({"version": v, "fichiers": manifeste}, f, ensure_ascii=False, indent=1)

    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import licences_tierces

    licences_tierces.ecrire(os.path.join(dossier, "LICENCES-TIERCES.txt"))

    # Garde-fou : rien de non distribuable ne doit être passé.
    for rel in liste:
        r = rel.replace("\\", "/")
        assert not r.startswith("dev-only/"), rel
        assert not any(r.upper().startswith(f"AIRCRAFT/{c}/") for c in AVIONS_EXCLUS), rel

    print(f"{nom} : {len(liste)} fichiers, {total / 1e6:.0f} Mo d'assets + APV.exe")
    if not a.sans_zip:
        zip_chemin = dossier + ".zip"
        with zipfile.ZipFile(zip_chemin, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
            for d, _, noms in os.walk(dossier):
                for n in noms:
                    p = os.path.join(d, n)
                    z.write(p, os.path.join(nom, os.path.relpath(p, dossier)))
        print(f"zip : {zip_chemin} ({os.path.getsize(zip_chemin) / 1e6:.0f} Mo)")


if __name__ == "__main__":
    main()
