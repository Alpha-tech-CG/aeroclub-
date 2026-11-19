"""Outils communs du Cessna 172 « HD » : repère, plan 3 vues, matériaux, maillages.

Repère (celui de l'avion du jeu exprimé dans Blender) : X droite, Y avant,
Z haut, origine au centre de gravité, roues au sol à Z = −1,5 m. L'export
glTF (Y haut) donne le repère du jeu : nez vers −Z.

Cotes : relevées sur un plan 3 vues du C172 à l'échelle (155 px par mètre ;
contrôle : le diamètre de l'hélice mesuré y fait 1,94 m pour 1,93 m réels),
recoupées avec les cotes publiques du C172S. Le plan sert de mesure, rien
n'en est repris (ni image ni tracé) : toutes les formes sont recalculées ici.
"""
import math

import bmesh
import bpy
from mathutils import Matrix, Vector

# ---------------------------------------------------------------------------
# Plan 3 vues → repère avion
# ---------------------------------------------------------------------------
S_PX = 155.0  # pixels par mètre sur le plan


def Yp(x):
    """Abscisse du plan (px, nez à gauche) → Y avion (m) ; pointe du cône à 2,59 m."""
    return 2.59 - (x - 20.0) / S_PX


def Zp(y):
    """Ordonnée du plan (px, vers le bas) → Z avion (m) ; sol (bas des roues) à −1,5 m."""
    return -1.5 + (525.0 - y) / S_PX


Z_SOL = -1.5
Z_AXE_HELICE = Zp(356)  # axe de l'hélice et du cône


def pchip(xs, ys):
    """Interpolation monotone (Fritsch-Carlson) : pas de dépassement entre deux
    stations, donc pas de bosses sur les profils du fuselage."""
    n = len(xs)
    h = [xs[i + 1] - xs[i] for i in range(n - 1)]
    d = [(ys[i + 1] - ys[i]) / h[i] for i in range(n - 1)]
    m = [0.0] * n
    m[0], m[-1] = d[0], d[-1]
    for i in range(1, n - 1):
        if d[i - 1] * d[i] <= 0:
            m[i] = 0.0
        else:
            w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
            m[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i])

    def f(x):
        if x <= xs[0]:
            return ys[0]
        if x >= xs[-1]:
            return ys[-1]
        lo, hi = 0, n - 1
        while hi - lo > 1:
            mid = (lo + hi) // 2
            if xs[mid] <= x:
                lo = mid
            else:
                hi = mid
        k = lo
        t = (x - xs[k]) / h[k]
        t2, t3 = t * t, t * t * t
        return ((2 * t3 - 3 * t2 + 1) * ys[k] + (t3 - 2 * t2 + t) * h[k] * m[k]
                + (-2 * t3 + 3 * t2) * ys[k + 1] + (t3 - t2) * h[k] * m[k + 1])

    return f


# ---------------------------------------------------------------------------
# Matériaux (noms lus par le jeu ; couleurs linéaires)
# ---------------------------------------------------------------------------
MATERIAUX = {
    # Peinture blanche brillante, vernis (KHR_materials_clearcoat).
    "peinture": ((0.82, 0.83, 0.84), 0.20, 0.0, {"vernis": 1.0}),
    # Têtes de rivets (peinture un peu plus terne : de près, des points).
    "rivet": ((0.56, 0.57, 0.58), 0.42, 0.0, {}),
    # Habitacle (mêmes noms que cockpit_c172.py : textures posées par le jeu).
    "garnissage": ((0.40, 0.39, 0.37), 0.7, 0.0, {}),
    "garnissage_clair": ((0.58, 0.56, 0.52), 0.75, 0.0, {}),
    "plafond": ((0.66, 0.64, 0.60), 0.95, 0.0, {}),
    "moquette": ((0.06, 0.06, 0.065), 1.0, 0.0, {}),
    # Lignes de tôles, joints de portes et de capots.
    "joint": ((0.20, 0.21, 0.22), 0.6, 0.0, {}),
    # Vitres : plexiglas teinté, très lisse (reflète le ciel).
    "vitre": ((0.010, 0.013, 0.018), 0.03, 0.0, {"vernis": 1.0}),
    "joint_vitre": ((0.03, 0.03, 0.034), 0.65, 0.0, {}),
    "chrome": ((0.86, 0.87, 0.89), 0.10, 1.0, {}),
    "acier": ((0.42, 0.43, 0.45), 0.35, 0.9, {}),
    "alu": ((0.72, 0.73, 0.75), 0.32, 1.0, {}),
    "pneu": ((0.016, 0.016, 0.018), 0.85, 0.0, {}),
    "noir": ((0.014, 0.014, 0.017), 0.45, 0.0, {}),
    "noir_mat": ((0.018, 0.018, 0.02), 0.9, 0.0, {}),
    "sombre": ((0.035, 0.035, 0.04), 0.8, 0.0, {}),
    "helice": ((0.022, 0.022, 0.025), 0.45, 0.3, {}),
    "bout_helice": ((0.78, 0.78, 0.78), 0.35, 0.0, {}),
    "lettres": ((0.010, 0.016, 0.040), 0.22, 0.0, {"vernis": 1.0}),
    "feu_rouge": ((0.55, 0.02, 0.02), 0.2, 0.0, {"emission": (1.0, 0.04, 0.03)}),
    "feu_vert": ((0.02, 0.45, 0.10), 0.2, 0.0, {"emission": (0.08, 1.0, 0.25)}),
    "feu_blanc": ((0.9, 0.9, 0.9), 0.2, 0.0, {"emission": (1.0, 1.0, 0.95)}),
    "lentille": ((0.85, 0.88, 0.92), 0.02, 0.0, {"alpha": 0.22}),
    "flou_lent": ((0.03, 0.03, 0.035), 0.6, 0.0, {"alpha": 0.40, "double": True}),
    "flou_rapide": ((0.03, 0.03, 0.035), 0.6, 0.0, {"alpha": 0.14, "double": True}),
    "flou_bout": ((0.85, 0.85, 0.85), 0.6, 0.0, {"alpha": 0.18, "double": True}),
}
_M = {}


def _entree(bsdf, nom, val):
    if nom in bsdf.inputs:
        try:
            bsdf.inputs[nom].default_value = val
        except (TypeError, ValueError):
            pass


def mat(nom):
    if nom in _M:
        return _M[nom]
    (r, g, b), rugosite, metal, opt = MATERIAUX[nom]
    m = bpy.data.materials.new(nom)
    if m.node_tree is None:
        m.use_nodes = True
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    _entree(bsdf, "Base Color", (r, g, b, 1.0))
    _entree(bsdf, "Roughness", rugosite)
    _entree(bsdf, "Metallic", metal)
    if "vernis" in opt:
        _entree(bsdf, "Coat Weight", opt["vernis"])
        _entree(bsdf, "Coat Roughness", 0.03)
    if "emission" in opt:
        _entree(bsdf, "Emission Color", (*opt["emission"], 1.0))
        _entree(bsdf, "Emission Strength", 1.0)
    if "alpha" in opt:
        _entree(bsdf, "Alpha", opt["alpha"])
        for attr, val in (("surface_render_method", "BLENDED"), ("blend_method", "BLEND")):
            if hasattr(m, attr):
                try:
                    setattr(m, attr, val)
                except TypeError:
                    pass
    # Faces arrière non dessinées (glTF doubleSided = false) : depuis la
    # cabine, la peau du fuselage et les vitres laissent voir dehors.
    m.use_backface_culling = not opt.get("double", False)
    _M[nom] = m
    return m


def reinitialiser():
    _M.clear()


# ---------------------------------------------------------------------------
# Maillages
# ---------------------------------------------------------------------------
AXES = {"X": Vector((1, 0, 0)), "Y": Vector((0, 1, 0)), "Z": Vector((0, 0, 1))}


def objet(nom, bm, mats=("peinture",), lisse=True, angle=40.0, recalc=True, pivot=None, axe=None, axe_local="X"):
    """Crée l'objet `nom` depuis un bmesh en coordonnées avion.

    `pivot` : origine de l'objet (charnière, moyeu). `axe` : direction de la
    charnière ; l'objet est tourné pour que son axe local `axe_local` la suive
    (le jeu fait pivoter la pièce autour de cet axe local)."""
    if recalc:
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(nom + "_maillage")
    bm.to_mesh(me)
    bm.free()
    for n in mats:
        me.materials.append(mat(n))
    for p in me.polygons:
        p.use_smooth = lisse
    if lisse and hasattr(me, "set_sharp_from_angle"):
        me.set_sharp_from_angle(angle=math.radians(angle))
    ob = bpy.data.objects.new(nom, me)
    bpy.context.scene.collection.objects.link(ob)
    if pivot is not None:
        rot = Matrix.Identity(4)
        if axe is not None:
            rot = AXES[axe_local].rotation_difference(Vector(axe).normalized()).to_matrix().to_4x4()
        m = Matrix.Translation(Vector(pivot)) @ rot
        me.transform(m.inverted())
        ob.matrix_world = m
    return ob


def grille(bm, rangs, fermer_u=False, fermer_v=False):
    """Faces entre des rangées de sommets (liste de listes de BMVert)."""
    faces = []
    nv = len(rangs)
    for k in range(nv - 1 + (1 if fermer_v else 0)):
        a, b = rangs[k], rangs[(k + 1) % nv]
        n = len(a)
        for i in range(n - 1 + (1 if fermer_u else 0)):
            j = (i + 1) % n
            faces.append(bm.faces.new((a[i], a[j], b[j], b[i])))
    return faces


def loft(bm, sections, fermer=True, boucher=True):
    """Relie des sections (listes de points de même longueur, en boucle)."""
    rangs = [[bm.verts.new(Vector(p)) for p in s] for s in sections]
    faces = grille(bm, rangs, fermer_u=fermer)
    if boucher:
        for r in (rangs[0], rangs[-1]):
            if len({tuple(round(c, 5) for c in v.co) for v in r}) > 2:
                faces.append(bm.faces.new(r))
    return faces, rangs


def orienter(bm, dehors):
    """Retourne les faces dont la normale ne suit pas `dehors(centre)`."""
    bm.normal_update()
    a_retourner = [f for f in bm.faces if f.normal.dot(dehors(f.calc_center_median())) < 0]
    if a_retourner:
        bmesh.ops.reverse_faces(bm, faces=a_retourner)


def revolution(bm, profil, centre, axe, n=32, a0=0.0, a1=2 * math.pi):
    """Surface de révolution : `profil` = [(rayon, abscisse le long de l'axe)]."""
    axe = Vector(axe).normalized()
    ref = Vector((0, 0, 1)) if abs(axe.z) < 0.9 else Vector((1, 0, 0))
    u = axe.cross(ref).normalized()
    v = axe.cross(u)
    complet = abs(a1 - a0 - 2 * math.pi) < 1e-6
    na = n if complet else n + 1
    rangs = []
    for r, t in profil:
        rang = []
        for i in range(na):
            a = a0 + (a1 - a0) * i / n
            p = Vector(centre) + axe * t + (u * math.cos(a) + v * math.sin(a)) * r
            rang.append(bm.verts.new(p))
        rangs.append(rang)
    return grille(bm, rangs, fermer_u=complet)


def barre(a, b, rayons, nom, mats, n=16, lisse=True):
    """Tube de `a` à `b`, rayon variable [(t, r)] (t ∈ [0, 1])."""
    a, b = Vector(a), Vector(b)
    bm = bmesh.new()
    long = (b - a).length
    # Bouts fermés : on part et on finit sur l'axe.
    profil = [(0.0, 0.0)] + [(r, t * long) for t, r in rayons] + [(0.0, long)]
    revolution(bm, profil, a, b - a, n=n)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    return objet(nom, bm, mats=mats, lisse=lisse, angle=60.0)


def rivet(bm, p, n, r=0.0028, k=6):
    """Tête de rivet : petit disque posé en p, face vers n."""
    n = Vector(n).normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 0.1:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize()
    v = n.cross(u)
    c = bm.verts.new(p)
    ring = [bm.verts.new(p + (u * math.cos(2 * math.pi * i / k) + v * math.sin(2 * math.pi * i / k)) * r) for i in range(k)]
    for i in range(k):
        bm.faces.new((c, ring[i], ring[(i + 1) % k]))


def ellipsoide(c, r, nom, materiau, nu=24, nv=12):
    bm = bmesh.new()
    rangs = []
    for j in range(1, nv):
        t = math.pi * j / nv
        rangs.append([bm.verts.new((c[0] + r[0] * math.sin(t) * math.cos(2 * math.pi * i / nu),
                                    c[1] + r[1] * math.sin(t) * math.sin(2 * math.pi * i / nu),
                                    c[2] + r[2] * math.cos(t))) for i in range(nu)])
    grille(bm, rangs, fermer_u=True)
    haut = bm.verts.new((c[0], c[1], c[2] + r[2]))
    bas = bm.verts.new((c[0], c[1], c[2] - r[2]))
    for i in range(nu):
        j = (i + 1) % nu
        bm.faces.new((haut, rangs[0][i], rangs[0][j]))
        bm.faces.new((bas, rangs[-1][j], rangs[-1][i]))
    return objet(nom, bm, mats=(materiau,))


# ---------------------------------------------------------------------------
# Profils d'aile (NACA 4 chiffres)
# ---------------------------------------------------------------------------
def naca(x, t, m=0.0, p=0.4):
    """(ligne moyenne, demi-épaisseur) à l'abscisse x ∈ [0, 1]."""
    yt = 5 * t * (0.2969 * math.sqrt(max(x, 0.0)) - 0.1260 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1015 * x**4)
    if m == 0.0:
        yc = 0.0
    elif x < p:
        yc = m / p**2 * (2 * p * x - x * x)
    else:
        yc = m / (1 - p) ** 2 * ((1 - 2 * p) + 2 * p * x - x * x)
    return yc, max(yt, 0.0008)


def boucle_profil(f0, f1, t, m=0.0, p=0.4, n=22, nez=False):
    """Boucle (x, z) d'un profil entre les cordes f0 et f1 : extrados de f1 vers
    f0, nez (bord d'attaque naturel si f0 = 0, arrondi si `nez`), intrados de
    f0 vers f1. Le dernier segment (intrados f1 → extrados f1) ferme la boucle :
    longeron (f1 < 1) ou bord de fuite."""
    xs = [f0 + (f1 - f0) * (1 - math.cos(math.pi * k / n)) / 2 for k in range(n + 1)]
    pts = []
    for x in reversed(xs):
        yc, yt = naca(x, t, m, p)
        pts.append((x, yc + yt))
    if nez and f0 > 0:
        yc, yt = naca(f0, t, m, p)
        r = yt
        for k in range(1, 6):
            a = math.pi / 2 + math.pi * k / 6
            pts.append((f0 + r * 0.9 * math.cos(a) + r * 0.0, yc + r * math.sin(a)))
    start = 1 if f0 == 0 else 0
    for x in xs[start:]:
        yc, yt = naca(x, t, m, p)
        pts.append((x, yc - yt))
    return pts
