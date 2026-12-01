"""Blender : monuments modélisés à part → assets/monuments/<id>.glb.

    blender -b --factory-startup --python tools/blender/monuments.py
    blender -b --factory-startup --python tools/blender/monuments.py -- tour-nabemba

Modélisation simplifiée (quelques centaines de faces chacun), à partir de
sources publiques :
- dimensions et orientation : empreintes OpenStreetMap (ODbL) et Wikipedia
  (basilique : nef 85 m, transept 45 m, voûte 22 m, croix à 83 m ; tour
  Nabemba : 106 m, 30 étages) ;
- allure générale (tour cylindrique à bandeaux, toit bleu-vert de la basilique,
  esplanade du mausolée) : observée à l'œil sur des vues aériennes, sans rien
  copier ni tracer.

Repère : origine au centre de la base, X = Est, Y = Nord (axe long du
monument), Z = haut. Le jeu pose le modèle au sol et le tourne de `cap_deg`
(pois.json) : l'axe long (+Y) pointe alors vers ce cap.
"""

import math
import os
import sys

import bpy
import mathutils

SORTIE = os.path.join(os.path.dirname(__file__), "..", "..", "assets", "monuments")

COULEURS = {
    "beton_blanc": ((0.86, 0.85, 0.82), 0.7, 0.0),
    "vitrage": ((0.10, 0.16, 0.22), 0.1, 0.6),
    "tuiles_vertes": ((0.14, 0.36, 0.42), 0.45, 0.0),
    "brique_claire": ((0.80, 0.70, 0.56), 0.85, 0.0),
    "beton_gris": ((0.62, 0.62, 0.60), 0.85, 0.0),
    "dalle_rose": ((0.70, 0.54, 0.50), 0.8, 0.0),
    "toit_sombre": ((0.22, 0.22, 0.24), 0.5, 0.3),
    "marbre": ((0.92, 0.91, 0.88), 0.35, 0.0),
    "bronze": ((0.25, 0.18, 0.10), 0.4, 0.8),
    "pelouse": ((0.20, 0.45, 0.18), 1.0, 0.0),
    "piste": ((0.55, 0.25, 0.18), 1.0, 0.0),
    "tuiles_rouges": ((0.55, 0.20, 0.14), 0.7, 0.0),
    "creme": ((0.90, 0.84, 0.70), 0.8, 0.0),
    "metal": ((0.70, 0.71, 0.72), 0.35, 0.8),
    "toit_argent": ((0.86, 0.87, 0.88), 0.32, 0.55),
    "pierre": ((0.46, 0.35, 0.27), 0.9, 0.0),
    "turquoise": ((0.06, 0.52, 0.44), 0.35, 0.1),
    "brique_orange": ((0.78, 0.40, 0.20), 0.8, 0.0),
    "brique": ((0.66, 0.40, 0.26), 0.85, 0.0),
    "verre_bleu": ((0.16, 0.30, 0.42), 0.06, 0.7),
    "verre_teal": ((0.10, 0.42, 0.40), 0.08, 0.5),
    "bande_sombre": ((0.12, 0.14, 0.16), 0.3, 0.4),
    "asphalte": ((0.20, 0.20, 0.21), 0.9, 0.0),
    "blanc": ((0.93, 0.93, 0.92), 0.5, 0.0),
    "siege_rouge": ((0.70, 0.12, 0.10), 0.7, 0.0),
    "siege_bleu": ((0.12, 0.25, 0.60), 0.7, 0.0),
    "siege_jaune": ((0.85, 0.70, 0.12), 0.7, 0.0),
    "siege_vert": ((0.12, 0.50, 0.25), 0.7, 0.0),
}
_MATS = {}


def mat(nom):
    if nom not in _MATS:
        (r, g, b), rough, metal = COULEURS[nom]
        m = bpy.data.materials.new(nom)
        if m.node_tree is None:
            m.use_nodes = True
        bsdf = m.node_tree.nodes.get("Principled BSDF")
        bsdf.inputs["Base Color"].default_value = (r, g, b, 1)
        bsdf.inputs["Roughness"].default_value = rough
        bsdf.inputs["Metallic"].default_value = metal
        m.diffuse_color = (r, g, b, 1)
        _MATS[nom] = m
    return _MATS[nom]


def finir(ob, nom):
    ob.data.materials.clear()
    ob.data.materials.append(mat(nom))
    return ob


def boite(cx, cy, z0, sx, sy, sz, nom, rot=0.0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=(cx, cy, z0 + sz / 2), rotation=(0, 0, rot))
    ob = bpy.context.object
    ob.scale = (sx, sy, sz)
    return finir(ob, nom)


def cylindre(cx, cy, z0, r, h, nom, n=32, r_haut=None):
    if r_haut is None:
        bpy.ops.mesh.primitive_cylinder_add(vertices=n, radius=r, depth=h, location=(cx, cy, z0 + h / 2))
    else:
        bpy.ops.mesh.primitive_cone_add(vertices=n, radius1=r, radius2=r_haut, depth=h, location=(cx, cy, z0 + h / 2))
    return finir(bpy.context.object, nom)


def maillage(nom_obj, verts, faces, nom_mat):
    me = bpy.data.meshes.new(nom_obj)
    me.from_pydata(verts, [], faces)
    me.validate()
    me.update()
    ob = bpy.data.objects.new(nom_obj, me)
    bpy.context.scene.collection.objects.link(ob)
    return finir(ob, nom_mat)


def toit_pignon(cx, cy, z0, larg, long, haut, nom, axe_x=False):
    """Toit à deux pentes, faîtage selon Y (ou X), faces orientées vers l'extérieur."""
    if not axe_x:
        x0, x1, y0, y1 = cx - larg / 2, cx + larg / 2, cy - long / 2, cy + long / 2
        v = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0), (cx, y0, z0 + haut), (cx, y1, z0 + haut)]
        f = [(0, 4, 5, 3), (1, 2, 5, 4), (0, 1, 4), (2, 3, 5)]
    else:
        x0, x1, y0, y1 = cx - long / 2, cx + long / 2, cy - larg / 2, cy + larg / 2
        v = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0), (x0, cy, z0 + haut), (x1, cy, z0 + haut)]
        f = [(0, 1, 5, 4), (2, 3, 4, 5), (3, 0, 4), (1, 2, 5)]
    return maillage("toit", v, f, nom)


def anneau_ellipse(a0, b0, a1, b1, z0, z1, n, nom, z_int=None):
    """Couronne elliptique inclinée : bord intérieur (a0, b0, z0) → extérieur (a1, b1, z1)."""
    v, f = [], []
    for i in range(n):
        t = 2 * math.pi * i / n
        v.append((a0 * math.sin(t), b0 * math.cos(t), z0))
        v.append((a1 * math.sin(t), b1 * math.cos(t), z1))
        v.append((a1 * math.sin(t), b1 * math.cos(t), 0.0))
    for i in range(n):
        j = (i + 1) % n
        a, b, c = 3 * i, 3 * i + 1, 3 * i + 2
        d, e, g = 3 * j, 3 * j + 1, 3 * j + 2
        f.append((a, d, e, b))   # gradins
        f.append((b, e, g, c))   # façade extérieure
    return maillage("gradins", v, f, nom)


def barre(p0, p1, r, nom, n=6):
    """Cylindre fin entre deux points (haubans, jambes de pylône)."""
    a, b = mathutils.Vector(p0), mathutils.Vector(p1)
    v = b - a
    bpy.ops.mesh.primitive_cylinder_add(vertices=n, radius=r, depth=v.length, location=(a + b) / 2)
    ob = bpy.context.object
    ob.rotation_mode = "QUATERNION"
    ob.rotation_quaternion = v.to_track_quat("Z", "Y")
    return finir(ob, nom)


def prisme(contour, z0, z1, nom, toit=None):
    """Prisme droit sur un contour 2D (sens direct) : murs + couvercle."""
    n = len(contour)
    v = [(x, y, z0) for x, y in contour] + [(x, y, z1) for x, y in contour]
    f = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    f.append(tuple(range(n, 2 * n)))
    ob = maillage("prisme", v, f, nom)
    if toit:
        ob.data.materials.append(mat(toit))
        ob.data.polygons[-1].material_index = 1
    return ob


def stade_plan(longueur, largeur, cx=0.0, cy=0.0, angle=0.0, n=12):
    """Contour « stade » (rectangle aux bouts arrondis), axe long selon angle (rad, depuis +Y)."""
    r = largeur / 2
    droit = max(longueur - largeur, 0.0) / 2
    pts = []
    for k in range(n + 1):  # bout +Y
        t = math.pi * k / n
        pts.append((r * math.cos(t), droit + r * math.sin(t)))
    for k in range(n + 1):  # bout -Y
        t = math.pi + math.pi * k / n
        pts.append((r * math.cos(t), -droit + r * math.sin(t)))
    pts = pts[::-1]
    ca, sa = math.cos(angle), math.sin(angle)
    return [(cx + x * ca + y * sa, cy - x * sa + y * ca) for x, y in pts]


def voute(cx, cy, z0, long_x, r, nom, n=12):
    """Demi-cylindre couché (axe selon X) : toit en berceau."""
    v, f = [], []
    for i in range(n + 1):
        t = math.pi * i / n
        for x in (cx - long_x / 2, cx + long_x / 2):
            v.append((x, cy + r * math.cos(t), z0 + r * math.sin(t)))
    for i in range(n):
        a = 2 * i
        f.append((a, a + 2, a + 3, a + 1))
    return maillage("voute", v, f, nom)


# ---------------------------------------------------------------------------
# Monuments
# ---------------------------------------------------------------------------
def tour_nabemba():
    """Tour cylindrique de 106 m (30 étages), bandeaux blancs et vitrage sombre."""
    cylindre(0, 0, 0, 28, 6, "beton_blanc", n=48)          # socle
    z = 6.0
    for _ in range(30):
        cylindre(0, 0, z, 15.0, 1.2, "beton_blanc", n=40)   # allège
        cylindre(0, 0, z + 1.2, 14.6, 2.0, "vitrage", n=40)  # vitrage
        z += 3.2
    cylindre(0, 0, z, 15.6, 2.0, "beton_blanc", n=40)      # couronnement
    cylindre(0, 0, z + 2.0, 6.0, 2.0, "metal", n=24)       # édicule technique
    cylindre(0, 0, z + 4.0, 0.3, 6.0, "metal", n=8)        # mât


def basilique_sainte_anne():
    """D'après photos et Wikipedia : immense toit de tuiles turquoise très pentu
    qui descend presque au sol, rangée d'arcs en ogive en pierre sous l'avant-toit
    (murs crème entre les arcs), façade triangulaire en pierre percée d'une
    ogive orange, tour carrée en pierre et flèche turquoise à lucarnes en ogive
    (croix à 83 m), pyramide turquoise au chevet. Nef 85 m, entrée côté −Y."""
    L, lg = 70.0, 30.0  # nef (le chevet pyramidal complète les 85 m)
    y0, y1 = -42.5, -42.5 + L
    # Murs crème bas sous l'avant-toit.
    boite(0, (y0 + y1) / 2, 0, lg - 6, L, 7, "creme")
    # Grand toit turquoise : faîtage à 26 m, égout à 6 m, débordant.
    toit_pignon(0, (y0 + y1) / 2, 6, lg + 4, L, 20, "turquoise")
    # Arcs en ogive en pierre le long des deux flancs (tous les 5,5 m).
    y = y0 + 4
    while y < y1 - 3:
        for sx in (-1, 1):
            x = sx * (lg / 2 - 1.5)
            v = [(x, y - 2.4, 0), (x, y + 2.4, 0), (x, y, 9.5)]
            v += [(x + sx * 1.2, y - 2.4, 0), (x + sx * 1.2, y + 2.4, 0), (x + sx * 1.2, y, 9.5)]
            f = [(0, 1, 2), (5, 4, 3), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)]
            maillage("ogive", v, f, "pierre")
        y += 5.5
    # Façade : grand pignon triangulaire en pierre, ogive orange.
    v = [(-lg / 2 - 2, y0 - 1.5, 0), (lg / 2 + 2, y0 - 1.5, 0), (0, y0 - 1.5, 28),
         (-lg / 2 - 2, y0 + 1.0, 0), (lg / 2 + 2, y0 + 1.0, 0), (0, y0 + 1.0, 28)]
    maillage("facade", v, [(0, 1, 2), (5, 4, 3), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)], "pierre")
    v = [(-3, y0 - 1.7, 0), (3, y0 - 1.7, 0), (0, y0 - 1.7, 14)]
    maillage("porche", v, [(0, 1, 2)], "brique_orange")
    # Tour carrée en pierre (jusqu'à 35 m) + auvent sombre + flèche turquoise.
    ty = y0 + 6
    boite(0, ty, 0, 10, 10, 35, "pierre")
    boite(0, ty, 35, 12, 12, 0.8, "toit_sombre")
    cylindre(0, ty, 35.8, 6.0, 44, "turquoise", n=4, r_haut=0.3)
    for k in range(4):  # lucarnes en ogive
        ang = k * math.pi / 2
        cx, cy = 3.2 * math.sin(ang), ty + 3.2 * math.cos(ang)
        cylindre(cx, cy, 37, 1.6, 9, "toit_sombre", n=3, r_haut=0.1)
    boite(0, ty, 79.8, 0.4, 0.4, 3.5, "metal")
    boite(0, ty, 82.2, 1.8, 0.4, 0.4, "metal")
    # Chevet : pyramide turquoise.
    cylindre(0, y1 + 6, 0, 22, 30, "turquoise", n=4, r_haut=0.5)
    # Parvis et marches.
    boite(0, y0 - 14, 0, 46, 22, 0.3, "beton_gris")


def tours_jumelles():
    """Tours jumelles de Mpila (Hilton) : deux tours de ~140 m en verre bleu,
    plan arrondi (empreintes OSM 60 × 42 m), bandeaux sombres aux tiers,
    couronne vitrée en retrait au sommet ; socle commun de 5 niveaux.
    Repère : centre du socle (OSM), axes réels des tours (OSM)."""
    prisme(stade_plan(82, 76, 0, 0, math.radians(160.5), n=10), 0, 20, "verre_bleu", toit="beton_gris")
    for (cx, cy, cap) in ((-40.0, -19.0, 134.8), (24.0, 27.0, 154.3)):
        ang = math.radians(cap)
        prisme(stade_plan(60, 42, cx, cy, ang), 0, 128, "verre_bleu", toit="beton_gris")
        for z in (43.0, 86.0):
            prisme(stade_plan(60.6, 42.6, cx, cy, ang), z, z + 1.6, "bande_sombre")
        prisme(stade_plan(46, 34, cx, cy, ang), 128, 136, "verre_teal", toit="blanc")  # restaurant tournant
        cylindre(cx, cy, 136, 9, 4, "blanc", n=20)
        cylindre(cx, cy, 140, 0.4, 6, "metal", n=6)


def pont_du_15_aout():
    """Pont haubané du 15 Août 1960 (Corniche) : ouvrage de 894 m (OSM) dont
    545 m haubanés (travées 49 + 81 + 285 + 81 + 49 m, Wikipedia/Setec), deux
    pylônes blancs en H effilé, deux nappes de haubans, viaduc d'accès sur piles.
    Repère : milieu de l'ouvrage, axe selon +Y, tablier en z = 0 (l'altitude
    est donnée dans pois.json). Hauteur des pylônes estimée (~75 m au-dessus
    du tablier) : non publiée."""
    long, larg = 894.0, 24.0
    boite(0, 0, -1.6, larg, long, 1.6, "beton_blanc")                # tablier
    for sx in (-1, 1):
        boite(sx * (larg / 2 - 0.3), 0, 0, 0.5, long, 1.1, "metal")  # garde-corps
    # Section haubanée côté nord-est : de y = −98 à y = +447.
    s0 = -98.0
    pylones = (s0 + 49 + 81, s0 + 49 + 81 + 285)
    y = -long / 2 + 20
    while y < long / 2:  # piles du viaduc (hors portée principale)
        if not (pylones[0] + 5 < y < pylones[1] - 5) and all(abs(y - p) > 20 for p in pylones):
            for sx in (-1, 1):
                boite(sx * 6, y, -32, 3, 3, 30.4, "beton_blanc")
        y += 42
    for py in pylones:
        for sx in (-1, 1):
            barre((sx * 15, py, -32), (sx * 13, py, 0), 1.6, "beton_blanc", n=8)
            barre((sx * 13, py, 0), (sx * 3.5, py, 55), 1.4, "beton_blanc", n=8)
            barre((sx * 3.5, py, 55), (sx * 2.6, py, 76), 1.1, "beton_blanc", n=8)
        boite(0, py, 52, 9, 2.4, 2.4, "beton_blanc")      # entretoise
        boite(0, py, -2.5, 30, 3, 2.0, "beton_blanc")     # chevêtre sous tablier
        # Haubans en semi-éventail : 12 de chaque côté, deux nappes.
        for k in range(12):
            zt = 58 + k * 1.5
            for sens, demi in ((1, 142), (-1, 130)):
                d = 12 + (demi - 12) * (k + 1) / 12
                for sx in (-1, 1):
                    barre((sx * 3.0, py, zt), (sx * 10.5, py + sens * d, 0.2), 0.12, "blanc", n=4)


def balayage(chemin, profil, nom):
    """Extrude un profil (d, z) le long d'un chemin en plan [(P, N)] :
    sommet = P + N·d à la hauteur z (N = normale extérieure, unitaire)."""
    v, f = [], []
    m = len(profil)
    for (px, py), (nx, ny) in chemin:
        for d, z in profil:
            v.append((px + nx * d, py + ny * d, z))
    for i in range(len(chemin) - 1):
        for j in range(m - 1):
            a, b = i * m + j, (i + 1) * m + j
            f.append((a, b, b + 1, a + 1))
    return maillage("balayage", v, f, nom)


def voute_fermee(cx, cy, z0, long_x, r, nom, n=16):
    """Berceau (axe X) fermé par deux pignons en demi-disque."""
    voute(cx, cy, z0, long_x, r, nom, n)
    for x in (cx - long_x / 2, cx + long_x / 2):
        v = [(x, cy, z0)] + [(x, cy + r * math.cos(math.pi * i / n), z0 + r * math.sin(math.pi * i / n))
                             for i in range(n + 1)]
        f = [(0, i + 1, i + 2) for i in range(n)]
        maillage("pignon", v, f, nom)


def poser(modele, x, y, cap):
    """Repère « poste:<modele>:<n> » : le jeu y pose le modèle détaillé de
    assets/aire/aire.glb (tools/blender/aire_trafic.py) avec ses niveaux de
    détail. `cap` (rad, depuis +X) = avant du modèle."""
    _POSES[modele] = _POSES.get(modele, 0) + 1
    ob = bpy.data.objects.new(f"poste:{modele}:{_POSES[modele]}", None)
    ob.location = (x, y, 0.0)
    ob.rotation_euler = (0.0, 0.0, cap)
    bpy.context.scene.collection.objects.link(ob)
    return ob


_POSES = {}


def avion_ligne(cx, cy, cap, modele="moyen_courrier", escale=()):
    """Avion de ligne garé (centre du fuselage en (cx, cy), nez vers `cap`) et
    véhicules de l'escale autour, dans le repère de l'avion (x vers le nez,
    y vers la gauche) :
    - « repoussage » : barre de tractage à la roulette avant, tracteur face à l'avion ;
    - « gpu » : groupe de parc sous le nez, côté droit ;
    - « soute_av » / « soute_ar » : tapis à bagages aux soutes droites, tracteur
      et trois chariots le long du fuselage ;
    - « plein » : avitailleur sous l'aile droite, devant le bord d'attaque ;
    - « bus » / « soute_g » (régional) : bus côté gauche près de la porte
      arrière, tapis à la soute avant gauche."""
    ca, sa = math.cos(cap), math.sin(cap)

    def P(x, y):
        return (cx + x * ca - y * sa, cy + x * sa + y * ca)

    def vehicule(nom, x, y, rel):
        poser(nom, *P(x, y), cap + rel)

    poser(modele, cx, cy, cap)
    pi = math.pi
    if modele == "moyen_courrier":
        xn = 19.0 - 5.1                                   # roulette avant
        if "repoussage" in escale:
            vehicule("barre_remorquage", xn + 2.4, 0.0, pi)
            vehicule("tracteur_repoussage", xn + 4.9 + 3.3, 0.0, pi)
        if "gpu" in escale:
            vehicule("gpu", 15.0, -3.6, 0.0)
        for soute, xs in (("soute_av", 19.0 - 8.5), ("soute_ar", 19.0 - 25.4)):
            if soute in escale:
                vehicule("tapis_bagages", xs, -2.25 - 3.9, pi / 2)
                xt = xs + (2.0 if soute == "soute_av" else -2.0)
                sens = -1.0 if soute == "soute_av" else 1.0
                vehicule("tracteur_bagages", xt, -9.5, 0.0 if sens < 0 else pi)
                for k in range(3):
                    vehicule("chariot_bagages", xt + sens * (3.1 + 3.4 * k), -9.5, 0.0 if sens < 0 else pi)
        if "plein" in escale:
            vehicule("avitailleur", 8.6, -11.5, 0.0)
    else:                                                 # régional (27,2 m)
        if "gpu" in escale:
            vehicule("gpu", 9.5, -3.2, 0.0)
        if "soute_g" in escale:
            vehicule("tapis_bagages", 13.6 - 4.25, 1.45 + 3.9, -pi / 2)
        if "bus" in escale:
            vehicule("bus_piste", -7.5, 8.0, 0.0)


def passerelle(racine, rotonde, bout, z_porte=3.75):
    """Passerelle télescopique : couloir fixe vitré sur poteaux (racine →
    rotonde, au niveau des départs), rotonde sur fût, tunnel en trois tronçons
    emboîtés (tôle nervurée, bandeau vitré), portique de roulement (vérins,
    bogies à quatre roues), cabine orientable à soufflet contre la porte avant
    de l'avion, escalier de service jusqu'au sol."""
    zr = 5.6
    (x0, y0), (x1, y1), (x2, y2) = racine, rotonde, bout
    a1 = math.atan2(y1 - y0, x1 - x0)
    L1 = math.hypot(x1 - x0, y1 - y0)
    boite((x0 + x1) / 2, (y0 + y1) / 2, zr - 1.4, L1, 3.0, 2.9, "verre_teal", rot=a1)
    boite((x0 + x1) / 2, (y0 + y1) / 2, zr + 1.5, L1, 3.3, 0.35, "blanc", rot=a1)
    boite((x0 + x1) / 2, (y0 + y1) / 2, zr - 1.75, L1, 3.3, 0.35, "blanc", rot=a1)
    k = int(L1 / 3.0)
    for i in range(1, k):                                 # montants des vitrages
        t = i / k
        boite(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, zr - 1.4, 0.18, 3.06, 2.9, "blanc", rot=a1)
    for t in (0.33, 0.66):
        cylindre(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, 0.0, 0.35, zr - 1.75, "beton_gris", n=8)
    cylindre(x1, y1, 0.0, 0.9, zr - 1.6, "beton_gris", n=12)
    cylindre(x1, y1, zr - 1.6, 2.5, 3.4, "blanc", n=20)
    cylindre(x1, y1, zr + 1.8, 2.6, 0.25, "metal", n=20)
    # Tunnel télescopique incliné (trois tronçons emboîtés, de plus en plus étroits).
    L2 = math.hypot(x2 - x1, y2 - y1)
    a2 = math.atan2(y2 - y1, x2 - x1)
    ux, uy = (x2 - x1) / L2, (y2 - y1) / L2
    z1, z2 = zr - 1.3, z_porte - 0.35

    def le_long(t):
        return x1 + ux * L2 * t, y1 + uy * L2 * t, z1 + (z2 - z1) * t

    f = [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (0, 3, 2, 1), (4, 5, 6, 7)]
    for i, (t0, t1, e) in enumerate(((0.07, 0.46, 1.0), (0.43, 0.76, 0.93), (0.73, 0.9, 0.86))):
        sx0, sy0, za = le_long(t0)
        sx1, sy1, zb = le_long(t1)
        w, h = 3.0 * e, 2.75 * e
        coins = [(-w / 2, 0), (w / 2, 0), (w / 2, h), (-w / 2, h)]
        v = []
        for (sx, sy, z) in ((sx0, sy0, za), (sx1, sy1, zb)):
            for (d, hz) in coins:
                v.append((sx - uy * d, sy + ux * d, z + hz))
        maillage("tunnel", v, f, "metal" if i else "blanc")
        # Bandeau vitré des deux côtés, nervures (la première plus sombre : bourrelet).
        for d in (-1, 1):
            vv = []
            for (sx, sy, z) in ((sx0, sy0, za), (sx1, sy1, zb)):
                for hz in (h * 0.42, h * 0.78):
                    vv.append((sx - uy * d * (w / 2 + 0.03), sy + ux * d * (w / 2 + 0.03), z + hz))
            maillage("vitres", [vv[0], vv[2], vv[3], vv[1]], [(0, 1, 2, 3)], "verre_bleu")
        n_ner = max(2, int((t1 - t0) * L2 / 2.2))
        for j in range(n_ner + 1):
            sx, sy, z = le_long(t0 + (t1 - t0) * j / n_ner)
            v = []
            for dx in (-0.08, 0.08):
                for (d, hz) in coins:
                    v.append((sx - uy * d * 1.04 + ux * dx, sy + ux * d * 1.04 + uy * dx, z + hz * 1.03 - 0.04))
            maillage("nervure", v, f, "metal" if j else "bande_sombre")
    # Portique de roulement (à 72 %) : poutre, deux vérins, bogies.
    gx, gy, gz = le_long(0.72)
    boite(gx, gy, gz - 0.55, 0.7, 3.6, 0.55, "metal", rot=a2)
    for d in (-1.35, 1.35):
        lx, ly = gx - uy * d, gy + ux * d
        cylindre(lx, ly, 0.9, 0.22, gz - 1.45, "metal", n=8)
        cylindre(lx, ly, 1.6, 0.3, gz - 2.4, "blanc", n=8)
        boite(lx, ly, 0.35, 1.9, 0.55, 0.55, "bande_sombre", rot=a2)
        for dd in (-0.65, 0.65):
            wx, wy = lx + ux * dd, ly + uy * dd
            for s in (-0.38, 0.38):
                bpy.ops.mesh.primitive_cylinder_add(vertices=12, radius=0.42, depth=0.32,
                                                    location=(wx - uy * s, wy + ux * s, 0.42), rotation=(math.pi / 2, 0, a2))
                finir(bpy.context.object, "bande_sombre")
    # Cabine au bout (plancher au seuil de la porte), soufflet sombre, auvent.
    cxp, cyp = x2 - ux * 1.5, y2 - uy * 1.5
    boite(cxp, cyp, z2 - 0.25, 3.4, 3.9, 3.05, "blanc", rot=a2)
    boite(x2 - ux * 0.05, y2 - uy * 0.05, z2 - 0.1, 0.5, 3.5, 2.75, "bande_sombre", rot=a2)
    boite(x2 + ux * 0.25, y2 + uy * 0.25, z2 + 2.5, 0.9, 3.7, 0.25, "bande_sombre", rot=a2)
    for d in (-1, 1):
        wx, wy = cxp - uy * d * 1.97, cyp + ux * d * 1.97
        boite(wx, wy, z2 + 1.0, 2.2, 0.06, 1.1, "verre_bleu", rot=a2)
    boite(cxp, cyp, z2 + 2.85, 3.0, 3.4, 0.4, "metal", rot=a2)  # groupe de climatisation
    # Escalier de service : de la cabine (côté droit) au sol, rampe.
    d = -2.3
    hx, hy = cxp - uy * d, cyp + ux * d
    hz = z2 - 0.25
    n_m = max(4, int(hz / 0.19))
    for k in range(n_m):
        fr = k / n_m
        px, py = hx - ux * (fr * hz * 1.1), hy - uy * (fr * hz * 1.1)
        boite(px, py, hz * (1 - fr) - 0.05, 0.3, 1.0, 0.05, "metal", rot=a2)
    for s in (-0.5, 0.5):
        p0 = (hx - uy * s, hy + ux * s)
        p1 = (p0[0] - ux * hz * 1.1, p0[1] - uy * hz * 1.1)
        barre((p0[0], p0[1], hz + 1.0), (p1[0], p1[1], 0.9), 0.04, "metal")
        barre((p0[0], p0[1], hz), (p1[0], p1[1], 0.0), 0.05, "metal")


def viaduc(pts, z_de, larg, nom="beton_gris"):
    """Chaussée surélevée sur un tracé [(x, y)] : tablier, garde-corps, piles.
    `z_de(s)` donne la hauteur du dessus selon l'abscisse curviligne."""
    s = [0.0]
    for a, b in zip(pts, pts[1:]):
        s.append(s[-1] + math.dist(a, b))
    nrm = []
    for i in range(len(pts)):
        a, b = pts[max(i - 1, 0)], pts[min(i + 1, len(pts) - 1)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        L = math.hypot(dx, dy) or 1.0
        nrm.append((-dy / L, dx / L))
    v, f = [], []
    prof = [(-larg / 2 - 0.3, -1.1), (-larg / 2 - 0.3, 1.0), (-larg / 2, 1.0), (-larg / 2, 0.0),
            (larg / 2, 0.0), (larg / 2, 1.0), (larg / 2 + 0.3, 1.0), (larg / 2 + 0.3, -1.1)]
    m = len(prof)
    for (x, y), (nx, ny), si in zip(pts, nrm, s):
        z = z_de(si)
        for d, dz in prof:
            v.append((x + nx * d, y + ny * d, z + dz))
    for i in range(len(pts) - 1):
        for j in range(m):
            a, b = i * m + j, i * m + (j + 1) % m
            f.append((a, b, b + m, a + m))
    maillage("viaduc", v, f, nom)
    # Bandes blanches de rive sur le tablier.
    for d in (-larg / 2 + 0.4, larg / 2 - 0.4):
        vv = []
        for (x, y), (nx, ny), si in zip(pts, nrm, s):
            z = z_de(si) + 0.03
            vv += [(x + nx * (d - 0.08), y + ny * (d - 0.08), z), (x + nx * (d + 0.08), y + ny * (d + 0.08), z)]
        maillage("rive", vv, [(2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2) for i in range(len(pts) - 1)], "blanc")
    # Piles tous les ~16 m là où le tablier est assez haut.
    prochain = 8.0
    for (x, y), si in zip(pts, s):
        if si >= prochain:
            prochain = si + 16.0
            z = z_de(si)
            if z > 2.5:
                cylindre(x, y, 0.0, 0.7, z - 1.1, "beton_gris", n=10)


def voute_plate(cx, cy, z0, long_x, demi, haut, nom, n=12):
    """Berceau surbaissé (axe X) : demi-largeur `demi`, flèche `haut`, pignons fermés."""
    v, f = [], []
    for i in range(n + 1):
        t = math.pi * i / n
        for x in (cx - long_x / 2, cx + long_x / 2):
            v.append((x, cy + demi * math.cos(t), z0 + haut * math.sin(t)))
    for i in range(n):
        a = 2 * i
        f.append((a, a + 2, a + 3, a + 1))
    maillage("voute", v, f, nom)
    for x in (cx - long_x / 2, cx + long_x / 2):
        w = [(x, cy + demi * math.cos(math.pi * i / n), z0 + haut * math.sin(math.pi * i / n)) for i in range(n + 1)]
        maillage("pignon", w, [tuple(range(n + 1))], "verre_teal")


def mat_mosaique(nom="mosaique_doree", cases=64):
    """Matériau à mosaïque de carreaux dorés, ocre et bruns (image créée ici)."""
    if nom in _MATS:
        return _MATS[nom]
    import random
    rnd = random.Random(7)
    img = bpy.data.images.new(nom, cases * 4, cases * 4)
    teintes = [(0.78, 0.62, 0.30), (0.66, 0.50, 0.24), (0.86, 0.74, 0.46), (0.56, 0.40, 0.20), (0.92, 0.84, 0.62), (0.47, 0.33, 0.18)]
    px = [0.0] * (cases * 4 * cases * 4 * 4)
    for cy in range(cases):
        for cx in range(cases):
            r, g, b = rnd.choice(teintes)
            for dy in range(4):
                for dx in range(4):
                    joint = dx == 0 or dy == 0
                    k = (((cy * 4 + dy) * cases * 4) + cx * 4 + dx) * 4
                    f = 0.55 if joint else 1.0
                    px[k:k + 4] = [r * f, g * f, b * f, 1.0]
    img.pixels = px
    img.pack()
    m = bpy.data.materials.new(nom)
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = img
    tex.interpolation = "Closest"
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.35
    bsdf.inputs["Metallic"].default_value = 0.45
    _MATS[nom] = m
    return m


def siege_ecair():
    """Siège d'ECAir, boulevard Denis-Sassou-Nguesso, face à l'aérogare
    (empreinte OSM way 478099239, ODbL) : volume en œuf couché habillé d'une
    mosaïque dorée, corps vitré vert d'eau accolé au nord. Allure d'après une
    photo publique (Wikimedia Commons, CC BY-SA), sans logo ni inscription.
    Repère : Y = grand axe (cap du POI), origine = centre de l'empreinte."""
    cx, cy, A, B, H = 2.0, -8.0, 18.0, 25.0, 17.0
    n, etages = 36, 14
    v, f, uv = [], [], []

    def echelle(z):                              # profil d'œuf : bombé, sommet arrondi tronqué
        t = z / H
        return 0.9 + 0.1 * math.sin(math.pi * min(t / 0.45, 1.0) / 2) if t < 0.45 else math.sqrt(max(1.0 - ((t - 0.45) / 0.62) ** 2, 0.0))

    for j in range(etages + 1):
        z = H * j / etages
        sc = echelle(z)
        for i in range(n + 1):
            a = 2 * math.pi * i / n
            v.append((cx + A * sc * math.cos(a), cy + B * sc * math.sin(a), z))
            uv.append((8.0 * i / n, 3.0 * z / H))
    for j in range(etages):
        for i in range(n):
            a = j * (n + 1) + i
            f.append((a, a + 1, a + n + 2, a + n + 1))
    me = bpy.data.meshes.new("ecair")
    me.from_pydata(v, [], f)
    lay = me.uv_layers.new(name="UVMap")
    for poly in me.polygons:
        for li in poly.loop_indices:
            lay.data[li].uv = uv[me.loops[li].vertex_index]
    me.update()
    ob = bpy.data.objects.new("ecair", me)
    bpy.context.scene.collection.objects.link(ob)
    ob.data.materials.append(mat_mosaique())
    # Toit plat au sommet tronqué.
    zt = H
    sc = echelle(zt - 0.01)
    maillage("toit_ecair", [(cx + A * sc * math.cos(2 * math.pi * i / n), cy + B * sc * math.sin(2 * math.pi * i / n), zt) for i in range(n)],
             [tuple(range(n))], "beton_blanc")
    # Bandeaux vitrés (rubans de fenêtres) sur la mosaïque.
    for zb in (4.0, 8.0, 12.0):
        sc = echelle(zb) + 0.004
        w = []
        for i in range(n + 1):
            a = 2 * math.pi * i / n
            for dz in (0.0, 1.1):
                w.append((cx + A * sc * math.cos(a), cy + B * sc * math.sin(a), zb + dz))
        maillage("ruban", w, [(2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1) for i in range(n)], "verre_teal")
    # Corps vitré accolé au nord (entrée), et socle.
    boite(-1.0, 14.0, 0.0, 20.0, 14.0, 19.0, "verre_teal")
    boite(-1.0, 14.0, 19.0, 20.6, 14.6, 0.8, "blanc")
    for x in (-10.8, -4.0, 2.0, 8.8):
        boite(x, 7.0, 0.0, 0.4, 0.4, 19.0, "metal")
    boite(cx, cy, 0.0, 2 * A + 6, 2 * B + 6, 0.3, "beton_gris")


# --- Toiture du bloc central de Maya-Maya (relevée sur la vue aérienne) ---
# Repère de l'aérogare : X vers la ville, Y = axe long au 050°.
BANDE = 17.0                                   # profondeur de la bande avant (m)
COQUES = [-60.0, -40.0, -20.0, 0.5, 21.0, 41.0]  # coutures entre coques (milieu)


def toit_avant(y):
    """Bord avant (côté ville) de la toiture : suit le viaduc des départs."""
    return 68.0 + 0.0011 * y * y


def toit_bande(y, w):
    """Hauteur de la bande avant : w = 0 contre les coques, 1 au bord avant."""
    return 18.7 - 4.4 * w * w


def toiture_maya_maya(fac, ZD):
    """Toiture continue du bloc central (voir aerogare_maya_maya)."""
    xa = lambda y: fac(y) + 22.0                     # sous le flanc du berceau du hall
    xb = lambda y: toit_avant(y) - BANDE + 1.2        # coques jusque sous la bande avant
    nu = 16

    def couture(k, u):                               # couture k en S, u ∈ [0, 1] de l'arrière à l'avant
        return COQUES[k] + 3.0 * math.sin(math.pi * u) - 1.5 * math.sin(2 * math.pi * u)

    def nappe(pts, nom="toit_argent"):
        """Grille de sommets [rangée][colonne] → faces des deux côtés."""
        v, f = [], []
        nr, nc = len(pts), len(pts[0])
        for r in pts:
            v += r
        for i in range(nr - 1):
            for j in range(nc - 1):
                a, b = i * nc + j, (i + 1) * nc + j
                f.append((a, b, b + 1, a + 1))
        ob = maillage("toiture", v, f, nom)
        for poly in ob.data.polygons:                # tôle cintrée : ombrage lisse
            poly.use_smooth = True
        return ob

    def hauteur_coque(v, u, k, n):
        """Coque k sur n : bombée en travers (v), plus haute côté +Y (écailles),
        crête douce dans la longueur (u) ; les lobes d'extrémité se relèvent."""
        z = 17.0 + 1.9 * math.sin(math.pi * v) + 0.9 * v + 0.8 * math.sin(math.pi * u)
        if k == 0:
            z += 7.0 * (1.0 - v) ** 2.4 * (0.35 + 0.65 * math.sin(math.pi * u))
        if k == n - 1:
            z += 6.0 * v ** 2.4 * (0.35 + 0.65 * math.sin(math.pi * u))
        return z

    n = len(COQUES) + 1
    bords = []                                        # bord extérieur des lobes (vitrage dessous)
    for k in range(n):
        lignes = []
        for i in range(nu + 1):
            u = i / nu
            # Lobes : dépassent en Y, surtout au milieu de la profondeur.
            if k == 0:
                y0, y1 = -80.0 - 15.0 * math.sin(math.pi * u), couture(0, u) + 1.4
            elif k == n - 1:
                y0, y1 = couture(k - 1, u), 72.0 + 12.0 * math.sin(math.pi * u) ** 1.5
            else:
                y0, y1 = couture(k - 1, u), couture(k, u) + 1.4   # recouvre la coque suivante
            ym = (y0 + y1) / 2
            x0, x1 = xa(ym), xb(ym)
            x = x0 + (x1 - x0) * u
            ligne = []
            for j in range(9):
                v = j / 8
                ligne.append((x, y0 + (y1 - y0) * v, hauteur_coque(v, u, k, n)))
            lignes.append(ligne)
            if k == 0:
                bords.append(ligne[0])
        nappe(lignes)
        if k == n - 1:
            bords_d = [l[-1] for l in lignes]
        # Fente de lumière courbe au milieu des coques centrales (de X ≈ 2 à 32 m).
        if 0 < k < n - 1:
            pts = []
            for i in range(13):
                t = i / 12
                x = 2.0 + 30.0 * t
                u = (x - xa(COQUES[k - 1])) / (xb(COQUES[k - 1]) - xa(COQUES[k - 1]))
                y = (couture(k - 1, u) + couture(k, u) + 1.4) / 2 + 2.0 * math.sin(math.pi * t)
                z = hauteur_coque(0.5, u, k, n) + 0.12
                pts.append([(x, y - 0.9, z), (x, y + 0.9, z)])
            nappe(pts, "bande_sombre")
    # Vitrage sous les lobes relevés (du sol au bord de la tôle).
    for bord in (bords, bords_d):
        nappe([[(x, y, 0.0) for x, y, _ in bord], [(x, y, z - 0.4) for x, y, z in bord]], "verre_teal")
    # Bande avant longitudinale : redescend vers la ville, couvre le trottoir des départs.
    ys = [-80.0 + 152.0 * i / 40 for i in range(41)]
    lignes = []
    for y in ys:
        xf = toit_avant(y)
        lignes.append([(xf - BANDE + BANDE * w, y, toit_bande(y, w)) for w in (j / 8 for j in range(9))])
    nappe(lignes)
    # Rive du bord avant (liseré clair) et sous-face sombre visible du trottoir.
    nappe([[(toit_avant(y), y, toit_bande(y, 1.0)), (toit_avant(y) + 0.3, y, toit_bande(y, 1.0) - 0.6)] for y in ys], "blanc")
    # Couture entre bande avant et coques (relevé visible du ciel).
    nappe([[(toit_avant(y) - BANDE, y, toit_bande(y, 0.0) - 0.3), (toit_avant(y) - BANDE, y, toit_bande(y, 0.0) + 0.25)] for y in ys], "metal")


def aerogare_maya_maya():
    """Aérogare de Maya-Maya, calée sur l'empreinte OSM (way 1094488819, ODbL),
    les viaducs OSM des départs (ways 786435827/28/29/30, 322956959, 422527046)
    et, pour les volumes, la vue aérienne de développement et les photos
    publiques (rien n'est copié ni tracé : volumes, couleurs et matériaux).
    - Deux niveaux : arrivées au rez-de-chaussée, départs à l'étage (+7 m),
      desservis par la rampe en boucle côté ville (viaduc) ;
    - hall d'embarquement courbe à toit métallique argenté en berceau, façades
      vitrées vert d'eau, longé côté pistes par une jetée basse à toit sombre ;
    - bloc central sous UNE toiture métallique argentée continue (relevée sur la
      vue aérienne) : sept coques transversales qui se chevauchent en écailles,
      coutures en S, une fente de lumière courbe au milieu des cinq coques
      centrales, deux lobes d'extrémité évasés qui se relèvent en pavillon
      au-dessus d'un vitrage ; côté ville, une bande longitudinale qui
      redescend et couvre le trottoir des départs jusqu'au bord du viaduc
      (colonnes à branches posées sur le tablier) ;
    - six passerelles télescopiques ; repères « poste:<modele>:<n> » où le jeu
      pose les avions de ligne et véhicules d'escale détaillés (aire_trafic.py).
    Repère : X = sud-est (ville), Y = axe long au 050°, origine = point du POI."""
    ZD = 7.0                                  # niveau des départs

    def fac(y):                               # bord côté pistes du hall (courbe OSM)
        return -47.0 - 0.00132 * y * y

    def normale(y):                           # vers les pistes
        dx = -0.00264 * y
        n = math.hypot(1.0, dx)
        return (-1.0 / n, dx / n)

    ys = [-123.0 + 246.0 * k / 41 for k in range(42)]
    # 1. Jetée basse côté pistes (salles d'embarquement), toit sombre.
    PJ = 12.0
    yj = [-118.0 + 250.0 * k / 40 for k in range(41)]
    ext = [(fac(y) + normale(y)[0] * PJ, y + normale(y)[1] * PJ) for y in yj]
    prisme(ext + [(fac(y), y) for y in reversed(yj)], 0.0, 9.0, "verre_teal", toit="toit_sombre")
    balayage([((fac(y), y), normale(y)) for y in yj], [(PJ + 0.3, 9.0), (PJ + 0.3, 9.8), (-0.2, 9.8)], "blanc")
    # 2. Hall courbe : façades vitrées, berceau argenté.
    P, H0, H1 = 30.0, 10.0, 19.0
    chemin = [((fac(y), y), normale(y)) for y in ys]

    def profil(n=14):
        pts = [(0.0, 0.0), (0.0, H0)]
        for i in range(1, n + 1):
            t = math.pi * i / n
            pts.append((-P / 2 + P / 2 * math.cos(t), H0 + (H1 - H0) * math.sin(t)))
        pts.append((-P, 0.0))
        return pts

    balayage(chemin, [(0.0, 0.0), (0.0, H0)], "verre_teal")
    balayage(chemin, profil()[1:-1], "toit_argent")
    balayage(chemin, [(-P, H0), (-P, 0.0)], "verre_teal")
    for y in ys[::4]:                         # arcs de rive plus clairs
        (px, py), (nx, ny) = (fac(y), y), normale(y)
        pr = profil()[1:-1]
        for (d0, z0), (d1, z1) in zip(pr, pr[1:]):
            barre((px + nx * d0, py + ny * d0, z0 + 0.15), (px + nx * d1, py + ny * d1, z1 + 0.15), 0.2, "blanc", n=4)
    for y in (ys[0], ys[-1]):                 # pignons vitrés
        (px, py), (nx, ny) = (fac(y), y), normale(y)
        v = [(px + nx * d, py + ny * d, z) for d, z in profil()]
        maillage("pignon", v, [tuple(range(len(v)))], "verre_teal")
    # 3. Bloc central : deux niveaux, berceaux transversaux en gradins.
    contour = [(-22.0, -66.0), (14.0, -66.0), (17.0, -80.0), (56.0, -74.0), (59.0, -40.0), (60.0, 0.0),
               (59.0, 40.0), (57.0, 74.0), (17.0, 84.0), (14.0, 67.0), (-22.0, 67.0)]
    prisme(contour, 0.0, 16.5, "beton_blanc", toit="toit_argent")
    toiture_maya_maya(fac, ZD)
    # Façade côté ville : arrivées (bas), dalle des départs, départs (haut).
    boite(60.5, 0.0, 0.0, 0.8, 146.0, ZD - 0.6, "verre_teal")
    boite(60.8, 0.0, ZD - 0.6, 1.0, 148.0, 1.0, "blanc")
    boite(60.5, 0.0, ZD + 0.4, 0.8, 146.0, 15.0 - ZD - 0.4, "verre_teal")
    for y in range(-72, 74, 6):
        boite(61.0, y, 0.0, 0.3, 0.25, 15.0, "metal")
    # 4. Rampe des départs (tracés OSM) : tablier devant la façade, deux bras.
    def rampe(pts, z0, z1):
        s_tot = sum(math.dist(a, b) for a, b in zip(pts, pts[1:]))
        return lambda s: z0 + (z1 - z0) * min(max(s / s_tot, 0.0), 1.0)

    devant_a = [(73.6, 71.0), (72.3, 66.7), (67.4, 41.4), (65.1, 21.3), (63.7, 0.2), (64.8, -25.8), (67.3, -50.7), (71.6, -67.2), (75.6, -77.5)]
    devant_b = [(82.6, 68.8), (81.7, 65.0), (77.2, 40.9), (74.2, 16.0), (73.4, -5.8), (75.8, -30.4), (79.1, -53.5), (83.3, -71.3), (84.9, -75.1)]
    viaduc(devant_a, lambda s: ZD, 8.5)
    viaduc(devant_b, lambda s: ZD, 8.5)
    bras_ne = [(264.7, 116.3), (256.9, 110.2), (247.6, 104.1), (237.8, 100.3), (225.3, 99.4), (174.0, 98.2), (125.2, 97.6),
               (112.4, 97.2), (106.6, 96.3), (100.6, 95.5), (95.3, 94.6), (91.3, 93.2), (87.3, 90.4), (82.8, 86.4), (78.4, 80.7), (75.8, 76.2), (73.6, 71.0)]
    viaduc(bras_ne, rampe(bras_ne, 0.2, ZD), 8.5)
    bras_ne_b = [(106.6, 96.3), (101.9, 93.8), (97.9, 90.9), (93.7, 86.9), (90.2, 82.6), (87.2, 78.2), (84.3, 73.0), (82.6, 68.8)]
    viaduc(bras_ne_b, lambda s: ZD, 8.0)
    bras_s = [(75.6, -77.5), (76.9, -80.5), (79.2, -84.2), (81.9, -87.3), (86.5, -91.4), (89.1, -92.9), (92.0, -93.9), (99.6, -95.7),
              (107.7, -96.6), (132.7, -98.4), (178.7, -98.3), (208.3, -98.1), (234.3, -98.8), (243.9, -99.4)]
    viaduc(bras_s, rampe(bras_s, ZD, 0.2), 8.5)
    bras_s_b = [(84.9, -75.1), (87.0, -78.9), (90.1, -83.2), (94.1, -86.7), (107.7, -96.6)]
    viaduc(bras_s_b, lambda s: ZD, 8.0)
    # Voie des arrivées au sol, sous le tablier.
    boite(72.0, -3.0, 0.0, 26.0, 150.0, 0.3, "bande_sombre")
    # 5. Colonnes à branches sous le bord avant de la toiture, sur le tablier.
    for y in range(-63, 64, 14):
        x = toit_avant(y) - 4.5
        zt = toit_bande(y, 1.0 - 4.5 / BANDE) - 0.3
        cylindre(x, y, ZD, 0.45, 4.5, "blanc", n=12)
        for dx, dy in ((-3.5, -3.0), (-3.5, 3.0), (3.0, -3.0), (3.0, 3.0)):
            barre((x, y, ZD + 4.3), (x + dx, y + dy, zt + 0.6 * (dx < 0)), 0.18, "blanc", n=6)
    # 6. Passerelles (relevées sur la vue aérienne) et avions à quai.
    portes = [((-66.0, -99.2), (-101.7, -97.7), (-130.7, -104.4)),
              ((-59.2, -59.9), (-98.4, -58.0), (-129.9, -63.2)),
              ((-55.1, -12.8), (-97.0, -7.6), (-130.3, 1.2)),
              ((-61.7, 50.8), (-100.4, 53.3), (-132.1, 44.6)),
              ((-70.4, 115.1), (-106.1, 117.9), (-123.4, 129.6)),
              ((-86.4, 128.5), (-96.2, 172.0), (-120.6, 214.2))]
    for racine, rot, bout in portes:
        passerelle(racine, rot, bout)
    # Avions : porte avant gauche (4,6 m derrière le nez) contre la cabine ;
    # escales en cours (repoussage, bagages, plein, groupe de parc).
    escales = {0: ("repoussage", "gpu", "soute_av"), 2: ("gpu", "soute_av", "soute_ar", "plein"), 3: ("gpu", "soute_ar")}
    for i, escale in escales.items():
        _, rot, bout = portes[i]
        nx, ny = normale(bout[1])
        cap = math.atan2(-ny, -nx)            # nez vers l'aérogare
        ca, sa = math.cos(cap), math.sin(cap)
        cx = bout[0] - ca * (19.0 - 4.6) - (-sa) * 2.45
        cy = bout[1] - sa * (19.0 - 4.6) - ca * 2.45
        avion_ligne(cx, cy, cap, escale=escale)
    # Poste éloigné (vue aérienne) : turbopropulseur régional, bus de piste.
    avion_ligne(-144.7, -162.2, 0.0, "regional", escale=("gpu", "soute_g", "bus"))
    poser("follow_me", -128.0, -186.0, math.pi / 2)


def cathedrale_sacre_coeur():
    """Cathédrale du Sacré-Cœur (Poto-Poto), d'après photos : façade en brique
    à deux tours carrées (panneaux ajourés blancs, horloges, balustrades
    blanches), pignon central, petite flèche blanche ; nef 57 × 27 m (OSM).
    Entrée côté −Y."""
    y0 = -28.0
    boite(0, 2, 0, 20, 56, 13, "brique")
    toit_pignon(0, 2, 13, 21, 57, 6, "tuiles_rouges")
    for sx in (-1, 1):  # tours de façade
        boite(sx * 9, y0, 0, 8, 8, 21, "brique")
        boite(sx * 9, y0 - 4.05, 9, 4.5, 0.2, 9, "blanc")       # panneau ajouré
        boite(sx * 9, y0, 21, 8.6, 8.6, 1.2, "blanc")           # balustrade
    boite(0, y0, 0, 10, 4, 15, "brique")                        # corps central
    toit_pignon(0, y0, 15, 10.5, 4.5, 5, "brique")              # pignon
    boite(0, y0 + 3, 20, 3.5, 3.5, 6, "brique")
    cylindre(0, y0 + 3, 26, 1.9, 13, "blanc", n=8, r_haut=0.2)  # flèche
    boite(0, y0 + 3, 39, 0.3, 0.3, 2.5, "metal")


def mausolee_marien_ngouabi():
    """Esplanade dallée rose, bâtiment blanc allongé, toit sombre à deux dômes."""
    boite(0, 0, 0, 60, 70, 0.4, "dalle_rose")
    boite(0, 0, 0.4, 19, 41, 7.0, "beton_blanc")
    for y in (-10.0, 10.0):
        bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=12, radius=1, location=(0, y, 7.4))
        s = bpy.context.object
        s.scale = (9.0, 10.5, 4.5)
        finir(s, "toit_sombre")
    boite(0, -26, 0.4, 14, 6, 0.6, "dalle_rose")  # emmarchement


def memorial_savorgnan_de_brazza():
    """Bâtiment néoclassique en marbre blanc, portique à colonnes, statue de 6 m."""
    boite(0, 0, 0, 36, 38, 2.0, "marbre")
    boite(0, 2, 2, 30, 26, 11, "marbre")
    toit_pignon(0, 2, 13, 31, 27, 3.5, "marbre")
    for k in range(8):
        x = -12.25 + k * 3.5
        cylindre(x, -14.5, 2, 0.7, 10, "marbre", n=12)
    boite(0, -14.5, 12, 30, 4, 1.2, "marbre")                 # entablement
    boite(0, -32, 0, 4, 4, 3.0, "marbre")                     # piédestal
    cylindre(0, -32, 3, 0.9, 6.0, "bronze", n=12)             # statue (silhouette)


def stade_massamba_debat():
    """Stade ovale (empreinte OSM 228 × 216 m) : pelouse, piste rouge, gradins
    en secteurs de couleurs (rouge, bleu, jaune, vert — vus du ciel), grande
    tribune couverte d'un toit blanc côté Ouest."""
    boite(0, 0, 0, 68, 105, 0.15, "pelouse")
    anneau_ellipse(42, 62, 50, 70, 0.1, 0.1, 64, "piste")
    couleurs = ["siege_rouge", "siege_bleu", "siege_jaune", "siege_vert"]
    n = 48
    for i in range(n):
        t0, t1 = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        a0, b0, a1, b1, z1 = 52, 72, 104, 112, 22
        p = lambda a, b, t, z: (a * math.sin(t), b * math.cos(t), z)
        v = [p(a0, b0, t0, 1.5), p(a0, b0, t1, 1.5), p(a1, b1, t1, z1), p(a1, b1, t0, z1),
             p(a1, b1, t1, 0), p(a1, b1, t0, 0)]
        f = [(0, 1, 2, 3), (3, 2, 4, 5)]
        coul = couleurs[(i // 3) % 4]
        ob = maillage("secteur", v, f, coul)
        ob.data.materials.append(mat("beton_gris"))
        ob.data.polygons[1].material_index = 1
    # Tribune couverte (Ouest) : toit blanc en porte-à-faux sur poteaux.
    v = [(-112, -60, 26), (-112, 60, 26), (-70, 60, 30), (-70, -60, 30)]
    maillage("toit_tribune", v, [(0, 1, 2, 3), (3, 2, 1, 0)], "blanc")
    for y in (-55, -27, 0, 27, 55):
        boite(-110, y, 0, 1.4, 1.4, 26, "beton_gris")


def gare_pointe_noire():
    """Gare coloniale : corps de 69 × 21 m à étage, toit de tuiles, tour d'horloge."""
    boite(0, 0, 0, 21, 69, 9, "creme")
    toit_pignon(0, 0, 9, 22.5, 70, 4.5, "tuiles_rouges")
    boite(0, 0, 0, 12, 14, 17, "creme")
    toit_pignon(0, 0, 17, 13, 15, 4, "tuiles_rouges")
    boite(11, 0, 0, 3, 50, 4, "creme")  # marquise


def tourner(obs, angle_deg):
    """Tourne un groupe d'objets autour de l'origine (axe Z), sens trigonométrique."""
    a = math.radians(angle_deg)
    c, s = math.cos(a), math.sin(a)
    for ob in obs:
        x, y, z = ob.location
        ob.location = (x * c - y * s, x * s + y * c, z)
        ob.rotation_euler[2] += a


def aerogare_agostinho_neto():
    """Aérogare de Pointe-Noire (empreinte OSM 92 × 144 m, tournée de 14°) :
    hall vitré bas, grand toit plat débordant en tôle claire, tour de contrôle
    à côté. Création originale d'après l'empreinte et l'allure générale."""
    avant = set(bpy.context.scene.objects)
    boite(0, 0, 0, 80, 132, 9, "verre_bleu")
    boite(0, 0, 9, 92, 144, 1.2, "toit_argent")
    boite(0, 0, 10.2, 40, 70, 4, "creme")          # étage technique central
    boite(-44, 0, 0, 6, 120, 4, "creme")            # passerelle côté aire
    for y in range(-60, 61, 20):
        boite(48, y, 0, 1.0, 1.0, 9, "blanc")        # poteaux de l'auvent côté ville
    tourner([o for o in bpy.context.scene.objects if o not in avant], 14)


def hotel_de_ville_pnr():
    """Hôtel de ville (point OSM) : bâtiment administratif blanc à étages,
    galerie à arcades au rez-de-chaussée, corps central plus haut avec horloge."""
    boite(0, 0, 0, 56, 18, 11, "blanc")
    for x in range(-24, 25, 6):
        boite(x, -9.4, 0, 1.2, 1.0, 4.5, "creme")  # piliers de la galerie
    boite(0, -1, 0, 14, 21, 17, "creme")
    boite(0, -1, 17, 6, 6, 6, "blanc")              # campanile
    cylindre(0, -4.2, 19.5, 1.4, 0.3, "bande_sombre")
    boite(0, -1, 23, 6.6, 6.6, 0.6, "tuiles_rouges")


def stade_franco_anselmi():
    """Stade municipal (point OSM) : pelouse, piste, deux tribunes couvertes
    le long du terrain, petits gradins aux virages."""
    boite(0, 0, 0, 68, 105, 0.15, "pelouse")
    anneau_ellipse(40, 60, 47, 67, 0.1, 0.1, 48, "piste")
    for cote in (-1, 1):
        boite(cote * 58, 0, 0, 14, 100, 6 + (cote > 0) * 4, "beton_gris")
        v = [(cote * 50, -50, 12), (cote * 50, 50, 12), (cote * 66, 50, 15), (cote * 66, -50, 15)]
        maillage("toit_tribune", v, [(0, 1, 2, 3), (3, 2, 1, 0)], "blanc")
    for cote in (-1, 1):
        boite(0, cote * 74, 0, 70, 8, 4, "siege_bleu")


def raffinerie_coraf():
    """Raffinerie CORAF (zone OSM 630 × 910 m) : bacs de stockage blancs,
    colonne de distillation, torchère, sur une dalle de béton."""
    boite(0, 0, 0, 260, 320, 0.3, "beton_gris")
    for i, (x, y, r) in enumerate([(-80, -100, 22), (-30, -100, 22), (20, -100, 22), (-80, -40, 18), (-30, -40, 18),
                                   (20, -40, 18), (-80, 30, 26), (-20, 30, 26)]):
        cylindre(x, y, 0, r, 14 if r < 25 else 17, "blanc")
    cylindre(80, 60, 0, 3.5, 48, "metal")              # colonne
    cylindre(95, 70, 0, 2.5, 36, "metal")
    boite(88, 40, 0, 30, 14, 12, "metal")              # unité
    cylindre(110, 120, 0, 0.8, 60, "metal")            # torchère
    cylindre(110, 120, 60, 1.6, 2, "bande_sombre")


def grues_port_pnr():
    """Trois portiques à conteneurs du port (repère du port, création originale) :
    pieds, poutre horizontale en porte-à-faux vers la mer (Ouest), cabine."""
    for k, y in enumerate((-60, 0, 60)):
        coul = "siege_bleu" if k != 1 else "siege_jaune"
        for dx in (-9, 9):
            for dy in (-6, 6):
                boite(dx, y + dy, 0, 1.6, 1.6, 34, coul)
        boite(-14, y, 34, 70, 3, 3, coul)               # flèche (vers l'ouest)
        boite(6, y, 37, 10, 7, 6, coul)                 # machinerie
        boite(-2, y - 3.5, 28, 3, 2.5, 3, "blanc")      # cabine


MONUMENTS = {
    "aerogare-agostinho-neto": aerogare_agostinho_neto,
    "hotel-de-ville-pnr": hotel_de_ville_pnr,
    "stade-franco-anselmi": stade_franco_anselmi,
    "raffinerie-coraf": raffinerie_coraf,
    "grues-port-pnr": grues_port_pnr,
    "tour-nabemba": tour_nabemba,
    "basilique-sainte-anne": basilique_sainte_anne,
    "mausolee-marien-ngouabi": mausolee_marien_ngouabi,
    "memorial-savorgnan-de-brazza": memorial_savorgnan_de_brazza,
    "stade-massamba-debat": stade_massamba_debat,
    "tours-jumelles": tours_jumelles,
    "pont-du-15-aout": pont_du_15_aout,
    "aerogare-maya-maya": aerogare_maya_maya,
    "siege-ecair": siege_ecair,
    "cathedrale-sacre-coeur": cathedrale_sacre_coeur,
    "gare-pointe-noire": gare_pointe_noire,
}


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    noms = argv or list(MONUMENTS)
    os.makedirs(SORTIE, exist_ok=True)
    for nom in noms:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        _MATS.clear()
        _POSES.clear()
        MONUMENTS[nom]()
        bpy.ops.object.select_all(action="SELECT")
        path = os.path.normpath(os.path.join(SORTIE, f"{nom}.glb"))
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
        nf = sum(len(o.data.polygons) for o in bpy.context.scene.objects if o.type == "MESH")
        print(f"monument {nom} : {nf} faces → {path} ({os.path.getsize(path) // 1024} Ko)")


main()
