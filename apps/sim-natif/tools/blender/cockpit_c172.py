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
    "tableau": ((0.42, 0.44, 0.45), 0.5, 0.2),
    "cadran": ((0.015, 0.015, 0.018), 0.3, 0.0),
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
    "lcd_gps": (0.10, 0.35, 0.25),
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


def cadre(ext, inte, y0, y1, nom):
    """Cadre épais (anneau extrudé) entre deux contours de même nombre de points."""
    me = bpy.data.meshes.new("cadre")
    bm = bmesh.new()
    n = len(ext)
    ef = [bm.verts.new((x, y0, z)) for x, z in ext]
    eb = [bm.verts.new((x, y1, z)) for x, z in ext]
    if_ = [bm.verts.new((x, y0, z)) for x, z in inte]
    ib = [bm.verts.new((x, y1, z)) for x, z in inte]
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((ef[i], ef[j], if_[j], if_[i]))   # face avant
        bm.faces.new((eb[i], ib[i], ib[j], eb[j]))     # face arrière
        bm.faces.new((ef[i], eb[i], eb[j], ef[j]))     # paroi extérieure
        bm.faces.new((if_[i], if_[j], ib[j], ib[i]))   # paroi intérieure
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new("cadre", me)
    bpy.context.scene.collection.objects.link(ob)
    mod = ob.modifiers.new("biseau", "BEVEL")
    mod.width = 0.012
    mod.segments = 3
    mod.limit_method = "ANGLE"
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier=mod.name)
    return fin(ob, nom)


def boutons(x0, z, n, pas, r, nom, y=None):
    for k in range(n):
        cyl(x0 + k * pas, (YF - 0.008) if y is None else y, z, r, 0.012, nom, n=10)


def cockpit():
    # Tableau gris clair.
    plaque(profil_tableau(LARG, Z0, Z1, 0.16), YF, YF + 0.05, "tableau")
    # Gros cadre noir arrondi (auvent compris) qui entoure tout le tableau.
    ext = profil_tableau(LARG + 0.12, Z0 - 0.05, Z1 + 0.07, 0.24)
    inte = profil_tableau(LARG - 0.01, Z0 - 0.005, Z1 - 0.005, 0.155)
    cadre(ext, inte, YF - 0.07, YF + 0.32, "noir_mat")
    # Bande basse noire (interrupteurs, manettes).
    boite(0.0, YF - 0.004, Z0 + 0.045, LARG - 0.02, 0.012, 0.09, "bande")
    # Vis du tableau.
    for x in (-0.56, 0.14, 0.41, 0.56):
        for z in (0.40, 0.70):
            cyl(x, YF - 0.006, z, 0.005, 0.006, "vis", n=8)

    # ---- Pile radio (centre droit) ----
    xr, lr = 0.27, 0.24
    # GPS : grand écran, boutons de part et d'autre, molettes.
    z = 0.665
    boite(xr, YF - 0.014, z, lr, 0.028, 0.085, "radio", biseau=0.003)
    boite(xr, YF - 0.03, z + 0.004, 0.12, 0.004, 0.06, "lcd_gps")
    boutons(xr - 0.105, z + 0.025, 2, 0.0, 0.006, "gris_clair", YF - 0.03)
    for dz in (0.025, 0.0, -0.025):
        cyl(xr - 0.095, YF - 0.03, z + dz, 0.005, 0.012, "gris_clair", n=8)
        cyl(xr + 0.095, YF - 0.03, z + dz, 0.005, 0.012, "gris_clair", n=8)
    cyl(xr + 0.095, YF - 0.035, z - 0.03, 0.011, 0.02, "noir", n=14)
    # Boîte de mélange audio : deux rangées de petits boutons.
    z = 0.605
    boite(xr, YF - 0.012, z, lr, 0.024, 0.03, "radio", biseau=0.002)
    for dz in (0.007, -0.007):
        for k in range(10):
            boite(xr - 0.095 + k * 0.021, YF - 0.026, z + dz, 0.014, 0.006, 0.008, "gris_clair")
    # NAV/COM, ADF, transpondeur, pilote auto : deux afficheurs par appareil.
    for k, (g, d) in enumerate([("led_verte", "led_verte"), ("led_verte", "led_verte"),
                                 ("led_ambre", "led_ambre"), ("led_ambre", None), ("led_ambre", None)]):
        z = 0.555 - k * 0.046
        boite(xr, YF - 0.012, z, lr, 0.024, 0.042, "radio", biseau=0.002)
        boite(xr - 0.06, YF - 0.026, z + 0.006, 0.075, 0.004, 0.015, g)
        if d:
            boite(xr + 0.035, YF - 0.026, z + 0.006, 0.075, 0.004, 0.015, d)
        for bx in (xr - 0.095, xr - 0.03, xr + 0.02):
            boite(bx, YF - 0.026, z - 0.012, 0.012, 0.006, 0.007, "gris_clair")
        cyl(xr + 0.095, YF - 0.034, z - 0.002, 0.012, 0.018, "noir", n=14)
        cyl(xr + 0.095, YF - 0.045, z - 0.002, 0.007, 0.01, "noir", n=12)

    # ---- Partie droite ----
    # Cadrans moteur rectangulaires (température / pression d'huile, EGT, ampèremètre).
    for k in range(4):
        x, zz = 0.445 + (k % 2) * 0.07, 0.66 - (k // 2) * 0.055
        boite(x, YF - 0.006, zz, 0.06, 0.01, 0.045, "noir", biseau=0.003)
        boite(x, YF - 0.012, zz, 0.05, 0.003, 0.035, "cadran")
        boite(x - 0.005, YF - 0.015, zz, 0.003, 0.002, 0.022, "blanc")
    # Montre, compteur horaire, aérateur rond, ELT.
    cyl(0.55, YF - 0.008, 0.52, 0.028, 0.014, "noir", n=24)
    cyl(0.55, YF - 0.016, 0.52, 0.023, 0.004, "cadran", n=24)
    boite(0.44, YF - 0.008, 0.52, 0.06, 0.012, 0.022, "noir")
    cyl(0.48, YF - 0.012, 0.43, 0.032, 0.024, "noir", n=24, biseau=0.004)
    cyl(0.48, YF - 0.026, 0.43, 0.02, 0.008, "vis", n=20)
    boite(0.56, YF - 0.008, 0.43, 0.03, 0.012, 0.045, "noir")

    # ---- Rangée basse ----
    # Clé de magnétos, master rouge (double), interrupteurs blancs.
    cyl(-0.53, YF - 0.02, Z0 + 0.045, 0.022, 0.02, "chrome", n=20)
    boite(-0.53, YF - 0.035, Z0 + 0.045, 0.006, 0.02, 0.03, "noir")
    for dx in (-0.47, -0.445):
        boite(dx, YF - 0.02, Z0 + 0.045, 0.022, 0.03, 0.05, "rouge", biseau=0.003)
    for k in range(9):
        x = -0.40 + k * 0.035
        boite(x, YF - 0.012, Z0 + 0.045, 0.022, 0.012, 0.04, "noir")
        boite(x, YF - 0.024, Z0 + 0.05, 0.016, 0.012, 0.022, "blanc", biseau=0.002)
    # Réchauffage carburateur (gris), mixture (rouge, cannelée), aérateurs.
    cyl(-0.06, YF - 0.05, Z0 + 0.05, 0.004, 0.08, "chrome", n=8)
    cyl(-0.06, YF - 0.09, Z0 + 0.05, 0.022, 0.018, "gris_clair", n=14, biseau=0.003)
    cyl(0.10, YF - 0.06, Z0 + 0.05, 0.004, 0.1, "chrome", n=8)
    cyl(0.10, YF - 0.11, Z0 + 0.05, 0.03, 0.03, "rouge", n=16, biseau=0.004)
    for x in (0.50, 0.55):
        cyl(x, YF - 0.03, Z0 + 0.045, 0.016, 0.03, "blanc", n=16, biseau=0.003)
    # Disjoncteurs (rangée de petits boutons noirs).
    boutons(0.16, Z0 + 0.065, 8, 0.028, 0.006, "noir")
    boutons(0.16, Z0 + 0.03, 8, 0.028, 0.006, "noir")
    # Fente du levier de volets.
    boite(0.40, YF - 0.006, Z0 + 0.06, 0.02, 0.01, 0.12, "noir")
    # Console centrale : trim (roue noire), robinet carburant, micro.
    boite(0.0, YF - 0.12, 0.13, 0.15, 0.22, 0.26, "noir_mat", biseau=0.01)
    cyl(-0.078, YF - 0.12, 0.16, 0.07, 0.016, "noir", axe="X", n=28)
    boite(0.0, YF - 0.235, 0.05, 0.10, 0.012, 0.025, "blanc", biseau=0.003)
    boite(0.03, YF - 0.235, 0.2, 0.025, 0.02, 0.06, "noir")
    # Compas magnétique sur l'auvent.
    boite(0.0, YF + 0.0, Z1 + 0.10, 0.07, 0.06, 0.07, "noir", biseau=0.01)
    boite(0.0, YF - 0.032, Z1 + 0.10, 0.05, 0.004, 0.025, "blanc")


def manche():
    """Volant Cessna « corne de bélier » : origine au moyeu, colonne vers l'avant."""
    cyl(0.0, 0.20, 0.0, 0.018, 0.40, "chrome", n=16)                 # colonne
    cyl(0.0, 0.03, 0.0, 0.03, 0.05, "noir", n=16)                    # soufflet
    boite(0.0, -0.01, 0.0, 0.13, 0.06, 0.085, "noir", biseau=0.015)  # moyeu
    boite(0.0, -0.042, 0.005, 0.08, 0.004, 0.045, "blanc")           # plaque
    boite(0.0, -0.045, 0.012, 0.05, 0.003, 0.006, "rouge")           # liseré
    boite(0.0, 0.0, -0.025, 0.34, 0.045, 0.045, "noir", biseau=0.012)  # barre
    for s in (-1, 1):
        ob = boite(s * 0.175, 0.0, 0.045, 0.045, 0.055, 0.17, "noir", biseau=0.015)
        ob.rotation_euler = (0, s * 0.16, 0)
        boite(s * 0.19, -0.004, 0.135, 0.05, 0.06, 0.035, "noir", biseau=0.012)  # embout
        boite(s * 0.155, -0.03, 0.10, 0.012, 0.012, 0.012, "rouge")  # alternat radio


# Une répétition de texture (grain, cuir, brossé) tous les 25 cm.
UV_ECHELLE = 0.25


def uv_par_face():
    """UV « triplanaires » en coordonnées monde : chaque face est projetée sur
    le plan de son axe dominant. L'échelle du grain est ainsi la même partout
    (boîtes, cylindres, cadre), sans dépliage manuel."""
    for ob in bpy.context.scene.objects:
        if ob.type != "MESH":
            continue
        mw = ob.matrix_world
        rot = mw.to_3x3()
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        uv = bm.loops.layers.uv.verify()
        for f in bm.faces:
            n = rot @ f.normal
            a = max(range(3), key=lambda i: abs(n[i]))
            i, j = [(1, 2), (0, 2), (0, 1)][a]
            for lp in f.loops:
                p = mw @ lp.vert.co
                lp[uv].uv = (p[i] / UV_ECHELLE, p[j] / UV_ECHELLE)
        bm.to_mesh(ob.data)
        bm.free()


def exporter(nom):
    uv_par_face()
    bpy.ops.object.select_all(action="SELECT")
    path = os.path.normpath(os.path.join(SORTIE, nom))
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True,
                              export_tangents=True)
    nf = sum(len(o.data.polygons) for o in bpy.context.scene.objects if o.type == "MESH")
    print(f"{nom} : {nf} faces -> {path} ({os.path.getsize(path) // 1024} Ko)")


for nom, f in (("cockpit.glb", cockpit), ("manche.glb", manche)):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _M.clear()
    f()
    exporter(nom)
