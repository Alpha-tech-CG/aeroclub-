"""Empennage du C172 : plan fixe (3,45 m) et gouvernes de profondeur à cornes
d'équilibrage, dérive en flèche avec son arête dorsale, gouverne de
direction, feu anticollision, feu de queue, antenne VOR.
"""
import math

import bmesh
from mathutils import Vector

from commun import Yp, Zp, barre, boucle_profil, ellipsoide, loft, objet

# --- Plan fixe horizontal (vue de dessus du plan) ---
Z_PH = Zp(298)
B_PH = 1.725
Y_CHARN_PROF = Yp(1167)
Y_CORNE = Yp(1130)  # avant de la corne d'équilibrage, en bout
B_CORNE = 1.47
FENTE = 0.012
# Compensateur (tab de trim) de la gouverne DROITE : envergure début, fin, corde (m).
TAB = (0.24, 0.94, 0.11)


def ba_ph(b):
    return Yp(1043) + (Yp(1080) - Yp(1043)) * b / B_PH


def bf_ph(b):
    return Yp(1245) + (Yp(1207) - Yp(1245)) * b / B_PH


def sec_ph(s, b, y0, y1, nez=False, ep=1.0, t=0.10):
    """Section du plan fixe entre les abscisses y0 (avant) et y1 (arrière),
    prises sur la corde locale ba → bf."""
    ba, bf = ba_ph(b), bf_ph(b)
    c = ba - bf
    f0, f1 = (ba - y0) / c, (ba - y1) / c
    return [(s * b, ba - x * c, Z_PH + z * c * ep) for x, z in boucle_profil(f0, f1, t, 0.0, 0.4, 20, nez)]


def bouts(b0, b1, n):
    return [b0 + (b1 - b0) * k / n for k in range(n + 1)]


ARRONDI = [(0.0, 1.0), (0.4, 0.92), (0.7, 0.74), (0.88, 0.50), (0.97, 0.25), (1.0, 0.08)]


def plan_horizontal(s, cote):
    objs = []
    bm = bmesh.new()
    n_pts = len(boucle_profil(0, 1, 0.10, 0, 0.4, 20))
    faces, _ = loft(bm, [sec_ph(s, b, ba_ph(b), Y_CHARN_PROF) for b in bouts(0.0, B_CORNE, 6)])
    for k, f in enumerate(faces[:-2]):
        if k % n_pts == n_pts - 1:
            f.material_index = 1
    # Bout du plan fixe, devant la corne, arrondi.
    secs = []
    for u, ep in ARRONDI:
        b = B_CORNE + (B_PH - B_CORNE) * u
        secs.append(sec_ph(s, b, ba_ph(b), Y_CORNE, ep=ep))
    faces, _ = loft(bm, secs)
    for k, f in enumerate(faces[:-2]):
        if k % n_pts == n_pts - 1:
            f.material_index = 1
    objs.append(objet(f"stabilisateur_{cote}", bm, mats=("peinture", "joint"), angle=35.0))

    # Gouverne de profondeur, corne comprise : pivot sur la charnière.
    bm = bmesh.new()
    if s > 0:
        # Gouverne droite : découpe du compensateur (tab de trim) au bord de fuite.
        t0, t1 = TAB[0], TAB[1]
        loft(bm, [sec_ph(s, b, Y_CHARN_PROF - FENTE, bf_ph(b), nez=True) for b in bouts(0.11, t0, 2)])
        loft(bm, [sec_ph(s, b, Y_CHARN_PROF - FENTE, bf_ph(b) + TAB[2] + 0.004, nez=True) for b in bouts(t0, t1, 4)])
        loft(bm, [sec_ph(s, b, Y_CHARN_PROF - FENTE, bf_ph(b), nez=True) for b in bouts(t1, B_CORNE - 0.008, 3)])
    else:
        loft(bm, [sec_ph(s, b, Y_CHARN_PROF - FENTE, bf_ph(b), nez=True) for b in bouts(0.11, B_CORNE - 0.008, 6)])
    secs = []
    for u, ep in ARRONDI:
        b = B_CORNE + 0.004 + (B_PH - 0.01 - B_CORNE) * u
        secs.append(sec_ph(s, b, Y_CORNE - FENTE, bf_ph(b) + 0.03 * u * u, nez=True, ep=ep))
    loft(bm, secs)
    nom = "profondeur_g" if s < 0 else "profondeur_d"
    prof = objet(nom, bm, angle=35.0, pivot=(s * 0.8, Y_CHARN_PROF, Z_PH), axe=(1, 0, 0), axe_local="X")
    objs.append(prof)
    if s > 0:
        # Compensateur : enfant de la gouverne (il la suit), charnière sur son
        # bord d'attaque ; le jeu le braque selon le trim.
        bm = bmesh.new()
        t0, t1 = TAB[0] + 0.006, TAB[1] - 0.006
        loft(bm, [sec_ph(s, b, bf_ph(b) + TAB[2], bf_ph(b), nez=True) for b in bouts(t0, t1, 4)])
        p0 = Vector((s * t0, bf_ph(t0) + TAB[2] - 0.006, Z_PH))
        p1 = Vector((s * t1, bf_ph(t1) + TAB[2] - 0.006, Z_PH))
        tab = objet("tab_trim", bm, mats=("peinture",), angle=35.0, pivot=(p0 + p1) / 2, axe=(p1 - p0), axe_local="X")
        mw = tab.matrix_world.copy()
        tab.parent = prof
        tab.matrix_parent_inverse = prof.matrix_world.inverted()
        tab.matrix_world = mw
        objs.append(tab)
        # Guignol et biellette du compensateur sous la gouverne.
        q = Vector((s * (t0 + t1) / 2, bf_ph((t0 + t1) / 2) + TAB[2] + 0.02, Z_PH - 0.012))
        g = barre(q, q + Vector((0, -0.10, -0.004)), [(0, 0.004), (1, 0.004)], "biellette_tab", ("acier",), n=6)
        mw = g.matrix_world.copy()
        g.parent = prof
        g.matrix_parent_inverse = prof.matrix_world.inverted()
        g.matrix_world = mw
        objs.append(g)
    return objs


# --- Dérive et direction (vue de côté du plan, hauteur ramenée à la cote réelle) ---
Z_DOS = Zp(286)  # dessus du cône de queue
H_DERIVE = 0.88  # le plan donne 2,92 m de haut, le C172 en fait 2,72


def Zf(y):
    z = Zp(y)
    return Z_DOS + (z - Z_DOS) * H_DERIVE if z > Z_DOS else z


Z_HAUT = Zf(70)
Z_COUDE = Zf(255)  # fin de l'arête dorsale


def ba_derive(z):
    if z <= Z_COUDE:
        u = max(0.0, (z - Z_DOS) / (Z_COUDE - Z_DOS))
        return Yp(1045) + (Yp(880) - Yp(1045)) * (1 - u) ** 2
    return Yp(1045) + (Yp(1197) - Yp(1045)) * (z - Z_COUDE) / (Z_HAUT - Z_COUDE)


def charniere(z):
    return Yp(1160) + (Yp(1250) - Yp(1160)) * (z - Zf(290)) / (Zf(100) - Zf(290))


def bf_direction(z):
    return Yp(1242) + (Yp(1300) - Yp(1242)) * (z - Zp(340)) / (Zf(82) - Zp(340))


def derive():
    objs = []
    n_pts = len(boucle_profil(0, 1, 0.1, 0, 0.35, 20))
    bm = bmesh.new()
    zs = [Z_DOS - 0.04, Z_DOS + 0.03, Z_DOS + 0.08, Z_COUDE, 0.45, 0.75, 1.0, 1.15]
    secs = []
    for z in zs:
        y0, y1 = ba_derive(max(z, Z_DOS)), charniere(z) + FENTE / 2
        secs.append(profil_vertical(z, y0, y1, 1.0))
    for u, ep in ARRONDI[1:]:
        z = 1.15 + (Z_HAUT - 1.15) * u
        secs.append(profil_vertical(z, ba_derive(z) - 0.015 * u, charniere(z) + FENTE / 2, ep))
    faces, _ = loft(bm, secs)
    for k, f in enumerate(faces[:-2]):
        if k % n_pts == n_pts - 1:
            f.material_index = 1
    objs.append(objet("derive", bm, mats=("peinture", "joint"), angle=35.0))

    # Gouverne de direction : de sous le cône (−0,30) au sommet, charnière inclinée.
    bm = bmesh.new()
    secs = []
    zs = [Zp(340), -0.15, Z_DOS, 0.30, 0.60, 0.90, 1.12]
    for z in zs:
        y0 = min(charniere(z), Yp(1162)) - FENTE / 2
        secs.append(profil_vertical(z, y0, bf_direction(z), 1.0, nez=True))
    for u, ep in ARRONDI[1:]:
        z = 1.12 + (Z_HAUT - 0.005 - 1.12) * u
        y0 = charniere(z) - FENTE / 2
        secs.append(profil_vertical(z, y0, bf_direction(z) + 0.10 * u * u, ep, nez=True))
    loft(bm, secs)
    h0, h1 = Vector((0, charniere(0.0), 0.0)), Vector((0, charniere(1.0), 1.0))
    objs.append(objet("direction", bm, angle=35.0, pivot=(0, charniere(0.6), 0.6), axe=h1 - h0, axe_local="Z"))
    return objs


def profil_vertical(z, y0, y1, ep, nez=False, epaisseur=0.11):
    """Section horizontale (à la hauteur z) d'un profil symétrique de y0 (avant) à y1."""
    c = y0 - y1
    t = min(0.13, max(0.05, epaisseur / max(c, 0.05)))
    # (Gouverne : le bord d'attaque NACA, déjà arrondi, sert de nez.)
    pts = boucle_profil(0.0, 1.0, t, 0.0, 0.35, 20, False)
    return [(zz * c * ep, y0 - x * c, z) for x, zz in pts]


def feux_queue():
    objs = []
    # Feu anticollision rouge sur le sommet de la dérive.
    top = Vector((0, ba_derive(Z_HAUT) - 0.12, Z_HAUT))
    objs.append(barre(top - Vector((0, 0, 0.01)), top + Vector((0, 0, 0.035)), [(0, 0.03), (1, 0.03)], "socle_balise", ("noir",), n=16))
    objs.append(ellipsoide(top + Vector((0, 0, 0.055)), (0.028, 0.028, 0.035), "balise", "feu_rouge"))
    # Feu de position blanc au bas du bord de fuite de la direction.
    queue = Vector((0, bf_direction(Zp(330)) - 0.01, Zp(330)))
    objs.append(ellipsoide(queue, (0.016, 0.03, 0.016), "feu_queue", "feu_blanc"))
    # Antenne VOR (« moustaches ») au sommet de la dérive.
    for s in (-1, 1):
        a = Vector((s * 0.012, ba_derive(Z_HAUT) - 0.30, Z_HAUT - 0.06))
        objs.append(barre(a, a + Vector((s * 0.33, 0.28, 0.02)), [(0, 0.006), (1, 0.004)], f"antenne_vor_{s}", ("noir",), n=8))
    return objs, top + Vector((0, 0, 0.055)), queue


def construire():
    objs = []
    for s, cote in ((-1, "g"), (1, "d")):
        objs += plan_horizontal(s, cote)
    objs += derive()
    f, balise, queue = feux_queue()
    objs += f
    # Le feu de queue est fixé au bas du bord de fuite de la direction : il la suit.
    direction = next(o for o in objs if o.name == "direction")
    for o in f:
        if o.name == "feu_queue":
            mw = o.matrix_world.copy()
            o.parent = direction
            o.matrix_parent_inverse = direction.matrix_world.inverted()
            o.matrix_world = mw
    return objs, balise, queue
