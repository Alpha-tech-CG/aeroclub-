"""Blender : cockpit de Cessna 172 (tableau « classique ») → GLB.

    blender -b --factory-startup --python tools/blender/cockpit_c172.py

Sorties : assets/aircraft/C172/cockpit.glb (tableau, auvent, console, compas)
et assets/aircraft/C172/manche.glb (un volant Cessna).

Modélisé par nous, d'après la disposition publique d'un tableau de C172 (vue
de référence fournie par l'utilisateur, non copiée ; aucune image ni marque
reprise) : tableau gris aux coins supérieurs arrondis, auvent noir rembourré,
instruments à gauche (zone laissée libre : l'écran des instruments du jeu y
est posé), pile radio à droite, rangée d'interrupteurs, gaz (noir) et mixture
(rouge), levier de volets, aérateurs, console centrale (trim, robinet).

Repère : celui de la cabine du jeu exprimé dans Blender — X droite, Y avant,
Z haut (l'export glTF Y-haut donne x = X, y = Z, z = −Y, soit le repère avion
du jeu : origine au centre de gravité, −Z vers l'avant).
"""

import math
import os

import bmesh
import bpy

SORTIE = os.path.join(os.path.dirname(__file__), "..", "..", "assets", "aircraft", "C172")

COUL = {
    "tableau": ((0.36, 0.38, 0.40), 0.55, 0.3),
    "plaque": ((0.28, 0.30, 0.32), 0.55, 0.3),
    "noir": ((0.03, 0.03, 0.035), 0.8, 0.0),
    "noir_mat": ((0.06, 0.06, 0.065), 0.95, 0.0),
    "bande": ((0.12, 0.12, 0.13), 0.7, 0.2),
    "radio": ((0.05, 0.05, 0.055), 0.4, 0.3),
    "chrome": ((0.80, 0.80, 0.82), 0.2, 1.0),
    "blanc": ((0.92, 0.92, 0.90), 0.4, 0.0),
    "rouge": ((0.75, 0.05, 0.04), 0.35, 0.0),
    "gris_clair": ((0.70, 0.71, 0.72), 0.4, 0.6),
    "vis": ((0.20, 0.20, 0.21), 0.4, 0.8),
}
# Afficheurs (émissifs).
ECRANS = {
    "led_ambre": (1.0, 0.55, 0.05),
    "led_verte": (0.25, 1.0, 0.35),
    "lcd_bleu": (0.15, 0.45, 1.0),
}
_M = {}


def mat(nom):
    if nom in _M:
        return _M[nom]
    m = bpy.data.materials.new(nom)
    if m.node_tree is None:
        m.use_nodes = True
    b = m.node_tree.nodes.get("Principled BSDF")
    if nom in ECRANS:
        r, g, bl = ECRANS[nom]
        b.inputs["Base Color"].default_value = (r * 0.2, g * 0.2, bl * 0.2, 1)
        b.inputs["Emission Color"].default_value = (r, g, bl, 1)
        b.inputs["Emission Strength"].default_value = 2.5
    else:
        (r, g, bl), rough, metal = COUL[nom]
        b.inputs["Base Color"].default_value = (r, g, bl, 1)
        b.inputs["Roughness"].default_value = rough
        b.inputs["Metallic"].default_value = metal
    _M[nom] = m
    return m


def fin(ob, nom):
    ob.data.materials.clear()
    ob.data.materials.append(mat(nom))
    return ob


def boite(cx, cy, cz, sx, sy, sz, nom, biseau=0.0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=(cx, cy, cz))
    ob = bpy.context.object
    ob.scale = (sx, sy, sz)
    bpy.ops.object.transform_apply(scale=True)
    if biseau > 0:
        mod = ob.modifiers.new("biseau", "BEVEL")
        mod.width = biseau
        mod.segments = 2
        bpy.ops.object.modifier_apply(modifier=mod.name)
    return fin(ob, nom)


def cyl(cx, cy, cz, r, h, nom, axe="Y", n=24, biseau=0.0):
    rot = {"X": (0, math.pi / 2, 0), "Y": (math.pi / 2, 0, 0), "Z": (0, 0, 0)}[axe]
    bpy.ops.mesh.primitive_cylinder_add(vertices=n, radius=r, depth=h, location=(cx, cy, cz), rotation=rot)
    ob = bpy.context.object
    if biseau > 0:
        mod = ob.modifiers.new("biseau", "BEVEL")
        mod.width = biseau
        mod.segments = 2
        bpy.ops.object.modifier_apply(modifier=mod.name)
    return fin(ob, nom)


def profil_tableau(l, z0, z1, r, n=10):
    """Contour (X, Z) du tableau : bas droit, coins supérieurs arrondis."""
    pts = [(-l / 2, z0), (l / 2, z0)]
    for k in range(n + 1):  # coin supérieur droit
        a = k / n * math.pi / 2
        pts.append((l / 2 - r + r * math.cos(a), z1 - r + r * math.sin(a)))
    for k in range(n + 1):  # coin supérieur gauche
        a = math.pi / 2 + k / n * math.pi / 2
        pts.append((-l / 2 + r + r * math.cos(a), z1 - r + r * math.sin(a)))
    return pts


def plaque(contour, y_avant, y_arriere, nom):
    """Plaque verticale (plan X-Z) d'épaisseur y_arriere − y_avant."""
    me = bpy.data.meshes.new("plaque")
    bm = bmesh.new()
    face = bm.faces.new([bm.verts.new((x, y_avant, z)) for x, z in contour])
    r = bmesh.ops.extrude_face_region(bm, geom=[face])
    for v in [e for e in r["geom"] if isinstance(e, bmesh.types.BMVert)]:
        v.co.y = y_arriere
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new("plaque", me)
    bpy.context.scene.collection.objects.link(ob)
    return fin(ob, nom)


# Face du tableau (côté pilote) en Y = 1,24 m devant le centre de gravité.
YF = 1.24
LARG, Z0, Z1 = 1.20, 0.27, 0.76


def cockpit():
    # Tableau gris + plaque d'instruments plus sombre.
    plaque(profil_tableau(LARG, Z0, Z1, 0.16), YF, YF + 0.05, "tableau")
    boite(-0.20, YF - 0.004, 0.535, 0.70, 0.01, 0.35, "plaque", biseau=0.004)
    # Auvent anti-reflets rembourré, qui suit le haut du tableau et déborde.
    contour = profil_tableau(LARG + 0.08, Z1 - 0.05, Z1 + 0.04, 0.2)
    plaque([(x, z) for x, z in contour if z > Z1 - 0.06] + [(-(LARG + 0.08) / 2, Z1 - 0.05)], YF - 0.06, YF + 0.30, "noir_mat")
    # Bande basse noire (interrupteurs, manettes).
    boite(0.0, YF - 0.004, Z0 + 0.045, LARG - 0.02, 0.012, 0.09, "bande")
    # Vis du tableau.
    for x in (-0.56, -0.30, 0.0, 0.30, 0.56):
        for z in (0.33, 0.70):
            cyl(x, YF - 0.012, z, 0.005, 0.006, "vis", n=8)
    # Pile radio (droite) : 7 appareils empilés, afficheurs lumineux.
    xr, lr = 0.27, 0.24
    afficheurs = ["lcd_bleu", "led_ambre", "led_ambre", "led_verte", "led_ambre", "led_ambre", "led_verte"]
    for k, aff in enumerate(afficheurs):
        z = 0.69 - k * 0.048
        boite(xr, YF - 0.012, z, lr, 0.024, 0.044, "radio", biseau=0.002)
        boite(xr - 0.02, YF - 0.026, z + 0.004, 0.13, 0.004, 0.016, aff)
        for bx in (xr + 0.07, xr + 0.10):  # boutons
            cyl(bx, YF - 0.03, z - 0.004, 0.008, 0.014, "noir", n=12)
    # Partie droite : ELT, compteur horaire, cadrans annexes (noirs).
    boite(0.50, YF - 0.008, 0.62, 0.035, 0.012, 0.05, "noir")
    boite(0.50, YF - 0.008, 0.55, 0.06, 0.012, 0.022, "noir")
    # Rangée basse : clé de magnétos, master rouge (double), interrupteurs.
    cyl(-0.53, YF - 0.02, Z0 + 0.045, 0.022, 0.02, "chrome", n=20)
    boite(-0.53, YF - 0.035, Z0 + 0.045, 0.006, 0.02, 0.03, "noir")
    for dx in (-0.47, -0.445):
        boite(dx, YF - 0.02, Z0 + 0.045, 0.022, 0.03, 0.05, "rouge", biseau=0.003)
    for k in range(9):
        x = -0.40 + k * 0.035
        cyl(x, YF - 0.012, Z0 + 0.045, 0.009, 0.012, "chrome", n=12)
        boite(x, YF - 0.03, Z0 + 0.045, 0.006, 0.03, 0.006, "blanc")
    # Mixture (rouge, cannelée), réchauffage carbu, aérateurs.
    cyl(0.10, YF - 0.06, Z0 + 0.05, 0.004, 0.1, "chrome", n=8)
    cyl(0.10, YF - 0.11, Z0 + 0.05, 0.028, 0.02, "rouge", n=12, biseau=0.003)
    for z in (Z0 + 0.06, Z0 + 0.02):
        cyl(0.52, YF - 0.03, z, 0.016, 0.03, "chrome", n=16)
    # Fente du levier de volets.
    boite(0.33, YF - 0.006, Z0 + 0.06, 0.02, 0.01, 0.12, "noir")
    # Console centrale : trim (roue noire), robinet carburant, micro.
    boite(0.0, YF - 0.12, 0.13, 0.15, 0.22, 0.26, "plaque", biseau=0.01)
    cyl(-0.078, YF - 0.12, 0.16, 0.07, 0.016, "noir", axe="X", n=28)
    boite(0.0, YF - 0.235, 0.05, 0.10, 0.012, 0.025, "blanc", biseau=0.003)
    boite(0.03, YF - 0.235, 0.2, 0.025, 0.02, 0.06, "noir")
    # Compas magnétique sur l'auvent.
    boite(0.0, YF + 0.02, Z1 + 0.075, 0.07, 0.06, 0.07, "noir", biseau=0.01)
    boite(0.0, YF - 0.012, Z1 + 0.075, 0.05, 0.004, 0.025, "blanc")


def manche():
    """Volant Cessna « corne de bélier » : origine au moyeu, colonne vers l'avant."""
    cyl(0.0, 0.17, 0.0, 0.016, 0.34, "chrome", n=16)              # colonne
    boite(0.0, -0.005, 0.0, 0.12, 0.05, 0.075, "noir", biseau=0.01)  # moyeu
    boite(0.0, -0.032, 0.0, 0.07, 0.004, 0.04, "gris_clair")      # plaque
    boite(0.0, 0.0, -0.02, 0.30, 0.035, 0.035, "noir", biseau=0.008)  # barre
    for s in (-1, 1):
        ob = boite(s * 0.16, 0.0, 0.035, 0.034, 0.042, 0.13, "noir", biseau=0.01)
        ob.rotation_euler = (0, s * 0.18, 0)
        boite(s * 0.17, -0.005, 0.105, 0.04, 0.05, 0.03, "noir", biseau=0.008)  # embout


def exporter(nom):
    bpy.ops.object.select_all(action="SELECT")
    path = os.path.normpath(os.path.join(SORTIE, nom))
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
    nf = sum(len(o.data.polygons) for o in bpy.context.scene.objects if o.type == "MESH")
    print(f"{nom} : {nf} faces -> {path} ({os.path.getsize(path) // 1024} Ko)")


for nom, f in (("cockpit.glb", cockpit), ("manche.glb", manche)):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _M.clear()
    f()
    exporter(nom)
