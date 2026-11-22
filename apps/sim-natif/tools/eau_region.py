"""Grille « distance à l'eau » d'une région quelconque (fleuves, lacs, lagunes ET océan).

Généralise tools/gen_region.py (Brazzaville, fleuve seul) : la grille est décrite
par la section « eau » de region.json (est0, nord0, cellule, nx, ny, en m depuis
l'origine de la région) et les données viennent d'OpenStreetMap :

- surfaces d'eau (natural=water, waterway=riverbank, landuse=reservoir) :
  remplissage pair-impair comme gen_region.py ;
- océan : OSM ne le dessine pas en surface, seulement par son trait de côte
  (natural=coastline, terre à gauche, mer à droite). On trace la côte en
  cellules « barrière » (tracé sans trou en diagonale), puis on remplit la mer
  depuis les cellules du bord de la grille situées du côté mer de la côte
  (côté droit des segments qui touchent le bord), sans franchir la barrière.

Sortie : <region>/eau.bin, même codage que le jeu (`region.rs`) :
octet = (distance signée + 500) / 8, > 0 sur terre, < 0 dans l'eau, rangées
du Sud au Nord. Données © contributeurs OpenStreetMap, ODbL 1.0.

Usage : python tools/eau_region.py assets/regions/pointe-noire
        (brut Overpass gardé dans <region>/cache/eau_osm.json)
"""

import json
import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen_region as G  # noqa: E402  (rasterize, keep_large, distance)
from osm_telecharger import telecharger  # noqa: E402

M_LAT = 110_574.0
OFFSET, STEP = 500.0, 8.0


def main():
    region_dir = sys.argv[1]
    region = json.load(open(os.path.join(region_dir, "region.json"), encoding="utf-8"))
    o, g = region["origine"], region["eau"]
    lat0, lon0 = o["latitude"], o["longitude"]
    m_lon = 111_320.0 * math.cos(math.radians(lat0))
    e0, n0, cell, nx, ny = g["est0"], g["nord0"], g["cellule"], g["nx"], g["ny"]
    G.CELL = cell  # rasterize() et distance() lisent la taille de maille du module

    def local(lat, lon):
        return (lon - lon0) * m_lon, (lat - lat0) * M_LAT

    s_, n_ = lat0 + (n0 - 2000) / M_LAT, lat0 + (n0 + cell * ny + 2000) / M_LAT
    w_, e_ = lon0 + (e0 - 2000) / m_lon, lon0 + (e0 + cell * nx + 2000) / m_lon
    bb = f"{s_:.5f},{w_:.5f},{n_:.5f},{e_:.5f}"
    cache = os.path.join(region_dir, "cache", "eau_osm.json")
    if not os.path.exists(cache):
        q = (f"[out:json][timeout:240];("
             f'way["natural"="water"]({bb});relation["natural"="water"]({bb});'
             f'way["waterway"="riverbank"]({bb});relation["waterway"="riverbank"]({bb});'
             f'way["landuse"="reservoir"]({bb});'
             f'way["natural"="coastline"]({bb}););out geom;')
        os.makedirs(os.path.dirname(cache), exist_ok=True)
        brut = telecharger(q)
        open(cache, "w", encoding="utf-8").write(brut if isinstance(brut, str) else json.dumps(brut))
    data = json.load(open(cache, encoding="utf-8"))

    xs = e0 + cell * (np.arange(nx) + 0.5)
    ys = n0 + cell * (np.arange(ny) + 0.5)

    # 1. Surfaces d'eau intérieures.
    G.to_local = local
    eau = np.zeros((ny, nx), dtype=bool)
    cotes = []
    for el in data["elements"]:
        if el.get("tags", {}).get("natural") == "coastline":
            cotes.append([local(p["lat"], p["lon"]) for p in el["geometry"]])
        else:
            eau |= G.rasterize(G.element_segments(el), xs, ys)

    # 2. Océan : barrière le long de la côte, puis remplissage depuis le large.
    def idx(x, y):
        return int(math.floor((x - e0) / cell)), int(math.floor((y - n0) / cell))

    barriere = np.zeros((ny, nx), dtype=bool)
    cote_mer, cote_terre = [], []
    for pts in cotes:
        for (xa, ya), (xb, yb) in zip(pts, pts[1:]):
            n = max(1, int(math.hypot(xb - xa, yb - ya) / (cell * 0.25)))
            prev = None
            for k in range(n + 1):
                i, j = idx(xa + (xb - xa) * k / n, ya + (yb - ya) * k / n)
                # Tracé 4-connexe : pas de fuite de la mer en diagonale.
                if prev and prev[0] != i and prev[1] != j and 0 <= prev[0] < nx and 0 <= j < ny:
                    barriere[j, prev[0]] = True
                if 0 <= i < nx and 0 <= j < ny:
                    barriere[j, i] = True
                prev = (i, j)
            # Mer à droite du sens de la côte, terre à gauche (convention OSM).
            dx, dy = xb - xa, yb - ya
            L = math.hypot(dx, dy) or 1.0
            for t in (0.25, 0.5, 0.75):
                cx, cy = xa + dx * t, ya + dy * t
                cote_mer.append(idx(cx + dy / L * cell * 1.5, cy - dx / L * cell * 1.5))
                cote_terre.append(idx(cx - dy / L * cell * 1.5, cy + dx / L * cell * 1.5))
    # Zones séparées par la côte : chacune est mer si la majorité des points
    # voisins de la côte qui y tombent sont du côté mer (quelques points mal
    # placés dans le port ou sur une jetée étroite ne suffisent plus à noyer la ville).
    zone = np.full((ny, nx), -1, dtype=np.int32)
    nz = 0
    for j0 in range(ny):
        for i0 in np.flatnonzero((zone[j0] < 0) & ~barriere[j0]):
            if zone[j0, i0] >= 0:
                continue
            pile = [(int(i0), j0)]
            zone[j0, i0] = nz
            while pile:
                i, j = pile.pop()
                for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    a2, b2 = i + di, j + dj
                    if 0 <= a2 < nx and 0 <= b2 < ny and zone[b2, a2] < 0 and not barriere[b2, a2]:
                        zone[b2, a2] = nz
                        pile.append((a2, b2))
            nz += 1
    votes = np.zeros(max(nz, 1))
    for liste, v in ((cote_mer, 1.0), (cote_terre, -1.0)):
        for i, j in liste:
            if 0 <= i < nx and 0 <= j < ny and zone[j, i] >= 0:
                votes[zone[j, i]] += v
    mer = (zone >= 0) & (votes[np.maximum(zone, 0)] > 0)
    print(f"{nz} zone(s) séparées par la côte, {int((votes > 0).sum())} en mer")
    # La barrière (côte elle-même) compte comme mer si elle touche la mer.
    voisin = np.zeros_like(mer)
    voisin[1:, :] |= mer[:-1, :]
    voisin[:-1, :] |= mer[1:, :]
    voisin[:, 1:] |= mer[:, :-1]
    voisin[:, :-1] |= mer[:, 1:]
    mer |= barriere & voisin

    eau = G.keep_large(eau, G.MIN_AREA_CELLS) | mer
    print(f"eau : {eau.mean() * 100:.1f} % de la grille (dont océan {mer.mean() * 100:.1f} %), {len(cotes)} tronçons de côte")
    d_terre = G.distance(eau)
    d_eau = G.distance(~eau)
    s = np.where(eau, -d_eau, d_terre)
    code = np.clip(np.round((s + OFFSET) / STEP), 0, 255).astype(np.uint8)
    out = os.path.join(region_dir, g.get("fichier", "eau.bin"))
    code.tofile(out)
    print(f"écrit : {os.path.normpath(out)} ({code.size} octets)")


if __name__ == "__main__":
    main()
