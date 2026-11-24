"""Cours d'eau du Congo (OpenStreetMap, ODbL) pour le rendu vu du ciel.

    python tools/rivieres_national.py

Écrit `assets/regions/congo/rivieres.bin`, petit-boutiste :
    u32 nombre de lignes
    pour chaque ligne : f32 largeur (m), u32 nombre de points, puis (f32 lat, f32 lon)…

La largeur vient de la balise `width` quand elle existe, sinon d'une table des
grands cours d'eau, sinon d'une valeur par défaut selon le type.
"""

import json
import os
import re
import struct
import sys
import unicodedata
import urllib.parse
import urllib.request

RACINE = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
SORTIE = os.path.join(RACINE, "assets", "regions", "congo", "rivieres.bin")
CACHE = os.path.join(RACINE, "assets", "regions", "_mnt_cache", "rivieres_osm.json")
SERVEURS = ["https://overpass-api.de/api/interpreter", "https://overpass.kumi.systems/api/interpreter"]
BBOX = "-5.3,10.9,3.9,18.9"
REQUETE = f'[out:json][timeout:400];way["waterway"~"^(river|stream)$"]({BBOX});out tags geom qt;'

GRANDS = {
    "congo": 1800, "oubangui": 750, "ubangi": 750, "sangha": 380, "kouilou": 220, "niari": 180,
    "alima": 130, "likouala": 130, "likouala mossaka": 130, "likouala aux herbes": 110, "mossaka": 150,
    "lefini": 90, "nkeni": 70, "kouyou": 80, "djoue": 60, "louesse": 75, "bouenza": 60, "ogooue": 200,
    "ivindo": 150, "motaba": 90, "ibenga": 70, "lobaye": 90, "foulakari": 40, "loudima": 45, "lali": 45,
}


def simple(n):
    n = unicodedata.normalize("NFD", n.lower())
    n = "".join(c for c in n if unicodedata.category(c) != "Mn")
    return re.sub(r"^(fleuve|riviere|river|la|le|l')\s+", "", n).strip()


def largeur(t):
    w = re.match(r"^\s*(\d+(?:[.,]\d+)?)\s*m?\s*$", t.get("width", ""))
    if w:
        return min(float(w.group(1).replace(",", ".")), 3000.0)
    n = simple(t.get("name", "") or t.get("name:fr", ""))
    if n in GRANDS:
        return float(GRANDS[n])
    if t.get("waterway") == "river":
        return 32.0
    return 9.0 if t.get("name") else 0.0  # ruisseaux sans nom : ignorés


def telecharger():
    if os.path.exists(CACHE):
        return json.load(open(CACHE, encoding="utf-8"))
    corps = urllib.parse.urlencode({"data": REQUETE}).encode()
    for s in SERVEURS:
        try:
            print("téléchargement", s, flush=True)
            req = urllib.request.Request(s, data=corps, headers={"User-Agent": "academie-pilotage/1.0"})
            d = json.load(urllib.request.urlopen(req, timeout=460))
            os.makedirs(os.path.dirname(CACHE), exist_ok=True)
            json.dump(d, open(CACHE + ".tmp", "w", encoding="utf-8"))
            os.replace(CACHE + ".tmp", CACHE)
            return d
        except Exception as e:
            print("  échec :", e, flush=True)
    raise SystemExit("Overpass indisponible")


def main():
    d = telecharger()
    lignes = []
    for w in d["elements"]:
        g = w.get("geometry")
        l = largeur(w.get("tags", {}))
        if g and len(g) >= 2 and l > 0:
            lignes.append((l, [(p["lat"], p["lon"]) for p in g]))
    tmp = SORTIE + ".tmp"
    with open(tmp, "wb") as f:
        f.write(struct.pack("<I", len(lignes)))
        for l, pts in lignes:
            f.write(struct.pack("<fI", l, len(pts)))
            f.write(struct.pack(f"<{2 * len(pts)}f", *[x for p in pts for x in p]))
    os.replace(tmp, SORTIE)
    print(f"{len(lignes)} cours d'eau, {sum(len(p) for _, p in lignes)} points, {os.path.getsize(SORTIE) // 1024} Ko")
    return 0


if __name__ == "__main__":
    sys.exit(main())
