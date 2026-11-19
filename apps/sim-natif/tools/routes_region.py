"""Réseau routier d'une région pour la circulation et le GPS du jeu.

Lit les extraits OSM des chunks (cache/osm/*.json, tools/osm_telecharger.py)
et écrit assets/regions/<id>/routes.bin, versionné (données OSM, ODbL).

Format « ROU3 » (petit-boutiste) :
    « ROU3 »
    u32 nombre de noms, puis par nom : u16 longueur, octets UTF-8
    u32 nombre de voies, puis par voie :
        u8 classe (0 trunk/primary, 1 secondary, 2 tertiary, 3 residential/unclassified,
           4 service : ruelles de desserte, pas de circulation)
        u8 drapeaux : 1 sens unique, 2 rond-point, 4 goudronnée
        u8 largeur de la chaussée (dm), u8 emprise (dm) : d'une limite de
           parcelle à l'autre (murs et maisons restent dehors)
        u32 n° du nom (0xFFFFFFFF : sans nom)
        u16 nombre de points, puis les points en f32 (est, nord),
        mètres depuis l'origine de la région.

- Sens unique : oneway=yes/1/true, ou implicite sur un rond-point
  (junction=roundabout/circular, sauf oneway=no) ; oneway=-1 : les points
  sont retournés pour suivre le sens de circulation.
- Goudronnée : même règle que le rendu (tools/blender/osm_vers_glb.py,
  `type_chaussee`) : surface=* si renseignée, sinon grands axes et tertiaires
  goudronnés, rues de quartier en terre.
- Nom : name=*, sinon ref=* (ex. « RN1 »).

Usage : python tools/routes_region.py assets/regions/brazzaville
"""

import json
import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(__file__))
from osm_telecharger import Repere

CLASSES = {"motorway": 0, "trunk": 0, "primary": 0, "secondary": 1, "tertiary": 2,
           "unclassified": 3, "residential": 3, "living_street": 3, "service": 4}
# Largeur de chaussée (m) = osm_vers_glb.py ROUTES ; emprise (m) entre les
# limites de parcelles : ~10 m pour une ruelle de quartier, bien plus pour les
# avenues (chaussée + trottoirs + accotements).
LARGEURS = {"motorway": (16.0, 24.0), "trunk": (16.0, 24.0), "primary": (14.0, 22.0), "secondary": (11.0, 18.0),
            "tertiary": (8.0, 14.0), "unclassified": (6.5, 10.5), "residential": (6.0, 10.0),
            "living_street": (5.0, 8.0), "service": (4.0, 7.0)}
# = osm_vers_glb.py (GOUDRONNEES, REVETU, NON_REVETU).
GOUDRONNEES = {"motorway", "trunk", "primary", "secondary", "tertiary"}
REVETU = {"asphalt", "paved", "concrete", "paving_stones", "sett", "concrete:plates"}
NON_REVETU = {"unpaved", "ground", "dirt", "sand", "gravel", "earth", "compacted", "mud", "grass"}

SENS_UNIQUE, ROND_POINT, GOUDRONNEE = 1, 2, 4
SANS_NOM = 0xFFFFFFFF


def goudronnee(t, hw):
    surf = t.get("surface")
    if surf in NON_REVETU:
        return False
    return surf in REVETU or hw in GOUDRONNEES


def main():
    region_dir = sys.argv[1]
    region = json.load(open(os.path.join(region_dir, "region.json"), encoding="utf-8"))
    rep = Repere(region)
    osm_dir = os.path.join(region_dir, "cache", "osm")
    voies = {}
    for f in sorted(os.listdir(osm_dir)):
        if not f.endswith(".json"):
            continue
        for e in json.load(open(os.path.join(osm_dir, f), encoding="utf-8"))["elements"]:
            t = e.get("tags", {})
            hw = t.get("highway", "").replace("_link", "")
            if e["type"] != "way" or hw not in CLASSES or not e.get("geometry") or e["id"] in voies:
                continue
            pts = [rep.local(p["lat"], p["lon"]) for p in e["geometry"]]
            if len(pts) < 2 or len(pts) > 65535:
                continue
            giratoire = t.get("junction") in ("roundabout", "circular")
            sens = t.get("oneway", "")
            if sens == "-1":
                pts.reverse()
            un = sens in ("yes", "1", "true", "-1") or (giratoire and sens != "no")
            drapeaux = (SENS_UNIQUE if un else 0) | (ROND_POINT if giratoire else 0) | (GOUDRONNEE if goudronnee(t, hw) else 0)
            nom = (t.get("name") or t.get("ref") or "").strip()
            larg, emprise = LARGEURS[hw]
            if t.get("highway", "").endswith("_link"):
                larg, emprise = larg * 0.7, emprise * 0.7
            voies[e["id"]] = (CLASSES[hw], drapeaux, nom, pts, larg, emprise)

    noms = sorted({nom for _, _, nom, *_ in voies.values() if nom})
    index = {nom: i for i, nom in enumerate(noms)}
    out = bytearray(b"ROU3")
    out += struct.pack("<I", len(noms))
    for nom in noms:
        b = nom.encode("utf-8")
        out += struct.pack("<H", len(b)) + b
    out += struct.pack("<I", len(voies))
    long_tot = 0.0
    stats = {"sens unique": 0, "rond-point": 0, "goudronnée": 0, "nommée": 0}
    for c, drapeaux, nom, pts, larg, emprise in voies.values():
        out += struct.pack("<BBBBIH", c, drapeaux, round(larg * 10), round(emprise * 10), index.get(nom, SANS_NOM), len(pts))
        for x, y in pts:
            out += struct.pack("<ff", x, y)
        long_tot += sum(math.dist(pts[i], pts[i + 1]) for i in range(len(pts) - 1))
        stats["sens unique"] += bool(drapeaux & SENS_UNIQUE)
        stats["rond-point"] += bool(drapeaux & ROND_POINT)
        stats["goudronnée"] += bool(drapeaux & GOUDRONNEE)
        stats["nommée"] += bool(nom)
    dst = os.path.join(region_dir, "routes.bin")
    open(dst, "wb").write(out)
    print(f"{len(voies)} voies, {long_tot / 1000:.0f} km, {len(noms)} noms, {stats} -> {dst} ({len(out) // 1024} Ko)")


if __name__ == "__main__":
    main()
