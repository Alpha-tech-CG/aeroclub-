"""Blender : modèles de la ville (véhicules de Brazzaville, lampadaire) → un seul GLB.

    blender -b -P tools/blender/props_ville.py

Sortie : assets/props/ville.glb (modèles originaux, distribuables).

Chaque modèle est découpé en pièces nommées « <modele>.<piece> » ; le jeu
(trafic.rs, eclairage.rs) retrouve les maillages par ces noms et leur met ses
propres matériaux (peinture tirée au hasard, phares allumés la nuit…) :

    berline, minibus, bus, camion : carrosserie, deco, vitres, noir, phares, stops
    lampadaire                    : mat, lampe

Repère Blender : X = largeur, +Y = avant, Z = haut, origine au sol au centre.
(À l'export glTF, +Y Blender devient −Z : l'avant du modèle = −Z dans Bevy.)
Le lampadaire : mât à l'origine, crosse vers +X (côté chaussée), lampe à 9 m.
"""
import math
import os

import bmesh
import bpy
from mathutils import Matrix, Vector

RACINE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SORTIE = os.path.join(RACINE, "assets", "props", "ville.glb")

MATS = {}


def materiau(nom, couleur, rugosite=0.5, metal=0.0, emission=None):
    if nom in MATS:
        return MATS[nom]
    m = bpy.data.materials.new(nom)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*couleur, 1.0)
    b.inputs["Roughness"].default_value = rugosite
    b.inputs["Metallic"].default_value = metal
    if emission:
        b.inputs["Emission Color"].default_value = (*emission, 1.0)
        b.inputs["Emission Strength"].default_value = 2.0
    MATS[nom] = m
    return m


def piece(nom, bm, mat, lissage=False):
    me = bpy.data.meshes.new(nom)
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = lissage
    me.materials.append(mat)
    ob = bpy.data.objects.new(nom, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def profil(bm, pts_yz, largeur, x0=0.0):
    """Extrude un polygone du plan YZ (sens quelconque) sur la largeur, centré en x0."""
    h = largeur / 2.0
    gauche = [bm.verts.new((x0 - h, y, z)) for y, z in pts_yz]
    droite = [bm.verts.new((x0 + h, y, z)) for y, z in pts_yz]
    n = len(pts_yz)
    aire = sum(pts_yz[i][0] * pts_yz[(i + 1) % n][1] - pts_yz[(i + 1) % n][0] * pts_yz[i][1] for i in range(n))
    if aire < 0:  # remet le polygone dans le sens direct vu de +X
        gauche.reverse()
        droite.reverse()
    bm.faces.new(list(reversed(gauche)))
    bm.faces.new(droite)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new([gauche[i], gauche[j], droite[j], droite[i]])


def boite(bm, centre, taille):
    m = Matrix.Translation(centre) @ Matrix.Diagonal((*taille, 1.0))
    bmesh.ops.create_cube(bm, size=1.0, matrix=m)


def cylindre(bm, centre, rayon, longueur, axe="X", seg=14):
    rot = {"X": Matrix.Rotation(math.pi / 2, 4, "Y"), "Y": Matrix.Rotation(math.pi / 2, 4, "X"), "Z": Matrix.Identity(4)}[axe]
    m = Matrix.Translation(centre) @ rot
    bmesh.ops.create_cone(bm, cap_ends=True, segments=seg, radius1=rayon, radius2=rayon, depth=longueur, matrix=m)


def roues(bm, empattement_y, voie_x, rayon, largeur):
    for y in empattement_y:
        for sx in (-1, 1):
            cylindre(bm, Vector((sx * voie_x, y, rayon)), rayon, largeur, "X")


def feux(nom, long, larg, h_av, h_ar, l_feu=0.32, haut_feu=0.14):
    """Phares (avant, +Y) et feux arrière, posés sur les faces avant/arrière."""
    bm_av, bm_ar = bmesh.new(), bmesh.new()
    for sx in (-1, 1):
        x = sx * (larg / 2 - l_feu / 2 - 0.08)
        boite(bm_av, Vector((x, long / 2 + 0.01, h_av)), (l_feu, 0.04, haut_feu))
        boite(bm_ar, Vector((x, -long / 2 - 0.01, h_ar)), (l_feu * 0.8, 0.04, haut_feu))
    piece(f"{nom}.phares", bm_av, materiau("phare", (0.95, 0.95, 0.88), 0.1, emission=(1, 1, 0.9)))
    piece(f"{nom}.stops", bm_ar, materiau("stop", (0.6, 0.04, 0.03), 0.2))


def berline():
    n, L, W = "berline", 4.5, 1.76
    # Caisse basse : coffre, ceinture de caisse, capot.
    caisse = [(-2.25, 0.32), (-2.25, 0.80), (-2.05, 0.96), (-1.35, 0.99), (1.05, 0.99),
              (2.12, 0.86), (2.25, 0.62), (2.22, 0.32)]
    bm = bmesh.new()
    profil(bm, caisse, W)
    bmesh.ops.bevel(bm, geom=[e for e in bm.edges if abs(e.verts[0].co.x - e.verts[1].co.x) > 1.0],
                    offset=0.05, segments=2, affect="EDGES")
    piece(f"{n}.carrosserie", bm, materiau("peinture", (0.6, 0.6, 0.6), 0.35, 0.4), True)
    # Habitacle vitré et toit (peinture « deco » : blanc des taxis de Brazzaville).
    bm = bmesh.new()
    profil(bm, [(-1.36, 0.98), (-0.92, 1.38), (0.52, 1.40), (1.06, 0.98)], W - 0.14)
    piece(f"{n}.vitres", bm, materiau("vitre", (0.04, 0.06, 0.08), 0.05, 0.2))
    bm = bmesh.new()
    profil(bm, [(-0.98, 1.36), (-0.90, 1.45), (0.50, 1.47), (0.58, 1.38)], W - 0.08)
    piece(f"{n}.deco", bm, materiau("deco", (0.93, 0.93, 0.92), 0.35, 0.3), True)
    # Roues, bas de caisse, pare-chocs.
    bm = bmesh.new()
    roues(bm, (-1.38, 1.36), 0.76, 0.32, 0.22)
    boite(bm, Vector((0, 2.24, 0.42)), (W + 0.02, 0.1, 0.18))
    boite(bm, Vector((0, -2.24, 0.42)), (W + 0.02, 0.1, 0.18))
    piece(f"{n}.noir", bm, materiau("noir", (0.03, 0.03, 0.03), 0.85))
    feux(n, L, W, 0.74, 0.82)


def minibus():
    """Minibus « foula-foula » (type fourgon 15 places) : caisse blanche, bande verte."""
    n, L, W = "minibus", 4.9, 1.88
    caisse = [(-2.45, 0.32), (-2.45, 2.02), (1.95, 2.04), (2.30, 1.30), (2.45, 1.02), (2.45, 0.32)]
    bm = bmesh.new()
    profil(bm, caisse, W)
    bmesh.ops.bevel(bm, geom=[e for e in bm.edges if abs(e.verts[0].co.x - e.verts[1].co.x) > 1.0],
                    offset=0.06, segments=2, affect="EDGES")
    piece(f"{n}.carrosserie", bm, materiau("peinture", (0.6, 0.6, 0.6), 0.35, 0.4), True)
    bm = bmesh.new()
    # Bandeau de vitres latérales + pare-brise.
    profil(bm, [(-2.30, 1.30), (-2.30, 1.78), (1.85, 1.80), (2.26, 1.32)], W + 0.02)
    piece(f"{n}.vitres", bm, materiau("vitre", (0.04, 0.06, 0.08), 0.05, 0.2))
    bm = bmesh.new()
    profil(bm, [(-2.46, 0.80), (-2.46, 1.02), (2.46, 1.02), (2.46, 0.80)], W + 0.03)
    piece(f"{n}.deco", bm, materiau("deco", (0.10, 0.55, 0.25), 0.35, 0.3))
    bm = bmesh.new()
    roues(bm, (-1.45, 1.55), 0.82, 0.33, 0.22)
    boite(bm, Vector((0, 2.46, 0.45)), (W + 0.02, 0.1, 0.22))
    boite(bm, Vector((0, -2.46, 0.45)), (W + 0.02, 0.1, 0.22))
    boite(bm, Vector((0, -0.2, 2.10)), (W - 0.3, 3.2, 0.06))  # galerie de toit
    piece(f"{n}.noir", bm, materiau("noir", (0.03, 0.03, 0.03), 0.85))
    feux(n, L, W, 0.85, 0.95, 0.24, 0.20)


def bus():
    """Autobus urbain de 11 m."""
    n, L, W = "bus", 11.0, 2.5
    bm = bmesh.new()
    profil(bm, [(-5.5, 0.35), (-5.5, 3.0), (5.35, 3.0), (5.5, 2.7), (5.5, 0.35)], W)
    bmesh.ops.bevel(bm, geom=[e for e in bm.edges if abs(e.verts[0].co.x - e.verts[1].co.x) > 1.0],
                    offset=0.10, segments=2, affect="EDGES")
    piece(f"{n}.carrosserie", bm, materiau("peinture", (0.6, 0.6, 0.6), 0.35, 0.4), True)
    bm = bmesh.new()
    profil(bm, [(-5.3, 1.35), (-5.3, 2.55), (5.25, 2.55), (5.51, 2.45), (5.51, 0.9), (5.3, 1.35)], W + 0.02)
    piece(f"{n}.vitres", bm, materiau("vitre", (0.04, 0.06, 0.08), 0.05, 0.2))
    bm = bmesh.new()
    profil(bm, [(-5.51, 0.95), (-5.51, 1.25), (5.51, 1.25), (5.51, 0.95)], W + 0.03)
    piece(f"{n}.deco", bm, materiau("deco", (0.10, 0.55, 0.25), 0.35, 0.3))
    bm = bmesh.new()
    roues(bm, (-3.4, 3.6), 1.06, 0.48, 0.3)
    boite(bm, Vector((0, 5.52, 0.55)), (W, 0.1, 0.3))
    boite(bm, Vector((0, -5.52, 0.55)), (W, 0.1, 0.3))
    piece(f"{n}.noir", bm, materiau("noir", (0.03, 0.03, 0.03), 0.85))
    feux(n, L, W, 0.85, 1.1, 0.3, 0.2)


def camion():
    """Camion porteur : cabine peinte, caisse (deco), châssis noir."""
    n, L, W = "camion", 8.5, 2.4
    bm = bmesh.new()
    profil(bm, [(2.4, 0.9), (2.4, 2.9), (3.95, 2.9), (4.25, 2.2), (4.25, 0.9)], W)
    bmesh.ops.bevel(bm, geom=[e for e in bm.edges if abs(e.verts[0].co.x - e.verts[1].co.x) > 1.0],
                    offset=0.08, segments=2, affect="EDGES")
    piece(f"{n}.carrosserie", bm, materiau("peinture", (0.6, 0.6, 0.6), 0.35, 0.4), True)
    bm = bmesh.new()
    profil(bm, [(3.0, 2.0), (3.0, 2.75), (3.92, 2.75), (4.2, 2.1)], W + 0.02)
    piece(f"{n}.vitres", bm, materiau("vitre", (0.04, 0.06, 0.08), 0.05, 0.2))
    bm = bmesh.new()
    boite(bm, Vector((0, -1.75, 2.05)), (W, 5.0, 2.6))
    piece(f"{n}.deco", bm, materiau("deco", (0.85, 0.85, 0.83), 0.6))
    bm = bmesh.new()
    roues(bm, (-2.8, -1.7, 3.2), 1.0, 0.5, 0.35)
    boite(bm, Vector((0, 0.0, 0.75)), (1.0, 8.2, 0.3))
    boite(bm, Vector((0, 4.27, 0.95)), (W, 0.1, 0.3))
    piece(f"{n}.noir", bm, materiau("noir", (0.03, 0.03, 0.03), 0.85))
    feux(n, L, W, 1.1, 1.0, 0.3, 0.18)


def lampadaire():
    """Candélabre routier : mât conique de 9 m, crosse de 1,8 m vers la chaussée, lanterne."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=10, radius1=0.11, radius2=0.06, depth=8.6,
                          matrix=Matrix.Translation((0, 0, 4.3)))
    bmesh.ops.create_cone(bm, cap_ends=True, segments=10, radius1=0.2, radius2=0.2, depth=0.5,
                          matrix=Matrix.Translation((0, 0, 0.25)))
    # Crosse : deux segments (montant incliné puis horizontal).
    cylindre(bm, Vector((0.35, 0, 8.85)), 0.05, 0.8, "X", 8)
    cylindre(bm, Vector((1.15, 0, 9.05)), 0.05, 0.9, "X", 8)
    boite(bm, Vector((1.75, 0, 9.08)), (0.75, 0.32, 0.14))  # capot de la lanterne
    piece("lampadaire.mat", bm, materiau("metal_galva", (0.55, 0.57, 0.58), 0.45, 0.8), True)
    bm = bmesh.new()
    boite(bm, Vector((1.75, 0, 8.98)), (0.62, 0.26, 0.06))  # vasque (s'allume la nuit)
    piece("lampadaire.lampe", bm, materiau("sodium", (1.0, 0.75, 0.4), 0.3, emission=(1.0, 0.55, 0.15)))


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    berline()
    minibus()
    bus()
    camion()
    lampadaire()
    for ob in bpy.context.scene.objects:
        tri = sum(len(p.vertices) - 2 for p in ob.data.polygons)
        print(f"[props_ville] {ob.name:24s} {tri:6d} triangles")
    os.makedirs(os.path.dirname(SORTIE), exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=SORTIE, export_format="GLB", export_yup=True, export_apply=True)
    print(f"[props_ville] → {SORTIE}")


main()
