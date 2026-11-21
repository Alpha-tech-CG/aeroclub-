"""Habitacle du Diam's PI 02 (vu de l'intérieur), dans le repère de l'avion.

Parois = la peau du fuselage (pi02.S) décalée vers l'intérieur, percée sous
le pare-brise, les vitres et les hublots, avec un joint sombre autour de
chaque ouverture ; plafond clair, plancher moquette, cloisons avant et
arrière, quatre sièges cuir, console centrale, accoudoirs.

La planche d'instruments (cadrans, radios, GPS, manches, manette des gaz)
est celle du jeu, commune aux avions Diam's : elle est posée dans cette
cabine par `assets/aircraft/PI02/cabine.toml` (décalage, échelle).
"""
import math

import bmesh
from mathutils import Matrix, Vector

import commun
import pi02 as P
from commun import grille, objet

commun.MATERIAUX.update({
    "cuir": ((0.16, 0.085, 0.045), 0.55, 0.0, {}),
    "cuir_clair": ((0.55, 0.42, 0.30), 0.6, 0.0, {}),
})

EP = 0.035          # épaisseur des parois (décalage vers l'intérieur)
Y_AV, Y_AR = 1.92, -1.62
Z_PLANCHER = -0.36
NA_CAB = 150


def interieur(Y, a, ep=EP):
    return P.S(Y, a) - P.N(Y, a) * ep


def dans_pare_brise(Y, a):
    a = a % (2 * math.pi)
    return P.PB_A0 < a < P.PB_A1 and P.haut_pare_brise(a) < Y < P.bas_pare_brise(a)


def dans_rect(Y, z, y0, y1, z0, z1, r=0.09):
    if not (y0 < Y < y1 and z0 < z < z1):
        return False
    cy = min(max(Y, y0 + r), y1 - r)
    cz = min(max(z, z0 + r), z1 - r)
    return (Y - cy) ** 2 + (z - cz) ** 2 <= r * r


def ouvert(Y, a):
    """Vrai si la paroi est percée à ce point (une vitre devant)."""
    if dans_pare_brise(Y, a):
        return True
    p = P.S(Y, a)
    if abs(math.cos(a)) < 0.15:
        return False
    for _, (y0, y1, z0, z1) in P.FENETRES:
        if dans_rect(Y, p.z, y0, y1, z0, z1):
            return True
    for yc, zc, r in P.HUBLOTS:
        if (Y - yc) ** 2 + (p.z - zc) ** 2 < r * r:
            return True
    return False


def parois():
    bm = bmesh.new()
    ys = []
    y = Y_AV
    while y > Y_AR:
        ys.append(y)
        y -= 0.03
    ys.append(Y_AR)
    angles = [2 * math.pi * i / NA_CAB for i in range(NA_CAB)]
    rangs = [[bm.verts.new(interieur(Y, a)) for a in angles] for Y in ys]
    for k in range(len(ys) - 1):
        for i in range(NA_CAB):
            j = (i + 1) % NA_CAB
            ym = (ys[k] + ys[k + 1]) / 2
            am = angles[i] + math.pi / NA_CAB
            if ouvert(ym, am):
                continue
            f = bm.faces.new((rangs[k][i], rangs[k + 1][i], rangs[k + 1][j], rangs[k][j]))
            z = P.S(ym, am).z
            f.material_index = 1 if (z > 1.02 and math.sin(am) > 0.55) else 0
    bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if not v.link_faces], dist=0.0)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    # Normales vers l'axe de la cabine (vues de l'intérieur).
    commun.orienter(bm, lambda c: -P.dehors_fuselage(c))
    return objet("cabine_parois", bm, mats=("garnissage", "plafond"), angle=50.0, recalc=False)


def joint(nom, point, contour, largeur):
    """Joint sombre le long d'un contour de vitre, débordant de `largeur` (en
    paramètres) vers l'extérieur de l'ouverture : il cache le bord en escalier
    de la paroi percée."""
    cu = sum(u for u, _ in contour) / len(contour)
    cv = sum(v for _, v in contour) / len(contour)
    bm = bmesh.new()
    r1 = [bm.verts.new(point(u, v)) for u, v in contour]
    r2 = []
    for u, v in contour:
        du, dv = u - cu, v - cv
        n = math.hypot(du, dv) or 1.0
        r2.append(bm.verts.new(point(u + du / n * largeur[0], v + dv / n * largeur[1])))
    grille(bm, [r1, r2], fermer_u=True)
    commun.orienter(bm, lambda c: -P.dehors_fuselage(c))
    return objet(nom, bm, mats=("joint_vitre",), lisse=False, recalc=False)


def joints():
    objs = []
    # Pare-brise : contour en (Y, angle).
    contour = []
    for i in range(41):
        a = P.PB_A0 + (P.PB_A1 - P.PB_A0) * i / 40
        contour.append((P.bas_pare_brise(a), a))
    for i in range(1, 41):
        a = P.PB_A1 - (P.PB_A1 - P.PB_A0) * i / 40
        contour.append((P.haut_pare_brise(a), a))
    objs.append(joint("cabine_joint_pare_brise", lambda Y, a: interieur(Y, a, EP + 0.004), contour, (0.04, 0.06)))
    for s, cote in ((1, "d"), (-1, "g")):
        f = lambda Y, z, s=s: interieur(Y, P.a_cote(Y, z, s), EP + 0.004)  # noqa: E731
        for nom, (y0, y1, z0, z1) in P.FENETRES:
            objs.append(joint(f"cabine_joint_{nom}_{cote}", f, P.rect_arrondi(y0, y1, z0, z1, 0.09), (0.04, 0.04)))
        for k, (yc, zc, r) in enumerate(P.HUBLOTS):
            objs.append(joint(f"cabine_joint_hublot{k}_{cote}", f, P.ellipse(yc, zc, r, r, n=32), (0.035, 0.035)))
    return objs


def cloison(nom, Y, z_max, mat):
    """Cloison transversale à Y (sous z_max), du bord des parois au centre."""
    bm = bmesh.new()
    n = 96
    pts = [interieur(Y, 2 * math.pi * i / n) for i in range(n)]
    pts = [Vector((p.x, Y, min(p.z, z_max))) for p in pts]
    c = bm.verts.new(Vector((0.0, Y, (max(p.z for p in pts) + min(p.z for p in pts)) / 2)))
    ring = [bm.verts.new(p) for p in pts]
    for i in range(n):
        bm.faces.new((c, ring[i], ring[(i + 1) % n]))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    return bm, nom, mat


def plancher():
    bm = bmesh.new()
    ys = [Y_AV - 0.05 - i * 0.1 for i in range(int((Y_AV - 0.05 - Y_AR) / 0.1) + 1)]
    rangs = []
    for Y in ys:
        x = abs(interieur(Y, P.a_cote(Y, Z_PLANCHER, 1)).x) - 0.005
        rangs.append([bm.verts.new((-x, Y, Z_PLANCHER)), bm.verts.new((0.0, Y, Z_PLANCHER)), bm.verts.new((x, Y, Z_PLANCHER))])
    grille(bm, rangs)
    commun.orienter(bm, lambda c: Vector((0, 0, 1)))
    return objet("cabine_plancher", bm, mats=("moquette",), lisse=False, recalc=False)


def boite(nom, centre, taille, mat, biseau=0.025, rot_x=0.0):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(taille), verts=bm.verts)
    if biseau > 0:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=biseau, segments=3, affect="EDGES", profile=0.5)
    m = Matrix.Translation(Vector(centre)) @ Matrix.Rotation(rot_x, 4, "X")
    bmesh.ops.transform(bm, matrix=m, verts=bm.verts)
    return objet(nom, bm, mats=(mat,), angle=35.0)


def siege(nom, x, y, haut_assise=0.16):
    objs = []
    objs.append(boite(f"{nom}_pied", (x, y, (Z_PLANCHER + haut_assise - 0.06) / 2), (0.36, 0.40, haut_assise - Z_PLANCHER - 0.06), "noir_mat", biseau=0.01))
    objs.append(boite(f"{nom}_assise", (x, y, haut_assise), (0.50, 0.52, 0.13), "cuir", biseau=0.04))
    objs.append(boite(f"{nom}_dossier", (x, y - 0.30, haut_assise + 0.38), (0.50, 0.12, 0.66), "cuir", biseau=0.045, rot_x=math.radians(-12)))
    objs.append(boite(f"{nom}_appui_tete", (x, y - 0.37, haut_assise + 0.82), (0.30, 0.10, 0.18), "cuir", biseau=0.035, rot_x=math.radians(-12)))
    # Passepoil clair au milieu de l'assise et du dossier (cuir surpiqué).
    objs.append(boite(f"{nom}_bande", (x, y - 0.235, haut_assise + 0.38), (0.18, 0.012, 0.58), "cuir_clair", biseau=0.004, rot_x=math.radians(-12)))
    return objs


def construire():
    objs = [parois()]
    objs += joints()
    for (nom, Y, zmax, mat) in (("cabine_cloison_avant", 1.80, 0.74, "sombre"), ("cabine_cloison_arriere", Y_AR + 0.002, 2.0, "garnissage")):
        bm, n, m = cloison(nom, Y, zmax, mat)
        commun.orienter(bm, (lambda c: Vector((0, -1, 0))) if Y > 0 else (lambda c: Vector((0, 1, 0))))
        objs.append(objet(n, bm, mats=(m,), lisse=False, recalc=False))
    objs.append(plancher())
    # Sièges : pilote et instructeur devant, deux passagers derrière.
    for x, cote in ((-0.26, "g"), (0.26, "d")):
        objs += siege(f"cabine_siege_avant_{cote}", x, 1.00)
        objs += siege(f"cabine_siege_arriere_{cote}", x, -0.05, haut_assise=0.10)
    # Console centrale (sélecteur de carburant, trim) et accoudoirs.
    objs.append(boite("cabine_console", (0.0, 1.30, -0.12), (0.17, 0.80, 0.46), "sombre", biseau=0.02))
    objs.append(boite("cabine_console_dessus", (0.0, 1.30, 0.115), (0.19, 0.82, 0.02), "garnissage_clair", biseau=0.008))
    for s, cote in ((1, "d"), (-1, "g")):
        for (y0, y1) in ((0.50, 1.55), (-0.55, 0.30)):
            ym = (y0 + y1) / 2
            x = abs(interieur(ym, P.a_cote(ym, 0.38, 1)).x) - 0.06
            objs.append(boite(f"cabine_accoudoir_{cote}_{int(y0 * 10)}", (s * x, ym, 0.38), (0.10, y1 - y0, 0.07), "garnissage_clair", biseau=0.02))
    return objs
