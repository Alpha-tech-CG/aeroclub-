"""Fuselage du C172 : peau, nez du capot et entrées d'air, pare-brise, vitres,
portes, trappes, lignes de tôles, poignées.

La peau est une surface paramétrée S(Y, a) : à chaque abscisse Y, une coupe
« super-ellipse » (exposants différents dessus / dessous, flancs rentrants
vers le haut) dont la hauteur, la largeur et la forme suivent les stations
relevées sur le plan (vue de côté, vue de dessus, coupes 1-1 à 7-7). Les
vitres, joints et trappes sont posés exactement sur cette surface.
"""
import math

import bmesh
from mathutils import Vector

from commun import S_PX, Yp, Zp, Z_AXE_HELICE, grille, objet, orienter, pchip

# (x plan, dessus y, dessous y, demi-largeur px, exposant dessus, exposant
# dessous, rentrée des flancs en haut) — du nez du capot au cône de queue.
STATIONS = [
    (93, 333, 414, 56, 2.4, 2.3, 0.00),
    (97, 330, 418, 60, 2.6, 2.4, 0.00),
    (105, 328, 428, 66, 2.8, 2.6, 0.00),
    (125, 325, 440, 71, 3.0, 2.8, 0.02),
    (150, 322, 448, 74, 3.1, 3.0, 0.03),
    (200, 315, 455, 78, 3.2, 3.2, 0.04),
    (240, 308, 457, 82, 3.2, 3.4, 0.05),
    (265, 304, 457, 83, 3.0, 3.6, 0.06),
    (285, 290, 457, 84, 2.6, 3.8, 0.10),
    (305, 275, 457, 85, 2.4, 4.0, 0.12),
    (325, 258, 456, 86, 2.4, 4.2, 0.13),
    (345, 242, 455, 87, 2.6, 4.4, 0.12),
    (365, 233, 454, 87, 3.0, 4.6, 0.10),
    (390, 229, 453, 87, 3.4, 4.8, 0.08),
    (500, 229, 449, 87, 3.4, 5.0, 0.07),
    (570, 232, 445, 86, 3.4, 5.0, 0.07),
    (595, 245, 440, 85, 3.2, 4.6, 0.07),
    (620, 258, 432, 83, 3.0, 4.2, 0.06),
    (650, 270, 422, 80, 2.8, 3.8, 0.05),
    (685, 284, 413, 77, 2.7, 3.4, 0.04),
    (720, 286, 408, 73, 2.7, 3.2, 0.03),
    (800, 286, 397, 64, 2.7, 3.0, 0.02),
    (900, 286, 383, 51, 2.6, 2.8, 0.01),
    (1000, 287, 368, 38, 2.5, 2.6, 0.00),
    (1080, 289, 357, 27, 2.4, 2.5, 0.00),
    (1130, 291, 350, 19, 2.3, 2.4, 0.00),
    (1150, 293, 347, 14, 2.2, 2.2, 0.00),
    (1158, 300, 342, 6, 2.0, 2.0, 0.00),
    (1160, 315, 330, 1, 2.0, 2.0, 0.00),
]
X_NEZ, X_QUEUE = STATIONS[0][0], STATIONS[-1][0]
Y_NEZ, Y_QUEUE = Yp(X_NEZ), Yp(X_QUEUE)
_xs = [s[0] for s in STATIONS]
_haut = pchip(_xs, [Zp(s[1]) for s in STATIONS])
_bas = pchip(_xs, [Zp(s[2]) for s in STATIONS])
_larg = pchip(_xs, [s[3] / S_PX for s in STATIONS])
_et = pchip(_xs, [s[4] for s in STATIONS])
_eb = pchip(_xs, [s[5] for s in STATIONS])
_ret = pchip(_xs, [s[6] for s in STATIONS])

NA = 112  # points sur le tour


def x_plan(Y):
    return 20.0 + (2.59 - Y) * S_PX


def coupe(Y):
    x = x_plan(Y)
    return _haut(x), _bas(x), _larg(x), _et(x), _eb(x), _ret(x)


def S(Y, a):
    """Point de la peau à l'abscisse Y, angle a (0 : flanc droit, π/2 : dessus)."""
    zt, zb, w, et, eb, ret = coupe(Y)
    zc, h = (zt + zb) / 2, (zt - zb) / 2
    c, s = math.cos(a), math.sin(a)
    e = et if s > 0 else eb
    x = w * math.copysign(abs(c) ** (2 / e), c)
    dz = math.copysign(abs(s) ** (2 / e), s)
    if dz > 0:
        x *= 1.0 - ret * dz**1.5
    return Vector((x, Y, zc + h * dz))


def centre(Y):
    zt, zb = _haut(x_plan(Y)), _bas(x_plan(Y))
    return (zt + zb) / 2


def N(Y, a):
    """Normale extérieure."""
    e = 1e-4
    du = S(Y, a + e) - S(Y, a - e)
    dv = S(Y + e, a) - S(Y - e, a)
    n = du.cross(dv)
    p = S(Y, a)
    if n.dot(Vector((p.x, 0, p.z - centre(Y)))) < 0:
        n = -n
    return n.normalized()


def a_cote(Y, z, s=1):
    """Angle du point de flanc (côté s) à la hauteur z."""
    zt, zb, w, et, eb, ret = coupe(Y)
    zc, h = (zt + zb) / 2, (zt - zb) / 2
    dz = max(-0.999, min(0.999, (z - zc) / h))
    e = et if dz > 0 else eb
    a = math.asin(math.copysign(abs(dz) ** (e / 2), dz))
    return a if s > 0 else math.pi - a


def a_dessus(Y, x, haut=True):
    """Angle du point du dessus (ou du dessous) d'abscisse latérale x."""
    lo, hi = (0.0, math.pi / 2) if haut else (-math.pi / 2, 0.0)
    ax = abs(x)
    for _ in range(50):
        m = (lo + hi) / 2
        px = abs(S(Y, m).x)
        # Dessus : x décroît quand a monte ; dessous : x croît quand a monte.
        if (px > ax) == haut:
            lo = m
        else:
            hi = m
    a = (lo + hi) / 2
    if x < 0:
        a = math.pi - a if haut else -math.pi - a
    return a


def sur(Y, a, off):
    return S(Y, a) + N(Y, a) * off


def dehors(c):
    return Vector((c.x, 0, c.z - centre(c.y)))


# ---------------------------------------------------------------------------
# Outils de dessin sur la peau
# ---------------------------------------------------------------------------
def rect_arrondi(u0, u1, v0, v1, r, n=6):
    """Contour (u, v) d'un rectangle à coins arrondis, sens direct."""
    pts = []
    for cu, cv, a0 in ((u1 - r, v0 + r, -math.pi / 2), (u1 - r, v1 - r, 0.0), (u0 + r, v1 - r, math.pi / 2), (u0 + r, v0 + r, math.pi)):
        for k in range(n + 1):
            a = a0 + math.pi / 2 * k / n
            pts.append((cu + r * math.cos(a), cv + r * math.sin(a)))
    return pts


def poly_arrondi(pts, r, n=5):
    """Polygone (u, v) aux coins arrondis (rayon r)."""
    out = []
    m = len(pts)
    for i in range(m):
        p0, p1, p2 = Vector(pts[i - 1]), Vector(pts[i]), Vector(pts[(i + 1) % m])
        d0, d1 = (p0 - p1).normalized(), (p2 - p1).normalized()
        rr = min(r, (p0 - p1).length * 0.45, (p2 - p1).length * 0.45)
        a, b = p1 + d0 * rr, p1 + d1 * rr
        for k in range(n + 1):
            t = k / n
            q = (1 - t) ** 2 * a + 2 * (1 - t) * t * p1 + t * t * b
            out.append((q.x, q.y))
    return out


def ruban(bm, params, larg, off, ferme=True):
    """Bande de largeur `larg` posée sur la peau le long de points (Y, a)."""
    n = len(params)
    pts = [sur(Y, a, off) for Y, a in params]
    nrm = [N(Y, a) for Y, a in params]
    rangs = [[], []]
    for i in range(n):
        if ferme:
            t = pts[(i + 1) % n] - pts[i - 1]
        else:
            t = pts[min(i + 1, n - 1)] - pts[max(i - 1, 0)]
        b = nrm[i].cross(t).normalized() * (larg / 2)
        rangs[0].append(bm.verts.new(pts[i] - b))
        rangs[1].append(bm.verts.new(pts[i] + b))
    grille(bm, rangs, fermer_u=ferme)


def tache(bm, params, off, k=8):
    """Surface posée sur la peau à l'intérieur d'un contour (Y, a) : anneaux
    concentriques resserrés vers le centre du contour (dans l'espace (Y, a))."""
    cy = sum(p[0] for p in params) / len(params)
    ca = sum(p[1] for p in params) / len(params)
    rangs = []
    for j in range(k):
        f = 1 - j / k
        rangs.append([bm.verts.new(sur(cy + (Y - cy) * f, ca + (a - ca) * f, off)) for Y, a in params])
    grille(bm, rangs, fermer_u=True)
    c = bm.verts.new(sur(cy, ca, off))
    n = len(params)
    for i in range(n):
        bm.faces.new((rangs[-1][i], rangs[-1][(i + 1) % n], c))


def cote_vers_params(pts, s):
    return [(Y, a_cote(Y, z, s)) for Y, z in pts]


def dessus_vers_params(pts, haut=True):
    return [(Y, a_dessus(Y, x, haut)) for Y, x in pts]


def coupe_params(Y, n=NA):
    return [(Y, 2 * math.pi * i / n) for i in range(n)]


# ---------------------------------------------------------------------------
# Peau
# ---------------------------------------------------------------------------
def abscisses():
    """Stations du maillage : serrées au nez, au pare-brise et en bout de queue."""
    ys = []
    x = X_NEZ
    while x < X_QUEUE:
        ys.append(Yp(x))
        pas = 2.5 if x < 110 else 4.0 if x < 400 else 6.0 if x < 700 else 9.0 if x < 1130 else 2.0
        x += pas
    ys.append(Yp(X_QUEUE))
    return ys


def dans_poly(u, v, poly):
    """Point (u, v) dans le polygone (liste de (u, v)) ?"""
    dedans = False
    n = len(poly)
    for i in range(n):
        (u1, v1), (u2, v2) = poly[i], poly[(i + 1) % n]
        if (v1 > v) != (v2 > v) and u < u1 + (v - v1) * (u2 - u1) / (v2 - v1):
            dedans = not dedans
    return dedans


def dans_ouverture(Y, a):
    """Le point (Y, a) de la peau est-il sous une vitre ou une porte ?
    (vitres transparentes en vue extérieure : la peau y est percée)."""
    a = math.atan2(math.sin(a), math.cos(a))
    p = S(Y, a)
    angles, y_ar, y_av = _contour_pb()
    if angles[0] <= a <= angles[-1] and y_ar(a) <= Y <= y_av(a):
        return True
    if abs(math.cos(a)) > 0.25:
        if dans_poly(Y, p.z, PORTE) or dans_poly(Y, p.z, VITRE_ARRIERE):
            return True
    if math.sin(a) > 0.3 and dans_poly(Y, p.x / coupe(Y)[2], LUNETTE):
        return True
    return False


_PB = []


def _contour_pb():
    if not _PB:
        _PB.append(contour_pare_brise())
    return _PB[0]


def peau():
    """Peau du fuselage, percée sous les vitres et aux portes : faces
    entièrement dans une ouverture retirées, puis chaque sommet resté dedans
    glissé le long d'une arête jusqu'au bord exact (pas d'escalier)."""
    bm = bmesh.new()
    params = {}
    rangs = []
    for Y in abscisses():
        rang = []
        for i in range(NA):
            a = 2 * math.pi * i / NA
            v = bm.verts.new(S(Y, a))
            params[v] = (Y, a)
            rang.append(v)
        rangs.append(rang)
    grille(bm, rangs, fermer_u=True)
    # Bout du cône de queue fermé.
    bm.faces.new(rangs[-1])
    dedans = {v: dans_ouverture(*params[v]) for v in params}
    trou = [f for f in bm.faces if all(dedans[v] for v in f.verts)]
    bmesh.ops.delete(bm, geom=trou, context="FACES_ONLY")
    for v in list(params):
        if not v.is_valid or not v.link_faces or not dedans[v]:
            continue
        best = None
        for e in v.link_edges:
            w = e.other_vert(v)
            if dedans.get(w, True):
                continue
            (y0, a0), (y1, a1) = params[v], params[w]
            if a1 - a0 > math.pi:
                a1 -= 2 * math.pi
            elif a0 - a1 > math.pi:
                a1 += 2 * math.pi
            lo, hi = 0.0, 1.0  # lo dedans, hi dehors
            for _ in range(24):
                m = (lo + hi) / 2
                if dans_ouverture(y0 + (y1 - y0) * m, a0 + (a1 - a0) * m):
                    lo = m
                else:
                    hi = m
            q = S(y0 + (y1 - y0) * hi, a0 + (a1 - a0) * hi)
            if best is None or (q - v.co).length < (best - v.co).length:
                best = q
        if best is not None:
            v.co = best
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.is_valid and not v.link_faces], context="VERTS")
    orienter(bm, dehors)
    return objet("fuselage", bm, angle=55.0, recalc=False)


# ---------------------------------------------------------------------------
# Nez du capot : face avant bombée autour du cône, deux entrées d'air rondes
# ---------------------------------------------------------------------------
R_CONE = 0.158
BOMBE = 0.055  # avancée de la face avant au pied du cône
Y_CONE_BASE = 2.145
# Entrées d'air de part et d'autre du cône (x, z, demi-axes), dans la face avant.
ENTREES = [(s * 0.236, -0.39, 0.074, 0.062) for s in (-1, 1)]


def dans_entree(x, z, marge=1.0):
    return any(((x - cx) / (rx * marge)) ** 2 + ((z - cz) / (rz * marge)) ** 2 < 1 for cx, cz, rx, rz in ENTREES)


def nez():
    bm = bmesh.new()
    axe = Vector((0, 0, Z_AXE_HELICE))
    K = 26
    rangs = []
    for k in range(K + 1):
        t = k / K
        rang = []
        for i in range(NA):
            o = S(Y_NEZ, 2 * math.pi * i / NA)
            d = Vector((o.x, 0, o.z - axe.z))
            ip = axe + d.normalized() * R_CONE
            p = ip + (Vector((o.x, 0, o.z)) - ip) * t
            # Face légèrement bombée : en avant près du cône, raccord au bord.
            p.y = Y_NEZ + BOMBE * (1 - t * t) ** 0.7
            rang.append(bm.verts.new(p))
        rangs.append(rang)
    faces = grille(bm, rangs, fermer_u=True)
    trous = [f for f in faces if dans_entree(f.calc_center_median().x, f.calc_center_median().z)]
    bmesh.ops.delete(bm, geom=trous, context="FACES")
    orienter(bm, lambda c: Vector((0, 1, 0)))
    objs = [objet("nez_capot", bm, angle=50.0, recalc=False)]

    # Entrées d'air : lèvre arrondie (peinte) et conduit sombre vers le moteur.
    for i, (cx, cz, rx, rz) in enumerate(ENTREES):
        bm = bmesh.new()
        n = 40

        def anneau(f, y):
            return [bm.verts.new((cx + rx * f * math.cos(2 * math.pi * j / n), y, cz + rz * f * math.sin(2 * math.pi * j / n))) for j in range(n)]

        d = math.hypot(cx, cz - Z_AXE_HELICE)
        t_e = (d - R_CONE) / 0.17
        y_face = Y_NEZ + BOMBE * max(1 - t_e * t_e, 0.0) ** 0.7
        levre = [anneau(1.12, y_face - 0.004), anneau(1.06, y_face + 0.006), anneau(0.98, y_face + 0.004), anneau(0.95, y_face - 0.012)]
        grille(bm, levre, fermer_u=True)
        orienter(bm, lambda c: Vector((0, 1, 0)) + Vector((c.x - cx, 0, c.z - cz)) * 2)
        objs.append(objet(f"levre_entree_{i}", bm, angle=70.0, recalc=False))
        bm = bmesh.new()
        conduit = [anneau(0.95, y_face - 0.012), anneau(0.9, y_face - 0.08), anneau(0.8, y_face - 0.16)]
        grille(bm, conduit, fermer_u=True)
        bm.faces.new(conduit[-1])
        orienter(bm, lambda c: Vector((cx - c.x, 0.3, cz - c.z)))
        objs.append(objet(f"conduit_entree_{i}", bm, mats=("sombre",), recalc=False))
    return objs


# ---------------------------------------------------------------------------
# Vitrages
# ---------------------------------------------------------------------------
Y_PB_BASE = Yp(265)  # base du pare-brise sur l'axe


def z_bas_pb(Y):
    """Bord bas du pare-brise (plan incliné : il descend sur les côtés)."""
    return Zp(304) + 0.269 * (Y - Y_PB_BASE)


def y_arriere_pb(z):
    """Bord arrière du pare-brise (montant avant), caché sous l'aile en haut."""
    return 0.40 + 0.11 * min(max((z + 0.24) / 0.62, 0.0), 1.0)


def contour_pare_brise():
    def y_av(a):
        lo, hi = 0.38, 1.06
        for _ in range(40):
            m = (lo + hi) / 2
            if S(m, a).z > z_bas_pb(m):
                lo = m
            else:
                hi = m
        return (lo + hi) / 2

    def y_ar(a):
        Y = 0.45
        for _ in range(4):
            Y = y_arriere_pb(S(Y, a).z)
        return Y

    a_d = a_cote(0.40, z_bas_pb(0.40) + 0.002, 1)
    n = 48
    angles = [a_d + (math.pi - 2 * a_d) * i / n for i in range(n + 1)]
    return angles, y_ar, y_av


def pare_brise():
    angles, y_ar, y_av = contour_pare_brise()
    bm = bmesh.new()
    K = 16
    rangs = []
    for k in range(K + 1):
        t = k / K
        rangs.append([bm.verts.new(sur(y_ar(a) + (y_av(a) - y_ar(a)) * t, a, 0.003)) for a in angles])
    grille(bm, rangs)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    orienter(bm, dehors)
    objs = [objet("pare_brise", bm, mats=("vitre",), angle=80.0, recalc=False)]
    # Joint noir le long du bord bas et des montants.
    bm = bmesh.new()
    bord = [(y_av(a), a) for a in angles] + [(y_ar(a), a) for a in reversed(angles)]
    ruban(bm, bord, 0.018, 0.0036)
    orienter(bm, dehors)
    objs.append(objet("joint_pare_brise", bm, mats=("joint_vitre",), recalc=False))
    return objs


# Vitre de porte et vitre latérale arrière (Y, z), et lunette arrière (Y, x).
VITRE_PORTE = rect_arrondi(Yp(495), Yp(380), Zp(322), Zp(270), 0.06)
VITRE_ARRIERE = poly_arrondi([(Yp(510), Zp(322)), (Yp(625), Zp(318)), (Yp(622), Zp(290)), (Yp(590), Zp(268)), (Yp(510), Zp(272))], 0.07)
# Lunette arrière : sur le dessus du pan incliné, en (Y, fraction de la demi-largeur locale).
LUNETTE = rect_arrondi(Yp(683), Yp(605), -0.62, 0.62, 0.12)


def vitre(nom, params):
    objs = []
    bm = bmesh.new()
    tache(bm, params, 0.003)
    orienter(bm, dehors)
    objs.append(objet(nom, bm, mats=("vitre",), angle=80.0, recalc=False))
    bm = bmesh.new()
    ruban(bm, params, 0.016, 0.0036)
    orienter(bm, dehors)
    objs.append(objet("joint_" + nom, bm, mats=("joint_vitre",), recalc=False))
    return objs


def vitrages():
    objs = pare_brise()
    for s, cote in ((1, "d"), (-1, "g")):
        objs += vitre(f"vitre_arriere_{cote}", cote_vers_params(VITRE_ARRIERE, s))
    objs += vitre("lunette", [(Y, a_dessus(Y, v * coupe(Y)[2])) for Y, v in LUNETTE])
    return objs


# ---------------------------------------------------------------------------
# Portes, trappes, lignes de tôles, poignées
# ---------------------------------------------------------------------------
PORTE = rect_arrondi(Yp(500), Yp(373), Zp(428), Zp(262), 0.07)
SOUTE = rect_arrondi(Yp(667), Yp(602), Zp(416), Zp(325), 0.05)  # côté gauche
TRAPPE_HUILE = rect_arrondi(Yp(232), Yp(190), -0.29, -0.12, 0.025)
Y_CLOISON = Yp(250)  # joint capot / fuselage
Z_JOINT_CAPOT = -0.52


def joints():
    bm = bmesh.new()
    L = 0.005
    for s in (1, -1):
        ruban(bm, cote_vers_params(PORTE, s), L, 0.0008)
        # Capot : joint horizontal (demi-coquilles haute et basse).
        ys = [Y_NEZ - 0.02 - (Y_NEZ - 0.02 - Y_CLOISON) * k / 40 for k in range(41)]
        ruban(bm, [(Y, a_cote(Y, Z_JOINT_CAPOT, s)) for Y in ys], L, 0.0008, ferme=False)
    ruban(bm, cote_vers_params(SOUTE, -1), L, 0.0008)
    ruban(bm, dessus_vers_params(TRAPPE_HUILE), L, 0.0008)
    # Cloison pare-feu, et jonctions des tôles du cône arrière.
    for Y in (Y_CLOISON, Yp(700), Yp(860), Yp(1010)):
        ruban(bm, coupe_params(Y, 96), L, 0.0008)
    orienter(bm, dehors)
    objs = [objet("joints", bm, mats=("joint",), recalc=False)]

    # Attaches rapides du capot le long du joint horizontal.
    bm = bmesh.new()
    for s in (1, -1):
        Y = Y_NEZ - 0.12
        while Y > Y_CLOISON + 0.05:
            a = a_cote(Y, Z_JOINT_CAPOT + 0.012, s)
            disque(bm, Y, a, 0.0065, 0.0009)
            Y -= 0.14
    orienter(bm, dehors)
    objs.append(objet("attaches_capot", bm, mats=("acier",), recalc=False))

    # Serrure de soute, prise de pression statique (gauche, devant la porte).
    bm_creux = bmesh.new()
    disque(bm_creux, Yp(640), a_cote(Yp(640), Zp(400), -1), 0.009, 0.0012)
    disque(bm_creux, Yp(330), a_cote(Yp(330), Zp(395), -1), 0.006, 0.0012)
    orienter(bm_creux, dehors)
    objs.append(objet("creux_poignees", bm_creux, mats=("noir",), recalc=False))
    return objs


def disque(bm, Y, a, r, off, n=10):
    """Petit disque posé sur la peau (centre Y, a)."""
    p = sur(Y, a, off)
    nrm = N(Y, a)
    u = nrm.cross(Vector((0, 1, 0)))
    if u.length < 1e-6:
        u = nrm.cross(Vector((1, 0, 0)))
    u.normalize()
    v = nrm.cross(u)
    c = bm.verts.new(p)
    ring = [bm.verts.new(p + (u * math.cos(2 * math.pi * k / n) + v * math.sin(2 * math.pi * k / n)) * r) for k in range(n)]
    for k in range(n):
        bm.faces.new((c, ring[k], ring[(k + 1) % n]))


def boite(bm, c, taille):
    sx, sy, sz = taille / 2
    vs = [bm.verts.new(c + Vector((x, y, z))) for x in (-sx, sx) for y in (-sy, sy) for z in (-sz, sz)]
    for f in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)):
        bm.faces.new([vs[i] for i in f])


# ---------------------------------------------------------------------------
# Échappement (sous le capot, à droite) et sortie de la jambe avant
# ---------------------------------------------------------------------------
def dessous_capot():
    from commun import barre

    objs = []
    Y = Yp(205)
    z_bas = S(Y, -math.pi / 2).z
    objs.append(barre((0.20, Y, z_bas + 0.06), (0.235, Y - 0.16, z_bas - 0.12), [(0.0, 0.026), (1.0, 0.024)], "echappement", ("acier",)))
    bm = bmesh.new()
    sortie = rect_arrondi(Yp(232), Yp(205), -0.075, 0.075, 0.05, n=4)
    tache(bm, dessus_vers_params(sortie, haut=False), 0.0015, k=4)
    orienter(bm, dehors)
    objs.append(objet("sortie_jambe_avant", bm, mats=("sombre",), recalc=False))
    return objs


# ---------------------------------------------------------------------------
# Portes ouvrantes (charnières sur le chant avant), encadrements
# ---------------------------------------------------------------------------
EP_PORTE = 0.045  # épaisseur de la porte (peau + garnissage)
Y_CHARNIERE = Yp(373) - 0.012  # chant avant : axe des deux charnières


def retrecir(poly, d):
    """Contour (u, v) rapproché de son centre de `d` (m)."""
    cu = sum(p[0] for p in poly) / len(poly)
    cv = sum(p[1] for p in poly) / len(poly)
    out = []
    for u, v in poly:
        w = Vector((u - cu, v - cv))
        k = max(w.length - d, 0.0) / max(w.length, 1e-9)
        out.append((cu + w.x * k, cv + w.y * k))
    return out


def anneau_porte(bm, s, off, k=5):
    """Peau de la porte entre son contour et celui de sa vitre (mêmes nombres
    de points : rect_arrondi aux mêmes subdivisions) ; rend les faces."""
    ext = cote_vers_params(PORTE, s)
    vit = cote_vers_params(VITRE_PORTE, s)
    pe = [(Y, z) for Y, z in PORTE]
    pv = [(Y, z) for Y, z in VITRE_PORTE]
    rangs = []
    for j in range(k + 1):
        t = j / k
        rang = []
        for (ye, ze), (yv, zv) in zip(pe, pv):
            Y, z = ye + (yv - ye) * t, ze + (zv - ze) * t
            rang.append(bm.verts.new(sur(Y, a_cote(Y, z, s), off)))
        rangs.append(rang)
    return grille(bm, rangs, fermer_u=True)


def charniere_porte(s):
    """Pivot et axe (vers le haut) de la porte du côté s."""
    bas = sur(Y_CHARNIERE, a_cote(Y_CHARNIERE, Zp(400), s), 0.006)
    haut = sur(Y_CHARNIERE, a_cote(Y_CHARNIERE, Zp(300), s), 0.006)
    return (bas + haut) / 2, haut - bas


def attacher(enfants, racine):
    for o in enfants:
        mw = o.matrix_world.copy()
        o.parent = racine
        o.matrix_parent_inverse = racine.matrix_world.inverted()
        o.matrix_world = mw


def porte(s, cote):
    """Porte : peau, vitre, poignée ; chant et garnissage intérieur à part
    (« interieur_… », masqués en cockpit où l'habitacle les remplace).
    Origine sur l'axe des charnières, axe local Z = axe des charnières (le
    jeu la fait pivoter autour)."""
    params = cote_vers_params(PORTE, s)
    bm = bmesh.new()
    anneau_porte(bm, s, 0.0015)
    orienter(bm, dehors)
    pivot, axe = charniere_porte(s)
    racine = objet(f"porte_{cote}", bm, angle=60.0, recalc=False, pivot=pivot, axe=axe, axe_local="Z")
    enfants = []
    enfants += vitre(f"vitre_porte_{cote}", cote_vers_params(VITRE_PORTE, s))
    # Poignée extérieure : creux sombre + levier chromé.
    bm = bmesh.new()
    creux = rect_arrondi(Yp(487), Yp(468), Zp(352), Zp(345), 0.012, n=3)
    tache(bm, cote_vers_params(creux, s), 0.0025, k=3)
    orienter(bm, dehors)
    enfants.append(objet(f"creux_poignee_{cote}", bm, mats=("noir",), recalc=False))
    bm = bmesh.new()
    Y, z = Yp(478), Zp(348.5)
    boite(bm, sur(Y, a_cote(Y, z, s), 0.007), Vector((0.012, 0.085, 0.012)))
    enfants.append(objet(f"levier_porte_{cote}", bm, mats=("chrome",)))
    # Chant (épaisseur), garnissage intérieur et cadre de vitre, vus porte ouverte.
    bm = bmesh.new()
    exterieur = [bm.verts.new(sur(Y, a, 0.0015)) for Y, a in params]
    dedans = [bm.verts.new(sur(Y, a, -EP_PORTE)) for Y, a in params]
    chant = grille(bm, [exterieur, dedans], fermer_u=True)
    vp = cote_vers_params(VITRE_PORTE, s)
    vext = [bm.verts.new(sur(Y, a, 0.0)) for Y, a in vp]
    vint = [bm.verts.new(sur(Y, a, -EP_PORTE)) for Y, a in vp]
    chant += grille(bm, [vint, vext], fermer_u=True)
    garni = anneau_porte(bm, s, -EP_PORTE)
    bm.normal_update()
    cy = sum(p[0] for p in params) / len(params)
    ca = sum(p[1] for p in params) / len(params)
    centre_porte = sur(cy, ca, -EP_PORTE / 2)
    nrm_porte = N(cy, ca)
    inv = []
    for k, f in enumerate(chant):
        m = f.calc_center_median() - centre_porte
        m -= nrm_porte * m.dot(nrm_porte)
        # Chant extérieur : vers le dehors du contour ; cadre de vitre : vers le trou.
        if (f.normal.dot(m) < 0) == (k < len(params)):
            inv.append(f)
    for f in garni:
        if f.normal.dot(nrm_porte) > 0:
            inv.append(f)
    bmesh.ops.reverse_faces(bm, faces=inv)
    enfants.append(objet(f"interieur_porte_{cote}", bm, mats=("garnissage",), angle=40.0, recalc=False))
    attacher(enfants, racine)
    return [racine] + enfants


def encadrement(s, cote):
    """Encadrement de l'ouverture (vu porte ouverte) : retour de tôle vers
    l'intérieur et joint caoutchouc noir."""
    params = cote_vers_params(PORTE, s)
    bm = bmesh.new()
    r0 = [bm.verts.new(sur(Y, a, 0.0)) for Y, a in params]
    r1 = [bm.verts.new(sur(Y, a, -0.05)) for Y, a in params]
    grille(bm, [r0, r1], fermer_u=True)
    cy = sum(p[0] for p in params) / len(params)
    ca = sum(p[1] for p in params) / len(params)
    c = sur(cy, ca, -0.025)
    nrm = N(cy, ca)

    def vers_centre(q):
        m = c - q
        return m - nrm * m.dot(nrm)

    orienter(bm, vers_centre)
    objs = [objet(f"interieur_encadrement_{cote}", bm, mats=("peinture",), angle=50.0, recalc=False)]
    bm = bmesh.new()
    ruban(bm, cote_vers_params(retrecir(PORTE, 0.006), s), 0.012, -0.02)
    orienter(bm, dehors)
    objs.append(objet(f"interieur_joint_porte_{cote}", bm, mats=("joint_vitre",), recalc=False))
    return objs


def sortie_refroidissement():
    """Sortie d'air de refroidissement : fente au bas de l'arrière du capot
    (le C172S n'a pas de volets de capot)."""
    bm = bmesh.new()
    rect = rect_arrondi(Y_CLOISON + 0.015, Y_CLOISON + 0.115, -0.30, 0.30, 0.03, n=4)
    tache(bm, dessus_vers_params(rect, haut=False), 0.0018, k=4)
    orienter(bm, dehors)
    objs = [objet("sortie_refroidissement", bm, mats=("sombre",), recalc=False)]
    # Lèvre (bord arrière du capot inférieur) devant la fente.
    bm = bmesh.new()
    xs = [-0.31 + 0.62 * k / 30 for k in range(31)]
    ruban(bm, [(Y_CLOISON + 0.115, a_dessus(Y_CLOISON + 0.115, x, False)) for x in xs], 0.012, 0.004, ferme=False)
    orienter(bm, dehors)
    objs.append(objet("levre_refroidissement", bm, mats=("peinture",), recalc=False))
    return objs


def construire():
    objs = [peau()]
    objs += nez()
    objs += vitrages()
    objs += joints()
    objs += dessous_capot()
    objs += sortie_refroidissement()
    for s, cote in ((1, "d"), (-1, "g")):
        objs += porte(s, cote)
        objs += encadrement(s, cote)
    return objs
