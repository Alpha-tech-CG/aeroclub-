"""Voilure du C172 : ailes (NACA 2412, corde 1,63 m constante jusqu'à 2,54 m
puis effilée à 1,13 m, dièdre 1°44', vrillage de 3°), volets et ailerons
séparés (avec leur fente), saumons, feux de position, phares, haubans
profilés, bouchons de réservoir, Pitot.
"""
import math

import bmesh
from mathutils import Vector

from commun import Yp, Zp, boucle_profil, ellipsoide, barre, loft, objet

BA = Yp(337)  # bord d'attaque (droit sur toute l'envergure)
C_EMP, C_BOUT = 1.63, 1.13
B_CASSURE, B_EXT, B_SAUMON = 2.54, 5.30, 5.50
DIEDRE = math.radians(1.73)
Z_CORDE0 = Zp(215) - 0.115  # le dessus de l'emplanture affleure le toit
T, M, P = 0.12, 0.02, 0.4  # NACA 2412
N_PROFIL = 28
VOLET = (0.62, 2.54, 0.72)  # envergure début, fin, corde du longeron arrière
AILERON = (2.62, 5.02, 0.76)
FENTE = 0.012  # jeu entre partie fixe et gouverne (fraction de corde)
PHARES = (2.95, 3.25)  # phares d'atterrissage / de roulage (aile gauche)
VOLET_PIVOT = (0.69, -0.24)  # pivot virtuel du volet (fraction de corde, hauteur / corde)


def corde(b):
    if b <= B_CASSURE:
        return C_EMP
    return C_EMP - (C_EMP - C_BOUT) * min((b - B_CASSURE) / (B_EXT - B_CASSURE), 1.0)


def calage(b):
    return math.radians(1.5 - 3.0 * min(b, B_EXT) / B_EXT)


def z_corde(b):
    return Z_CORDE0 + b * math.tan(DIEDRE)


def placer(s, b, xc, zr, c=None, ba=None, dz=0.0):
    """Point de l'aile (côté s) à l'envergure b, corde xc, épaisseur relative zr."""
    c = corde(b) if c is None else c
    ba = BA if ba is None else ba
    dY, dZ = (0.25 - xc) * c, zr * c
    i = calage(b)
    yq = ba - 0.25 * c
    return (s * b, yq + dY * math.cos(i) - dZ * math.sin(i), z_corde(b) + dz + dY * math.sin(i) + dZ * math.cos(i))


def surface(s, b, xc, dessus=True):
    """Point de la peau (extrados ou intrados) à l'envergure b, corde xc."""
    from commun import naca

    yc, yt = naca(xc, T, M, P)
    return Vector(placer(s, b, xc, yc + yt if dessus else yc - yt))


def normale(s, b, xc, dessus=True):
    e = 1e-3
    du = surface(s, b, xc + e, dessus) - surface(s, b, xc - e, dessus)
    dv = surface(s, b + e, xc, dessus) - surface(s, b - e, xc, dessus)
    n = du.cross(dv).normalized()
    if (n.z < 0) == dessus:
        n = -n
    return n


def section(s, b, f0, f1, nez=False, ep=1.0, c=None, ba=None, dz=0.0):
    return [placer(s, b, x, z * ep, c, ba, dz) for x, z in boucle_profil(f0, f1, T, M, P, N_PROFIL, nez)]


def pas(b0, b1, d=0.24, extra=()):
    n = max(1, round((b1 - b0) / d))
    bs = sorted({round(b0 + (b1 - b0) * k / n, 4) for k in range(n + 1)} | {b for b in extra if b0 < b < b1})
    return bs


def marquer_longeron(faces, n_pts, mi):
    """Le dernier segment de chaque boucle (longeron arrière) devient sombre."""
    for k, f in enumerate(faces):
        if k % n_pts == n_pts - 1 and k < len(faces) - 2:
            f.material_index = mi


def aile(s, cote):
    objs = []
    bm = bmesh.new()
    n_pts = len(boucle_profil(0, 1, T, M, P, N_PROFIL))
    # Emplanture (au-dessus de la cabine), zone pleine.
    loft(bm, [section(s, b, 0, 1) for b in pas(0.0, VOLET[0])])
    # Zone des volets : partie fixe jusqu'au longeron.
    faces, _ = loft(bm, [section(s, b, 0, VOLET[2]) for b in pas(VOLET[0], VOLET[1])])
    marquer_longeron(faces, n_pts, 1)
    loft(bm, [section(s, b, 0, 1) for b in (VOLET[1], AILERON[0])])
    # Zone des ailerons (avec les stations des phares, pour la vitre).
    bs = pas(AILERON[0], AILERON[1], extra=PHARES)
    faces, rangs = loft(bm, [section(s, b, 0, AILERON[2]) for b in bs])
    marquer_longeron(faces, n_pts, 1)
    if s < 0:
        # Logement des phares : peau sombre sous la vitre, près du bord d'attaque.
        k0, k1 = bs.index(PHARES[0]), bs.index(PHARES[1])
        for k in range(k0, k1):
            for i in range(n_pts):
                if abs(i - N_PROFIL) <= 3:
                    faces[k * n_pts + i].material_index = 2
    loft(bm, [section(s, b, 0, 1) for b in pas(AILERON[1], B_EXT, 0.14)])
    # Saumon : le bord d'attaque recule, l'épaisseur fond, le bout s'abaisse.
    saumon = [(0.00, 1.00, 0.000), (0.012, 0.97, -0.004), (0.04, 0.88, -0.012), (0.09, 0.72, -0.024), (0.17, 0.48, -0.036), (0.27, 0.22, -0.044), (0.33, 0.06, -0.046)]
    secs = []
    for k, (recul, ep, dz) in enumerate(saumon):
        b = B_EXT + (B_SAUMON - B_EXT) * k / (len(saumon) - 1)
        c0 = corde(B_EXT)
        secs.append(section(s, B_EXT, 0, 1, ep=ep, c=c0 - recul, ba=BA - recul, dz=dz))
        secs[-1] = [(s * b, y, z) for _, y, z in secs[-1]]
    loft(bm, secs)
    objs.append(objet(f"aile_{cote}", bm, mats=("peinture", "joint", "sombre"), angle=35.0))

    # Volet à fente (type Fowler) : sur le C172 il roule dans des rails courbes,
    # recule puis s'abaisse. Mouvement reproduit par une rotation autour d'un
    # pivot virtuel situé sous l'intrados (VOLET_PIVOT) : à 30°, le bord
    # d'attaque du volet recule d'environ 0,2 m et ouvre la fente.
    bm = bmesh.new()
    b0, b1 = VOLET[0] + 0.01, VOLET[1] - 0.01
    loft(bm, [section(s, b, VOLET[2] + FENTE, 1, nez=True) for b in pas(b0, b1)])
    p0, p1 = Vector(placer(s, b0, *VOLET_PIVOT)), Vector(placer(s, b1, *VOLET_PIVOT))
    objs.append(objet(f"volet_{cote}", bm, angle=35.0, pivot=(p0 + p1) / 2, axe=(p1 - p0) * s, axe_local="X"))
    # (Rails et galets sont dans l'aile, invisibles volets rentrés.)
    # Aileron : pivot sur la charnière.
    bm = bmesh.new()
    b0, b1 = AILERON[0] + 0.01, AILERON[1] - 0.01
    loft(bm, [section(s, b, AILERON[2] + FENTE, 1, nez=True) for b in pas(b0, b1)])
    xh = AILERON[2] + FENTE + 0.03
    p0, p1 = Vector(placer(s, b0, xh, 0.0)), Vector(placer(s, b1, xh, 0.0))
    nom = "aileron_g" if s < 0 else "aileron_d"
    objs.append(objet(nom, bm, angle=35.0, pivot=(p0 + p1) / 2, axe=(p1 - p0) * s, axe_local="X"))
    return objs


def feux(s, cote):
    """Feu de position (rouge à gauche, vert à droite), strobe, verrine."""
    objs = []
    p = Vector(placer(s, B_SAUMON - 0.03, 0.10, 0.0, c=corde(B_EXT) - 0.30, ba=BA - 0.30, dz=-0.045))
    p.x = s * (B_SAUMON - 0.01)
    objs.append(ellipsoide(p, (0.035, 0.05, 0.026), f"feu_position_{cote}", "feu_rouge" if s < 0 else "feu_vert"))
    objs.append(ellipsoide(p + Vector((0, -0.07, 0)), (0.03, 0.035, 0.022), f"strobe_{cote}", "feu_blanc"))
    objs.append(ellipsoide(p + Vector((s * -0.005, -0.03, 0)), (0.045, 0.11, 0.034), f"verrine_{cote}", "lentille"))
    return objs, p


def phares():
    """Deux phares derrière une vitre au bord d'attaque gauche."""
    objs = []
    for b in (3.03, 3.17):
        p = Vector(placer(-1, b, 0.012, 0.0))
        objs.append(ellipsoide(p + Vector((0, -0.01, 0)), (0.05, 0.02, 0.04), f"phare_{b:.2f}", "chrome"))
    bm = bmesh.new()
    secs = []
    for b in (PHARES[0] + 0.01, (PHARES[0] + PHARES[1]) / 2, PHARES[1] - 0.01):
        pts = []
        for x, z in boucle_profil(0, 0.06, T, M, P, 8):
            q = Vector(placer(-1, b, x, z))
            c = Vector(placer(-1, b, 0.08, 0.0))
            pts.append(q + (q - c).normalized() * 0.003)
        secs.append(pts)
    loft(bm, secs, fermer=False, boucher=False)
    objs.append(objet("vitre_phares", bm, mats=("lentille",), angle=80.0))
    return objs


HAUBAN_FUS = (0.53, Yp(340), Zp(437) + 0.02)
B_HAUBAN = 2.55


def hauban(s, cote):
    """Hauban profilé (goutte d'eau), du bas du fuselage à l'aile, avec manchons."""
    a = Vector((s * HAUBAN_FUS[0], HAUBAN_FUS[1], HAUBAN_FUS[2]))
    w = Vector(placer(s, B_HAUBAN, 0.20, -0.04))
    d = (w - a).normalized()
    e = Vector((0, 1, 0)) - d * d.y
    e.normalize()
    t = d.cross(e).normalized()
    prof = boucle_profil(0, 1, 0.34, 0.0, 0.4, 10)
    secs = []
    for u, k in ((0.0, 1.5), (0.025, 1.5), (0.05, 1.0), (0.5, 1.0), (0.95, 1.0), (0.975, 1.6), (1.0, 1.6)):
        c = a + (w - a) * u
        ch = 0.13 * k
        secs.append([c + e * ((0.4 - x) * ch) + t * (z * ch) for x, z in prof])
    bm = bmesh.new()
    loft(bm, secs)
    return objet(f"hauban_{cote}", bm, angle=40.0)


def details_aile(s, cote):
    objs = []
    # Bouchon de réservoir (dessus de l'aile, près de l'emplanture).
    p = Vector(placer(s, 1.95, 0.22, 0.077))
    objs.append(ellipsoide(p + Vector((0, 0, 0.004)), (0.04, 0.04, 0.008), f"bouchon_reservoir_{cote}", "chrome"))
    if s < 0:
        # Tube de Pitot sous l'aile gauche.
        q = Vector(placer(s, 3.6, 0.18, -0.06))
        objs.append(barre(q, q + Vector((0, 0.02, -0.11)), [(0, 0.012), (1, 0.010)], "pitot_mat", ("alu",), n=10))
        bout = q + Vector((0, 0.02, -0.11))
        objs.append(barre(bout + Vector((0, -0.04, 0)), bout + Vector((0, 0.22, 0)), [(0, 0.008), (0.9, 0.007), (1, 0.004)], "pitot", ("alu",), n=10))
    return objs


def aerateur(s, cote):
    """Prise d'air frais de la cabine, au bord d'attaque près de l'emplanture
    (elle alimente les aérateurs orientables du plafond)."""
    p = Vector(placer(s, 0.70, 0.004, -0.012))
    return [ellipsoide(p, (0.055, 0.016, 0.022), f"aerateur_{cote}", "sombre", nu=20, nv=8)]


def lucarnes():
    """Lucarnes de toit teintées, entre les emplantures (au-dessus des sièges
    avant) : patchs posés sur l'extrados, joint noir autour."""
    from commun import grille

    objs = []
    for s, cote in ((-1, "g"), (1, "d")):
        bm = bmesh.new()
        bj = bmesh.new()
        b0, b1, x0, x1 = 0.07, 0.42, 0.16, 0.44
        nb, nx = 6, 8
        rangs = []
        for i in range(nb + 1):
            b = b0 + (b1 - b0) * i / nb
            rangs.append([bm.verts.new(surface(s, b, x0 + (x1 - x0) * j / nx) + normale(s, b, x0 + (x1 - x0) * j / nx) * 0.003) for j in range(nx + 1)])
        grille(bm, rangs)
        bm.normal_update()
        bmesh.ops.reverse_faces(bm, faces=[f for f in bm.faces if f.normal.z < 0])
        objs.append(objet(f"lucarne_{cote}", bm, mats=("vitre",), angle=80.0, recalc=False))
        # Joint : contour un peu plus grand, juste sous la vitre.
        bord = [(b0, x0 + (x1 - x0) * j / nx) for j in range(nx)] + [(b0 + (b1 - b0) * i / nb, x1) for i in range(nb)]
        bord += [(b1, x1 - (x1 - x0) * j / nx) for j in range(nx)] + [(b1 - (b1 - b0) * i / nb, x0) for i in range(nb)]
        r0, r1 = [], []
        for b, x in bord:
            cb, cx = (b0 + b1) / 2, (x0 + x1) / 2
            bo, xo = cb + (b - cb) * 1.10, cx + (x - cx) * 1.10
            r0.append(bj.verts.new(surface(s, b, x) + normale(s, b, x) * 0.002))
            r1.append(bj.verts.new(surface(s, bo, xo) + normale(s, bo, xo) * 0.002))
        grille(bj, [r0, r1], fermer_u=True)
        bj.normal_update()
        bmesh.ops.reverse_faces(bj, faces=[f for f in bj.faces if f.normal.z < 0])
        objs.append(objet(f"joint_lucarne_{cote}", bj, mats=("joint_vitre",), recalc=False))
    return objs


def construire():
    objs, feux_pos = [], {}
    objs += lucarnes()
    for s, cote in ((-1, "g"), (1, "d")):
        objs += aerateur(s, cote)
    for s, cote in ((-1, "g"), (1, "d")):
        objs += aile(s, cote)
        f, p = feux(s, cote)
        objs += f
        feux_pos[cote] = p
        objs.append(hauban(s, cote))
        objs += details_aile(s, cote)
    objs += phares()
    return objs, feux_pos
