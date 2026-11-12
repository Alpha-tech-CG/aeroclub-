"""Marchés d'une région (OSM amenity=marketplace) pour les foules du jeu.

Lit cache/osm/*.json et écrit assets/regions/<id>/marches.json (versionné,
données OSM, ODbL) : nom, centre (est, nord en m), rayon approximatif.

Usage : python tools/marches_region.py assets/regions/brazzaville
"""

import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from osm_telecharger import Repere

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")


def main():
    region_dir = sys.argv[1]
    rep = Repere(json.load(open(os.path.join(region_dir, "region.json"), encoding="utf-8")))
    osm_dir = os.path.join(region_dir, "cache", "osm")
    marches = {}
    for f in sorted(os.listdir(osm_dir)):
        for e in json.load(open(os.path.join(osm_dir, f), encoding="utf-8"))["elements"]:
            t = e.get("tags", {})
            if t.get("amenity") != "marketplace" and t.get("landuse") != "retail":
                continue
            g = e.get("geometry")
            if not g:
                continue
            pts = [rep.local(p["lat"], p["lon"]) for p in g]
            cx = sum(p[0] for p in pts) / len(pts)
            cy = sum(p[1] for p in pts) / len(pts)
            a = abs(sum(pts[i][0] * pts[(i + 1) % len(pts)][1] - pts[(i + 1) % len(pts)][0] * pts[i][1]
                        for i in range(len(pts)))) / 2
            r = min(max(math.sqrt(a / math.pi), 15.0), 150.0)
            if t.get("amenity") != "marketplace" and a < 3000:
                continue
            marches[e["id"]] = {"nom": t.get("name", "Marché"), "est": round(cx, 1), "nord": round(cy, 1), "rayon": round(r, 1)}
    out = {"region": os.path.basename(os.path.normpath(region_dir)), "source": "OpenStreetMap (ODbL)",
           "marches": list(marches.values())}
    dst = os.path.join(region_dir, "marches.json")
    json.dump(out, open(dst, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(f"{len(marches)} marchés -> {dst}")
    for m in sorted(marches.values(), key=lambda m: -m["rayon"])[:12]:
        print(" ", m)


if __name__ == "__main__":
    main()
