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


def aerogare_maya_maya():
    """Aérogare de Maya-Maya (empreinte OSM 251 × 134 m, axe au 050°, parallèle
    à la piste ; tracé avec les pistes en −X puis retourné : pistes en +X dans
    le fichier exporté). D'après photos aériennes (références) :
    - façade côté pistes en verre vert d'eau, bombée vers l'extérieur, rayée de
      lisses horizontales, qui s'arrondit autour de l'extrémité −Y ;
    - au-dessus, un auvent blanc continu en fort débord ;
    - derrière, un grand volume de toiture argentée en berceaux successifs
      perpendiculaires à la façade (silhouette ondulée), avec verrières ;
    - quatre passerelles fixes obliques vers l'aire de trafic, rotondes et
      tunnels télescopiques ; jetée basse prolongeant l'aérogare côté −Y ;
    - côté ville, viaduc d'accès surélevé."""
    X_PISTE, X_VILLE = -35.0, 55.0
    Y_NORD, Y_ARC = 115.0, -70.0
    R = (X_VILLE - X_PISTE) / 2                      # demi-largeur : extrémité arrondie
    C = (X_PISTE + R, Y_ARC)
    # Chemin de la façade en plan : droite côté pistes puis demi-cercle autour de −Y.
    chemin = []
    for k in range(19):
        chemin.append(((X_PISTE, Y_NORD - (Y_NORD - Y_ARC) * k / 18), (-1.0, 0.0)))
    for k in range(1, 25):
        t = math.pi + math.pi * k / 24
        chemin.append(((C[0] + R * math.cos(t), C[1] + R * math.sin(t)), (math.cos(t), math.sin(t))))
    H = 16.0                                          # hauteur du vitrage

    def bombe(z):                                     # débord du verre à la hauteur z
        return 4.5 * math.sin(0.5 * math.pi * z / H)

    # Hall (volume intérieur opaque, en retrait du verre).
    interieur = [(p[0] - n[0] * 1.0, p[1] - n[1] * 1.0) for p, n in chemin] + [(X_VILLE - 1.0, Y_NORD)]
    prisme(interieur, 0, H + 1, "beton_blanc")
    balayage(chemin, [(bombe(H * j / 8), H * j / 8) for j in range(9)], "verre_teal")
    for j in range(1, 8):                             # lisses horizontales
        z = H * j / 8
        d = bombe(z) + 0.12
        balayage(chemin, [(d, z - 0.18), (d + 0.12, z), (d, z + 0.18)], "metal")
    # Auvent : bandeau de rive blanc en débord, puis dalle de toiture.
    balayage(chemin, [(bombe(H) - 0.5, H), (8.0, H + 0.6), (8.5, H + 2.6), (bombe(H) - 0.5, H + 3.0)], "blanc")
    rive = [(p[0] + n[0] * 8.0, p[1] + n[1] * 8.0) for p, n in chemin] + [(X_VILLE + 8.0, Y_NORD)]
    prisme(rive, H + 2.0, H + 2.8, "toit_argent")
    # Grand volume de toiture : berceaux argentés perpendiculaires à la façade.
    nb, y0, y1 = 6, -82.0, 108.0
    larg = (y1 - y0) / nb
    for k in range(nb):
        y = y0 + larg * (k + 0.5)
        voute_fermee(14.0, y, H + 2.0, 72.0, larg / 2 - 0.2, "toit_argent")
        boite(14.0, y, H + 2.0 + larg / 2 - 1.2, 54.0, 3.0, 1.6, "verre_teal")     # verrière de faîtage
        for x in (-22.1, 50.1):                                                    # oculus des pignons
            boite(x, y, H + 4.0, 0.6, larg * 0.45, 6.0, "verre_teal")
    # Passerelles : couloir fixe oblique, rotonde, tunnel télescopique.
    for y in (-40.0, 0.0, 40.0, 80.0):
        dx, dy = -math.cos(math.radians(40)), -math.sin(math.radians(40))
        x0 = X_PISTE - bombe(6.0)
        cx, cy = x0 + dx * 12, y + dy * 12
        boite(cx, cy, 5.0, 24.0, 3.2, 3.2, "verre_teal", rot=math.atan2(dy, dx))
        boite(cx, cy, 8.2, 24.6, 3.8, 0.5, "blanc", rot=math.atan2(dy, dx))
        rx, ry = x0 + dx * 24, y + dy * 24
        cylindre(rx, ry, 0, 2.2, 8.6, "blanc", n=16)
        boite(rx - 10, ry, 4.4, 20.0, 3.4, 3.4, "blanc")
        cylindre(rx - 19, ry, 0, 0.5, 4.4, "beton_gris", n=8)
    # Jetée basse prolongeant l'aérogare côté −Y (vitrée côté pistes).
    boite(-27.0, -152.0, 0, 26.0, 80.0, 9.0, "beton_blanc")
    boite(-40.3, -152.0, 2.0, 0.6, 78.0, 5.0, "verre_teal")
    boite(-27.0, -152.0, 9.0, 30.0, 84.0, 0.8, "toit_argent")
    for y in (-135.0, -170.0):
        boite(-50.0, y, 4.0, 18.0, 3.2, 3.4, "blanc")
        cylindre(-58.0, y, 0, 0.5, 4.0, "beton_gris", n=8)
    # Côté ville : viaduc d'accès surélevé sur piles.
    boite(X_VILLE + 14.0, 20.0, 7.0, 14.0, 170.0, 1.2, "beton_gris")
    boite(X_VILLE + 7.5, 20.0, 8.2, 0.5, 170.0, 1.1, "blanc")
    for k in range(9):
        cylindre(X_VILLE + 14.0, -65.0 + k * 21.25, 0, 0.8, 7.0, "beton_gris", n=10)
    # Construit avec les pistes en −X ; dans le jeu, les pistes sont du côté +X
    # du repère monument (vérifié en capture) : demi-tour autour du centre.
    for ob in bpy.context.scene.objects:
        ob.matrix_world = mathutils.Matrix.Rotation(math.pi, 4, "Z") @ ob.matrix_world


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
        MONUMENTS[nom]()
        bpy.ops.object.select_all(action="SELECT")
        path = os.path.normpath(os.path.join(SORTIE, f"{nom}.glb"))
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
        nf = sum(len(o.data.polygons) for o in bpy.context.scene.objects if o.type == "MESH")
        print(f"monument {nom} : {nf} faces → {path} ({os.path.getsize(path) // 1024} Ko)")


main()
