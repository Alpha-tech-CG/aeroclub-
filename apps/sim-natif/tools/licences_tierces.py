"""Écrit LICENCES-TIERCES.txt : tout ce que le jeu distribué contient et qui n'est pas de nous.

    python tools/licences_tierces.py [sortie.txt]

1. Bibliothèques Rust réellement compilées dans APV.exe (graphe des dépendances
   normales et de compilation de `sim-bevy` pour Windows, sans les dépendances de
   test) : nom, version, licence, dépôt, puis le texte des fichiers LICENSE/COPYING/
   NOTICE de chaque crate (les licences MIT/BSD/Apache exigent d'en joindre le texte
   et les mentions de copyright). Les textes identiques ne sont écrits qu'une fois.
2. Polices intégrées (SIL OFL 1.1) et icônes Lucide (ISC).
3. Données et modèles : les fichiers LICENCE.md trouvés sous assets/ (hors dev-only).

Appelé par tools/paquet_windows.py ; peut aussi être lancé seul pour relecture.
"""

import hashlib
import json
import os
import re
import subprocess
import sys

RACINE = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
CIBLE = "x86_64-pc-windows-msvc"
POLICES = os.path.join(RACINE, "crates", "sim-bevy", "assets", "fonts")
LUCIDE = os.path.join(RACINE, "crates", "sim-bevy", "assets", "ui", "LICENCE-lucide.txt")
ASSETS = os.path.join(RACINE, "assets")
MOTIF_LICENCE = re.compile(r"^(licen[cs]e|copying|notice|copyright|unlicense)", re.I)

ENTETE = """Académie de Pilotage Virtuelle — composants tiers

Le jeu (code, avions Diam's PI 01 et PI 02, aérodrome, cartes, cours) est une œuvre
originale de son auteur. Il utilise les composants libres ci-dessous, chacun sous sa
propre licence, dont le texte suit. Aucun de ces auteurs n'est associé au jeu ni ne
le cautionne.
"""


def dependances():
    """Paquets compilés dans sim-bevy (Windows), dans l'ordre alphabétique."""
    m = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", CIBLE],
        cwd=RACINE, capture_output=True, text=True, encoding="utf-8", check=True).stdout)
    paquets = {p["id"]: p for p in m["packages"]}
    noeuds = {n["id"]: n for n in m["resolve"]["nodes"]}
    racine = next(i for i, p in paquets.items() if p["name"] == "sim-bevy")
    vus, pile = set(), [racine]
    while pile:
        i = pile.pop()
        if i in vus:
            continue
        vus.add(i)
        for d in noeuds[i]["deps"]:
            # Seulement ce qui part dans l'exécutable : pas les dépendances de test.
            if any(k["kind"] in (None, "build") for k in d["dep_kinds"]):
                pile.append(d["pkg"])
    membres = set(m["workspace_members"])
    return sorted((paquets[i] for i in vus if i not in membres), key=lambda p: (p["name"], p["version"]))


def textes_licence(p):
    dossier = os.path.dirname(p["manifest_path"])
    fichiers = []
    if p.get("license_file"):
        fichiers.append(os.path.join(dossier, p["license_file"]))
    for n in sorted(os.listdir(dossier)):
        c = os.path.join(dossier, n)
        if os.path.isfile(c) and MOTIF_LICENCE.match(n) and c not in fichiers:
            fichiers.append(c)
    out = []
    for c in fichiers:
        try:
            out.append((os.path.basename(c), open(c, encoding="utf-8", errors="replace").read().strip()))
        except OSError:
            pass
    return out


def ecrire(sortie):
    deps = dependances()
    lignes = [ENTETE, "=" * 78, f"1. BIBLIOTHÈQUES LOGICIELLES ({len(deps)})", "=" * 78, ""]
    for p in deps:
        lic = p.get("license") or ("voir " + p["license_file"] if p.get("license_file") else "non précisée")
        depot = p.get("repository") or p.get("homepage") or ""
        lignes.append(f"- {p['name']} {p['version']} — {lic}" + (f" — {depot}" if depot else ""))
    sans_texte = []
    deja = {}
    lignes += ["", "-" * 78, "Textes des licences et mentions de copyright", "-" * 78]
    for p in deps:
        t = textes_licence(p)
        if not t:
            sans_texte.append(p)
            continue
        for nom, texte in t:
            h = hashlib.sha1(texte.encode("utf-8")).hexdigest()
            qui = f"{p['name']} {p['version']}"
            if h in deja:
                deja[h].append(qui)
                continue
            deja[h] = [qui]
            lignes += ["", f"### {qui} — {nom}", "", texte]
    if sans_texte:
        lignes += ["", "Crates sans fichier de licence dans leur paquet (licence déclarée ci-dessus,",
                   "texte standard disponible sur https://spdx.org/licenses/) :"]
        lignes += [f"- {p['name']} {p['version']} — {p.get('license')} — © les auteurs de {p['name']}" for p in sans_texte]
        # Texte complet de la licence Apache 2.0 (repris d'une autre crate), pour celles-ci.
        apache = next((t for p in deps for n, t in textes_licence(p) if "APACHE" in n.upper() and "Version 2.0" in t), None)
        if apache:
            lignes += ["", "### Texte de la licence Apache 2.0 (pour les crates ci-dessus)", "", apache]

    lignes += ["", "=" * 78, "2. POLICES DE CARACTÈRES ET ICÔNES (intégrées au programme)", "=" * 78]
    for n in sorted(os.listdir(POLICES)):
        if n.endswith("-LICENSE.txt"):
            lignes += ["", f"### {n[:-12]}", "", open(os.path.join(POLICES, n), encoding="utf-8").read().strip()]
    lignes += ["", "### Icônes Lucide", "", open(LUCIDE, encoding="utf-8").read().strip()]

    lignes += ["", "=" * 78, "3. DONNÉES GÉOGRAPHIQUES ET MODÈLES 3D", "=" * 78]
    for d, sous, noms in os.walk(ASSETS):
        sous[:] = sorted(s for s in sous if s not in ("dev-only", "_dev-only-mesure", "cache", "packs"))
        for n in noms:
            if n.upper().startswith("LICENCE") and n.lower().endswith(".md"):
                rel = os.path.relpath(os.path.join(d, n), ASSETS).replace("\\", "/")
                lignes += ["", f"### assets/{rel}", "", open(os.path.join(d, n), encoding="utf-8").read().strip()]

    with open(sortie, "w", encoding="utf-8", newline="\r\n") as f:
        f.write("\n".join(lignes) + "\n")
    return len(deps), len(sans_texte)


if __name__ == "__main__":
    sortie = sys.argv[1] if len(sys.argv) > 1 else os.path.join(RACINE, "dist", "LICENCES-TIERCES.txt")
    os.makedirs(os.path.dirname(sortie), exist_ok=True)
    n, manque = ecrire(sortie)
    print(f"{sortie} : {n} bibliothèques ({manque} sans fichier de licence), {os.path.getsize(sortie) / 1e3:.0f} ko")
