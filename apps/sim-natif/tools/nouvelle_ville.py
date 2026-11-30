"""Crée une région jouable complète pour une ville du Congo et son aérodrome.

    python tools/nouvelle_ville.py FCPL dolisie "Dolisie" [--rayon 4] [--etapes …]

À partir de l'aérodrome (OurAirports, `regions/afrique-centrale/aerodromes.json`)
et de la ville la plus proche dans OSM (place=city|town|village), écrit dans
`assets/regions/<id>/` :

- region.json (origine = aérodrome, grille d'eau 40 km et plus, centre urbain,
  indicatif ATC = nom de la ville), zones.json (ville + aérodrome, ouvertes dès
  la phase 1), pois.json (aérodrome, centre-ville, mairie, marchés, stade,
  cathédrale… trouvés dans OSM) ;
- cache/osm/<cx>_<cy>.json : UNE requête Overpass pour toute la ville (au lieu
  d'une par carré de 3 km), redécoupée en carrés comme `osm_telecharger.py`
  (un élément va dans chaque carré qu'il touche, comme une requête par carré) ;
- puis enchaîne les outils existants : eau_region.py, mnt_region.py,
  sol_region.py, aerodrome_osm.py (ou la piste d'OurAirports si OSM n'en a
  pas), routes_region.py, marches_region.py ; le niveau de l'eau (fleuves) est
  lu sur le relief aux cellules d'eau.

Les bâtiments absents d'OSM s'ajoutent avec `tools/open_buildings.py <id>`
(Google Open Buildings v3, contours vectoriels seulement). Les chunks 3D et
les maisons (Blender) se font ensuite avec
`tools/blender/osm_vers_glb.py -- --region … --tous` puis `--tous --maisons`,
après `sim-bevy --exporter-relief` (voir docs/monde-congo.md).

Données : © contributeurs OpenStreetMap (ODbL 1.0), OurAirports (domaine public),
Copernicus (Sentinel-2, DEM). De Google : seulement Open Buildings (ODbL).
"""

import argparse
import json
import math
import os
import struct
import subprocess
import sys

import numpy as np

ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ICI)
from osm_telecharger import Repere, requete, telecharger  # noqa: E402

RACINE = os.path.normpath(os.path.join(ICI, ".."))
REGIONS = os.path.join(RACINE, "assets", "regions")
M_LAT = 110_574.0
CHUNK = 3000.0
RANG = {"city": 3, "town": 2, "village": 1}


def m_lon(lat):
    return 111_320.0 * math.cos(math.radians(lat))


def aerodrome(oaci):
    d = json.load(open(os.path.join(REGIONS, "afrique-centrale", "aerodromes.json"), encoding="utf-8"))
    for a in d["aerodromes"]:
        if a["ident"] == oaci:
            return a
    sys.exit(f"{oaci} absent d'aerodromes.json")


def ville_proche(a, nom):
    q = (f'[out:json][timeout:60];node["place"~"^(city|town|village)$"](around:20000,{a["lat"]},{a["lon"]});out;')
    els = json.loads(telecharger(q))["elements"]
    cible = nom.lower().replace("-", " ")
    def score(e):
        t = e.get("tags", {})
        n = t.get("name", "").lower().replace("-", " ")
        d = math.hypot((e["lat"] - a["lat"]) * M_LAT, (e["lon"] - a["lon"]) * m_lon(a["lat"]))
        return (cible in n or n in cible, RANG.get(t.get("place"), 0), -d)
    if not els:
        return a["lat"], a["lon"], "village"
    best = max(els, key=score)
    return best["lat"], best["lon"], best["tags"].get("place", "town")


def ecrire(chemin, obj):
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    json.dump(obj, open(chemin, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
    open(chemin, "a", encoding="utf-8").write("\n")


def altitude_nationale(lat, lon):
    p = os.path.join(REGIONS, "congo", "mnt_national.bin")
    b = open(p, "rb").read()
    nlon, nlat = struct.unpack("<II", b[4:12])
    lon0, lat0, pas = struct.unpack("<ddd", b[12:36])
    h = np.frombuffer(b[36:], "<i2").reshape(nlat, nlon)
    return float(h[int(round((lat - lat0) / pas)), int(round((lon - lon0) / pas))])


def outil(*args):
    print("  →", " ".join(args), flush=True)
    subprocess.run([sys.executable, os.path.join(ICI, args[0]), *args[1:]], check=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("oaci")
    ap.add_argument("id")
    ap.add_argument("nom")
    ap.add_argument("--rayon", type=float, default=4.0, help="rayon (km) de la ville détaillée autour de son centre")
    ap.add_argument("--etapes", default="base,osm,eau,mnt,sol,aero,routes", help="étapes à faire")
    a = ap.parse_args()
    et = set(a.etapes.split(","))
    ad = aerodrome(a.oaci)
    dossier = os.path.join(REGIONS, a.id)
    lat0, lon0 = ad["lat"], ad["lon"]
    ml = m_lon(lat0)

    if "base" in et:
        vl, vo, rang = ville_proche(ad, a.nom)
        print(f"{a.nom} : centre {vl:.4f}, {vo:.4f} ({rang}), aérodrome {a.oaci} à "
              f"{math.hypot((vl - lat0) * M_LAT, (vo - lon0) * ml) / 1000:.1f} km")
        r = a.rayon * 1000
        # Zone détaillée : la ville (rayon) + l'aérodrome (2,5 km autour).
        e_v, n_v = (vo - lon0) * ml, (vl - lat0) * M_LAT
        e0, e1 = min(e_v - r, -2500), max(e_v + r, 2500)
        n0, n1 = min(n_v - r, -2500), max(n_v + r, 2500)
        bbox = [lat0 + n0 / M_LAT, lon0 + e0 / ml, lat0 + n1 / M_LAT, lon0 + e1 / ml]
        # Grille d'eau / relief : la zone détaillée + 15 km, au moins 40 × 40 km.
        cote = max(40_000.0, max(e1 - e0, n1 - n0) + 30_000.0)
        cx, cy = (e0 + e1) / 2, (n0 + n1) / 2
        nx = int(cote / 60)
        est0 = round((cx - cote / 2) / 60) * 60
        nord0 = round((cy - cote / 2) / 60) * 60
        alt = altitude_nationale(lat0, lon0)
        nom_terrain = ad["nom"].replace(" Airport", "").replace(" International", "").strip()
        region = {
            "id": a.id,
            "nom": a.nom,
            "pays": "République du Congo",
            "origine": {"latitude": lat0, "longitude": lon0, "altitude": round(alt, 1), "source": f"OurAirports {a.oaci}, altitude Copernicus DEM"},
            "aeroport_principal": a.oaci,
            "taille_chunk_m": CHUNK,
            "niveau_eau_m": 0.0,
            "licence": "Données géographiques © contributeurs OpenStreetMap, ODbL 1.0",
            "eau": {"fichier": "eau.bin", "est0": float(est0), "nord0": float(nord0), "cellule": 60.0, "nx": nx, "ny": nx},
            "centres_urbains": [{"lat": vl, "lon": vo, "rayon": r * 0.9, "densite": 0.85 if rang != "village" else 0.6, "nom": a.nom}],
            "centres_affaires": [],
            "indicatif_atc": a.nom,
            "nom_terrain": nom_terrain if nom_terrain.lower() != a.nom.lower() else "",
            "couleur_eau": [0.22, 0.23, 0.17],
        }
        ecrire(os.path.join(dossier, "region.json"), region)
        zones = {"region": a.id, "zones": [
            {"id": f"{a.id}-ville", "nom": a.nom, "bbox": [round(v, 5) for v in bbox], "niveau_detail": 3, "terrain": "urbain",
             "densite_batiments": 0.6, "densite_vegetation": 0.4, "routes_principales": [], "phase": 1},
            {"id": f"{a.id}-aeroport", "nom": f"Aérodrome {a.oaci}",
             "bbox": [round(lat0 - 0.02, 5), round(lon0 - 0.02, 5), round(lat0 + 0.02, 5), round(lon0 + 0.02, 5)],
             "niveau_detail": 3, "terrain": "aeroport", "densite_batiments": 0.1, "densite_vegetation": 0.3, "routes_principales": [], "phase": 1},
        ]}
        ecrire(os.path.join(dossier, "zones.json"), zones)
        pois = {"region": a.id, "pois": [
            {"id": f"aerodrome-{a.oaci.lower()}", "nom": f"{ad['nom'].replace('Airport', 'Aéroport')} ({a.oaci})", "type": "aeroport",
             "latitude": lat0, "longitude": lon0, "altitude": None, "description": f"Aérodrome de {a.nom}.", "importance": 5,
             "modele": None, "zone": f"{a.id}-aeroport", "interactif": True, "source": f"OurAirports {a.oaci}"},
            {"id": f"centre-{a.id}", "nom": f"{a.nom} centre", "type": "centre_ville", "latitude": vl, "longitude": vo, "altitude": None,
             "description": f"Centre de {a.nom}.", "importance": 4, "modele": None, "zone": f"{a.id}-ville", "interactif": True,
             "source": "osm:place"},
        ]}
        ecrire(os.path.join(dossier, "pois.json"), pois)
        ecrire(os.path.join(dossier, "zone_osm.json"), {"bbox": bbox})

    rep = Repere(json.load(open(os.path.join(dossier, "region.json"), encoding="utf-8")))
    if "osm" in et:
        bbox = json.load(open(os.path.join(dossier, "zone_osm.json"), encoding="utf-8"))["bbox"]
        brut = os.path.join(dossier, "cache", "osm_ville.json")
        os.makedirs(os.path.dirname(brut), exist_ok=True)
        if not os.path.exists(brut):
            print("téléchargement OSM de la ville (une requête)…", flush=True)
            q = requete(bbox).replace("way[\"aeroway\"", "way[\"amenity\"~\"^(marketplace|townhall)$\"]({:.6f},{:.6f},{:.6f},{:.6f});\n  way[\"aeroway\"".format(*bbox), 1)
            open(brut, "w", encoding="utf-8").write(telecharger(q))
        els = json.load(open(brut, encoding="utf-8"))["elements"]
        par_chunk = {}
        voulus = set(rep.chunks_de_bbox(bbox))
        for e in els:
            g = e.get("geometry") or [p for m in e.get("members", []) for p in (m.get("geometry") or [])]
            if not g:
                continue
            xs = [rep.local(p["lat"], p["lon"]) for p in g]
            touches = set()
            if e["type"] == "way" and g[0] != g[-1]:
                # Ligne (route, voie ferrée) : les carrés traversés.
                for (xa, ya), (xb, yb) in zip(xs, xs[1:]):
                    n = max(1, int(math.hypot(xb - xa, yb - ya) / (CHUNK / 8)))
                    for k in range(n + 1):
                        touches.add((math.floor((xa + (xb - xa) * k / n) / CHUNK), math.floor((ya + (yb - ya) * k / n) / CHUNK)))
            else:
                # Surface : tous les carrés de son emprise.
                ex0, ex1 = min(x for x, _ in xs), max(x for x, _ in xs)
                ny0, ny1 = min(y for _, y in xs), max(y for _, y in xs)
                touches = {(i, j) for i in range(math.floor(ex0 / CHUNK), math.floor(ex1 / CHUNK) + 1)
                           for j in range(math.floor(ny0 / CHUNK), math.floor(ny1 / CHUNK) + 1)}
            for c in touches & voulus:
                par_chunk.setdefault(c, []).append(e)
        osm_dir = os.path.join(dossier, "cache", "osm")
        os.makedirs(osm_dir, exist_ok=True)
        for (ccx, ccy), lst in par_chunk.items():
            json.dump({"elements": lst}, open(os.path.join(osm_dir, f"{ccx}_{ccy}.json"), "w", encoding="utf-8"))
        nb = sum(1 for e in els if e.get("tags", {}).get("building"))
        print(f"OSM : {len(els)} éléments ({nb} bâtiments) → {len(par_chunk)} carrés")
        # Lieux notables pour les POI.
        p = json.load(open(os.path.join(dossier, "pois.json"), encoding="utf-8"))
        vus = {q["id"] for q in p["pois"]}
        for e in els:
            t = e.get("tags", {})
            nom = t.get("name")
            if not nom or not e.get("geometry"):
                continue
            typ = {"townhall": "monument", "marketplace": "marche"}.get(t.get("amenity")) or ("stade" if t.get("leisure") == "stadium" else None)
            if not typ:
                continue
            g = e["geometry"]
            pid = f"{typ}-{a.id}-{e['id']}"
            if pid in vus:
                continue
            vus.add(pid)
            p["pois"].append({"id": pid, "nom": nom, "type": typ, "latitude": sum(q["lat"] for q in g) / len(g),
                              "longitude": sum(q["lon"] for q in g) / len(g), "altitude": None, "description": nom,
                              "importance": 3, "modele": None, "zone": f"{a.id}-ville", "interactif": True, "source": f"osm:way/{e['id']}"})
        ecrire(os.path.join(dossier, "pois.json"), p)
    if "eau" in et:
        outil("eau_region.py", dossier)
    if "mnt" in et:
        outil("mnt_region.py", dossier)
        # Niveau de l'eau : relief médian aux cellules d'eau (fleuves, lacs).
        r = json.load(open(os.path.join(dossier, "region.json"), encoding="utf-8"))
        g = r["eau"]
        eau = np.fromfile(os.path.join(dossier, "eau.bin"), np.uint8).reshape(g["ny"], g["nx"]).astype(float) * 8 - 500
        b = open(os.path.join(dossier, "mnt.bin"), "rb").read()
        mx, my, me0, mn0, mp = struct.unpack("<IIfff", b[4:24])
        h = np.frombuffer(b[24:], "<f4").reshape(my, mx)
        jj, ii = np.nonzero(eau < -60)
        if len(jj):
            e = g["est0"] + (ii + 0.5) * g["cellule"]
            n = g["nord0"] + (jj + 0.5) * g["cellule"]
            hi = np.clip(((e - me0) / mp).astype(int), 0, mx - 1)
            hj = np.clip(((n - mn0) / mp).astype(int), 0, my - 1)
            niveau = float(np.percentile(h[hj, hi], 30))
            r["niveau_eau_m"] = round(niveau, 1)
            ecrire(os.path.join(dossier, "region.json"), r)
            print(f"niveau de l'eau : {niveau:.0f} m ({len(jj)} cellules d'eau)")
    if "sol" in et:
        outil("sol_region.py", dossier, "--pas", "12")
    if "aero" in et:
        outil("aerodrome_osm.py", dossier)
        geo = json.load(open(os.path.join(dossier, "aerodrome.json"), encoding="utf-8"))
        longues = [p for p in geo["pistes"] if len(p["axe"]) >= 2 and math.dist(p["axe"][0], p["axe"][-1]) > 400]
        if not longues and ad["pistes"]:
            # Pas de piste dans OSM : celle d'OurAirports (bouts, sinon cap du nom).
            p = ad["pistes"][0]
            b1, b2 = p["bout1"], p["bout2"]
            if b1[0] is not None and b2[0] is not None:
                a1, a2 = rep.local(b1[0], b1[1]), rep.local(b2[0], b2[1])
            else:
                cap = math.radians(int(p["id"].split("/")[0][:2]) * 10)
                L = p["longueur_m"] / 2
                a1, a2 = (-L * math.sin(cap), -L * math.cos(cap)), (L * math.sin(cap), L * math.cos(cap))
            geo["pistes"].append({"ref": p["id"], "largeur": float(p["largeur_m"] or 30), "axe": [list(a1), list(a2)]})
            json.dump(geo, open(os.path.join(dossier, "aerodrome.json"), "w", encoding="utf-8"), ensure_ascii=False)
            print(f"piste OurAirports {p['id']} ajoutée (OSM n'en a pas)")
    if "routes" in et:
        outil("routes_region.py", dossier)
        outil("marches_region.py", dossier)
    lic = os.path.join(dossier, "LICENCE.md")
    if not os.path.exists(lic):
        src = open(os.path.join(REGIONS, "pointe-noire", "LICENCE.md"), encoding="utf-8").read()
        open(lic, "w", encoding="utf-8").write(src.replace("Pointe-Noire", a.nom).replace("FCPP", a.oaci))
    print(f"{a.nom} : prêt ({dossier})")


if __name__ == "__main__":
    main()
