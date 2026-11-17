"""Prépare un modèle d'avion téléchargé (Sketchfab…) pour le jeu.

Contrairement à importer_ia.py (maillage IA d'un seul tenant), un modèle fait
à la main est déjà en pièces détachées, bien orienté (nez vers +Y Blender) :
  1. retire les objets inutiles en vol (`--supprimer` : cales, flammes
     « remove before flight », sphères d'environnement…) ;
  2. met l'avion à l'envergure réelle (`--envergure`) ;
  3. place l'origine au centre de gravité (`--cg` : part de la longueur depuis
     le nez) et les roues à `--sol` m dessous ;
  4. donne à l'hélice (`--helice`) son propre pivot au moyeu, la double en
     `helice_lente` et ajoute un disque translucide `helice_rapide` ;
  5. exporte le GLB et écrit `modele.toml` (feux calculés, « dev seulement »
     sauf `--distribuable`).

Usage :
  blender -b -P tools/blender/preparer_modele.py -- --entree scene.gltf --code C172
          --envergure 11.0 --cg 0.30 --sol 1.5 --helice Object_192
          --supprimer Object_231,Object_228,Icosphere,Icosphere.001
          --credit "…" [--distribuable]
"""
import argparse
import math
import os
import sys

import bpy
import bmesh
from mathutils import Matrix, Vector


def arguments():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--entree", required=True)
    p.add_argument("--code", required=True)
    p.add_argument("--envergure", type=float, required=True)
    p.add_argument("--cg", type=float, default=0.30)
    p.add_argument("--sol", type=float, default=1.5)
    p.add_argument("--helice")
    p.add_argument("--supprimer", default="")
    p.add_argument("--sortie")
    p.add_argument("--credit", required=True)
    p.add_argument("--distribuable", action="store_true")
    return p.parse_args(argv)


def maillages():
    return [o for o in bpy.context.scene.objects if o.type == "MESH"]


def boite(objs):
    # bound_box n'est recalculé qu'à la mise à jour du graphe de dépendances.
    for o in objs:
        o.data.update()
    bpy.context.view_layer.update()
    pts =[o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    return lo, hi


def aplatir():
    """Plus de hiérarchie : chaque maillage porte sa transformation appliquée."""
    bpy.ops.object.select_all(action="DESELECT")
    for o in maillages():
        o.select_set(True)
    bpy.context.view_layer.objects.active = maillages()[0]
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.make_single_user(object=True, obdata=True)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for o in list(bpy.context.scene.objects):
        if o.type != "MESH":
            bpy.data.objects.remove(o)


def mettre_en_place(a):
    objs = maillages()
    lo, hi = boite(objs)
    k = a.envergure / (hi.x - lo.x)
    m = Matrix.Scale(k, 4)
    for o in objs:
        o.data.transform(m)
    lo, hi = boite(objs)
    cible = Vector(((lo.x + hi.x) / 2, hi.y - a.cg * (hi.y - lo.y), lo.z + a.sol))
    t = Matrix.Translation(-cible)
    for o in objs:
        o.data.transform(t)
    return k


def moyeu(o):
    """Centre de rotation de l'hélice. Le centre de la boîte englobante ne convient
    pas : avec 3 pales (une en haut, deux en bas) il tombe à côté du moyeu. Les pales
    étant identiques, la moyenne des sommets est sur l'axe ; l'avant-arrière vient de
    la boîte. Rayon = sommet le plus éloigné de l'axe."""
    pts = [o.matrix_world @ v.co for v in o.data.vertices]
    lo, hi = boite([o])
    c = Vector((sum(p.x for p in pts) / len(pts), (lo.y + hi.y) / 2, sum(p.z for p in pts) / len(pts)))
    rayon = max(math.hypot(p.x - c.x, p.z - c.z) for p in pts)
    return c, rayon


def helices(nom):
    o = bpy.data.objects[nom]
    centre, rayon = moyeu(o)
    o.data.transform(Matrix.Translation(-centre))
    o.location = centre
    print(f"[preparer_modele] moyeu {tuple(round(v, 3) for v in centre)}, rayon {rayon:.2f} m")
    o.name = "helice"
    lente = o.copy()
    lente.name = "helice_lente"
    bpy.context.scene.collection.objects.link(lente)
    # Disque translucide du diamètre de l'hélice, juste devant elle.
    bm = bmesh.new()
    bmesh.ops.create_circle(bm, cap_ends=True, segments=48, radius=rayon)
    # Nom du maillage ≠ nom du nœud : sinon Bevy trouve deux entités « helice_rapide ».
    me = bpy.data.meshes.new("disque_helice")
    bm.to_mesh(me)
    bm.free()
    disque = bpy.data.objects.new("helice_rapide", me)
    bpy.context.scene.collection.objects.link(disque)
    me.transform(Matrix.Rotation(math.radians(90), 4, "X"))
    disque.location = centre + Vector((0, 0.02, 0))
    mat = bpy.data.materials.new("disque_helice")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.08, 0.08, 0.08, 1.0)
    bsdf.inputs["Alpha"].default_value = 0.18
    mat.blend_method = "BLEND"
    me.materials.append(mat)


def feux(objs):
    lo, hi = boite(objs)
    # Saumons : sommets à moins de 15 cm du bout d'aile.
    bouts = [o.matrix_world @ v.co for o in objs for v in o.data.vertices if abs(v.co.x) > hi.x - 0.15]
    y = sum(p.y for p in bouts) / len(bouts) if bouts else 0.0
    z = sum(p.z for p in bouts) / len(bouts) if bouts else 0.0
    haut = max((o.matrix_world @ v.co for o in objs for v in o.data.vertices), key=lambda p: p.z)

    def jeu(p):  # repère du jeu : x droite, y haut, z arrière
        return [round(p.x, 2), round(p.z, 2), round(-p.y, 2)]

    return {
        "gauche": jeu(Vector((lo.x, y, z))),
        "droite": jeu(Vector((hi.x, y, z))),
        "queue": jeu(Vector((0.0, lo.y, (haut.z + lo.z) / 2))),
        "balise": jeu(Vector((0.0, haut.y, hi.z))),
    }


def main():
    a = arguments()
    racine = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    dossier = a.sortie or os.path.join(racine, "assets", "dev-only", "aircraft", a.code)
    os.makedirs(dossier, exist_ok=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.abspath(a.entree))
    for nom in filter(None, a.supprimer.split(",")):
        if nom in bpy.data.objects:
            bpy.data.objects.remove(bpy.data.objects[nom])
        else:
            print(f"[preparer_modele] absent : {nom}")
    aplatir()
    k = mettre_en_place(a)
    f = feux(maillages())
    if a.helice:
        helices(a.helice)
    lo, hi = boite(maillages())
    print(f"[preparer_modele] {a.code} : échelle ×{k:.3f}, {len(maillages())} maillages, "
          f"{hi.x - lo.x:.2f} × {hi.y - lo.y:.2f} × {hi.z - lo.z:.2f} m")

    sortie = os.path.join(dossier, "exterieur.glb")
    bpy.ops.export_scene.gltf(filepath=sortie, export_format="GLB", export_yup=True)
    rel = os.path.relpath(sortie, os.path.join(racine, "assets")).replace("\\", "/")
    anim = "" if not a.helice else (
        '\n[animation]\nhelice = "helice"\nhelice_lente = "helice_lente"\nhelice_rapide = "helice_rapide"\n')
    avert = ("" if a.distribuable else
             "# DÉVELOPPEMENT SEULEMENT : licence non commerciale, jamais dans une version distribuée.\n")
    texte = f"""# Préparé par tools/blender/preparer_modele.py (échelle et centre de gravité appliqués).
{avert}fichier = "{rel}"
echelle = 1.0
rotation_deg = [0.0, 0.0, 0.0]
decalage_m = [0.0, 0.0, 0.0]
distribuable = {'true' if a.distribuable else 'false'}
credit = "{a.credit}"

[feux]
gauche = {f['gauche']}
droite = {f['droite']}
queue = {f['queue']}
balise = {f['balise']}
{anim}"""
    with open(os.path.join(dossier, "modele.toml"), "w", encoding="utf-8") as fh:
        fh.write(texte)
    print(f"[preparer_modele] écrit {sortie} et modele.toml")


main()
