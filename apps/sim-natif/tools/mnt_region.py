"""Relief réel d'une région : Copernicus DEM GLO-90 → <region>/mnt.bin.

Source : Copernicus DEM GLO-90 (tuiles 1° × 1°, ~90 m), servi publiquement par
AWS Open Data (bucket « copernicus-dem-90m »). Licence : utilisation libre, y
compris commerciale, avec la mention :
« Copernicus DEM — produced using Copernicus WorldDEM-90 © DLR e.V. 2010-2014
and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the
European Union and ESA; all rights reserved ».

C'est un modèle de SURFACE (cimes des forêts, toits) : on le lisse un peu
(moyenne 3 × 3) pour ne pas garder des marches de 20 m en lisière de forêt.

Grille : celle de l'eau de region.json (« eau » : est0, nord0, nx·cellule,
ny·cellule), au pas `--pas` (90 m par défaut), en mètres depuis l'origine.
Format « MNT1 » (petit-boutiste) : « MNT1 », u32 nx, u32 ny, f32 est0, f32 nord0,
f32 pas, puis nx × ny f32 (altitude en m, rangées du Sud au Nord). Doit rester
identique à `region.rs` (lecture) .

Usage : python tools/mnt_region.py assets/regions/pointe-noire [--pas 90]
"""

import argparse
import json
import math
import os
import struct
import urllib.request

import numpy as np
import tifffile

M_LAT, M_LON_EQ = 110_574.0, 111_320.0
BUCKET = "https://copernicus-dem-90m.s3.amazonaws.com"


def nom_tuile(lat, lon):
    ns = f"N{lat:02d}" if lat >= 0 else f"S{-lat:02d}"
    ew = f"E{lon:03d}" if lon >= 0 else f"W{-lon:03d}"
    return f"Copernicus_DSM_COG_30_{ns}_00_{ew}_00_DEM"


def tuile(cache, lat, lon):
    """Tuile dont le coin NORD-OUEST est… non : le nom donne le coin SUD-OUEST
    (S05_E011 couvre lat −5…−4, lon 11…12). None si océan (pas de tuile)."""
    n = nom_tuile(lat, lon)
    f = os.path.join(cache, n + ".tif")
    if not os.path.exists(f):
        try:
            urllib.request.urlretrieve(f"{BUCKET}/{n}/{n}.tif", f + ".part")
            os.replace(f + ".part", f)
        except Exception:
            open(f + ".absent", "w").close()
            return None
    if os.path.exists(f + ".absent"):
        return None
    return tifffile.imread(f).astype(np.float32)


def echantillonner(lat, lon, cache):
    """Altitude bilinéaire aux points (lat, lon), toutes tuiles confondues (0 en mer)."""
    out = np.zeros(lat.shape, np.float32)
    for la in range(int(math.floor(lat.min())), int(math.floor(lat.max())) + 1):
        for lo in range(int(math.floor(lon.min())), int(math.floor(lon.max())) + 1):
            sel = (np.floor(lat) == la) & (np.floor(lon) == lo)
            if not sel.any():
                continue
            t = tuile(cache, la, lo)
            if t is None:
                continue
            h, w = t.shape
            # Pixels centrés : la ligne 0 est au Nord (lat la+1).
            r = (la + 1 - lat[sel]) * h - 0.5
            c = (lon[sel] - lo) * w - 0.5
            r0 = np.clip(np.floor(r).astype(int), 0, h - 2)
            c0 = np.clip(np.floor(c).astype(int), 0, w - 2)
            fr = np.clip(r - r0, 0, 1)
            fc = np.clip(c - c0, 0, 1)
            v = (t[r0, c0] * (1 - fc) + t[r0, c0 + 1] * fc) * (1 - fr) + (t[r0 + 1, c0] * (1 - fc) + t[r0 + 1, c0 + 1] * fc) * fr
            out[sel] = v
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("region")
    ap.add_argument("--pas", type=float, default=90.0)
    a = ap.parse_args()
    r = json.load(open(os.path.join(a.region, "region.json"), encoding="utf-8"))
    o, g = r["origine"], r["eau"]
    lat0, lon0 = o["latitude"], o["longitude"]
    m_lon = M_LON_EQ * math.cos(math.radians(lat0))
    e0, n0 = g["est0"], g["nord0"]
    nx = int(g["cellule"] * g["nx"] / a.pas) + 1
    ny = int(g["cellule"] * g["ny"] / a.pas) + 1
    cache = os.path.join(a.region, "..", "_mnt_cache")
    os.makedirs(cache, exist_ok=True)
    E, N = np.meshgrid(e0 + a.pas * np.arange(nx), n0 + a.pas * np.arange(ny))
    lat, lon = lat0 + N / M_LAT, lon0 + E / m_lon
    h = echantillonner(lat, lon, cache)
    # Lissage 3 × 3 (modèle de surface → sol plus doux), sans toucher la mer.
    p = np.pad(h, 1, mode="edge")
    lisse = sum(p[1 + dj:ny + 1 + dj, 1 + di:nx + 1 + di] for dj in (-1, 0, 1) for di in (-1, 0, 1)) / 9.0
    h = np.where(h <= 0.5, h, lisse).astype(np.float32)
    dst = os.path.join(a.region, "mnt.bin")
    with open(dst, "wb") as f:
        f.write(b"MNT1" + struct.pack("<IIfff", nx, ny, e0, n0, a.pas))
        f.write(h.astype("<f4").tobytes())
    print(f"écrit : {os.path.normpath(dst)} ({nx}×{ny}, {a.pas:.0f} m, {h.min():.0f}…{h.max():.0f} m, {os.path.getsize(dst) // 1024} Ko)")


if __name__ == "__main__":
    main()
