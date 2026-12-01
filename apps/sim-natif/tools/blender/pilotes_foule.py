# Version « foule » des pilotes Tripo (assets/dev-only/tripo/pilotes/) :
# maillage décimé (~4 000 triangles au lieu de ~18 000) et textures réduites
# (couleur 1024², normales et rugosité 512²), squelette et animations
# conservés. Sert aux piétons de l'aérodrome (pilotes.rs) ; les occupants
# de l'avion gardent le modèle complet.
#
#   blender -b -P tools/blender/pilotes_foule.py
#
# Dérivé des modèles Tripo : reste dans dev-only (non distribuable).
import os
import bpy

ICI = os.path.dirname(os.path.abspath(__file__))
DOSSIER = os.path.normpath(os.path.join(ICI, "..", "..", "assets", "dev-only", "tripo", "pilotes"))
TRIANGLES = 4000


def reduire_images():
    for im in bpy.data.images:
        if im.size[0] == 0:
            continue
        cote = 1024 if im.size[0] >= 4096 else 512
        if im.size[0] > cote:
            im.scale(cote, cote)
        # Réécrite en JPEG à l'export (plus léger que PNG pour la peau/tissu).
        im.file_format = "JPEG"


for nom in ("homme", "femme"):
    src = os.path.join(DOSSIER, f"pilote_{nom}.glb")
    if not os.path.isfile(src):
        print("absent :", src)
        continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=src)
    for ob in bpy.data.objects:
        if ob.type != "MESH":
            continue
        n = sum(len(p.vertices) - 2 for p in ob.data.polygons)
        m = ob.modifiers.new("decime", "DECIMATE")
        m.ratio = min(1.0, TRIANGLES / max(n, 1))
        bpy.context.view_layer.objects.active = ob
        # Le modificateur Armature doit rester APRÈS la décimation.
        while ob.modifiers[0].name != "decime":
            bpy.ops.object.modifier_move_up(modifier="decime")
        bpy.ops.object.modifier_apply(modifier="decime")
        print(nom, "triangles", n, "->", sum(len(p.vertices) - 2 for p in ob.data.polygons))
    reduire_images()
    dst = os.path.join(DOSSIER, f"pilote_{nom}_foule.glb")
    bpy.ops.export_scene.gltf(
        filepath=dst,
        export_format="GLB",
        export_animations=True,
        export_animation_mode="ACTIONS",
        export_image_format="JPEG",
        export_jpeg_quality=85,
        export_yup=True,
    )
    print("écrit", dst, os.path.getsize(dst))
