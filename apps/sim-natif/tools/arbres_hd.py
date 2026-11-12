"""Arbres détectés sur l'imagerie fine (≈ 0,5 m) — DÉVELOPPEMENT UNIQUEMENT.

Données dérivées de la mosaïque Maxar (CC BY-NC 4.0) : elles restent dans
assets/dev-only/ et ne sont jamais versionnées ni distribuées.

Pour chaque sous-tuile fine (tools/maxar_hd.py --fin), on repère la
végétation (indice de vert 2G − R − B, couleur sombre, texture irrégulière :
les houppiers ont des ombres, une pelouse est lisse), puis un arbre par
maximum local de « vert » (au moins 5,5 m entre deux arbres) ; le rayon du
houppier est la distance au bord de la tache verte.

Sortie : assets/dev-only/regions/<id>/arbres/<cx>_<cy>.bin — suite de
f32 (est, nord, rayon) en m depuis l'origine de la région.

Usage : python tools/arbres_hd.py assets/regions/brazzaville
"""

import os
import sys
from collections import defaultdict

import numpy as np
from PIL import Image
from scipy import ndimage as ndi

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

T, SOUS, MARGE_FIN, TAILLE = 3000.0, 3, 30.0, 2048


def arbres_tuile(path, cx, cy, i, j):
    im = np.asarray(Image.open(path).convert("RGB")).astype(np.float32)
    R, G, B = im[..., 0], im[..., 1], im[..., 2]
    L = (R + G + B) / 3
    exg = 2 * G - R - B
    # Texture : écart-type local de la luminosité (houppier ombré ≠ pelouse lisse).
    m = ndi.uniform_filter(L, 7)
    sd = np.sqrt(np.maximum(ndi.uniform_filter(L * L, 7) - m * m, 0))
    veg = (exg > 18) & (G > R) & (G > B) & (L < 150) & (sd > 5.0)
    veg = ndi.binary_opening(veg, iterations=1)
    sm = ndi.gaussian_filter(exg * veg, 3)
    dist = ndi.distance_transform_edt(veg)
    pk = (sm == ndi.maximum_filter(sm, size=11)) & (dist >= 3)
    ys, xs = np.nonzero(pk)
    c = T / SOUS
    pas = (c + 2 * MARGE_FIN) / TAILLE
    e0 = cx * T + i * c - MARGE_FIN
    n1 = cy * T + (j + 1) * c + MARGE_FIN
    e = e0 + (xs + 0.5) * pas
    n = n1 - (ys + 0.5) * pas
    # Pas de doublon : seulement le cœur de la sous-tuile (sans la marge).
    coeur = (e >= cx * T + i * c) & (e < cx * T + (i + 1) * c) & (n >= cy * T + j * c) & (n < cy * T + (j + 1) * c)
    r = np.clip(dist[ys, xs] * pas, 1.5, 9.0)
    return np.stack([e[coeur], n[coeur], r[coeur]], axis=1).astype(np.float32)


def main():
    region_dir = sys.argv[1]
    rid = os.path.basename(os.path.normpath(region_dir))
    base = os.path.join(os.path.dirname(__file__), "..", "assets", "dev-only", "regions", rid)
    fin, sortie = os.path.join(base, "hd_fin"), os.path.join(base, "arbres")
    os.makedirs(sortie, exist_ok=True)
    par_chunk = defaultdict(list)
    for f in sorted(os.listdir(fin)):
        cx, cy, i, j = map(int, f[:-4].split("_"))
        par_chunk[(cx, cy)].append(arbres_tuile(os.path.join(fin, f), cx, cy, i, j))
    total = 0
    for (cx, cy), l in sorted(par_chunk.items()):
        a = np.concatenate(l) if l else np.zeros((0, 3), np.float32)
        a.tofile(os.path.join(sortie, f"{cx}_{cy}.bin"))
        total += len(a)
        print(f"{cx},{cy} : {len(a)} arbres")
    print(f"total : {total} arbres -> {os.path.normpath(sortie)}")


if __name__ == "__main__":
    main()
