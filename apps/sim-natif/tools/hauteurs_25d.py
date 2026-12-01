"""Hauteur réelle des bâtiments d'après Google Open Buildings 2.5D Temporal (2023).

    python tools/hauteurs_25d.py                 # toutes les régions qui ont cache/osm
    python tools/hauteurs_25d.py brazzaville oyo

Le jeu de données publie, par tuile UTM de 12,5 km à 0,5 m, trois couches :
présence de bâtiment, hauteur (m) et nombre fractionnaire. Les GeoTIFF sont
lus À DISTANCE par morceaux (rasterio + /vsicurl/, COG tuilés) : seule la
fenêtre de chaque carré de 3 km de la région est lue, à 1 m (aperçu ×2).

Pour chaque bâtiment (OSM + Open Buildings, `cache/open_buildings/`), on prend
le 75e centile des hauteurs dans son contour là où la présence dépasse 0,2,
puis on écrit `<region>/cache/hauteurs/<cx>_<cy>.json` : {id: hauteur en m}.
`tools/blender/osm_vers_glb.py` s'en sert quand OSM n'a ni `height` ni
`building:levels` (étages = arrondi((h − 2,5) / 3,2), le modèle surestime les
maisons basses de 2 à 3 m, toit compris).

Données : Google Open Buildings 2.5D Temporal v1, CC BY 4.0 (attribution).
"""

import json
import math
import os
import sys

import numpy as np
import rasterio
import requests
from PIL import Image, ImageDraw
from rasterio.enums import Resampling
from rasterio.warp import transform
from rasterio.windows import Window

ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ICI)
from osm_telecharger import Repere  # noqa: E402

RACINE = os.path.normpath(os.path.join(ICI, ".."))
REGIONS = os.path.join(RACINE, "assets", "regions")
CACHE = os.path.join(RACINE, "cache", "ob_25d")
SEAU = "https://storage.googleapis.com/open-buildings-temporal-data"
ANNEE = "2023_06_30"
PAS = 1.0  # m par pixel lu (aperçu ×2 des tuiles à 0,5 m)
os.environ.setdefault("GDAL_DISABLE_READDIR_ON_OPEN", "EMPTY_DIR")
os.environ.setdefault("GDAL_HTTP_MAX_RETRY", "4")
os.environ.setdefault("GDAL_HTTP_RETRY_DELAY", "2")


def epsg_utm(lat, lon):
    zone = int((lon + 180) // 6) + 1
    return (32600 if lat >= 0 else 32700) + zone


def manifestes(epsg):
    """Toutes les tuiles 2023 d'une zone UTM : [(x0, y1, taille m, uri)]."""
    os.makedirs(CACHE, exist_ok=True)
    liste = os.path.join(CACHE, "manifestes.txt")
    if not os.path.exists(liste):
        noms, tok = [], None
        while True:
            p = {"prefix": "v1/manifests/", "maxResults": 1000, "fields": "items(name),nextPageToken"}
            if tok:
                p["pageToken"] = tok
            r = requests.get("https://storage.googleapis.com/storage/v1/b/open-buildings-temporal-data/o",
                             params=p, timeout=60).json()
            noms += [i["name"] for i in r.get("items", [])]
            tok = r.get("nextPageToken")
            if not tok:
                break
        open(liste, "w").write("\n".join(noms))
    tuiles = []
    for nom in open(liste).read().split():
        if f"_EPSG_{epsg}_{ANNEE}" not in nom:
            continue
        local = os.path.join(CACHE, os.path.basename(nom))
        if not os.path.exists(local):
            r = requests.get(f"{SEAU}/{nom}", timeout=120)
            r.raise_for_status()
            open(local, "wb").write(r.content)
        m = json.load(open(local))
        pre = m["uriPrefix"].replace("gs://open-buildings-temporal-data/", "")
        for ts in m["tilesets"]:
            for s in ts["sources"]:
                a, dim = s["affineTransform"], s["dimensions"]
                tuiles.append((a["translateX"], a["translateY"], dim["width"] * a["scaleX"], pre + s["uris"][0]))
    return tuiles


def lire_fenetre(tuiles, x0, y0, x1, y1):
    """(hauteur, présence) sur [x0, x1] × [y0, y1] (UTM), à PAS m, ligne 0 = nord."""
    w, h = int(math.ceil((x1 - x0) / PAS)), int(math.ceil((y1 - y0) / PAS))
    H = np.zeros((h, w), np.float32)
    P = np.zeros((h, w), np.float32)
    for tx, ty, t, uri in tuiles:
        ix0, ix1 = max(x0, tx), min(x1, tx + t)
        iy0, iy1 = max(y0, ty - t), min(y1, ty)
        if ix0 >= ix1 or iy0 >= iy1:
            continue
        with rasterio.open(f"/vsicurl/{SEAU}/{uri}") as r:
            res = r.transform.a
            win = Window((ix0 - tx) / res, (ty - iy1) / res, (ix1 - ix0) / res, (iy1 - iy0) / res)
            ow, oh = int(round((ix1 - ix0) / PAS)), int(round((iy1 - iy0) / PAS))
            if ow < 1 or oh < 1:
                continue
            hb = r.read(2, window=win, out_shape=(oh, ow), resampling=Resampling.nearest)
            pb = r.read(3, window=win, out_shape=(oh, ow), resampling=Resampling.average)
        c0, l0 = int(round((ix0 - x0) / PAS)), int(round((y1 - iy1) / PAS))
        hh, ww = min(oh, h - l0), min(ow, w - c0)
        H[l0:l0 + hh, c0:c0 + ww] = np.maximum(H[l0:l0 + hh, c0:c0 + ww], np.clip(hb[:hh, :ww], 0, None))
        P[l0:l0 + hh, c0:c0 + ww] = np.maximum(P[l0:l0 + hh, c0:c0 + ww], np.clip(pb[:hh, :ww], 0, None))
    return H, P


def batiments(region_dir, cx, cy, rep):
    """Bâtiments dont le centre est dans le carré (id → [(lat, lon)])."""
    out = {}
    t = rep.taille
    for sous in ("osm", "open_buildings"):
        f = os.path.join(region_dir, "cache", sous, f"{cx}_{cy}.json")
        if not os.path.exists(f):
            continue
        for el in json.load(open(f, encoding="utf-8"))["elements"]:
            if "building" not in el.get("tags", {}) or el["type"] != "way" or not el.get("geometry"):
                continue
            g = [(p["lat"], p["lon"]) for p in el["geometry"]]
            e = sum(rep.local(a, b)[0] for a, b in g) / len(g)
            n = sum(rep.local(a, b)[1] for a, b in g) / len(g)
            if 0 <= e - cx * t < t and 0 <= n - cy * t < t:
                out[el["id"]] = g
    return out


def traiter_region(rid):
    d = os.path.join(REGIONS, rid)
    region = json.load(open(os.path.join(d, "region.json"), encoding="utf-8"))
    rep = Repere(region)
    o = region["origine"]
    epsg = epsg_utm(o["latitude"], o["longitude"])
    tuiles = manifestes(epsg)
    sortie = os.path.join(d, "cache", "hauteurs")
    os.makedirs(sortie, exist_ok=True)
    chunks = sorted(tuple(int(v) for v in f[:-5].split("_")) for f in os.listdir(os.path.join(d, "cache", "osm"))
                    if f.endswith(".json"))
    total = mesures = 0
    for cx, cy in chunks:
        fich = os.path.join(sortie, f"{cx}_{cy}.json")
        if os.path.exists(fich):
            continue
        bats = batiments(d, cx, cy, rep)
        if not bats:
            json.dump({}, open(fich, "w"))
            continue
        ids = list(bats)
        lats = [p[0] for i in ids for p in bats[i]]
        lons = [p[1] for i in ids for p in bats[i]]
        xs, ys = transform("EPSG:4326", f"EPSG:{epsg}", lons, lats)
        x0, x1 = min(xs) - 5, max(xs) + 5
        y0, y1 = min(ys) - 5, max(ys) + 5
        H, P = lire_fenetre(tuiles, x0, y0, x1, y1)
        res, k = {}, 0
        for i in ids:
            n = len(bats[i])
            px = [((xs[k + j] - x0) / PAS, (y1 - ys[k + j]) / PAS) for j in range(n)]
            k += n
            c0 = max(int(min(p[0] for p in px)) - 1, 0)
            l0 = max(int(min(p[1] for p in px)) - 1, 0)
            c1 = min(int(max(p[0] for p in px)) + 2, H.shape[1])
            l1 = min(int(max(p[1] for p in px)) + 2, H.shape[0])
            if c1 <= c0 or l1 <= l0:
                continue
            img = Image.new("1", (c1 - c0, l1 - l0), 0)
            ImageDraw.Draw(img).polygon([(x - c0, y - l0) for x, y in px], fill=1)
            masque = np.array(img, bool) & (P[l0:l1, c0:c1] > 0.2)
            v = H[l0:l1, c0:c1][masque]
            if v.size >= 2:
                res[i] = round(float(np.percentile(v, 75)), 1)
        json.dump(res, open(fich, "w"))
        total += len(ids)
        mesures += len(res)
        print(f"  {rid} {cx},{cy} : {len(res)}/{len(ids)} hauteurs", flush=True)
    print(f"{rid} : {mesures}/{total} bâtiments mesurés (EPSG {epsg})", flush=True)


def main():
    voulues = set(a for a in sys.argv[1:] if not a.startswith("--"))
    for rid in sorted(os.listdir(REGIONS)):
        if voulues and rid not in voulues:
            continue
        if not os.path.isdir(os.path.join(REGIONS, rid, "cache", "osm")):
            continue
        traiter_region(rid)


if __name__ == "__main__":
    main()
