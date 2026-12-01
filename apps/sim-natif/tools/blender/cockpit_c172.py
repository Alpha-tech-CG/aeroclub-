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
    # Habitacle (cabine.glb) : noms lus par `materiaux.rs` pour les textures.
    "cuir_siege": ((0.62, 0.55, 0.45), 0.55, 0.0),
    "couture": ((0.40, 0.35, 0.28), 0.7, 0.0),
    "garnissage": ((0.40, 0.39, 0.37), 0.7, 0.0),
    "garnissage_clair": ((0.58, 0.56, 0.52), 0.75, 0.0),
    "plafond": ((0.66, 0.64, 0.60), 0.95, 0.0),
    "moquette": ((0.06, 0.06, 0.065), 1.0, 0.0),
    "caoutchouc": ((0.025, 0.025, 0.028), 0.9, 0.0),
    "caoutchouc_pedale": ((0.09, 0.09, 0.095), 0.8, 0.0),
    "sangle": ((0.30, 0.29, 0.27), 0.85, 0.0),
    "lentille_plafonnier": ((0.85, 0.84, 0.78), 0.3, 0.0),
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


def nommer(ob, nom, pivot=None):
    """Nom d'objet lu par le jeu (`commandes.rs`) pour rendre la pièce cliquable.
    L'origine est ramenée au centre de la pièce, ou au `pivot` donné (axe d'un
    levier, charnière) : le jeu la fait pivoter ou coulisser autour d'elle
    (sinon elle tournerait autour du centre de l'avion)."""
    ob.name = nom
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    if pivot is None:
        bpy.ops.object.origin_set(type="ORIGIN_GEOMETRY", center="BOUNDS")
    else:
        bpy.context.scene.cursor.location = pivot
        bpy.ops.object.origin_set(type="ORIGIN_CURSOR")
    return ob


def joindre(obs):
    """Fusionne des pièces (matériaux conservés) en un seul objet animé."""
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.join()
    return obs[0]


def parenter(enfant, parent):
    """L'enfant suit le parent (exporté comme nœud enfant dans le glTF)."""
    mw = enfant.matrix_world.copy()
    enfant.parent = parent
    enfant.matrix_world = mw
    return enfant


def texte(s, x, z, taille=0.007, y=None, nom="blanc", centre=True, rot=None, loc=None):
    """Inscription gravée (police par défaut de Blender) sur la face du tableau,
    lisible depuis le siège ; `rot`/`loc` pour la poser ailleurs (plancher…)."""
    bpy.ops.object.text_add(location=(0, 0, 0))
    ob = bpy.context.object
    ob.data.body = s
    ob.data.size = taille
    ob.data.align_x = "CENTER" if centre else "LEFT"
    ob.data.align_y = "CENTER"
    ob.rotation_euler = rot if rot is not None else (math.pi / 2, 0, 0)
    ob.location = loc if loc is not None else (x, (YF - 0.0022) if y is None else y, z)
    bpy.ops.object.convert(target="MESH")
    ob = bpy.context.object
    return fin(ob, nom)


def bascule(x, z, cmd, etiquette, dessus="blanc"):
    """Interrupteur à bascule du C172S : cadre noir encastré, bascule noire à
    dessus coloré, étiquette au-dessus. Le jeu l'incline (haut enfoncé = ON)."""
    boite(x, YF - 0.003, z, 0.017, 0.006, 0.030, "noir_mat", biseau=0.0015)
    a = boite(x, YF - 0.011, z, 0.012, 0.012, 0.024, "noir", biseau=0.002)
    b = boite(x, YF - 0.0172, z + 0.006, 0.010, 0.0015, 0.009, dessus)
    nommer(joindre([a, b]), cmd, pivot=(x, YF - 0.006, z))
    for k, ligne in enumerate(etiquette.split("\n")):
        texte(ligne, x, z + 0.024 - k * 0.0065, 0.0052)


def tirette(x, z, cmd, etiquette, r=0.011, coul="noir", long=0.03, rainures=False):
    """Commande à tirer (bouton sur tige) : bague fixe au tableau, bouton mobile."""
    cyl(x, YF - 0.004, z, r * 0.9, 0.008, "chrome", n=18)
    tige = cyl(x, YF - long / 2, z, 0.0035, long, "chrome", n=8)
    bouton = cyl(x, YF - long - 0.008, z, r, 0.016, coul, n=20, biseau=0.002)
    parts = [tige, bouton]
    if rainures:
        for k in range(10):
            a = k / 10 * 2 * math.pi
            parts.append(boite(x + math.cos(a) * r, YF - long - 0.008, z + math.sin(a) * r, 0.003, 0.014, 0.003, coul))
    nommer(joindre(parts), cmd, pivot=(x, YF, z))
    if etiquette:
        texte(etiquette, x, z - r - 0.008, 0.0052)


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

    # ---- Tableau inférieur (bande noire, z 0,27 à 0,38), disposition C172S :
    # clé, master ALT/BAT, bascules (pompe, feux, Pitot), avionique BUS 1/2,
    # rhéostats, air statique, gaz, mixture, volets, chauffage / air cabine. ----
    boite(0.0, YF - 0.004, Z0 + 0.055, LARG - 0.02, 0.012, 0.11, "bande")
    # Clé de magnétos : barillet chromé, clé (lame + tête) qui tourne ;
    # crans OFF R L BOTH START gravés autour (angles de `commandes.rs`).
    xk, zk = -0.54, 0.335
    nommer(cyl(xk, YF - 0.012, zk, 0.024, 0.008, "chrome", n=24), "cmd_magnetos_socle")
    cyl(xk, YF - 0.02, zk, 0.012, 0.012, "noir", n=16)
    lame = boite(xk, YF - 0.03, zk, 0.004, 0.02, 0.012, "chrome")
    tete = boite(xk, YF - 0.046, zk + 0.004, 0.005, 0.014, 0.03, "noir", biseau=0.002)
    anneau = cyl(xk, YF - 0.046, zk + 0.024, 0.006, 0.004, "chrome", axe="X", n=12)
    nommer(joindre([lame, tete, anneau]), "cmd_magnetos", pivot=(xk, YF - 0.02, zk))
    for lab, a in (("OFF", 60), ("R", 30), ("L", 0), ("BOTH", -30), ("START", -62)):
        r = 0.036
        texte(lab, xk - math.sin(math.radians(a)) * r, zk + math.cos(math.radians(a)) * r, 0.0048)
    # Master ALT / BAT (rouge, deux moitiés).
    for dx, cmd in ((-0.492, "cmd_alt"), (-0.474, "cmd_bat")):
        nommer(boite(dx, YF - 0.016, 0.322, 0.016, 0.022, 0.05, "rouge", biseau=0.003), cmd, pivot=(dx, YF - 0.006, 0.322))
    texte("MASTER", -0.483, 0.362, 0.0055)
    texte("ALT   BAT", -0.483, 0.353, 0.0045)
    # Disjoncteurs (rangée haute) et leurs repères.
    for k in range(6):
        disjoncteur(-0.445 + k * 0.0285, 0.366)
    # Bascules : pompe carburant, feux, réchauffage Pitot.
    for k, (cmd, lab) in enumerate((("pompe", "FUEL\nPUMP"), ("balise", "BCN"), ("phare", "LAND"), ("roulage", "TAXI"),
                                    ("nav", "NAV"), ("strobe", "STROBE"), ("pitot", "PITOT\nHEAT"))):
        bascule(-0.445 + k * 0.0285, 0.312, "cmd_" + cmd, lab)
    texte("LIGHTS", -0.374, 0.284, 0.0045)
    # Master avionique BUS 1 / BUS 2.
    for dx in (-0.25, -0.236):
        nommer(boite(dx, YF - 0.012, 0.32, 0.012, 0.016, 0.034, "blanc", biseau=0.002), "cmd_avionique", pivot=(-0.243, YF - 0.006, 0.32))
    texte("AVIONICS", -0.243, 0.349, 0.0048)
    texte("BUS1 BUS2", -0.243, 0.296, 0.0040)
    # Alarme alternateur, avertisseur.
    disjoncteur(-0.20, 0.356)
    disjoncteur(-0.17, 0.356)
    # Rhéostats d'éclairage PANEL / RADIO (bouton à repère blanc qui tourne).
    for z, cmd, lab in ((0.352, "cmd_eclairage_tableau", "PANEL"), (0.307, "cmd_eclairage_radio", "RADIO")):
        b = cyl(-0.069, YF - 0.016, z, 0.011, 0.016, "gris_clair", n=18, biseau=0.002)
        rep = boite(-0.069, YF - 0.0245, z + 0.006, 0.0018, 0.002, 0.008, "blanc")
        nommer(joindre([b, rep]), cmd, pivot=(-0.069, YF - 0.016, z))
        texte(lab, -0.069, z - 0.018, 0.0045)
    texte("DIM", -0.040, 0.33, 0.0045)
    # Air statique de secours (petit bouton noir à tirer).
    tirette(-0.115, 0.30, "cmd_air_statique", "", r=0.0075, long=0.012)
    texte("ALT STATIC", -0.115, 0.283, 0.0042)
    texte("AIR", -0.115, 0.277, 0.0042)
    # Manette des gaz : tige chromée, gros bouton noir, écrou de friction cannelé.
    xg, zg = 0.014, 0.335
    for k in range(14):
        a = k / 14 * 2 * math.pi
        boite(xg + math.cos(a) * 0.0125, YF - 0.009, zg + math.sin(a) * 0.0125, 0.003, 0.01, 0.003, "noir")
    cyl(xg, YF - 0.009, zg, 0.012, 0.01, "noir", n=20)
    # Plein gaz : bouton à ~2 cm de l'écrou ; tige cachée dans le tableau au-delà.
    tige = cyl(xg, YF + 0.01, zg, 0.005, 0.08, "chrome", n=10)
    pomme = cyl(xg, YF - 0.045, zg, 0.024, 0.032, "noir", n=24, biseau=0.006)
    nommer(joindre([tige, pomme]), "cmd_gaz", pivot=(xg, YF, zg))
    texte("THROTTLE", xg, zg - 0.034, 0.0052)
    texte("PUSH OPEN", xg, zg - 0.041, 0.0040)
    # Mixture : rouge cannelée, tige à verrou (bouton central).
    tige = cyl(0.108, YF + 0.01, 0.335, 0.004, 0.075, "chrome", n=8)
    pomme = cyl(0.108, YF - 0.038, 0.335, 0.022, 0.026, "rouge", n=20, biseau=0.004)
    verrou = cyl(0.108, YF - 0.052, 0.335, 0.006, 0.004, "noir", n=12)
    rain = [boite(0.108 + math.cos(k / 12 * 6.283) * 0.022, YF - 0.038, 0.335 + math.sin(k / 12 * 6.283) * 0.022,
                  0.004, 0.022, 0.004, "rouge") for k in range(12)]
    nommer(joindre([pomme, tige, verrou] + rain), "cmd_mixture", pivot=(0.108, YF, 0.335))
    cyl(0.108, YF - 0.006, 0.335, 0.012, 0.01, "chrome", n=16)
    texte("MIXTURE", 0.108, 0.302, 0.0052)
    texte("RICH - IDLE CUTOFF", 0.108, 0.295, 0.0036)
    # Volets : fente, crans 0/10/20/30° gravés, levier à poignée profilée blanche
    # (le jeu le descend d'un cran à l'autre) et aiguille de position réelle.
    boite(0.265, YF - 0.004, 0.318, 0.012, 0.01, 0.115, "noir")
    for k, lab in enumerate(("0°", "10°", "20°", "30°")):
        z = 0.36 - k * 0.03
        boite(0.283, YF - 0.005, z, 0.01, 0.004, 0.0025, "blanc")
        texte(lab, 0.302, z, 0.0055)
    texte("FLAPS", 0.265, 0.387, 0.0060)
    tige = boite(0.265, YF - 0.02, 0.36, 0.006, 0.04, 0.006, "chrome")
    poignee = boite(0.265, YF - 0.045, 0.36, 0.05, 0.022, 0.016, "blanc", biseau=0.006)
    bord = boite(0.265, YF - 0.057, 0.354, 0.046, 0.006, 0.006, "blanc", biseau=0.002)
    nommer(joindre([tige, poignee, bord]), "cmd_volets", pivot=(0.265, YF, 0.36))
    nommer(boite(0.249, YF - 0.007, 0.36, 0.006, 0.004, 0.004, "rouge"), "anim_volets_aiguille", pivot=(0.249, YF - 0.007, 0.36))
    # Chauffage et air cabine (tirettes à crans).
    tirette(0.377, 0.348, "cmd_chauffage", "CABIN HT", r=0.016, coul="gris_clair", long=0.025)
    tirette(0.377, 0.296, "cmd_air_cabine", "CABIN AIR", r=0.016, coul="gris_clair", long=0.025)
    # Frein de parking : poignée en T sous le tableau, à gauche du manche.
    xp, zp = -0.40, 0.245
    boite(xp, YF - 0.004, zp, 0.04, 0.012, 0.02, "noir", biseau=0.003)
    tige = cyl(xp, YF - 0.03, zp, 0.004, 0.05, "chrome", n=8)
    t = boite(xp, YF - 0.06, zp, 0.07, 0.014, 0.014, "noir", biseau=0.005)
    nommer(joindre([tige, t]), "cmd_frein_parking", pivot=(xp, YF, zp))
    texte("PARKING BRAKE", xp, zp + 0.020, 0.0045, y=YF - 0.011)

    # ---- Piédestal central : trim de profondeur, coupe-carburant, micro ;
    # sélecteur carburant au plancher. ----
    boite(-0.005, YF - 0.06, (0.27 + SOL) / 2, 0.20, 0.12, 0.27 - SOL, "bande", biseau=0.008)
    # Roue de trim (crans en relief pour la voir tourner) et index qui coulisse.
    xt, yt, zt = -0.066, YF - 0.115, 0.185
    roue = cyl(xt, yt, zt, 0.055, 0.016, "noir", axe="X", n=32)
    crans = [boite(xt, yt + math.cos(k / 18 * 6.283) * 0.056, zt + math.sin(k / 18 * 6.283) * 0.056, 0.014, 0.005, 0.005, "noir_mat")
             for k in range(18)]
    marque = boite(xt - 0.0085, yt - 0.0, zt + 0.045, 0.002, 0.004, 0.016, "blanc")
    nommer(joindre([roue] + crans + [marque]), "cmd_trim", pivot=(xt, yt, zt))
    boite(-0.1, YF - 0.122, 0.185, 0.012, 0.004, 0.09, "noir_mat")
    boite(-0.1, YF - 0.1245, 0.185, 0.003, 0.002, 0.08, "noir")
    boite(-0.1, YF - 0.125, 0.185, 0.012, 0.002, 0.0035, "blanc")  # repère TAKE OFF
    nommer(boite(-0.1, YF - 0.128, 0.185, 0.008, 0.004, 0.004, "blanc"), "anim_trim_index", pivot=(-0.1, YF - 0.128, 0.185))
    for lab, z in (("NOSE DN", 0.236), ("TAKE OFF", 0.185), ("NOSE UP", 0.134)):
        texte(lab, -0.135, z, 0.0045, y=YF - 0.1225, centre=True)
    texte("TRIM", -0.066, 0.25, 0.0055, y=YF - 0.1205)
    # Robinet coupe-carburant (rouge, tirer = fermé).
    cyl(0.07, YF - 0.121, 0.13, 0.016, 0.004, "chrome", n=16)
    tige = cyl(0.07, YF - 0.125, 0.13, 0.003, 0.012, "chrome", n=8)
    pomme = cyl(0.07, YF - 0.135, 0.13, 0.013, 0.02, "rouge", n=16, biseau=0.002)
    nommer(joindre([pomme, tige]), "cmd_coupe", pivot=(0.07, YF - 0.12, 0.13))
    texte("FUEL", 0.07, 0.158, 0.0045, y=YF - 0.1205)
    texte("SHUTOFF", 0.07, 0.151, 0.0045, y=YF - 0.1205)
    texte("PULL OFF", 0.07, 0.108, 0.0040, y=YF - 0.1205)
    boite(0.06, YF - 0.13, 0.215, 0.022, 0.016, 0.055, "noir", biseau=0.004)  # micro
    # Sélecteur carburant au plancher : plaque LEFT / BOTH / RIGHT, poignée en flèche.
    xs, ys = -0.01, YF - 0.29
    cyl(xs, ys, SOL + 0.004, 0.085, 0.006, "bande", axe="Z", n=40)
    for lab, (dx, dy) in (("LEFT", (-0.06, 0.0)), ("BOTH", (0.0, 0.06)), ("RIGHT", (0.06, 0.0)), ("OFF", (0.0, -0.066))):
        texte(lab, 0, 0, 0.0085, rot=(0, 0, 0), loc=(xs + dx, ys + dy, SOL + 0.0075))
    texte("FUEL SELECTOR", 0, 0, 0.0065, rot=(0, 0, 0), loc=(xs, ys - 0.095, SOL + 0.0075))
    cyl(xs, ys, SOL + 0.011, 0.016, 0.012, "chrome", axe="Z", n=16)
    corps = boite(xs, ys + 0.01, SOL + 0.022, 0.024, 0.10, 0.02, "blanc", biseau=0.006)
    pointe = boite(xs, ys + 0.062, SOL + 0.022, 0.012, 0.012, 0.016, "blanc", biseau=0.004)
    pointe.rotation_euler = (0, 0, math.pi / 4)
    fleche = boite(xs, ys + 0.03, SOL + 0.0325, 0.006, 0.05, 0.002, "rouge")
    nommer(joindre([corps, pointe, fleche]), "cmd_selecteur", pivot=(xs, ys, SOL + 0.02))
    # Compas magnétique sur l'auvent.
    boite(0.0, YF + 0.0, Z1 + 0.10, 0.07, 0.06, 0.07, "noir", biseau=0.01)
    boite(0.0, YF - 0.032, Z1 + 0.10, 0.05, 0.004, 0.025, "blanc")
    # Verrou de commandes : goupille chromée dans la colonne du manche gauche,
    # drapeau rouge qui pend devant la clé et le master (on ne peut pas mettre en
    # route sans le voir). Le jeu le masque quand il est retiré.
    xv, zv = -0.28, 0.459
    goupille = cyl(xv, YF - 0.06, zv + 0.024, 0.0035, 0.10, "chrome", n=8)
    tete = cyl(xv, YF - 0.112, zv + 0.024, 0.009, 0.008, "chrome", n=12)
    patte = segment((xv, YF - 0.11, zv + 0.02), (-0.43, YF - 0.115, 0.345), 0.012, 0.002, "chrome")
    drapeau = boite(-0.46, YF - 0.115, 0.31, 0.15, 0.002, 0.075, "rouge", biseau=0.004)
    nommer(joindre([goupille, tete, patte, drapeau]), "cmd_blocage", pivot=(xv, YF - 0.06, zv + 0.024))
    texte("REMOVE", -0.46, 0.322, 0.016, y=YF - 0.1165)
    o1 = bpy.context.object
    texte("BEFORE FLIGHT", -0.46, 0.293, 0.0125, y=YF - 0.1165)
    o2 = bpy.context.object
    for o in (o1, o2):
        o.name = "cmd_blocage_texte"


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


# ---------------------------------------------------------------------------
# Habitacle (cabine.glb) : plancher, parois et portes, plafond, sièges,
# banquette arrière, palonniers, ceintures, pare-soleil. Cotes d'un C172 :
# cabine d'environ 1,0 m de large aux épaules, plancher à z = 0,07 (repère
# du jeu), plafond à 1,40. Fenêtres de porte et arrière laissées ouvertes
# (le jeu voit l'aile et le paysage au travers).
# ---------------------------------------------------------------------------
# Repère du tableau ; le jeu le recale dans le fuselage du modèle extérieur
# (habitacle.glb, tools/blender/c172/) : décalage et échelle 0,88 (cockpit.rs).
# Les parois, le plafond et la cloison arrière sont ceux de habitacle.glb ;
# ici : plancher, sièges, palonniers, garnitures de portes, ceintures.
SOL = -0.13         # dessus du plancher
PLAF = 1.36         # dessous du plafond (garnissage de habitacle.glb)
PAROI = 0.585       # face intérieure des portes (|x|)
AR = -1.38          # cloison de la soute
SEUIL = 0.70        # bas des vitres de porte
HAUT_FEN = 1.08     # haut des vitres de porte
PORTE = (0.03, 0.96)  # chants arrière et avant des portes (y)
Y_TABLIER = 1.58    # cloison sous le tableau (pieds du pilote devant)


def incliner(ob, rx=0.0, ry=0.0, rz=0.0):
    """Incline une pièce autour de SON centre (l'origine des primitives peut
    rester à celle de l'avion : la rotation la déplacerait de plusieurs dm)."""
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.origin_set(type="ORIGIN_GEOMETRY", center="BOUNDS")
    ob.rotation_euler = (rx, ry, rz)
    return ob


def segment(a, b, larg, ep, nom):
    """Bande plate (sangle, tube carré) de `a` à `b`."""
    from mathutils import Vector
    a, b = Vector(a), Vector(b)
    d = b - a
    ob = boite(0, 0, 0, larg, d.length, ep, nom)
    ob.location = (a + b) / 2
    ob.rotation_mode = "QUATERNION"
    ob.rotation_quaternion = Vector((0, 1, 0)).rotation_difference(d.normalized())
    return ob


def tube(a, b, r, nom, n=12):
    from mathutils import Vector
    a, b = Vector(a), Vector(b)
    d = b - a
    ob = cyl(0, 0, 0, r, d.length, nom, axe="Z", n=n)
    ob.location = (a + b) / 2
    ob.rotation_mode = "QUATERNION"
    ob.rotation_quaternion = Vector((0, 0, 1)).rotation_difference(d.normalized())
    return ob


def paroi(s):
    """Garniture de porte (s = −1 gauche, +1 droite) : panneau moulé, accoudoir,
    poignée, verrou, vide-poche, aérateur de pied. Les parois elles-mêmes sont
    la coque de habitacle.glb."""
    xi = s * PAROI
    y0, y1 = PORTE
    yc, ly = (y0 + y1) / 2, y1 - y0
    for y in (y0 + 0.01, y1 - 0.01):  # chants avant et arrière de la porte
        boite(xi, y, (SOL + 0.08 + SEUIL) / 2, 0.006, 0.006, SEUIL - SOL - 0.08, "noir")
    boite(xi, yc, SOL + 0.08, 0.006, ly - 0.02, 0.006, "noir")
    # Panneau moulé, un peu en relief, avec un insert plus clair.
    boite(s * (PAROI - 0.012), yc, (SOL + 0.10 + SEUIL - 0.02) / 2, 0.02, ly - 0.10, SEUIL - SOL - 0.14, "garnissage", biseau=0.012)
    boite(s * (PAROI - 0.024), yc + 0.03, SOL + 0.42, 0.006, ly * 0.62, 0.16, "garnissage_clair", biseau=0.004)
    # Accoudoir.
    boite(s * (PAROI - 0.05), yc - 0.05, SOL + 0.55, 0.07, 0.46, 0.045, "garnissage_clair", biseau=0.015)
    boite(s * (PAROI - 0.03), yc - 0.05, SOL + 0.515, 0.03, 0.40, 0.03, "garnissage", biseau=0.008)
    # Poignée de porte (levier chromé) et verrou, vers l'avant de la porte.
    cyl(s * (PAROI - 0.012), y1 - 0.12, SOL + 0.60, 0.018, 0.012, "noir", axe="X", n=16)
    poignee = boite(s * (PAROI - 0.025), y1 - 0.17, SOL + 0.60, 0.016, 0.11, 0.016, "chrome", biseau=0.005)
    nommer(poignee, "cmd_porte_" + ("g" if s < 0 else "d"), pivot=(s * (PAROI - 0.025), y1 - 0.12, SOL + 0.60))
    cyl(s * (PAROI - 0.012), y1 - 0.30, SEUIL - 0.04, 0.01, 0.012, "chrome", axe="X", n=12)
    # Vide-poche (soufflet de toile) en bas de porte.
    boite(s * (PAROI - 0.03), yc, SOL + 0.20, 0.035, 0.44, 0.13, "sangle", biseau=0.01)
    boite(s * (PAROI - 0.05), yc, SOL + 0.265, 0.008, 0.44, 0.01, "noir")
    # Aérateur de pied (bouche ronde) à l'avant.
    cyl(s * (PAROI - 0.01), Y_TABLIER - 0.12, SOL + 0.40, 0.03, 0.02, "noir", axe="X", n=20)


def siege(x0, y0, larg, couture=True):
    """Siège baquet : coussin, dossier incliné à joues, appui-tête ; y0 = bord
    arrière du coussin."""
    import math as m
    z0 = SOL
    # Rails et coque.
    for dx in (-0.17, 0.17):
        boite(x0 + dx * larg / 0.48, y0 + 0.30, z0 + 0.012, 0.025, 0.62, 0.02, "chrome")
    boite(x0, y0 + 0.24, z0 + 0.12, larg - 0.06, 0.40, 0.14, "noir_mat", biseau=0.02)
    # Coussin (rembourré, nez un peu relevé) et ses joues.
    incliner(boite(x0, y0 + 0.25, z0 + 0.25, larg, 0.50, 0.11, "cuir_siege", biseau=0.04), rx=0.06)
    for dx in (-1, 1):
        incliner(boite(x0 + dx * (larg / 2 - 0.045), y0 + 0.25, z0 + 0.29, 0.09, 0.48, 0.05, "cuir_siege", biseau=0.022), rx=0.06)
    if couture:
        for dy in (0.10, 0.25, 0.40):
            boite(x0, y0 + dy, z0 + 0.308 + 0.06 * (dy - 0.25), larg - 0.20, 0.006, 0.004, "couture")
    # Dossier incliné de 13° vers l'arrière, autour du bas du coussin.
    a = 0.23
    def sur_dossier(h, avance=0.0):
        return (y0 - 0.02 - h * m.sin(a) + avance * m.cos(a), z0 + 0.30 + h * m.cos(a) + avance * m.sin(a))
    y, z = sur_dossier(0.30)
    incliner(boite(x0, y, z, larg - 0.02, 0.11, 0.62, "cuir_siege", biseau=0.04), rx=a)
    for dx in (-1, 1):
        y, z = sur_dossier(0.28, 0.05)
        incliner(boite(x0 + dx * (larg / 2 - 0.05), y, z, 0.10, 0.08, 0.52, "cuir_siege", biseau=0.03), rx=a)
    if couture:
        for h in (0.18, 0.34, 0.50):
            y, z = sur_dossier(h, 0.058)
            incliner(boite(x0, y, z, larg - 0.22, 0.004, 0.006, "couture"), rx=a)
    # Appui-tête sur deux tiges.
    y, z = sur_dossier(0.70, 0.01)
    incliner(boite(x0, y, z, 0.27, 0.09, 0.17, "cuir_siege", biseau=0.035), rx=a)
    for dx in (-0.07, 0.07):
        y1, z1 = sur_dossier(0.58)
        y2, z2 = sur_dossier(0.64)
        tube((x0 + dx, y1, z1), (x0 + dx, y2, z2), 0.006, "chrome", n=8)
    return sur_dossier


def palonniers(x0):
    """Deux pédales (plaque caoutchouc striée) sur leurs bras, barre de pivot.
    Chaque bras (`anim_pal_<place>_<côté>`) pivote au pied de la barre : le jeu
    l'avance ou le recule avec la direction ; le haut de pédale (frein,
    `anim_frein_…`, enfant du bras) bascule vers l'avant quand on freine."""
    yp, zp = Y_TABLIER - 0.17, SOL + 0.16
    yb = Y_TABLIER - 0.04
    place = "g" if x0 < 0 else "d"
    tube((x0 - 0.17, yb, SOL + 0.05), (x0 + 0.17, yb, SOL + 0.05), 0.012, "chrome")
    for dx, cote in ((-0.085, "g"), (0.085, "d")):
        x = x0 + dx
        bras = tube((x, yb, SOL + 0.05), (x, yp + 0.03, zp - 0.02), 0.01, "chrome")
        nommer(bras, f"anim_pal_{place}_{cote}", pivot=(x, yb, SOL + 0.05))
        parts = [incliner(boite(x, yp, zp, 0.075, 0.018, 0.15, "caoutchouc_pedale", biseau=0.006), rx=-0.45)]
        for k in range(5):
            dz = -0.055 + k * 0.027
            parts.append(incliner(boite(x, yp - 0.011 - dz * 0.435, zp + dz * 0.9, 0.065, 0.006, 0.006, "caoutchouc"), rx=-0.45))
        # Haut de pédale (frein) plus large.
        parts.append(incliner(boite(x, yp + 0.035, zp + 0.075, 0.085, 0.02, 0.035, "chrome", biseau=0.006), rx=-0.45))
        plaque = nommer(joindre(parts), f"anim_frein_{place}_{cote}", pivot=(x, yp + 0.03, zp - 0.06))
        parenter(plaque, bras)


def cabine():
    # ---- Plancher : moquette, tapis caoutchouc sous les pédales, cloisons. ----
    boite(0.0, (Y_TABLIER + AR) / 2, SOL - 0.02, 2 * PAROI + 0.02, Y_TABLIER - AR, 0.04, "moquette")
    for x0 in (-0.28, 0.28):
        boite(x0, Y_TABLIER - 0.28, SOL + 0.004, 0.40, 0.40, 0.008, "caoutchouc", biseau=0.003)
        for k in range(8):
            boite(x0, Y_TABLIER - 0.46 + k * 0.045, SOL + 0.010, 0.38, 0.012, 0.004, "caoutchouc")
    # Tablier sous le tableau (cloison pare-feu habillée), jusqu'au plancher.
    boite(0.0, Y_TABLIER, (SOL + 0.30) / 2, 2 * PAROI, 0.03, 0.30 - SOL, "noir_mat")
    # Tunnel central (commandes) entre les sièges avant.
    boite(0.0, 0.62, SOL + 0.05, 0.16, 0.95, 0.10, "moquette", biseau=0.02)

    for s in (-1, 1):
        paroi(s)

    # ---- Sièges avant (pilote à gauche) et banquette arrière. ----
    for x0 in (-0.28, 0.28):
        sur_dossier = siege(x0, 0.40, 0.48)
    banquette = (-0.42, 0.95)
    for dx in (-0.235, 0.235):
        siege(dx, banquette[0], 0.46)
    # Ceintures : sangle trois points du montant B à la boucle, côté porte.
    for x0, s in ((-0.28, -1), (0.28, 1)):
        haut = (s * (PAROI - 0.02), PORTE[0] + 0.02, HAUT_FEN + 0.05)
        hanche_porte = (x0 + s * 0.22, 0.50, SOL + 0.33)
        boucle = (x0 - s * 0.22, 0.52, SOL + 0.33)
        epaule = (x0 + s * 0.10, 0.36, 0.98)
        c = "g" if s < 0 else "d"
        # Bouclée : sangles en travers du siège ; débouclée : pendante le long du montant.
        segment(haut, epaule, 0.048, 0.004, "sangle").name = f"anim_sangle_{c}"
        segment(epaule, boucle, 0.048, 0.004, "sangle").name = f"anim_sangle_{c}"
        segment(hanche_porte, boucle, 0.048, 0.004, "sangle").name = f"anim_sangle_{c}"
        bas = (s * (PAROI - 0.03), PORTE[0] + 0.04, SOL + 0.30)
        segment(haut, bas, 0.048, 0.004, "sangle").name = f"anim_pendante_{c}"
        b1 = boite(*boucle, 0.03, 0.05, 0.06, "noir", biseau=0.006)
        b2 = boite(boucle[0], boucle[1] - 0.005, boucle[2] + 0.005, 0.022, 0.03, 0.012, "chrome")
        nommer(joindre([b1, b2]), f"cmd_ceinture_{c}")
        boite(haut[0], haut[1], haut[2], 0.025, 0.05, 0.07, "noir", biseau=0.008)

    # Extincteur à main dans son support, au plancher entre les sièges.
    cyl(-0.12, 0.98, SOL + 0.06, 0.035, 0.24, "rouge", axe="Y", n=20, biseau=0.01)
    cyl(-0.12, 1.11, SOL + 0.06, 0.02, 0.03, "noir", axe="Y", n=14)
    boite(-0.12, 1.135, SOL + 0.075, 0.012, 0.04, 0.008, "chrome")
    for dy in (0.92, 1.04):
        boite(-0.12, dy, SOL + 0.06, 0.08, 0.012, 0.078, "noir")

    # ---- Palonniers. ----
    for x0 in (-0.28, 0.28):
        palonniers(x0)

    # ---- Plafond (garnissage de habitacle.glb) : console, aérateurs, pare-soleil. ----
    boite(0.0, 0.55, PLAF - 0.01, 0.20, 0.70, 0.03, "garnissage_clair", biseau=0.01)
    for dy in (0.80, 0.30):
        cyl(0.0, dy, PLAF - 0.03, 0.035, 0.02, "garnissage", axe="Z", n=24)   # haut-parleur / plafonnier
    cyl(0.0, 0.80, PLAF - 0.042, 0.022, 0.006, "noir", axe="Z", n=20)
    nommer(cyl(0.0, 0.30, PLAF - 0.042, 0.022, 0.006, "lentille_plafonnier", axe="Z", n=20), "cmd_plafonnier")
    texte("DOME", 0, 0, 0.008, rot=(math.pi, 0, 0), loc=(0.0, 0.36, PLAF - 0.0255), nom="noir")
    for s in (-1, 1):
        # Aérateurs « œil de bœuf » aux coins avant du plafond.
        cyl(s * 0.50, 0.88, PLAF - 0.02, 0.032, 0.03, "garnissage", axe="Z", n=20)
        c = "g" if s < 0 else "d"
        a1 = cyl(s * 0.50, 0.88, PLAF - 0.045, 0.02, 0.03, "chrome", axe="Z", n=16)
        a2 = cyl(s * 0.50, 0.88, PLAF - 0.062, 0.014, 0.006, "noir", axe="Z", n=16)
        nommer(joindre([a1, a2]), f"cmd_aerateur_{c}", pivot=(s * 0.50, 0.88, PLAF - 0.03))
        # Pare-soleil relevés contre le plafond, à charnière avant.
        ps = incliner(boite(s * 0.27, 0.86, PLAF - 0.04, 0.38, 0.17, 0.012, "garnissage_clair", biseau=0.004), rx=0.12)
        nommer(ps, f"cmd_pare_soleil_{c}", pivot=(s * 0.27, 0.95, PLAF - 0.03))
        cyl(s * 0.27, 0.95, PLAF - 0.02, 0.006, 0.36, "chrome", axe="X", n=8)
        # Poignée de maintien au-dessus de la porte.
        boite(s * (PAROI - 0.05), (PORTE[0] + PORTE[1]) / 2, HAUT_FEN + 0.05, 0.025, 0.22, 0.02, "noir", biseau=0.006)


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


def fusionner_statiques():
    """Les pièces fixes (ni `cmd_…` ni `anim_…`) sont fusionnées par matériau :
    quelques dizaines d'objets au lieu de centaines (appels de dessin)."""
    groupes = {}
    for ob in list(bpy.context.scene.objects):
        if ob.type != "MESH" or ob.name.startswith(("cmd_", "anim_")) or ob.parent or ob.children:
            continue
        if len(ob.data.materials) != 1:
            continue
        groupes.setdefault(ob.data.materials[0].name, []).append(ob)
    for nom, obs in groupes.items():
        if len(obs) > 1:
            joindre(obs).name = "fixe_" + nom


def exporter(nom):
    uv_par_face()
    fusionner_statiques()
    bpy.ops.object.select_all(action="SELECT")
    path = os.path.normpath(os.path.join(SORTIE, nom))
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True,
                              export_tangents=True)
    nf = sum(len(o.data.polygons) for o in bpy.context.scene.objects if o.type == "MESH")
    print(f"{nom} : {nf} faces -> {path} ({os.path.getsize(path) // 1024} Ko)")


for nom, f in (("cockpit.glb", cockpit), ("manche.glb", manche), ("cabine.glb", cabine)):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _M.clear()
    f()
    exporter(nom)
