"""Texture « vue satellite » du sol de la région, depuis Copernicus Sentinel-2.

Source : image couleur vraie (TCI, 10 m/pixel) Sentinel-2 L2A, scène
S2B_33MWR_20220611_0_L2A (11/06/2022, 0 % de nuages), servie publiquement par
AWS Open Data (« sentinel-cogs », Element 84). Licence : données Copernicus
libres et gratuites, y compris pour un usage commercial, avec la mention
« Contains modified Copernicus Sentinel data 2022 ». AUCUNE image Google.

Sortie : assets/regions/brazzaville/sol.jpg — rectangle de la région du jeu
(Est −14 → +34 km, Nord −18 → +18 km autour de FCBB), 10 m/pixel, Nord en haut.

Usage : python tools/sentinel_sol.py   (télécharge ~80 Mo une seule fois dans cache/)
"""

import math
import os
import urllib.request

import numpy as np
import tifffile
from PIL import Image

SCENE = "https://sentinel-cogs.s3.us-west-2.amazonaws.com/sentinel-s2-l2a-cogs/33/M/WR/2022/6/S2B_33MWR_20220611_0_L2A/TCI.tif"
ANNEE = 2022
# Géoréférencement de la scène (STAC proj:transform) : UTM 33 Sud (EPSG:32733).
X0, Y0, PAS_SRC = 499980.0, 9600040.0, 10.0
ZONE = 33

LAT0, LON0 = -4.25167, 15.25306          # FCBB (= region.rs)
E0, N0, E1, N1 = -14000.0, -18000.0, 34000.0, 18000.0
PAS = 10.0
M_LAT, M_LON_EQ = 110_574.0, 111_320.0

RACINE = os.path.join(os.path.dirname(__file__), "..", "assets", "regions", "brazzaville")


def utm(lat, lon, zone=ZONE):
    """WGS84 → UTM (hémisphère Sud), formules de Snyder, vectorisées."""
    a, f = 6378137.0, 1 / 298.257223563
    e2 = f * (2 - f)
    ep2 = e2 / (1 - e2)
    k0 = 0.9996
    phi, lam = np.radians(lat), np.radians(lon)
    lam0 = math.radians((zone - 1) * 6 - 180 + 3)
    N = a / np.sqrt(1 - e2 * np.sin(phi) ** 2)
    T = np.tan(phi) ** 2
    C = ep2 * np.cos(phi) ** 2
    A = np.cos(phi) * (lam - lam0)
    M = a * ((1 - e2 / 4 - 3 * e2**2 / 64 - 5 * e2**3 / 256) * phi
             - (3 * e2 / 8 + 3 * e2**2 / 32 + 45 * e2**3 / 1024) * np.sin(2 * phi)
             + (15 * e2**2 / 256 + 45 * e2**3 / 1024) * np.sin(4 * phi)
             - (35 * e2**3 / 3072) * np.sin(6 * phi))
    x = k0 * N * (A + (1 - T + C) * A**3 / 6 + (5 - 18 * T + T**2 + 72 * C - 58 * ep2) * A**5 / 120) + 500000.0
    y = k0 * (M + N * np.tan(phi) * (A**2 / 2 + (5 - T + 9 * C + 4 * C**2) * A**4 / 24
                                      + (61 - 58 * T + T**2 + 600 * C - 330 * ep2) * A**6 / 720))
    return x, y + 10_000_000.0  # faux nord de l'hémisphère Sud


def main():
    cache = os.path.join(RACINE, "cache")
    os.makedirs(cache, exist_ok=True)
    src = os.path.join(cache, "sentinel2_TCI_2022-06-11.tif")
    if not os.path.exists(src):
        print("téléchargement de la scène Sentinel-2 (~80 Mo)…")
        urllib.request.urlretrieve(SCENE, src)
    img = tifffile.imread(src)  # (10980, 10980, 3) uint8
    print("scène :", img.shape, img.dtype)

    nx, ny = int((E1 - E0) / PAS), int((N1 - N0) / PAS)
    e = E0 + PAS * (np.arange(nx) + 0.5)
    n = N1 - PAS * (np.arange(ny) + 0.5)  # Nord en haut de l'image
    E, Nn = np.meshgrid(e, n)
    lat = LAT0 + Nn / M_LAT
    lon = LON0 + E / (M_LON_EQ * math.cos(math.radians(LAT0)))
    x, y = utm(lat, lon)
    col = (x - X0) / PAS_SRC - 0.5
    row = (Y0 - y) / PAS_SRC - 0.5
    c0 = np.clip(np.floor(col).astype(int), 0, img.shape[1] - 2)
    r0 = np.clip(np.floor(row).astype(int), 0, img.shape[0] - 2)
    fc = np.clip(col - c0, 0, 1)[..., None]
    fr = np.clip(row - r0, 0, 1)[..., None]
    f = img.astype(np.float32)
    out = ((f[r0, c0] * (1 - fc) + f[r0, c0 + 1] * fc) * (1 - fr)
           + (f[r0 + 1, c0] * (1 - fc) + f[r0 + 1, c0 + 1] * fc) * fr)
    # Le TCI est sombre : léger éclaircissement gamma, sans saturer.
    out = 255.0 * (np.clip(out / 255.0, 0, 1) ** 0.8)
    dst = os.path.join(RACINE, "sol.jpg")
    Image.fromarray(out.astype(np.uint8)).save(dst, quality=88, optimize=True)
    print(f"écrit : {os.path.normpath(dst)} ({nx}×{ny}, {os.path.getsize(dst) // 1024} Ko)")
    print(f"Mention obligatoire : « Contains modified Copernicus Sentinel data {ANNEE} »")


if __name__ == "__main__":
    main()
