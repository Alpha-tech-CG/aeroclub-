"""Relief de tout le Congo (et ses abords) : Copernicus DEM GLO-90 → assets/regions/congo/mnt_national.bin.

Sert au vol continu entre les villes (docs/monde-congo.md, étape M3) : hors des
régions détaillées (mnt.bin de chaque ville, 90 m), le jeu lit ce relief
national, plus grossier, en coordonnées géographiques.

Grille régulière en latitude / longitude (pas `--pas` en degrés, 1/480° ≈ 230 m
par défaut), sans lissage appuyé : crêtes, plateaux et vallées gardent leur altitude.
Format « MNG1 » (petit-boutiste) : « MNG1 », u32 nlon, u32 nlat, f64 lon0,
f64 lat0, f64 pas (°), puis nlon × nlat i16 (altitude en m, rangées du Sud au
Nord, colonnes d'Ouest en Est). La mer vaut 0. Lu par `region.rs` (`MntNational`).

Licence : Copernicus DEM — produced using Copernicus WorldDEM-90 © DLR e.V.
2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under
COPERNICUS by the European Union and ESA; all rights reserved. Usage libre,
commercial compris.

Usage : python tools/mnt_national.py [--pas 0.0041667]
        (tuiles mises en cache dans assets/regions/_mnt_cache, ~300 Mo)
"""

import argparse
import os
import struct
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mnt_region import tuile  # noqa: E402

RACINE = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
# République du Congo (≈ 5,03° S – 3,71° N, 11,2° E – 18,65° E) + marge.
LAT_S, LAT_N, LON_O, LON_E = -5.5, 4.0, 11.0, 19.0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pas", type=float, default=1 / 480)
    a = ap.parse_args()
    cache = os.path.join(RACINE, "assets", "regions", "_mnt_cache")
    os.makedirs(cache, exist_ok=True)
    nlon = int(round((LON_E - LON_O) / a.pas)) + 1
    nlat = int(round((LAT_N - LAT_S) / a.pas)) + 1
    out = np.zeros((nlat, nlon), np.float32)
    lats = LAT_S + a.pas * np.arange(nlat)
    lons = LON_O + a.pas * np.arange(nlon)
    for la in range(int(np.floor(LAT_S)), int(np.ceil(LAT_N))):
        for lo in range(int(np.floor(LON_O)), int(np.ceil(LON_E))):
            t = tuile(cache, la, lo)
            if t is None:
                continue
            h, w = t.shape
            # Léger filtre (2 × 2 pixels GLO-90) puis échantillonnage bilinéaire :
            # les crêtes et les fonds de vallée restent à leur vraie altitude.
            hh, ww = (h // 2) * 2, (w // 2) * 2
            moy = t[:hh, :ww].reshape(hh // 2, 2, ww // 2, 2).mean(axis=(1, 3))
            sel_la = np.flatnonzero((lats >= la) & (lats < la + 1))
            sel_lo = np.flatnonzero((lons >= lo) & (lons < lo + 1))
            r = (la + 1 - lats[sel_la]) * moy.shape[0] - 0.5
            c = (lons[sel_lo] - lo) * moy.shape[1] - 0.5
            r0, c0 = np.clip(r.astype(int), 0, moy.shape[0] - 2), np.clip(c.astype(int), 0, moy.shape[1] - 2)
            fr, fc = np.clip(r - r0, 0, 1)[:, None], np.clip(c - c0, 0, 1)[None, :]
            bloc = (moy[np.ix_(r0, c0)] * (1 - fc) + moy[np.ix_(r0, c0 + 1)] * fc) * (1 - fr) + (moy[np.ix_(r0 + 1, c0)] * (1 - fc) + moy[np.ix_(r0 + 1, c0 + 1)] * fc) * fr
            out[np.ix_(sel_la, sel_lo)] = bloc
            print(f"  tuile {la:+d} {lo:+d}", flush=True)
    out = np.where(out <= 0.5, 0.0, out)
    dst = os.path.join(RACINE, "assets", "regions", "congo", "mnt_national.bin")
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    with open(dst + ".tmp", "wb") as f:
        f.write(b"MNG1" + struct.pack("<IIddd", nlon, nlat, LON_O, LAT_S, a.pas))
        f.write(np.clip(np.round(out), -500, 9000).astype("<i2").tobytes())
    os.replace(dst + ".tmp", dst)
    print(f"écrit : {dst} ({nlon}×{nlat}, {out.max():.0f} m max, {os.path.getsize(dst) // 1024} Ko)")


if __name__ == "__main__":
    main()
