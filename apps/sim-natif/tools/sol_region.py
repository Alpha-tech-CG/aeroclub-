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
    def defaut(x):
        p = x["properties"]
        return p["eo:cloud_cover"] + p.get("s2:nodata_pixel_percentage", 0.0)

    completes = [(sum(defaut(x) for x in v.values()), d) for d, v in par_date.items() if len(v) == len(tuiles)]
    if completes:
        _, d = min(completes)
        return d, list(par_date[d].values())
    meilleures = {}
    for f in feats:
        t = f["properties"]["grid:code"]
        if t not in meilleures or f["properties"]["eo:cloud_cover"] < meilleures[t]["properties"]["eo:cloud_cover"]:
            meilleures[t] = f
    return "dates diverses", list(meilleures.values())


REDUC = 4  # les corrections de teinte, très lisses, se calculent à 1/4 de la résolution


def reduire(x):
    h, w = x.shape
    return np.asarray(Image.fromarray(x.astype(np.float32)).resize((max(w // REDUC, 2), max(h // REDUC, 2)), Image.BOX))


def agrandir(x, forme):
    return np.asarray(Image.fromarray(x.astype(np.float32)).resize((forme[1], forme[0]), Image.BILINEAR))


def flou(x, r):
    """Moyenne glissante (r mailles) passée deux fois, bords normalisés."""
    r = max(int(r), 1)
    for _ in range(2):
        for axe in (0, 1):
            n = x.shape[axe]
            c = np.cumsum(x, axis=axe, dtype=np.float64)
            c = np.concatenate([np.zeros_like(np.take(c, [0], axe)), c], axis=axe)
            hi, lo = np.minimum(np.arange(n) + r + 1, n), np.maximum(np.arange(n) - r, 0)
            forme = [1, 1]
            forme[axe] = n
            x = ((np.take(c, hi, axe) - np.take(c, lo, axe)) / (hi - lo).reshape(forme)).astype(np.float32)
    return x


def raccord_local(out, v, commun, pas):
    """Corrige `v` par l'écart de teinte LOCAL avec ce qui est déjà posé.

    L'écart est mesuré sur le recouvrement (sans les nuages ni ce qui a changé
    entre les deux dates), prolongé dans la nouvelle image et estompé en
    s'éloignant du raccord (~4 km). Rend l'image corrigée et les pixels fiables.
    """
    ecart = np.abs((out - v).mean(axis=-1))
    bon = commun & (ecart < 45)
    m = reduire(bon.astype(np.float32))
    r1, r2 = 300 / (pas * REDUC), 4000 / (pas * REDUC)
    m1, m2 = flou(m, r1), flou(m, r2)
    corr = np.zeros(v.shape, np.float32)
    for c in range(3):
        d = reduire((out[..., c] - v[..., c]) * bon)
        f1, f2 = flou(d, r1) / np.maximum(m1, 1e-4), flou(d, r2) / np.maximum(m2, 1e-4)
        w = np.clip(m1 / 0.15, 0, 1)
        corr[..., c] = agrandir((f1 * w + f2 * (1 - w)) * np.clip(m2 * 5, 0, 1), v.shape[:2])
    v2 = np.clip(v + corr, 1, 255)
    return v2, np.abs((out - v2).mean(axis=-1)) < 30


def garde_ancien(rempli, pas):
    """Part (0..1) de l'image déjà posée à garder : 1 loin du bord, 0,5 → 0 vers lui (fondu ~600 m)."""
    t = agrandir(flou(reduire(rempli.astype(np.float32)), 600 / (pas * REDUC)), rempli.shape)
    x = np.clip((t - 0.5) * 2, 0, 1)
    return x * x * (3 - 2 * x)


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

    trouvees = chercher(bbox, a.nuages)
    date, choix = choisir(trouvees)
    # Scènes de secours : une tuile peut être à moitié vide (bord de la trace du
    # satellite) ; on bouche les trous avec les plus complètes des autres dates.
    ids = {f["id"] for f in choix}
    secours = sorted((f for f in trouvees if f["id"] not in ids),
                     key=lambda f: f["properties"].get("s2:nodata_pixel_percentage", 0.0) + f["properties"]["eo:cloud_cover"])
    print(f"{len(choix)} scène(s), {date} :", ", ".join(f"{f['id']} ({f['properties']['eo:cloud_cover']:.2f} %)" for f in choix))

    nx, ny = int((E1 - E0) / a.pas), int((N1 - N0) / a.pas)
    e = E0 + a.pas * (np.arange(nx) + 0.5)
    n = N1 - a.pas * (np.arange(ny) + 0.5)
    E, Nn = np.meshgrid(e, n)
    lat = lat0 + Nn / M_LAT
    lon = lon0 + E / m_lon
    out = np.zeros((ny, nx, 3), np.float32)
    rempli = np.zeros((ny, nx), bool)
    # Cache commun : des villes voisines utilisent les mêmes scènes (~200 Mo chacune).
    cache = os.path.join(a.region, "..", "_sentinel_cache")
    os.makedirs(cache, exist_ok=True)
    annees = set()
    principales = sorted(choix, key=lambda f: f["properties"]["eo:cloud_cover"])
    utiles = []  # scènes qui apportent vraiment des pixels (crédits, sol.json)
    for k, f in enumerate(principales + secours[:6]):
        if k >= len(principales) and rempli.mean() > 0.999:
            break
        p = f["properties"]
        src =os.path.join(cache, f["id"] + "_TCI.tif")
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
        # Une scène qui n'apporte aucun pixel neuf ne doit pas retoucher l'image.
        if not (dedans & valide).any():
            print(f"  {f['id']} : rien de neuf", flush=True)
            del img
            continue
        if commun.sum() > 5000:
            a_, b_ = out[commun], v[commun]
            v = (v - b_.mean(0)) * (a_.std(0) / np.maximum(b_.std(0), 1.0)) + a_.mean(0)
            v = np.clip(v, 1, 255)
            # Teinte résiduelle corrigée localement, puis fondu sur le raccord.
            v, fiable = raccord_local(out, v, commun, a.pas)
            k_garde = garde_ancien(rempli, a.pas)
            fondu = commun & fiable & (k_garde < 0.999)
            kf = k_garde[fondu][..., None]
            out[fondu] = out[fondu] * kf + v[fondu] * (1.0 - kf)
            print(f"  raccord de couleur sur {commun.sum()} pixels communs")
        ok = dedans & valide  # 0 = hors de la trace du satellite
        out[ok] = v[ok]
        rempli |= ok
        if ok.any():
            utiles.append(f)
            annees.add(p["datetime"][:4])
        print(f"  {f['id']} : {ok.mean() * 100:.1f} % de l'image", flush=True)
        del img
    if not rempli.all():
        print(f"  attention : {(~rempli).mean() * 100:.1f} % sans image (bord de trace)")
    out = 255.0 * (np.clip(out / 255.0, 0, 1) ** 0.8)
    dst = os.path.join(a.region, "sol.jpg")
    Image.fromarray(out.astype(np.uint8)).save(dst + ".tmp.jpg", quality=88, optimize=True)
    os.replace(dst + ".tmp.jpg", dst)
    annee = max(annees)
    print(f"écrit : {os.path.normpath(dst)} ({nx}×{ny}, {os.path.getsize(dst) // 1024} Ko)")
    print(f"Mention : « Contains modified Copernicus Sentinel data {annee} »")
    meta = os.path.join(a.region, "sol.json")
    json.dump({"scenes": [f["id"] for f in utiles], "annee": annee, "pas_m": a.pas,
               "etendue_m": {"est": [E0, E1], "nord": [N0, N1]},
               "mention": f"Contains modified Copernicus Sentinel data {annee}"},
              open(meta, "w", encoding="utf-8"), ensure_ascii=False, indent=2)


if __name__ == "__main__":
    main()
