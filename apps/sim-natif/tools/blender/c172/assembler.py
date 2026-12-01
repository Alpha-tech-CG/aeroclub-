"""Cessna 172 « HD » : construit chaque pièce, assemble, exporte le GLB du jeu.

    blender -b --factory-startup -P tools/blender/c172/assembler.py -- \
        [--rendu DOSSIER] [--pas-d-export]

Pièces (un module chacune) : fuselage.py, aile.py, empennage.py, train.py,
helice.py, details.py ; outils communs : commun.py.

Sorties : assets/aircraft/C172/exterieur.glb et modele.toml (feux, pièces
animées). `--rendu` : images de contrôle (chaque pièce seule, puis l'avion
assemblé sous plusieurs angles) dans DOSSIER.

Modèle de l'Académie, distribuable : aucun maillage, plan ni texture tiers.
"""
import math
import os
import sys

import bpy
from mathutils import Vector

ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ICI)

import aile  # noqa: E402
import commun  # noqa: E402
import details  # noqa: E402
import empennage  # noqa: E402
import fuselage  # noqa: E402
import habitacle  # noqa: E402
import helice  # noqa: E402
import rivets  # noqa: E402
import train  # noqa: E402

SORTIE = os.path.normpath(os.path.join(ICI, "..", "..", "..", "assets", "aircraft", "C172"))


def arguments():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    rendu, export, habitacle_aussi = None, True, False
    i = 0
    while i < len(argv):
        if argv[i] == "--rendu":
            rendu = argv[i + 1]
            i += 1
        elif argv[i] == "--pas-d-export":
            export = False
        elif argv[i] == "--avec-habitacle":
            habitacle_aussi = True
        i += 1
    return rendu, export, habitacle_aussi


def jeu(p):
    """Blender (X, Y, Z) → repère du jeu (x, y = Z, z = −Y), arrondi."""
    return [round(p[0], 3), round(p[2], 3), round(-p[1], 3)]


def ecrire_modele_toml(feux_ailes, balise, queue):
    texte = f"""# Apparence du Diam's PI 01 : modèle « HD » de l'Académie, généré par
# tools/blender/c172/assembler.py (une pièce par module), aux cotes du C172
# relevées sur un plan 3 vues à l'échelle et recoupées avec les cotes
# publiques du C172S. Livrée tout blanc, immatriculée {details.IMMATRICULATION}.
# Distribuable : aucun maillage, plan ni texture tiers.
fichier = "aircraft/C172/exterieur.glb"
echelle = 1.0
rotation_deg = [0.0, 0.0, 0.0]    # déjà nez vers −Z
decalage_m = [0.0, 0.0, 0.0]      # origine au centre de gravité, roues à 1,5 m dessous
distribuable = true
credit = "Diam's PI 01 : modèle maison (tools/blender/c172/)"

[feux]                            # positions dans le repère avion du jeu (m)
gauche = {jeu(feux_ailes['g'])}
droite = {jeu(feux_ailes['d'])}
queue = {jeu(queue)}
balise = {jeu(balise)}

[animation]                       # noms des nœuds du glTF (origine sur la charnière)
aileron_gauche = "aileron_g"
aileron_droit = "aileron_d"
profondeur = ["profondeur_g", "profondeur_d"]
direction = "direction"
helice = "helice"
helice_lente = "helice_lente"
helice_rapide = "helice_rapide"
# Pièces animées sous leur nom fixe (aircraft_view.rs) : volet_g, volet_d,
# tab_trim (enfant de profondeur_d), roulette_avant, porte_g, porte_d.
"""
    with open(os.path.join(SORTIE, "modele.toml"), "w", encoding="utf-8") as f:
        f.write(texte)


# ---------------------------------------------------------------------------
# Rendus de contrôle
# ---------------------------------------------------------------------------
def studio():
    sc = bpy.context.scene
    ids = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items]
    sc.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in ids else "BLENDER_EEVEE"
    sc.render.resolution_x, sc.render.resolution_y = 1400, 800
    try:
        sc.eevee.taa_render_samples = 48
    except AttributeError:
        pass
    w = bpy.data.worlds.new("ciel")
    sc.world = w
    if w.node_tree is None:
        w.use_nodes = True
    nt = w.node_tree
    fond = nt.nodes.get("Background")
    try:
        ciel = nt.nodes.new("ShaderNodeTexSky")
        types = [e.identifier for e in ciel.bl_rna.properties["sky_type"].enum_items]
        for t in ("MULTIPLE_SCATTERING", "NISHITA", "SINGLE_SCATTERING"):
            if t in types:
                ciel.sky_type = t
                break
        for attr, val in (("sun_elevation", math.radians(38)), ("sun_rotation", math.radians(215)), ("altitude", 100.0)):
            if hasattr(ciel, attr):
                setattr(ciel, attr, val)
        nt.links.new(ciel.outputs["Color"], fond.inputs["Color"])
        fond.inputs["Strength"].default_value = 0.35
    except Exception as e:  # pas de ciel physique : fond bleu clair
        print("ciel simple :", e)
        fond.inputs["Color"].default_value = (0.55, 0.68, 0.85, 1)
        fond.inputs["Strength"].default_value = 1.0
    soleil = bpy.data.objects.new("soleil", bpy.data.lights.new("soleil", "SUN"))
    soleil.data.energy = 4.0
    soleil.data.angle = math.radians(1.5)
    soleil.rotation_euler = (math.radians(52), 0, math.radians(-35))
    sc.collection.objects.link(soleil)
    cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    cam.data.lens = 50
    sc.collection.objects.link(cam)
    sc.camera = cam
    return cam


def sol():
    import bmesh

    bm = bmesh.new()
    t = 40
    vs = [bm.verts.new((x, y, commun.Z_SOL - 0.001)) for x, y in ((-t, -t), (t, -t), (t, t), (-t, t))]
    bm.faces.new(vs)
    me = bpy.data.meshes.new("sol")
    bm.to_mesh(me)
    m = bpy.data.materials.new("sol")
    if m.node_tree is None:
        m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.32, 0.32, 0.31, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.8
    me.materials.append(m)
    ob = bpy.data.objects.new("sol", me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def cadrer(cam, objs, direction, marge=1.08):
    pts = [o.matrix_world @ v.co for o in objs if o.type == "MESH" for v in o.data.vertices]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    c = (lo + hi) / 2
    r = (hi - lo).length / 2
    fov = 2 * math.atan(36 / 2 / cam.data.lens)
    d = Vector(direction).normalized()
    cam.location = c + d * (r / math.sin(fov / 2) * marge * 0.62)
    cam.rotation_euler = (c - cam.location).to_track_quat("-Z", "Y").to_euler()


def rendre(chemin):
    bpy.context.scene.render.filepath = chemin
    bpy.ops.render.render(write_still=True)
    print("[c172] rendu", chemin)


def rendus(dossier, groupes):
    os.makedirs(dossier, exist_ok=True)
    cam = studio()
    tous = [o for objs in groupes.values() for o in objs]
    vues_pieces = {
        "fuselage": (-0.8, 0.75, 0.35),
        "aile": (-0.35, 0.6, 0.7),
        "empennage": (-0.8, -0.6, 0.35),
        "train": (-0.75, 0.7, 0.25),
        "helice": (-0.55, 0.8, 0.25),
        "details": (-0.8, 0.6, 0.5),
        "rivets": (-0.35, 0.6, 0.7),
    }
    flous = {"helice_lente", "helice_rapide"}
    for nom, objs in groupes.items():
        for o in tous:
            o.hide_render = o not in objs or o.name in flous
        cadrer(cam, objs, vues_pieces.get(nom, (-0.7, 0.7, 0.4)))
        rendre(os.path.join(dossier, f"piece_{nom}.png"))
    for o in tous:
        o.hide_render = o.name in flous
    sol()
    vues = {
        "avion_3q_avant": ((-0.78, 0.62, 0.22), 1.0),
        "avion_profil": ((-1.0, 0.0, 0.04), 1.0),
        "avion_3q_arriere": ((0.75, -0.62, 0.30), 1.0),
        "avion_dessus": ((-0.25, 0.15, 1.0), 1.0),
        "avion_face": ((0.0, 1.0, 0.10), 1.0),
        "avion_nez": ((-0.55, 0.8, 0.05), 0.42),
        "avion_droite": ((1.0, -0.15, 0.12), 1.0),
        "avion_cabine": ((0.9, -0.35, 0.45), 0.5),
        "avion_prevol": ((-0.7, 0.45, 0.35), 0.35),
    }
    for nom, (d, zoom) in vues.items():
        zooms = {"avion_nez": ("nez_capot", "cone_helice", "carenage_avant", "roue_avant", "levre", "pare_brise"),
                 "avion_cabine": ("vitre_porte", "vitre_arriere", "lunette", "pare_brise", "immatriculation"),
                 "avion_prevol": ("hauban_g", "marchepied_hauban_g", "anneau_amarrage_g", "carenage_g", "charnieres")}
        cible = tous if zoom >= 1 else [o for o in tous if o.name.startswith(zooms[nom])]
        cadrer(cam, cible, d, marge=1.0 if zoom >= 1 else 1.3)
        rendre(os.path.join(dossier, f"{nom}.png"))


def main():
    rendu, export, habitacle_aussi = arguments()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    commun.reinitialiser()
    groupes = {}
    groupes["fuselage"] = fuselage.construire()
    objs_aile, feux_ailes = aile.construire()
    groupes["aile"] = objs_aile
    objs_emp, balise, queue = empennage.construire()
    groupes["empennage"] = objs_emp
    groupes["train"] = train.construire()
    groupes["helice"] = helice.construire()
    groupes["details"] = details.construire()
    groupes["rivets"] = rivets.construire()
    tous = [o for objs in groupes.values() for o in objs]
    n_tri = sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in tous if o.type == "MESH")
    print(f"[c172] {len(tous)} pièces, {n_tri} triangles")
    if export:
        bpy.ops.object.select_all(action="DESELECT")
        for o in tous:
            o.select_set(True)
        chemin = os.path.join(SORTIE, "exterieur.glb")
        bpy.ops.export_scene.gltf(filepath=chemin, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
        ecrire_modele_toml(feux_ailes, balise, queue)
        print(f"[c172] → {chemin} ({os.path.getsize(chemin) // 1024} Ko) et modele.toml")
    # Habitacle (vu de l'intérieur) : exporté à part, même repère, seulement
    # sur demande (`--avec-habitacle`) : le fichier est suivi par la cabine.
    hab = habitacle.construire() if habitacle_aussi else []
    if export and habitacle_aussi:
        bpy.ops.object.select_all(action="DESELECT")
        for o in hab:
            o.select_set(True)
        chemin = os.path.join(SORTIE, "habitacle.glb")
        bpy.ops.export_scene.gltf(filepath=chemin, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
        print(f"[c172] → {chemin} ({os.path.getsize(chemin) // 1024} Ko)")
    for o in hab:
        o.hide_render = True
    if rendu:
        rendus(rendu, groupes)


main()
