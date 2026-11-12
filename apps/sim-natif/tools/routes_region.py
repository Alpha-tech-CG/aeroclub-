"""Réseau routier d'une région pour la circulation du jeu.

Lit les extraits OSM des chunks (cache/osm/*.json, tools/osm_telecharger.py)
et écrit assets/regions/<id>/routes.bin, versionné (données OSM, ODbL).

Format (petit-boutiste) : « ROUT », u32 nombre de voies, puis par voie :
u8 classe (0 trunk/primary, 1 secondary, 2 tertiary, 3 residential/unclassified),
u8 sens unique (0/1), u16 nombre de points, puis les points en f32 (est, nord),
mètres depuis l'origine de la région.

Usage : python tools/routes_region.py assets/regions/brazzaville
"""

import json
import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(__file__))
from osm_telecharger import Repere

CLASSES = {"motorway": 0, "trunk": 0, "primary": 0, "secondary": 1, "tertiary": 2,
           "unclassified": 3, "residential": 3, "living_street": 3}


def main():
    region_dir = sys.argv[1]
    region = json.load(open(os.path.join(region_dir, "region.json"), encoding="utf-8"))
    rep = Repere(region)
    osm_dir = os.path.join(region_dir, "cache", "osm")
    voies = {}
    for f in sorted(os.listdir(osm_dir)):
        if not f.endswith(".json"):
            continue
        for e in json.load(open(os.path.join(osm_dir, f), encoding="utf-8"))["elements"]:
            t = e.get("tags", {})
            hw = t.get("highway", "").replace("_link", "")
            if e["type"] != "way" or hw not in CLASSES or not e.get("geometry") or e["id"] in voies:
                continue
            pts = [rep.local(p["lat"], p["lon"]) for p in e["geometry"]]
            if len(pts) < 2 or len(pts) > 65535:
                continue
            un = t.get("oneway") in ("yes", "1", "true")
            voies[e["id"]] = (CLASSES[hw], un, pts)
    out = bytearray(b"ROUT")
    out += struct.pack("<I", len(voies))
    long_tot = 0.0
    for c, un, pts in voies.values():
        out += struct.pack("<BBH", c, 1 if un else 0, len(pts))
        for x, y in pts:
            out += struct.pack("<ff", x, y)
        long_tot += sum(math.dist(pts[i], pts[i + 1]) for i in range(len(pts) - 1))
    dst = os.path.join(region_dir, "routes.bin")
    open(dst, "wb").write(out)
    print(f"{len(voies)} voies, {long_tot / 1000:.0f} km -> {dst} ({len(out) // 1024} Ko)")


if __name__ == "__main__":
    main()
