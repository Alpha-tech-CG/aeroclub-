"""Blender : avions de ligne garés et véhicules de l'aire de trafic → assets/aire/aire.glb.

    blender -b --factory-startup --python tools/blender/aire_trafic.py

Modèles ORIGINAUX, sans marque, logo ni nom déposé : formes et proportions
de la catégorie (relevées à l'œil sur des photos publiques, rien n'est copié
ni tracé), livrées fictives.

- `moyen_courrier` : biréacteur moyen-courrier de 38 m (catégorie 150-180
  places) : nez, poste à 6 vitres, hublots, portes, carénage voilure-fuselage,
  ailes en flèche à ailettes, becs et volets, réacteurs à double flux,
  train complet, APU, empennage ; livrée bleu nuit, vert et jaune.
- `regional` : turbopropulseur régional à aile haute de 27 m (catégorie 70
  places) : hélices à 6 pales, fuseaux de train latéraux, empennage en T.
- véhicules : `avitailleur` (camion-citerne JET A-1, 3 essieux),
  `citerne_avgas` (2 essieux), `tracteur_repoussage`, `barre_remorquage`,
  `tapis_bagages`, `tracteur_bagages`, `chariot_bagages`, `bus_piste`,
  `follow_me`, `pompiers` (véhicule incendie 6×6), `gpu` (groupe de parc).

Chaque modèle existe en deux niveaux de détail, objets « <modele>.lod0 » et
« <modele>.lod1 » : un seul maillage par niveau, matériaux partagés entre
tous les modèles (peu d'appels de dessin).

Repère : X = avant du modèle, Y = gauche, Z = haut, origine au sol au milieu
(avions : au milieu du fuselage).
"""

import math
import os

import bpy
from mathutils import Matrix, Vector

SORTIE = os.path.join(os.path.dirname(__file__), "..", "..", "assets", "aire", "aire.glb")

# nom : (couleur, rugosité, métal, émission)
COULEURS = {
    "blanc_avion": ((0.90, 0.91, 0.91), 0.28, 0.0, 0),
    "gris_aile": ((0.62, 0.64, 0.66), 0.4, 0.2, 0),
    "joint": ((0.18, 0.19, 0.20), 0.6, 0.2, 0),
    "bleu_livree": ((0.04, 0.09, 0.26), 0.42, 0.0, 0),
    "vert_livree": ((0.02, 0.45, 0.20), 0.3, 0.0, 0),
    "jaune_livree": ((0.95, 0.72, 0.05), 0.3, 0.0, 0),
    "rouge_livree": ((0.66, 0.05, 0.06), 0.42, 0.0, 0),
    "gris_ventre": ((0.55, 0.57, 0.60), 0.35, 0.1, 0),
    "vitre_poste": ((0.03, 0.04, 0.05), 0.04, 0.0, 0),
    "hublot": ((0.06, 0.07, 0.09), 0.08, 0.0, 0),
    "metal_brillant": ((0.80, 0.81, 0.83), 0.15, 1.0, 0),
    "gris_moteur": ((0.36, 0.37, 0.38), 0.45, 0.6, 0),
    "noir_moteur": ((0.04, 0.04, 0.045), 0.5, 0.3, 0),
    "train": ((0.72, 0.73, 0.74), 0.35, 0.6, 0),
    "pneu": ((0.03, 0.03, 0.03), 0.9, 0.0, 0),
    "jante": ((0.55, 0.56, 0.57), 0.4, 0.7, 0),
    "feu_rouge": ((1.0, 0.05, 0.03), 0.4, 0.0, 6.0),
    "feu_vert": ((0.05, 1.0, 0.2), 0.4, 0.0, 6.0),
    "feu_blanc": ((1.0, 1.0, 0.95), 0.3, 0.0, 4.0),
    "gyro": ((1.0, 0.55, 0.05), 0.3, 0.0, 6.0),
    "gyro_bleu": ((0.1, 0.3, 1.0), 0.3, 0.0, 6.0),
    "jaune_service": ((0.92, 0.66, 0.05), 0.45, 0.0, 0),
    "blanc_vehicule": ((0.90, 0.90, 0.88), 0.35, 0.0, 0),
    "rouge_pompier": ((0.72, 0.05, 0.04), 0.3, 0.0, 0),
    "bleu_vehicule": ((0.08, 0.20, 0.50), 0.35, 0.0, 0),
    "vert_bache": ((0.10, 0.32, 0.20), 0.85, 0.0, 0),
    "bleu_bache": ((0.10, 0.20, 0.42), 0.85, 0.0, 0),
    "noir_mat": ((0.05, 0.05, 0.055), 0.7, 0.0, 0),
    "gris_fonce": ((0.20, 0.21, 0.22), 0.6, 0.2, 0),
    "alu": ((0.70, 0.71, 0.72), 0.35, 0.8, 0),
    "chrome": ((0.85, 0.86, 0.88), 0.1, 1.0, 0),
    "vitre_vehicule": ((0.05, 0.07, 0.09), 0.06, 0.0, 0),
    "phare": ((0.95, 0.95, 0.90), 0.1, 0.0, 0.5),
    "feu_arriere": ((0.6, 0.02, 0.02), 0.3, 0.0, 0),
    "reflechissant": ((0.95, 0.85, 0.20), 0.3, 0.0, 0),
    "tapis": ((0.08, 0.08, 0.08), 0.95, 0.0, 0),
}
_MATS = {}


def mat(nom):
    if nom not in _MATS:
        (r, g, b), rough, metal, em = COULEURS[nom]
        m = bpy.data.materials.new(nom)
        if m.node_tree is None:
            m.use_nodes = True
        bsdf = m.node_tree.nodes.get("Principled BSDF")
        bsdf.inputs["Base Color"].default_value = (r, g, b, 1)
        bsdf.inputs["Roughness"].default_value = rough
        bsdf.inputs["Metallic"].default_value = metal
        if em:
            bsdf.inputs["Emission Color"].default_value = (r, g, b, 1)
            bsdf.inputs["Emission Strength"].default_value = em
        m.diffuse_color = (r, g, b, 1)
        _MATS[nom] = m
    return _MATS[nom]


# ---------------------------------------------------------------------------
# Constructeur de maillage : tout s'accumule dans UN maillage par modèle.
# ---------------------------------------------------------------------------
class Modele:
    def __init__(self, nom):
        self.nom = nom
        self.v, self.f, self.fm, self.fs, self.mats = [], [], [], [], []
        self.T = Matrix.Identity(4)

    def _mi(self, nom):
        if nom not in self.mats:
            self.mats.append(nom)
        return self.mats.index(nom)

    def poly(self, verts, faces, m, lisse=False, T=None):
        """`m` : nom de matériau, ou fonction(centre de la face, indice) → nom."""
        T = self.T @ (T if T is not None else Matrix.Identity(4))
        base = len(self.v)
        pts = [T @ Vector(p) for p in verts]
        self.v.extend(pts)
        for k, fc in enumerate(faces):
            if callable(m):
                c = sum((pts[i] for i in fc), Vector()) / len(fc)
                nom = m(c, k)
            else:
                nom = m
            self.f.append(tuple(base + i for i in fc))
            self.fm.append(self._mi(nom))
            self.fs.append(lisse)

    def objet(self, nom_obj):
        me = bpy.data.meshes.new(nom_obj)
        me.from_pydata([tuple(p) for p in self.v], [], self.f)
        for n in self.mats:
            me.materials.append(mat(n))
        # Matériaux AVANT validate() : les faces dégénérées supprimées
        # emportent leurs attributs (sinon tout est décalé).
        me.polygons.foreach_set("material_index", self.fm)
        me.polygons.foreach_set("use_smooth", self.fs)
        me.validate()
        me.update()
        ob = bpy.data.objects.new(nom_obj, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


def tr(x=0.0, y=0.0, z=0.0, rz=0.0, ry=0.0, rx=0.0):
    return Matrix.Translation((x, y, z)) @ Matrix.Rotation(rz, 4, "Z") @ Matrix.Rotation(ry, 4, "Y") @ Matrix.Rotation(rx, 4, "X")


def boite(m, c, s, nom, rz=0.0, T=None, chanfrein=0.0):
    """Pavé centré en `c`, tailles `s` ; `chanfrein` > 0 : arêtes verticales abattues."""
    sx, sy, sz = s[0] / 2, s[1] / 2, s[2] / 2
    if chanfrein <= 0:
        v = [(x, y, z) for z in (-sz, sz) for y in (-sy, sy) for x in (-sx, sx)]
        f = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
    else:
        k = min(chanfrein, sx * 0.9, sy * 0.9)
        cont = [(sx, -sy + k), (sx, sy - k), (sx - k, sy), (-sx + k, sy), (-sx, sy - k), (-sx, -sy + k), (-sx + k, -sy), (sx - k, -sy)]
        v = [(x, y, -sz) for x, y in cont] + [(x, y, sz) for x, y in cont]
        f = [tuple(range(7, -1, -1)), tuple(range(8, 16))] + [(i, (i + 1) % 8, 8 + (i + 1) % 8, 8 + i) for i in range(8)]
    m.poly(v, f, nom, T=(T if T is not None else Matrix.Identity(4)) @ tr(*c, rz=rz))


def base_axe(a):
    a = a.normalized()
    h = Vector((0, 0, 1)) if abs(a.z) < 0.9 else Vector((1, 0, 0))
    u = a.cross(h).normalized()
    return u, a.cross(u).normalized()


def tour(m, profil, o, axe, n, noms, lisse=True, ferme=True):
    """Surface de révolution : `profil` [(a, r)] le long de `axe` depuis `o`.
    `noms` : un nom, ou liste (un par segment du profil)."""
    o, axe = Vector(o), Vector(axe).normalized()
    u, w = base_axe(axe)
    v, f, mt = [], [], []
    anneaux = []
    for a, r in profil:
        if r < 1e-4:
            anneaux.append([len(v)])
            v.append(o + axe * a)
        else:
            anneaux.append(list(range(len(v), len(v) + n)))
            for i in range(n):
                t = 2 * math.pi * i / n
                v.append(o + axe * a + (u * math.cos(t) + w * math.sin(t)) * r)
    for s in range(len(anneaux) - 1):
        A, B = anneaux[s], anneaux[s + 1]
        nom = noms if isinstance(noms, str) else noms[s]
        for i in range(n):
            j = (i + 1) % n
            if len(A) == 1 and len(B) == 1:
                continue
            if len(A) == 1:
                f.append((A[0], B[i], B[j]))
            elif len(B) == 1:
                f.append((A[i], B[0], A[j]))
            else:
                f.append((A[i], B[i], B[j], A[j]))
            mt.append(nom)
    m.poly(v, f, lambda c, k: mt[k], lisse=lisse)


def cyl(m, p0, p1, r, nom, n=12, r1=None, capots=True, nom_capot=None, lisse=True):
    p0, p1 = Vector(p0), Vector(p1)
    L = (p1 - p0).length
    r1 = r if r1 is None else r1
    tour(m, [(0, r), (L, r1)], p0, p1 - p0, n, nom, lisse=lisse)
    if capots:
        tour(m, [(0, 0), (0, r)], p0, p1 - p0, n, nom_capot or nom, lisse=False)
        tour(m, [(L, r1), (L, 0)], p0, p1 - p0, n, nom_capot or nom, lisse=False)


def barre(m, p0, p1, r, nom, n=6):
    cyl(m, p0, p1, r, nom, n=n, capots=False)


def roue(m, c, r, l, q, nom_jante="jante", axe=(0, 1, 0)):
    """Roue : pneu arrondi + jante (axe Y par défaut)."""
    c, a = Vector(c), Vector(axe).normalized()
    if q:
        cyl(m, c - a * l / 2, c + a * l / 2, r, "pneu", n=8, nom_capot="pneu")
        return
    n = 20
    p = [(-l / 2, r * 0.62), (-l / 2, r * 0.86), (-l * 0.42, r * 0.97), (-l * 0.25, r), (l * 0.25, r), (l * 0.42, r * 0.97), (l / 2, r * 0.86), (l / 2, r * 0.62)]
    tour(m, p, c, a, n, "pneu")
    for s in (-1, 1):
        tour(m, [(s * l * 0.5, r * 0.62), (s * l * 0.44, r * 0.6), (s * l * 0.44, r * 0.2), (s * l * 0.5, r * 0.12), (s * l * 0.5, 0)], c, a, n,
             ["pneu", "jante", "jante", "jante"], lisse=False)


def loft(m, anneaux, nom, lisse=True, ferme=True, bouts=False):
    """Surface entre anneaux de même nombre de points. `nom` : nom ou fonction."""
    n = len(anneaux[0])
    v = [p for a in anneaux for p in a]
    f = []
    rng = n if ferme else n - 1
    for s in range(len(anneaux) - 1):
        for i in range(rng):
            j = (i + 1) % n
            f.append((s * n + i, s * n + j, (s + 1) * n + j, (s + 1) * n + i))
    m.poly(v, f, nom, lisse=lisse)
    if bouts:
        for a, inv in ((anneaux[0], True), (anneaux[-1], False)):
            c = sum((Vector(p) for p in a), Vector()) / n
            vv = [c] + list(a)
            ff = [(0, i + 2, i + 1) if inv else (0, i + 1, i + 2) for i in range(n - 1)] + ([(0, 1, n) if inv else (0, n, 1)])
            m.poly(vv, ff, nom if isinstance(nom, str) else nom(c, 0), lisse=False)


def plaque(m, pts, ep, nom, T=None):
    """Polygone (x, z) extrudé en épaisseur `ep` selon Y (centré)."""
    k = len(pts)
    v = [(x, -ep / 2, z) for x, z in pts] + [(x, ep / 2, z) for x, z in pts]
    f = [tuple(range(k)), tuple(range(2 * k - 1, k - 1, -1))] + [(i, (i + 1) % k, k + (i + 1) % k, k + i) for i in range(k)]
    m.poly(v, f, nom, T=T)


def quad_courbe(m, coins, nom, nu=3, nv=2, lisse=False):
    """Quadrilatère subdivisé à partir de 4 coins (fonction de surface : liste de points)."""
    (a, b, c, d) = [Vector(p) for p in coins]
    v = []
    for j in range(nv + 1):
        t = j / nv
        for i in range(nu + 1):
            s = i / nu
            v.append((a * (1 - s) + b * s) * (1 - t) + (d * (1 - s) + c * s) * t)
    f = [(j * (nu + 1) + i, j * (nu + 1) + i + 1, (j + 1) * (nu + 1) + i + 1, (j + 1) * (nu + 1) + i) for j in range(nv) for i in range(nu)]
    m.poly(v, f, nom, lisse=lisse)


# ---------------------------------------------------------------------------
# Profil d'aile (épaisseur type NACA 4 chiffres, légère cambrure) et surfaces portantes.
# ---------------------------------------------------------------------------
def profil_aile(q, joints=()):
    us = [0.0, 0.006, 0.025, 0.06, 0.11, 0.2, 0.32, 0.46, 0.6, 0.74, 0.86, 1.0] if not q else [0.0, 0.03, 0.12, 0.35, 0.65, 1.0]
    for j in joints:
        if not q:
            us += [j, j + 0.012]
    us = sorted(set(round(u, 4) for u in us))

    def ep(u):
        return 5 * (0.2969 * math.sqrt(u) - 0.126 * u - 0.3516 * u * u + 0.2843 * u ** 3 - 0.1036 * u ** 4)

    haut = [(u, ep(u) + 0.25 * math.sin(math.pi * u) * 0.12) for u in reversed(us)]
    bas = [(u, -ep(u) + 0.25 * math.sin(math.pi * u) * 0.12) for u in us[1:-1]]
    pts = haut + bas
    # Segments de joint : faces dont les deux u sont (j, j + 0.012).
    seg_joint = set()
    for i in range(len(pts)):
        u0, u1 = pts[i][0], pts[(i + 1) % len(pts)][0]
        for j in joints:
            if {round(u0, 4), round(u1, 4)} == {round(j, 4), round(j + 0.012, 4)}:
                seg_joint.add(i)
    return pts, seg_joint


def surface_portante(m, stations, q, nom, joints=(), bouts=True):
    """stations : (bord d'attaque Vector, corde (m), épaisseur relative,
    direction de corde Vector, direction d'épaisseur Vector)."""
    pts, sj = profil_aile(q, joints)
    n = len(pts)
    anneaux = []
    for le, c, e, dc, de in stations:
        le, dc, de = Vector(le), Vector(dc).normalized(), Vector(de).normalized()
        anneaux.append([le + dc * (u * c) + de * (t * e * c) for u, t in pts])

    def nom_face(cen, k):
        i = k % n
        if i in sj:
            return "joint"
        return nom(cen, k) if callable(nom) else nom
    loft(m, anneaux, nom_face, lisse=True)
    if bouts:
        a = anneaux[-1]
        c = sum(a, Vector()) / n
        m.poly([c] + a, [(0, i + 1, (i + 1) % n + 1) for i in range(n)], nom if isinstance(nom, str) else nom(c, 0))


# ---------------------------------------------------------------------------
# Fuselage : sections (s depuis le nez, demi-largeur, centre z, rayon haut, rayon bas).
# ---------------------------------------------------------------------------
class Fuselage:
    def __init__(self, L, sections):
        self.L, self.S = L, sections

    def X(self, s):
        return self.L / 2 - s

    def section(self, s):
        S = self.S
        if s <= S[0][0]:
            return S[0][1:]
        for a, b in zip(S, S[1:]):
            if a[0] <= s <= b[0]:
                k = (s - a[0]) / (b[0] - a[0])
                # interpolation douce (cosinus) : nez et cône arrondis
                return tuple(a[i] + (b[i] - a[i]) * k for i in range(1, 5))
        return S[-1][1:]

    def point(self, s, t, dec=0.0):
        w, zc, ru, rd = self.section(s)
        r = ru if math.sin(t) > 0 else rd
        return Vector((self.X(s), (w + dec) * math.cos(t), zc + (r + dec) * math.sin(t)))

    def anneau(self, s, n):
        return [self.point(s, -math.pi / 2 + 2 * math.pi * i / n) for i in range(n)]

    def hublot(self, m, s, t0, t1, ls, nom, dec=0.02, rond=True):
        """Fenêtre sur la peau : `s` centre, `ls` largeur (m), angles t0 → t1."""
        if not rond:
            c = [self.point(s - ls / 2, t0, dec), self.point(s + ls / 2, t0, dec), self.point(s + ls / 2, t1, dec), self.point(s - ls / 2, t1, dec)]
            quad_courbe(m, c, nom, 1, 1)
            return
        tc, ht = (t0 + t1) / 2, (t1 - t0) / 2
        pts = [self.point(s, tc, dec)]
        for i in range(8):
            a = 2 * math.pi * i / 8 + math.pi / 8
            pts.append(self.point(s + ls / 2 * math.cos(a), tc + ht * math.sin(a), dec))
        m.poly(pts, [(0, i + 1, (i + 1) % 8 + 1) if math.cos(tc) > 0 else (0, (i + 1) % 8 + 1, i + 1) for i in range(8)], nom)

    def cadre(self, m, s0, s1, t0, t1, nom, e=0.035, dec=0.015):
        """Contour de porte (4 bandes fines) suivant la peau."""
        de = e / 1.9
        for (a0, a1, b0, b1) in ((s0, s1, t0, t0 + de), (s0, s1, t1 - de, t1), (s0, s0 + e, t0, t1), (s1 - e, s1, t0, t1)):
            c = [self.point(a0, b0, dec), self.point(a1, b0, dec), self.point(a1, b1, dec), self.point(a0, b1, dec)]
            if math.cos(t0) < 0:
                c = c[::-1]
            quad_courbe(m, c, nom, 1, 3)


def angle_z(fus, s, z, gauche=True):
    """Angle t du point de la peau à la hauteur z (côté gauche ou droit)."""
    w, zc, ru, rd = fus.section(s)
    r = ru if z > zc else rd
    t = math.asin(max(-1, min(1, (z - zc) / r)))
    return t if gauche else math.pi - t


def feu(m, p, r, nom, q):
    tour(m, [(-r, 0), (-r * 0.6, r * 0.8), (0, r), (r * 0.6, r * 0.8), (r, 0)], p, (0, 0, 1), 6 if q else 8, nom)


# ===========================================================================
# Biréacteur moyen-courrier (38 m, envergure 35,4 m, hauteur 11,8 m).
# ===========================================================================
def moyen_courrier(q):
    m = Modele("moyen_courrier")
    F = Fuselage(38.0, [
        (0.0, 0.04, 3.30, 0.04, 0.04), (0.25, 0.50, 3.32, 0.46, 0.56), (0.7, 0.90, 3.38, 0.86, 0.98),
        (1.4, 1.28, 3.48, 1.26, 1.38), (2.3, 1.60, 3.58, 1.62, 1.68), (3.4, 1.84, 3.70, 1.90, 1.90),
        (4.8, 1.96, 3.78, 2.04, 2.04), (6.0, 1.98, 3.80, 2.07, 2.07), (26.0, 1.98, 3.80, 2.07, 2.07),
        (28.0, 1.90, 3.98, 1.90, 2.02), (30.5, 1.62, 4.30, 1.57, 1.72), (33.0, 1.22, 4.66, 1.20, 1.30),
        (35.3, 0.78, 5.00, 0.80, 0.78), (37.2, 0.36, 5.22, 0.38, 0.36), (38.0, 0.20, 5.28, 0.20, 0.20)])
    n = 16 if q else 32
    stations = [0.0, 0.25, 0.7, 1.4, 2.3, 3.4, 4.8, 6.0, 26.0, 28.0, 30.5, 33.0, 35.3, 37.2, 38.0]
    if not q:
        stations = sorted(set(stations + [0.1, 0.45, 1.0, 1.8, 2.8, 4.1, 5.4, 10.0, 14.0, 18.0, 22.0, 27.0, 29.2, 31.8, 34.2, 36.3]))

    def livree(c, k):
        s = F.L / 2 - c.x
        w, zc, ru, rd = F.section(s)
        sn = (c.z - zc) / rd
        if s < 2.2:
            return "blanc_avion"
        if sn < -0.62:
            return "bleu_livree"
        if sn < -0.42:
            return "vert_livree"
        if sn < -0.30 and not q:
            return "jaune_livree"
        return "blanc_avion"
    loft(m, [F.anneau(s, n) for s in stations], livree)
    # Bouchon de l'APU (tuyère sombre).
    tour(m, [(0, 0.2), (0.05, 0.12), (0.05, 0)], (F.X(38.0), 0, 5.28), (-1, 0, 0), n // 2, "noir_moteur", lisse=False)
    # Poste : 6 vitres (pare-brise, latérales coulissantes, arrière).
    for g in (True, False):
        def T(t):
            return t if g else math.pi - t
        F.hublot(m, 1.95, T(math.radians(48)), T(math.radians(74)), 0.62, "vitre_poste", rond=False)
        F.hublot(m, 2.62, T(math.radians(34)), T(math.radians(58)), 0.55, "vitre_poste", rond=False)
        F.hublot(m, 3.22, T(math.radians(30)), T(math.radians(52)), 0.48, "vitre_poste", rond=False)
    # Hublots de cabine et issues d'aile.
    if not q:
        for g in (True, False):
            s = 7.2
            while s < 29.4:
                if not (15.4 < s < 16.0 or 16.85 < s < 17.4):
                    F.hublot(m, s, angle_z(F, s, 3.98, g), angle_z(F, s, 4.36, g), 0.24, "hublot")
                s += 0.533
            # Portes avant et arrière, issues d'aile.
            F.cadre(m, 4.15, 4.98, angle_z(F, 4.5, 3.35, g), angle_z(F, 4.5, 5.25, g), "joint")
            F.cadre(m, 31.0, 31.8, angle_z(F, 31.4, 3.75, g), angle_z(F, 31.4, 5.45, g), "joint")
            for se in (15.35, 16.8):
                F.cadre(m, se, se + 0.55, angle_z(F, se, 3.75, g), angle_z(F, se, 4.75, g), "joint")
        # Soutes (côté droit).
        F.cadre(m, 7.6, 9.4, angle_z(F, 8.5, 2.15, False), angle_z(F, 8.5, 3.35, False), "joint")
        F.cadre(m, 24.5, 26.3, angle_z(F, 25.4, 2.15, False), angle_z(F, 25.4, 3.35, False), "joint")
    else:
        for g in (True, False):
            y = 1.985 if g else -1.985
            quad_courbe(m, [(F.X(7.0), y, 4.0), (F.X(29.4), y, 4.0), (F.X(29.4), y, 4.34), (F.X(7.0), y, 4.34)][:: 1 if g else -1], "hublot", 1, 1)
    # Carénage voilure-fuselage (ventre).
    an = []
    for s, w, d in ((11.0, 1.7, 0.0), (12.4, 2.12, 0.22), (14.0, 2.28, 0.34), (20.5, 2.3, 0.36), (22.5, 2.1, 0.22), (24.2, 1.7, 0.0)):
        ring = []
        k = 8 if not q else 4
        for i in range(k + 1):
            a = math.pi * i / k
            ring.append(Vector((F.X(s), w * math.cos(a), 2.9 - (1.17 + d) * math.sin(a))))
        an.append(ring)
    loft(m, an, "bleu_livree", ferme=False)
    # Ailes : emplanture, cassure, saumon ; ailettes relevées.
    for sg in (1, -1):
        def st(s_le, y, z, c, e):
            return (Vector((F.X(s_le), sg * y, z)), c, e, (-1, 0, 0), (0, 0, 1))
        stations_aile = [st(12.6, 1.2, 2.35, 7.3, 0.15), st(15.25, 6.3, 2.80, 4.45, 0.13), st(18.0, 11.6, 3.28, 3.0, 0.12), st(20.65, 16.9, 3.75, 1.55, 0.11)]
        surface_portante(m, stations_aile, q, "gris_aile", joints=(0.12, 0.72), bouts=False)
        # Ailette (sharklet) : courbe puis verticale.
        sk = [stations_aile[-1],
              (Vector((F.X(20.95), sg * 17.18, 4.0)), 1.35, 0.10, (-1, 0, 0), (0, -sg * 0.7, 0.7)),
              (Vector((F.X(21.25), sg * 17.33, 4.45)), 1.15, 0.09, (-1, 0, 0.0), (0, -sg, 0.08)),
              (Vector((F.X(22.55), sg * 17.55, 6.15)), 0.5, 0.08, (-1, 0, 0), (0, -sg, 0.08))]
        surface_portante(m, sk, q, lambda c, k: "bleu_livree" if c.z > 4.2 else "gris_aile")
        # Feux de navigation.
        feu(m, (F.X(21.0), sg * 17.0, 3.8), 0.09, "feu_rouge" if sg > 0 else "feu_vert", q)
        if not q:
            # Gouttières de rails de volets (4 par aile), sous l'intrados.
            for y in (4.2, 7.8, 10.6, 13.4):
                s_le = 12.6 + (y - 1.2) * 0.52 if y < 6.3 else 15.25 + (y - 6.3) * 0.52
                c = 7.3 - (y - 1.2) * 0.56 if y < 6.3 else 4.45 - (y - 6.3) * 0.274
                z = 2.35 + (y - 1.2) * 0.089
                s0, s1 = s_le + c * 0.55, s_le + c * 1.32
                tour(m, [(0, 0), (0.5, 0.16), (s1 - s0 - 0.8, 0.17), (s1 - s0, 0)], (F.X(s0), sg * y, z - 0.18), (-1, 0, 0), 6, "gris_aile")
        # Réacteur à double flux sous l'aile, mât.
        y, sf, zn = 5.75, 11.9, 1.68
        o = (F.X(sf), sg * y, zn)
        nr = 12 if q else 28
        prof = [(0.0, 0.93), (0.05, 1.0), (0.22, 1.06), (0.9, 1.10), (2.1, 1.07), (3.05, 0.92), (3.05, 0.78), (3.55, 0.64), (4.05, 0.46), (4.15, 0.36), (4.55, 0.0)]
        noms = ["metal_brillant", "metal_brillant", "blanc_avion", "blanc_avion", "blanc_avion", "noir_moteur", "gris_moteur", "gris_moteur", "noir_moteur", "gris_moteur"]
        tour(m, prof, o, (-1, 0, 0), nr, noms)
        # Entrée d'air : lèvre intérieure, soufflante, cône.
        tour(m, [(0.0, 0.93), (0.12, 0.88), (0.55, 0.86)], o, (-1, 0, 0), nr, "metal_brillant")
        tour(m, [(0.55, 0.86), (0.56, 0.0)], o, (-1, 0, 0), nr, "noir_moteur", lisse=False)
        tour(m, [(0.18, 0.0), (0.3, 0.12), (0.56, 0.28)], o, (-1, 0, 0), 10 if q else 16, "gris_moteur")
        if not q:
            for i in range(22):  # aubes de soufflante
                a = 2 * math.pi * i / 22
                ca, sa = math.cos(a), math.sin(a)
                p = [(0.52, 0.26), (0.48, 0.84), (0.56, 0.86), (0.56, 0.27)]
                v = []
                for k, (x, r) in enumerate(p):
                    tw = 0.12 if k in (1, 2) else 0.05
                    aa = a + (tw if k in (2, 3) else -tw)
                    v.append(Vector((F.X(sf) - x, sg * y + r * math.cos(aa), zn + r * math.sin(aa))))
                m.poly(v, [(0, 1, 2, 3), (3, 2, 1, 0)], "gris_moteur")
        plaque(m, [(F.X(sf + 0.45), zn + 1.02), (F.X(sf + 2.2), 2.62), (F.X(sf + 5.6), 2.66), (F.X(sf + 4.6), zn + 0.62), (F.X(sf + 3.4), zn + 0.98)],
               0.34, "blanc_avion", T=tr(0, sg * y, 0))
        # Train principal : jambe, contrefiche, deux roues, trappe.
        yg, sg_ = 3.8, 17.7
        xg = F.X(sg_)
        barre(m, (xg, sg * yg, 2.55), (xg, sg * yg, 0.57), 0.13, "train", n=8 if not q else 5)
        if not q:
            barre(m, (xg, sg * yg, 1.4), (xg - 0.05, sg * 1.6, 2.35), 0.06, "train")
            barre(m, (xg + 0.05, sg * yg, 0.9), (xg + 0.45, sg * yg, 1.25), 0.04, "train")
            plaque(m, [(xg - 0.5, 2.45), (xg + 0.5, 2.45), (xg + 0.45, 1.0), (xg - 0.45, 1.0)], 0.03, "bleu_livree", T=tr(0, sg * (yg + 0.32), 0))
        barre(m, (xg, sg * (yg - 0.5), 0.57), (xg, sg * (yg + 0.5), 0.57), 0.08, "train", n=6)
        for d in (-0.47, 0.47):
            roue(m, (xg, sg * yg + d, 0.57), 0.57, 0.38, q)
        # Stabilisateur.
        surface_portante(m, [(Vector((F.X(32.5), sg * 0.4, 4.92)), 3.7, 0.11, (-1, 0, 0), (0, 0, 1)),
                             (Vector((F.X(36.15), sg * 6.25, 5.5)), 1.4, 0.10, (-1, 0, 0), (0, 0, 1))], q, "gris_aile", joints=(0.7,))
    # Train avant : jambe, deux roues, trappes.
    xn = F.X(5.1)
    barre(m, (xn, 0, 2.0), (xn, 0, 0.37), 0.09, "train", n=8 if not q else 5)
    barre(m, (xn, -0.3, 0.37), (xn, 0.3, 0.37), 0.05, "train")
    for d in (-0.21, 0.21):
        roue(m, (xn, d, 0.37), 0.37, 0.22, q)
    if not q:
        barre(m, (xn, 0, 1.2), (xn - 0.6, 0, 1.85), 0.04, "train")
        for d in (-0.42, 0.42):
            plaque(m, [(xn + 0.75, 1.92), (xn - 0.75, 1.92), (xn - 0.75, 1.2), (xn + 0.75, 1.2)], 0.03, "blanc_avion", T=tr(0, d, 0))
    # Dérive (bleu nuit, bandes vert et jaune en biais), arête dorsale.
    def livree_derive(c, k):
        s = F.L / 2 - c.x
        d = (c.z - 5.5) - 0.95 * (s - 31.0)
        if q:
            return "bleu_livree" if d < -1.4 or d > 0.4 else "vert_livree"
        if -1.4 < d < -0.5:
            return "vert_livree"
        if -0.5 < d < 0.4:
            return "jaune_livree"
        return "bleu_livree"
    surface_portante(m, [(Vector((F.X(29.8), 0, 5.4)), 6.3, 0.115, (-1, 0, 0), (0, 1, 0)),
                         (Vector((F.X(31.8), 0, 8.2)), 4.4, 0.11, (-1, 0, 0), (0, 1, 0)),
                         (Vector((F.X(34.3), 0, 11.65)), 1.95, 0.105, (-1, 0, 0), (0, 1, 0))], q, livree_derive, joints=(0.68,))
    plaque(m, [(F.X(26.6), 5.80), (F.X(30.2), 5.95), (F.X(30.4), 6.3)], 0.25, "bleu_livree")
    # Feux anticollision, antennes.
    feu(m, (F.X(16.0), 0, 5.88), 0.1, "feu_rouge", q)
    feu(m, (F.X(17.0), 0, 1.73), 0.1, "feu_rouge", q)
    if not q:
        for s in (8.0, 21.0):
            plaque(m, [(F.X(s), 5.86), (F.X(s + 0.35), 5.86), (F.X(s + 0.45), 6.18), (F.X(s + 0.38), 6.18)], 0.04, "joint")
    return m


# ===========================================================================
# Turbopropulseur régional à aile haute (27,2 m, envergure 27 m, hauteur 7,6 m).
# ===========================================================================
def regional(q):
    m = Modele("regional")
    F = Fuselage(27.2, [
        (0.0, 0.04, 1.95, 0.04, 0.04), (0.3, 0.48, 2.00, 0.45, 0.52), (0.9, 0.82, 2.07, 0.80, 0.86),
        (1.8, 1.08, 2.16, 1.08, 1.12), (2.8, 1.22, 2.24, 1.24, 1.25), (3.8, 1.29, 2.30, 1.31, 1.30),
        (19.5, 1.29, 2.30, 1.31, 1.30), (21.0, 1.20, 2.45, 1.16, 1.22), (23.0, 0.95, 2.76, 0.86, 0.96),
        (25.0, 0.62, 3.05, 0.56, 0.60), (26.6, 0.30, 3.25, 0.28, 0.28), (27.2, 0.12, 3.30, 0.12, 0.12)])
    n = 14 if q else 28
    stations = [0.0, 0.3, 0.9, 1.8, 2.8, 3.8, 19.5, 21.0, 23.0, 25.0, 26.6, 27.2]
    if not q:
        stations = sorted(set(stations + [0.12, 0.55, 1.3, 2.3, 3.3, 8.0, 12.0, 16.0, 20.2, 22.0, 24.0, 25.8]))

    def livree(c, k):
        s = F.L / 2 - c.x
        w, zc, ru, rd = F.section(s)
        sn = (c.z - zc) / rd
        if s < 0.45:
            return "gris_fonce"
        if sn < -0.6:
            return "gris_ventre"
        if -0.42 < sn < -0.22:
            return "rouge_livree"
        return "blanc_avion"
    loft(m, [F.anneau(s, n) for s in stations], livree)
    for g in (True, False):
        def T(t):
            return t if g else math.pi - t
        F.hublot(m, 1.55, T(math.radians(44)), T(math.radians(72)), 0.55, "vitre_poste", rond=False)
        F.hublot(m, 2.15, T(math.radians(30)), T(math.radians(55)), 0.5, "vitre_poste", rond=False)
        F.hublot(m, 2.7, T(math.radians(28)), T(math.radians(48)), 0.4, "vitre_poste", rond=False)
    if not q:
        for g in (True, False):
            s = 5.4
            while s < 21.2:
                F.hublot(m, s, angle_z(F, s, 2.36, g), angle_z(F, s, 2.72, g), 0.23, "hublot")
                s += 0.762
        # Porte passagers arrière gauche, soute avant gauche, issues.
        F.cadre(m, 22.0, 22.75, angle_z(F, 22.3, 1.55, True), angle_z(F, 22.3, 3.35, True), "joint")
        F.cadre(m, 3.6, 4.9, angle_z(F, 4.2, 1.35, True), angle_z(F, 4.2, 3.0, True), "joint")
        F.cadre(m, 22.0, 22.7, angle_z(F, 22.3, 1.6, False), angle_z(F, 22.3, 3.3, False), "joint")
    else:
        for g in (True, False):
            y = 1.295 if g else -1.295
            quad_courbe(m, [(F.X(5.2), y, 2.38), (F.X(21.3), y, 2.38), (F.X(21.3), y, 2.7), (F.X(5.2), y, 2.7)][:: 1 if g else -1], "hublot", 1, 1)
    # Carénage d'aile au-dessus du fuselage.
    an = []
    for s, w, h in ((9.2, 0.3, 0.0), (10.2, 1.0, 0.32), (11.5, 1.05, 0.38), (13.4, 1.0, 0.3), (14.8, 0.5, 0.0)):
        k = 8 if not q else 4
        an.append([Vector((F.X(s), w * math.cos(math.pi * i / k), 3.3 + (0.3 + h) * math.sin(math.pi * i / k))) for i in range(k + 1)])
    loft(m, an, "blanc_avion", ferme=False)
    # Fuseaux de train (de chaque côté du ventre).
    for sg in (1, -1):
        an = []
        for s, d, h in ((11.0, 0.0, 0.2), (11.8, 0.35, 0.55), (13.0, 0.45, 0.65), (14.6, 0.42, 0.6), (15.8, 0.0, 0.2)):
            k = 6 if not q else 3
            an.append([Vector((F.X(s), sg * (1.0 + d * math.sin(math.pi * i / k)), 1.55 - h * math.cos(math.pi * i / k))) for i in range(k + 1)])
        loft(m, an, "gris_ventre", ferme=False)
    # Aile haute droite, ailerons ; fuseaux moteurs, hélices à 6 pales.
    for sg in (1, -1):
        def st(s_le, y, z, c, e):
            return (Vector((F.X(s_le), sg * y, z)), c, e, (-1, 0, 0), (0, 0, 1))
        surface_portante(m, [st(10.55, 0.0, 3.72, 2.6, 0.18), st(10.6, 4.1, 3.84, 2.5, 0.17), st(11.35, 13.5, 4.24, 1.4, 0.13)],
                         q, "blanc_avion", joints=(0.72,))
        feu(m, (F.X(11.9), sg * 13.55, 4.25), 0.07, "feu_rouge" if sg > 0 else "feu_vert", q)
        y = 4.1
        an = []
        k = 8 if q else 16
        for s, w, h, zc in ((8.35, 0.30, 0.30, 3.30), (8.9, 0.47, 0.52, 3.30), (10.0, 0.52, 0.72, 3.38), (12.6, 0.47, 0.70, 3.40),
                            (14.3, 0.30, 0.42, 3.55), (15.4, 0.05, 0.08, 3.70)):
            an.append([Vector((F.X(s), sg * y + w * math.cos(2 * math.pi * i / k), zc + h * math.sin(2 * math.pi * i / k))) for i in range(k)])
        loft(m, an, "blanc_avion", bouts=True)
        boite(m, (F.X(8.95), sg * y, 2.72), (0.7, 0.42, 0.26), "noir_moteur")  # entrée d'air
        if not q:
            cyl(m, (F.X(11.2), sg * (y + 0.45), 3.15), (F.X(11.9), sg * (y + 0.6), 3.15), 0.16, "noir_moteur", n=10)
        # Cône d'hélice et pales.
        tour(m, [(0.0, 0.0), (0.25, 0.2), (0.6, 0.31), (0.75, 0.31)], (F.X(7.6), sg * y, 3.3), (-1, 0, 0), 10 if q else 18, "blanc_avion")
        for i in range(6):
            a = 2 * math.pi * i / 6 + 0.3 * sg
            ca, sa = math.cos(a), math.sin(a)
            u = Vector((0, ca, sa))
            w = Vector((0, -sa, ca))
            base = Vector((F.X(8.15), sg * y, 3.3))
            v = []
            for r, c, tw in ((0.3, 0.3, 0.9), (0.9, 0.4, 0.6), (1.6, 0.3, 0.35), (1.96, 0.16, 0.25)):
                dc = (w * math.cos(tw) + Vector((1, 0, 0)) * math.sin(tw)) * c / 2
                v += [base + u * r - dc, base + u * r + dc]
            f = [(0, 2, 3, 1), (2, 4, 5, 3), (4, 6, 7, 5)]
            m.poly(v, f + [tuple(reversed(x)) for x in f], "noir_moteur")
        # Train principal.
        xg = F.X(13.1)
        barre(m, (xg, sg * 1.35, 1.25), (xg - 0.25, sg * 2.05, 0.45), 0.1, "train", n=6)
        for d in (-0.2, 0.2):
            roue(m, (xg - 0.25, sg * 2.05 + d, 0.45), 0.45, 0.28, q)
        # Stabilisateur en T.
        surface_portante(m, [(Vector((F.X(24.05), 0, 7.35)), 1.95, 0.11, (-1, 0, 0), (0, 0, 1)),
                             (Vector((F.X(24.7), sg * 3.65, 7.42)), 1.05, 0.1, (-1, 0, 0), (0, 0, 1))], q, "rouge_livree", joints=(0.68,))
    # Dérive rouge (bande blanche), arête dorsale.
    def livree_derive(c, k):
        s = F.L / 2 - c.x
        d = (c.z - 3.3) - 1.1 * (s - 21.0)
        return "blanc_avion" if -1.7 < d < -1.0 else "rouge_livree"
    surface_portante(m, [(Vector((F.X(20.4), 0, 3.25)), 4.4, 0.13, (-1, 0, 0), (0, 1, 0)),
                         (Vector((F.X(23.9), 0, 7.45)), 2.2, 0.12, (-1, 0, 0), (0, 1, 0))], q, livree_derive, joints=(0.68,))
    plaque(m, [(F.X(16.8), 3.58), (F.X(20.6), 3.62), (F.X(20.8), 4.4)], 0.2, "rouge_livree")
    # Train avant.
    xn = F.X(2.35)
    barre(m, (xn, 0, 1.15), (xn, 0, 0.32), 0.07, "train", n=6)
    for d in (-0.16, 0.16):
        roue(m, (xn, d, 0.32), 0.32, 0.18, q)
    feu(m, (F.X(12.5), 0, 4.05), 0.08, "feu_rouge", q)
    feu(m, (F.X(12.5), 0, 0.98), 0.08, "feu_rouge", q)
    return m


# ===========================================================================
# Véhicules.
# ===========================================================================
def gyrophare(m, p, q, nom="gyro"):
    cyl(m, p, (p[0], p[1], p[2] + 0.16), 0.09, nom, n=6 if q else 10)


def cabine(m, x0, x1, y, z0, z1, nom, q, vitre=True, inclin=0.25):
    """Cabine de camion avancée (avant vers +X) : caisse chanfreinée, pare-brise,
    vitres latérales, rétroviseurs, calandre, phares."""
    L, H = x1 - x0, z1 - z0
    pts = [(x0, z0), (x1, z0), (x1, z0 + H * 0.55), (x1 - inclin, z1 - 0.05), (x1 - inclin - 0.08, z1), (x0, z1)]
    plaque(m, pts, 2 * y, nom)
    if vitre:
        e = 0.012
        quad_courbe(m, [(x1 + e - 0.02, y - 0.12, z0 + H * 0.58), (x1 + e - 0.02, -y + 0.12, z0 + H * 0.58),
                        (x1 - inclin + e, -y + 0.12, z1 - 0.12), (x1 - inclin + e, y - 0.12, z1 - 0.12)], "vitre_vehicule", 1, 1)
        for s in (1, -1):
            c = [(x1 - 0.12, s * (y + e), z0 + H * 0.56), (x0 + L * 0.35, s * (y + e), z0 + H * 0.56),
                 (x0 + L * 0.35, s * (y + e), z1 - 0.12), (x1 - inclin - 0.05, s * (y + e), z1 - 0.12)]
            quad_courbe(m, c if s < 0 else c[::-1], "vitre_vehicule", 1, 1)
    if not q:
        boite(m, (x1 + 0.03, 0, z0 + 0.25), (0.12, 2 * y + 0.05, 0.3), "gris_fonce")  # pare-chocs
        boite(m, (x1 + 0.01, 0, z0 + H * 0.38), (0.04, 2 * y * 0.55, H * 0.22), "gris_fonce")  # calandre
        for s in (1, -1):
            boite(m, (x1 + 0.02, s * (y - 0.28), z0 + 0.5), (0.04, 0.32, 0.16), "phare")
            barre(m, (x1 - 0.1, s * y, z1 - 0.3), (x1 + 0.1, s * (y + 0.25), z1 - 0.3), 0.025, "noir_mat", n=4)
            boite(m, (x1 + 0.12, s * (y + 0.27), z1 - 0.5), (0.06, 0.18, 0.38), "noir_mat")


def citerne(m, q, longue=True):
    """Avitailleur (camion porteur 3 essieux) ou citerne AVGAS (2 essieux)."""
    L = 10.0 if longue else 7.6
    w = 1.25
    xa = L / 2
    # Châssis, cabine.
    boite(m, (0, 0, 0.88), (L - 0.4, 0.9, 0.28), "noir_mat")
    cabine(m, xa - 2.0, xa, w, 0.75, 3.0, "blanc_vehicule", q)
    boite(m, (xa - 1.0, 0, 0.85), (2.0, 2 * w, 0.2), "rouge_pompier")  # bas de caisse
    # Citerne elliptique à fonds bombés, bandeau, passerelle et garde-corps rabattus.
    x0, x1 = -xa + 0.9, xa - 2.3
    zc, a, b = 2.0, 1.2, 0.95
    k = 10 if q else 24
    anns = []
    for x, sc in ((x0 - 0.25, 0.75), (x0 - 0.1, 0.95), (x0, 1.0), (x1, 1.0), (x1 + 0.1, 0.95), (x1 + 0.25, 0.75)):
        anns.append([Vector((x, a * sc * math.cos(2 * math.pi * i / k), zc + b * sc * math.sin(2 * math.pi * i / k))) for i in range(k)])
    loft(m, anns, lambda c, i: "rouge_pompier" if abs(c.z - zc) < 0.22 and abs(c.y) > 0.9 else "blanc_vehicule", bouts=True)
    if not q:
        boite(m, ((x0 + x1) / 2, 0, zc + b + 0.04), (x1 - x0, 0.6, 0.06), "alu")
        for y in (-0.42, 0.42):
            barre(m, (x0 + 0.3, y, zc + b + 0.12), (x1 - 0.3, y, zc + b + 0.12), 0.025, "jaune_service")
        for i in range(3 if longue else 2):
            cyl(m, (x0 + 1.2 + i * 2.2, 0, zc + b - 0.05), (x0 + 1.2 + i * 2.2, 0, zc + b + 0.08), 0.28, "alu", n=10)
        # Échelle arrière, armoire de pompage, enrouleurs, extincteurs.
        for y in (-0.25, 0.25):
            barre(m, (-xa + 0.35, y, 0.6), (-xa + 0.55, y, zc + b), 0.025, "alu")
        for z in range(1, 8):
            barre(m, (-xa + 0.35 + 0.2 * z / 8, -0.25, 0.6 + z * 0.33), (-xa + 0.35 + 0.2 * z / 8, 0.25, 0.6 + z * 0.33), 0.018, "alu")
        boite(m, (-xa + 0.5, 0, 1.25), (0.6, 2.3, 1.0), "alu")
        for s in (1, -1):
            cyl(m, (-xa + 0.5, s * 0.55, 1.4), (-xa + 0.5, s * 1.1, 1.4), 0.35, "rouge_pompier", n=14, nom_capot="gris_fonce")
            cyl(m, (x0 + 0.5, s * (w - 0.05), 0.75), (x0 + 0.95, s * (w - 0.05), 0.75), 0.11, "rouge_pompier", n=8)
            boite(m, (0, s * w, 0.95), (L - 2.6, 0.04, 0.12), "reflechissant")
            boite(m, (-xa + 0.25, s * 0.9, 0.85), (0.05, 0.2, 0.12), "feu_arriere")
    gyrophare(m, (xa - 1.0, 0, 3.0), q)
    # Roues : avant simples, arrière jumelées.
    r = 0.52
    essieux = [xa - 1.1, -xa + 2.2, -xa + 3.5] if longue else [xa - 1.1, -xa + 2.1]
    for i, x in enumerate(essieux):
        for s in (1, -1):
            if i == 0:
                roue(m, (x, s * (w - 0.2), r), r, 0.32, q)
            else:
                roue(m, (x, s * (w - 0.4), r), r, 0.3, q)
                roue(m, (x, s * (w - 0.08), r), r, 0.3, q)
            if not q and i > 0:
                boite(m, (x, s * (w - 0.2), 2 * r + 0.08), (1.25, 0.65, 0.05), "noir_mat")
    return m


def tracteur_repoussage(q):
    """Tracteur de repoussage conventionnel : caisse très basse, cabine latérale."""
    m = Modele("tracteur_repoussage")
    L, w = 6.2, 1.35
    plaque(m, [(-3.1, 0.45), (3.1, 0.45), (3.1, 0.95), (2.75, 1.45), (-2.75, 1.45), (-3.1, 1.1)], 2 * w, "jaune_service")
    boite(m, (0, 0, 1.48), (5.4, 2.4, 0.06), "gris_fonce")  # tôles de dessus
    # Cabine décalée à gauche, vitrée, toit.
    cx, cy = 0.6, 0.55
    boite(m, (cx, cy, 1.95), (1.5, 1.2, 0.95), "vitre_vehicule")
    boite(m, (cx, cy, 2.46), (1.62, 1.32, 0.08), "jaune_service")
    for dx in (-0.73, 0.73):
        for dy in (-0.58, 0.58):
            boite(m, (cx + dx, cy + dy, 1.95), (0.06, 0.06, 0.95), "jaune_service")
    gyrophare(m, (cx, cy, 2.5), q)
    boite(m, (3.15, 0, 0.75), (0.15, 2.4, 0.45), "noir_mat")  # pare-chocs
    boite(m, (-3.15, 0, 0.75), (0.15, 2.4, 0.45), "noir_mat")
    if not q:
        boite(m, (3.25, 0, 0.62), (0.2, 0.25, 0.18), "alu")  # crochet
        boite(m, (-3.25, 0, 0.62), (0.2, 0.25, 0.18), "alu")
        for s in (1, -1):
            boite(m, (3.12, s * 0.95, 1.05), (0.05, 0.25, 0.12), "phare")
            boite(m, (-3.12, s * 0.95, 1.05), (0.05, 0.2, 0.1), "feu_arriere")
            boite(m, (0, s * w, 0.62), (5.6, 0.03, 0.1), "noir_mat")
        for x in (-1.6, -0.9):
            boite(m, (x, -0.5, 1.53), (0.5, 0.9, 0.04), "gris_fonce")
    for x in (2.0, -2.0):
        for s in (1, -1):
            roue(m, (x, s * 1.05, 0.55), 0.55, 0.5, q)
    return m


def barre_remorquage(q):
    """Barre de tractage en A, du crochet du tracteur à la roulette avant (5 m, axe X)."""
    m = Modele("barre_remorquage")
    barre(m, (-2.5, 0, 0.55), (0.8, 0, 0.42), 0.06, "jaune_service")
    for s in (1, -1):
        barre(m, (0.8, 0, 0.42), (2.4, s * 0.32, 0.38), 0.05, "jaune_service")
    barre(m, (2.4, -0.4, 0.38), (2.4, 0.4, 0.38), 0.04, "alu")
    if not q:
        for s in (1, -1):
            roue(m, (0.9, s * 0.35, 0.18), 0.18, 0.1, q)
        cyl(m, (-0.2, 0, 0.5), (0.4, 0, 0.47), 0.1, "noir_mat", n=8)
    return m


def tapis_bagages(q):
    """Tapis à bagages automoteur : châssis bas, tapis incliné à mains courantes."""
    m = Modele("tapis_bagages")
    plaque(m, [(-3.6, 0.35), (3.6, 0.35), (3.6, 0.75), (-3.6, 0.75)], 1.9, "blanc_vehicule")
    # Poste de conduite (arrière gauche), siège, volant, toit.
    boite(m, (-2.3, 0.55, 1.1), (1.0, 0.75, 0.7), "blanc_vehicule")
    boite(m, (-2.4, 0.55, 1.55), (0.5, 0.5, 0.15), "noir_mat")
    if not q:
        barre(m, (-1.9, 0.55, 1.4), (-1.75, 0.55, 1.75), 0.02, "noir_mat")
        cyl(m, (-1.78, 0.4, 1.75), (-1.75, 0.7, 1.78), 0.16, "noir_mat", n=10, capots=False)
        for x in (-2.8, -1.8):
            barre(m, (x, 0.9, 0.75), (x, 0.9, 2.3), 0.03, "jaune_service")
        boite(m, (-2.3, 0.65, 2.32), (1.15, 0.6, 0.05), "jaune_service")
    # Tapis : poutre inclinée (de 0,9 m à 2,4 m), bande noire, rouleaux, mains courantes.
    a = math.atan2(1.5, 7.4)
    T = tr(0.1, -0.15, 1.65, ry=-a)
    boite(m, (0, 0, 0), (7.6, 0.85, 0.22), "blanc_vehicule", T=T)
    boite(m, (0, 0, 0.12), (7.5, 0.7, 0.03), "tapis", T=T)
    if not q:
        for x in (-3.8, 3.8):
            cyl(m, (x, -0.35, 0.0), (x, 0.35, 0.0), 0.12, "noir_mat", n=10)
        for s in (1, -1):
            for x in (-0.5, 1.5, 3.3):
                m.T = T
                barre(m, (x, s * 0.42, 0.1), (x, s * 0.42, 0.75), 0.02, "jaune_service")
                m.T = Matrix.Identity(4)
            m.T = T
            barre(m, (-0.5, s * 0.42, 0.75), (3.3, s * 0.42, 0.75), 0.02, "jaune_service")
            m.T = Matrix.Identity(4)
        boite(m, (3.85, 0, 0.02), (0.15, 0.95, 0.25), "noir_mat", T=T)  # butoir caoutchouc
        # Vérins de levage.
        barre(m, (1.6, -0.15, 0.75), (2.2, -0.15, 1.9), 0.06, "alu")
        barre(m, (-1.2, -0.15, 0.75), (-1.0, -0.15, 1.35), 0.06, "alu")
    gyrophare(m, (-2.3, 0.65, 2.36) if not q else (-2.4, 0.55, 1.62), q)
    for x in (2.6, -2.6):
        for s in (1, -1):
            roue(m, (x, s * 0.95, 0.35), 0.35, 0.25, q)
    return m


def tracteur_bagages(q):
    m = Modele("tracteur_bagages")
    plaque(m, [(-1.5, 0.35), (1.5, 0.35), (1.5, 0.95), (1.1, 1.2), (0.3, 1.2), (0.3, 0.85), (-1.5, 0.85)], 1.3, "jaune_service")
    boite(m, (-0.5, 0, 0.95), (0.5, 0.6, 0.12), "noir_mat")
    boite(m, (-0.78, 0, 1.25), (0.1, 0.6, 0.55), "noir_mat")
    for x in (-1.1, 0.25):
        for s in (1, -1):
            barre(m, (x, s * 0.6, 0.85), (x, s * 0.6, 2.05), 0.035, "jaune_service")
    boite(m, (-0.42, 0, 2.08), (1.5, 1.3, 0.06), "jaune_service")
    if not q:
        quad_courbe(m, [(0.25, 0.6, 1.25), (0.25, -0.6, 1.25), (0.25, -0.6, 2.0), (0.25, 0.6, 2.0)], "vitre_vehicule", 1, 1)
        barre(m, (0.2, 0, 1.0), (-0.1, 0, 1.4), 0.025, "noir_mat")
        cyl(m, (-0.12, 0, 1.42), (-0.15, 0, 1.45), 0.17, "noir_mat", n=10, capots=False)
        boite(m, (-1.6, 0, 0.45), (0.25, 0.2, 0.12), "alu")
        for s in (1, -1):
            boite(m, (1.51, s * 0.45, 0.85), (0.03, 0.18, 0.1), "phare")
    gyrophare(m, (-0.42, 0, 2.11), q)
    for x in (0.9, -0.9):
        for s in (1, -1):
            roue(m, (x, s * 0.58, 0.32), 0.32, 0.25, q)
    return m


def chariot_bagages(q, nom_bache="bleu_bache"):
    m = Modele("chariot_bagages")
    boite(m, (0, 0, 0.55), (3.0, 1.5, 0.1), "alu")
    for x in (-1.45, 1.45):
        for s in (1, -1):
            barre(m, (x, s * 0.72, 0.6), (x, s * 0.72, 2.0), 0.03, "gris_fonce")
    boite(m, (0, 0, 2.02), (3.05, 1.55, 0.05), nom_bache)
    # Bâches latérales roulées à moitié, bagages.
    for s in (1, -1):
        boite(m, (0, s * 0.74, 1.75), (2.95, 0.03, 0.5), nom_bache)
    if not q:
        for s in (1, -1):
            cyl(m, (-1.45, s * 0.74, 1.47), (1.45, s * 0.74, 1.47), 0.07, nom_bache, n=8)
        couleurs = ["noir_mat", "bleu_vehicule", "rouge_pompier", "gris_fonce", "vert_bache"]
        k = 0
        for x in (-1.0, -0.2, 0.6, 1.2):
            for y in (-0.35, 0.35):
                h = 0.35 + 0.15 * ((k * 7) % 3)
                boite(m, (x + 0.05 * (k % 3), y, 0.6 + h / 2), (0.65, 0.48, h), couleurs[k % len(couleurs)], rz=0.08 * (k % 3 - 1))
                k += 1
        barre(m, (1.5, 0, 0.45), (2.4, 0, 0.35), 0.03, "gris_fonce")
        barre(m, (-1.55, 0, 0.45), (-1.7, 0, 0.45), 0.04, "gris_fonce")
    for x in (1.1, -1.1):
        for s in (1, -1):
            roue(m, (x, s * 0.6, 0.22), 0.22, 0.14, q)
    return m


def bus_piste(q):
    """Bus de piste surbaissé (14 m × 3 m) : grandes baies, portes doubles des deux côtés."""
    m = Modele("bus_piste")
    L, w, H = 14.0, 1.5, 3.0
    k = 3 if q else 5
    # Section : caisse à angles arrondis (haut), jupe droite.
    def section(x, sc=1.0):
        pts = []
        for i in range(k + 1):
            a = math.pi / 2 * i / k
            pts.append((w - 0.3 + 0.3 * math.cos(a), H - 0.3 + 0.3 * math.sin(a)))
        pts = [(w, 0.35)] + pts
        ring = pts + [(-y, z) for y, z in reversed(pts)]
        return [Vector((x, y * sc, z)) for y, z in ring]
    anns = [section(-L / 2 + 0.02, 0.97), section(-L / 2 + 0.15)] + [section(x) for x in (-4.0, 0.0, 4.0)] + [section(L / 2 - 0.15), section(L / 2 - 0.02, 0.97)]
    loft(m, anns, lambda c, i: "bleu_vehicule" if c.z < 0.9 else "blanc_vehicule", bouts=True)
    e = 0.015
    # Baies vitrées latérales et portes (3 par côté), pare-brise, lunette.
    for s in (1, -1):
        y = s * (w + e)
        ok = [(-6.5, -4.6), (-3.2, -1.0), (0.6, 2.8), (4.4, 6.3)]
        for x0, x1 in ok:
            c = [(x0, y, 1.25), (x1, y, 1.25), (x1, y, 2.55), (x0, y, 2.55)]
            quad_courbe(m, c if s > 0 else c[::-1], "vitre_vehicule", 1, 1)
        for x0, x1 in ((-4.5, -3.3), (-0.9, 0.5), (2.9, 4.3)):
            c = [(x0, y, 0.38), (x1, y, 0.38), (x1, y, 2.6), (x0, y, 2.6)]
            quad_courbe(m, c if s > 0 else c[::-1], "vitre_vehicule", 1, 1)
            if not q:
                c = [((x0 + x1) / 2 - 0.02, y * 1.002, 0.38), ((x0 + x1) / 2 + 0.02, y * 1.002, 0.38), ((x0 + x1) / 2 + 0.02, y * 1.002, 2.6), ((x0 + x1) / 2 - 0.02, y * 1.002, 2.6)]
                quad_courbe(m, c if s > 0 else c[::-1], "gris_fonce", 1, 1)
    for sx in (1, -1):
        x = sx * (L / 2 + e)
        c = [(x, -1.3, 1.1), (x, 1.3, 1.1), (x, 1.3, 2.75), (x, -1.3, 2.75)]
        quad_courbe(m, c if sx > 0 else c[::-1], "vitre_vehicule", 1, 1)
        if not q:
            for s in (1, -1):
                boite(m, (sx * (L / 2 + 0.01), s * 1.15, 0.65), (0.04, 0.35, 0.15), "phare" if sx > 0 else "feu_arriere")
            boite(m, (sx * (L / 2 + 0.03), 0, 0.42), (0.1, 2.9, 0.18), "gris_fonce")
    if not q:
        boite(m, (-3.0, 0, H + 0.15), (3.0, 1.8, 0.3), "blanc_vehicule", chanfrein=0.2)  # climatisation
        boite(m, (3.5, 0, H + 0.1), (1.6, 1.4, 0.2), "blanc_vehicule", chanfrein=0.15)
    gyrophare(m, (L / 2 - 0.6, 0, H), q)
    for x in (L / 2 - 2.6, -L / 2 + 3.0):
        for s in (1, -1):
            roue(m, (x, s * (w - 0.22), 0.48), 0.48, 0.32, q)
    return m


def follow_me(q):
    """Voiture « follow-me » (pick-up), damier jaune et noir sur le toit, rampe lumineuse."""
    m = Modele("follow_me")
    w = 0.92
    plaque(m, [(-2.65, 0.4), (2.6, 0.4), (2.65, 0.75), (2.45, 1.05), (0.95, 1.15), (0.2, 1.75), (-0.9, 1.78), (-1.05, 1.15),
               (-2.65, 1.15), (-2.7, 0.75)], 2 * w, "jaune_service")
    e = 0.012
    quad_courbe(m, [(0.95 + e, w - 0.08, 1.17), (0.95 + e, -w + 0.08, 1.17), (0.22 + e, -w + 0.12, 1.72), (0.22 + e, w - 0.12, 1.72)], "vitre_vehicule", 1, 1)
    for s in (1, -1):
        c = [(0.85, s * (w + e), 1.2), (-0.95, s * (w + e), 1.2), (-0.88, s * (w + e), 1.7), (0.22, s * (w + e), 1.7)]
        quad_courbe(m, c if s < 0 else c[::-1], "vitre_vehicule", 1, 1)
        boite(m, (0, s * (w + 0.005), 0.72), (5.0, 0.02, 0.18), "noir_mat")
        if not q:
            boite(m, (2.64, s * 0.62, 0.88), (0.04, 0.3, 0.12), "phare")
            boite(m, (-2.69, s * 0.7, 0.95), (0.04, 0.15, 0.25), "feu_arriere")
            boite(m, (0.9, s * (w + 0.12), 1.3), (0.06, 0.15, 0.12), "noir_mat")
    # Benne ouverte (creux sombre).
    boite(m, (-1.85, 0, 1.13), (1.5, 2 * w - 0.2, 0.04), "noir_mat")
    boite(m, (2.67, 0, 0.55), (0.1, 2 * w, 0.22), "noir_mat")
    # Panneau damier au-dessus de la cabine et rampe de gyrophares.
    barre(m, (-0.35, -0.6, 1.78), (-0.35, -0.6, 1.95), 0.025, "noir_mat")
    barre(m, (-0.35, 0.6, 1.78), (-0.35, 0.6, 1.95), 0.025, "noir_mat")
    for i in range(6):
        for j in range(2):
            nom = "noir_mat" if (i + j) % 2 else "jaune_service"
            boite(m, (-0.35, -0.75 + i * 0.3, 2.05 + j * 0.22), (0.05, 0.3, 0.22), nom)
    boite(m, (0.05, 0, 1.82), (0.25, 1.3, 0.1), "noir_mat")
    for y in (-0.45, 0.0, 0.45):
        boite(m, (0.05, y, 1.9), (0.2, 0.3, 0.1), "gyro")
    for x in (1.6, -1.75):
        for s in (1, -1):
            roue(m, (x, s * (w - 0.12), 0.38), 0.38, 0.26, q)
    return m


def pompiers(q):
    """Véhicule incendie d'aérodrome 6×6 : cabine avancée panoramique, coffres à
    rideaux, canon de toit et canon de pare-chocs, rampes lumineuses."""
    m = Modele("pompiers")
    L, w = 11.4, 1.5
    xa = L / 2
    # Cabine panoramique.
    cabine(m, xa - 2.4, xa, w, 0.9, 3.35, "rouge_pompier", q, inclin=0.6)
    # Caisse : coffres latéraux, citerne au-dessus.
    boite(m, (-1.2, 0, 2.05), (L - 2.6, 2 * w, 2.3), "rouge_pompier")
    boite(m, (-1.2, 0, 3.28), (L - 2.8, 2 * w - 0.25, 0.18), "gris_fonce")
    for s in (1, -1):
        boite(m, (0, s * (w + 0.01), 1.3), (L - 0.2, 0.02, 0.16), "reflechissant")
        if not q:
            for x0 in (-6.0, -3.6, -1.2):
                for i in range(12):  # rideaux à lames
                    boite(m, (x0 + 1.95 + 0.0, s * (w + 0.012), 1.55 + i * 0.12), (2.1, 0.01, 0.04), "alu")
            boite(m, (-1.2, s * (w + 0.02), 3.05), (L - 2.8, 0.04, 0.08), "alu")
    boite(m, (-xa + 0.1, 0, 2.05), (0.2, 2 * w, 2.3), "rouge_pompier")
    # Canon de toit, canon de pare-chocs.
    cyl(m, (xa - 2.9, 0, 3.35), (xa - 2.9, 0, 3.75), 0.15, "alu", n=10)
    barre(m, (xa - 2.9, 0, 3.75), (xa - 1.4, 0, 3.95), 0.08, "chrome", n=8)
    cyl(m, (xa + 0.1, 0, 0.75), (xa + 0.1, 0, 1.0), 0.1, "alu", n=8)
    barre(m, (xa + 0.1, 0, 1.0), (xa + 0.8, 0, 1.0), 0.05, "chrome", n=6)
    # Rampes lumineuses.
    for y in (-0.9, -0.3, 0.3, 0.9):
        boite(m, (xa - 0.55, y, 3.42), (0.25, 0.35, 0.12), "gyro" if abs(y) > 0.5 else "gyro_bleu")
    if not q:
        for x in (-xa + 0.3, -3.0):
            for s in (1, -1):
                gyrophare(m, (x, s * 1.2, 3.37), q)
        # Échelle arrière, main courante de toit.
        for y in (-0.3, 0.3):
            barre(m, (-xa - 0.05, y, 0.7), (-xa - 0.05, y, 3.3), 0.025, "alu")
        for z in range(1, 9):
            barre(m, (-xa - 0.05, -0.3, 0.7 + z * 0.29), (-xa - 0.05, 0.3, 0.7 + z * 0.29), 0.018, "alu")
    r = 0.68
    for x in (xa - 1.25, -1.3, -3.2):
        for s in (1, -1):
            roue(m, (x, s * (w - 0.25), r), r, 0.48, q)
    return m


def gpu(q):
    """Groupe électrogène de parc tracté : caisson à persiennes, timon, câble."""
    m = Modele("gpu")
    boite(m, (0, 0, 1.15), (2.4, 1.4, 1.3), "blanc_vehicule", chanfrein=0.06)
    boite(m, (0, 0, 1.83), (2.45, 1.45, 0.06), "gris_fonce")
    boite(m, (0, 0, 0.45), (2.3, 1.0, 0.15), "gris_fonce")
    if not q:
        for s in (1, -1):
            for i in range(7):
                boite(m, (-0.55, s * 0.705, 0.75 + i * 0.12), (0.9, 0.02, 0.04), "gris_fonce")
            boite(m, (0.65, s * 0.705, 1.15), (0.9, 0.015, 1.0), "jaune_service")
        boite(m, (1.21, 0, 1.4), (0.02, 0.6, 0.4), "noir_mat")  # pupitre
        # Câble 400 Hz enroulé et prise.
        tour(m, [(0, 0.3), (0.12, 0.3), (0.12, 0.22), (0, 0.22)], (-1.22, 0, 1.15), (-1, 0, 0), 12, "noir_mat")
        barre(m, (-1.22, 0.1, 0.85), (-1.5, 0.4, 0.05), 0.035, "noir_mat")
    barre(m, (1.2, 0, 0.45), (2.3, 0, 0.35), 0.04, "jaune_service")
    for x in (0.8, -0.8):
        for s in (1, -1):
            roue(m, (x, s * 0.62, 0.3), 0.3, 0.2, q)
    return m


MODELES = {
    "moyen_courrier": moyen_courrier,
    "regional": regional,
    "avitailleur": lambda q: citerne(Modele("avitailleur"), q, True),
    "citerne_avgas": lambda q: citerne(Modele("citerne_avgas"), q, False),
    "tracteur_repoussage": tracteur_repoussage,
    "barre_remorquage": barre_remorquage,
    "tapis_bagages": tapis_bagages,
    "tracteur_bagages": tracteur_bagages,
    "chariot_bagages": chariot_bagages,
    "bus_piste": bus_piste,
    "follow_me": follow_me,
    "pompiers": pompiers,
    "gpu": gpu,
}


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _MATS.clear()
    os.makedirs(os.path.dirname(SORTIE), exist_ok=True)
    for nom, f in MODELES.items():
        for q in (0, 1):
            m = f(q)
            ob = m.objet(f"{nom}.lod{q}")
            ob.location.x += 0 if q == 0 else 0  # même origine pour les deux niveaux
            print(f"{nom}.lod{q} : {len(m.f)} faces, {sum(len(x) - 2 for x in m.f)} triangles")
    bpy.ops.object.select_all(action="SELECT")
    path = os.path.normpath(SORTIE)
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
    print(f"aire : {path} ({os.path.getsize(path) // 1024} Ko)")


main()
