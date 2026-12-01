"""Blender : données OpenStreetMap d'un chunk → 3 fichiers GLB (LOD 0, 1, 2).

À lancer avec Blender (testé avec Blender 5.2), en mode sans fenêtre :

    blender -b --python tools/blender/osm_vers_glb.py -- \
        --region assets/regions/brazzaville --tous

    blender -b --python tools/blender/osm_vers_glb.py -- \
        --region assets/regions/brazzaville --chunk 0 -1

Entrées (hors ligne, voir tools/osm_telecharger.py et `sim-bevy --exporter-relief`) :
    <region>/region.json                 origine, taille des chunks
    <region>/cache/osm/<cx>_<cy>.json    extrait OSM (ODbL) du chunk
    <region>/cache/relief.bin            relief du jeu (sinon sol plat à l'altitude d'origine)

Sorties : <region>/chunks/<cx>_<cy>/lod0.glb, lod1.glb, lod2.glb

Contenu généré :
    - bâtiments simplifiés (empreintes OSM extrudées ; hauteur = height,
      building:levels × 3,2 m, ou estimation) ; les petites maisons ont un toit
      à deux pentes en tôle. Palette des toits calibrée À L'ŒIL sur la vue
      satellite de Brazzaville (tôle rouillée dominante, tôle galvanisée, rouge,
      bleu…), tirée au hasard par bâtiment : AUCUNE couleur n'est relevée
      bâtiment par bâtiment sur une image (Google ou autre) ;
    - routes (rubans posés sur le relief, largeur selon la classe, ponts en
      pente douce entre leurs extrémités) et voies ferrées ;
    - zones urbaines, industrielles et végétalisées : par défaut, plus de sol
      coloré (le jeu pose l'image Sentinel-2 sous la ville) ; `--sols` les remet ;
    - arbres simplifiés dans les zones boisées (LOD 0 seulement).
LOD agressif : LOD 1 = boîtes des bâtiments ≥ 80 m², routes jusqu'aux
tertiaires ; LOD 2 = boîtes ≥ 400 m², grands axes, zones en grosses mailles.

Repère : Blender X = Est, Y = Nord, Z = altitude, relatif au coin Sud-Ouest du
chunk ; l'export glTF (Y en haut) donne x = Est, y = haut, z = −Nord, soit
exactement le repère du jeu. Le jeu place le chunk en (cx·T, 0, −cy·T).

Données © contributeurs OpenStreetMap, ODbL 1.0. Bâtiments manquants dans OSM :
Google Open Buildings v3 (contours vectoriels seulement, ODbL 1.0 / CC BY 4.0),
lus dans <region>/cache/open_buildings/<cx>_<cy>.json (tools/open_buildings.py) ;
`--sans-open-buildings` les ignore. Aucune image ni tuile Google.
"""

import json
import math
import os
import struct
import sys

import bpy

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from degager_rues import degager  # noqa: E402

M_LAT = 110_574.0
M_LON_EQ = 111_320.0

# Classes de routes : largeur (m), LOD maximal où elles apparaissent
# (= tools/routes_region.py LARGEURS, qui donne aussi l'emprise entre parcelles).
ROUTES = {
    "motorway": (16.0, 2), "trunk": (16.0, 2), "primary": (14.0, 2), "secondary": (11.0, 2),
    "tertiary": (8.0, 1), "unclassified": (6.5, 0), "residential": (6.0, 0),
    "living_street": (5.0, 0), "service": (4.0, 0),
}
NON_REVETU = {"unpaved", "ground", "dirt", "sand", "gravel", "earth", "compacted", "mud", "grass"}

# Toits en tôle des maisons (poids ≈ part observée sur la vue satellite).
TOITS_TOLE = [("toit_rouille", 35), ("toit_brun", 15), ("toit_tole", 18), ("toit_clair", 9),
              ("toit_rouge", 9), ("toit_bleu", 8), ("toit_vert", 6)]
# Toits plats (immeubles, bâtiments d'activité).
TOITS_PLATS = [("dalle_grise", 45), ("dalle_claire", 35), ("dalle_beige", 20)]
# Routes sans revêtement indiqué : les grands axes sont goudronnés, les rues
# de quartier presque toutes en terre (vu du ciel).
GOUDRONNEES = {"motorway", "trunk", "primary", "secondary", "tertiary"}
REVETU = {"asphalt", "paved", "concrete", "paving_stones", "sett", "concrete:plates"}

# Rues au niveau du sol (vue « piéton ») : la chaussée passe AU-DESSUS du sol
# photo HD drapé par le jeu (+0,7 m au-dessus du relief, cf. hd.rs) ; mêmes
# constantes que `crates/sim-bevy/src/rues.rs`.
CHAUSSEE_DESSUS = 0.95
# Hauteur du sol photo au-dessus du relief : en ville, et sur l'aérodrome (hd.rs).
DESSUS_PHOTO_VILLE = 0.7
DESSUS_PHOTO_AERODROME = 0.14
TROTTOIR_HAUT = 0.15
# Largeur des trottoirs (m) selon la classe (rues revêtues seulement).
TROTTOIRS = {"motorway": 0.0, "trunk": 3.0, "primary": 3.0, "secondary": 2.5, "tertiary": 2.2,
             "unclassified": 1.8, "residential": 1.8}
# Rang de superposition aux carrefours (le grand axe passe dessus).
RANG = {"motorway": 4, "trunk": 4, "primary": 3, "secondary": 2, "tertiary": 1}
# Longueur (m) couverte par une répétition des textures de chaussée.
PAS_TEXTURE = 10.0


def tirage(table, x):
    """Choix pondéré stable dans une table [(nom, poids)] pour x ∈ [0, 1)."""
    tot = sum(w for _, w in table)
    acc = 0.0
    for nom, w in table:
        acc += w / tot
        if x < acc:
            return nom
    return table[-1][0]


# Catégories de sol : (matériau, décalage au-dessus du relief).
SOLS = {
    "industrial": "sol_industriel", "commercial": "sol_industriel", "retail": "sol_industriel",
    "railway": "sol_industriel", "port": "sol_industriel",
    "residential": "sol_urbain",
    "forest": "vegetation", "wood": "vegetation", "scrub": "vegetation", "park": "vegetation",
    "grass": "herbe", "meadow": "herbe", "grassland": "herbe", "golf_course": "herbe", "cemetery": "herbe",
    "farmland": "cultures", "beach": "sable", "sand": "sable",
    "pitch": "terrain_sport", "stadium": "terrain_sport",
}
BOISE = {"forest", "wood", "scrub", "park"}
MAILLE_SOL = {0: 40.0, 1: 120.0, 2: 300.0}

COULEURS = {
    "mur_0": ((0.86, 0.83, 0.76), 0.8), "mur_1": ((0.80, 0.74, 0.62), 0.8), "mur_2": ((0.74, 0.78, 0.80), 0.8),
    "mur_3": ((0.70, 0.66, 0.60), 0.8),
    "toit_0": ((0.52, 0.30, 0.20), 0.6), "toit_1": ((0.45, 0.45, 0.46), 0.5), "toit_2": ((0.60, 0.40, 0.28), 0.6),
    "asphalte": ((0.24, 0.24, 0.25), 0.9), "laterite": ((0.55, 0.36, 0.24), 1.0), "rail": ((0.30, 0.26, 0.22), 0.8),
    "terre": ((0.66, 0.55, 0.43), 1.0), "mur_4": ((0.80, 0.62, 0.42), 0.85),
    "toit_rouille": ((0.24, 0.12, 0.09), 0.55), "toit_brun": ((0.35, 0.20, 0.14), 0.6),
    "toit_tole": ((0.46, 0.47, 0.47), 0.45), "toit_clair": ((0.68, 0.68, 0.66), 0.5),
    "toit_rouge": ((0.48, 0.12, 0.09), 0.55), "toit_bleu": ((0.15, 0.26, 0.46), 0.5),
    "toit_vert": ((0.17, 0.31, 0.23), 0.55),
    "dalle_grise": ((0.55, 0.54, 0.52), 0.9), "dalle_claire": ((0.72, 0.70, 0.66), 0.9),
    "dalle_beige": ((0.64, 0.56, 0.45), 0.9),
    "sol_industriel": ((0.47, 0.45, 0.42), 0.95), "sol_urbain": ((0.58, 0.47, 0.37), 1.0),
    "vegetation": ((0.20, 0.33, 0.14), 1.0), "herbe": ((0.38, 0.50, 0.24), 1.0), "cultures": ((0.48, 0.50, 0.28), 1.0),
    "sable": ((0.86, 0.80, 0.62), 1.0), "terrain_sport": ((0.30, 0.55, 0.25), 1.0),
    "feuillage": ((0.16, 0.30, 0.10), 1.0), "tronc": ((0.30, 0.22, 0.15), 1.0),
    "chaussee_axe": ((0.26, 0.26, 0.27), 0.85), "chaussee_nue": ((0.26, 0.26, 0.27), 0.85), "chaussee_rue": ((0.33, 0.32, 0.31), 0.9),
    "piste": ((0.62, 0.40, 0.27), 1.0), "trottoir": ((0.62, 0.61, 0.58), 0.9),
    "bordure": ((0.70, 0.70, 0.68), 0.85),
}


# ---------------------------------------------------------------------------
# Repère, relief
# ---------------------------------------------------------------------------
class Repere:
    def __init__(self, region):
        o = region["origine"]
        self.lat0, self.lon0, self.alt0 = o["latitude"], o["longitude"], o["altitude"]
        self.m_lon = M_LON_EQ * math.cos(math.radians(self.lat0))
        self.taille = region["taille_chunk_m"]

    def local(self, lat, lon):
        return (lon - self.lon0) * self.m_lon, (lat - self.lat0) * M_LAT


class Relief:
    def __init__(self, path, alt0):
        self.alt0 = alt0
        self.data = None
        if os.path.exists(path):
            raw = open(path, "rb").read()
            assert raw[:4] == b"RELF", "relief.bin invalide"
            self.nx, self.ny = struct.unpack_from("<II", raw, 4)
            self.e0, self.n0, self.pas = struct.unpack_from("<fff", raw, 12)
            self.data = memoryview(raw)[24:].cast("f")
        else:
            print(f"(pas de relief : sol plat à {alt0} m)")

    def h(self, e, n):
        if self.data is None:
            return self.alt0
        x = min(max((e - self.e0) / self.pas, 0.0), self.nx - 1.001)
        y = min(max((n - self.n0) / self.pas, 0.0), self.ny - 1.001)
        i, j = int(x), int(y)
        fx, fy = x - i, y - j
        d, w = self.data, self.nx
        a = d[j * w + i] + (d[j * w + i + 1] - d[j * w + i]) * fx
        b = d[(j + 1) * w + i] + (d[(j + 1) * w + i + 1] - d[(j + 1) * w + i]) * fx
        return a + (b - a) * fy


# Emprise de l'aérodrome de la région (fixée par `main`, voir `emprise_aerodrome`) :
# (cap °, centre nord, centre est, demi-longueur, latéral min, latéral max).
# Par défaut, Maya-Maya (FCBB).
EMPRISE = (50.07, 275.5, -0.8, 1800.0, -360.0, 740.0)


def emprise_aerodrome(region_dir, region):
    """Brazzaville : emprise dessinée à la main autour de FCBB (aéroclub au nord-ouest).
    Ailleurs : piste de la région (region.json `piste`, sinon la plus longue piste
    valide d'aerodrome.json, comme `region.rs`) + 200 m de part et d'autre."""
    if region.get("id") == "brazzaville":
        return EMPRISE
    p = region.get("piste")
    if p:
        return (p["cap_deg"], p["centre_n"], p["centre_e"], p["longueur"] / 2 + 200.0, -200.0, 200.0)
    chemin = os.path.join(region_dir, "aerodrome.json")
    pistes = json.load(open(chemin, encoding="utf-8")).get("pistes", []) if os.path.exists(chemin) else []
    meilleure = None
    for pi in pistes:
        axe = pi.get("axe", [])
        if len(axe) < 2:
            continue
        (e0, n0), (e1, n1) = axe[0], axe[-1]
        L = math.hypot(e1 - e0, n1 - n0)
        if L >= 100.0 and (meilleure is None or L > meilleure[3]):
            cap = math.degrees(math.atan2(e1 - e0, n1 - n0)) % 180.0
            meilleure = (cap, (n0 + n1) / 2, (e0 + e1) / 2, L)
    if meilleure:
        cap, cn, ce, L = meilleure
        return (cap, cn, ce, L / 2 + 200.0, -200.0, 200.0)
    return (0.0, 0.0, 0.0, 1200.0, -200.0, 200.0)  # piste par défaut du jeu (2 000 m au nord)


def aeroport_fcbb(e, n):
    """Emprise de l'aérodrome dessiné par le jeu : on n'y met rien d'OSM.
    (Nom historique : vaut pour la piste de la région active, `EMPRISE`.)"""
    cap, cn, ce, demi, lat0, lat1 = EMPRISE
    s, c = math.sin(math.radians(cap)), math.cos(math.radians(cap))
    n, e = n - cn, e - ce
    along, lat = n * c + e * s, -n * s + e * c
    return abs(along) < demi and lat0 < lat < lat1


def acces_aeroclub(e, n):
    """Rue de ceinture derrière l'aéroclub (aeroclub.rs, `zone_acces`) : ses
    rues OSM sont gardées malgré l'emprise de l'aérodrome (accès au parking)."""
    s, c = math.sin(math.radians(50.07)), math.cos(math.radians(50.07))
    n, e = n - 275.5, e + 0.8
    along, lat = n * c + e * s, -n * s + e * c
    return EMPRISE[0] == 50.07 and -640 < along < -200 and 722 < lat < 780


def hors_routes(e, n):
    """Pas de route OSM ici (aérodrome, sauf l'accès à l'aéroclub)."""
    return aeroport_fcbb(e, n) and not acces_aeroclub(e, n)


def h32(*vals):
    """Hachage stable (variations de couleur/hauteur reproductibles)."""
    x = 2166136261
    for v in vals:
        x = ((x ^ (int(v) & 0xFFFFFFFF)) * 16777619) & 0xFFFFFFFF
    return x / 0xFFFFFFFF


# ---------------------------------------------------------------------------
# Construction de maillages
# ---------------------------------------------------------------------------
class Maillage:
    def __init__(self):
        self.verts, self.faces, self.mats, self.noms = [], [], [], []
        self.uvf = {}  # n° de face → UV fins imposés (un par sommet)

    def mat(self, nom):
        if nom not in self.noms:
            self.noms.append(nom)
        return self.noms.index(nom)

    def face(self, pts, nom, uvf=None):
        if uvf is not None:
            self.uvf[len(self.faces)] = uvf
        i0 = len(self.verts)
        self.verts.extend(pts)
        self.faces.append(list(range(i0, i0 + len(pts))))
        self.mats.append(self.mat(nom))

    def objet(self, nom):
        if not self.faces:
            return None
        me = bpy.data.meshes.new(nom)
        me.from_pydata(self.verts, [], self.faces)
        # UV planes dans le repère du chunk (u = x/T, v = y/T) : le jeu peut
        # draper l'imagerie HD du chunk sur les toits (même cadrage que le sol).
        uvl = me.uv_layers.new(name="UVMap")
        nl = len(me.loops)
        vi = [0] * nl
        me.loops.foreach_get("vertex_index", vi)
        T, M = TAILLE_CHUNK, MARGE_HD
        uv = []
        for i in vi:
            x, y, _ = self.verts[i]
            uv += [(x + M) / (T + 2 * M), (y + M) / (T + 2 * M)]
        uvl.data.foreach_set("uv", uv)
        # Second jeu d'UV (TEXCOORD_1) pour les toits rattachés à une
        # sous-tuile fine (matériau « toit_xxx@i_j ») : cadrage de la sous-tuile
        # de 1 km (+ marge), pour l'image fine chargée près de l'avion.
        uv1 = list(uv)
        sous = [None] * len(self.noms)
        for k, n in enumerate(self.noms):
            if "@" in n:
                i, j = n.split("@")[1].split("_")
                sous[k] = (int(i), int(j))
        c, Mf = T / SOUS_TUILES, MARGE_FIN
        debut = 0
        for f, mi in zip(self.faces, self.mats):
            if sous[mi] is not None:
                i, j = sous[mi]
                for li in range(debut, debut + len(f)):
                    x, y, _ = self.verts[vi[li]]
                    uv1[2 * li] = (x - i * c + Mf) / (c + 2 * Mf)
                    uv1[2 * li + 1] = (y - j * c + Mf) / (c + 2 * Mf)
            debut += len(f)
        # Murs (« mur_… », « facade_… ») : UV de façade dans ce même 2e jeu —
        # u = distance le long du mur / 3 m (travée), v = hauteur / 3,2 m (étage).
        est_mur = [n.startswith(("mur_", "facade_")) for n in self.noms]
        debut = 0
        for f, mi in zip(self.faces, self.mats):
            if est_mur[mi]:
                p0 = self.verts[f[0]]
                zmin = min(self.verts[v][2] for v in f)
                d = [(self.verts[v][0] - p0[0], self.verts[v][1] - p0[1]) for v in f]
                # Direction du mur : premier sommet éloigné du premier.
                ax = max(d, key=lambda q: q[0] * q[0] + q[1] * q[1])
                la = math.hypot(*ax) or 1.0
                for k, li in enumerate(range(debut, debut + len(f))):
                    v = self.verts[vi[li]]
                    s = ((v[0] - p0[0]) * ax[0] + (v[1] - p0[1]) * ax[1]) / la
                    uv1[2 * li] = s / 3.0
                    uv1[2 * li + 1] = (v[2] - zmin) / 3.2
            debut += len(f)
        # Chaussées et trottoirs : UV le long de la voie (posés par `face`).
        if self.uvf:
            debut = 0
            for fi, f in enumerate(self.faces):
                q = self.uvf.get(fi)
                if q:
                    for k, li in enumerate(range(debut, debut + len(f))):
                        uv1[2 * li], uv1[2 * li + 1] = q[k]
                debut += len(f)
        me.uv_layers.new(name="UVFin").data.foreach_set("uv", uv1)
        for n in self.noms:
            me.materials.append(materiau(n))
        me.polygons.foreach_set("material_index", self.mats)
        me.validate()
        me.update()
        ob = bpy.data.objects.new(nom, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


_MATS = {}


def materiau(nom):
    if nom in _MATS:
        return _MATS[nom]
    base = nom.split("@")[0].replace("facade_", "mur_")
    (r, g, b), rough = COULEURS[base]
    m = bpy.data.materials.new(nom)
    try:
        m.use_nodes = True
    except Exception:
        pass
    bsdf = m.node_tree.nodes.get("Principled BSDF") if m.node_tree else None
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (r, g, b, 1.0)
        bsdf.inputs["Roughness"].default_value = rough
    m.diffuse_color = (r, g, b, 1.0)
    _MATS[nom] = m
    return m


def aire(pts):
    return 0.5 * sum(pts[i][0] * pts[(i + 1) % len(pts)][1] - pts[(i + 1) % len(pts)][0] * pts[i][1] for i in range(len(pts)))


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


def boite_orientee(pts):
    """Rectangle englobant aligné sur l'arête la plus longue (simplification LOD)."""
    best = max(range(len(pts)), key=lambda i: math.dist(pts[i], pts[(i + 1) % len(pts)]))
    (x0, y0), (x1, y1) = pts[best], pts[(best + 1) % len(pts)]
    L = math.dist((x0, y0), (x1, y1)) or 1.0
    ux, uy = (x1 - x0) / L, (y1 - y0) / L
    vx, vy = -uy, ux
    us = [(p[0] - x0) * ux + (p[1] - y0) * uy for p in pts]
    vs = [(p[0] - x0) * vx + (p[1] - y0) * vy for p in pts]
    a0, a1, b0, b1 = min(us), max(us), min(vs), max(vs)
    return [(x0 + ux * a + vx * b, y0 + uy * a + vy * b) for a, b in ((a0, b0), (a1, b0), (a1, b1), (a0, b1))]


# ---------------------------------------------------------------------------
# Lecture OSM
# ---------------------------------------------------------------------------
def anneaux(e):
    """Anneau extérieur principal d'un élément (way fermé ou relation)."""
    if e["type"] == "way":
        g = e.get("geometry")
        return [g] if g else []
    out = [m["geometry"] for m in e.get("members", []) if m.get("role") == "outer" and m.get("geometry")]
    return [g for g in out if len(g) >= 4 and g[0] == g[-1]]


def hauteur_batiment(t, oid, a=None):
    if t.get("source") == OPEN_BUILDINGS and a is not None:
        # Détection satellite sans étage connu : au Congo, presque tout est de
        # plain-pied ; les grandes emprises sont des entrepôts ou petits immeubles.
        if a < 150.0:
            return 3.2 + 1.3 * h32(oid, 7)
        if a < 400.0:
            return 3.5 + 3.0 * h32(oid, 7)
        return 5.0 + 6.0 * h32(oid, 7)
    try:
        return max(2.5, float(str(t["height"]).replace("m", "").strip()))
    except (KeyError, ValueError):
        pass
    try:
        return max(1.0, float(t["building:levels"])) * 3.2
    except (KeyError, ValueError):
        pass
    if "hauteur_25d" in t:
        # Google Open Buildings 2.5D (tools/hauteurs_25d.py) : le modèle compte
        # le toit et surestime les maisons basses ; on en tire un nombre d'étages.
        niveaux = max(1, round((float(t["hauteur_25d"]) - 2.5) / 3.2))
        if niveaux == 1:
            return 3.2 + 1.2 * h32(oid, 7)
        return niveaux * 3.1 + 0.4 + 0.6 * h32(oid, 7)
    kind = t.get("building", "yes")
    if kind in ("apartments", "commercial", "office", "hotel", "hospital", "university"):
        return 9.0 + 14.0 * h32(oid, 7)
    if kind in ("industrial", "warehouse", "hangar"):
        return 7.0 + 5.0 * h32(oid, 7)
    return 3.5 + 3.5 * h32(oid, 7)


# ---------------------------------------------------------------------------
# Génération d'un chunk
# ---------------------------------------------------------------------------
SOLS_ACTIFS = False
TAILLE_CHUNK = 3000.0
# Marge (m) de l'image HD autour du chunk (= tools/maxar_hd.py, hd.rs).
MARGE_HD = 96.0
# Sous-tuiles fines (3 × 3 par chunk) et leur marge (= tools/maxar_hd.py, hd.rs).
SOUS_TUILES = 3
MARGE_FIN = 30.0


EXCLUSION_TYPE = {"stade": 130.0, "edifice_religieux": 50.0, "tour": 25.0, "monument": 35.0, "musee": 30.0, "gare": 40.0}


def monuments(region_dir, rep):
    """Bâtiments OSM à retirer : ceux cités en source d'un POI à modèle, et ceux
    dont le centre tombe près d'un monument modélisé à part."""
    path = os.path.join(region_dir, "pois.json")
    if not os.path.exists(path):
        return set(), []
    ids, zones = set(), []
    PONTS.clear()
    VIADUCS.clear()
    for p in json.load(open(path, encoding="utf-8"))["pois"]:
        if not p.get("modele"):
            continue
        e, n = rep.local(p["latitude"], p["longitude"])
        r = p.get("exclusion_m") or EXCLUSION_TYPE.get(p["type"], 30.0)
        if p["type"] == "pont":  # le modèle remplace la chaussée du pont, pas les maisons
            PONTS.append((e, n, r))
            continue
        if p.get("viaducs_m"):  # viaducs routiers modélisés avec le monument (rampe des départs…)
            VIADUCS.append((e, n, float(p["viaducs_m"])))
        src = p.get("source") or ""
        if src.startswith("osm:way/"):
            ids.add(int(src.split("/")[1]))
        zones.append((e, n, r))
    return ids, zones


PONTS = []
# Zones (est, nord, rayon) où les chaussées en viaduc OSM sont dessinées par un monument.
VIADUCS = []
DEGAGEES = {}


EXCLUS_IDS, EXCLUS_ZONES = set(), []


def generer(osm, rep, relief, cx, cy, lod):
    T = rep.taille
    ox, oy = cx * T, cy * T
    bat, routes, sols, arbres = Maillage(), Maillage(), Maillage(), Maillage()
    n_bat = n_route = 0

    def loc(p):
        e, n = rep.local(p["lat"], p["lon"])
        return e - ox, n - oy

    def H(x, y):
        return relief.h(x + ox, y + oy)

    cellules = {}  # (i, j) → Maillage des maisons-boîtes de la cellule
    # Maisons qui débordaient sur une chaussée : reculées, rabotées ou retirées
    # (tools/degager_rues.py), une fois par chunk.
    if (cx, cy) not in DEGAGEES:
        DEGAGEES.clear()
        DEGAGEES[(cx, cy)] = degager(osm["elements"], loc)
    degagees = DEGAGEES[(cx, cy)]
    index_routes = IndexRoutes()
    for el in osm["elements"]:
        t = el.get("tags", {})
        cls = t.get("highway", "").replace("_link", "")
        if cls in ROUTES and el["type"] == "way" and el.get("geometry"):
            larg = ROUTES[cls][0] * (0.7 if t.get("highway", "").endswith("_link") else 1.0)
            index_routes.ajouter(el["id"], densifier([loc(p) for p in el["geometry"]]), larg / 2, cls == "service",
                                 RANG.get(cls, 0), type_chaussee(t, cls, False)[1])
    carrefours = Carrefours(osm["elements"], loc)

    for el in osm["elements"]:
        t = el.get("tags", {})
        oid = el["id"]

        # --- Bâtiments ---
        if "building" in t:
            for g in anneaux(el)[:1]:
                pts = [loc(p) for p in g]
                if len(pts) > 1 and pts[0] == pts[-1]:
                    pts = pts[:-1]
                if len(pts) < 3:
                    continue
                if oid in degagees:
                    if degagees[oid] is None:
                        continue  # la rue OSM passe au travers : retirée
                    pts = list(degagees[oid])
                cxm = sum(p[0] for p in pts) / len(pts)
                cym = sum(p[1] for p in pts) / len(pts)
                if not (0 <= cxm < T and 0 <= cym < T) or aeroport_fcbb(cxm + ox, cym + oy):
                    continue  # chaque bâtiment appartient au chunk de son centre
                if oid in EXCLUS_IDS or any(math.hypot(cxm + ox - e, cym + oy - n) < r for e, n, r in EXCLUS_ZONES):
                    continue  # remplacé par un monument modélisé à part
                a = aire(pts)
                if a < 0:
                    pts.reverse()
                    a = -a
                if (lod == 1 and a < 80) or (lod == 2 and a < 400):
                    continue
                h = hauteur_batiment(t, oid, a)
                activite_ = t.get("building") in ("commercial", "office", "industrial", "warehouse", "hotel",
                                                  "hospital", "university", "school", "church", "retail")
                cible = bat
                if lod == 0 and not activite_ and a <= 700.0 and h <= 14.0:
                    relever_maison(boite_orientee(pts), ox, oy, min(H(x, y) for x, y in pts) - 0.4, h, a, oid)
                    # Boîte rangée dans sa cellule de 250 m : le jeu la masque là où
                    # il pose le vrai modèle (crates/sim-bevy/src/maisons.rs).
                    cle_ = (int(math.floor((cxm + ox) / CELLULE_MAISONS)), int(math.floor((cym + oy) / CELLULE_MAISONS)))
                    cible = cellules.setdefault(cle_, Maillage())
                activite = t.get("building") in ("apartments", "commercial", "office", "industrial", "warehouse",
                                                 "hotel", "hospital", "university", "school", "church", "retail")
                en_pente = lod <= 1 and h <= 8.0 and a <= 300.0 and not activite
                if en_pente or lod >= 1 or len(pts) > 24:
                    pts = boite_orientee(pts)
                base = min(H(x, y) for x, y in pts) - 0.4
                top = base + h + 0.4
                # Maisons (≤ 8 m) : « mur_k » ; immeubles : « facade_k » (texture d'étage vitré).
                mur = f"{'mur' if h <= 8.0 else 'facade'}_{int(h32(oid, 1) * 5) % 5}"
                for i in range(len(pts)):
                    (x0, y0), (x1, y1) = pts[i], pts[(i + 1) % len(pts)]
                    cible.face([(x0, y0, base), (x1, y1, base), (x1, y1, top), (x0, y0, top)], mur)
                # Sous-tuile fine (1 km) qui contient le centre du toit.
                c = T / SOUS_TUILES
                st = f"@{min(max(int(cxm // c), 0), SOUS_TUILES - 1)}_{min(max(int(cym // c), 0), SOUS_TUILES - 1)}"
                if en_pente:
                    toit_deux_pentes(cible, pts, top, mur, tirage(TOITS_TOLE, h32(oid, 2)) + st)
                else:
                    cible.face([(x, y, top) for x, y in pts], tirage(TOITS_PLATS, h32(oid, 2)) + st)
                n_bat += 1
            continue

        # --- Routes et voies ferrées ---
        hw, rail = t.get("highway", ""), t.get("railway") == "rail"
        cls = hw.replace("_link", "")
        if (cls in ROUTES or rail) and el["type"] == "way" and el.get("geometry"):
            larg, lod_max = (3.0, 1) if rail else ROUTES[cls]
            if lod > lod_max:
                continue
            if hw.endswith("_link"):
                larg *= 0.7
            mat, revetue = type_chaussee(t, cls, rail)
            # Dans un carrefour ou autour d'un rond-point : goudron sans marquage
            # (les lignes des rubans qui s'y croisent faisaient des morceaux
            # blancs dans tous les sens).
            mat_nu = "chaussee_nue" if revetue else mat
            dens = densifier([loc(p) for p in el["geometry"]])
            if not any(-50 <= x < T + 50 and -50 <= y < T + 50 for x, y in dens):
                continue
            if all(hors_routes(x + ox, y + oy) for x, y in dens):
                continue
            pont = t.get("bridge") == "yes"
            if t.get("bridge") in ("yes", "viaduct") and VIADUCS:
                mx, my = dens[len(dens) // 2]
                if any(math.hypot(mx + ox - e, my + oy - n) < r for e, n, r in VIADUCS):
                    continue  # viaduc modélisé avec le monument (au bon niveau)
            if pont and PONTS:
                mx, my = dens[len(dens) // 2]
                if any(math.hypot(mx + ox - e, my + oy - n) < r for e, n, r in PONTS):
                    continue  # chaussée remplacée par un pont modélisé à part
            h0, h1 = H(*dens[0]), H(*dens[-1])
            longs = [0.0]
            for a_, b_ in zip(dens, dens[1:]):
                longs.append(longs[-1] + math.dist(a_, b_))
            Ltot = longs[-1] or 1.0
            dessus = CHAUSSEE_DESSUS + 0.012 * RANG.get(cls, 0)
            nrm, zs = [], []
            for i, (x, y) in enumerate(dens):
                a_ = dens[max(i - 1, 0)]
                b_ = dens[min(i + 1, len(dens) - 1)]
                dx, dy = b_[0] - a_[0], b_[1] - a_[1]
                L = math.hypot(dx, dy) or 1.0
                nrm.append((-dy / L, dx / L))
                # Sur l'aérodrome, la photo du sol est plaquée plus bas (hd.rs,
                # `dessus_hd` : +0,14 m au lieu de +0,7 m) : la chaussée aussi
                # (rues.rs, `hauteur_chaussee`).
                bas = DESSUS_PHOTO_VILLE - DESSUS_PHOTO_AERODROME if aeroport_fcbb(x + ox, y + oy) else 0.0
                zs.append((h0 + (h1 - h0) * longs[i] / Ltot + 1.0) if pont else H(x, y) + dessus - bas)

            def cote(i, d):
                return (dens[i][0] + nrm[i][0] * d, dens[i][1] + nrm[i][1] * d)

            # Trottoirs : rues revêtues, au sol (pas sur les ponts), LOD 0.
            l_trot = TROTTOIRS.get(cls, 0.0) if (revetue and not pont and lod == 0 and not hw.endswith("_link")) else 0.0
            # Rond-point : pas de trottoir côté intérieur de l'anneau, c'est le
            # terre-plein central (crates/sim-bevy/src/ronds_points.rs) ; on
            # repère ce côté avec le centre des points du tronçon (côté de la corde).
            interieur = None
            if t.get("junction") in ("roundabout", "circular") and len(dens) >= 3:
                gx = sum(x for x, _ in dens) / len(dens)
                gy = sum(y for _, y in dens) / len(dens)
                m = len(dens) // 2
                interieur = 1.0 if (gx - dens[m][0]) * nrm[m][0] + (gy - dens[m][1]) * nrm[m][1] > 0 else -1.0
            for i in range(len(dens) - 1):
                mx, my = (dens[i][0] + dens[i + 1][0]) / 2, (dens[i][1] + dens[i + 1][1]) / 2
                if hors_routes(mx + ox, my + oy):
                    continue  # dans l'emprise de l'aérodrome : la photo montre les vraies voies
                v0, v1 = longs[i] / PAS_TEXTURE, longs[i + 1] / PAS_TEXTURE
                d0, d1 = cote(i, -larg / 2), cote(i + 1, -larg / 2)
                g0, g1 = cote(i, larg / 2), cote(i + 1, larg / 2)
                z0, z1 = zs[i], zs[i + 1]
                mseg = mat_nu if carrefours.nu(mx, my) else mat
                for (t0, t1) in portions_libres(index_routes, dens[i], dens[i + 1], oid, RANG.get(cls, 0), revetue):
                    def lp(p, q, t):
                        return (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
                    za, zb = z0 + (z1 - z0) * t0, z0 + (z1 - z0) * t1
                    va, vb = v0 + (v1 - v0) * t0, v0 + (v1 - v0) * t1
                    routes.face([(*lp(d0, d1, t0), za), (*lp(d0, d1, t1), zb), (*lp(g0, g1, t1), zb), (*lp(g0, g1, t0), za)], mseg,
                                uvf=[(0.0, va), (0.0, vb), (1.0, vb), (1.0, va)])
                if l_trot <= 0:
                    continue
                for k in (-1.0, 1.0):
                    if k == interieur:
                        continue
                    # Coupé là où il passerait sur une autre chaussée (carrefours).
                    q0, q1 = cote(i, k * (larg / 2 + l_trot / 2)), cote(i + 1, k * (larg / 2 + l_trot / 2))
                    qm = ((q0[0] + q1[0]) / 2, (q0[1] + q1[1]) / 2)
                    dirn = (-nrm[i][1], nrm[i][0])
                    if carrefours.dans(*qm) or (index_routes.sur_autre(qm, oid, 0.6, dirn) or index_routes.sur_autre(q0, oid, 0.3, dirn)
                            or index_routes.sur_autre(q1, oid, 0.3, dirn)):
                        continue
                    i0, i1 = cote(i, k * larg / 2), cote(i + 1, k * larg / 2)
                    e0, e1 = cote(i, k * (larg / 2 + l_trot)), cote(i + 1, k * (larg / 2 + l_trot))
                    t0, t1 = z0 + TROTTOIR_HAUT, z1 + TROTTOIR_HAUT
                    w = l_trot / 2.0  # texture de dalles : 2 m x 2 m
                    haut = [(*i0, t0), (*i1, t1), (*e1, t1), (*e0, t0)]
                    uvh = [(0.0, longs[i] / 2), (0.0, longs[i + 1] / 2), (w, longs[i + 1] / 2), (w, longs[i] / 2)]
                    if k < 0:
                        haut.reverse()
                        uvh.reverse()
                    routes.face(haut, "trottoir", uvf=uvh)
                    # Bordure côté chaussée (tournée vers la route), flanc côté extérieur.
                    mur_vertical(routes, i0, i1, z0, z1, t0, t1, (-nrm[i][0] * k, -nrm[i][1] * k), longs[i], longs[i + 1])
                    mur_vertical(routes, e0, e1, z0 - 0.45, z1 - 0.45, t0, t1, (nrm[i][0] * k, nrm[i][1] * k), longs[i], longs[i + 1])
            n_route += 1
            continue

        # --- Zones (sol coloré) et arbres ---
        cat = t.get("landuse") or t.get("natural") or t.get("leisure")
        if cat in SOLS and (SOLS_ACTIFS or (lod == 0 and cat in BOISE)):
            for g in anneaux(el)[:1]:
                poly = [loc(p) for p in g]
                if len(poly) < 4:
                    continue
                pas = MAILLE_SOL[lod]
                xs, ys = [p[0] for p in poly], [p[1] for p in poly]
                x0, x1 = max(min(xs), 0.0), min(max(xs), T)
                y0, y1 = max(min(ys), 0.0), min(max(ys), T)
                mat = SOLS[cat]
                gx = math.floor(x0 / pas) * pas
                while gx < x1:
                    gy = math.floor(y0 / pas) * pas
                    while gy < y1:
                        mx, my = gx + pas / 2, gy + pas / 2
                        if dedans(mx, my, poly) and not aeroport_fcbb(mx + ox, my + oy):
                            if SOLS_ACTIFS:
                                q = [(gx, gy), (gx + pas, gy), (gx + pas, gy + pas), (gx, gy + pas)]
                                sols.face([(x, y, H(x, y) + 0.08) for x, y in q], mat)
                            if lod == 0 and cat in BOISE and len(arbres.faces) < 60000:
                                for k in range(3):
                                    if h32(oid, int(gx), int(gy), k) < 0.6:
                                        tx = gx + pas * h32(oid, int(gx), k, 11)
                                        ty = gy + pas * h32(oid, int(gy), k, 12)
                                        arbre(arbres, tx, ty, H(tx, ty), 3.0 + 4.0 * h32(oid, k, int(gx)))
                        gy += pas
                    gx += pas
    if lod == 0:
        carrefours.poser(routes, H, T, ox, oy)
    objs = [o for o in (bat.objet("batiments"), routes.objet("routes"), sols.objet("zones"), arbres.objet("arbres")) if o]
    objs += [o for (i, j), m in sorted(cellules.items()) if (o := m.objet(f"maisons_{i}_{j}"))]
    return objs, n_bat, n_route


class Carrefours:
    """Carrefours (nœuds OSM partagés par plusieurs rues) et ronds-points du
    chunk : zones de goudron sans marquage, et une pièce de goudron qui comble
    les angles entre les rubans qui s'y rejoignent."""

    M = 25.0

    def __init__(self, elements, loc):
        par_noeud = {}  # id → (x, y, [(demi-largeur, revêtue, rang)])
        anneaux = []    # (ids, points) des tronçons de rond-point
        for el in elements:
            t = el.get("tags", {})
            hw = t.get("highway", "")
            cls = hw.replace("_link", "")
            if el["type"] != "way" or cls not in ROUTES or not el.get("geometry") or not el.get("nodes"):
                continue
            larg = ROUTES[cls][0] * (0.7 if hw.endswith("_link") else 1.0)
            revetue = type_chaussee(t, cls, False)[1]
            pts = [loc(p) for p in el["geometry"]]
            for nid, (x, y) in zip(el["nodes"], pts):
                par_noeud.setdefault(nid, (x, y, []))[2].append((larg / 2, revetue, RANG.get(cls, 0)))
            if t.get("junction") in ("roundabout", "circular"):
                anneaux.append((set(el["nodes"]), pts))
        # Carrefour : nœud d'au moins deux rues.
        self.noeuds = [(x, y, max(d for d, _, _ in w) + 0.6, any(r for _, r, _ in w), max(k for _, _, k in w))
                       for (x, y, w) in par_noeud.values() if len(w) >= 2]
        self.g = {}
        for k, (x, y, r, _, _) in enumerate(self.noeuds):
            for cx in range(int(math.floor((x - r - 4) / self.M)), int(math.floor((x + r + 4) / self.M)) + 1):
                for cy in range(int(math.floor((y - r - 4) / self.M)), int(math.floor((y + r + 4) / self.M)) + 1):
                    self.g.setdefault((cx, cy), []).append(k)
        # Ronds-points : tronçons reliés par leurs nœuds → centre et rayon.
        groupes = []
        for ids, pts in anneaux:
            lies = [g for g in groupes if g[0] & ids]
            for g in lies:
                groupes.remove(g)
                ids = ids | g[0]
                pts = pts + g[1]
            groupes.append((ids, pts))
        self.ronds = []
        for _, pts in groupes:
            cx = sum(x for x, _ in pts) / len(pts)
            cy = sum(y for _, y in pts) / len(pts)
            r = sum(math.hypot(x - cx, y - cy) for x, y in pts) / len(pts)
            if 3.0 < r < 70.0:
                self.ronds.append((cx, cy, r))

    def nu(self, x, y):
        """Le point est-il dans un carrefour (rayon + 4 m) ou près d'un rond-point ?"""
        for k in self.g.get((int(math.floor(x / self.M)), int(math.floor(y / self.M))), ()):
            nx, ny, r, _, _ = self.noeuds[k]
            if math.hypot(x - nx, y - ny) < r + 4.0:
                return True
        return any(math.hypot(x - cx, y - cy) < r + 15.0 for cx, cy, r in self.ronds)

    def dans(self, x, y):
        """Le point est-il dans le carrefour lui-même (pas de trottoir) ?"""
        for k in self.g.get((int(math.floor(x / self.M)), int(math.floor(y / self.M))), ()):
            nx, ny, r, _, _ = self.noeuds[k]
            if math.hypot(x - nx, y - ny) < r + 1.5:
                return True
        return any(math.hypot(x - cx, y - cy) < r + 8.0 for cx, cy, r in self.ronds)

    def poser(self, m, H, T, ox, oy, n=16):
        """Une pièce de goudron (disque) par carrefour du chunk, juste au-dessus
        de la plus haute chaussée qui s'y rejoint."""
        for (x, y, r, revetue, rang) in self.noeuds:
            if not (0 <= x < T and 0 <= y < T) or hors_routes(x + ox, y + oy):
                continue
            bas = DESSUS_PHOTO_VILLE - DESSUS_PHOTO_AERODROME if aeroport_fcbb(x + ox, y + oy) else 0.0
            dessus = CHAUSSEE_DESSUS + 0.012 * rang + 0.006 - bas
            mat = "chaussee_nue" if revetue else "piste"
            bord = [(x + r * math.cos(2 * math.pi * k / n), y + r * math.sin(2 * math.pi * k / n)) for k in range(n)]
            c = (x, y, H(x, y) + dessus)
            for k in range(n):
                (ax, ay), (bx, by) = bord[k], bord[(k + 1) % n]
                m.face([c, (ax, ay, H(ax, ay) + dessus), (bx, by, H(bx, by) + dessus)], mat,
                       uvf=[(0.5, 0.0), (0.5 + (ax - x) / (2 * r), (ay - y) / 10.0), (0.5 + (bx - x) / (2 * r), (by - y) / 10.0)])


def type_chaussee(t, cls, rail):
    """(matériau, revêtue ?) : axe marqué, rue goudronnée ou piste en terre."""
    if rail:
        return "rail", False
    surf = t.get("surface")
    if surf in NON_REVETU:
        return "piste", False
    if surf in REVETU or cls in GOUDRONNEES:
        return ("chaussee_axe" if cls in ("motorway", "trunk", "primary", "secondary") else "chaussee_rue"), True
    return "piste", False


def densifier(pts, pas=15.0):
    """Un point tous les `pas` m au plus (pose sur le relief)."""
    dens = [pts[0]]
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        k = max(1, int(math.dist((x0, y0), (x1, y1)) / pas))
        dens += [(x0 + (x1 - x0) * s / k, y0 + (y1 - y0) * s / k) for s in range(1, k + 1)]
    return dens


class IndexRoutes:
    """Index spatial des axes de chaussée (mailles de 25 m) : un trottoir ne
    doit pas passer sur une autre rue (carrefours, rues parallèles)."""

    M = 25.0

    def __init__(self):
        self.g = {}

    def ajouter(self, oid, pts, demi, desserte=False, rang=0, revetue=False):
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            for cx in range(int(math.floor((min(x0, x1) - demi) / self.M)), int(math.floor((max(x0, x1) + demi) / self.M)) + 1):
                for cy in range(int(math.floor((min(y0, y1) - demi) / self.M)), int(math.floor((max(y0, y1) + demi) / self.M)) + 1):
                    self.g.setdefault((cx, cy), []).append((oid, x0, y0, x1, y1, demi, desserte, rang, revetue))

    def sur_autre(self, p, oid, marge, direction=None):
        """Le point `p` est-il sur une autre chaussée ? Une voie de desserte
        (service : allée, parking) tracée presque parallèlement ne compte pas :
        c'est souvent un doublon OSM du bord de l'avenue, et elle supprimait le
        trottoir sur des centaines de mètres."""
        x, y = p
        for (o, x0, y0, x1, y1, demi, desserte, _, _) in self.g.get((int(math.floor(x / self.M)), int(math.floor(y / self.M))), ()):
            if o == oid:
                continue
            if desserte and direction is not None:
                L = math.hypot(x1 - x0, y1 - y0) or 1.0
                if abs(((x1 - x0) * direction[0] + (y1 - y0) * direction[1]) / L) > 0.8:
                    continue
            dx, dy = x1 - x0, y1 - y0
            l2 = dx * dx + dy * dy or 1e-9
            u = max(0.0, min(1.0, ((x - x0) * dx + (y - y0) * dy) / l2))
            if math.hypot(x - x0 - u * dx, y - y0 - u * dy) < demi + marge:
                return True
        return False


def sous_plus_grande(index, p, oid, rang, revetue):
    """`p` est-il sur la chaussée d'une rue plus importante (rang supérieur, ou
    même rang mais goudronnée quand celle-ci est en terre) ?"""
    x, y = p
    for (o, x0, y0, x1, y1, demi, _, r2, rev2) in index.g.get((int(math.floor(x / index.M)), int(math.floor(y / index.M))), ()):
        if o == oid or not (r2 > rang or (r2 == rang and rev2 and not revetue)):
            continue
        dx, dy = x1 - x0, y1 - y0
        l2 = dx * dx + dy * dy or 1e-9
        u = max(0.0, min(1.0, ((x - x0) * dx + (y - y0) * dy) / l2))
        if math.hypot(x - x0 - u * dx, y - y0 - u * dy) < demi + 0.15:
            return True
    return False


def portions_libres(index, a, b, oid, rang, revetue, pas=0.5):
    """Morceaux (t0, t1) du tronçon a→b hors des chaussées plus importantes : une
    rue secondaire s'arrête au bord de l'avenue au lieu de passer dessus."""
    # Pré-filtre : aucune rue plus importante dans les mailles du tronçon.
    def cle(q):
        return (int(math.floor(q[0] / index.M)), int(math.floor(q[1] / index.M)))
    cand = [e for c in {cle(a), cle(b)} for e in index.g.get(c, ())
            if e[0] != oid and (e[7] > rang or (e[7] == rang and e[8] and not revetue))]
    if not cand:
        return [(0.0, 1.0)]
    n = max(1, int(math.dist(a, b) / pas))
    libre = [not sous_plus_grande(index, (a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n), oid, rang, revetue)
             for k in range(n + 1)]
    if all(libre):
        return [(0.0, 1.0)]
    out, debut = [], None
    for k, ok in enumerate(libre):
        if ok and debut is None:
            debut = k
        elif not ok and debut is not None:
            if k - 1 > debut:
                out.append((debut / n, (k - 1) / n))
            debut = None
    if debut is not None and n > debut:
        out.append((debut / n, 1.0))
    return out


def mur_vertical(m, a, b, za, zb, ta, tb, dehors, sa, sb):
    """Face verticale (bordure de trottoir) de l'arête a->b, du bas (za, zb) au
    haut (ta, tb), tournée vers `dehors` (vecteur 2D)."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    # La normale de [a_bas, b_bas, b_haut, a_haut] est à droite de a->b : (dy, -dx).
    if dy * dehors[0] - dx * dehors[1] < 0:
        a, b, za, zb, ta, tb, sa, sb = b, a, zb, za, tb, ta, sb, sa
    m.face([(*a, za), (*b, zb), (*b, tb), (*a, ta)], "bordure",
           uvf=[(sa / 2, 0.0), (sb / 2, 0.0), (sb / 2, (tb - zb) / 0.5), (sa / 2, (ta - za) / 0.5)])


# Maisons relevées (option --maisons) : remplacées près de la caméra par des
# modèles 3D « type Brazzaville » (crates/sim-bevy/src/maisons.rs).
MAISONS = []
# Cellule (m) de regroupement des maisons-boîtes (= MAILLE de maisons.rs).
CELLULE_MAISONS = 250.0


def relever_maison(boite, ox, oy, base, h, aire_, oid):
    """Rectangle orienté d'une maison → (est, nord, long, large, angle, base, hauteur totale, catégorie, graine)."""
    c = boite
    if math.dist(c[0], c[1]) < math.dist(c[1], c[2]):
        c = [c[1], c[2], c[3], c[0]]
    L, W = math.dist(c[0], c[1]), math.dist(c[1], c[2])
    if L < 2.5 or W < 2.5:
        return
    ang = math.atan2(c[1][1] - c[0][1], c[1][0] - c[0][0])
    ce = sum(p[0] for p in c) / 4 + ox
    cn = sum(p[1] for p in c) / 4 + oy
    # 0 : maison (toit en pente, ≤ 8 m, y compris les grandes emprises de
    # plain-pied : écoles, entrepôts) ; 1 : petit immeuble (toit plat, R+2 et plus).
    cat = 0 if h <= 8.0 else 1
    faitage = min(max(0.15 * W, 0.5), 2.0) if cat == 0 else 0.0
    MAISONS.append((ce, cn, L, W, ang, base, h + 0.4 + faitage, cat, int(h32(oid, 9) * 255)))


def ecrire_maisons(chemin):
    """maisons.bin : « MAIS », n (u32), puis n × [7 f32 + catégorie u8 + graine u8 + 2 octets]."""
    with open(chemin, "wb") as f:
        f.write(b"MAIS")
        f.write(struct.pack("<I", len(MAISONS)))
        for m in MAISONS:
            f.write(struct.pack("<7fBBxx", *m))
    print(f"{len(MAISONS)} maisons → {chemin}")


def toit_deux_pentes(m, c, top, mur, toit):
    """Toit à deux pentes faibles (tôle) sur un rectangle c0..c3 (sens direct) :
    faîtage dans le sens de la longueur, pignons dans la couleur des murs."""
    if math.dist(c[0], c[1]) < math.dist(c[1], c[2]):
        c = [c[1], c[2], c[3], c[0]]
    larg = math.dist(c[1], c[2])
    rh = min(max(0.15 * larg, 0.5), 2.0)
    mid = lambda p, q: ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2)
    r0, r1 = mid(c[0], c[3]), mid(c[1], c[2])
    T = lambda p, z: (p[0], p[1], z)
    m.face([T(c[0], top), T(c[1], top), T(r1, top + rh), T(r0, top + rh)], toit)
    m.face([T(c[2], top), T(c[3], top), T(r0, top + rh), T(r1, top + rh)], toit)
    m.face([T(c[1], top), T(c[2], top), T(r1, top + rh)], mur)
    m.face([T(c[3], top), T(c[0], top), T(r0, top + rh)], mur)


def arbre(m, x, y, z, s):
    """Arbre très simple : tronc (prisme) + houppier (octaèdre aplati)."""
    r = s * 0.08
    for (ax, ay), (bx, by) in (((-r, -r), (r, -r)), ((r, -r), (r, r)), ((r, r), (-r, r)), ((-r, r), (-r, -r))):
        m.face([(x + ax, y + ay, z), (x + bx, y + by, z), (x + bx, y + by, z + s * 0.5), (x + ax, y + ay, z + s * 0.5)], "tronc")
    c, w = z + s * 0.9, s * 0.55
    top, bot = (x, y, c + s * 0.4), (x, y, c - s * 0.4)
    ring = [(x + w, y, c), (x, y + w, c), (x - w, y, c), (x, y - w, c)]
    for i in range(4):
        a_, b_ = ring[i], ring[(i + 1) % 4]
        m.face([a_, b_, top], "feuillage")
        m.face([b_, a_, bot], "feuillage")


def vider_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _MATS.clear()


def exporter(path):
    bpy.ops.object.select_all(action="DESELECT")
    for ob in bpy.context.scene.objects:
        ob.select_set(True)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True)


OPEN_BUILDINGS = "Google Open Buildings v3"
AVEC_OPEN_BUILDINGS = True


def charger_osm(region_dir, cx, cy):
    """Extrait OSM du chunk, complété des bâtiments Open Buildings absents d'OSM."""
    osm = json.load(open(os.path.join(region_dir, "cache", "osm", f"{cx}_{cy}.json"), encoding="utf-8"))
    ob = os.path.join(region_dir, "cache", "open_buildings", f"{cx}_{cy}.json")
    if AVEC_OPEN_BUILDINGS and os.path.exists(ob):
        ajout = json.load(open(ob, encoding="utf-8"))["elements"]
        osm["elements"].extend(ajout)
        print(f"chunk {cx},{cy} : +{len(ajout)} bâtiments Open Buildings")
    hf = os.path.join(region_dir, "cache", "hauteurs", f"{cx}_{cy}.json")
    if os.path.exists(hf):
        hauteurs = json.load(open(hf, encoding="utf-8"))
        n = 0
        for el in osm["elements"]:
            h = hauteurs.get(str(el.get("id")))
            if h is not None and "building" in el.get("tags", {}):
                el.setdefault("tags", {})["hauteur_25d"] = h
                n += 1
        print(f"chunk {cx},{cy} : {n} hauteurs Open Buildings 2.5D")
    return osm


def main():
    global AVEC_OPEN_BUILDINGS
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    region_dir, chunks, tous = None, [], False
    i = 0
    while i < len(argv):
        if argv[i] == "--region":
            region_dir = argv[i + 1]
            i += 2
        elif argv[i] == "--chunk":
            chunks.append((int(argv[i + 1]), int(argv[i + 2])))
            i += 3
        elif argv[i] == "--sols":
            global SOLS_ACTIFS
            SOLS_ACTIFS = True
            i += 1
        elif argv[i] == "--maisons":
            global SEULEMENT_MAISONS
            SEULEMENT_MAISONS = True
            i += 1
        elif argv[i] == "--sans-open-buildings":
            AVEC_OPEN_BUILDINGS = False
            i += 1
        elif argv[i] == "--tous":
            tous = True
            i += 1
        else:
            raise SystemExit(f"argument inconnu : {argv[i]}")
    if not region_dir:
        raise SystemExit("--region requis")
    region = json.load(open(os.path.join(region_dir, "region.json"), encoding="utf-8"))
    rep = Repere(region)
    global TAILLE_CHUNK, EMPRISE
    EMPRISE = emprise_aerodrome(region_dir, region)
    print(f"emprise de l'aérodrome : cap {EMPRISE[0]:.0f}°, ±{EMPRISE[3]:.0f} m")
    TAILLE_CHUNK = rep.taille
    relief = Relief(os.path.join(region_dir, "cache", "relief.bin"), rep.alt0)
    global EXCLUS_IDS, EXCLUS_ZONES
    EXCLUS_IDS, EXCLUS_ZONES = monuments(region_dir, rep)
    print(f"{len(EXCLUS_ZONES)} monument(s) modélisé(s) à part")
    osm_dir = os.path.join(region_dir, "cache", "osm")
    if tous:
        for f in sorted(os.listdir(osm_dir)):
            if f.endswith(".json"):
                a, b = f[:-5].split("_")
                chunks.append((int(a), int(b)))
    for cx, cy in chunks:
        osm = charger_osm(region_dir, cx, cy)
        for lod in ((0,) if SEULEMENT_MAISONS else (0, 1, 2)):
            vider_scene()
            if SEULEMENT_MAISONS:
                generer(osm, rep, relief, cx, cy, lod)
                continue
            objs, nb, nr = generer(osm, rep, relief, cx, cy, lod)
            out = os.path.join(region_dir, "chunks", f"{cx}_{cy}", f"lod{lod}.glb")
            if objs:
                exporter(out)
                print(f"chunk {cx},{cy} LOD {lod} : {nb} bâtiments, {nr} routes → {out} ({os.path.getsize(out) // 1024} Ko)")
            else:
                print(f"chunk {cx},{cy} LOD {lod} : vide")
    if SEULEMENT_MAISONS:
        ecrire_maisons(os.path.join(region_dir, "maisons.bin"))


SEULEMENT_MAISONS = False
main()
