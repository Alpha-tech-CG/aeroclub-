"""Vérifie les pièces mobiles du PI 01 : charge assets/aircraft/C172/exterieur.glb,
braque chaque pièce comme le jeu (aircraft_view.rs, mêmes débattements C172S)
et rend des gros plans.

    blender -b --factory-startup -P tools/blender/c172/verifier_mouvements.py -- DOSSIER

Axes : le jeu tourne chaque pièce autour de son axe LOCAL (glTF X ou Y) ;
après import dans Blender, glTF X = X local, glTF Y = Z local.
"""
import math
import os
import sys

import bpy
from mathutils import Quaternion, Vector

ICI = os.path.dirname(os.path.abspath(__file__))
GLB = os.path.normpath(os.path.join(ICI, "..", "..", "..", "assets", "aircraft", "C172", "exterieur.glb"))

# Débattements C172S (TCDS 3A12) — mêmes valeurs que aircraft_view::debattements.
AILERON_HAUT, AILERON_BAS = 20.0, 15.0
PROF_HAUT, PROF_BAS = 28.0, 23.0
DIRECTION = 16.0 + 10.0 / 60.0
TAB_HAUT, TAB_BAS = 22.0, 19.0
ROULETTE = 10.0
DETENTE = 0.06
PORTE = 60.0


def braquage(cmd, haut, bas):
    return cmd * bas if cmd >= 0 else cmd * haut


def scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=GLB)
    sc = bpy.context.scene
    ids = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items]
    sc.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in ids else "BLENDER_EEVEE"
    sc.render.resolution_x, sc.render.resolution_y = 1200, 760
    w = bpy.data.worlds.new("ciel")
    sc.world = w
    w.use_nodes = True
    fond = w.node_tree.nodes.get("Background")
    fond.inputs["Color"].default_value = (0.55, 0.66, 0.80, 1)
    fond.inputs["Strength"].default_value = 0.9
    soleil = bpy.data.objects.new("soleil", bpy.data.lights.new("soleil", "SUN"))
    soleil.data.energy = 3.5
    soleil.rotation_euler = (math.radians(50), 0, math.radians(-30))
    sc.collection.objects.link(soleil)
    cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    sc.collection.objects.link(cam)
    sc.camera = cam
    repos = {o.name: (o.rotation_quaternion.copy() if o.rotation_mode == "QUATERNION" else o.rotation_euler.to_quaternion(), o.location.copy()) for o in bpy.data.objects}
    for o in bpy.data.objects:
        if o.type in ("MESH", "EMPTY"):
            o.rotation_mode = "QUATERNION"
    # Disques d'hélice cachés (pales nettes).
    for n in ("helice_lente", "helice_rapide"):
        if n in bpy.data.objects:
            bpy.data.objects[n].hide_render = True
    return cam, repos


def poser(repos, etat):
    """etat : {nom: (axe 'X' ou 'Z', degrés[, coulisse m le long de Z])}."""
    for nom, (q, t) in repos.items():
        o = bpy.data.objects.get(nom)
        if o is not None and o.type in ("MESH", "EMPTY"):
            o.rotation_quaternion = q
            o.location = t
    for nom, v in etat.items():
        o = bpy.data.objects[nom]
        q, t = repos[nom]
        axe = Vector((1, 0, 0)) if v[0] == "X" else Vector((0, 0, 1))
        o.rotation_quaternion = q @ Quaternion(axe, math.radians(v[1]))
        if len(v) > 2:
            o.location = t - (q @ Vector((0, 0, 1))) * v[2]


def viser(cam, de, vers, focale):
    cam.location = Vector(de)
    cam.rotation_mode = "XYZ"
    cam.rotation_euler = (Vector(vers) - cam.location).to_track_quat("-Z", "Y").to_euler()
    cam.data.lens = focale


def rendre(dossier, nom):
    bpy.context.scene.render.filepath = os.path.join(dossier, nom + ".png")
    bpy.ops.render.render(write_still=True)
    print("[verif] rendu", nom)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    dossier = argv[0] if argv else os.path.join(ICI, "verif")
    os.makedirs(dossier, exist_ok=True)
    cam, repos = scene()
    # Repère Blender après import : X droite, Y avant, Z haut.
    # (nom, pose, caméra, cible, focale[, plan de coupe : distance de la caméra])
    C_AIL, C_VOL, C_PROF = 3.9, 1.6, 0.6  # stations des coupes (m depuis l'axe)
    vues = [
        # Ailerons, manche à droite : gauche en bas (15°), droit en haut (20°).
        ("ailerons_neutres", {}, (0, -10.5, 0.9), (0, 0.4, 0.45), 32),
        ("ailerons_manche_droite", {"aileron_g": ("X", braquage(1, AILERON_HAUT, AILERON_BAS)), "aileron_d": ("X", braquage(-1, AILERON_HAUT, AILERON_BAS))}, (0, -10.5, 0.9), (0, 0.4, 0.45), 32),
        ("aileron_g_coupe_neutre", {}, (-9.0, -0.25, 0.47), (-1.0, -0.25, 0.47), 120, 9.0 - C_AIL),
        ("aileron_g_coupe_bas15", {"aileron_g": ("X", 15)}, (-9.0, -0.25, 0.47), (-1.0, -0.25, 0.47), 120, 9.0 - C_AIL),
        ("aileron_g_coupe_haut20", {"aileron_g": ("X", -20)}, (-9.0, -0.25, 0.47), (-1.0, -0.25, 0.47), 120, 9.0 - C_AIL),
        ("aileron_g_dessus_haut20", {"aileron_g": ("X", -20)}, (-5.6, -3.6, 2.3), (-3.9, -0.6, 0.45), 50),
    ]
    # Volets : coupe à 1,6 m de l'axe (recul + descente, fente ouverte).
    for d in (0, 10, 20, 30):
        vues.append((f"volet_{d:02d}_coupe", {"volet_g": ("X", d), "volet_d": ("X", d)}, (-9.0, -0.35, 0.25), (-1.0, -0.35, 0.25), 120, 9.0 - C_VOL))
    vues.append(("volets_30_trois_quarts_arriere", {"volet_g": ("X", 30), "volet_d": ("X", 30)}, (-4.5, -6.5, 1.4), (-1.2, -0.3, 0.2), 40))
    # Profondeur et compensateur (gouverne droite, coupe dans le tab).
    for nom, e, tab in (("profondeur_neutre", 0, 0), ("profondeur_haut28", -1, 0), ("profondeur_bas23", 1, 0), ("tab_cabreur_bas19", 0, 1), ("tab_piqueur_haut22", 0, -1)):
        a = braquage(e, PROF_HAUT, PROF_BAS)
        vues.append((nom, {"profondeur_g": ("X", a), "profondeur_d": ("X", a), "tab_trim": ("X", braquage(tab, TAB_HAUT, TAB_BAS))}, (7.0, -4.9, -0.03), (0.0, -4.9, -0.03), 120, 7.0 - C_PROF))
    vues.append(("tab_trois_quarts", {"tab_trim": ("X", 19)}, (2.6, -7.2, 1.2), (0.6, -5.1, -0.05), 50))
    # Direction (pied droit : bord de fuite vers la droite).
    vues.append(("direction_pied_droit", {"direction": ("Z", DIRECTION)}, (0.0, -10.5, 2.4), (0, -5.0, 0.4), 50))
    vues.append(("direction_pied_gauche", {"direction": ("Z", -DIRECTION)}, (0.0, -10.5, 2.4), (0, -5.0, 0.4), 50))
    # Roulette avant : pied droit au sol (−10° : roue vers la droite), puis jambe détendue.
    vues.append(("roulette_neutre_dessous", {}, (0.0, 1.55, -5.0), (0, 1.75, -1.3), 45))
    vues.append(("roulette_pied_droit_dessous", {"roulette_avant": ("Z", -ROULETTE)}, (0.0, 1.55, -5.0), (0, 1.75, -1.3), 45))
    vues.append(("amortisseur_comprime_sol", {}, (1.9, 1.75, -1.15), (0, 1.75, -1.15), 50))
    vues.append(("amortisseur_detendu_vol", {"roulette_avant": ("Z", 0, DETENTE)}, (1.9, 1.75, -1.15), (0, 1.75, -1.15), 50))
    # Portes.
    vues.append(("portes_fermees", {}, (-4.2, 2.6, 0.2), (-0.5, -0.5, -0.4), 38))
    vues.append(("portes_ouvertes_60", {"porte_g": ("Z", -PORTE), "porte_d": ("Z", PORTE)}, (-4.2, 2.6, 0.2), (-0.5, -0.5, -0.4), 38))
    vues.append(("portes_ouvertes_dessous", {"porte_g": ("Z", -PORTE), "porte_d": ("Z", PORTE)}, (0.0, -0.1, -6.5), (0.0, 0.0, 0.0), 40))
    # Détails : prises d'air, lucarnes, sorties.
    vues.append(("detail_nez_prises", {}, (-1.4, 4.6, -0.6), (0, 2.1, -0.4), 45))
    vues.append(("detail_dessous_capot", {}, (-1.2, 3.2, -2.6), (0, 1.3, -0.7), 40))
    vues.append(("detail_lucarnes_toit", {}, (-2.2, -1.5, 3.6), (0, 0.4, 0.6), 40))
    vues.append(("detail_aerateur_emplanture", {}, (-1.8, 2.6, 0.5), (-0.7, 0.55, 0.45), 60))
    for nom, etat, de, vers, f, *coupe in vues:
        poser(repos, etat)
        viser(cam, de, vers, f)
        cam.data.clip_start = coupe[0] if coupe else 0.1
        rendre(dossier, nom)


main()
