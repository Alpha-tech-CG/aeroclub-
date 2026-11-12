"""Imagerie HD (≈ 1,2 m/pixel) par chunk — DÉVELOPPEMENT UNIQUEMENT.

Source : « Maxar 2019 Kinshasa-Brazzaville Mosaic » (30 cm), publiée sur
OpenAerialMap (HOT), licence **CC BY-NC 4.0 : NON COMMERCIALE**.
→ Les fichiers vont dans assets/dev-only/ (ignoré par git), ne sont JAMAIS
  versionnés ni mis dans un pack, et devront être remplacés par une imagerie
  sous licence commerciale (Maxar, Airbus Pléiades…) avant toute diffusion.
Attribution : « Imagery © Maxar Technologies, OpenAerialMap (CC BY-NC 4.0) ».

Pour chaque chunk (3 km), l'outil télécharge les tuiles TMS du zoom 17,
les met en cache, et reprojette dans le repère du jeu une image de 2048 × 2048
(≈ 1,46 m/pixel, Nord en haut) : assets/dev-only/regions/<id>/hd/<cx>_<cy>.jpg

Mode `--fin` : sous-tuiles de 1 km (3 × 3 par chunk) en 2048 px depuis le
zoom 18 (≈ 0,5 m/pixel), pour le voisinage immédiat de l'avion :
assets/dev-only/regions/<id>/hd_fin/<cx>_<cy>_<i>_<j>.jpg (i vers l'Est, j vers le Nord).

Usage : python tools/maxar_hd.py assets/regions/brazzaville --phase 1 [--fin]
"""

import argparse
import concurrent.futures as cf
import io
import json
import math
import os
import sys
import time
import urllib.request

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(__file__))
from osm_telecharger import Repere, M_LAT  # même grille de chunks
from pack_region import chunks_de_phase

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

TMS = "https://tiles.openaerialmap.org/5ea01b96411bed0005680392/0/5ea01b96411bed0005680393/{z}/{x}/{y}"
ZOOM = 17
TAILLE = 2048
# Marge (m) autour du chunk : les toits des bâtiments à cheval sur la limite
# restent dans l'image (même valeur dans osm_vers_glb.py et hd.rs).
MARGE = 96.0
# Marge (m) des sous-tuiles fines (= osm_vers_glb.py MARGE_FIN, hd.rs).
MARGE_FIN = 30.0


def tuile_xy(lat, lon, z=None):
    z = ZOOM if z is None else z
    """Coordonnées pixel globales (Web Mercator) au zoom z."""
    n = 256 * 2 ** z
    x = (lon + 180.0) / 360.0 * n
    s = np.sin(np.radians(lat))
    y = (0.5 - np.log((1 + s) / (1 - s)) / (4 * np.pi)) * n
    return x, y


def tuile(cache, x, y, z=None):
    z = ZOOM if z is None else z
    path = os.path.join(cache, str(z), str(x), f"{y}.jpg")
    if os.path.exists(path):
        return path
    os.makedirs(os.path.dirname(path), exist_ok=True)
    url = TMS.format(z=z, x=x, y=y)
    for k in range(5):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "academie-pilotage-dev"})
            with urllib.request.urlopen(req, timeout=60) as r:
                data = r.read()
            open(path, "wb").write(data)
            return path
        except Exception as e:  # hors couverture (404) ou réseau
            if "404" in str(e):
                return None
            time.sleep(2 * (k + 1))
    return None


def rehausser(img):
    """Enlève le voile de la mosaïque (mêmes constantes pour tous les chunks :
    pas de raccord visible) : niveaux, léger gamma, saturation."""
    noir, blanc = 28.0, 232.0
    x = np.clip((img - noir) / (blanc - noir), 0, 1) ** 1.08
    lum = (0.299 * x[..., 0] + 0.587 * x[..., 1] + 0.114 * x[..., 2])[..., None]
    x = np.clip(lum + (x - lum) * 1.25, 0, 1)
    return x * 255.0


def rendre(rep, cache, e0, n1, cote, z, dst):
    """Reprojette dans le repère du jeu le carré [e0, e0+cote] × [n1-cote, n1] (m)."""
    pas = cote / TAILLE
    e = e0 + pas * (np.arange(TAILLE) + 0.5)
    n = n1 - pas * (np.arange(TAILLE) + 0.5)
    E, N = np.meshgrid(e, n)
    lat = rep.lat0 + N / M_LAT
    lon = rep.lon0 + E / rep.m_lon
    px, py = tuile_xy(lat, lon, z)
    tx0, tx1 = int(px.min() // 256), int(px.max() // 256)
    ty0, ty1 = int(py.min() // 256), int(py.max() // 256)
    ids = [(x, y) for x in range(tx0, tx1 + 1) for y in range(ty0, ty1 + 1)]
    with cf.ThreadPoolExecutor(6) as ex:
        chemins = dict(zip(ids, ex.map(lambda xy: tuile(cache, xy[0], xy[1], z), ids)))
    W, H = (tx1 - tx0 + 1) * 256, (ty1 - ty0 + 1) * 256
    mos = np.zeros((H, W, 3), np.uint8)
    manquantes = 0
    for (x, y), p in chemins.items():
        if p is None:
            manquantes += 1
            continue
        mos[(y - ty0) * 256:(y - ty0 + 1) * 256, (x - tx0) * 256:(x - tx0 + 1) * 256] = np.asarray(
            Image.open(p).convert("RGB"))
    u = np.clip(px - tx0 * 256 - 0.5, 0, W - 1.001)
    v = np.clip(py - ty0 * 256 - 0.5, 0, H - 1.001)
    i0, j0 = u.astype(int), v.astype(int)
    fu, fv = (u - i0)[..., None], (v - j0)[..., None]
    m = mos.astype(np.float32)
    img = (m[j0, i0] * (1 - fu) + m[j0, i0 + 1] * fu) * (1 - fv) + (m[j0 + 1, i0] * (1 - fu) + m[j0 + 1, i0 + 1] * fu) * fv
    img = rehausser(img)
    Image.fromarray(img.astype(np.uint8)).save(dst, quality=90)
    return len(ids), manquantes


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("region")
    ap.add_argument("--phase", type=int, default=1)
    ap.add_argument("--fin", action="store_true", help="sous-tuiles de 1 km à ~0,5 m/pixel (zoom 18)")
    a = ap.parse_args()
    region, chunks = chunks_de_phase(a.region, a.phase)
    rep = Repere(region)
    racine = os.path.join(os.path.dirname(__file__), "..", "assets", "dev-only", "regions", region["id"])
    cache, sortie = os.path.join(racine, "tuiles"), os.path.join(racine, "hd")
    os.makedirs(sortie, exist_ok=True)
    open(os.path.join(racine, "LICENCE.md"), "w", encoding="utf-8").write(
        "Imagerie « Maxar 2019 Kinshasa-Brazzaville Mosaic » (OpenAerialMap) — CC BY-NC 4.0.\n"
        "NON COMMERCIALE : développement uniquement, ne jamais versionner ni distribuer.\n"
        "Imagery © Maxar Technologies.\n")
    t = rep.taille
    if a.fin:
        fin = os.path.join(racine, "hd_fin")
        os.makedirs(fin, exist_ok=True)
        k = 3
        for cx, cy in chunks:
            for i in range(k):
                for j in range(k):
                    dst = os.path.join(fin, f"{cx}_{cy}_{i}_{j}.jpg")
                    if os.path.exists(dst):
                        continue
                    cote = t / k
                    m = MARGE_FIN
                    n_t, man = rendre(rep, cache, cx * t + i * cote - m, cy * t + (j + 1) * cote + m, cote + 2 * m, 18, dst)
            print(f"{cx},{cy} : 9 sous-tuiles fines")
        return
    for cx, cy in chunks:
        dst = os.path.join(sortie, f"{cx}_{cy}.jpg")
        if os.path.exists(dst):
            print(f"{cx},{cy} : déjà fait")
            continue
        e0, n1, cote = cx * t - MARGE, (cy + 1) * t + MARGE, t + 2 * MARGE
        n_t, man = rendre(rep, cache, e0, n1, cote, ZOOM, dst)
        print(f"{cx},{cy} : {n_t} tuiles ({man} hors couverture) → {os.path.normpath(dst)}")


if __name__ == "__main__":
    main()
