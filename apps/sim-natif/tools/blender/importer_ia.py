"""Prépare un avion généré par IA (Tripo…) pour le jeu.

Un modèle généré arrive d'un seul tenant, à une échelle et une orientation
quelconques. Ce script :
  1. trouve l'axe des ailes (la plus grande dimension horizontale) et le nez
     (à l'opposé de la dérive, qui est le point le plus haut) ;
  2. oriente l'avion nez vers +Y Blender (−Z dans le jeu), haut vers +Z ;
  3. le met aux dimensions réelles (envergure du type d'avion) ;
  4. place l'origine au centre de gravité approximatif, roues à `--sol` m dessous ;
  5. allège le maillage (`--triangles`) ;
  6. ajoute un disque d'hélice (nœud `helice_rapide`) devant le nez ;
  7. exporte le GLB et écrit `modele.toml` (feux calculés, « dev seulement »).

Usage :
  blender -b -P tools/blender/importer_ia.py -- --entree avion.glb --type C172
          [--sortie assets/dev-only/aircraft/C172] [--triangles 80000]
          [--credit "Tripo, offre gratuite (non commercial)"]

Les modèles de l'offre gratuite Tripo sont « non commerciaux » : ils vont dans
assets/dev-only/ (ignoré par git) et `distribuable = false`.
"""
import argparse
import math
import os
import sys

import bpy
import bmesh
from mathutils import Matrix, Vector

# Dimensions publiques (m) : envergure, longueur, hauteur ; part de la longueur
# entre le nez et le centre de gravité ; hauteur du CG au-dessus des roues.
TYPES = {
    "C172": dict(envergure=11.00, longueur=8.28, hauteur=2.72, cg=0.30, sol=1.5),
    "PA28": dict(envergure=10.67, longueur=7.25, hauteur=2.22, cg=0.30, sol=1.3),
    "DA40": dict(envergure=11.94, longueur=8.06, hauteur=1.97, cg=0.32, sol=1.2),
    "BE36": dict(envergure=10.21, longueur=8.38, hauteur=2.62, cg=0.31, sol=1.4),
    "BE58": dict(envergure=11.53, longueur=9.09, hauteur=2.97, cg=0.33, sol=1.5),
    "C421": dict(envergure=12.53, longueur=11.09, hauteur=3.49, cg=0.35, sol=1.6),
}


def arguments():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--entree", required=True)
    p.add_argument("--type", required=True, choices=sorted(TYPES))
    p.add_argument("--sortie")
    p.add_argument("--triangles", type=int, default=80000)
    p.add_argument("--credit", default="Modèle généré par IA (Tripo, offre gratuite : non commercial)")
    return p.parse_args(argv)


def vider_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def maillages():
    return [o for o in bpy.context.scene.objects if o.type == "MESH"]


def tout_appliquer():
    """Applique toutes les transformations et fusionne en un seul objet."""
    objs = maillages()
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    # Détacher des parents (les glTF arrivent souvent sous un nœud racine).
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(objs) > 1:
        bpy.ops.object.join()
    for o in list(bpy.context.scene.objects):
        if o.type != "MESH":
            bpy.data.objects.remove(o)
    return maillages()[0]


def sommets(obj):
    return [obj.matrix_world @ v.co for v in obj.data.vertices]


def orienter(obj):
    """Nez vers +Y, haut vers +Z, ailes le long de X."""
    pts = sommets(obj)
    # Haut : on suppose que le générateur a mis l'avion à plat (Z en haut).
    xs, ys = [p.x for p in pts], [p.y for p in pts]
    ex, ey = max(xs) - min(xs), max(ys) - min(ys)
    # Les ailes sont la plus grande dimension horizontale : on les met sur X.
    if ey > ex:
        obj.data.transform(Matrix.Rotation(math.radians(90), 4, "Z"))
        pts = sommets(obj)
    # La dérive (point le plus haut) est à l'arrière : le nez est de l'autre côté.
    zmax = max(p.z for p in pts)
    haut = [p for p in pts if p.z > zmax - 0.08 * (zmax - min(p.z for p in pts))]
    y_derive = sum(p.y for p in haut) / len(haut)
    y_milieu = (max(p.y for p in pts) + min(p.y for p in pts)) / 2
    if y_derive > y_milieu:
        obj.data.transform(Matrix.Rotation(math.radians(180), 4, "Z"))


def boite(obj):
    pts = sommets(obj)
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    return lo, hi


def mettre_a_l_echelle(obj, t):
    lo, hi = boite(obj)
    k = t["envergure"] / (hi.x - lo.x)
    obj.data.transform(Matrix.Scale(k, 4))
    lo, hi = boite(obj)
    # Origine : centrée en X, au CG en Y (nez en +Y), roues à `sol` m sous le CG.
    longueur = hi.y - lo.y
    cg_y = hi.y - t["cg"] * longueur
    cible = Vector(((lo.x + hi.x) / 2, cg_y, lo.z + t["sol"]))
    obj.data.transform(Matrix.Translation(-cible))
    return k


def alleger(obj, triangles):
    n = sum(len(p.vertices) - 2 for p in obj.data.polygons)
    if n <= triangles:
        return n
    m = obj.modifiers.new("allegement", "DECIMATE")
    m.ratio = triangles / n
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.modifier_apply(modifier=m.name)
    return sum(len(p.vertices) - 2 for p in obj.data.polygons)


def disque_helice(obj, t):
    """Disque translucide devant le nez (nœud animé par le jeu quand l'hélice tourne vite)."""
    lo, hi = boite(obj)
    rayon = 0.95 if t["envergure"] < 12 else 1.0
    bm = bmesh.new()
    bmesh.ops.create_circle(bm, cap_ends=True, segments=48, radius=rayon)
    me = bpy.data.meshes.new("helice_rapide")
    bm.to_mesh(me)
    bm.free()
    disque = bpy.data.objects.new("helice_rapide", me)
    bpy.context.scene.collection.objects.link(disque)
    # Le cercle est dans le plan XY : on le met face à l'avant (plan XZ).
    disque.rotation_euler = (math.radians(90), 0, 0)
    # Hauteur du moyeu : à peu près le milieu du capot, 40 % de la hauteur sous le haut de cabine.
    disque.location = (0.0, hi.y + 0.05, lo.z + 0.45 * (hi.z - lo.z))
    mat = bpy.data.materials.new("disque_helice")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.08, 0.08, 0.08, 1.0)
    bsdf.inputs["Alpha"].default_value = 0.18
    mat.blend_method = "BLEND"
    me.materials.append(mat)
    return disque


def ecrire_modele_toml(dossier, code, obj, credit):
    lo, hi = boite(obj)
    # Repère du jeu : x = droite, y = haut, z = arrière (nez vers −Z).
    def jeu(p):
        return [round(p.x, 2), round(p.z, 2), round(-p.y, 2)]

    pts = sommets(obj)
    zmax = max(p.z for p in pts)
    sommet_derive = max(pts, key=lambda p: p.z)
    y_aile = [p.y for p in pts if abs(abs(p.x) - (hi.x - lo.x) / 2) < 0.15]
    y_bout = sum(y_aile) / len(y_aile) if y_aile else 0.0
    z_aile = [p.z for p in pts if abs(abs(p.x) - (hi.x - lo.x) / 2) < 0.15]
    z_bout = sum(z_aile) / len(z_aile) if z_aile else 0.0
    feux = {
        "gauche": jeu(Vector((lo.x, y_bout, z_bout))),
        "droite": jeu(Vector((hi.x, y_bout, z_bout))),
        "queue": jeu(Vector((0.0, lo.y, (zmax + lo.z) / 2))),
        "balise": jeu(Vector((0.0, sommet_derive.y, zmax))),
    }
    texte = f"""# Modèle généré par IA puis préparé par tools/blender/importer_ia.py.
# DÉVELOPPEMENT SEULEMENT : licence non commerciale (offre gratuite) — à
# régénérer avec une offre commerciale avant toute distribution du jeu.
fichier = "dev-only/aircraft/{code}/exterieur.glb"
echelle = 1.0
rotation_deg = [0.0, 0.0, 0.0]
decalage_m = [0.0, 0.0, 0.0]
distribuable = false
credit = "{credit}"

[feux]
gauche = {feux['gauche']}
droite = {feux['droite']}
queue = {feux['queue']}
balise = {feux['balise']}

[animation]
helice_rapide = "helice_rapide"
"""
    with open(os.path.join(dossier, "modele.toml"), "w", encoding="utf-8") as f:
        f.write(texte)


def main():
    a = arguments()
    t = TYPES[a.type]
    racine = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    dossier = a.sortie or os.path.join(racine, "assets", "dev-only", "aircraft", a.type)
    os.makedirs(dossier, exist_ok=True)

    vider_scene()
    bpy.ops.import_scene.gltf(filepath=os.path.abspath(a.entree))
    obj = tout_appliquer()
    obj.name = "avion"
    orienter(obj)
    k = mettre_a_l_echelle(obj, t)
    n = alleger(obj, a.triangles)
    disque_helice(obj, t)
    lo, hi = boite(obj)
    print(f"[importer_ia] {a.type} : échelle ×{k:.3f}, {n} triangles, "
          f"envergure {hi.x - lo.x:.2f} m, longueur {hi.y - lo.y:.2f} m (réelle {t['longueur']} m), "
          f"hauteur {hi.z - lo.z:.2f} m (réelle {t['hauteur']} m)")

    sortie = os.path.join(dossier, "exterieur.glb")
    bpy.ops.export_scene.gltf(filepath=sortie, export_format="GLB", export_yup=True)
    ecrire_modele_toml(dossier, a.type, obj, a.credit)
    print(f"[importer_ia] écrit {sortie} et modele.toml")


main()
