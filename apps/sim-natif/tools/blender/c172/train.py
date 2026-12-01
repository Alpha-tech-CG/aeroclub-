"""Train tricycle du C172 : jambes principales en acier à ressort, roues
(pneu à rainures, jante, frein), carénages de roues (« wheel pants »), jambe
avant oléopneumatique avec compas et amortisseur de shimmy, marchepieds.

Voie 2,53 m, empattement 1,65 m ; roues principales Ø 0,43 m, roue avant
Ø 0,36 m, posées sur le sol (Z = −1,5).
"""
import math

import bmesh
from mathutils import Vector

from commun import Yp, Zp, Z_SOL, barre, grille, naca, objet, orienter, revolution

DEMI_VOIE = 1.265
Y_ROUES = Yp(470)
R_ROUE, L_PNEU = 0.215, 0.15
Y_AVANT = Y_ROUES + 1.65
R_AVANT, L_AVANT = 0.18, 0.13


def pneu(nom, c, r, larg):
    """Pneu (profil arrondi, deux rainures) autour d'un axe parallèle à X."""
    h = larg / 2
    rj = r * 0.58  # talon sur la jante
    profil = [(rj, -h * 0.92), (r * 0.74, -h), (r * 0.9, -h * 0.94), (r * 0.985, -h * 0.72), (r, -h * 0.42),
              (r - 0.004, -h * 0.30), (r - 0.004, -h * 0.20), (r, -h * 0.10), (r, h * 0.10), (r - 0.004, h * 0.20),
              (r - 0.004, h * 0.30), (r, h * 0.42), (r * 0.985, h * 0.72), (r * 0.9, h * 0.94), (r * 0.74, h), (rj, h * 0.92)]
    bm = bmesh.new()
    revolution(bm, [(rr, t) for rr, t in profil], c, (1, 0, 0), n=56)
    orienter(bm, lambda p: Vector((p.x - c[0], p.y - c[1], p.z - c[2])))
    objs = [objet(nom, bm, mats=("pneu",), angle=50.0, recalc=False)]
    # Jante et enjoliveur.
    bm = bmesh.new()
    revolution(bm, [(0.0, -h * 0.9), (rj * 0.55, -h * 0.9), (rj, -h * 0.86), (rj, h * 0.86), (rj * 0.55, h * 0.9), (0.0, h * 0.95)], c, (1, 0, 0), n=32)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    objs.append(objet(nom + "_jante", bm, mats=("alu",), angle=40.0))
    return objs


def carenage(nom, c, r, longueur, demi_l, demi_h, avance):
    """Carénage de roue en goutte d'eau, fond plat fendu pour le pneu."""
    y_av = c[1] + avance
    n_t, n_u = 40, 36
    z_fond = c[2] - r * 0.62
    rangs = []
    bm = bmesh.new()
    for k in range(n_u + 1):
        u = k / n_u
        u = 0.5 - 0.5 * math.cos(math.pi * u)
        f = naca(u, 1.0)[1] / 0.5 if 0 < u < 1 else 0.0
        f = max(f, 0.02)
        y = y_av - longueur * u
        zc = c[2] + 0.02 + 0.06 * u
        rang = []
        for i in range(n_t):
            a = 2 * math.pi * i / n_t
            ca, sa = math.cos(a), math.sin(a)
            e = 2.3
            x = c[0] + demi_l * f * math.copysign(abs(ca) ** (2 / e), ca)
            z = zc + demi_h * f ** 0.9 * math.copysign(abs(sa) ** (2 / e), sa)
            rang.append(bm.verts.new((x, y, max(z, z_fond))))
        rangs.append(rang)
    faces = grille(bm, rangs, fermer_u=True)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    # Fente pour le pneu dans le fond.
    bm.faces.ensure_lookup_table()
    fente = [f for f in bm.faces if f.is_valid and f.calc_center_median().z < z_fond + 0.004
             and abs(f.calc_center_median().x - c[0]) < L_PNEU * 0.62 and abs(f.calc_center_median().y - c[1]) < r * 1.05]
    bmesh.ops.delete(bm, geom=fente, context="FACES")
    orienter(bm, lambda p: Vector((p.x - c[0], 0, p.z - c[2] - 0.02)) + Vector((0, (p.y - (y_av - longueur * 0.3)) * 0.3, 0)))
    return objet(nom, bm, angle=45.0, recalc=False)


def train_principal(s, cote):
    objs = []
    c = (s * DEMI_VOIE, Y_ROUES, Z_SOL + R_ROUE)
    objs += pneu(f"roue_{cote}", c, R_ROUE, L_PNEU)
    # Disque et étrier de frein, côté intérieur.
    xi = c[0] - s * (L_PNEU / 2 + 0.012)
    objs.append(barre((xi - s * 0.004, c[1], c[2]), (xi + s * 0.004, c[1], c[2]), [(0, 0.10), (1, 0.10)], f"disque_frein_{cote}", ("acier",), n=28))
    objs.append(barre((xi - s * 0.02, c[1] + 0.06, c[2] + 0.06), (xi + s * 0.01, c[1] + 0.06, c[2] + 0.06), [(0, 0.03), (1, 0.03)], f"etrier_{cote}", ("noir",), n=10))
    # Jambe tubulaire en acier à ressort : de la cabine à l'axe, légèrement courbe.
    haut = Vector((s * 0.44, Yp(480), Zp(449) + 0.03))
    axe = Vector((c[0] - s * (L_PNEU / 2 + 0.03), c[1], c[2] + 0.01))
    milieu = (haut + axe) / 2 + Vector((0, 0, -0.03))
    objs.append(barre(haut, milieu, [(0, 0.034), (1, 0.029)], f"jambe_haut_{cote}", ("peinture",), n=16))
    objs.append(barre(milieu, axe, [(0, 0.029), (1, 0.024)], f"jambe_bas_{cote}", ("peinture",), n=16))
    # Marchepied sur la jambe, près du fuselage.
    p = haut + (axe - haut) * 0.22
    objs.append(barre(p, p + Vector((0, 0.10, -0.02)), [(0, 0.008), (1, 0.008)], f"marchepied_tige_{cote}", ("acier",), n=8))
    bm = bmesh.new()
    from fuselage import boite

    boite(bm, p + Vector((0, 0.15, -0.025)), Vector((0.11, 0.09, 0.008)))
    objs.append(objet(f"marchepied_{cote}", bm, mats=("noir",)))
    objs.append(carenage(f"carenage_{cote}", c, R_ROUE, Yp(400) - Yp(568), 0.150, 0.205, Yp(400) - Y_ROUES))
    return objs


PIVOT_AVANT = (0.0, Y_AVANT + 0.01, -1.12)  # bas du fût : axe d'orientation et coulisse


def train_avant():
    """Jambe avant oléopneumatique. Le fût (peint), le soufflet et
    l'amortisseur de shimmy sont fixes ; tout ce qui est sous le fût (tige
    chromée, fourche, roue, carénage, compas) est rattaché au nœud
    « roulette_avant » : le jeu le fait pivoter autour de l'axe de la jambe
    (orientation conjuguée aux palonniers) et coulisser le long de cet axe
    (amortisseur détendu en vol)."""
    import bpy

    objs = []
    c = (0.0, Y_AVANT, Z_SOL + R_AVANT)
    mobiles = []
    mobiles += pneu("roue_avant", c, R_AVANT, L_AVANT)
    z_fut = Zp(457) + 0.07
    objs.append(barre((0, c[1] + 0.02, z_fut), (0, c[1] + 0.01, -1.115), [(0, 0.046), (0.85, 0.046), (1, 0.040)], "jambe_avant_fut", ("peinture",), n=20))
    # Tige chromée : remonte dans le fût (reste couverte quand la jambe se détend).
    mobiles.append(barre((0, c[1] + 0.01, -0.98), (0, c[1], -1.175), [(0, 0.030), (1, 0.030)], "jambe_avant_tige", ("chrome",), n=16))
    # Fourche : tête au bas de la tige, deux bras jusqu'à l'axe de roue.
    h = L_AVANT / 2 + 0.018
    tete = Vector((0, c[1], -1.19))
    mobiles.append(barre(tete + Vector((-h - 0.012, 0, 0)), tete + Vector((h + 0.012, 0, 0)), [(0, 0.022), (1, 0.022)], "fourche_tete", ("peinture",), n=10))
    for sx in (-1, 1):
        mobiles.append(barre(tete + Vector((sx * h, 0, 0)), Vector((sx * h, c[1] - 0.01, c[2])), [(0, 0.016), (1, 0.013)], f"fourche_bras_{'g' if sx < 0 else 'd'}", ("peinture",), n=10))
    # Compas (deux bielles en V devant la jambe) : relie le fût à la fourche.
    a, b, d = Vector((0, c[1] + 0.05, -1.09)), Vector((0, c[1] + 0.12, -1.135)), Vector((0, c[1] + 0.05, -1.17))
    mobiles.append(barre(a, b, [(0, 0.011), (1, 0.009)], "compas_haut", ("alu",), n=8))
    mobiles.append(barre(b, d, [(0, 0.009), (1, 0.011)], "compas_bas", ("alu",), n=8))
    mobiles.append(carenage("carenage_avant", c, R_AVANT, Yp(160) - Yp(295), 0.125, 0.170, Yp(160) - Y_AVANT))
    # Amortisseur de shimmy, côté droit.
    objs.append(barre((0.065, c[1] - 0.10, -1.07), (0.065, c[1] + 0.06, -1.085), [(0, 0.018), (0.6, 0.018), (0.62, 0.010), (1, 0.010)], "amortisseur_shimmy", ("alu",), n=12))
    # Soufflet de sortie sous le capot.
    objs.append(barre((0, c[1] + 0.02, z_fut + 0.05), (0, c[1] + 0.02, z_fut - 0.05), [(0, 0.075), (1, 0.052)], "soufflet_avant", ("noir_mat",), n=20))
    # Nœud vide « roulette_avant » (axe local Z = axe de la jambe, vertical).
    noeud = bpy.data.objects.new("roulette_avant", None)
    noeud.empty_display_size = 0.1
    bpy.context.scene.collection.objects.link(noeud)
    noeud.location = PIVOT_AVANT
    bpy.context.view_layer.update()
    for o in mobiles:
        mw = o.matrix_world.copy()
        o.parent = noeud
        o.matrix_parent_inverse = noeud.matrix_world.inverted()
        o.matrix_world = mw
    return objs + [noeud] + mobiles


def construire():
    objs = []
    for s, cote in ((-1, "g"), (1, "d")):
        objs += train_principal(s, cote)
    objs += train_avant()
    return objs
