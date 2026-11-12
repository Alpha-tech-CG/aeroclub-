"""Télécharge les données OpenStreetMap d'une région, chunk par chunk.

Les chunks sont des carrés de `taille_chunk_m` (3 km) dans le repère local de
la région (mètres depuis l'aéroport d'origine, Est / Nord), indexés
(cx, cy) = (floor(est / taille), floor(nord / taille)) — la même grille que le
jeu (`carte.rs`) et que le script Blender (`tools/blender/osm_vers_glb.py`).

Seules sources : OpenStreetMap via l'API Overpass (licence ODbL 1.0,
attribution « © contributeurs OpenStreetMap »). Aucune donnée Google.

Les fichiers vont dans assets/regions/<id>/cache/osm/<cx>_<cy>.json (ignorés
par git : ce sont des données brutes, régénérables). Une fois téléchargés,
tout le reste du pipeline et le jeu fonctionnent HORS LIGNE.

Usage :
    python tools/osm_telecharger.py assets/regions/brazzaville --phase 1
    python tools/osm_telecharger.py assets/regions/brazzaville --chunk 0 -1
"""

import argparse
import json
import math
import os
import sys
import time
import urllib.parse
import urllib.request

SERVEURS = ["https://overpass-api.de/api/interpreter", "https://overpass.kumi.systems/api/interpreter"]
M_LAT = 110_574.0
M_LON_EQ = 111_320.0


class Repere:
    """Projection locale identique à `region::geo_to_local` (Rust)."""

    def __init__(self, region):
        o = region["origine"]
        self.lat0, self.lon0 = o["latitude"], o["longitude"]
        self.m_lon = M_LON_EQ * math.cos(math.radians(self.lat0))
        self.taille = region["taille_chunk_m"]

    def local(self, lat, lon):
        return (lon - self.lon0) * self.m_lon, (lat - self.lat0) * M_LAT  # (est, nord)

    def geo(self, est, nord):
        return self.lat0 + nord / M_LAT, self.lon0 + est / self.m_lon

    def chunks_de_bbox(self, bbox):
        lat_min, lon_min, lat_max, lon_max = bbox
        e0, n0 = self.local(lat_min, lon_min)
        e1, n1 = self.local(lat_max, lon_max)
        t = self.taille
        return [(cx, cy)
                for cx in range(math.floor(e0 / t), math.floor(e1 / t) + 1)
                for cy in range(math.floor(n0 / t), math.floor(n1 / t) + 1)]

    def bbox_de_chunk(self, cx, cy):
        t = self.taille
        lat0, lon0 = self.geo(cx * t, cy * t)
        lat1, lon1 = self.geo((cx + 1) * t, (cy + 1) * t)
        return lat0, lon0, lat1, lon1


def requete(bbox):
    b = "({:.6f},{:.6f},{:.6f},{:.6f})".format(*bbox)
    return f"""[out:json][timeout:180];
(
  way["building"]{b};
  relation["building"]{b};
  way["highway"~"^(motorway|trunk|primary|secondary|tertiary|unclassified|residential|service|living_street)(_link)?$"]{b};
  way["railway"="rail"]{b};
  way["landuse"~"^(residential|industrial|commercial|retail|railway|port|forest|grass|meadow|farmland|cemetery)$"]{b};
  way["natural"~"^(wood|scrub|grassland|beach|sand)$"]{b};
  way["leisure"~"^(park|pitch|stadium|golf_course)$"]{b};
  way["aeroway"~"^(runway|taxiway|apron)$"]{b};
);
out geom;"""


def telecharger(q, essais=12):
    data = urllib.parse.urlencode({"data": q}).encode()
    for k in range(essais):
        url = SERVEURS[k % len(SERVEURS)]
        try:
            req = urllib.request.Request(url, data=data, headers={"User-Agent": "academie-pilotage-osm/1.0"})
            with urllib.request.urlopen(req, timeout=240) as r:
                txt = r.read().decode("utf-8")
            if '"elements"' in txt:
                return txt
            print("  serveur occupé, nouvel essai…")
        except Exception as e:  # réseau, délai…
            print(f"  erreur {e}, nouvel essai…")
        time.sleep(min(15 * (k + 1), 90))
    raise RuntimeError("Overpass indisponible")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("region", help="dossier assets/regions/<id>")
    ap.add_argument("--phase", type=int, help="télécharge les zones de cette phase (progression.json)")
    ap.add_argument("--chunk", type=int, nargs=2, metavar=("CX", "CY"))
    ap.add_argument("--detail-min", type=int, default=2, help="niveau de détail minimal des zones (défaut 2)")
    ap.add_argument("--forcer", action="store_true", help="retélécharge même si le fichier existe")
    a = ap.parse_args()

    region = json.load(open(os.path.join(a.region, "region.json"), encoding="utf-8"))
    zones = json.load(open(os.path.join(a.region, "zones.json"), encoding="utf-8"))["zones"]
    rep = Repere(region)

    if a.chunk:
        chunks = [tuple(a.chunk)]
    else:
        prog = json.load(open(os.path.join(a.region, "..", "progression.json"), encoding="utf-8"))
        ids = {z for p in prog["phases"] if a.phase is None or p["numero"] == a.phase for z in p["zones"]}
        chunks = sorted({c for z in zones if z["id"] in ids and z["niveau_detail"] >= a.detail_min
                         for c in rep.chunks_de_bbox(z["bbox"])})
    out_dir = os.path.join(a.region, "cache", "osm")
    os.makedirs(out_dir, exist_ok=True)
    print(f"{len(chunks)} chunk(s) : {chunks}")
    for cx, cy in chunks:
        path = os.path.join(out_dir, f"{cx}_{cy}.json")
        if os.path.exists(path) and not a.forcer:
            print(f"{cx},{cy} : déjà en cache")
            continue
        bbox = rep.bbox_de_chunk(cx, cy)
        print(f"{cx},{cy} : téléchargement {bbox}")
        txt = telecharger(requete(bbox))
        open(path, "w", encoding="utf-8").write(txt)
        n = len(json.loads(txt)["elements"])
        print(f"  {n} éléments, {len(txt) // 1024} Ko")
        time.sleep(3)  # politesse envers le serveur public


if __name__ == "__main__":
    sys.exit(main())
