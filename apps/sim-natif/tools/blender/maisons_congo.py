"""Kit de maisons « type Congo » construites par programme (sans IA, sans photo).

    blender -b --factory-startup --python tools/blender/maisons_congo.py

Entrée : assets/maisons/atlas_congo.png + .json (tools/atlas_maisons.py).
Sortie : assets/maisons/congo.glb — maillages « maison_k » et « immeuble_k »
(+ « _moyen », « _loin »), un seul matériau (l'atlas) pour tout le kit : le jeu
regroupe les instances. Dimensions RÉELLES en mètres (X = grand côté, Y glTF =
haut, base à 0) : crates/sim-bevy/src/maisons.rs choisit le modèle le plus
proche en longueur, largeur ET hauteur, puis l'étire légèrement à l'emprise.

Types observés dans les quartiers de Brazzaville et des villes de l'intérieur :
- case en appentis (toit d'une pente), maison à deux pans, maison à quatre
  pans avec véranda à poteaux, maison à acrotère (toit caché), boutique à
  rideau métallique, maison en parpaing brut ;
- villa R+1 à balcon en claustra, maison à étage inachevée (poteaux et fers
  en attente) ;
- petits immeubles R+2 à R+5 à toit-terrasse, balcons, boutiques au rez-de-chaussée,
  réservoirs d'eau noirs sur le toit.
"""

import json
import math
import os
import random

import bmesh
import bpy

RACINE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DOSSIER = os.path.join(RACINE, "assets", "maisons")
ATLAS = json.load(open(os.path.join(DOSSIER, "atlas_congo.json")))
N = ATLAS["cases"]
ROLES = ATLAS["roles"]
MARGE = 3.0 / ATLAS["case_px"]  # retrait des UV dans la case (pas de bavure entre cases)
CREPIS = ["blanc", "creme", "jaune", "bleu", "rose", "vert", "ciment"]
TOLES = ["galva", "rouille", "rouille_mixte", "rouge", "bleu", "vert", "brun", "galva", "rouille"]
ETAGE = 3.0      # hauteur d'un niveau (m)
CASE_MUR = 3.0   # largeur couverte par une case de mur (m)
CASE_TOIT = 2.0  # côté couvert par une case de tôle (m)


def uv_case(role, u, v):
    """UV (u, v ∈ [0, 1] dans la case, v = 0 en bas) → UV de l'atlas (v glTF vers le bas)."""
    r, c = ROLES[role]
    u = MARGE + u * (1 - 2 * MARGE)
    v = MARGE + v * (1 - 2 * MARGE)
    return ((c + u) / N, 1.0 - (r + 1 - v) / N)


class Maillage:
    def __init__(self):
        self.bm = bmesh.new()
        self.uv = self.bm.loops.layers.uv.new("UVMap")

    def quad(self, pts, role, uvs=None):
        """Quadrilatère (ou polygone) avec UV dans la case `role` (uvs ∈ [0,1]²)."""
        vs = [self.bm.verts.new(p) for p in pts]
        try:
            f = self.bm.faces.new(vs)
        except ValueError:
            return
        uvs = uvs or [(0, 0), (1, 0), (1, 1), (0, 1)]
        for loop, (u, v) in zip(f.loops, uvs):
            loop[self.uv].uv = uv_case(role, u, v)

    def mur(self, a, b, z0, z1, roles):
        """Mur vertical de a à b (x, y), extérieur à DROITE du sens a→b, découpé
        en segments d'environ CASE_MUR m ; `roles` = rôle de chaque segment
        (ou fonction i, n → rôle)."""
        dx, dy = b[0] - a[0], b[1] - a[1]
        L = math.hypot(dx, dy)
        n = max(1, round(L / CASE_MUR))
        for i in range(n):
            t0, t1 = i / n, (i + 1) / n
            p0 = (a[0] + dx * t0, a[1] + dy * t0)
            p1 = (a[0] + dx * t1, a[1] + dy * t1)
            role = roles(i, n) if callable(roles) else roles
            hv = (z1 - z0) / ETAGE
            self.quad([(p0[0], p0[1], z0), (p1[0], p1[1], z0), (p1[0], p1[1], z1), (p0[0], p0[1], z1)], role,
                      [(0, 0), (1, 0), (1, min(hv, 1)), (0, min(hv, 1))])

    def pignon(self, a, b, z0, zh, role):
        """Triangle de pignon au-dessus d'un mur a→b (sommet au milieu, à zh)."""
        m = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
        self.quad([(a[0], a[1], z0), (b[0], b[1], z0), (m[0], m[1], zh)], role, [(0, 0.5), (1, 0.5), (0.5, 1)])

    def pan(self, p0, p1, p2, p3, role):
        """Pan de toit (quadrilatère p0 p1 p2 p3, p0→p1 = bas du pan), découpé
        en carreaux de CASE_TOIT m pour garder l'échelle des ondes."""
        L = math.dist(p0, p1)
        H = math.dist(p0, p3)
        nu, nv = max(1, round(L / CASE_TOIT)), max(1, round(H / CASE_TOIT))

        def lerp(a, b, t):
            return tuple(a[k] + (b[k] - a[k]) * t for k in range(3))

        for i in range(nu):
            for j in range(nv):
                u0, u1, v0, v1 = i / nu, (i + 1) / nu, j / nv, (j + 1) / nv
                q = []
                for (u, v) in ((u0, v0), (u1, v0), (u1, v1), (u0, v1)):
                    bas = lerp(p0, p1, u)
                    haut = lerp(p3, p2, u)
                    q.append(lerp(bas, haut, v))
                self.quad(q, role)

    def tri_pan(self, p0, p1, p2, role):
        self.quad([p0, p1, p2], role, [(0, 0), (1, 0), (0.5, 1)])

    def boite(self, x0, y0, x1, y1, z0, z1, role, dessus=None, dessous=False):
        self.mur((x0, y0), (x1, y0), z0, z1, role)
        self.mur((x1, y0), (x1, y1), z0, z1, role)
        self.mur((x1, y1), (x0, y1), z0, z1, role)
        self.mur((x0, y1), (x0, y0), z0, z1, role)
        if dessus:
            self.quad([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], dessus)
        if dessous:
            self.quad([(x0, y1, z0), (x1, y1, z0), (x1, y0, z0), (x0, y0, z0)], dessous)

    def cylindre(self, x, y, z0, z1, r, role, n=8):
        for i in range(n):
            a0, a1 = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
            p0 = (x + r * math.cos(a0), y + r * math.sin(a0))
            p1 = (x + r * math.cos(a1), y + r * math.sin(a1))
            self.quad([(p0[0], p0[1], z0), (p1[0], p1[1], z0), (p1[0], p1[1], z1), (p0[0], p0[1], z1)], role,
                      [(i / n, 0), ((i + 1) / n, 0), ((i + 1) / n, 1), (i / n, 1)])
        self.quad([(x + r * math.cos(2 * math.pi * i / n), y + r * math.sin(2 * math.pi * i / n), z1) for i in range(n)],
                  role, [(0.5 + 0.5 * math.cos(2 * math.pi * i / n), 0.5 + 0.5 * math.sin(2 * math.pi * i / n)) for i in range(n)])

    def objet(self, nom, mat):
        me = bpy.data.meshes.new(nom)
        self.bm.to_mesh(me)
        self.bm.free()
        me.materials.append(mat)
        o = bpy.data.objects.new(nom, me)
        bpy.context.scene.collection.objects.link(o)
        return o


# ---------------------------------------------------------------------------
# Éléments
# ---------------------------------------------------------------------------
def murs_niveau(m, x0, y0, x1, y1, z0, z1, crepi, rdc=True, boutique=False, balcon_avant=False, rng=None):
    """Quatre murs d'un niveau ; façade avant = côté y0 (sud, regarde −Y)."""
    def avant(i, n):
        if boutique and rdc:
            return "rideau" if i % 2 == 0 or n == 1 else f"porte_{crepi}"
        if balcon_avant:
            return f"balcon_{crepi}" if i % 2 == 0 else f"fenetre_{crepi}"
        if rdc and i == n // 2:
            return f"porte_{crepi}"
        return f"fenetre_{crepi}"

    def cote(i, n):
        return f"fenetre_{crepi}" if (n > 1 and i % 2 == 0) or (n == 1 and rng.random() < 0.6) else f"mur_{crepi}"

    def arriere(i, n):
        if rdc and n >= 3 and i == 0:
            return f"porte_{crepi}"
        return f"fenetre_{crepi}" if i % 2 == 1 or n == 1 else f"mur_{crepi}"

    m.mur((x0, y0), (x1, y0), z0, z1, avant)
    m.mur((x1, y0), (x1, y1), z0, z1, cote)
    m.mur((x1, y1), (x0, y1), z0, z1, arriere)
    m.mur((x0, y1), (x0, y0), z0, z1, cote)


def toit_appentis(m, x0, y0, x1, y1, z, tole, crepi, deb=0.4, pente=8):
    """Une pente, haut à l'arrière (y1) ; triangles de mur sur les côtés."""
    dz = (y1 - y0) * math.tan(math.radians(pente))
    za, zb = z + 0.15, z + 0.15 + dz
    m.mur((x1, y0), (x1, y1), z, z + 0.15, f"mur_{crepi}")
    m.mur((x0, y1), (x0, y0), z, z + 0.15, f"mur_{crepi}")
    m.quad([(x1, y0, za), (x1, y1, zb), (x1, y1, za)], f"mur_{crepi}", [(0, 0), (1, 0.3), (1, 0)])
    m.quad([(x0, y1, zb), (x0, y0, za), (x0, y1, za)], f"mur_{crepi}", [(1, 0.3), (0, 0), (1, 0)])
    m.mur((x1, y1), (x0, y1), za, zb, f"mur_{crepi}")
    k = math.tan(math.radians(pente))
    p0 = (x0 - deb, y0 - deb, za - deb * k)
    p1 = (x1 + deb, y0 - deb, za - deb * k)
    p2 = (x1 + deb, y1 + deb, zb + deb * k)
    p3 = (x0 - deb, y1 + deb, zb + deb * k)
    m.pan(p0, p1, p2, p3, f"toit_{tole}")
    m.quad([p3, p2, p1, p0], "sous_face")  # dessous visible depuis la rue
    return zb + deb * k


def toit_deux_pans(m, x0, y0, x1, y1, z, tole, crepi, deb=0.45, pente=14):
    """Faîtage le long de X ; pignons sur les petits côtés."""
    yc = (y0 + y1) / 2
    k = math.tan(math.radians(pente))
    zf = z + (yc - y0) * k
    m.pignon((x1, y0), (x1, y1), z, zf, f"mur_{crepi}")
    m.pignon((x0, y1), (x0, y0), z, zf, f"mur_{crepi}")
    a = (x0 - deb, y0 - deb, z - deb * k)
    b = (x1 + deb, y0 - deb, z - deb * k)
    fa, fb = (x0 - deb, yc, zf), (x1 + deb, yc, zf)
    m.pan(a, b, fb, fa, f"toit_{tole}")
    m.quad([fa, fb, b, a], "sous_face")
    c = (x1 + deb, y1 + deb, z - deb * k)
    d = (x0 - deb, y1 + deb, z - deb * k)
    m.pan(c, d, fa, fb, f"toit_{tole}")
    m.quad([fb, fa, d, c], "sous_face")
    return zf


def toit_quatre_pans(m, x0, y0, x1, y1, z, tole, deb=0.5, pente=18):
    k = math.tan(math.radians(pente))
    X0, Y0, X1, Y1 = x0 - deb, y0 - deb, x1 + deb, y1 + deb
    zb = z - deb * k
    W = Y1 - Y0
    L = X1 - X0
    h = min(W, L) / 2 * k
    zf = zb + h
    if L >= W:
        f0, f1 = (X0 + W / 2, (Y0 + Y1) / 2, zf), (X1 - W / 2, (Y0 + Y1) / 2, zf)
    else:
        f0, f1 = ((X0 + X1) / 2, Y0 + L / 2, zf), ((X0 + X1) / 2, Y1 - L / 2, zf)
    c00, c10, c11, c01 = (X0, Y0, zb), (X1, Y0, zb), (X1, Y1, zb), (X0, Y1, zb)
    if L >= W:
        m.pan(c00, c10, f1, f0, f"toit_{tole}")
        m.pan(c11, c01, f0, f1, f"toit_{tole}")
        m.tri_pan(c10, c11, f1, f"toit_{tole}")
        m.tri_pan(c01, c00, f0, f"toit_{tole}")
    else:
        m.pan(c10, c11, f1, f0, f"toit_{tole}")
        m.pan(c01, c00, f0, f1, f"toit_{tole}")
        m.tri_pan(c00, c10, f0, f"toit_{tole}")
        m.tri_pan(c11, c01, f1, f"toit_{tole}")
    m.quad([c01, c11, c10, c00], "sous_face")
    return zf


def toit_terrasse(m, x0, y0, x1, y1, z, crepi, acrotere=0.7, citernes=1, rng=None, tole=None):
    """Dalle + acrotère ; tôle peu pentue cachée derrière (maisons) ou citernes (immeubles)."""
    e = 0.15
    m.mur((x0, y0), (x1, y0), z, z + acrotere, f"mur_{crepi}")
    m.mur((x1, y0), (x1, y1), z, z + acrotere, f"mur_{crepi}")
    m.mur((x1, y1), (x0, y1), z, z + acrotere, f"mur_{crepi}")
    m.mur((x0, y1), (x0, y0), z, z + acrotere, f"mur_{crepi}")
    # Faces intérieures de l'acrotère.
    m.mur((x1 - e, y0 + e), (x0 + e, y0 + e), z, z + acrotere, "dalle")
    m.mur((x0 + e, y1 - e), (x1 - e, y1 - e), z, z + acrotere, "dalle")
    m.mur((x0 + e, y0 + e), (x0 + e, y1 - e), z, z + acrotere, "dalle")
    m.mur((x1 - e, y1 - e), (x1 - e, y0 + e), z, z + acrotere, "dalle")
    zt = z + acrotere
    for (a, b) in (((x0, y0), (x1, y0 + e)), ((x0, y1 - e), (x1, y1)), ((x0, y0), (x0 + e, y1)), ((x1 - e, y0), (x1, y1))):
        m.quad([(a[0], a[1], zt), (b[0], a[1], zt), (b[0], b[1], zt), (a[0], b[1], zt)], "dalle")
    if tole:
        k = math.tan(math.radians(5))
        m.pan((x0 + e, y0 + e, z + 0.1), (x1 - e, y0 + e, z + 0.1),
              (x1 - e, y1 - e, z + 0.1 + (y1 - y0) * k), (x0 + e, y1 - e, z + 0.1 + (y1 - y0) * k), f"toit_{tole}")
    else:
        m.quad([(x0 + e, y0 + e, z + 0.02), (x1 - e, y0 + e, z + 0.02), (x1 - e, y1 - e, z + 0.02), (x0 + e, y1 - e, z + 0.02)], "dalle")
    for i in range(citernes):
        cx = x0 + 1.2 + (x1 - x0 - 2.4) * rng.random()
        cy = y1 - 1.2 - 0.4 * rng.random()
        m.cylindre(cx, cy, z, z + 1.6, 0.65, "citerne")
    return zt


def poteaux(m, xs, y, z0, z1, crepi, c=0.25):
    for x in xs:
        m.boite(x - c / 2, y - c / 2, x + c / 2, y + c / 2, z0, z1, f"mur_{crepi}")


# ---------------------------------------------------------------------------
# Types de maisons
# ---------------------------------------------------------------------------
def maison(style, L, W, crepi, tole, rng, detail=2):
    """Construit une maison L × W centrée ; renvoie le Maillage. detail : 2 près, 1 moyen, 0 loin."""
    m = Maillage()
    x0, x1, y0, y1 = -L / 2, L / 2, -W / 2, W / 2
    h = ETAGE
    if detail == 0:
        # Loin : boîte + toit simple, aucune ouverture découpée (les cases gardent l'aspect).
        if style in ("r1", "r1_terrasse", "inachevee"):
            m.boite(x0, y0, x1, y1, 0, 2 * h, f"fenetre_{crepi}")
            m.quad([(x0, y0, 2 * h), (x1, y0, 2 * h), (x1, y1, 2 * h), (x0, y1, 2 * h)], "dalle" if style != "r1" else f"toit_{tole}")
        else:
            m.boite(x0, y0, x1, y1, 0, h, f"fenetre_{crepi}")
            if style == "acrotere":
                m.boite(x0, y0, x1, y1, h, h + 0.7, f"mur_{crepi}", dessus="dalle")
            elif style == "appentis" or style == "boutique":
                toit_appentis(m, x0, y0, x1, y1, h, tole, crepi)
            elif style == "deux_pans":
                toit_deux_pans(m, x0, y0, x1, y1, h, tole, crepi)
            else:
                toit_quatre_pans(m, x0, y0, x1, y1, h, tole)
        return m

    if style in ("appentis", "parpaing"):
        c = "parpaing" if style == "parpaing" else crepi
        murs_niveau(m, x0, y0, x1, y1, 0, h, c, rng=rng)
        toit_appentis(m, x0, y0, x1, y1, h, tole, c)
    elif style == "boutique":
        murs_niveau(m, x0, y0, x1, y1, 0, h, crepi, boutique=True, rng=rng)
        toit_appentis(m, x0, y0, x1, y1, h, tole, crepi, deb=0.9)
    elif style == "deux_pans":
        murs_niveau(m, x0, y0, x1, y1, 0, h, crepi, rng=rng)
        toit_deux_pans(m, x0, y0, x1, y1, h, tole, crepi)
    elif style == "veranda":
        # Façade reculée de 2 m : véranda à poteaux sous le toit à quatre pans.
        r = min(2.2, W * 0.3)
        murs_niveau(m, x0, y0 + r, x1, y1, 0, h, crepi, rng=rng)
        m.quad([(x0, y0, 0.25), (x1, y0, 0.25), (x1, y0 + r, 0.25), (x0, y0 + r, 0.25)], "sol_beton")
        m.mur((x0, y0), (x1, y0), 0, 0.25, "sol_beton")
        n = max(2, round(L / 3.2))
        poteaux(m, [x0 + 0.2 + (L - 0.4) * i / (n - 1) for i in range(n)], y0 + 0.2, 0.25, h, crepi)
        if detail >= 2:
            # Muret bas de la véranda (claustra) entre les poteaux, côté rue.
            for i in range(n - 1):
                xa = x0 + 0.2 + (L - 0.4) * i / (n - 1) + 0.15
                xb = x0 + 0.2 + (L - 0.4) * (i + 1) / (n - 1) - 0.15
                if i != (n - 1) // 2:
                    m.mur((xa, y0 + 0.2), (xb, y0 + 0.2), 0.25, 1.1, f"claustra_{crepi}")
        toit_quatre_pans(m, x0, y0, x1, y1, h, tole)
    elif style == "quatre_pans":
        murs_niveau(m, x0, y0, x1, y1, 0, h, crepi, rng=rng)
        toit_quatre_pans(m, x0, y0, x1, y1, h, tole)
    elif style == "acrotere":
        murs_niveau(m, x0, y0, x1, y1, 0, h, crepi, rng=rng)
        m.mur((x0, y0), (x1, y0), h, h + 0.2, "dalle")
        toit_terrasse(m, x0, y0, x1, y1, h + 0.2, crepi, 0.6, citernes=1 if detail >= 2 and rng.random() < 0.5 else 0,
                      rng=rng, tole=tole)
    elif style in ("r1", "r1_terrasse"):
        murs_niveau(m, x0, y0, x1, y1, 0, h, crepi, rng=rng)
        # Dalle d'étage débordante (bandeau) puis étage reculé derrière un balcon.
        m.boite(x0 - 0.1, y0 - 0.1, x1 + 0.1, y1 + 0.1, h, h + 0.25, "dalle")
        r = min(1.5, W * 0.25)
        z1 = h + 0.25
        murs_niveau(m, x0, y0 + r, x1, y1, z1, z1 + h, crepi, rdc=False, balcon_avant=True, rng=rng)
        m.quad([(x0, y0, z1), (x1, y0, z1), (x1, y0 + r, z1), (x0, y0 + r, z1)], "sol_beton")
        m.mur((x0, y0), (x1, y0), z1, z1 + 1.0, f"claustra_{crepi}")
        m.mur((x1, y0 + r), (x1, y0), z1, z1 + 1.0, f"claustra_{crepi}")
        m.mur((x0, y0), (x0, y0 + r), z1, z1 + 1.0, f"claustra_{crepi}")
        if style == "r1":
            toit_quatre_pans(m, x0, y0 + r, x1, y1, z1 + h, tole)
        else:
            toit_terrasse(m, x0, y0 + r, x1, y1, z1 + h, crepi, 0.7, citernes=1 if detail >= 2 else 0, rng=rng)
    elif style == "inachevee":
        murs_niveau(m, x0, y0, x1, y1, 0, h, crepi, rng=rng)
        m.boite(x0 - 0.05, y0 - 0.05, x1 + 0.05, y1 + 0.05, h, h + 0.25, "beton_brut", dessus="beton_brut")
        # Poteaux en attente, fers qui dépassent.
        nx, ny = max(2, round(L / 3.5) + 1), max(2, round(W / 3.5) + 1)
        for i in range(nx):
            for j in range(ny):
                if 0 < i < nx - 1 and 0 < j < ny - 1:
                    continue
                x = x0 + 0.15 + (L - 0.3) * i / (nx - 1)
                y = y0 + 0.15 + (W - 0.3) * j / (ny - 1)
                m.boite(x - 0.13, y - 0.13, x + 0.13, y + 0.13, h + 0.25, h + 1.3, "beton_brut", dessus="beton_brut")
                if detail >= 2:
                    for dx, dy in ((-0.07, -0.07), (0.07, 0.07)):
                        m.boite(x + dx - 0.012, y + dy - 0.012, x + dx + 0.012, y + dy + 0.012, h + 1.3, h + 2.0, "fer")
        if detail >= 2 and W > 5:
            # Un pan de mur d'étage en parpaing commencé.
            m.boite(x0 + 0.3, y1 - 0.25, x0 + 0.3 + L * 0.45, y1 - 0.05, h + 0.25, h + 1.2, "mur_parpaing")
    return m


def immeuble(niveaux, L, W, crepi, rng, detail=2, boutiques=True):
    m = Maillage()
    x0, x1, y0, y1 = -L / 2, L / 2, -W / 2, W / 2
    h = ETAGE + 0.2
    r = 1.2  # retrait de la façade derrière les balcons
    if detail == 0:
        m.boite(x0, y0, x1, y1, 0, niveaux * h, f"fenetre_{crepi}", dessus="dalle")
        return m
    murs_niveau(m, x0, y0, x1, y1, 0, h, crepi, boutique=boutiques, rng=rng)
    for k in range(1, niveaux):
        z0 = k * h
        m.boite(x0 - 0.1, y0 - 0.1, x1 + 0.1, y1 + 0.1, z0 - 0.2, z0, "dalle")
        murs_niveau(m, x0, y0 + r, x1, y1, z0, z0 + h - 0.2, crepi, rdc=False, balcon_avant=True, rng=rng)
        m.quad([(x0, y0, z0), (x1, y0, z0), (x1, y0 + r, z0), (x0, y0 + r, z0)], "sol_beton")
        m.quad([(x0, y0 + r, z0 + h - 0.2), (x1, y0 + r, z0 + h - 0.2), (x1, y0, z0 + h - 0.2), (x0, y0, z0 + h - 0.2)], "sous_face")
        m.mur((x0, y0), (x1, y0), z0, z0 + 1.0, f"claustra_{crepi}")
        m.mur((x1, y0 + r), (x1, y0), z0, z0 + 1.0, f"claustra_{crepi}")
        m.mur((x0, y0), (x0, y0 + r), z0, z0 + 1.0, f"claustra_{crepi}")
        # Poteaux de façade.
        if detail >= 2:
            n = max(2, round(L / 4) + 1)
            poteaux(m, [x0 + 0.15 + (L - 0.3) * i / (n - 1) for i in range(n)], y0 + 0.15, z0 + 1.0, z0 + h - 0.2, crepi, 0.2)
    zt = niveaux * h
    m.boite(x0 - 0.1, y0 - 0.1, x1 + 0.1, y1 + 0.1, zt - 0.2, zt, "dalle")
    toit_terrasse(m, x0, y0, x1, y1, zt, crepi, 0.9, citernes=(1 + int(L > 14)) if detail >= 2 else 0, rng=rng)
    return m


# ---------------------------------------------------------------------------
def materiau():
    mat = bpy.data.materials.new("atlas_congo")
    mat.use_nodes = True
    # Faces vues des deux côtés (murs, avant-toits, garde-corps ouverts) : glTF doubleSided.
    mat.use_backface_culling = False
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    img = bpy.data.images.load(os.path.join(DOSSIER, "atlas_congo.png"))
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = img
    tex.interpolation = "Linear"
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.88
    bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def styles_pour(L, W, rng):
    """Styles plausibles pour une emprise L × W (m) de plain-pied ou R+1."""
    aire = L * W
    if aire < 45:
        return ["appentis", "appentis", "deux_pans", "parpaing", "boutique"]
    if aire < 110:
        return ["deux_pans", "appentis", "veranda", "acrotere", "quatre_pans", "parpaing", "boutique", "inachevee"]
    if aire < 220:
        return ["veranda", "quatre_pans", "acrotere", "deux_pans", "r1", "r1_terrasse", "inachevee"]
    return ["quatre_pans", "acrotere", "r1", "r1_terrasse", "veranda", "boutique"]


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mat = materiau()
    rng = random.Random(2026)
    k = 0
    # Maisons : grille de tailles (grand côté × rapport), trois variantes chacune.
    for L in (5.5, 7.0, 8.5, 10.0, 12.0, 14.5, 17.5, 21.0, 26.0):
        for asp in (0.95, 0.72, 0.52):
            W = max(4.0, round(L * asp, 1))
            if W > L:
                continue
            choix = styles_pour(L, W, rng)
            rng.shuffle(choix)
            for style in choix[:3]:
                crepi = rng.choice(CREPIS)
                tole = rng.choice(TOLES)
                graine = rng.random()
                for d, suff in ((2, ""), (1, "_moyen"), (0, "_loin")):
                    m = maison(style, L, W, crepi, tole, random.Random(graine), d)
                    m.objet(f"maison_{k}{suff}", mat)
                k += 1
    nm = k
    k = 0
    for niveaux in (3, 4, 5, 6):
        for L in (10.0, 14.0, 19.0, 25.0):
            for asp in (0.85, 0.6):
                W = max(8.0, round(L * asp, 1))
                for _ in range(2):
                    crepi = rng.choice(["blanc", "creme", "jaune", "blanc", "ciment", "bleu", "rose"])
                    graine = rng.random()
                    bout = rng.random() < 0.6
                    for d, suff in ((2, ""), (1, "_moyen"), (0, "_loin")):
                        m = immeuble(niveaux, L, W, crepi, random.Random(graine), d, bout)
                        m.objet(f"immeuble_{k}{suff}", mat)
                    k += 1
    print(f"kit : {nm} maisons, {k} immeubles")
    sortie = os.path.join(DOSSIER, "congo.glb")
    bpy.ops.export_scene.gltf(filepath=sortie, export_format="GLB", export_apply=True, export_yup=True,
                              export_materials="EXPORT", export_image_format="AUTO")
    print(f"→ {sortie} ({os.path.getsize(sortie) // 1024} Ko)")


main()
