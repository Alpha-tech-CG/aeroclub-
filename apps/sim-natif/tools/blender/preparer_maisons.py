"""Prépare les modèles IA (Tripo) de la ville pour l'instanciation en masse.

    blender -b -P tools/blender/preparer_maisons.py [-- --taxi]   (--taxi : le taxi seul)

Entrées (dev seulement, photos de référence non libres) :
    assets/dev-only/tripo/maisons_v2/m_*.glb   maisons (générées par texte), a_*.glb arbres
    assets/dev-only/tripo/maisons/i_*.glb   petits immeubles (toit plat)
    assets/dev-only/tripo/taxi/tripo_brut.glb

Sorties :
    assets/dev-only/maisons/maisons.glb   maillages « maison_k », « immeuble_k », « arbre_k »
        (+ « …_moyen » et « …_loin », plus légers) : grand côté X = 1, proportions conservées,
        posés à z = 0 (arbres : hauteur 1) ;
    assets/dev-only/props/ia.glb          maillage « taxi » : 4,30 m, avant vers +Y
        (−Z dans le jeu), roues à z = 0.

Chaque modèle est fusionné, allégé (`TRIANGLES_*`) et ses textures réduites à
`TEXTURE` px : des milliers d'instances doivent tenir sur un GPU moyen.
"""
import glob
import math
import os

import bpy
from mathutils import Matrix, Vector

RACINE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TRIPO = os.path.join(RACINE, "assets", "dev-only", "tripo")
# Trois niveaux (le maillage Tripo brut fait ~1,9 M triangles) : à 50 000 le
# modèle est visuellement identique à l'original ; 8 000 et 1 200 servent au loin.
TRIANGLES_PRES = 50000   # < 70 m de la caméra
TRIANGLES_MOYEN = 8000   # 70 à 200 m
TRIANGLES_LOIN = 1200
# Arbres : des milliers autour de la caméra.
TRIANGLES_ARBRE_PRES = 6000
TRIANGLES_ARBRE_MOYEN = 1500
TRIANGLES_ARBRE_LOIN = 300
TRIANGLES_TAXI = 3000
TEXTURE = 1024


def vider():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def importer(chemin):
    """Importe un GLB et le fusionne en un seul objet (transformations appliquées)."""
    avant = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=chemin)
    objs = [o for o in bpy.data.objects if o not in avant and o.type == "MESH"]
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(objs) > 1:
        bpy.ops.object.join()
    ob = bpy.context.view_layer.objects.active
    for o in list(bpy.data.objects):
        if o not in avant and o is not ob:
            bpy.data.objects.remove(o)
    return ob


def bornes(ob):
    import numpy as np
    co = np.empty(len(ob.data.vertices) * 3, dtype=np.float32)
    ob.data.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    return Vector(co.min(axis=0).tolist()), Vector(co.max(axis=0).tolist())


def alleger(ob, cible):
    n = sum(len(p.vertices) - 2 for p in ob.data.polygons)
    if n > cible:
        bpy.context.view_layer.objects.active = ob
        m = ob.modifiers.new("allegement", "DECIMATE")
        m.ratio = cible / n
        bpy.ops.object.modifier_apply(modifier=m.name)
    return sum(len(p.vertices) - 2 for p in ob.data.polygons)


def reduire_textures(ob):
    for slot in ob.material_slots:
        if not slot.material or not slot.material.node_tree:
            continue
        for n in slot.material.node_tree.nodes:
            img = getattr(n, "image", None)
            if img and max(img.size) > TEXTURE:
                img.scale(TEXTURE, TEXTURE)


def normaliser_maison(ob):
    """Grand côté sur X ramené à 1, PROPORTIONS CONSERVÉES (le jeu lit largeur
    et hauteur relatives dans la boîte du maillage), base au sol, centrée."""
    me = ob.data
    lo, hi = bornes(ob)
    if hi.y - lo.y > hi.x - lo.x:
        me.transform(Matrix.Rotation(math.pi / 2, 4, "Z"))
        lo, hi = bornes(ob)
    me.transform(Matrix.Translation(-Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))))
    me.transform(Matrix.Scale(1.0 / (hi.x - lo.x), 4))
    me.update()


def normaliser_arbre(ob):
    """Hauteur ramenée à 1, pied du tronc à l'origine."""
    me = ob.data
    lo, hi = bornes(ob)
    me.transform(Matrix.Translation(-Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))))
    me.transform(Matrix.Scale(1.0 / (hi.z - lo.z), 4))
    me.update()


def fusionner_sommets(ob):
    """Tripo duplique les sommets le long des coutures de texture : sans cette
    fusion, l'allègement ouvre des fissures et des trous dans les murs. Les UV
    sont portés par les coins de faces : ils survivent à la fusion."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bm.to_mesh(ob.data)
    bm.free()


def ombrage_par_angle(ob):
    """Arêtes vives au-delà de 30° (murs plats, pas de dégradés sur les grands triangles)."""
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(30))


def niveaux(ob, nom, budgets):
    """« nom » (détaillé), « nom_moyen », « nom_loin » : même matériau."""
    fusionner_sommets(ob)
    objs, ns = [], []
    for suffixe, cible in zip(("", "_moyen", "_loin"), budgets):
        o = ob.copy()
        o.data = ob.data.copy()
        bpy.context.scene.collection.objects.link(o)
        ns.append(alleger(o, cible))
        ombrage_par_angle(o)
        o.name = o.data.name = nom + suffixe
        objs.append(o)
    lo, hi = bornes(objs[0])
    bpy.data.objects.remove(ob)
    print(f"[preparer_maisons] {nom:16s} {ns} triangles, {hi.x - lo.x:.2f} × {hi.y - lo.y:.2f} × {hi.z - lo.z:.2f}")
    return objs


def exporter(objs, chemin):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=chemin, export_format="GLB", use_selection=True, export_yup=True,
                              export_image_format="JPEG", export_jpeg_quality=85)
    print(f"[preparer_maisons] → {chemin} ({os.path.getsize(chemin) // 1024} Ko)")


def maisons():
    vider()
    objs = []
    source = os.path.join(TRIPO, "maisons_v2" if os.path.isdir(os.path.join(TRIPO, "maisons_v2")) else "maisons")
    for prefixe, nom in (("m_", "maison"), ("i_", "immeuble"), ("a_", "arbre")):
        for k, f in enumerate(sorted(glob.glob(os.path.join(source, prefixe + "*.glb")))):
            ob = importer(f)
            (normaliser_arbre if nom == "arbre" else normaliser_maison)(ob)
            reduire_textures(ob)
            print(f"[preparer_maisons] ← {os.path.basename(f)}")
            budgets = ((TRIANGLES_ARBRE_PRES, TRIANGLES_ARBRE_MOYEN, TRIANGLES_ARBRE_LOIN) if nom == "arbre"
                       else (TRIANGLES_PRES, TRIANGLES_MOYEN, TRIANGLES_LOIN))
            objs += niveaux(ob, f"{nom}_{k}", budgets)
    exporter(objs, os.path.join(RACINE, "assets", "dev-only", "maisons", "maisons.glb"))


def taxi():
    f = os.path.join(TRIPO, "taxi", "tripo_brut.glb")
    if not os.path.isfile(f):
        return
    vider()
    ob = importer(f)
    me = ob.data
    lo, hi = bornes(ob)
    if hi.y - lo.y > hi.x - lo.x:
        me.transform(Matrix.Rotation(math.pi / 2, 4, "Z"))
        lo, hi = bornes(ob)
    # Photo de profil, avant à gauche (−X) : l'avant passe vers +Y.
    me.transform(Matrix.Rotation(-math.pi / 2, 4, "Z"))
    lo, hi = bornes(ob)
    me.transform(Matrix.Translation(-Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))))
    k = 4.30 / (hi.y - lo.y)
    me.transform(Matrix.Scale(k, 4))
    # Largeur réelle d'une berline (Tripo l'élargit depuis une photo de profil).
    me.transform(Matrix.Diagonal((1.75 / ((hi.x - lo.x) * k), 1.0, 1.0, 1.0)))
    me.update()
    n = alleger(ob, TRIANGLES_TAXI)
    reduire_textures(ob)
    ob.name = ob.data.name = "taxi"
    lo, hi = bornes(ob)
    print(f"[preparer_maisons] taxi : {n} triangles, {hi.x - lo.x:.2f} × {hi.y - lo.y:.2f} × {hi.z - lo.z:.2f} m")
    exporter([ob], os.path.join(RACINE, "assets", "dev-only", "props", "ia.glb"))


import sys  # noqa: E402

if "--taxi" not in sys.argv:
    maisons()
taxi()
