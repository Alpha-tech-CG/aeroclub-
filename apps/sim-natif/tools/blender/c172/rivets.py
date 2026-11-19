"""Rivets du C172 : rangées le long des longerons et des nervures des ailes,
du plan fixe et de la dérive, des couples et des lisses du cône arrière et
autour des portes. Têtes de 5,6 mm au pas de 35 mm, juste au-dessus de la
peau (visibles de près, pendant la visite prévol).
"""
import math

import bmesh
from mathutils import Vector

import aile as A
import empennage as E
import fuselage as F
from commun import naca, objet, rivet

PAS = 0.035


def ligne_aile(bm, s, b0, b1, xc0, xc1, dessus, off=0.0008):
    """Rivets en ligne droite (b, xc) sur la peau de l'aile."""
    p0, p1 = A.surface(s, b0, xc0, dessus), A.surface(s, b1, xc1, dessus)
    n = max(1, int((p1 - p0).length / PAS))
    for k in range(n + 1):
        t = k / n
        b, xc = b0 + (b1 - b0) * t, xc0 + (xc1 - xc0) * t
        nrm = A.normale(s, b, xc, dessus)
        rivet(bm, A.surface(s, b, xc, dessus) + nrm * off, nrm)


def ailes(bm):
    for s in (-1, 1):
        for dessus in (True, False):
            # Longerons avant et arrière (zone des volets puis des ailerons).
            ligne_aile(bm, s, 0.62, 5.24, 0.24, 0.24, dessus)
            ligne_aile(bm, s, 0.62, A.VOLET[1], A.VOLET[2] - 0.012, A.VOLET[2] - 0.012, dessus)
            ligne_aile(bm, s, A.AILERON[0], 5.24, A.AILERON[2] - 0.012, A.AILERON[2] - 0.012, dessus)
            # Nervures.
            b = 0.66
            while b < 5.2:
                fin = (A.VOLET[2] if b < A.VOLET[1] else A.AILERON[2]) - 0.02
                ligne_aile(bm, s, b, b, 0.10, fin, dessus)
                b += 0.33


def point_ph(s, b, xc, dessus):
    ba, bf = E.ba_ph(b), E.bf_ph(b)
    c = ba - bf
    _, yt = naca(xc, 0.10)
    return Vector((s * b, ba - xc * c, E.Z_PH + (yt if dessus else -yt) * c))


def plan_fixe(bm):
    for s in (-1, 1):
        for dessus in (True, False):
            nrm = Vector((0, 0, 1 if dessus else -1))
            for xc_f in (0.22, None):
                b = 0.12
                while b < E.B_CORNE - 0.02:
                    if xc_f is None:
                        ba, bf = E.ba_ph(b), E.bf_ph(b)
                        xc = (ba - E.Y_CHARN_PROF) / (ba - bf) - 0.03
                    else:
                        xc = xc_f
                    rivet(bm, point_ph(s, b, xc, dessus) + nrm * 0.0008, nrm)
                    b += PAS


def derive(bm):
    for cote in (-1, 1):
        nrm = Vector((cote, 0, 0))
        z = E.Z_DOS + 0.05
        while z < E.Z_HAUT - 0.06:
            y0 = E.ba_derive(z)
            y1 = E.charniere(z)
            c = y0 - y1
            t = min(0.13, max(0.05, 0.11 / max(c, 0.05)))
            for xc in (0.30, 0.92):
                _, yt = naca(xc, t)
                p = Vector((cote * yt * c, y0 - xc * c, z))
                rivet(bm, p + nrm * 0.0008, nrm)
            z += PAS


def le_long(bm, params, off=0.0007):
    """Rivets au pas régulier le long d'une suite de points (Y, a) de la peau."""
    pts = [(F.sur(Y, a, off), F.N(Y, a)) for Y, a in params]
    reste = 0.0
    for (p0, n0), (p1, _) in zip(pts, pts[1:]):
        d = (p1 - p0).length
        t = reste
        while t < d:
            rivet(bm, p0 + (p1 - p0) * (t / d), n0)
            t += PAS
        reste = t - d


def fuselage(bm):
    # Couples du cône arrière (double rangée).
    for Y in (F.Yp(700), F.Yp(860), F.Yp(1010)):
        for dy in (-0.012, 0.012):
            params = [(Y + dy, 2 * math.pi * i / 240) for i in range(241)]
            le_long(bm, params)
    # Lisses le long du cône arrière.
    for a in (0.35, math.pi - 0.35, -0.55, -math.pi + 0.55, math.pi / 2):
        params = [(F.Yp(700) - 0.03 - k * 0.05, a) for k in range(int((F.Yp(700) - F.Yp(1130)) / 0.05))]
        le_long(bm, params)
    # Cadres de portes.
    for s in (1, -1):
        cadre = F.rect_arrondi(F.Yp(504), F.Yp(369), F.Zp(432), F.Zp(258), 0.09, n=8)
        params = F.cote_vers_params(cadre, s)
        le_long(bm, params + params[:1])


def construire():
    objs = []
    for nom, f in (("rivets_ailes", ailes), ("rivets_empennage", lambda bm: (plan_fixe(bm), derive(bm))), ("rivets_fuselage", fuselage)):
        bm = bmesh.new()
        f(bm)
        objs.append(objet(nom, bm, mats=("rivet",), lisse=False, recalc=False))
    return objs
