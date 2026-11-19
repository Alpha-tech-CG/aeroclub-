"""Détails du C172 : immatriculation TN-2742 (lettres qui épousent le cône
arrière), antennes COM, ELT et transpondeur, antenne GPS.
"""
import math

import bmesh
import bpy
from mathutils import Vector

import aile as A
import fuselage as F
from commun import barre, ellipsoide, naca, objet, orienter

IMMATRICULATION = "TN-2742"


def immatriculation():
    """Texte converti en maillage puis posé point par point sur la peau."""
    objs = []
    y_c, z_c, taille = -2.62, -0.30, 0.34
    for s, cote in ((1, "d"), (-1, "g")):
        cu = bpy.data.curves.new(f"immat_{cote}", type="FONT")
        cu.body = IMMATRICULATION
        cu.size = taille
        cu.align_x = "CENTER"
        cu.align_y = "CENTER"
        cu.resolution_u = 4
        try:
            cu.offset = 0.006  # lettres un peu plus grasses
        except (AttributeError, TypeError):
            pass
        ob = bpy.data.objects.new(f"immat_tmp_{cote}", cu)
        bpy.context.scene.collection.objects.link(ob)
        bpy.context.view_layer.update()
        dg = bpy.context.evaluated_depsgraph_get()
        me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg))
        bpy.data.objects.remove(ob)
        bm = bmesh.new()
        bm.from_mesh(me)
        bpy.data.meshes.remove(me)
        # Triangles fins avant de courber les lettres sur la peau (pas de pli sous la peinture).
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        bmesh.ops.subdivide_edges(bm, edges=[e for e in bm.edges if e.calc_length() > 0.04], cuts=2, use_grid_fill=True)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        # Lu de gauche à droite des deux côtés : vers l'avant à droite, vers l'arrière à gauche.
        for v in bm.verts:
            y = y_c + s * v.co.x
            z = z_c + v.co.y
            v.co = F.sur(y, F.a_cote(y, z, s), 0.0025)
        orienter(bm, F.dehors)
        objs.append(objet(f"immatriculation_{cote}", bm, mats=("lettres",), lisse=False, recalc=False))
    return objs


def fouet(nom, base, sommet, r0=0.007, r1=0.003):
    """Antenne fouet avec son embase."""
    base, sommet = Vector(base), Vector(sommet)
    d = (sommet - base).normalized()
    objs = [barre(base - d * 0.01, base + d * 0.03, [(0, 0.022), (1, 0.012)], nom + "_embase", ("noir",), n=12)]
    objs.append(barre(base, sommet, [(0, r0), (1, r1)], nom, ("noir",), n=8))
    return objs


def antennes():
    objs = []
    # COM 1 sur le dessus de l'aile, au centre ; COM 2 sur le cône arrière.
    yc, yt = naca(0.55, A.T, A.M, A.P)
    p = Vector(A.placer(1, 0.0, 0.55, yc + yt))
    objs += fouet("antenne_com1", p, p + Vector((0, -0.24, 0.52)))
    y = -2.25
    p = F.sur(y, 1.5708, 0.0)
    objs += fouet("antenne_com2", p, p + Vector((0, -0.24, 0.50)))
    # Balise de détresse (ELT) : fouet fin et droit.
    y = -3.35
    p = F.sur(y, 1.5708, 0.0)
    objs += fouet("antenne_elt", p, p + Vector((0, -0.05, 0.30)), 0.004, 0.002)
    # Antenne GPS : galette sur le dessus de l'aile.
    yc, yt = naca(0.30, A.T, A.M, A.P)
    p = Vector(A.placer(1, 0.0, 0.30, yc + yt))
    objs.append(ellipsoide(p, (0.065, 0.085, 0.018), "antenne_gps", "peinture"))
    # Transpondeur : lame sous le ventre.
    bm = bmesh.new()
    y = -1.05
    p = F.sur(y, -1.5708, 0.0)
    F.boite(bm, p + Vector((0, 0, -0.04)), Vector((0.012, 0.07, 0.08)))
    objs.append(objet("antenne_transpondeur", bm, mats=("noir",)))
    return objs


def anneau(nom, c, axe, R=0.022, r=0.005):
    """Anneau (tore) de centre c, d'axe donné."""
    from commun import revolution

    bm = bmesh.new()
    profil = [(R + r * math.cos(2 * math.pi * k / 10), r * math.sin(2 * math.pi * k / 10)) for k in range(11)]
    revolution(bm, profil, c, axe, n=20)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    return objet(nom, bm, mats=("acier",), angle=60.0)


def visite_prevol():
    """Ce que l'on touche et regarde pendant la visite prévol."""

    objs = []
    # Charnières des portes (deux par porte, sur le chant avant).
    bm = bmesh.new()
    for s in (1, -1):
        for z in (F.Zp(300), F.Zp(400)):
            y = F.Yp(373) - 0.012
            p = F.sur(y, F.a_cote(y, z, s), 0.006)
            F.boite(bm, p, Vector((0.014, 0.03, 0.07)))
    objs.append(objet("charnieres_portes", bm, mats=("peinture",)))
    for s, cote in ((-1, "g"), (1, "d")):
        # Anneau d'amarrage sous l'aile, au pied du hauban.
        p = A.surface(s, A.B_HAUBAN + 0.12, 0.30, False)
        objs.append(barre(p, p + Vector((0, 0, -0.03)), [(0, 0.010), (1, 0.008)], f"tige_amarrage_{cote}", ("acier",), n=8))
        objs.append(anneau(f"anneau_amarrage_{cote}", p + Vector((0, 0, -0.05)), (1, 0, 0)))
        # Purge de réservoir sous l'aile, près de l'emplanture.
        p = A.surface(s, 0.80, 0.28, False)
        objs.append(barre(p, p + Vector((0, 0, -0.022)), [(0, 0.006), (0.6, 0.006), (1, 0.003)], f"purge_reservoir_{cote}", ("chrome",), n=8))
        # Marchepied sur le hauban (pour le plein).
        a = Vector((s * aile_hauban_x0(), A.HAUBAN_FUS[1], A.HAUBAN_FUS[2]))
        w = Vector(A.placer(s, A.B_HAUBAN, 0.20, -0.04))
        q = a + (w - a) * 0.30
        objs.append(barre(q, q + Vector((0, 0.12, 0.0)), [(0, 0.009), (1, 0.009)], f"marchepied_hauban_tige_{cote}", ("acier",), n=8))
        bm = bmesh.new()
        F.boite(bm, q + Vector((0, 0.16, 0.0)), Vector((0.10, 0.08, 0.008)))
        objs.append(objet(f"marchepied_hauban_{cote}", bm, mats=("noir",)))
        # Poignées de manœuvre sur les flancs du cône, devant le plan fixe.
        y0, y1 = -3.72, -3.90
        z = -0.10
        pa = F.sur(y0, F.a_cote(y0, z, s), 0.0)
        pb = F.sur(y1, F.a_cote(y1, z, s), 0.0)
        out = Vector((s * 0.045, 0, 0))
        for nom, (u, v) in (("av", (pa, pa + out)), ("mi", (pa + out, pb + out)), ("ar", (pb + out, pb))):
            objs.append(barre(u, v, [(0, 0.011), (1, 0.011)], f"poignee_queue_{cote}_{nom}", ("peinture",), n=10))
    # Mise à l'air libre du réservoir (sous l'aile gauche, tube coudé vers l'avant).
    p = A.surface(-1, A.B_HAUBAN - 0.15, 0.22, False)
    coude = p + Vector((0, 0, -0.06))
    objs.append(barre(p, coude, [(0, 0.006), (1, 0.006)], "mise_air_reservoir", ("alu",), n=8))
    objs.append(barre(coude, coude + Vector((0, 0.07, 0.0)), [(0, 0.006), (1, 0.006)], "mise_air_reservoir_bout", ("alu",), n=8))
    # Avertisseur de décrochage : fente au bord d'attaque gauche.
    p = A.surface(-1, 1.40, 0.004, True)
    bm = bmesh.new()
    F.boite(bm, p + Vector((0, 0.002, -0.004)), Vector((0.05, 0.006, 0.014)))
    objs.append(objet("avertisseur_decrochage", bm, mats=("noir",)))
    # Anneau d'amarrage de queue.
    y = -4.45
    p = F.S(y, -math.pi / 2)
    objs.append(barre(p, p + Vector((0, 0, -0.035)), [(0, 0.010), (1, 0.008)], "tige_amarrage_queue", ("acier",), n=8))
    objs.append(anneau("anneau_amarrage_queue", p + Vector((0, 0, -0.055)), (1, 0, 0)))
    # Prise d'air du filtre, sous le cône, dans la face avant du capot.
    bm = bmesh.new()
    cz, rx, rz = -0.60, 0.075, 0.035
    yf = F.Y_NEZ + F.BOMBE * 0.55
    c = bm.verts.new((0, yf + 0.003, cz))
    ring = [bm.verts.new((rx * math.cos(2 * math.pi * k / 24), yf + 0.003, cz + rz * math.sin(2 * math.pi * k / 24))) for k in range(24)]
    for k in range(24):
        bm.faces.new((c, ring[(k + 1) % 24], ring[k]))
    objs.append(objet("prise_filtre", bm, mats=("sombre",), lisse=False))
    return objs


def aile_hauban_x0():
    return A.HAUBAN_FUS[0]


def construire():
    return immatriculation() + antennes() + visite_prevol()
