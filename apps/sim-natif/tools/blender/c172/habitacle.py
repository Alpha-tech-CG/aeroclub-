"""Habitacle du C172 vu de l'intérieur : la peau du fuselage doublée à 3 cm
vers l'intérieur (garnissage, plafond, moquette), percée EXACTEMENT là où
sont les vitres du modèle extérieur, avec des cadres de vitres, et la cloison
de la soute à bagages.

Exporté à part (assets/aircraft/C172/habitacle.glb), dans le même repère que
l'extérieur ; le jeu l'affiche en vue cockpit. Les sièges, palonniers et
garnitures de portes viennent de cabine.glb (tools/blender/cockpit_c172.py).
"""
import math

import bmesh
from mathutils import Vector

import fuselage as F
from commun import grille, objet, orienter

EP = 0.03
Y_AV, Y_AR = 1.0, -1.75


def S_int(Y, a, off=0.0):
    return F.S(Y, a) - F.N(Y, a) * (EP + off)


def dans_poly(u, v, poly):
    """Point (u, v) dans le polygone (liste de (u, v)) ?"""
    dedans = False
    n = len(poly)
    for i in range(n):
        (u1, v1), (u2, v2) = poly[i], poly[(i + 1) % n]
        if (v1 > v) != (v2 > v) and u < u1 + (v - v1) * (u2 - u1) / (v2 - v1):
            dedans = not dedans
    return dedans


_ANGLES, _Y_AR, _Y_AV = F.contour_pare_brise()


def dans_vitre(Y, a):
    """Le point (Y, a) de la peau est-il sous une vitre ?"""
    a = math.atan2(math.sin(a), math.cos(a))
    p = F.S(Y, a)
    # Pare-brise.
    if _ANGLES[0] <= a <= _ANGLES[-1] and _Y_AR(a) <= Y <= _Y_AV(a):
        return True
    # Vitres latérales.
    if abs(math.cos(a)) > 0.25:
        for poly in (F.VITRE_PORTE, F.VITRE_ARRIERE):
            if dans_poly(Y, p.z, poly):
                return True
    # Lunette arrière.
    if math.sin(a) > 0.3:
        w = F.coupe(Y)[2]
        if dans_poly(Y, p.x / w, F.LUNETTE):
            return True
    return False


def matiere(a):
    s = math.sin(a)
    if s > 0.62:
        return 1  # plafond
    if s < -0.55:
        return 2  # moquette (bas des flancs, sous le plancher)
    return 0  # garnissage


def coque():
    bm = bmesh.new()
    na = 128
    ys = []
    Y = Y_AV
    while Y > Y_AR:
        ys.append(Y)
        Y -= 0.022
    ys.append(Y_AR)
    rangs = [[bm.verts.new(S_int(Y, 2 * math.pi * i / na)) for i in range(na)] for Y in ys]
    faces = grille(bm, rangs, fermer_u=True)
    # Faces (k, i) : centre en (Y, a) connus.
    trous = []
    for idx, f in enumerate(faces):
        k, i = divmod(idx, na)
        Y = (ys[k] + ys[k + 1]) / 2
        a = 2 * math.pi * (i + 0.5) / na
        if dans_vitre(Y, a):
            trous.append(f)
        else:
            f.material_index = matiere(a)
    bmesh.ops.delete(bm, geom=trous, context="FACES")
    # Cloison de la soute (au fond).
    fond = bm.faces.new(rangs[-1])
    fond.material_index = 3
    orienter(bm, lambda c: -Vector((c.x, 0, c.z - F.centre(c.y))) + Vector((0, 1.0 if c.y < Y_AR + 0.01 else 0.0, 0)))
    return objet("habitacle_coque", bm, mats=("garnissage", "plafond", "moquette", "garnissage_clair"), angle=50.0, recalc=False)


def ruban_int(bm, params, larg, off):
    """Cadre de vitre : bande sur la face intérieure, le long d'un contour (Y, a)."""
    n = len(params)
    pts = [S_int(Y, a, off) for Y, a in params]
    nrm = [-F.N(Y, a) for Y, a in params]
    rangs = [[], []]
    for i in range(n):
        t = pts[(i + 1) % n] - pts[i - 1]
        b = nrm[i].cross(t).normalized() * (larg / 2)
        rangs[0].append(bm.verts.new(pts[i] - b))
        rangs[1].append(bm.verts.new(pts[i] + b))
    grille(bm, rangs, fermer_u=True)


def cadres():
    bm = bmesh.new()
    for s in (1, -1):
        ruban_int(bm, F.cote_vers_params(F.VITRE_PORTE, s), 0.05, 0.004)
        ruban_int(bm, F.cote_vers_params(F.VITRE_ARRIERE, s), 0.05, 0.004)
    ruban_int(bm, [(Y, F.a_dessus(Y, v * F.coupe(Y)[2])) for Y, v in F.LUNETTE], 0.05, 0.004)
    angles = _ANGLES
    bord = [(_Y_AV(a), a) for a in angles] + [(_Y_AR(a), a) for a in reversed(angles)]
    ruban_int(bm, bord, 0.05, 0.004)
    orienter(bm, lambda c: -Vector((c.x, 0, c.z - F.centre(c.y))))
    return objet("habitacle_cadres", bm, mats=("garnissage_clair",), angle=60.0, recalc=False)


def construire():
    return [coque(), cadres()]
