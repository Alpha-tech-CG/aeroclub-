"""Blender : Cessna 172 vu de l'extérieur → GLB distribuable.

    blender -b --factory-startup --python tools/blender/exterieur_c172.py

Sortie : assets/aircraft/C172/exterieur.glb

Modélisé par nous à partir des cotes publiques du C172S : longueur 8,28 m,
envergure 11,0 m, hauteur 2,72 m, corde 1,63 m (emplanture) / 1,13 m (bout),
profil NACA 2412, dièdre 1,7°, voie 2,53 m, empattement 1,65 m, hélice
Ø 1,93 m à 0,29 m du sol, plan fixe de 3,45 m d'envergure. Aucun maillage,
plan ni texture tiers ; livrée à nous, immatriculation fictive.

Repère : celui de l'avion du jeu exprimé dans Blender — X droite, Y avant,
Z haut, origine au centre de gravité, roues au sol à Z = −1,5 m (l'export
glTF Y-haut donne le repère du jeu : nez vers −Z).

Pièces animées (origine sur la charnière, voir assets/aircraft/C172/modele.toml) :
aileron_g, aileron_d, profondeur_g, profondeur_d, direction, helice,
helice_lente, helice_rapide.
"""

import math
import os

import bmesh
import bpy
from mathutils import Vector

SORTIE = os.path.join(os.path.dirname(__file__), "..", "..", "assets", "aircraft", "C172")
IMMATRICULATION = "TN-APV"  # fictive (Académie de Pilotage Virtuelle)
Z_SOL = -1.5

COUL = {
    "peinture": ((0.93, 0.94, 0.95), 0.28, 0.0),
    "bleu": ((0.03, 0.22, 0.52), 0.30, 0.0),
    "noir_bande": ((0.03, 0.03, 0.04), 0.30, 0.0),
    "vitre": ((0.03, 0.045, 0.06), 0.04, 0.0),
    "metal": ((0.72, 0.73, 0.75), 0.22, 1.0),
    "acier": ((0.45, 0.46, 0.48), 0.45, 0.8),
    "pneu": ((0.025, 0.025, 0.028), 0.9, 0.0),
    "noir": ((0.03, 0.03, 0.035), 0.6, 0.0),
    "helice": ((0.05, 0.05, 0.055), 0.4, 0.2),
    "blanc_pale": ((0.9, 0.9, 0.9), 0.4, 0.0),
    "rouge": ((0.75, 0.05, 0.04), 0.3, 0.0),
}
# Matériaux semi-transparents (disques de l'hélice qui tourne) : couleur, alpha.
FLOU = {
    "flou_lent": ((0.05, 0.05, 0.055), 0.40),
    "flou_rapide": ((0.05, 0.05, 0.055), 0.14),
    "flou_bout": ((0.9, 0.9, 0.9), 0.18),
}
_M = {}


def mat(nom):
    if nom in _M:
        return _M[nom]
    m = bpy.data.materials.new(nom)
    if m.node_tree is None:
        m.use_nodes = True
    b = m.node_tree.nodes.get("Principled BSDF")
    if nom in FLOU:
        (r, g, bl), alpha = FLOU[nom]
        b.inputs["Base Color"].default_value = (r, g, bl, 1)
        b.inputs["Alpha"].default_value = alpha
        b.inputs["Roughness"].default_value = 0.6
        for attr, val in (("surface_render_method", "BLENDED"), ("blend_method", "BLEND")):
            if hasattr(m, attr):
                try:
                    setattr(m, attr, val)
                except TypeError:
                    pass
    else:
        (r, g, bl), rough, metal = COUL[nom]
        b.inputs["Base Color"].default_value = (r, g, bl, 1)
        b.inputs["Roughness"].default_value = rough
        b.inputs["Metallic"].default_value = metal
    _M[nom] = m
    return m


def objet(nom, bm, pivot=(0.0, 0.0, 0.0), materiaux=("peinture",), lisse=True, angle_vif=35.0):
    """Crée l'objet `nom` depuis un bmesh en coordonnées avion ; son origine est
    placée sur `pivot` (charnière des gouvernes, axe de l'hélice)."""
    p = Vector(pivot)
    for v in bm.verts:
        v.co -= p
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    # Nom distinct de celui de l'objet : le jeu retrouve les pièces animées par
    # le nom du nœud, et ne doit pas tomber aussi sur son maillage.
    me = bpy.data.meshes.new(nom + "_maillage")
    bm.to_mesh(me)
    bm.free()
    for n in materiaux:
        me.materials.append(mat(n))
    for poly in me.polygons:
        poly.use_smooth = lisse
    if lisse and hasattr(me, "set_sharp_from_angle"):
        me.set_sharp_from_angle(angle=math.radians(angle_vif))
    ob = bpy.data.objects.new(nom, me)
    ob.location = p
    bpy.context.scene.collection.objects.link(ob)
    return ob


def loft(bm, sections, fermer=True, boucher=True):
    """Relie des sections (listes de points de même longueur, en boucle)."""
    rangs = [[bm.verts.new(Vector(p)) for p in s] for s in sections]
    n = len(sections[0])
    faces = []
    for a, b in zip(rangs, rangs[1:]):
        for i in range(n if fermer else n - 1):
            j = (i + 1) % n
            faces.append(bm.faces.new((a[i], a[j], b[j], b[i])))
    if boucher:
        for r in (rangs[0], rangs[-1]):
            if len({tuple(round(c, 5) for c in v.co) for v in r}) > 2:
                faces.append(bm.faces.new(r))
    return faces


def couper(bm, point, normale):
    """Ajoute une arête le long d'un plan (pour des bords de vitres et de
    bandes nets, sans escalier)."""
    geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
    bmesh.ops.bisect_plane(bm, geom=geom, plane_co=Vector(point), plane_no=Vector(normale).normalized(), dist=1e-5)


def catmull(p0, p1, p2, p3, t):
    return 0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (-p0 + 3 * p1 - 3 * p2 + p3) * t**3)


# ---------------------------------------------------------------------------
# Fuselage
# ---------------------------------------------------------------------------
# (y, largeur, bas, haut, exposant, retrait du haut) du capot à la queue.
# Hauteurs au-dessus du sol (Z + 1,5) : dessus du capot 1,53 → 1,63 m, ventre
# de cabine 0,62 m, toit 2,0 m (sous l'aile), poutre de queue qui s'affine vers
# 1,2 – 1,45 m. Flancs de cabine rentrants vers le haut (« retrait »).
STATIONS = [
    (2.29, 0.74, -0.66, 0.00, 2.4, 0.00),
    (2.22, 0.88, -0.71, 0.06, 2.7, 0.00),
    (1.85, 0.99, -0.78, 0.10, 3.0, 0.00),
    (1.40, 1.06, -0.84, 0.12, 3.2, 0.02),
    (1.04, 1.10, -0.87, 0.13, 3.4, 0.05),
    (0.94, 1.10, -0.875, 0.15, 3.4, 0.06),
    (0.70, 1.11, -0.88, 0.35, 3.4, 0.11),
    (0.45, 1.12, -0.88, 0.50, 3.6, 0.15),
    (-0.40, 1.12, -0.88, 0.50, 3.6, 0.15),
    (-1.00, 1.08, -0.84, 0.50, 3.6, 0.15),
    (-1.20, 1.03, -0.78, 0.49, 3.4, 0.15),
    (-1.55, 0.93, -0.68, 0.38, 3.0, 0.12),
    (-1.95, 0.80, -0.60, 0.26, 2.8, 0.08),
    (-2.80, 0.60, -0.50, 0.17, 2.6, 0.04),
    (-3.60, 0.44, -0.43, 0.09, 2.4, 0.00),
    (-4.40, 0.30, -0.37, 0.02, 2.3, 0.00),
    (-5.00, 0.20, -0.33, -0.03, 2.2, 0.00),
    (-5.35, 0.10, -0.28, -0.07, 2.0, 0.00),
    (-5.46, 0.02, -0.20, -0.14, 2.0, 0.00),
]
N_TOUR = 72


def section_fuselage(y, w, zb, zt, expo, retrait, n=N_TOUR):
    zc, h = (zt + zb) / 2.0, (zt - zb) / 2.0
    pts = []
    for i in range(n):
        a = 2 * math.pi * i / n
        c, s = math.cos(a), math.sin(a)
        x = w / 2 * math.copysign(abs(c) ** (2 / expo), c)
        dz = math.copysign(abs(s) ** (2 / expo), s)
        if dz > 0:
            x *= 1.0 - retrait * dz**1.5
        pts.append((x, y, zc + h * dz))
    return pts


def station(y):
    """Paramètres du fuselage interpolés à l'abscisse y."""
    for a, b in zip(STATIONS, STATIONS[1:]):
        if b[0] <= y <= a[0]:
            t = (a[0] - y) / (a[0] - b[0])
            return [a[i] + (b[i] - a[i]) * t for i in range(6)]
    return list(STATIONS[-1])


def fuselage():
    sections = []
    n = len(STATIONS)
    for i in range(n - 1):
        p = [STATIONS[max(i - 1, 0)], STATIONS[i], STATIONS[i + 1], STATIONS[min(i + 2, n - 1)]]
        for k in range(10):
            t = k / 10
            v = [catmull(p[0][j], p[1][j], p[2][j], p[3][j], t) for j in range(6)]
            # Pas de dépassement entre deux stations (courbes monotones).
            v = [min(max(v[j], min(p[1][j], p[2][j])), max(p[1][j], p[2][j])) for j in range(6)]
            sections.append(section_fuselage(*v))
    sections.append(section_fuselage(*STATIONS[-1]))
    bm = bmesh.new()
    loft(bm, sections)

    # --- Découpes nettes : vitres et bandes. ---
    pente = -0.055  # les bandes montent vers la queue
    bandes = [(-0.47, -0.36, 1), (-0.325, -0.295, 2)]  # (z bas, z haut à y = 0, matériau)
    for y in (0.40, 0.33, -0.50, -0.58, -1.27, -1.93, 0.955):
        couper(bm, (0, y, 0), (0, 1, 0))
    for z in (-0.10, 0.43, 0.41):
        couper(bm, (0, 0, z), (0, 0, 1))
    # Bas du pare-brise sur les côtés : descend du capot vers le montant de porte.
    couper(bm, (0, 0.955, 0.155), (0, -0.40, 1))
    # Bord arrière de la vitre arrière : incliné (trapèze).
    n_ar = (0, 0.44, 0.27)
    couper(bm, (0, -1.24, 0.41), n_ar)
    for z0, z1, _ in bandes:
        for z in (z0, z1):
            couper(bm, (0, 0, z), (0, -pente, 1))
    bm.faces.ensure_lookup_table()
    bm.normal_update()

    for f in bm.faces:
        c = f.calc_center_median()
        x, y, z = c
        nrm = f.normal
        flanc = abs(x) > 0.25 and abs(nrm.x) > 0.45
        bas_pb = 0.155 - 0.40 * (0.955 - y)
        devant_bord_ar = (Vector((0, y, z)) - Vector((0, -1.24, 0.41))).dot(Vector(n_ar)) > 0
        vitre = (
            # Pare-brise (il enveloppe les côtés jusqu'au montant de porte).
            (0.40 < y < 0.955 and z > bas_pb and z > 0.0)
            # Vitre de porte.
            or (flanc and -0.50 < y < 0.33 and -0.10 < z < 0.43)
            # Vitre arrière latérale, en trapèze.
            or (flanc and -1.40 < y < -0.58 and -0.10 < z < 0.41 and devant_bord_ar)
            # Lunette arrière inclinée, derrière l'aile.
            or (-1.93 < y < -1.27 and abs(nrm.z) > 0.55 and z > 0.2 and abs(x) < 0.34)
        )
        if vitre:
            f.material_index = 3
            continue
        if abs(nrm.x) > 0.35 and -5.3 < y < 2.15:
            zb = z - pente * y
            for z0, z1, m in bandes:
                if z0 < zb < z1:
                    f.material_index = m
    objet("fuselage", bm, materiaux=("peinture", "bleu", "noir_bande", "vitre"), angle_vif=50.0)

    # Face avant du capot : deux entrées d'air de part et d'autre du cône, une
    # prise basse, le phare ; pot d'échappement dessous.
    def disque(c, rx, rz, nom, materiau, ep=0.012):
        bm = bmesh.new()
        loft(bm, [[(c[0] + rx * math.cos(2 * math.pi * i / 24), y, c[2] + rz * math.sin(2 * math.pi * i / 24)) for i in range(24)] for y in (c[1] + ep, c[1] - ep)])
        objet(nom, bm, materiaux=(materiau,))

    for sx, cote_n in ((-1, "g"), (1, "d")):
        disque((sx * 0.22, 2.29, -0.17), 0.10, 0.075, f"entree_air_{cote_n}", "noir")
    disque((0.0, 2.29, -0.52), 0.15, 0.05, "prise_basse", "noir")
    disque((-0.24, 2.285, -0.50), 0.04, 0.04, "phare_capot", "metal")
    barre((0.20, 1.80, -0.76), (0.22, 1.66, -0.93), 0.05, 0.05, "echappement", ("acier",))


# ---------------------------------------------------------------------------
# Surfaces portantes
# ---------------------------------------------------------------------------
def profil(x, epaisseur, cambrure=0.0, p=0.4):
    """NACA 4 chiffres : (z extrados, z intrados) à l'abscisse x ∈ [0, 1]."""
    yt = 5 * epaisseur * (0.2969 * math.sqrt(max(x, 0.0)) - 0.1260 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1036 * x**4)
    if cambrure > 0:
        yc = cambrure / p**2 * (2 * p * x - x * x) if x < p else cambrure / (1 - p) ** 2 * ((1 - 2 * p) + 2 * p * x - x * x)
    else:
        yc = 0.0
    return yc + yt, yc - yt


def abscisses(f0, f1, n):
    """Abscisses resserrées vers le bord d'attaque (cosinus)."""
    if f0 == 0.0:
        return [f1 * (1 - math.cos(math.pi * k / (2 * n))) for k in range(n + 1)]
    return [f0 + (f1 - f0) * k / n for k in range(n + 1)]


def section_profil(le, te, f0, f1, epaisseur, cambrure, place, n=12):
    """Boucle fermée d'un morceau de profil entre les fractions de corde f0 et
    f1. `place(y, e)` donne le point 3D pour une position y le long de la
    corde et une hauteur e."""
    corde = le - te
    xs = abscisses(f0, f1, n)
    haut = [(x, profil(x, epaisseur, cambrure)[0]) for x in xs]
    bas = [(x, profil(x, epaisseur, cambrure)[1]) for x in reversed(xs)]
    # Au bord d'attaque, extrados et intrados se rejoignent : un seul point.
    pts = haut + bas[:-1] if f0 == 0.0 else haut + bas
    return [place(le - x * corde, z * corde) for x, z in pts]


DIEDRE = math.radians(1.73)
# Hauteur de la ligne de corde à l'emplanture : intrados à 2,0 m du sol.
Z_AILE = 0.57
# (x, bord d'attaque, bord de fuite) : corde constante jusqu'à 2,54 m, puis
# effilement ; saumon arrondi et légèrement tombant.
AILE = [(0.0, 0.45, -1.175), (2.54, 0.45, -1.175), (5.36, 0.31, -0.82), (5.47, 0.27, -0.76), (5.53, 0.17, -0.62)]
CHARNIERE = 0.74


def bords_aile(x):
    for (xa, la, ta), (xb, lb, tb) in zip(AILE, AILE[1:]):
        if xa <= x <= xb:
            t = (x - xa) / (xb - xa)
            return la + (lb - la) * t, ta + (tb - ta) * t
    return AILE[-1][1], AILE[-1][2]


def z_aile(x):
    z = Z_AILE + max(0.0, x - 0.56) * math.tan(DIEDRE)
    return z - 0.45 * max(0.0, x - 5.36)  # saumon tombant


def aile(s):
    """Demi-aile gauche (s = −1) ou droite (s = +1) : partie fixe, volet, aileron."""

    def morceau(f0, f1, pieces):
        secs = []
        for x in pieces:
            le, te = bords_aile(x)
            ep = 0.12 - 0.03 * max(0.0, (x - 2.54) / 2.9)
            z0 = z_aile(x)
            secs.append(section_profil(le, te, f0, f1, ep, 0.02, lambda y, e, x=x, z0=z0: (s * x, y, z0 + e)))
        return secs

    cote = "g" if s < 0 else "d"
    # Partie fixe (la section centrale passe au-dessus de la cabine).
    bm = bmesh.new()
    loft(bm, morceau(0.0, CHARNIERE, [0.0, 0.56, 1.5, 2.54, 3.4, 4.3, 5.2, 5.36, 5.47, 5.53]))
    loft(bm, morceau(CHARNIERE, 1.0, [5.24, 5.36, 5.47, 5.53]))
    objet(f"aile_{cote}", bm)
    # Volet (fixe dans le jeu) : de la cabine à 2,95 m.
    bm = bmesh.new()
    loft(bm, morceau(CHARNIERE, 1.0, [0.0, 0.56, 1.5, 2.54, 2.95]))
    objet(f"volet_{cote}", bm)
    # Aileron : de 3,0 à 5,2 m.
    bm = bmesh.new()
    loft(bm, morceau(CHARNIERE, 1.0, [3.0, 4.1, 5.2]))
    le, te = bords_aile(4.1)
    objet(f"aileron_{cote}", bm, pivot=(s * 4.1, le - CHARNIERE * (le - te), z_aile(4.1)))


def empennage():
    # Plan fixe (3,45 m) bas sur la poutre de queue + gouverne de profondeur.
    y_ch = -5.22
    z = -0.17
    for s, cote in ((-1, "g"), (1, "d")):
        st = [(0.0, -4.50, -5.63), (1.62, -4.70, -5.52), (1.725, -4.80, -5.46)]
        fixe, gouv = [], []
        for x, le, te in st:
            f_h = (le - y_ch) / (le - te)
            pl = lambda y, e, x=x: (s * x, y, z + e)
            fixe.append(section_profil(le, te, 0.0, f_h, 0.09, 0.0, pl))
            gouv.append(section_profil(le, te, f_h, 1.0, 0.09, 0.0, pl))
        bm = bmesh.new()
        loft(bm, fixe)
        objet(f"stabilisateur_{cote}", bm)
        bm = bmesh.new()
        loft(bm, gouv)
        objet(f"profondeur_{cote}", bm, pivot=(s * 0.86, y_ch, z))

    # Dérive en flèche avec arête dorsale ; direction à charnière verticale.
    y_ch = -5.30
    # (z, bord d'attaque, bord de fuite)
    st = [(-0.05, -3.35, -5.70), (0.10, -3.95, -5.70), (0.30, -4.25, -5.70), (1.17, -5.00, -5.62), (1.22, -5.08, -5.57)]
    fixe = []
    for zz, le, te in st:
        f_h = (le - y_ch) / (le - te)
        ep = 0.10 if zz > 0.2 else 0.05
        fixe.append(section_profil(le, te, 0.0, f_h, ep, 0.0, lambda y, e, zz=zz: (e, y, zz)))
    bm = bmesh.new()
    loft(bm, fixe)
    bandes_derive(bm)
    objet("derive", bm, materiaux=("peinture", "bleu", "noir_bande"))

    # Direction : du bas de la poutre au sommet de la dérive.
    gouv = []
    for zz, te, ep in [(-0.30, -5.66, 0.030), (0.0, -5.70, 0.034), (0.30, -5.70, 0.034), (1.17, -5.62, 0.022), (1.22, -5.57, 0.018)]:
        gouv.append([(-ep, y_ch, zz), (0.0, y_ch + ep * 0.8, zz), (ep, y_ch, zz), (ep * 0.5, (y_ch + te) / 2, zz), (0.0, te, zz), (-ep * 0.5, (y_ch + te) / 2, zz)])
    bm = bmesh.new()
    loft(bm, gouv)
    bandes_derive(bm)
    objet("direction", bm, pivot=(0.0, y_ch, 0.5), materiaux=("peinture", "bleu", "noir_bande"))
    # Feu anticollision au sommet de la dérive.
    ellipsoide((0.0, -5.27, 1.25), (0.035, 0.05, 0.04), "feu_derive", "rouge")


def bandes_derive(bm):
    """Deux bandes obliques sur la dérive (rappel de celles du fuselage)."""
    pente = 0.30
    lignes = [(0.42, 0.56, 1), (0.62, 0.66, 2)]  # z à y = −5, matériau
    for z0, z1, _ in lignes:
        for zz in (z0, z1):
            couper(bm, (0, -5.0, zz), (0, -pente, 1))
    bm.faces.ensure_lookup_table()
    bm.normal_update()
    for f in bm.faces:
        c = f.calc_center_median()
        zb = c.z - pente * (c.y + 5.0)
        for z0, z1, m in lignes:
            if z0 < zb < z1 and abs(f.normal.x) > 0.5:
                f.material_index = m


# ---------------------------------------------------------------------------
# Hauban, train, hélice
# ---------------------------------------------------------------------------
def barre(a, b, l, e, nom, materiaux, n=12, l2=None, e2=None):
    """Barre de section elliptique (l × e), éventuellement effilée, de a à b."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    u = d.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = Vector((1, 0, 0))
    u.normalize()
    v = u.cross(d)
    secs = []
    for p, ll, ee in ((a, l, e), (b, l2 or l, e2 or e)):
        secs.append([tuple(p + u * (ll / 2) * math.cos(2 * math.pi * i / n) + v * (ee / 2) * math.sin(2 * math.pi * i / n)) for i in range(n)])
    bm = bmesh.new()
    loft(bm, secs)
    return objet(nom, bm, materiaux=materiaux)


def ellipsoide(c, r, nom, materiau, nu=24, nv=14, pointe=1.0):
    """Ellipsoïde ; `pointe` > 1 étire l'arrière (carénage en goutte)."""
    bm = bmesh.new()
    secs = []
    for j in range(1, nv):
        t = math.pi * j / nv - math.pi / 2
        dy = math.sin(t)
        ry = r[1] * (pointe if dy < 0 else 1.0)
        k = math.cos(t)
        if dy < 0 and pointe > 1.0:
            k = k ** 1.4  # arrière plus effilé
        secs.append([(c[0] + r[0] * k * math.cos(2 * math.pi * i / nu), c[1] + ry * dy, c[2] + r[2] * k * math.sin(2 * math.pi * i / nu)) for i in range(nu)])
    loft(bm, secs)
    return objet(nom, bm, materiaux=(materiau,))


def roue(c, r, larg, nom):
    """Pneu (tore aplati) + jante, axe X."""
    bm = bmesh.new()
    secs = []
    n, m = 28, 12
    rp = larg / 2  # rayon du boudin
    for i in range(n):
        a = 2 * math.pi * i / n
        ring = []
        for j in range(m):
            b = 2 * math.pi * j / m
            rr = r - rp + rp * math.cos(b)
            ring.append((c[0] + larg / 2 * math.sin(b), c[1] + rr * math.cos(a), c[2] + rr * math.sin(a)))
        secs.append(ring)
    secs.append(secs[0])
    loft(bm, secs, boucher=False)
    objet(f"pneu_{nom}", bm, materiaux=("pneu",))
    rj = r - 2 * rp + 0.02
    bm = bmesh.new()
    loft(bm, [[(c[0] + s * larg * 0.40, c[1] + rj * math.cos(2 * math.pi * i / 18), c[2] + rj * math.sin(2 * math.pi * i / 18)) for i in range(18)] for s in (-1, 1)])
    objet(f"jante_{nom}", bm, materiaux=("metal",))


def train():
    # Atterrisseurs principaux : jambes tubulaires effilées, roues carénées.
    for s, cote in ((-1, "g"), (1, "d")):
        rc = (s * 1.265, -0.50, Z_SOL + 0.22)
        barre((s * 0.40, -0.50, -0.83), (s * 1.17, -0.50, rc[2] + 0.05), 0.10, 0.075, f"jambe_{cote}", ("peinture",), l2=0.07, e2=0.05)
        roue(rc, 0.22, 0.15, cote)
        # Carénage en goutte : avant rond, arrière effilé, bas du pneu visible.
        ellipsoide((rc[0], rc[1] + 0.06, rc[2] + 0.115), (0.115, 0.34, 0.215), f"carenage_{cote}", "peinture", pointe=1.9)
        # Marchepied sur la jambe.
        barre((s * 0.62, -0.42, -0.955), (s * 0.82, -0.42, -0.955), 0.10, 0.012, f"marchepied_{cote}", ("noir",))
    # Train avant : amortisseur chromé, compas, fourche, roue nue.
    rc = (0.0, 1.15, Z_SOL + 0.18)
    barre((0.0, 1.10, -0.84), (0.0, 1.12, rc[2] + 0.33), 0.075, 0.075, "fut_avant", ("peinture",))
    barre((0.0, 1.12, rc[2] + 0.33), (0.0, 1.13, rc[2] + 0.22), 0.045, 0.045, "tige_avant", ("metal",))
    for sx in (-1, 1):
        barre((sx * 0.075, 1.13, rc[2] + 0.22), (sx * 0.075, 1.15, rc[2]), 0.03, 0.05, f"fourche_{'g' if sx < 0 else 'd'}", ("acier",))
    barre((-0.09, 1.13, rc[2] + 0.22), (0.09, 1.13, rc[2] + 0.22), 0.05, 0.05, "fourche_haut", ("acier",))
    barre((0.0, 1.06, rc[2] + 0.36), (0.0, 0.98, rc[2] + 0.22), 0.02, 0.03, "compas_avant", ("acier",))
    roue(rc, 0.18, 0.12, "avant")
    # Haubans d'aile (profil aplati) : du bas de la cabine au milieu de l'aile.
    for s, cote in ((-1, "g"), (1, "d")):
        haut = (s * 2.62, -0.10, z_aile(2.62) - 0.075)
        barre((s * 0.52, 0.22, -0.80), haut, 0.17, 0.055, f"hauban_{cote}", ("peinture",), l2=0.14, e2=0.045)
        # Carénages des attaches.
        ellipsoide((s * 0.53, 0.22, -0.80), (0.05, 0.13, 0.05), f"attache_hauban_bas_{cote}", "peinture")
        ellipsoide(haut, (0.06, 0.13, 0.035), f"attache_hauban_haut_{cote}", "peinture")


def helice():
    """Deux pales vrillées ; origine sur l'axe (y = 2,34 ; z = −0,245)."""
    axe = Vector((0.0, 2.34, -0.245))
    R = 0.965
    bm = bmesh.new()
    for s in (1, -1):
        secs = []
        for k in range(10):
            f = k / 9
            r = 0.12 + (R - 0.12) * f
            corde = 0.10 + 0.07 * math.sin(math.pi * min(f * 1.25, 1.0)) if f < 0.97 else 0.07
            calage = math.radians(42 - 28 * f)
            pts = []
            for x, z in [(-0.5, 0.0), (-0.3, 0.07), (0.1, 0.08), (0.5, 0.0), (0.1, -0.03), (-0.3, -0.03)]:
                u, w = x * corde, z * corde
                xx = u * math.cos(calage) - w * math.sin(calage)
                yy = u * math.sin(calage) + w * math.cos(calage)
                pts.append((axe.x + s * xx, axe.y + yy, axe.z + s * r))
            secs.append(pts)
        loft(bm, secs)
    # Bouts de pales clairs (au-delà de 0,87 m).
    couper(bm, (0, 0, axe.z + 0.87), (0, 0, 1))
    couper(bm, (0, 0, axe.z - 0.87), (0, 0, 1))
    bm.faces.ensure_lookup_table()
    for f in bm.faces:
        if abs(f.calc_center_median().z - axe.z) > 0.87:
            f.material_index = 1
    objet("helice", bm, pivot=tuple(axe), materiaux=("helice", "blanc_pale"), lisse=False)
    # Hélice qui tourne : disques flous (le jeu montre l'un ou l'autre selon le régime).
    for nom, m in (("helice_lente", "flou_lent"), ("helice_rapide", "flou_rapide")):
        bm = bmesh.new()
        n = 56
        anneaux = [0.20, 0.90, R]
        rangs = [[bm.verts.new((axe.x + r * math.cos(2 * math.pi * i / n), axe.y, axe.z + r * math.sin(2 * math.pi * i / n))) for i in range(n)] for r in anneaux]
        for k, (a, b) in enumerate(zip(rangs, rangs[1:])):
            for i in range(n):
                j = (i + 1) % n
                f = bm.faces.new((a[i], a[j], b[j], b[i]))
                f.material_index = k
        objet(nom, bm, pivot=tuple(axe), materiaux=(m, "flou_bout"), lisse=False)
    # Cône d'hélice poli, pointu (fixe : identique qu'il tourne ou non).
    bm = bmesh.new()
    secs = []
    for y, r in [(2.59, 0.004), (2.57, 0.035), (2.53, 0.085), (2.47, 0.135), (2.40, 0.170), (2.33, 0.190), (2.285, 0.195)]:
        secs.append([(r * math.cos(2 * math.pi * i / 28), y, axe.z + r * math.sin(2 * math.pi * i / 28)) for i in range(28)])
    loft(bm, secs)
    objet("cone_helice", bm, materiaux=("metal",))


def antennes():
    # Deux antennes COM en fouet sur le toit, inclinées vers l'arrière.
    for sx in (-0.28, 0.28):
        barre((sx, -0.45, 0.70), (sx, -0.75, 1.18), 0.014, 0.014, f"antenne_com_{sx > 0:d}", ("peinture",), l2=0.006, e2=0.006)
    barre((0.0, -2.6, -0.52), (0.0, -2.70, -0.64), 0.04, 0.008, "antenne_xpdr", ("noir",))
    # Tube Pitot sous l'aile gauche.
    barre((-2.2, 0.20, z_aile(2.2) - 0.08), (-2.2, 0.20, z_aile(2.2) - 0.16), 0.02, 0.012, "pitot_mat", ("metal",))
    barre((-2.2, 0.17, z_aile(2.2) - 0.16), (-2.2, 0.36, z_aile(2.2) - 0.16), 0.016, 0.016, "pitot", ("metal",))


def immatriculation():
    """Lettres sur les flancs de la poutre de queue (texte converti en maillage)."""
    try:
        for s in (-1, 1):
            cu = bpy.data.curves.new(f"immat_{s}", type="FONT")
            cu.body = IMMATRICULATION
            cu.size = 0.30
            cu.align_x = "CENTER"
            cu.align_y = "CENTER"
            cu.extrude = 0.002
            ob = bpy.data.objects.new(f"immat_tmp_{s}", cu)
            bpy.context.scene.collection.objects.link(ob)
            y = -2.75
            w = station(y)[1] / 2
            # La poutre s'affine vers l'arrière : le texte suit son flanc.
            fuite = math.atan((station(y + 0.6)[1] - station(y - 0.6)[1]) / 2 / 1.2)
            ob.location = (s * (w + 0.004), y, -0.12)
            # Texte dans le plan Y-Z, lisible de l'extérieur de chaque côté.
            ob.rotation_euler = (math.radians(90), 0, s * (math.radians(90) - fuite))
            bpy.context.view_layer.update()
            dg = bpy.context.evaluated_depsgraph_get()
            me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg))
            me.transform(ob.matrix_world)
            bpy.data.objects.remove(ob)
            me.materials.append(mat("bleu"))
            o2 = bpy.data.objects.new("immatriculation_" + ("g" if s < 0 else "d"), me)
            bpy.context.scene.collection.objects.link(o2)
    except Exception as e:  # pas de police disponible : on s'en passe
        print("immatriculation ignorée :", e)


def construire():
    fuselage()
    aile(-1)
    aile(1)
    empennage()
    train()
    helice()
    antennes()
    immatriculation()


def exporter(nom):
    bpy.ops.object.select_all(action="SELECT")
    path = os.path.normpath(os.path.join(SORTIE, nom))
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
    nf = sum(len(o.data.polygons) for o in bpy.context.scene.objects if o.type == "MESH")
    print(f"{nom} : {nf} faces -> {path} ({os.path.getsize(path) // 1024} Ko)")


bpy.ops.wm.read_factory_settings(use_empty=True)
_M.clear()
construire()
exporter("exterieur.glb")
