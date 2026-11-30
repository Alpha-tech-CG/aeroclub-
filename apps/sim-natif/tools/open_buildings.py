"""Bâtiments Google Open Buildings v3 → complément des bâtiments OSM des régions.

    python tools/open_buildings.py                 # toutes les régions qui ont cache/osm
    python tools/open_buildings.py brazzaville oyo # seulement celles-ci
    python tools/open_buildings.py --tailles       # cellules S2 à télécharger et leur poids

OpenStreetMap ne connaît qu'une partie des maisons du Congo (quartiers entiers
vides hors du centre de Brazzaville et dans les villes de l'intérieur). Google
Open Buildings v3 (bâtiments détectés sur images satellite, 2023) les a presque
toutes. Ce script :

1. trouve les cellules S2 de niveau 6 qui couvrent les régions (s2sphere) ;
2. télécharge chaque cellule EN FLUX depuis le stockage public
   (storage.googleapis.com/open-buildings-data/v3/polygons_s2_level_6_gzip_no_header)
   et ne garde que les lignes qui tombent dans une région → `cache/open_buildings/<jeton>.csv.gz`
   (quelques Mo au lieu de centaines : le fichier brut n'est jamais écrit) ;
3. écarte les détections peu sûres (seuil « 85 % de précision » de la cellule de
   niveau 4, `score_thresholds_s2_level_4.csv`) et celles déjà présentes dans OSM
   (centre de l'une dans le contour de l'autre) ;
4. écrit `assets/regions/<id>/cache/open_buildings/<cx>_<cy>.json`, même forme
   que `cache/osm/<cx>_<cy>.json` (chemins « building=yes »), chaque bâtiment
   dans le carré de son centre. `tools/blender/osm_vers_glb.py` les ajoute aux
   bâtiments OSM (chunks 3D et maisons.bin) ; les rues les dégagent comme les autres.

Données : Google Open Buildings v3, double licence CC BY 4.0 / ODbL 1.0 (on
retient ODbL, comme OSM). Attribution obligatoire (LICENCES-TIERCES, crédits).
Aucune image ni tuile Google : seulement les contours vectoriels publiés.
"""

import csv
import gzip
import io
import json
import math
import os
import sys

import requests
import s2sphere

ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ICI)
from osm_telecharger import Repere  # noqa: E402

RACINE = os.path.normpath(os.path.join(ICI, ".."))
REGIONS = os.path.join(RACINE, "assets", "regions")
CACHE = os.path.join(RACINE, "cache", "open_buildings")
BASE = "https://storage.googleapis.com/open-buildings-data/v3"
SEUILS = BASE + "/score_thresholds_s2_level_4.csv"
SOURCE = "Google Open Buildings v3"
# Identifiants des chemins ajoutés : au-delà de ceux d'OSM (~1,4 milliard).
ID0 = 900_000_000_000
# Marge (m) autour des carrés d'une région.
MARGE = 0.0
# Plus petite emprise gardée (m²) : en dessous, latrines, réservoirs, bruit.
AIRE_MIN = 12.0
csv.field_size_limit(10_000_000)


def regions_choisies(noms):
    out = []
    for d in sorted(os.listdir(REGIONS)):
        osm = os.path.join(REGIONS, d, "cache", "osm")
        if not os.path.isdir(osm) or (noms and d not in noms):
            continue
        region = json.load(open(os.path.join(REGIONS, d, "region.json"), encoding="utf-8"))
        rep = Repere(region)
        chunks = sorted(tuple(int(v) for v in f[:-5].split("_")) for f in os.listdir(osm) if f.endswith(".json"))
        if not chunks:
            continue
        t = rep.taille
        e0 = min(c[0] for c in chunks) * t - MARGE
        e1 = (max(c[0] for c in chunks) + 1) * t + MARGE
        n0 = min(c[1] for c in chunks) * t - MARGE
        n1 = (max(c[1] for c in chunks) + 1) * t + MARGE
        la0, lo0 = rep.geo(e0, n0)
        la1, lo1 = rep.geo(e1, n1)
        out.append({"id": d, "rep": rep, "chunks": set(chunks), "bbox": (la0, lo0, la1, lo1)})
    return out


def cellules(regions, niveau):
    cov = s2sphere.RegionCoverer()
    cov.min_level = cov.max_level = niveau
    jetons = set()
    for r in regions:
        la0, lo0, la1, lo1 = r["bbox"]
        rect = s2sphere.LatLngRect.from_point_pair(s2sphere.LatLng.from_degrees(la0, lo0),
                                                   s2sphere.LatLng.from_degrees(la1, lo1))
        for c in cov.get_covering(rect):
            jetons.add(c.to_token())
    return sorted(jetons)


def url_cellule(jeton):
    return f"{BASE}/polygons_s2_level_6_gzip_no_header/{jeton}_buildings.csv.gz"


def taille(jeton):
    r = requests.head(url_cellule(jeton), timeout=60)
    return int(r.headers.get("Content-Length", 0)) if r.ok else 0


def dans_une(lat, lon, bboxes):
    for la0, lo0, la1, lo1 in bboxes:
        if la0 <= lat <= la1 and lo0 <= lon <= lo1:
            return True
    return False


def telecharger(jeton, bboxes):
    """Cellule S2 en flux → lignes dans les régions, écrites dans le cache."""
    os.makedirs(CACHE, exist_ok=True)
    out = os.path.join(CACHE, f"{jeton}.csv.gz")
    if os.path.exists(out):
        return out
    tmp = out + ".part"
    lu = gardes = 0
    with requests.get(url_cellule(jeton), stream=True, timeout=120) as r:
        if r.status_code == 404:
            print(f"  {jeton} : aucune donnée (404)")
            with gzip.open(tmp, "wt", encoding="utf-8"):
                pass
            os.replace(tmp, out)
            return out
        r.raise_for_status()
        total = int(r.headers.get("Content-Length", 0))
        r.raw.decode_content = False
        brut = r.raw
        with gzip.GzipFile(fileobj=brut) as gz, gzip.open(tmp, "wt", encoding="utf-8") as f:
            for n, ligne in enumerate(io.TextIOWrapper(gz, encoding="utf-8")):
                lu += 1
                a, b, _ = ligne.split(",", 2)
                if dans_une(float(a), float(b), bboxes):
                    f.write(ligne)
                    gardes += 1
                if n % 2_000_000 == 0 and n:
                    print(f"  {jeton} : {lu:,} lignes lues, {gardes:,} gardées ({brut.tell() * 100 // max(total, 1)} %)",
                          flush=True)
    os.replace(tmp, out)
    print(f"  {jeton} : {lu:,} bâtiments dans la cellule, {gardes:,} dans les régions")
    return out


def seuils():
    chemin = os.path.join(CACHE, "seuils_s2_niveau4.csv")
    if not os.path.exists(chemin):
        os.makedirs(CACHE, exist_ok=True)
        r = requests.get(SEUILS, timeout=60)
        r.raise_for_status()
        open(chemin, "wb").write(r.content)
    return {row["s2_token"]: float(row["confidence_threshold_85%_precision"])
            for row in csv.DictReader(open(chemin, encoding="utf-8"))}


def contour_wkt(wkt):
    """Anneau extérieur du premier polygone d'un WKT POLYGON / MULTIPOLYGON → [(lon, lat)]."""
    i = wkt.index("((")
    j = wkt.index(")", i)
    s = wkt[i:j].lstrip("(")
    pts = []
    for p in s.split(","):
        x, y = p.split()
        pts.append((float(x), float(y)))
    return pts


def aire(pts):
    return 0.5 * sum(pts[i][0] * pts[i - 1][1] - pts[i - 1][0] * pts[i][1] for i in range(len(pts)))


def dedans(x, y, poly):
    c = False
    j = len(poly) - 1
    for i in range(len(poly)):
        xi, yi = poly[i]
        xj, yj = poly[j]
        if (yi > y) != (yj > y) and x < (xj - xi) * (y - yi) / (yj - yi + 1e-12) + xi:
            c = not c
        j = i
    return c


class Grille:
    """Contours (repère local) rangés par case de 50 m."""

    def __init__(self, pas=50.0):
        self.pas, self.cases = pas, {}

    def cle(self, x, y):
        return int(math.floor(x / self.pas)), int(math.floor(y / self.pas))

    def ajouter(self, poly):
        xs, ys = [p[0] for p in poly], [p[1] for p in poly]
        bb = (min(xs), min(ys), max(xs), max(ys))
        c = (sum(xs) / len(xs), sum(ys) / len(ys))
        a, b = self.cle(bb[0], bb[1])
        e, f = self.cle(bb[2], bb[3])
        for i in range(a, e + 1):
            for j in range(b, f + 1):
                self.cases.setdefault((i, j), []).append((poly, bb, c))

    def recouvre(self, poly, c):
        """Un contour déjà rangé contient le centre de `poly`, ou `poly` contient son centre."""
        xs, ys = [p[0] for p in poly], [p[1] for p in poly]
        a, b = self.cle(min(xs), min(ys))
        e, f = self.cle(max(xs), max(ys))
        for i in range(a, e + 1):
            for j in range(b, f + 1):
                for q, bb, cq in self.cases.get((i, j), ()):
                    if bb[0] <= c[0] <= bb[2] and bb[1] <= c[1] <= bb[3] and dedans(c[0], c[1], q):
                        return True
                    if min(xs) <= cq[0] <= max(xs) and min(ys) <= cq[1] <= max(ys) and dedans(cq[0], cq[1], poly):
                        return True
        return False


def batiments_osm(region):
    osm_dir = os.path.join(REGIONS, region["id"], "cache", "osm")
    vus, grille = set(), Grille()
    rep = region["rep"]
    for f in os.listdir(osm_dir):
        if not f.endswith(".json"):
            continue
        for el in json.load(open(os.path.join(osm_dir, f), encoding="utf-8"))["elements"]:
            if "building" not in el.get("tags", {}) or el["id"] in vus:
                continue
            vus.add(el["id"])
            g = el.get("geometry")
            if el["type"] == "relation":
                g = next((m.get("geometry") for m in el.get("members", []) if m.get("role") == "outer"), None)
            if not g or len(g) < 3:
                continue
            grille.ajouter([rep.local(p["lat"], p["lon"]) for p in g])
    return grille, len(vus)


def traiter_region(region, fichiers, seuil_de):
    rep, t = region["rep"], region["rep"].taille
    la0, lo0, la1, lo1 = region["bbox"]
    grille, n_osm = batiments_osm(region)
    par_chunk, n_lus, n_doute, n_osm_deja, n_petits = {}, 0, 0, 0, 0
    for jeton, chemin in fichiers:
        seuil = seuil_de.get(s2sphere.CellId.from_token(jeton).parent(4).to_token(), 0.75)
        for lat, lon, surf, conf, wkt, *_ in csv.reader(gzip.open(chemin, "rt", encoding="utf-8")):
            lat, lon = float(lat), float(lon)
            if not (la0 <= lat <= la1 and lo0 <= lon <= lo1):
                continue
            n_lus += 1
            if float(conf) < seuil:
                n_doute += 1
                continue
            if float(surf) < AIRE_MIN:
                n_petits += 1
                continue
            geo = contour_wkt(wkt)
            loc = [rep.local(la, lo) for lo, la in geo]
            if loc[0] == loc[-1]:
                loc = loc[:-1]
            if len(loc) < 3 or abs(aire(loc)) < AIRE_MIN:
                n_petits += 1
                continue
            c = (sum(p[0] for p in loc) / len(loc), sum(p[1] for p in loc) / len(loc))
            ch = (int(math.floor(c[0] / t)), int(math.floor(c[1] / t)))
            if ch not in region["chunks"]:
                continue
            if grille.recouvre(loc, c):
                n_osm_deja += 1
                continue
            par_chunk.setdefault(ch, []).append(geo)
    sortie = os.path.join(REGIONS, region["id"], "cache", "open_buildings")
    os.makedirs(sortie, exist_ok=True)
    for f in os.listdir(sortie):
        if f.endswith(".json"):
            os.remove(os.path.join(sortie, f))
    n = 0
    for (cx, cy), polys in sorted(par_chunk.items()):
        els = []
        for geo in polys:
            els.append({"type": "way", "id": ID0 + n, "tags": {"building": "yes", "source": SOURCE},
                        "geometry": [{"lat": round(la, 7), "lon": round(lo, 7)} for lo, la in geo]})
            n += 1
        json.dump({"source": SOURCE, "licence": "ODbL 1.0 (ou CC BY 4.0)", "elements": els},
                  open(os.path.join(sortie, f"{cx}_{cy}.json"), "w", encoding="utf-8"), separators=(",", ":"))
    print(f"{region['id']:>14} : OSM {n_osm:>7,} | Open Buildings {n_lus:>7,} lus, {n_doute:,} peu sûrs, "
          f"{n_petits:,} minuscules, {n_osm_deja:,} déjà dans OSM → {n:,} ajoutés")
    return n


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    regions = regions_choisies(set(args))
    if not regions:
        sys.exit("aucune région avec cache/osm")
    jetons = cellules(regions, 6)
    if "--tailles" in sys.argv:
        tot = 0
        for j in jetons:
            s = taille(j)
            tot += s
            print(f"{j} : {s / 1e6:,.0f} Mo")
        print(f"{len(jetons)} cellules, {tot / 1e9:.2f} Go à lire (en flux, rien de brut n'est gardé)")
        return
    bboxes = [r["bbox"] for r in regions]
    print(f"{len(regions)} régions, {len(jetons)} cellules S2 de niveau 6")
    fichiers = [(j, telecharger(j, bboxes)) for j in jetons]
    seuil_de = seuils()
    total = 0
    for r in regions:
        total += traiter_region(r, fichiers, seuil_de)
    print(f"total : {total:,} bâtiments ajoutés")


if __name__ == "__main__":
    main()
