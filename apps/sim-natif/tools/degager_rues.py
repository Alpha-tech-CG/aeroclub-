"""Chaussées dégagées : aucune maison OSM ne déborde sur une rue.

Les bâtiments et les rues d'OpenStreetMap à Brazzaville sont tracés à la main
sur des images aériennes différentes : à 1 ou 2 m près, beaucoup de maisons
mordent sur la chaussée des ruelles. Au sol, la voiture du joueur et la
circulation passaient alors à travers les murs.

Pour chaque maison (≤ 700 m²) dont le rectangle orienté touche une chaussée
(demi-largeur + `MARGE`), on la recule perpendiculairement à la rue, par pas de
25 cm et au plus de `RECUL_MAX` m, sans la faire chevaucher une autre maison.
Sinon (maison serrée contre ses voisines), on rabote son côté rue — elle
devient moins profonde, jamais moins de `PROFONDEUR_MIN` m ni de la moitié
de sa profondeur — ; en dernier recours elle est retirée. Les grands bâtiments
ne bougent pas.

Utilisé par tools/blender/osm_vers_glb.py (boîtes des chunks et maisons.bin) ;
sans Blender, `python tools/degager_rues.py assets/regions/brazzaville 1 -1`
affiche les statistiques d'un chunk.
"""

import json
import math
import os
import sys

# Largeur de chaussée (m) par classe OSM (= routes_region.py LARGEURS).
LARGEURS = {"motorway": 16.0, "trunk": 16.0, "primary": 14.0, "secondary": 11.0, "tertiary": 8.0,
            "unclassified": 6.5, "residential": 6.0, "living_street": 5.0, "service": 4.0}
MARGE = 0.4
RECUL_MAX = 3.0
PAS = 0.25
AIRE_MAX = 700.0
PROFONDEUR_MIN = 3.0
M = 25.0  # maille des index (m)


def boite_orientee(pts):
    """Rectangle englobant aligné sur l'arête la plus longue (= osm_vers_glb.py)."""
    best = max(range(len(pts)), key=lambda i: math.dist(pts[i], pts[(i + 1) % len(pts)]))
    (x0, y0), (x1, y1) = pts[best], pts[(best + 1) % len(pts)]
    L = math.dist((x0, y0), (x1, y1)) or 1.0
    ux, uy = (x1 - x0) / L, (y1 - y0) / L
    vx, vy = -uy, ux
    us = [(p[0] - x0) * ux + (p[1] - y0) * uy for p in pts]
    vs = [(p[0] - x0) * vx + (p[1] - y0) * vy for p in pts]
    a0, a1, b0, b1 = min(us), max(us), min(vs), max(vs)
    return [(x0 + ux * a + vx * b, y0 + uy * a + vy * b) for a, b in ((a0, b0), (a1, b0), (a1, b1), (a0, b1))]


def _aire(pts):
    return abs(sum(pts[i][0] * pts[(i + 1) % len(pts)][1] - pts[(i + 1) % len(pts)][0] * pts[i][1] for i in range(len(pts)))) / 2


def _dans(p, poly):
    x, y = p
    r = False
    for i in range(len(poly)):
        (x0, y0), (x1, y1) = poly[i], poly[(i + 1) % len(poly)]
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            r = not r
    return r


def _d_point_seg(p, a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    l2 = dx * dx + dy * dy or 1e-9
    u = max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2))
    return math.hypot(p[0] - a[0] - u * dx, p[1] - a[1] - u * dy)


def _secants(a, b, c, d):
    def o(p, q, r):
        return (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    return (o(a, b, c) > 0) != (o(a, b, d) > 0) and (o(c, d, a) > 0) != (o(c, d, b) > 0)


def d_poly_seg(poly, a, b):
    """Distance d'un polygone (convexe ou non) à un segment ; 0 s'ils se touchent."""
    if _dans(a, poly) or _dans(b, poly):
        return 0.0
    d = min(_d_point_seg(a, poly[i], poly[(i + 1) % len(poly)]) for i in range(len(poly)))
    d = min(d, min(_d_point_seg(b, poly[i], poly[(i + 1) % len(poly)]) for i in range(len(poly))))
    for i in range(len(poly)):
        p, q = poly[i], poly[(i + 1) % len(poly)]
        if _secants(p, q, a, b):
            return 0.0
        d = min(d, _d_point_seg(p, a, b))
    return d


def _chevauche(p, q, jeu=0.05):
    """Deux rectangles orientés se chevauchent-ils (axes séparateurs) ?"""
    for poly in (p, q):
        for i in range(len(poly)):
            (x0, y0), (x1, y1) = poly[i], poly[(i + 1) % len(poly)]
            nx, ny = y0 - y1, x1 - x0
            L = math.hypot(nx, ny) or 1.0
            nx, ny = nx / L, ny / L
            a = [x * nx + y * ny for x, y in p]
            b = [x * nx + y * ny for x, y in q]
            if max(a) <= min(b) + jeu or max(b) <= min(a) + jeu:
                return False
    return True


def _mailles(poly, marge=0.0):
    xs, ys = [p[0] for p in poly], [p[1] for p in poly]
    for cx in range(int(math.floor((min(xs) - marge) / M)), int(math.floor((max(xs) + marge) / M)) + 1):
        for cy in range(int(math.floor((min(ys) - marge) / M)), int(math.floor((max(ys) + marge) / M)) + 1):
            yield cx, cy


def raboter(b, n, sur_chaussee):
    """Rabote le côté de `b` qui regarde la rue (normale `n` vers la maison)."""
    # Arêtes 0-1 / 2-3 et 1-2 / 3-0 : on garde l'axe le plus proche de n.
    best = None
    for i in range(4):
        p, q = b[i], b[(i + 1) % 4]
        ex, ey = q[0] - p[0], q[1] - p[1]
        L = math.hypot(ex, ey) or 1.0
        # Normale entrante de l'arête i (rectangle direct ou indirect).
        m = ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2)
        c = (sum(x for x, _ in b) / 4, sum(y for _, y in b) / 4)
        inx, iny = c[0] - m[0], c[1] - m[1]
        prof = math.hypot(inx, iny) * 2
        inx, iny = inx / (prof / 2 or 1), iny / (prof / 2 or 1)
        al = inx * n[0] + iny * n[1]
        if best is None or al > best[0]:
            best = (al, i, (inx, iny), prof)
    _, i, (inx, iny), prof = best
    k = 1
    while True:
        d = k * PAS
        if prof - d < max(PROFONDEUR_MIN, prof / 2):
            return None
        nb = list(b)
        for j in (i, (i + 1) % 4):
            nb[j] = (b[j][0] + inx * d, b[j][1] + iny * d)
        if sur_chaussee(nb) is None:
            return nb
        k += 1


def degager(elements, loc):
    """{id OSM du bâtiment : None (retiré) ou nouveau rectangle orienté (4 coins)}
    pour les maisons qui débordent sur une chaussée ; `loc(p)` : nœud OSM → (x, y) en m."""
    segs = {}
    for el in elements:
        t = el.get("tags", {})
        hw = t.get("highway", "")
        cls = hw.replace("_link", "")
        if el["type"] != "way" or cls not in LARGEURS or not el.get("geometry") or "building" in t:
            continue
        demi = LARGEURS[cls] * (0.7 if hw.endswith("_link") else 1.0) / 2 + MARGE
        pts = [loc(p) for p in el["geometry"]]
        for a, b in zip(pts, pts[1:]):
            for k in _mailles([a, b], demi):
                segs.setdefault(k, []).append((a, b, demi))

    boites, maisons = {}, []
    grille = {}
    for el in elements:
        t = el.get("tags", {})
        if "building" not in t or el["type"] != "way" or not el.get("geometry"):
            continue
        pts = [loc(p) for p in el["geometry"]]
        if len(pts) > 1 and pts[0] == pts[-1]:
            pts = pts[:-1]
        if len(pts) < 3:
            continue
        b = boite_orientee(pts)
        boites[el["id"]] = b
        for k in _mailles(b):
            grille.setdefault(k, []).append(el["id"])
        if _aire(pts) <= AIRE_MAX:
            maisons.append(el["id"])

    def sur_chaussee(poly):
        """Segment de chaussée touché le plus profondément, ou None."""
        pire = None
        vus = set()
        for k in _mailles(poly):
            for s in segs.get(k, ()):
                if id(s) in vus:
                    continue
                vus.add(id(s))
                a, b, demi = s
                ex = demi - d_poly_seg(poly, a, b)
                if ex > 0 and (pire is None or ex > pire[0]):
                    pire = (ex, a, b)
        return pire

    def heurte_voisin(oid, poly):
        for k in _mailles(poly):
            for o in grille.get(k, ()):
                if o != oid and _chevauche(poly, boites[o]):
                    return True
        return False

    out = {}
    for oid in maisons:
        b = boites[oid]
        pire = sur_chaussee(b)
        if pire is None:
            continue
        _, a, s = pire
        c = (sum(p[0] for p in b) / 4, sum(p[1] for p in b) / 4)
        # Sens du recul : perpendiculaire à la rue, du côté du centre de la maison.
        dx, dy = s[0] - a[0], s[1] - a[1]
        L = math.hypot(dx, dy) or 1.0
        nx, ny = -dy / L, dx / L
        if (c[0] - a[0]) * nx + (c[1] - a[1]) * ny < 0:
            nx, ny = -nx, -ny
        resultat = None
        k = 1
        while k * PAS <= RECUL_MAX + 1e-6:
            d = k * PAS
            nb = [(x + nx * d, y + ny * d) for x, y in b]
            if sur_chaussee(nb) is None:
                if not heurte_voisin(oid, nb):
                    resultat = nb
                break
            k += 1
        if resultat is None:
            resultat = raboter(b, (nx, ny), sur_chaussee)
        out[oid] = resultat
        if resultat:
            # La maison déplacée occupe sa nouvelle place pour les suivantes.
            boites[oid] = resultat
            for kk in _mailles(resultat):
                grille.setdefault(kk, []).append(oid)
    return out


if __name__ == "__main__":
    sys.path.insert(0, os.path.dirname(__file__))
    from osm_telecharger import Repere
    region_dir, cx, cy = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    rep = Repere(json.load(open(os.path.join(region_dir, "region.json"), encoding="utf-8")))
    osm = json.load(open(os.path.join(region_dir, "cache", "osm", f"{cx}_{cy}.json"), encoding="utf-8"))
    r = degager(osm["elements"], lambda p: rep.local(p["lat"], p["lon"]))
    n_bat = sum(1 for e in osm["elements"] if "building" in e.get("tags", {}))
    print(f"{n_bat} bâtiments : {sum(v is not None for v in r.values())} reculés ou rabotés, "
          f"{sum(v is None for v in r.values())} retirés")
