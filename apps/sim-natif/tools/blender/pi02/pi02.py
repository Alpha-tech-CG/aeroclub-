"""Diam's PI 02 « Mamba » : monomoteur rapide de l'Académie, dessin original.

    blender -b --factory-startup -P tools/blender/pi02/pi02.py -- [--rendu DOSSIER] [--pas-d-export]

Un hybride de deux familles d'avions, sans reprendre aucun des deux :
- du chasseur embarqué à aile en W (années 1940) : l'aile en « mouette
  inversée » (panneau intérieur qui plonge, coude où se fixe le train,
  panneau extérieur qui remonte), le long capot rond, la grande hélice
  tripale, la livrée bleu marine ;
- des avions d'affaires et de tourisme à moteur à pistons ou turbines :
  la cabine quatre places à pare-brise galbé et vitres latérales, les
  hublots ronds, l'empennage en T avec son obus, le train tricycle et les
  filets de couleur.

Repère (celui de tools/blender/c172) : X droite, Y avant, Z haut, origine au
centre de gravité, roues au sol à Z = Z_SOL. L'export glTF (Y haut) donne le
repère du jeu : nez vers −Z. Toutes les formes sont calculées ici (aucun
plan, maillage ni texture tiers) : distribuable.
"""
import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector

ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(ICI, "..", "c172"))
sys.path.insert(0, ICI)

import commun  # noqa: E402
from commun import barre, boucle_profil, ellipsoide, grille, loft, objet, orienter, pchip, revolution  # noqa: E402

SORTIE = os.path.normpath(os.path.join(ICI, "..", "..", "..", "assets", "aircraft", "PI02"))
IMMATRICULATION = "TN-2743"
Z_SOL = -1.45

# Livrée : bleu marine (« peinture », peinture usée du jeu), filets or et blanc.
commun.MATERIAUX.update({
    "peinture": ((0.006, 0.013, 0.042), 0.28, 0.0, {"vernis": 0.6}),
    "blanc_livree": ((0.80, 0.81, 0.82), 0.22, 0.0, {"vernis": 1.0}),
    "or": ((0.62, 0.40, 0.10), 0.30, 0.6, {"vernis": 1.0}),
    "bout_helice": ((0.70, 0.46, 0.08), 0.35, 0.0, {}),
    "lettres": ((0.80, 0.81, 0.82), 0.22, 0.0, {"vernis": 1.0}),
    # Plexiglas teinté, transparent : on voit la cabine à travers.
    "vitre": ((0.020, 0.030, 0.040), 0.03, 0.0, {"vernis": 1.0, "alpha": 0.32}),
})

# ---------------------------------------------------------------------------
# Fuselage : coupes super-ellipses le long de Y.
# (Y, dessus z, dessous z, demi-largeur, exposant dessus, exposant dessous)
# ---------------------------------------------------------------------------
STATIONS = [
    (3.96, 0.60, -0.36, 0.47, 2.0, 2.0),
    (3.88, 0.66, -0.43, 0.53, 2.0, 2.0),
    (3.70, 0.70, -0.48, 0.58, 2.05, 2.05),
    (3.30, 0.72, -0.52, 0.61, 2.15, 2.2),
    (2.70, 0.73, -0.55, 0.63, 2.3, 2.4),
    (2.10, 0.74, -0.57, 0.64, 2.4, 2.6),
    (1.80, 0.84, -0.58, 0.645, 2.4, 2.8),
    (1.45, 1.12, -0.59, 0.65, 2.7, 3.0),
    (1.05, 1.27, -0.60, 0.65, 3.3, 3.0),
    (0.40, 1.29, -0.60, 0.65, 3.4, 3.0),
    (-0.40, 1.25, -0.58, 0.64, 3.2, 3.0),
    (-1.20, 1.10, -0.50, 0.59, 2.8, 2.8),
    (-2.00, 0.90, -0.36, 0.49, 2.4, 2.6),
    (-3.00, 0.71, -0.16, 0.34, 2.3, 2.4),
    (-4.00, 0.59, 0.03, 0.21, 2.2, 2.2),
    (-4.70, 0.54, 0.14, 0.12, 2.1, 2.1),
    (-5.02, 0.50, 0.24, 0.05, 2.0, 2.0),
    (-5.10, 0.42, 0.33, 0.01, 2.0, 2.0),
]
Y_NEZ, Y_QUEUE = STATIONS[0][0], STATIONS[-1][0]
_ys = [-s[0] for s in STATIONS]  # croissant pour pchip
_haut = pchip(_ys, [s[1] for s in STATIONS])
_bas = pchip(_ys, [s[2] for s in STATIONS])
_larg = pchip(_ys, [s[3] for s in STATIONS])
_et = pchip(_ys, [s[4] for s in STATIONS])
_eb = pchip(_ys, [s[5] for s in STATIONS])
NA = 96


def coupe(Y):
    return _haut(-Y), _bas(-Y), _larg(-Y), _et(-Y), _eb(-Y)


def S(Y, a, off=0.0):
    """Point de la peau (a = 0 flanc droit, π/2 dessus), décalé de `off` vers l'extérieur."""
    zt, zb, w, et, eb = coupe(Y)
    zc, h = (zt + zb) / 2, (zt - zb) / 2
    c, s = math.cos(a), math.sin(a)
    e = et if s > 0 else eb
    p = Vector((w * math.copysign(abs(c) ** (2 / e), c), Y, zc + h * math.copysign(abs(s) ** (2 / e), s)))
    if off:
        p += N(Y, a) * off
    return p


def centre(Y):
    zt, zb = _haut(-Y), _bas(-Y)
    return (zt + zb) / 2


def N(Y, a):
    e = 1e-4
    du = S(Y, a + e) - S(Y, a - e)
    dv = S(Y + e, a) - S(Y - e, a)
    n = du.cross(dv)
    p = S(Y, a)
    if n.dot(Vector((p.x, 0, p.z - centre(Y)))) < 0:
        n = -n
    return n.normalized()


def a_cote(Y, z, s=1):
    zt, zb, w, et, eb = coupe(Y)
    zc, h = (zt + zb) / 2, (zt - zb) / 2
    dz = max(-0.999, min(0.999, (z - zc) / h))
    e = et if dz > 0 else eb
    a = math.asin(math.copysign(abs(dz) ** (e / 2), dz))
    return a if s > 0 else math.pi - a


def dehors_fuselage(c):
    return Vector((c.x, 0, c.z - centre(max(min(c.y, Y_NEZ), Y_QUEUE))))


Y_COUPE_CAPOT = 1.95  # en avant : le capot, visible depuis la place pilote


def peau():
    """Deux pièces : le capot (vu aussi depuis la cabine, par-dessus
    l'auvent) et le reste du fuselage (masqué en vue cockpit, l'habitacle le
    remplace)."""
    objs = []
    for nom, y0, y1 in (("nez_pi02", Y_NEZ, Y_COUPE_CAPOT), ("fuselage", Y_COUPE_CAPOT, Y_QUEUE)):
        bm = bmesh.new()
        ys = []
        y = y0
        while y > y1:
            ys.append(y)
            # Maillage fin le long de la cabine : bords des ouvertures nets.
            y -= 0.06 if y > 3.5 or y < -4.6 else (0.025 if -1.7 < y < 1.96 else 0.12)
        ys.append(y1)
        na = NA if nom == "nez_pi02" else NA_CABINE
        ang = [2 * math.pi * i / na for i in range(na)]
        rangs = [[bm.verts.new(S(Y, a)) for a in ang] for Y in ys]
        for k in range(len(ys) - 1):
            for i in range(na):
                j = (i + 1) % na
                # Percée sous chaque vitre (bord caché par le cadre).
                if nom == "fuselage" and dans_vitrage((ys[k] + ys[k + 1]) / 2, ang[i] + math.pi / na, MARGE_TROU):
                    continue
                bm.faces.new((rangs[k][i], rangs[k][j], rangs[k + 1][j], rangs[k + 1][i]))
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
        if y1 == Y_QUEUE:
            bm.faces.new(rangs[-1][::-1])
        orienter(bm, dehors_fuselage)
        objs.append(objet(nom, bm, mats=("peinture",), angle=50.0))
    return objs


def tache(nom, point, contour, mats, k=5):
    """Pièce mince posée sur une surface : `contour` = boucle de paramètres
    (u, v) ; `point(u, v)` donne le point 3D. Rangées concentriques depuis le
    centre du contour (rien ne déborde du bord)."""
    bm = bmesh.new()
    cu = sum(p[0] for p in contour) / len(contour)
    cv = sum(p[1] for p in contour) / len(contour)
    centre_v = bm.verts.new(point(cu, cv))
    rangs = []
    for j in range(1, k + 1):
        t = j / k
        rangs.append([bm.verts.new(point(cu + (u - cu) * t, cv + (v - cv) * t)) for u, v in contour])
    n = len(contour)
    for i in range(n):
        bm.faces.new((centre_v, rangs[0][i], rangs[0][(i + 1) % n]))
    grille(bm, rangs, fermer_u=True)
    return bm


def rect_arrondi(u0, u1, v0, v1, r, n=6, k=12):
    """Rectangle à coins arrondis ; chaque côté droit est coupé en `k`
    segments (il épouse la courbure du fuselage au lieu de passer dessous)."""
    coins = []
    for cu, cv, a0 in ((u1 - r, v1 - r, 0), (u0 + r, v1 - r, 90), (u0 + r, v0 + r, 180), (u1 - r, v0 + r, 270)):
        coins.append([(cu + r * math.cos(math.radians(a0 + 90 * i / n)), cv + r * math.sin(math.radians(a0 + 90 * i / n))) for i in range(n + 1)])
    pts = []
    for c, suivant in zip(coins, coins[1:] + coins[:1]):
        pts += c
        (ua, va), (ub, vb) = c[-1], suivant[0]
        pts += [(ua + (ub - ua) * j / k, va + (vb - va) * j / k) for j in range(1, k)]
    return pts


def ellipse(cu, cv, ru, rv, n=28):
    return [(cu + ru * math.cos(2 * math.pi * i / n), cv + rv * math.sin(2 * math.pi * i / n)) for i in range(n)]


def sur_flanc(s, off):
    return lambda Y, z: S(Y, a_cote(Y, z, s), off)


# Fenêtres latérales rectangulaires (Y avant, Y arrière, z bas, z haut),
# coins à peine arrondis : porte avant, place arrière, deux fenêtres de cabine.
FENETRES = (
    ("vitre_avant", (0.50, 1.34, 0.64, 1.12)),
    ("vitre_arriere", (-0.50, 0.30, 0.64, 1.15)),
    ("vitre_cabine", (-1.08, -0.66, 0.64, 1.08)),
    ("vitre_fond", (-1.52, -1.20, 0.62, 0.97)),
)
HUBLOTS = ()
RAYON_COIN = 0.045
NA_CABINE = 144
# La peau est percée à cette distance en retrait du bord de la vitre ; le
# cadre (CADRE_DEDANS vers l'intérieur, CADRE_DEHORS vers l'extérieur) cache
# le bord en escalier.
MARGE_TROU = 0.016
CADRE_DEDANS, CADRE_DEHORS = 0.034, 0.010


def dans_rect(Y, z, y0, y1, z0, z1, r=RAYON_COIN, m=0.0):
    y0, y1, z0, z1, r = y0 + m, y1 - m, z0 + m, z1 - m, max(r - m, 0.002)
    if not (y0 < Y < y1 and z0 < z < z1):
        return False
    cy = min(max(Y, y0 + r), y1 - r)
    cz = min(max(z, z0 + r), z1 - r)
    return (Y - cy) ** 2 + (z - cz) ** 2 <= r * r


def dans_vitrage(Y, a, m=0.0):
    """Vrai si (Y, a) est sous une vitre (rentrée de m)."""
    a = a % (2 * math.pi)
    da = m / 0.65
    if PB_A0 + da < a < PB_A1 - da and haut_pare_brise(a) + m < Y < bas_pare_brise(a) - m:
        return True
    if abs(math.cos(a)) < 0.15:
        return False
    z = S(Y, a).z
    return any(dans_rect(Y, z, y0, y1, z0, z1, m=m) for _, (y0, y1, z0, z1) in FENETRES)


def contour_pare_brise(m=0.0, n=20):
    """Contour (Y, a) du pare-brise, rentré de m (m < 0 : agrandi)."""
    da = m / 0.65
    a0, a1 = PB_A0 + da, PB_A1 - da
    pts = [(bas_pare_brise(a0 + (a1 - a0) * i / n) - m, a0 + (a1 - a0) * i / n) for i in range(n + 1)]
    pts += [(haut_pare_brise(a1 - (a1 - a0) * i / n) + m, a1 - (a1 - a0) * i / n) for i in range(1, n)]
    return pts


def cadre(nom, point, dedans, dehors, mat="noir"):
    """Cadre entre deux contours de même nombre de points."""
    bm = bmesh.new()
    r1 = [bm.verts.new(point(u, v)) for u, v in dedans]
    r2 = [bm.verts.new(point(u, v)) for u, v in dehors]
    grille(bm, [r1, r2], fermer_u=True)
    orienter(bm, dehors_fuselage)
    return objet(nom, bm, mats=(mat,), lisse=False)


# Le pare-brise enveloppe le dessus entre ces angles (0 : flanc droit) : ses
# coins bas restent au niveau de l'auvent.
PB_A0, PB_A1 = math.radians(36), math.radians(144)


def bas_pare_brise(a):
    """Y du bas du pare-brise à l'angle a (PB_A0 à PB_A1)."""
    return 1.88 - 0.10 * math.sin(math.pi * (a - PB_A0) / (PB_A1 - PB_A0))


def haut_pare_brise(a):
    """Y du haut du pare-brise : il s'arrête au bord du toit (toit plein
    au-dessus des sièges, comme les avions d'affaires de cette famille)."""
    return 1.36 + 0.04 * math.sin(math.pi * (a - PB_A0) / (PB_A1 - PB_A0))


# Montant central (deux glaces) : demi-largeur en angle autour du dessus.
MONTANT_DA = 0.035


def vitrages():
    objs = []
    # Pare-brise galbé d'un seul tenant : il enveloppe le dessus entre les
    # montants (paramètres : Y, angle autour du fuselage).
    def pb(Y, a):
        return S(Y, a, 0.004)

    bm = tache("pare_brise", pb, contour_pare_brise(-0.004), ("vitre",), k=6)
    orienter(bm, dehors_fuselage)
    objs.append(objet("pare_brise", bm, mats=("vitre",), angle=60.0))
    objs.append(cadre("cadre_pare_brise", lambda Y, a: S(Y, a, 0.006), contour_pare_brise(CADRE_DEDANS), contour_pare_brise(-CADRE_DEHORS)))
    # Montant central peint entre les deux glaces.
    a0, a1 = math.pi / 2 - MONTANT_DA, math.pi / 2 + MONTANT_DA
    bm = tache("montant", lambda Y, a: S(Y, a, 0.007),
               [(bas_pare_brise(math.pi / 2) + 0.01, a0), (bas_pare_brise(math.pi / 2) + 0.01, a1),
                (haut_pare_brise(math.pi / 2) - 0.01, a1), (haut_pare_brise(math.pi / 2) - 0.01, a0)], ("peinture",))
    orienter(bm, dehors_fuselage)
    objs.append(objet("montant_pare_brise", bm, mats=("peinture",), angle=60.0))
    # Cadre du pare-brise (joint sombre un peu plus grand, dessous).
    for s, cote in ((1, "d"), (-1, "g")):
        f = sur_flanc(s, 0.004)
        # Deux vitres latérales (porte avant, place arrière), coins arrondis.
        g = sur_flanc(s, 0.006)
        for nom, (y0, y1, z0, z1) in FENETRES:
            e = 0.004
            bm = tache(nom, f, rect_arrondi(y0 - e, y1 + e, z0 - e, z1 + e, RAYON_COIN + e), ("vitre",))
            orienter(bm, dehors_fuselage)
            objs.append(objet(f"{nom}_{cote}", bm, mats=("vitre",), angle=60.0))
            m, o = CADRE_DEDANS, CADRE_DEHORS
            objs.append(cadre(f"cadre_{nom}_{cote}", g, rect_arrondi(y0 + m, y1 - m, z0 + m, z1 - m, max(RAYON_COIN - m, 0.006)),
                              rect_arrondi(y0 - o, y1 + o, z0 - o, z1 + o, RAYON_COIN + o)))
        # Hublots ronds de la soute arrière.
        for k, (yc, zc, rh) in enumerate(HUBLOTS):
            bm = tache("hublot", f, ellipse(yc, zc, rh, rh), ("vitre",))
            orienter(bm, dehors_fuselage)
            objs.append(objet(f"hublot{k}_{cote}", bm, mats=("vitre",), angle=60.0))
        # Joint de porte (cabine, côté droit seulement : porte des passagers).
        if s > 0:
            g = sur_flanc(s, 0.0035)
            pts = rect_arrondi(-0.60, 0.36, -0.22, 1.21, 0.10, n=5, k=24)
            bm = bmesh.new()
            # Ruban le long du contour (largeur 1,2 cm).
            ext = [g(u, v) for u, v in pts]
            cu = sum(u for u, _ in pts) / len(pts)
            cv = sum(v for _, v in pts) / len(pts)
            inte = [g(u + (cu - u) * 0.02, v + (cv - v) * 0.02) for u, v in pts]
            r1 = [bm.verts.new(p) for p in ext]
            r2 = [bm.verts.new(p) for p in inte]
            grille(bm, [r1, r2], fermer_u=True)
            orienter(bm, dehors_fuselage)
            objs.append(objet("joint_porte", bm, mats=("joint",), lisse=False))
    return objs


def filets():
    """Filets de livrée : or (large) et blanc (fin) du capot à la queue, qui
    suivent la mi-hauteur du flanc puis remontent vers l'empennage."""
    objs = []
    def z_filet(Y):
        zt, zb = _haut(-Y), _bas(-Y)
        k = min(max((1.9 - Y) / 1.2, 0.0), 1.0)
        base = zb + (zt - zb) * 0.40
        return base if Y > 1.9 else (zb + 0.55 * (min(zt, 0.75) - zb)) * k + base * (1 - k)

    for s, cote in ((1, "d"), (-1, "g")):
        f = sur_flanc(s, 0.003)
        for nom, mat_, dz, demi in (("filet_or", "or", 0.0, 0.035), ("filet_blanc", "blanc_livree", 0.065, 0.012)):
            bm = bmesh.new()
            ys = [3.86 - i * 0.08 for i in range(int((3.86 + 4.85) / 0.08))]
            r1 = [bm.verts.new(f(Y, z_filet(Y) + dz - demi)) for Y in ys]
            r2 = [bm.verts.new(f(Y, z_filet(Y) + dz + demi)) for Y in ys]
            grille(bm, [r1, r2])
            orienter(bm, dehors_fuselage)
            objs.append(objet(f"{nom}_{cote}", bm, mats=(mat_,)))
    return objs


def immatriculation():
    objs = []
    y_c, z_c, taille = -2.55, 0.30, 0.30
    for s, cote in ((1, "d"), (-1, "g")):
        cu = bpy.data.curves.new(f"immat_{cote}", type="FONT")
        cu.body = IMMATRICULATION
        cu.size = taille
        cu.align_x = "CENTER"
        cu.align_y = "CENTER"
        cu.resolution_u = 4
        ob = bpy.data.objects.new(f"immat_tmp_{cote}", cu)
        bpy.context.scene.collection.objects.link(ob)
        bpy.context.view_layer.update()
        dg = bpy.context.evaluated_depsgraph_get()
        me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg))
        bpy.data.objects.remove(ob)
        bm = bmesh.new()
        bm.from_mesh(me)
        bpy.data.meshes.remove(me)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        bmesh.ops.subdivide_edges(bm, edges=[e for e in bm.edges if e.calc_length() > 0.04], cuts=2, use_grid_fill=True)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        f = sur_flanc(s, 0.0045)
        for v in bm.verts:
            v.co = f(y_c + s * v.co.x, z_c + v.co.y)
        orienter(bm, dehors_fuselage)
        objs.append(objet(f"immatriculation_{cote}", bm, mats=("lettres",), lisse=False, recalc=False))
    return objs


def nez():
    """Face avant du capot (entrée d'air annulaire sombre), prise d'air de
    menton, échappements et lignes de capot."""
    objs = []
    zc = centre(Y_NEZ)
    # Fond sombre de l'entrée d'air et lèvre.
    bm = bmesh.new()
    revolution(bm, [(0.0, 0.0), (0.40, -0.01), (0.44, -0.02)], (0, Y_NEZ - 0.06, zc), (0, 1, 0), n=40)
    objs.append(objet("capot_entree_air", bm, mats=("noir_mat",)))
    bm = bmesh.new()
    revolution(bm, [(0.44, -0.02), (0.465, 0.0), (0.475, 0.012), (0.47, 0.02)], (0, Y_NEZ - 0.02, zc), (0, 1, 0), n=48)
    objs.append(objet("capot_levre", bm, mats=("peinture",)))
    # Cylindres en étoile devinés au fond (ailettes sombres).
    for i in range(9):
        a = 2 * math.pi * i / 9 + 0.2
        c = Vector((math.cos(a) * 0.30, Y_NEZ - 0.12, zc + math.sin(a) * 0.30))
        objs.append(ellipsoide(c, (0.07, 0.06, 0.07), f"capot_cylindre{i}", "acier", nu=12, nv=6))
    # Prise d'air de menton (ovale sombre sous le capot).
    bm = tache("menton", lambda Y, x: S(Y, -math.pi / 2 + x, 0.003), ellipse(3.55, 0.0, 0.22, 0.32), ("noir_mat",))
    orienter(bm, dehors_fuselage)
    objs.append(objet("capot_prise_menton", bm, mats=("noir_mat",)))
    # Échappements : trois tubes par côté, sous le capot.
    for s, cote in ((1, "d"), (-1, "g")):
        for k in range(3):
            Y = 2.95 - k * 0.16
            p = S(Y, a_cote(Y, -0.18, s))
            objs.append(barre(p - Vector((s * 0.02, 0, 0)), p + Vector((s * 0.06, -0.10, -0.03)), [(0.0, 0.032), (1.0, 0.030)],
                              f"echappement{k}_{cote}", ("acier",), n=10))
    # Lignes de capot (joints) : coupe à Y = 2.25 et ligne médiane du dessus.
    bm = bmesh.new()
    r1 = [bm.verts.new(S(2.25, 2 * math.pi * i / NA, 0.002)) for i in range(NA)]
    r2 = [bm.verts.new(S(2.237, 2 * math.pi * i / NA, 0.002)) for i in range(NA)]
    grille(bm, [r1, r2], fermer_u=True)
    orienter(bm, dehors_fuselage)
    objs.append(objet("capot_joint", bm, mats=("joint",), lisse=False))
    return objs


# ---------------------------------------------------------------------------
# Aile en mouette inversée.
# ---------------------------------------------------------------------------
B_RACINE, B_COUDE, B_BOUT = 0.30, 1.90, 5.60
_corde = pchip([0.0, 1.9, 4.8, 5.45, 5.60], [2.15, 1.95, 1.25, 0.80, 0.28])
_ba = pchip([0.0, 1.9, 4.8, 5.45, 5.60], [0.62, 0.55, 0.32, 0.12, -0.12])
_zc = pchip([0.0, 0.55, 1.9, 5.60], [-0.40, -0.43, -0.78, -0.24])
_ep = pchip([0.0, 1.9, 5.6], [0.16, 0.145, 0.10])
B_AIL0, B_AIL1 = 3.25, 5.20
F_AIL = 0.74  # charnière de l'aileron (fraction de corde)


def point_aile(s, b, x, z):
    """(x, z) du profil unitaire → point de l'aile, côté s, à l'envergure b."""
    c = _corde(b)
    vrillage = math.radians(2.0 - 3.0 * b / B_BOUT)  # incidence qui décroît vers le bout
    xr, zr = x * c, z * c
    zr2 = zr * math.cos(vrillage) + (0.25 * c - xr) * math.sin(vrillage)
    return Vector((s * b, _ba(b) - xr, _zc(b) + zr2))


def section_aile(s, b, f0, f1, nez=False):
    pts = boucle_profil(f0, f1, _ep(b), 0.02, 0.4, n=20, nez=nez)
    return [point_aile(s, b, x, z) for x, z in pts]


def envergures(b0, b1, d):
    n = max(2, int(math.ceil((b1 - b0) / d)))
    return [b0 + (b1 - b0) * i / n for i in range(n + 1)]


def aile(s, cote):
    objs = []

    def pan(nom, bs, f0, f1, mats=("peinture",), nez=False, pivot=None, axe=None):
        bm = bmesh.new()
        loft(bm, [section_aile(s, b, f0, f1, nez) for b in bs])
        bm.normal_update()
        # Normales vers l'extérieur du volume (centre de la section).
        def ext(c):
            b = abs(c.x)
            zc = _zc(min(max(b, 0), B_BOUT))
            return Vector((0, 0, c.z - zc)) if abs(c.z - zc) > 1e-3 else Vector((s, 0, 0))
        orienter(bm, ext)
        return objet(nom, bm, mats=mats, angle=35.0, pivot=pivot, axe=axe)

    bs_int = envergures(B_RACINE, B_AIL0, 0.12)
    objs.append(pan(f"aile_{cote}", bs_int, 0.0, 1.0))
    bs_ail = envergures(B_AIL0, B_AIL1, 0.15)
    objs.append(pan(f"aile_ext_{cote}", bs_ail, 0.0, F_AIL - 0.01))
    bs_bout = envergures(B_AIL1, B_BOUT - 0.004, 0.05)
    objs.append(pan(f"bout_aile_{cote}", bs_bout, 0.0, 1.0))
    # Aileron : pivot sur la charnière (axe X local le long de la charnière).
    h0 = point_aile(s, B_AIL0, F_AIL, 0.0)
    h1 = point_aile(s, B_AIL1, F_AIL, 0.0)
    axe = (h1 - h0).normalized()
    if s < 0:
        axe = -axe
    objs.append(pan(f"aileron_{cote}", bs_ail, F_AIL, 1.0, nez=True, pivot=h0, axe=tuple(axe)))
    # Volets (ligne de joint) et feu de bout d'aile.
    return objs


def feu_aile(s, cote):
    b = B_BOUT - 0.03
    p = point_aile(s, b, 0.12, 0.0)
    ob = ellipsoide(p, (0.035, 0.06, 0.03), f"feu_{cote}", "feu_vert" if s > 0 else "feu_rouge", nu=12, nv=6)
    return ob, p


def carenage_emplanture(s, cote):
    """Congé aile-fuselage (Karman) : bourrelet qui adoucit la jonction."""
    bm = bmesh.new()
    secs = []
    for i in range(13):
        t = i / 12
        Y = _ba(0.3) + 0.15 - t * (_corde(0.3) + 0.55)
        r = 0.16 * math.sin(math.pi * min(t * 1.15, 1.0)) ** 0.7 + 0.01
        zc = _zc(0.55) + 0.02
        x = s * 0.52
        secs.append([Vector((x + s * r * 0.8 * math.cos(a), Y, zc + r * 0.7 * math.sin(a))) for a in
                     [2 * math.pi * k / 16 for k in range(16)]])
    loft(bm, secs)
    orienter(bm, lambda c: Vector((c.x - s * 0.52, 0, c.z - (_zc(0.55) + 0.02))))
    return objet(f"carenage_aile_{cote}", bm, mats=("peinture",))


# ---------------------------------------------------------------------------
# Empennage en T.
# ---------------------------------------------------------------------------
_fz = [0.38, 0.75, 1.20, 1.93]
_fba = pchip(_fz, [-2.85, -3.35, -3.75, -4.30])
_fco = pchip(_fz, [2.15, 1.45, 1.20, 0.95])
F_DIR = 0.70


def point_derive(z, x, e):
    return Vector((e * _fco(z), _fba(z) - x * _fco(z), z))


def section_derive(z, f0, f1, nez=False):
    return [point_derive(z, x, w) for x, w in boucle_profil(f0, f1, 0.115, 0.0, 0.4, n=18, nez=nez)]


def derive():
    objs = []
    zs = envergures(0.38, 1.93, 0.08)
    bm = bmesh.new()
    loft(bm, [section_derive(z, 0.0, 1.0) if z < 0.62 else section_derive(z, 0.0, F_DIR - 0.01) for z in zs])
    orienter(bm, lambda c: Vector((c.x, 0, 0)) if abs(c.x) > 1e-4 else Vector((0, 0, 1)))
    objs.append(objet("derive", bm, mats=("peinture",), angle=35.0))
    zr = envergures(0.62, 1.88, 0.08)
    h0, h1 = point_derive(0.62, F_DIR, 0.0), point_derive(1.88, F_DIR, 0.0)
    bm = bmesh.new()
    loft(bm, [section_derive(z, F_DIR, 1.0, nez=True) for z in zr])
    orienter(bm, lambda c: Vector((c.x, 0, 0)) if abs(c.x) > 1e-4 else Vector((0, 0, 1)))
    objs.append(objet("direction", bm, mats=("peinture",), angle=35.0, pivot=h0, axe=tuple((h1 - h0).normalized())))
    return objs


Z_PH = 1.95
_pba = pchip([0.0, 1.95], [-4.12, -4.48])
_pco = pchip([0.0, 1.70, 1.95], [0.98, 0.66, 0.30])
F_PROF = 0.62


def point_ph(s, b, x, z):
    c = _pco(b)
    return Vector((s * b, _pba(b) - x * c, Z_PH + z * c + 0.02 * b))


def plan_horizontal(s, cote):
    objs = []
    def ext(c):
        return Vector((0, 0, c.z - (Z_PH + 0.02 * abs(c.x)))) if abs(c.z - (Z_PH + 0.02 * abs(c.x))) > 1e-3 else Vector((s, 0, 0))
    bm = bmesh.new()
    loft(bm, [[point_ph(s, b, x, z) for x, z in boucle_profil(0.0, F_PROF - 0.01 if b < 1.75 else 1.0, 0.10, 0.0, 0.4, n=16)]
              for b in envergures(0.0, 1.75, 0.10)])
    orienter(bm, ext)
    objs.append(objet(f"stabilisateur_{cote}", bm, mats=("peinture",), angle=35.0))
    bm = bmesh.new()
    loft(bm, [[point_ph(s, b, x, z) for x, z in boucle_profil(0.0, 1.0, 0.10, 0.0, 0.4, n=16)] for b in envergures(1.75, 1.95, 0.05)])
    orienter(bm, ext)
    objs.append(objet(f"bout_stab_{cote}", bm, mats=("peinture",), angle=35.0))
    bs = envergures(0.10, 1.74, 0.10)
    h0 = point_ph(s, 0.10, F_PROF, 0.0)
    bm = bmesh.new()
    loft(bm, [[point_ph(s, b, x, z) for x, z in boucle_profil(F_PROF, 1.0, 0.10, 0.0, 0.4, n=16, nez=True)] for b in bs])
    orienter(bm, ext)
    objs.append(objet(f"profondeur_{cote}", bm, mats=("peinture",), angle=35.0, pivot=h0, axe=(1.0, 0.0, 0.0)))
    return objs


def obus():
    """Obus à la croisée de la dérive et du plan horizontal (feu anticollision dessus)."""
    bm = bmesh.new()
    prof = [(0.0, 0.0), (0.05, 0.04), (0.085, 0.16), (0.095, 0.40), (0.09, 0.62), (0.06, 0.80), (0.0, 0.92)]
    revolution(bm, prof, (0, -3.90, Z_PH + 0.01), (0, -1, 0), n=24)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    return objet("obus", bm, mats=("or",))


# ---------------------------------------------------------------------------
# Hélice tripale, cône, train.
# ---------------------------------------------------------------------------
Y_HELICE, Z_HELICE, R_HELICE, PAS = 4.10, centre(Y_NEZ), 1.05, 2.10
AXE = Vector((0.0, Y_HELICE, Z_HELICE))


def pale(angle):
    radial = Vector((math.cos(angle), 0, math.sin(angle)))
    tang = Vector((-math.sin(angle), 0, math.cos(angle)))
    axial = Vector((0, 1, 0))
    secs = []
    fs = [0.14, 0.18, 0.22, 0.27, 0.34, 0.44, 0.55, 0.66, 0.76, 0.85, 0.91, 0.95, 0.98, 0.995, 1.0]
    for f in fs:
        r = f * R_HELICE
        c = 0.07 + 0.17 * math.sin(math.pi * min(f / 0.9, 1.0)) ** 0.8 * (1.0 if f < 0.9 else 1 - (f - 0.9) * 7)
        c = max(c, 0.03)
        beta = math.atan(PAS / (2 * math.pi * max(r, 0.1)))
        dc = tang * math.cos(beta) + axial * math.sin(beta)
        nc = -tang * math.sin(beta) + axial * math.cos(beta)
        k = min(max((f - 0.18) / 0.10, 0.0), 1.0)
        t = 0.22 - 0.14 * min(max((f - 0.28) / 0.72, 0.0), 1.0)
        pts = []
        n = 12
        for i, (x, z) in enumerate(boucle_profil(0, 1, t, 0.04 * k, 0.4, n)):
            a = math.pi * (1 - i / n) if i <= n else -math.pi * (i - n) / n
            rond = (math.cos(a) * 0.035, math.sin(a) * 0.035)
            u = rond[0] * (1 - k) + (0.3 - x) * c * k
            w = rond[1] * (1 - k) + z * c * k
            pts.append(AXE + radial * r + dc * u + nc * w)
        secs.append(pts)
    bm = bmesh.new()
    faces, _ = loft(bm, secs)
    m = len(secs[0])
    for i, fc in enumerate(faces[: (len(secs) - 1) * m]):
        if fs[i // m] >= 0.90:
            fc.material_index = 1
    return bm


def helice():
    objs = []
    bm = bmesh.new()
    for k in range(3):
        bm2 = pale(math.pi / 2 + 2 * math.pi * k / 3)
        me = bpy.data.meshes.new("tmp")
        bm2.to_mesh(me)
        bm2.free()
        bm.from_mesh(me)
        bpy.data.meshes.remove(me)
    objs.append(objet("helice", bm, mats=("helice", "bout_helice"), angle=50.0, pivot=tuple(AXE), axe=(0, 1, 0), axe_local="Y"))
    # Cône (or, comme les filets).
    bm = bmesh.new()
    prof = [(0.0, 0.62), (0.07, 0.58), (0.15, 0.48), (0.21, 0.33), (0.25, 0.17), (0.265, 0.02), (0.265, -0.10), (0.0, -0.10)]
    revolution(bm, prof, (0, Y_HELICE - 0.12, Z_HELICE), (0, 1, 0), n=32)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    objs.append(objet("cone_helice", bm, mats=("or",), pivot=tuple(AXE), axe=(0, 1, 0), axe_local="Y"))
    # Disques flous (régimes lent et rapide).
    for nom, mat_ in (("helice_lente", "flou_lent"), ("helice_rapide", "flou_rapide")):
        bm = bmesh.new()
        revolution(bm, [(0.27, 0.0), (R_HELICE * 0.90, 0.0), (R_HELICE, 0.0)], tuple(AXE), (0, 1, 0), n=48)
        objs.append(objet(nom, bm, mats=(mat_,), lisse=False, pivot=tuple(AXE), axe=(0, 1, 0), axe_local="Y"))
    return objs


def roue(nom, c, r, larg):
    objs = []
    bm = bmesh.new()
    prof = [(r * 0.55, -larg / 2), (r * 0.80, -larg / 2 - 0.004), (r * 0.97, -larg * 0.40), (r, 0.0), (r * 0.97, larg * 0.40),
            (r * 0.80, larg / 2 + 0.004), (r * 0.55, larg / 2)]
    revolution(bm, prof, c, (1, 0, 0), n=32)
    objs.append(objet(nom, bm, mats=("pneu",)))
    bm = bmesh.new()
    revolution(bm, [(0.0, -larg / 2 + 0.01), (r * 0.56, -larg / 2 + 0.005), (r * 0.56, larg / 2 - 0.005), (0.0, larg / 2 - 0.01)], c, (1, 0, 0), n=24)
    objs.append(objet(nom + "_jante", bm, mats=("alu",)))
    return objs


def train():
    objs = []
    r = 0.30
    for s, cote in ((1, "d"), (-1, "g")):
        haut = point_aile(s, B_COUDE, 0.42, -0.06)
        axe_roue = Vector((s * (B_COUDE + 0.02), -0.35, Z_SOL + r))
        objs.append(barre(haut, axe_roue + Vector((0, 0, 0.05)), [(0.0, 0.055), (0.6, 0.05), (1.0, 0.045)], f"jambe_{cote}", ("chrome",), n=14))
        objs += roue(f"roue_{cote}", axe_roue + Vector((s * 0.10, 0, 0)), r, 0.17)
        # Trappe de train (plaque peinte le long de la jambe, côté extérieur).
        bm = bmesh.new()
        h = haut + Vector((s * 0.08, 0.0, 0.0))
        bas_ = axe_roue + Vector((s * 0.06, 0.0, 0.30))
        vs = [bm.verts.new(h + Vector((0, 0.24, 0))), bm.verts.new(h + Vector((0, -0.24, 0))),
              bm.verts.new(bas_ + Vector((0, -0.22, 0))), bm.verts.new(bas_ + Vector((0, 0.22, 0)))]
        bm.faces.new(vs)
        bmesh.ops.solidify(bm, geom=bm.faces[:], thickness=0.012)
        objs.append(objet(f"trappe_{cote}", bm, mats=("peinture",), lisse=False))
    # Train avant sous le capot.
    rn = 0.23
    axe_n = Vector((0.0, 2.95, Z_SOL + rn))
    objs.append(barre(Vector((0.0, 3.0, -0.40)), axe_n + Vector((0, 0.0, 0.08)), [(0.0, 0.05), (1.0, 0.042)], "jambe_avant", ("chrome",), n=14))
    objs += roue("roue_avant", axe_n, rn, 0.13)
    # Fourche.
    for sx in (-1, 1):
        objs.append(barre(axe_n + Vector((sx * 0.085, 0.0, 0.10)), axe_n + Vector((sx * 0.085, 0.0, 0.0)), [(0.0, 0.016), (1.0, 0.016)],
                          f"fourche_{'d' if sx > 0 else 'g'}", ("acier",), n=8))
    return objs


def details():
    objs = []
    # Antennes : fouet ventral, lame COM dorsale.
    objs.append(barre(Vector((0, -1.9, 0.86)), Vector((0, -2.25, 1.12)), [(0.0, 0.012), (1.0, 0.004)], "antenne_com", ("noir",), n=8))
    objs.append(barre(Vector((0, -2.6, -0.28)), Vector((0, -2.9, -0.48)), [(0.0, 0.007), (1.0, 0.003)], "antenne_ventrale", ("noir",), n=8))
    # Feu de queue et balise sur l'obus.
    queue = Vector((0, Y_QUEUE - 0.01, centre(Y_QUEUE)))
    objs.append(ellipsoide(queue, (0.03, 0.03, 0.03), "feu_queue", "feu_blanc", nu=12, nv=6))
    balise = Vector((0, -4.25, Z_PH + 0.11))
    objs.append(ellipsoide(balise, (0.04, 0.07, 0.035), "balise", "feu_rouge", nu=12, nv=6))
    return objs, balise, queue


# ---------------------------------------------------------------------------
# Assemblage, export, rendus.
# ---------------------------------------------------------------------------
def jeu(p):
    return [round(p[0], 3), round(p[2], 3), round(-p[1], 3)]


def ecrire_modele_toml(feux, balise, queue):
    texte = f"""# Apparence du Diam's PI 02 « Mamba » : modèle de l'Académie, généré par
# tools/blender/pi02/pi02.py (dessin original : aile en W inversé, cabine
# quatre places, empennage en T). Livrée bleu marine, filets or et blanc,
# immatriculé {IMMATRICULATION}. Distribuable : aucun maillage, plan ni texture tiers.
fichier = "aircraft/PI02/exterieur.glb"
echelle = 1.0
rotation_deg = [0.0, 0.0, 0.0]    # déjà nez vers −Z
decalage_m = [0.0, 0.0, 0.0]      # origine au centre de gravité, roues à {-Z_SOL:.2f} m dessous
distribuable = true
credit = "Diam's PI 02 : modèle maison (tools/blender/pi02/)"

[feux]                            # positions dans le repère avion du jeu (m)
gauche = {jeu(feux['g'])}
droite = {jeu(feux['d'])}
queue = {jeu(queue)}
balise = {jeu(balise)}

[animation]                       # noms des nœuds du glTF (origine sur la charnière)
aileron_gauche = "aileron_g"
aileron_droit = "aileron_d"
profondeur = ["profondeur_g", "profondeur_d"]
direction = "direction"
helice = "helice"
helice_lente = "helice_lente"
helice_rapide = "helice_rapide"
"""
    with open(os.path.join(SORTIE, "modele.toml"), "w", encoding="utf-8") as f:
        f.write(texte)


def arguments():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    rendu, export = None, True
    i = 0
    while i < len(argv):
        if argv[i] == "--rendu":
            rendu = argv[i + 1]
            i += 1
        elif argv[i] == "--pas-d-export":
            export = False
        i += 1
    return rendu, export


def studio():
    sc = bpy.context.scene
    ids = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items]
    sc.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in ids else "BLENDER_EEVEE"
    sc.render.resolution_x, sc.render.resolution_y = 1600, 900
    try:
        sc.eevee.taa_render_samples = 48
    except AttributeError:
        pass
    sc.view_settings.view_transform = "AgX" if "AgX" in [e.identifier for e in sc.view_settings.bl_rna.properties["view_transform"].enum_items] else "Filmic"
    w = bpy.data.worlds.new("ciel")
    sc.world = w
    if w.node_tree is None:
        w.use_nodes = True
    nt = w.node_tree
    fond = nt.nodes.get("Background")
    try:
        ciel = nt.nodes.new("ShaderNodeTexSky")
        types = [e.identifier for e in ciel.bl_rna.properties["sky_type"].enum_items]
        for t in ("MULTIPLE_SCATTERING", "NISHITA", "SINGLE_SCATTERING"):
            if t in types:
                ciel.sky_type = t
                break
        for attr, val in (("sun_elevation", math.radians(35)), ("sun_rotation", math.radians(215)), ("altitude", 100.0)):
            if hasattr(ciel, attr):
                setattr(ciel, attr, val)
        nt.links.new(ciel.outputs["Color"], fond.inputs["Color"])
        fond.inputs["Strength"].default_value = 0.35
    except Exception as e:  # noqa: BLE001
        print("ciel simple :", e)
        fond.inputs["Color"].default_value = (0.55, 0.68, 0.85, 1)
    soleil = bpy.data.objects.new("soleil", bpy.data.lights.new("soleil", "SUN"))
    soleil.data.energy = 4.0
    soleil.data.angle = math.radians(1.5)
    soleil.rotation_euler = (math.radians(50), 0, math.radians(-35))
    sc.collection.objects.link(soleil)
    cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    cam.data.lens = 50
    sc.collection.objects.link(cam)
    sc.camera = cam
    return cam


def sol():
    bm = bmesh.new()
    t = 40
    vs = [bm.verts.new((x, y, Z_SOL - 0.001)) for x, y in ((-t, -t), (t, -t), (t, t), (-t, t))]
    bm.faces.new(vs)
    me = bpy.data.meshes.new("sol")
    bm.to_mesh(me)
    m = bpy.data.materials.new("sol")
    if m.node_tree is None:
        m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.32, 0.32, 0.31, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.8
    me.materials.append(m)
    ob = bpy.data.objects.new("sol", me)
    bpy.context.scene.collection.objects.link(ob)


def cadrer(cam, objs, direction, marge=1.0, ortho=False):
    pts = [o.matrix_world @ v.co for o in objs if o.type == "MESH" for v in o.data.vertices]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    c = (lo + hi) / 2
    r = (hi - lo).length / 2
    d = Vector(direction).normalized()
    if ortho:
        cam.data.type = "ORTHO"
        cam.data.ortho_scale = r * 2.05 * marge
        cam.location = c + d * 30
    else:
        cam.data.type = "PERSP"
        fov = 2 * math.atan(36 / 2 / cam.data.lens)
        cam.location = c + d * (r / math.sin(fov / 2) * marge * 0.62)
    cam.rotation_euler = (c - cam.location).to_track_quat("-Z", "Y").to_euler()


def rendus(dossier, tous, hab=()):
    os.makedirs(dossier, exist_ok=True)
    cam = studio()
    for o in tous:
        o.hide_render = o.name in ("helice_lente", "helice_rapide")
    for o in hab:
        o.hide_render = True
    sol()
    vues = {
        "3q_avant": ((-0.78, 0.62, 0.25), False),
        "3q_arriere": ((0.75, -0.62, 0.32), False),
        "face_basse": ((-0.15, 1.0, 0.02), False),
        "profil": ((-1.0, 0.0, 0.0), True),
        "gauche": ((-1.0, 0.12, 0.10), False),
        "droite": ((1.0, 0.12, 0.10), False),
        "dessus": ((0.0, 0.0, 1.0), True),
        "face": ((0.0, 1.0, 0.0), True),
    }
    for nom, (d, ortho) in vues.items():
        cadrer(cam, tous, d, ortho=ortho)
        bpy.context.scene.render.filepath = os.path.join(dossier, f"pi02_{nom}.png")
        bpy.ops.render.render(write_still=True)
        print("[pi02] rendu", nom)


def main():
    rendu, export = arguments()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    commun.reinitialiser()
    tous = peau()
    tous += vitrages()
    tous += filets()
    tous += immatriculation()
    tous += nez()
    feux = {}
    for s, cote in ((1, "d"), (-1, "g")):
        tous += aile(s, cote)
        tous.append(carenage_emplanture(s, cote))
        ob, p = feu_aile(s, cote)
        tous.append(ob)
        feux[cote] = p
        tous += plan_horizontal(s, cote)
    tous += derive()
    tous.append(obus())
    tous += helice()
    tous += train()
    d, balise, queue = details()
    tous += d
    # Intérieur vu à travers les vitres (masqué en vue cockpit : l'habitacle
    # le remplace).
    sys.modules.setdefault("pi02", sys.modules[__name__])
    import habitacle_pi02

    tous += habitacle_pi02.interieur_pour_exterieur()
    n_tri = sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in tous if o.type == "MESH")
    print(f"[pi02] {len(tous)} pièces, {n_tri} triangles")
    if export:
        os.makedirs(SORTIE, exist_ok=True)
        bpy.ops.object.select_all(action="DESELECT")
        for o in tous:
            o.select_set(True)
        chemin = os.path.join(SORTIE, "exterieur.glb")
        bpy.ops.export_scene.gltf(filepath=chemin, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
        ecrire_modele_toml(feux, balise, queue)
        print(f"[pi02] → {chemin} ({os.path.getsize(chemin) // 1024} Ko) et modele.toml")
    # Habitacle (vu de l'intérieur) : exporté à part, même repère.
    sys.modules.setdefault("pi02", sys.modules[__name__])
    import habitacle_pi02

    hab = habitacle_pi02.construire()
    n_hab = sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in hab if o.type == "MESH")
    print(f"[pi02] habitacle : {len(hab)} pièces, {n_hab} triangles")
    if export:
        bpy.ops.object.select_all(action="DESELECT")
        for o in hab:
            o.select_set(True)
        chemin = os.path.join(SORTIE, "habitacle.glb")
        bpy.ops.export_scene.gltf(filepath=chemin, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
        print(f"[pi02] → {chemin} ({os.path.getsize(chemin) // 1024} Ko)")
    if rendu:
        rendus(rendu, tous, hab)


if __name__ == "__main__":
    main()
