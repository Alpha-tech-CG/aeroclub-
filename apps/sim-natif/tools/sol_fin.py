"""Image satellite fine (~19 m) le long des routes aériennes du Congo.

    python tools/sol_fin.py                 # couloir Brazzaville – Pointe-Noire
    python tools/sol_fin.py --case -18 59   # une sous-case (lat×4, lon×4)

Écrit `assets/regions/congo/sol_fin/<S018E059>.jpg` : sous-cases de 0,25° × 0,25°,
1440 × 1440 pixels, Nord en haut, nommées d'après floor(lat×4), floor(lon×4).
Même composite que `sol_national.py`, puis calage à grande échelle sur l'image
nationale : pas de raccord visible au bord du couloir.

Licence : « Contains modified Copernicus Sentinel data ». Aucune image Google.
"""

import argparse
import json
import math
import os
import sys
import urllib.request
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import rasterio
from PIL import Image
from rasterio.enums import Resampling
from rasterio.transform import from_bounds
from rasterio.vrt import WarpedVRT

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sol_national as sn  # noqa: E402

SORTIE = os.path.join(sn.RACINE, "assets", "regions", "congo", "sol_fin")
COTE = 0.25
N, MARGE, W = sn.N, sn.MARGE, sn.W
DEG_MARGE = COTE * MARGE / N
# Trajet Brazzaville – Nkayi – Dolisie – Pointe-Noire (lat, lon) et demi-largeur.
COULOIR = [(-4.2517, 15.2529), (-4.23, 14.2), (-4.18, 13.29), (-4.17, 12.7), (-4.5, 12.25), (-4.72, 11.861), (-4.82, 11.88)]
DEMI_LARGEUR = 0.2


def nom(q, r):
    return f"{'N' if q >= 0 else 'S'}{abs(q):03d}E{r:03d}"


def dist_segment(p, a, b):
    ax, ay, bx, by = a[1], a[0], b[1], b[0]
    px, py = p[1], p[0]
    dx, dy = bx - ax, by - ay
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - ax - t * dx, py - ay - t * dy)


def cases_couloir():
    out = []
    for q in range(-24, -12):
        for r in range(44, 64):
            c = ((q + 0.5) * COTE, (r + 0.5) * COTE)
            if min(dist_segment(c, a, b) for a, b in zip(COULOIR, COULOIR[1:])) < DEMI_LARGEUR + COTE * 0.71:
                out.append((q, r))
    return out


def scenes(la, lo):
    q = {"collections": ["sentinel-2-l2a"], "bbox": [lo, la, lo + COTE, la + COTE], "limit": 120,
         "query": {"eo:cloud_cover": {"lt": 35}}}
    req = urllib.request.Request(sn.STAC, data=json.dumps(q).encode(), headers={"User-Agent": "academie-pilotage/1.0", "Content-Type": "application/json"})
    feats = json.load(urllib.request.urlopen(req, timeout=120))["features"]
    par = defaultdict(list)
    for f in feats:
        h = f["assets"].get("visual", {}).get("href", "")
        if not h.startswith("https://"):
            continue
        p = f["properties"]
        mois = int(p["datetime"][5:7])
        note = p["eo:cloud_cover"] + 0.3 * p.get("s2:nodata_pixel_percentage", 0.0) + (25 if la < 0 and mois in sn.SECHE else 0)
        par[p["grid:code"]].append((note, h))
    return [h for v in par.values() for _, h in sorted(v)[:sn.PAR_TUILE]]


def lire(h, la, lo):
    tr = from_bounds(lo - DEG_MARGE, la - DEG_MARGE, lo + COTE + DEG_MARGE, la + COTE + DEG_MARGE, W, W)
    try:
        with rasterio.open(h, overview_level=0) as src:
            with WarpedVRT(src, crs="EPSG:4326", transform=tr, width=W, height=W, resampling=Resampling.bilinear, nodata=0) as v:
                a = v.read([1, 2, 3]).astype(np.float32)
    except Exception as e:
        print(f"    scène ignorée : {e}", flush=True)
        return None
    vide = a.sum(axis=0) <= 0
    mi, ma = a.min(axis=0), a.max(axis=0)
    k = ((mi > 120) & (ma - mi < 45)).astype(np.uint8)
    for ax in (0, 1):
        for d in (4, 8):
            k = k | np.roll(k, d, ax) | np.roll(k, -d, ax)
    a[:, vide | (k > 0)] = np.nan
    return a if np.isfinite(a[0]).any() else None


def national(la, lo):
    """Extrait de l'image nationale sur la sous-case, agrandi à N × N."""
    a, b = math.floor(la), math.floor(lo)
    p = os.path.join(sn.SORTIE, sn.nom(a, b) + ".jpg")
    if not os.path.exists(p):
        return None
    t = sn.N * COTE
    x, y = (lo - b) * sn.N, (a + 1 - la - COTE) * sn.N
    im = Image.open(p).convert("RGB").crop((round(x), round(y), round(x + t), round(y + t)))
    return np.asarray(im.resize((N, N), Image.BICUBIC), dtype=np.float32).transpose(2, 0, 1)


def basse(x):
    return np.asarray(Image.fromarray(np.asarray(Image.fromarray(x).resize((N // 24, N // 24), Image.BOX))).resize((N, N), Image.BICUBIC))


def case(q, r):
    dst = os.path.join(SORTIE, nom(q, r) + ".jpg")
    if os.path.exists(dst):
        return "déjà faite"
    la, lo = q * COTE, r * COTE
    hs = scenes(la, lo)
    if not hs:
        return "aucune scène"
    with ThreadPoolExecutor(5) as ex:
        lot = [a for a in ex.map(lambda h: lire(h, la, lo), hs) if a is not None]
    if not lot:
        return "aucune image lisible"
    a, nb = sn.composite(lot)
    couvert = float((nb > 0).mean())
    a = sn.boucher(a)[:, MARGE:MARGE + N, MARGE:MARGE + N]
    a = 255.0 * (np.clip(a / 255.0, 0, 1) ** 0.8)
    g = a.mean(axis=0, keepdims=True)
    a = np.clip(g + (a - g) * 1.18, 0, 255).astype(np.float32)
    ref = national(la, lo)
    if ref is not None:
        for c in range(3):
            a[c] = np.clip(a[c] * np.clip(basse(ref[c]) / np.maximum(basse(a[c]), 1.0), 0.6, 1.6), 0, 255)
    os.makedirs(SORTIE, exist_ok=True)
    Image.fromarray(a.transpose(1, 2, 0).astype(np.uint8)).save(dst + ".tmp.jpg", quality=82, optimize=True)
    os.replace(dst + ".tmp.jpg", dst)
    return f"{len(lot)} scènes, couverte à {couvert * 100:.1f} %, {os.path.getsize(dst) // 1024} Ko"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--case", type=int, nargs=2)
    a = ap.parse_args()
    cases = [tuple(a.case)] if a.case else cases_couloir()
    print(len(cases), "sous-cases", flush=True)
    for q, r in cases:
        try:
            print(f"{nom(q, r)} : {case(q, r)}", flush=True)
        except Exception as e:
            print(f"{nom(q, r)} : ÉCHEC {e}", flush=True)
    print("FIN", flush=True)


if __name__ == "__main__":
    sys.exit(main())
