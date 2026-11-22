"""Sol « vue satellite » d'une région quelconque : mosaïque Copernicus Sentinel-2.

Généralise tools/sentinel_sol.py (Brazzaville, une seule scène) : l'étendue est
celle de la grille d'eau de region.json (« eau » : est0, nord0, cellule, nx, ny),
c'est-à-dire celle du relief du jeu. Les scènes (couleur vraie TCI, 10 m, COG
publics « sentinel-cogs » d'AWS Open Data) sont trouvées par le catalogue STAC
d'Element 84 : on prend la date où toutes les tuiles MGRS de la région sont
claires (moins de `--nuages` %), sinon la plus claire de chaque tuile.

Licence : données Copernicus libres, usage commercial compris, avec la mention
« Contains modified Copernicus Sentinel data <année> ». AUCUNE image Google.

Sortie : <region>/sol.jpg, Nord en haut, `--pas` m par pixel (15 par défaut,
pour rester sous ~16 Mpx comme Brazzaville).

Usage : python tools/sol_region.py assets/regions/pointe-noire [--pas 15]
"""

import argparse
import json
import math
import os
import sys
import urllib.request
from collections import defaultdict

import numpy as np
import tifffile
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sentinel_sol import utm  # noqa: E402

STAC = "https://earth-search.aws.element84.com/v1/search"
M_LAT, M_LON_EQ = 110_574.0, 111_320.0
UA = {"User-Agent": "academie-pilotage/1.0", "Content-Type": "application/json"}


def chercher(bbox, nuages):
    q = {"collections": ["sentinel-2-l2a"], "bbox": bbox, "limit": 200,
         "query": {"eo:cloud_cover": {"lt": nuages}}}
    req = urllib.request.Request(STAC, data=json.dumps(q).encode(), headers=UA)
    feats = json.load(urllib.request.urlopen(req, timeout=120))["features"]
    return [f for f in feats if f["assets"].get("visual", {}).get("href", "").startswith("https://")]


def choisir(feats):
    """Une scène par tuile, de préférence toutes à la même date."""
    tuiles = sorted({f["properties"]["grid:code"] for f in feats})
    par_date = defaultdict(dict)
    for f in feats:
        p = f["properties"]
        d, t = p["datetime"][:10], p["grid:code"]
        if t not in par_date[d] or p["eo:cloud_cover"] < par_date[d][t]["properties"]["eo:cloud_cover"]:
            par_date[d][t] = f
    completes = [(sum(x["properties"]["eo:cloud_cover"] for x in v.values()), d) for d, v in par_date.items() if len(v) == len(tuiles)]
    if completes:
        _, d = min(completes)
        return d, list(par_date[d].values())
    meilleures = {}
    for f in feats:
        t = f["properties"]["grid:code"]
        if t not in meilleures or f["properties"]["eo:cloud_cover"] < meilleures[t]["properties"]["eo:cloud_cover"]:
            meilleures[t] = f
    return "dates diverses", list(meilleures.values())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("region")
    ap.add_argument("--pas", type=float, default=15.0)
    ap.add_argument("--nuages", type=float, default=5.0)
    a = ap.parse_args()

    r = json.load(open(os.path.join(a.region, "region.json"), encoding="utf-8"))
    o, g = r["origine"], r["eau"]
    lat0, lon0 = o["latitude"], o["longitude"]
    m_lon = M_LON_EQ * math.cos(math.radians(lat0))
    E0, N0 = g["est0"], g["nord0"]
    E1, N1 = E0 + g["cellule"] * g["nx"], N0 + g["cellule"] * g["ny"]
    bbox = [lon0 + E0 / m_lon, lat0 + N0 / M_LAT, lon0 + E1 / m_lon, lat0 + N1 / M_LAT]

    scenes = choisir(chercher(bbox, a.nuages))
    date, choix = scenes
    print(f"{len(choix)} scène(s), {date} :", ", ".join(f"{f['id']} ({f['properties']['eo:cloud_cover']:.2f} %)" for f in choix))

    nx, ny = int((E1 - E0) / a.pas), int((N1 - N0) / a.pas)
    e = E0 + a.pas * (np.arange(nx) + 0.5)
    n = N1 - a.pas * (np.arange(ny) + 0.5)
    E, Nn = np.meshgrid(e, n)
    lat = lat0 + Nn / M_LAT
    lon = lon0 + E / m_lon
    out = np.zeros((ny, nx, 3), np.float32)
    rempli = np.zeros((ny, nx), bool)
    cache = os.path.join(a.region, "cache", "sentinel")
    os.makedirs(cache, exist_ok=True)
    annees = set()
    for f in sorted(choix, key=lambda f: f["properties"]["eo:cloud_cover"]):
        p = f["properties"]
        annees.add(p["datetime"][:4])
        src = os.path.join(cache, f["id"] + "_TCI.tif")
        if not os.path.exists(src):
            print(f"téléchargement {f['id']}…", flush=True)
            urllib.request.urlretrieve(f["assets"]["visual"]["href"], src + ".part")
            os.replace(src + ".part", src)
        img = tifffile.imread(src)
        epsg = int(str(p.get("proj:epsg") or p.get("proj:code", "")).split(":")[-1])
        zone, sud = epsg % 100, epsg // 100 == 327
        t = f["assets"]["visual"].get("proj:transform") or p.get("proj:transform")
        pas_src, x0, y0 = t[0], t[2], t[5]
        x, y = utm(lat, lon, zone)
        if not sud:
            y = y - 10_000_000.0
        col = (x - x0) / pas_src - 0.5
        row = (y0 - y) / pas_src - 0.5
        dedans = (col >= 0) & (row >= 0) & (col < img.shape[1] - 1) & (row < img.shape[0] - 1) & ~rempli
        c0 = np.clip(np.floor(col).astype(int), 0, img.shape[1] - 2)
        r0 = np.clip(np.floor(row).astype(int), 0, img.shape[0] - 2)
        v = img[r0, c0].astype(np.float32)
        valide = (col >= 0) & (row >= 0) & (col < img.shape[1] - 1) & (row < img.shape[0] - 1) & (v.sum(axis=-1) > 0)
        # Raccord : les scènes de dates différentes n'ont pas la même teinte. On
        # cale la nouvelle sur ce qui est déjà posé, là où elles se recouvrent
        # (terre seulement : la mer change d'une date à l'autre).
        commun = valide & rempli & (out.sum(axis=-1) > 60)
        if commun.sum() > 5000:
            a_, b_ = out[commun], v[commun]
            v = (v - b_.mean(0)) * (a_.std(0) / np.maximum(b_.std(0), 1.0)) + a_.mean(0)
            v = np.clip(v, 1, 255)
            print(f"  raccord de couleur sur {commun.sum()} pixels communs")
        ok = dedans & valide  # 0 = hors de la trace du satellite
        out[ok] = v[ok]
        rempli |= ok
        print(f"  {f['id']} : {ok.mean() * 100:.1f} % de l'image", flush=True)
        del img
    if not rempli.all():
        print(f"  attention : {(~rempli).mean() * 100:.1f} % sans image (bord de trace)")
    out = 255.0 * (np.clip(out / 255.0, 0, 1) ** 0.8)
    dst = os.path.join(a.region, "sol.jpg")
    Image.fromarray(out.astype(np.uint8)).save(dst, quality=88, optimize=True)
    annee = max(annees)
    print(f"écrit : {os.path.normpath(dst)} ({nx}×{ny}, {os.path.getsize(dst) // 1024} Ko)")
    print(f"Mention : « Contains modified Copernicus Sentinel data {annee} »")
    meta = os.path.join(a.region, "sol.json")
    json.dump({"scenes": [f["id"] for f in choix], "annee": annee, "pas_m": a.pas,
               "etendue_m": {"est": [E0, E1], "nord": [N0, N1]},
               "mention": f"Contains modified Copernicus Sentinel data {annee}"},
              open(meta, "w", encoding="utf-8"), ensure_ascii=False, indent=2)


if __name__ == "__main__":
    main()
