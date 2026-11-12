"""Génère la grille « distance à l'eau » de la région de Brazzaville.

Entrée : un extrait OpenStreetMap (JSON Overpass, géométrie complète) des
surfaces d'eau du fleuve Congo et du Pool Malebo, obtenu avec :

    [out:json][timeout:180];
    (way["natural"="water"](-4.40,15.15,-4.10,15.55);
     relation["natural"="water"](-4.40,15.15,-4.10,15.55););
    out geom;

(le Pool Malebo y est un « lac », le fleuve une « rivière » : on prend toutes
les surfaces d'eau, mares comprises).

(à envoyer à https://overpass-api.de/api/interpreter).

Sortie : assets/regions/brazzaville/eau.bin — NX × NY octets (rangées du Sud
vers le Nord, colonnes d'Ouest en Est). Chaque octet code la distance SIGNÉE
au rivage, au centre de la cellule : s = octet × 8 − 500 (m), > 0 sur terre,
< 0 dans l'eau. Les constantes doivent rester identiques à `region.rs`.

Données © contributeurs OpenStreetMap, licence ODbL 1.0.

Usage : python tools/gen_region.py chemin/vers/eau_full.json
"""

import json
import os
import sys

import numpy as np

# Origine = aérodrome FCBB (Wikipedia « Maya-Maya Airport »).
LAT0, LON0 = -4.25167, 15.25306
# Grille : 48 km (Ouest → Est) × 36 km (Sud → Nord), mailles de 60 m.
E0, N0, CELL, NX, NY = -14000.0, -18000.0, 60.0, 800, 600
M_PER_DEG_LAT = 110_574.0
M_PER_DEG_LON = 111_320.0 * np.cos(np.radians(LAT0))
OFFSET, STEP = 500.0, 8.0  # codage : s = octet * STEP - OFFSET


def to_local(lat, lon):
    """(lat, lon) en degrés → (est, nord) en mètres depuis FCBB."""
    return (lon - LON0) * M_PER_DEG_LON, (lat - LAT0) * M_PER_DEG_LAT


def element_segments(e):
    """Tous les segments (bords extérieurs ET intérieurs) d'une surface d'eau."""
    ways = []
    if e["type"] == "way":
        ways.append(e["geometry"])
    else:
        for m in e.get("members", []):
            if m.get("type") == "way" and m.get("geometry"):
                ways.append(m["geometry"])
    segs = []
    for g in ways:
        pts = [to_local(p["lat"], p["lon"]) for p in g]
        for a, b in zip(pts, pts[1:]):
            segs.append((a, b))
    return segs


def rasterize(segs, xs, ys):
    """Remplissage pair-impair (les îles, bords intérieurs, restent hors de l'eau)."""
    mask = np.zeros((len(ys), len(xs)), dtype=bool)
    if not segs:
        return mask
    a = np.array([s[0] for s in segs])
    b = np.array([s[1] for s in segs])
    for j, y in enumerate(ys):
        lo, hi = np.minimum(a[:, 1], b[:, 1]), np.maximum(a[:, 1], b[:, 1])
        sel = (lo <= y) & (hi > y)
        if not sel.any():
            continue
        a1, b1 = a[sel], b[sel]
        t = (y - a1[:, 1]) / (b1[:, 1] - a1[:, 1])
        x_cross = np.sort(a1[:, 0] + t * (b1[:, 0] - a1[:, 0]))
        for x0, x1 in zip(x_cross[0::2], x_cross[1::2]):
            i0 = int(np.ceil((x0 - xs[0]) / CELL))
            i1 = int(np.floor((x1 - xs[0]) / CELL))
            if i1 >= i0:
                mask[j, max(i0, 0):min(i1 + 1, len(xs))] = True
    return mask


# Surfaces d'eau gardées : au moins 1 km² (les mares creuseraient sinon une
# cuvette de plus d'un kilomètre autour d'elles).
MIN_AREA_CELLS = int(1_000_000 / (CELL * CELL))


def keep_large(mask, min_cells):
    """Ne garde que les plans d'eau (4-connexes) d'au moins `min_cells` cellules."""
    ny, nx = mask.shape
    seen = np.zeros_like(mask)
    out = np.zeros_like(mask)
    for j0 in range(ny):
        for i0 in np.flatnonzero(mask[j0] & ~seen[j0]):
            stack = [(j0, int(i0))]
            seen[j0, i0] = True
            comp = []
            while stack:
                j, i = stack.pop()
                comp.append((j, i))
                for dj, di in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    a, b = j + dj, i + di
                    if 0 <= a < ny and 0 <= b < nx and mask[a, b] and not seen[a, b]:
                        seen[a, b] = True
                        stack.append((a, b))
            if len(comp) >= min_cells:
                for j, i in comp:
                    out[j, i] = True
    return out


def distance(mask):
    """Distance (m) de chaque cellule à la plus proche cellule `True` (chanfrein 3-4)."""
    big = 1e9
    d = np.where(mask, 0.0, big)
    ny, nx = d.shape
    w1, w2 = CELL, CELL * 1.4142
    for j in range(ny):  # passe avant
        row = d[j]
        prev = d[j - 1] if j > 0 else None
        for i in range(nx):
            v = row[i]
            if i > 0:
                v = min(v, row[i - 1] + w1)
            if prev is not None:
                v = min(v, prev[i] + w1)
                if i > 0:
                    v = min(v, prev[i - 1] + w2)
                if i < nx - 1:
                    v = min(v, prev[i + 1] + w2)
            row[i] = v
    for j in range(ny - 1, -1, -1):  # passe arrière
        row = d[j]
        nxt = d[j + 1] if j < ny - 1 else None
        for i in range(nx - 1, -1, -1):
            v = row[i]
            if i < nx - 1:
                v = min(v, row[i + 1] + w1)
            if nxt is not None:
                v = min(v, nxt[i] + w1)
                if i < nx - 1:
                    v = min(v, nxt[i + 1] + w2)
                if i > 0:
                    v = min(v, nxt[i - 1] + w2)
            row[i] = v
    return d


def main():
    src = sys.argv[1]
    data = json.load(open(src, encoding="utf-8"))
    xs = E0 + CELL * (np.arange(NX) + 0.5)
    ys = N0 + CELL * (np.arange(NY) + 0.5)
    water = np.zeros((NY, NX), dtype=bool)
    for e in data["elements"]:
        water |= rasterize(element_segments(e), xs, ys)
    water = keep_large(water, MIN_AREA_CELLS)
    print(f"eau : {water.mean() * 100:.1f} % de la grille")
    d_land = distance(water)  # sur terre : distance à l'eau
    d_water = distance(~water)  # dans l'eau : distance à la terre
    s = np.where(water, -d_water, d_land)
    code = np.clip(np.round((s + OFFSET) / STEP), 0, 255).astype(np.uint8)
    out = os.path.join(os.path.dirname(__file__), "..", "assets", "regions", "brazzaville", "eau.bin")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    code.tofile(out)
    print(f"écrit : {os.path.normpath(out)} ({code.size} octets)")


if __name__ == "__main__":
    main()
