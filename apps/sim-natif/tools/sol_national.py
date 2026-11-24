"""Vraie image du sol entre les villes : mosaïque Copernicus Sentinel-2 du Congo.

    python tools/sol_national.py --zone couloir     # Brazzaville – Pointe-Noire d'abord
    python tools/sol_national.py --zone tout        # tout le pays
    python tools/sol_national.py --case -5 13       # une case de 1° (lat, lon du coin sud-ouest)

Écrit `assets/regions/congo/sol/<S05E013>.jpg` : une image par case de 1° × 1°,
1440 × 1440 pixels (~77 m), Nord en haut. Une case déjà faite n'est pas refaite.

Pour chaque case : les scènes L2A les moins nuageuses du catalogue STAC, de
préférence en saison des pluies (savane verte, sans brûlis), lues à l'échelle 1/8
dans les COG publics (quelques Mo par scène, sans tout télécharger). Le composite
garde pour chaque pixel une valeur basse-médiane des dates sans nuage : nuages,
voiles et ombres disparaissent, et il n'y a plus de raccord entre les passages.

Licence : données Copernicus libres, usage commercial compris, avec la mention
« Contains modified Copernicus Sentinel data ». Aucune image Google.
Dépendance d'outillage : python -m pip install --user rasterio
"""

import argparse
import json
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

RACINE = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
SORTIE = os.path.join(RACINE, "assets", "regions", "congo", "sol")
STAC = "https://earth-search.aws.element84.com/v1/search"
N = 1440
# Marge (pixels) calculée autour de chaque case : les cases voisines se raccordent.
MARGE = 144
W = N + 2 * MARGE
DEG_MARGE = MARGE / N
PAR_TUILE = 6
SECHE = {6, 7, 8, 9}  # saison sèche au sud du pays : savane jaune, brûlis

os.environ.update(GDAL_DISABLE_READDIR_ON_OPEN="EMPTY_DIR", CPL_VSIL_CURL_ALLOWED_EXTENSIONS=".tif",
                  GDAL_HTTP_MAX_RETRY="4", GDAL_HTTP_RETRY_DELAY="2", GDAL_CACHEMAX="256")


def nom(la, lo):
    return f"{'N' if la >= 0 else 'S'}{abs(la):02d}E{lo:03d}"


def scenes(la, lo):
    q = {"collections": ["sentinel-2-l2a"], "bbox": [lo, la, lo + 1, la + 1], "limit": 200,
         "query": {"eo:cloud_cover": {"lt": 35}}}
    req = urllib.request.Request(STAC, data=json.dumps(q).encode(), headers={"User-Agent": "academie-pilotage/1.0", "Content-Type": "application/json"})
    feats = json.load(urllib.request.urlopen(req, timeout=120))["features"]
    par = defaultdict(list)
    for f in feats:
        h = f["assets"].get("visual", {}).get("href", "")
        if not h.startswith("https://"):
            continue
        p = f["properties"]
        mois = int(p["datetime"][5:7])
        note = p["eo:cloud_cover"] + 0.3 * p.get("s2:nodata_pixel_percentage", 0.0) + (25 if la < 0 and mois in SECHE else 0)
        par[p["grid:code"]].append((note, h))
    return [h for v in par.values() for _, h in sorted(v)[:PAR_TUILE]]


def lire(h, la, lo):
    tr = from_bounds(lo - DEG_MARGE, la - DEG_MARGE, lo + 1 + DEG_MARGE, la + 1 + DEG_MARGE, W, W)
    try:
        with rasterio.open(h, overview_level=2) as src:
            with WarpedVRT(src, crs="EPSG:4326", transform=tr, width=W, height=W, resampling=Resampling.bilinear, nodata=0) as v:
                a = v.read([1, 2, 3]).astype(np.float32)
    except Exception as e:
        print(f"    scène ignorée : {e}", flush=True)
        return None
    vide = a.sum(axis=0) <= 0
    # Nuages : très clairs et peu colorés.
    mi, ma = a.min(axis=0), a.max(axis=0)
    nuage = (mi > 120) & (ma - mi < 45)
    # Marge autour des nuages (voile, bord).
    k = nuage.astype(np.uint8)
    for ax in (0, 1):
        k = k | np.roll(k, 3, ax) | np.roll(k, -3, ax)
    a[:, vide | (k > 0)] = np.nan
    return a if np.isfinite(a[0]).any() else None


def reduire(x):
    return np.asarray(Image.fromarray(x.astype(np.float32)).resize((W // 12, W // 12), Image.BOX))


def agrandir(x):
    return np.asarray(Image.fromarray(x.astype(np.float32)).resize((W, W), Image.BILINEAR))


def flou(x, r=10):
    """Moyenne glissante (deux passes), qui ignore les cases vides."""
    m = np.isfinite(x).astype(np.float64)
    v = np.nan_to_num(x).astype(np.float64)
    for _ in range(2):
        for axe in (0, 1):
            for t in ("v", "m"):
                y = v if t == "v" else m
                c = np.cumsum(y, axis=axe)
                c = np.concatenate([np.zeros_like(np.take(c, [0], axe)), c], axis=axe)
                n = y.shape[axe]
                hi, lo = np.minimum(np.arange(n) + r + 1, n), np.maximum(np.arange(n) - r, 0)
                f = [1, 1]
                f[axe] = n
                y = (np.take(c, hi, axe) - np.take(c, lo, axe)) / (hi - lo).reshape(f)
                if t == "v":
                    v = y
                else:
                    m = y
    return (v / np.maximum(m, 1e-6)).astype(np.float32)


def egaliser(lot):
    """Cale chaque scène sur une référence commune à grande échelle (~11 km) :
    voile, angle du soleil et date ne font plus de marches entre les passages,
    et le détail reste celui de la scène."""
    grossier = []
    for a in lot:
        m = reduire(np.isfinite(a[0]).astype(np.float32))
        g = np.stack([reduire(np.nan_to_num(a[c])) / np.maximum(m, 1e-3) for c in range(3)])
        g[:, m < 0.25] = np.nan
        grossier.append(g)
    pile = np.stack(grossier)
    import warnings
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", RuntimeWarning)
        ref = np.nanmedian(pile, axis=0)
    ref = np.stack([flou(ref[c]) for c in range(3)])
    for a, g in zip(lot, grossier):
        for c in range(3):
            gain = np.clip(agrandir(ref[c] / np.maximum(flou(g[c]), 1.0)), 0.6, 1.6)
            a[c] *= gain
    return lot


def composite(lot):
    lot = egaliser(lot)
    x = np.stack(lot)  # (scènes, 3, W, W)
    nb = np.isfinite(x[:, 0]).sum(axis=0)
    # Valeur basse-médiane par pixel, selon la luminosité (couleurs d'une même date).
    lum = np.nan_to_num(x.mean(axis=1), nan=1e6)
    ordre = np.argsort(lum, axis=0)
    rang = np.clip(((nb - 1) * 0.5).astype(int), 0, None)
    choix = np.take_along_axis(ordre, rang[None], axis=0)[0]
    jj, ii = np.indices((W, W))
    out = x[choix, :, jj, ii].transpose(2, 0, 1) if x[choix, :, jj, ii].ndim == 3 else x[choix, :, jj, ii]
    return out, nb


def boucher(a):
    """Bouche les pixels sans donnée par la moyenne des voisins, de proche en proche."""
    x = a.copy()
    for _ in range(12):
        m = np.isfinite(x[0])
        if m.all():
            break
        pet = 2
        p = Image.fromarray(m.astype(np.float32)).resize((W // 8, W // 8), Image.BOX)
        poids = np.asarray(p)
        for c in range(3):
            v = np.asarray(Image.fromarray(np.nan_to_num(x[c]).astype(np.float32)).resize((W // 8, W // 8), Image.BOX))
            moy = v / np.maximum(poids, 1e-3)
            g = np.asarray(Image.fromarray(moy.astype(np.float32)).resize((W, W), Image.BILINEAR))
            ok = np.asarray(Image.fromarray(poids).resize((W, W), Image.BILINEAR)) > 0.02
            x[c] = np.where(~m & ok, g, x[c])
        del pet
    return np.nan_to_num(x, nan=70.0)


def case(la, lo):
    dst = os.path.join(SORTIE, nom(la, lo) + ".jpg")
    if os.path.exists(dst):
        return "déjà faite"
    hs = scenes(la, lo)
    if not hs:
        return "aucune scène"
    with ThreadPoolExecutor(5) as ex:
        lot = [a for a in ex.map(lambda h: lire(h, la, lo), hs) if a is not None]
    if not lot:
        return "aucune image lisible"
    a, nb = composite(lot)
    couvert = float((nb > 0).mean())
    a = boucher(a)[:, MARGE:MARGE + N, MARGE:MARGE + N]
    # Même éclaircissement que les sols de ville, couleurs un peu plus franches.
    a = 255.0 * (np.clip(a / 255.0, 0, 1) ** 0.8)
    g = a.mean(axis=0, keepdims=True)
    a = np.clip(g + (a - g) * 1.18, 0, 255)
    os.makedirs(SORTIE, exist_ok=True)
    Image.fromarray(a.transpose(1, 2, 0).astype(np.uint8)).save(dst + ".tmp.jpg", quality=84, optimize=True)
    os.replace(dst + ".tmp.jpg", dst)
    return f"{len(lot)} scènes, couverte à {couvert * 100:.1f} %, {os.path.getsize(dst) // 1024} Ko"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--zone", choices=["couloir", "tout"], default="couloir")
    ap.add_argument("--case", type=int, nargs=2)
    a = ap.parse_args()
    if a.case:
        cases = [tuple(a.case)]
    elif a.zone == "couloir":
        cases = [(la, lo) for la in range(-6, -2) for lo in range(11, 17)]
    else:
        cases = [(la, lo) for la in range(-6, 4) for lo in range(11, 19)]
    for la, lo in cases:
        try:
            print(f"{nom(la, lo)} : {case(la, lo)}", flush=True)
        except Exception as e:  # une case en échec n'arrête pas les autres
            print(f"{nom(la, lo)} : ÉCHEC {e}", flush=True)
    print("FIN", flush=True)


if __name__ == "__main__":
    sys.exit(main())
