"""Géométrie de l'aérodrome (OSM aeroway=*) pour le jeu.

Lit cache/osm/*.json et écrit assets/regions/<id>/aerodrome.json (versionné,
ODbL) : piste(s) (axe + largeur), voies de circulation (lignes + nom),
aires de trafic (polygones), en mètres (est, nord) depuis l'origine.

Mesure de contrôle sur l'imagerie 30 cm (FCBB) : bandes de bord de piste à
−24 / +20 m de l'axe OSM (axe réel ≈ 2 m à gauche), seuils à ±1 646 m.

Usage : python tools/aerodrome_osm.py assets/regions/brazzaville
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from osm_telecharger import Repere


def main():
    region_dir = sys.argv[1]
    rep = Repere(json.load(open(os.path.join(region_dir, "region.json"), encoding="utf-8")))
    osm_dir = os.path.join(region_dir, "cache", "osm")
    vus, pistes, voies, aires = set(), [], [], []
    for f in sorted(os.listdir(osm_dir)):
        for e in json.load(open(os.path.join(osm_dir, f), encoding="utf-8"))["elements"]:
            t = e.get("tags", {})
            a = t.get("aeroway")
            if not a or e["id"] in vus or not e.get("geometry"):
                continue
            vus.add(e["id"])
            pts = [[round(v, 1) for v in rep.local(p["lat"], p["lon"])] for p in e["geometry"]]
            if a == "runway":
                pistes.append({"ref": t.get("ref", ""), "largeur": float(t.get("width", 45)), "axe": pts})
            elif a == "taxiway":
                voies.append({"ref": t.get("ref", ""), "largeur": float(t.get("width", 23)), "axe": pts})
            elif a == "apron" and len(pts) >= 4:
                aires.append({"nom": t.get("name", ""), "contour": pts[:-1] if pts[0] == pts[-1] else pts})
    out = {"source": "OpenStreetMap (ODbL)", "pistes": pistes, "voies": voies, "aires": aires}
    dst = os.path.join(region_dir, "aerodrome.json")
    json.dump(out, open(dst, "w", encoding="utf-8"), ensure_ascii=False)
    print(f"{len(pistes)} piste(s), {len(voies)} voies, {len(aires)} aires -> {dst} ({os.path.getsize(dst) // 1024} Ko)")


if __name__ == "__main__":
    main()
