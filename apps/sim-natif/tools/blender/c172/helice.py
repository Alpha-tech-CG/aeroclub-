"""Hélice bipale à pas fixe (Ø 1,93 m, pas ≈ 1,47 m) et cône.

Chaque pale : pied rond qui se fond dans un profil cambré, corde maximale
vers 45 % du rayon, bout arrondi, vrillage réel (angle = atan(pas / 2πr)),
bouts peints en blanc. Sens de rotation horaire vu du pilote : la pale du
haut avance vers la droite (+X).

Nœuds animés : « helice » (pales), « helice_lente » et « helice_rapide »
(disques flous), pivot sur l'axe, rotation autour de l'axe longitudinal.
"""
import math

import bmesh
from mathutils import Vector

from commun import Yp, Z_AXE_HELICE, boucle_profil, grille, loft, objet, revolution

Y_HELICE = Yp(82)
R = 0.965
PAS = 1.47
Y_CONE_BASE, Y_CONE_POINTE, R_CONE = Yp(93) + 0.06, 2.59, 0.158
AXE = Vector((0.0, Y_HELICE, Z_AXE_HELICE))

# (r / R, corde m) le long de la pale.
CORDES = [(0.12, 0.060), (0.18, 0.068), (0.24, 0.100), (0.30, 0.124), (0.45, 0.140), (0.60, 0.139),
          (0.75, 0.127), (0.85, 0.112), (0.92, 0.093), (0.96, 0.074), (0.985, 0.050), (1.0, 0.016)]


def corde(f):
    for (a, ca), (b, cb) in zip(CORDES, CORDES[1:]):
        if a <= f <= b:
            return ca + (cb - ca) * (f - a) / (b - a)
    return CORDES[-1][1]


def pale(s):
    """Pale vers s·Z (s = +1 : pale du haut)."""
    radial = Vector((0, 0, s))
    tang = Vector((s, 0, 0))
    axial = Vector((0, 1, 0))
    n = 14
    prof = boucle_profil(0, 1, 0.12, 0.04, 0.4, n)
    m = len(prof)  # 2n + 1 points
    secs = []
    fs = [0.12, 0.15, 0.18, 0.21, 0.24, 0.28, 0.34, 0.42, 0.50, 0.60, 0.70, 0.78, 0.85, 0.90, 0.94, 0.97, 0.985, 0.995, 1.0]
    for f in fs:
        r = f * R
        c = corde(f)
        beta = math.atan(PAS / (2 * math.pi * max(r, 0.08)))
        dc = tang * math.cos(beta) + axial * math.sin(beta)
        nc = -tang * math.sin(beta) + axial * math.cos(beta)
        # Pied rond (Ø 6 cm) jusqu'à 18 % du rayon, fondu en profil vers 28 %.
        k = min(max((f - 0.18) / 0.10, 0.0), 1.0)
        t = 0.20 - 0.13 * min(max((f - 0.28) / 0.72, 0.0), 1.0)
        pts = []
        for i, (x, z) in enumerate(boucle_profil(0, 1, t, 0.04 * k, 0.4, n)):
            # Même point du contour sur le cercle : bord de fuite à π, bord
            # d'attaque à 0, extrados au-dessus (sinus > 0).
            a = math.pi * (1 - i / n) if i <= n else -math.pi * (i - n) / n
            rond = (math.cos(a) * 0.03, math.sin(a) * 0.03)
            prof_ = ((0.3 - x) * c, z * c)
            u = rond[0] * (1 - k) + prof_[0] * k
            w = rond[1] * (1 - k) + prof_[1] * k
            pts.append(AXE + radial * r + dc * u + nc * w)
        secs.append(pts)
    bm = bmesh.new()
    faces, _ = loft(bm, secs)
    for i, f in enumerate(faces[: (len(secs) - 1) * m]):
        if fs[i // m] >= 0.89:
            f.material_index = 1
    return bm


def construire():
    objs = []
    # Pales (une seule pièce animée).
    import bpy

    pales = []
    for s in (1, -1):
        pales.append(objet(f"pale_{s}", pale(s), mats=("helice", "bout_helice"), angle=35.0))
    # Réunies en un objet « helice », origine sur l'axe.
    bpy.ops.object.select_all(action="DESELECT")
    for o in pales:
        o.select_set(True)
    bpy.context.view_layer.objects.active = pales[0]
    bpy.ops.object.join()
    h = bpy.context.view_layer.objects.active
    h.name = "helice"
    h.data.name = "helice_maillage"
    h.data.transform(__import__("mathutils").Matrix.Translation(-AXE))
    h.location = AXE
    objs.append(h)

    # Disques flous (hélice qui tourne).
    for nom, mt in (("helice_lente", "flou_lent"), ("helice_rapide", "flou_rapide")):
        bm = bmesh.new()
        n = 64
        anneaux = [0.17, 0.88, R]
        rangs = [[bm.verts.new(AXE + Vector((r * math.cos(2 * math.pi * i / n), 0.0, r * math.sin(2 * math.pi * i / n)))) for i in range(n)] for r in anneaux]
        faces = grille(bm, rangs, fermer_u=True)
        for f in faces[n:]:
            f.material_index = 1
        objs.append(objet(nom, bm, mats=(mt, "flou_bout"), lisse=False, recalc=False, pivot=AXE))

    # Cône (ogive) et sa plaque arrière.
    bm = bmesh.new()
    L = Y_CONE_POINTE - Y_CONE_BASE
    profil = [(R_CONE * 1.02, -0.012), (R_CONE * 1.02, 0.0)]
    for k in range(1, 25):
        u = k / 24
        profil.append((R_CONE * (1 - u**1.6) ** 0.62, L * u))
    base = Vector((0, Y_CONE_BASE, Z_AXE_HELICE))
    revolution(bm, profil, base, (0, 1, 0), n=48)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    objs.append(objet("cone_helice", bm, angle=50.0))
    return objs
