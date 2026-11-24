"""Recale la 3D des régions dont le relief du jeu a changé.

    python tools/recaler_relief.py            # toutes les régions qui ont des chunks
    python tools/recaler_relief.py nkayi oyo

Pour chaque région : le jeu exporte son relief actuel, comparé à `cache/relief.bin`
(celui sur lequel les chunks ont été posés). S'il diffère de plus de `SEUIL_M`, les
chunks et les maisons sont refaits par Blender ; sinon on n'y touche pas.
Compiler d'abord : cargo build --release -p sim-bevy.
"""

import os
import subprocess
import sys

import numpy as np

ICI = os.path.dirname(os.path.abspath(__file__))
RACINE = os.path.normpath(os.path.join(ICI, ".."))
REGIONS = os.path.join(RACINE, "assets", "regions")
EXE = os.path.join(RACINE, "target", "release", "sim-bevy.exe")
BLENDER = r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe"
SEUIL_M = 0.3


def hauteurs(p):
    return np.frombuffer(open(p, "rb").read()[24:], "<f4")


def lancer(cmd, env=None):
    e = dict(os.environ, PYTHONIOENCODING="utf-8")
    e.update(env or {})
    r = subprocess.run(cmd, cwd=RACINE, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    if r.returncode != 0 or "Traceback" in r.stdout:
        raise RuntimeError("\n".join(r.stdout.splitlines()[-6:]))


def recaler(rid):
    d = os.path.join("assets", "regions", rid)
    actuel = os.path.join(RACINE, d, "cache", "relief.bin")
    neuf = actuel + ".neuf"
    lancer([EXE, "--exporter-relief", os.path.join(d, "cache", "relief.bin.neuf")], {"ACADEMIE_REGION": rid})
    if os.path.exists(actuel):
        a, b = hauteurs(actuel), hauteurs(neuf)
        ecart = float(np.abs(a - b).max()) if a.size == b.size else float("inf")
    else:
        ecart = float("inf")
    if ecart <= SEUIL_M:
        os.remove(neuf)
        print(f"{rid} : inchangée (écart max {ecart:.2f} m)", flush=True)
        return
    os.replace(neuf, actuel)
    base = [BLENDER, "-b", "--factory-startup", "--python", os.path.join("tools", "blender", "osm_vers_glb.py"), "--", "--region", d, "--tous"]
    lancer(base)
    lancer(base + ["--maisons"])
    print(f"{rid} : 3D recalée (écart max {ecart:.1f} m)", flush=True)


def main():
    ids = sys.argv[1:] or sorted(r for r in os.listdir(REGIONS) if os.path.isdir(os.path.join(REGIONS, r, "chunks")))
    echecs = []
    for rid in ids:
        try:
            recaler(rid)
        except Exception as e:  # une région en échec n'arrête pas les autres
            echecs.append(rid)
            print(f"{rid} : ÉCHEC\n{e}", flush=True)
    print("BILAN :", "tout est recalé" if not echecs else "échecs : " + ", ".join(echecs), flush=True)
    return 1 if echecs else 0


if __name__ == "__main__":
    sys.exit(main())
