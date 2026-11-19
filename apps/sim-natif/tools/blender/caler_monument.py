"""Cale un bâtiment généré par IA (Tripo…) sur l'emprise réelle d'un monument.

Un modèle généré arrive dans une boîte de 1 m, hauteur souvent exagérée. Ce
script le fusionne, le tourne (axe long sur Y = Nord du repère monument),
l'étire aux dimensions réelles (`--longueur` sur Y, `--profondeur` sur X,
`--hauteur` sur Z), pose sa base au sol, l'allège et exporte le GLB dans
assets/dev-only/monuments/ (prioritaire sur assets/monuments/ dans le jeu).

Usage :
  blender -b -P tools/blender/caler_monument.py -- --entree x.glb --id aerogare-maya-maya
          --longueur 250 --profondeur 120 --hauteur 30 [--rotation -90] [--centre 10,0]
          [--triangles 150000] [--isoler 1.15]
"""
import argparse
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector


def arguments():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--entree", required=True)
    p.add_argument("--id", required=True)
    p.add_argument("--longueur", type=float, required=True)
    p.add_argument("--profondeur", type=float, required=True)
    p.add_argument("--hauteur", type=float, required=True)
    p.add_argument("--rotation", type=float, default=0.0, help="degrés autour de Z, appliqués d'abord")
    p.add_argument("--centre", default="0,0")
    p.add_argument("--triangles", type=int, default=150000)
    p.add_argument("--isoler", type=float, default=0.0,
                   help="tour : ne garde que les faces à moins de N × le rayon du haut du bâtiment "
                        "(supprime la dalle de sol et les arbres inventés autour du pied)")
    return p.parse_args(argv)


def isoler_fut(ob, facteur):
    """Garde la colonne du bâtiment haut : axe et rayon mesurés sur la moitié supérieure."""
    import bmesh
    me = ob.data
    zmax = max(v.co.z for v in me.vertices)
    zmin = min(v.co.z for v in me.vertices)
    haut = [v.co for v in me.vertices if v.co.z > zmin + 0.5 * (zmax - zmin)]
    cx = sum(p.x for p in haut) / len(haut)
    cy = sum(p.y for p in haut) / len(haut)
    rayon = max(math.hypot(p.x - cx, p.y - cy) for p in haut)
    bm = bmesh.new()
    bm.from_mesh(me)
    loin = [f for f in bm.faces if math.hypot(f.calc_center_median().x - cx, f.calc_center_median().y - cy) > facteur * rayon]
    bmesh.ops.delete(bm, geom=loin, context="FACES")
    bm.to_mesh(me)
    bm.free()
    me.update()
    print(f"[caler_monument] isolement : axe ({cx:.3f}, {cy:.3f}), rayon {rayon:.3f}, {len(loin)} faces retirées")


def main():
    a = arguments()
    racine = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.abspath(a.entree))
    objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(objs) > 1:
        bpy.ops.object.join()
    for o in list(bpy.context.scene.objects):
        if o.type != "MESH":
            bpy.data.objects.remove(o)
    ob = [o for o in bpy.context.scene.objects if o.type == "MESH"][0]
    me = ob.data
    if a.isoler > 0:
        isoler_fut(ob, a.isoler)
    me.transform(Matrix.Rotation(math.radians(a.rotation), 4, "Z"))
    pts = [v.co for v in me.vertices]
    lo = Vector([min(p[i] for p in pts) for i in range(3)])
    hi = Vector([max(p[i] for p in pts) for i in range(3)])
    cx, cy = (float(v) for v in a.centre.split(","))
    k = Vector((a.profondeur / (hi.x - lo.x), a.longueur / (hi.y - lo.y), a.hauteur / (hi.z - lo.z)))
    milieu = Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))
    me.transform(Matrix.Translation(-milieu))
    me.transform(Matrix.Diagonal((k.x, k.y, k.z, 1.0)))
    me.transform(Matrix.Translation((cx, cy, 0.0)))
    me.update()
    n = sum(len(p.vertices) - 2 for p in me.polygons)
    if n > a.triangles:
        m = ob.modifiers.new("allegement", "DECIMATE")
        m.ratio = a.triangles / n
        bpy.ops.object.modifier_apply(modifier=m.name)
    n2 = sum(len(p.vertices) - 2 for p in me.polygons)
    dossier = os.path.join(racine, "assets", "dev-only", "monuments")
    os.makedirs(dossier, exist_ok=True)
    sortie = os.path.join(dossier, f"{a.id}.glb")
    bpy.ops.export_scene.gltf(filepath=sortie, export_format="GLB", export_yup=True)
    print(f"[caler_monument] {a.id} : {n} → {n2} triangles, échelle {tuple(round(v, 1) for v in k)} → {sortie}")


main()
