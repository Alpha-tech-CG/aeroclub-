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


def nommer(ob, nom):
    """Nom d'objet lu par le jeu (`commandes.rs`) pour rendre la pièce cliquable.
    L'origine est ramenée au centre de la pièce : le jeu la fait pivoter ou
    coulisser autour d'elle (sinon elle tournerait autour du centre de l'avion)."""
    ob.name = nom
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.origin_set(type="ORIGIN_GEOMETRY", center="BOUNDS")
    return ob


def interrupteur(x, z, cmd, nom="chrome"):
    """Interrupteur à levier (« bat-handle ») : embase noire + levier incliné
    vers le bas (OFF) ; le jeu le relève quand il est sur ON."""
    cyl(x, YF - 0.006, z, 0.007, 0.008, "noir", n=12)
    ob = cyl(x, YF - 0.018, z - 0.004, 0.0028, 0.022, nom, n=8)
    ob.rotation_euler = (math.pi / 2 + 0.35, 0, 0)
    nommer(ob, cmd)


def disjoncteur(x, z):
    cyl(x, YF - 0.006, z, 0.0065, 0.008, "noir", n=12)
    cyl(x, YF - 0.012, z, 0.0045, 0.006, "gris_clair", n=12)


def cockpit():
    """Disposition d'un tableau de C172S (relevée sur une vue de face) :
    six-pack, colonne NAV/ADF et jauges moteur dessinés par le jeu (zone
    x ∈ [-0,59 ; -0,01], z ∈ [0,40 ; 0,74]) ; ici tout le reste."""
    # Tableau gris clair.
    plaque(profil_tableau(LARG, Z0, Z1, 0.16), YF, YF + 0.05, "tableau")
    # Gros cadre noir arrondi (auvent compris) qui entoure tout le tableau.
    ext = profil_tableau(LARG + 0.12, Z0 - 0.05, Z1 + 0.07, 0.24)
    inte = profil_tableau(LARG - 0.01, Z0 - 0.005, Z1 - 0.005, 0.155)
    cadre(ext, inte, YF - 0.07, YF + 0.32, "noir_mat")
    # Vis du tableau.
    for x, z in ((-0.56, 0.72), (-0.005, 0.72), (0.56, 0.60), (-0.005, 0.40), (0.56, 0.40), (0.21, 0.72)):
        cyl(x, YF - 0.006, z, 0.005, 0.006, "vis", n=8)

    # ---- Pile radio (x ≈ 0 à 0,19) : audio, GPS, NAV/COM 1 et 2, ADF,
    # transpondeur, pilote automatique. Les afficheurs (fréquences…) sont
    # dessinés par le jeu sur des fenêtres posées devant ces faces. ----
    xr, lr = 0.095, 0.198
    # Boîte de mélange audio.
    z = 0.7185
    boite(xr, YF - 0.012, z, lr, 0.024, 0.035, "radio", biseau=0.002)
    for k in range(9):
        boite(xr - 0.07 + k * 0.016, YF - 0.026, z + 0.006, 0.011, 0.006, 0.007, "gris_clair")
        boite(xr - 0.07 + k * 0.016, YF - 0.026, z - 0.008, 0.011, 0.006, 0.007, "gris_clair")
    cyl(xr + 0.085, YF - 0.03, z, 0.009, 0.014, "noir", n=14)
    # GPS : grand écran, boutons de part et d'autre, molettes.
    z = 0.6655
    boite(xr, YF - 0.014, z, lr, 0.028, 0.057, "radio", biseau=0.003)
    boite(xr - 0.005, YF - 0.03, z + 0.004, 0.11, 0.004, 0.04, "lcd_gps")
    for dz in (0.015, 0.0, -0.015):
        cyl(xr - 0.08, YF - 0.03, z + dz, 0.005, 0.012, "gris_clair", n=8)
    cyl(xr + 0.08, YF - 0.035, z - 0.012, 0.011, 0.02, "noir", n=14)
    for k in range(8):
        boite(xr - 0.05 + k * 0.014, YF - 0.03, z - 0.022, 0.01, 0.006, 0.006, "gris_clair")
    # NAV/COM 1 et 2 : afficheur en haut, boutons et molettes doubles dessous.
    for z, zaff in ((0.601, 0.612), (0.5425, 0.553)):
        boite(xr, YF - 0.012, z, lr, 0.024, 0.054, "radio", biseau=0.002)
        for bx in (xr - 0.08, xr - 0.02, xr + 0.03):
            boite(bx, YF - 0.026, zaff - 0.026, 0.012, 0.006, 0.008, "gris_clair")
        for bx in (xr - 0.045, xr + 0.075):
            cyl(bx, YF - 0.034, zaff - 0.026, 0.011, 0.018, "noir", n=14)
            cyl(bx, YF - 0.045, zaff - 0.026, 0.007, 0.01, "noir", n=12)
    # ADF, transpondeur, pilote auto : afficheur à gauche, commandes à droite.
    for z in (0.489, 0.4455, 0.40):
        boite(xr, YF - 0.012, z, lr, 0.024, 0.039, "radio", biseau=0.002)
        cyl(xr + 0.075, YF - 0.034, z, 0.011, 0.018, "noir", n=14)
        for k in range(3):
            boite(xr - 0.05 + k * 0.03, YF - 0.026, z - 0.014, 0.012, 0.006, 0.006, "gris_clair")

    # ---- Partie droite : interrupteur de l'ELT, horamètre. ----
    boite(0.509, YF - 0.006, 0.678, 0.034, 0.012, 0.03, "noir", biseau=0.002)
    boite(0.509, YF - 0.016, 0.678, 0.012, 0.01, 0.012, "blanc")
    boite(0.509, YF - 0.006, 0.634, 0.055, 0.012, 0.022, "noir", biseau=0.002)
    boite(0.509, YF - 0.013, 0.634, 0.04, 0.003, 0.01, "blanc")

    # ---- Sous les jauges moteur : rangée de disjoncteurs de l'avionique. ----
    boite(-0.448, YF - 0.003, 0.428, 0.275, 0.006, 0.034, "bande", biseau=0.002)
    for k in range(7):
        disjoncteur(-0.555 + k * 0.035, 0.425)
    # Passages des colonnes de manche.
    for x in (-0.278, 0.281):
        cyl(x, YF - 0.003, 0.459, 0.036, 0.006, "noir_mat", n=28)
        cyl(x, YF - 0.006, 0.459, 0.022, 0.006, "noir", n=24)

    # ---- Tableau inférieur (bande noire, z 0,27 à 0,38). ----
    boite(0.0, YF - 0.004, Z0 + 0.055, LARG - 0.02, 0.012, 0.11, "bande")
    # Clé de magnétos (OFF R L BOTH START) et master séparé ALT / BAT (rouge).
    nommer(cyl(-0.54, YF - 0.012, 0.335, 0.024, 0.008, "chrome", n=24), "cmd_magnetos_socle")
    cyl(-0.54, YF - 0.02, 0.335, 0.012, 0.012, "noir", n=16)
    nommer(boite(-0.54, YF - 0.034, 0.335, 0.006, 0.022, 0.03, "chrome"), "cmd_magnetos")
    for dx, cmd in ((-0.492, "cmd_alt"), (-0.474, "cmd_bat")):
        nommer(boite(dx, YF - 0.016, 0.322, 0.016, 0.022, 0.05, "rouge", biseau=0.003), cmd)
    # Disjoncteurs (volets, instruments, bus avionique, bille-aiguille, éclairage).
    for k in range(6):
        disjoncteur(-0.445 + k * 0.0285, 0.356)
    # Interrupteurs : pompe, anticollision, phare, roulage, navigation, strobe, réchauffage Pitot.
    for k, cmd in enumerate(("pompe", "balise", "phare", "roulage", "nav", "strobe", "pitot")):
        interrupteur(-0.445 + k * 0.0285, 0.305, "cmd_" + cmd)
    # Master avionique (double bascule).
    for dx in (-0.25, -0.236):
        nommer(boite(dx, YF - 0.012, 0.33, 0.012, 0.016, 0.034, "blanc", biseau=0.002), "cmd_avionique")
    # Alarme alternateur, avertisseur.
    disjoncteur(-0.20, 0.356)
    disjoncteur(-0.17, 0.356)
    # Rhéostats d'éclairage du tableau.
    for z in (0.355, 0.31):
        cyl(-0.069, YF - 0.016, z, 0.011, 0.016, "gris_clair", n=18, biseau=0.002)
    # (Manette des gaz : animée par le jeu, x = 0,014.)  Mixture : rouge cannelée.
    nommer(cyl(0.108, YF - 0.035, 0.335, 0.004, 0.06, "chrome", n=8), "cmd_mixture_tige")
    nommer(cyl(0.108, YF - 0.065, 0.335, 0.028, 0.026, "rouge", n=20, biseau=0.004), "cmd_mixture")
    # Air de statique de secours (petit bouton noir).
    cyl(0.062, YF - 0.012, 0.284, 0.007, 0.014, "noir", n=12)
    # Volets : fente + index 0 / 10 / 20 / 30° (le levier est animé par le jeu).
    boite(0.265, YF - 0.006, 0.318, 0.018, 0.01, 0.10, "noir")
    for k in range(4):
        boite(0.243, YF - 0.008, 0.36 - k * 0.03, 0.012, 0.004, 0.003, "blanc")
    # Air cabine (deux tirettes).
    for z in (0.348, 0.30):
        cyl(0.377, YF - 0.025, z, 0.016, 0.03, "gris_clair", n=18, biseau=0.003)

    # ---- Piédestal central : trim de profondeur, coupe-carburant, micro ;
    # sélecteur carburant au plancher. ----
    boite(-0.005, YF - 0.06, 0.165, 0.20, 0.12, 0.21, "bande", biseau=0.008)
    cyl(-0.066, YF - 0.115, 0.185, 0.055, 0.016, "noir", axe="X", n=32)
    boite(-0.085, YF - 0.122, 0.185, 0.006, 0.004, 0.09, "blanc")  # index de trim
    nommer(cyl(0.07, YF - 0.13, 0.13, 0.013, 0.02, "rouge", n=16, biseau=0.002), "cmd_coupe")  # coupe-carburant
    boite(0.06, YF - 0.13, 0.215, 0.022, 0.016, 0.055, "noir", biseau=0.004)  # micro
    boite(-0.01, YF - 0.29, 0.074, 0.18, 0.14, 0.006, "bande")
    nommer(boite(-0.01, YF - 0.29, 0.088, 0.11, 0.02, 0.014, "blanc", biseau=0.004), "cmd_selecteur")  # sélecteur (BOTH)
    cyl(-0.01, YF - 0.29, 0.081, 0.012, 0.012, "chrome", axe="Z", n=12)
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
