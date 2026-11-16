"""Données aéronautiques et géographiques de l'Afrique centrale pour les cartes du jeu.

    python tools/afrique_centrale.py

Entrées (téléchargées dans assets/regions/afrique-centrale/cache/, non versionné) :
- OurAirports (domaine public, Unlicense) : airports.csv, runways.csv,
  airport-frequencies.csv, navaids.csv — https://davidmegginson.github.io/ourairports-data/
- Natural Earth 1:10 m (domaine public) : ne_10m_admin_0_countries, ne_10m_coastline,
  ne_10m_rivers_lake_centerlines, ne_10m_lakes — https://www.naturalearthdata.com/

Sorties (versionnées, petites) dans assets/regions/afrique-centrale/ :
- aerodromes.json : aérodromes des pays de la CEEAC (position, altitude, pistes, fréquences)
  et balises radio (VOR, NDB, DME) ;
- geo.json : frontières, côtes, fleuves et lacs simplifiés (lon, lat).
"""

import csv
import io
import json
import os
import struct
import zipfile

ICI = os.path.dirname(os.path.abspath(__file__))
DOSSIER = os.path.normpath(os.path.join(ICI, "..", "assets", "regions", "afrique-centrale"))
CACHE = os.path.join(DOSSIER, "cache")

# Pays de la Communauté économique des États de l'Afrique centrale (CEEAC).
PAYS = {
    "CG": "Congo",
    "CD": "R. D. Congo",
    "GA": "Gabon",
    "CM": "Cameroun",
    "CF": "Centrafrique",
    "TD": "Tchad",
    "GQ": "Guinée équatoriale",
    "ST": "São Tomé-et-Principe",
    "AO": "Angola",
    "RW": "Rwanda",
    "BI": "Burundi",
}
# Emprise (lon min, lat min, lon max, lat max) avec une marge.
BBOX = (4.5, -19.0, 33.0, 24.5)
TYPES = {"large_airport": 3, "medium_airport": 2, "small_airport": 1}


def lire_csv(nom):
    with open(os.path.join(CACHE, nom), encoding="utf-8") as f:
        return list(csv.DictReader(f))


def nombre(x, defaut=None):
    try:
        return float(x)
    except (TypeError, ValueError):
        return defaut


# ---------------------------------------------------------------------------
# Lecture minimale des shapefiles (polylignes et polygones) et de leur .dbf.
# ---------------------------------------------------------------------------
def lire_shapefile(zip_nom):
    z = zipfile.ZipFile(os.path.join(CACHE, zip_nom))
    shp = next(n for n in z.namelist() if n.endswith(".shp"))
    dbf = shp[:-4] + ".dbf"
    b = z.read(shp)
    formes = []
    o = 100
    while o + 8 <= len(b):
        _, longueur = struct.unpack(">ii", b[o:o + 8])
        contenu = b[o + 8:o + 8 + longueur * 2]
        o += 8 + longueur * 2
        typ = struct.unpack("<i", contenu[:4])[0]
        if typ not in (3, 5):  # polyligne, polygone
            formes.append([])
            continue
        nparts, npts = struct.unpack("<ii", contenu[36:44])
        parts = list(struct.unpack(f"<{nparts}i", contenu[44:44 + 4 * nparts]))
        base = 44 + 4 * nparts
        pts = [struct.unpack("<dd", contenu[base + 16 * i:base + 16 * i + 16]) for i in range(npts)]
        parts.append(npts)
        formes.append([pts[parts[i]:parts[i + 1]] for i in range(nparts)])
    return formes, lire_dbf(z.read(dbf))


def lire_dbf(b):
    nrec, lhead, lrec = struct.unpack("<IHH", b[4:12])
    champs = []
    o = 32
    while b[o] != 0x0D:
        nom = b[o:o + 11].split(b"\0")[0].decode("latin-1")
        champs.append((nom, b[o + 16]))
        o += 32
    lignes = []
    for i in range(nrec):
        r = b[lhead + i * lrec + 1:lhead + (i + 1) * lrec]
        d, p = {}, 0
        for nom, lg in champs:
            d[nom] = r[p:p + lg].decode("utf-8", "replace").replace(chr(0), "").strip()
            p += lg
        lignes.append(d)
    return lignes


def dans_bbox(p, marge=0.0):
    return BBOX[0] - marge <= p[0] <= BBOX[2] + marge and BBOX[1] - marge <= p[1] <= BBOX[3] + marge


def simplifier(pts, tol):
    """Douglas-Peucker (degrés)."""
    if len(pts) < 3:
        return pts
    garde = [False] * len(pts)
    garde[0] = garde[-1] = True
    pile = [(0, len(pts) - 1)]
    while pile:
        a, b = pile.pop()
        (x1, y1), (x2, y2) = pts[a], pts[b]
        dx, dy = x2 - x1, y2 - y1
        l2 = dx * dx + dy * dy or 1e-18
        imax, dmax = -1, tol
        for i in range(a + 1, b):
            x, y = pts[i]
            t = max(0.0, min(1.0, ((x - x1) * dx + (y - y1) * dy) / l2))
            d = ((x - x1 - t * dx) ** 2 + (y - y1 - t * dy) ** 2) ** 0.5
            if d > dmax:
                imax, dmax = i, d
        if imax >= 0:
            garde[imax] = True
            pile += [(a, imax), (imax, b)]
    return [p for p, g in zip(pts, garde) if g]


def morceaux_dans_bbox(pts):
    """Découpe une ligne en morceaux qui restent dans l'emprise."""
    out, cur = [], []
    for p in pts:
        if dans_bbox(p, 0.5):
            cur.append(p)
        elif cur:
            out.append(cur)
            cur = []
    if cur:
        out.append(cur)
    return [c for c in out if len(c) > 1]


def arrondir(lignes):
    return [[[round(x, 3), round(y, 3)] for x, y in l] for l in lignes]


# ---------------------------------------------------------------------------
def aerodromes():
    pistes, freqs = {}, {}
    for r in lire_csv("runways.csv"):
        pistes.setdefault(r["airport_ident"], []).append(r)
    for r in lire_csv("airport-frequencies.csv"):
        freqs.setdefault(r["airport_ident"], []).append(r)
    sortie = []
    for a in lire_csv("airports.csv"):
        if a["iso_country"] not in PAYS or a["type"] not in TYPES:
            continue
        lat, lon = nombre(a["latitude_deg"]), nombre(a["longitude_deg"])
        if lat is None or lon is None:
            continue
        ps = []
        for p in pistes.get(a["ident"], []):
            if p["closed"] == "1":
                continue
            ps.append({
                "id": f"{p['le_ident']}/{p['he_ident']}".strip("/"),
                "longueur_m": round((nombre(p["length_ft"], 0) or 0) * 0.3048),
                "largeur_m": round((nombre(p["width_ft"], 0) or 0) * 0.3048),
                "revetement": p["surface"],
                "eclairee": p["lighted"] == "1",
                "bout1": [nombre(p["le_latitude_deg"]), nombre(p["le_longitude_deg"]), nombre(p["le_heading_degT"])],
                "bout2": [nombre(p["he_latitude_deg"]), nombre(p["he_longitude_deg"]), nombre(p["he_heading_degT"])],
            })
        fs = [{"type": f["type"], "nom": f["description"], "mhz": nombre(f["frequency_mhz"])} for f in freqs.get(a["ident"], [])]
        sortie.append({
            "ident": a["ident"],
            "iata": a["iata_code"],
            "nom": a["name"],
            "ville": a["municipality"],
            "pays": a["iso_country"],
            "lat": round(lat, 5),
            "lon": round(lon, 5),
            "altitude_ft": nombre(a["elevation_ft"]),
            "categorie": TYPES[a["type"]],
            "regulier": a["scheduled_service"] == "yes",
            "pistes": ps,
            "frequences": fs,
        })
    sortie.sort(key=lambda a: (a["pays"], -a["categorie"], a["nom"]))
    balises = []
    for n in lire_csv("navaids.csv"):
        lat, lon = nombre(n["latitude_deg"]), nombre(n["longitude_deg"])
        if n["iso_country"] not in PAYS or lat is None:
            continue
        balises.append({
            "ident": n["ident"],
            "nom": n["name"],
            "type": n["type"],
            "frequence_khz": nombre(n["frequency_khz"]),
            "lat": round(lat, 5),
            "lon": round(lon, 5),
            "aerodrome": n["associated_airport"],
        })
    return sortie, balises


def geographie():
    geo = {"pays": [], "cotes": [], "fleuves": [], "lacs": []}
    formes, attrs = lire_shapefile("ne_10m_admin_0_countries.zip")
    for f, a in zip(formes, attrs):
        iso = a.get("ISO_A2_EH") or a.get("ISO_A2")
        # Frontière du fleuve à Brazzaville / Kinshasa : tracé plus fin (~200 m).
        tol = 0.002 if iso in ("CG", "CD") else 0.01
        anneaux = [simplifier(r, tol) for r in f if any(dans_bbox(p, 3.0) for p in r)]
        if anneaux:
            geo["pays"].append({"iso": iso, "nom": PAYS.get(iso, a.get("NAME_FR") or a.get("NAME")), "anneaux": arrondir(anneaux)})
    formes, _ = lire_shapefile("ne_10m_coastline.zip")
    for f in formes:
        for l in f:
            for m in morceaux_dans_bbox(l):
                geo["cotes"].append(simplifier(m, 0.01))
    formes, attrs = lire_shapefile("ne_10m_rivers_lake_centerlines.zip")
    for f, a in zip(formes, attrs):
        rang = int(nombre(a.get("scalerank"), 10) or 10)
        if rang > 8:
            continue
        for l in f:
            for m in morceaux_dans_bbox(l):
                geo["fleuves"].append({"nom": a.get("name_fr") or a.get("name"), "rang": rang, "ligne": arrondir([simplifier(m, 0.01)])[0]})
    formes, attrs = lire_shapefile("ne_10m_lakes.zip")
    for f, a in zip(formes, attrs):
        anneaux = [simplifier(r, 0.01) for r in f if any(dans_bbox(p) for p in r)]
        if anneaux:
            geo["lacs"].append({"nom": a.get("name_fr") or a.get("name"), "anneaux": arrondir(anneaux)})
    geo["cotes"] = arrondir(geo["cotes"])
    return geo


if __name__ == "__main__":
    ads, balises = aerodromes()
    with open(os.path.join(DOSSIER, "aerodromes.json"), "w", encoding="utf-8") as f:
        json.dump({"source": "OurAirports (domaine public)", "aerodromes": ads, "balises": balises}, f, ensure_ascii=False, separators=(",", ":"))
    geo = geographie()
    with open(os.path.join(DOSSIER, "geo.json"), "w", encoding="utf-8") as f:
        json.dump({"source": "Natural Earth 1:10 m (domaine public)", **geo}, f, ensure_ascii=False, separators=(",", ":"))
    par_pays = {}
    for a in ads:
        par_pays[a["pays"]] = par_pays.get(a["pays"], 0) + 1
    print("aérodromes :", len(ads), par_pays)
    print("balises :", len(balises))
    print("géo :", {k: len(v) for k, v in geo.items()})
    for n in ("aerodromes.json", "geo.json"):
        print(n, os.path.getsize(os.path.join(DOSSIER, n)) // 1024, "Ko")
