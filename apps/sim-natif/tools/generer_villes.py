"""Génère à la suite toutes les villes du Congo (docs/monde-congo.md, étape M4).

    python tools/generer_villes.py            # toutes, en reprenant où on s'était arrêté
    python tools/generer_villes.py dolisie nkayi

Pour chaque ville : données (`nouvelle_ville.py`), relief exporté par le jeu
(`sim-bevy --exporter-relief`), bâtiments Open Buildings (`open_buildings.py`),
chunks 3D puis maisons (Blender). Chaque étape
réussie est notée dans <region>/cache/etapes.txt : une relance ne refait que ce
qui manque. Une ville en échec n'arrête pas les suivantes ; le bilan est affiché
à la fin. Compiler d'abord : cargo build --release -p sim-bevy.
"""

import os
import subprocess
import sys

ICI = os.path.dirname(os.path.abspath(__file__))
RACINE = os.path.normpath(os.path.join(ICI, ".."))
REGIONS = os.path.join(RACINE, "assets", "regions")
EXE = os.path.join(RACINE, "target", "release", "sim-bevy.exe")
BLENDER = r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe"

# (OACI, id, nom, rayon de la ville en km)
VILLES = [
    ("FCPL", "dolisie", "Dolisie", 5),
    ("FCBY", "nkayi", "Nkayi", 4),
    ("FCBS", "sibiti", "Sibiti", 3),
    ("FCMM", "mossendjo", "Mossendjo", 3),
    ("FCBM", "mouyondzi", "Mouyondzi", 3),
    ("FCBZ", "zanaga", "Zanaga", 3),
    ("FCBD", "djambala", "Djambala", 3),
    ("FCOG", "gamboma", "Gamboma", 3),
    ("FCOD", "oyo", "Oyo", 4),
    ("FCOO", "owando", "Owando", 4),
    ("FCOM", "makoua", "Makoua", 3),
    ("FCOE", "ewo", "Ewo", 3),
    ("FCOK", "kelle", "Kellé", 3),
    ("FCOU", "ouesso", "Ouesso", 4),
    ("FCOI", "impfondo", "Impfondo", 4),
    ("FCOS", "souanke", "Souanké", 3),
    ("FCOT", "betou", "Bétou", 3),
]


def faites(rid):
    p = os.path.join(REGIONS, rid, "cache", "etapes.txt")
    return set(open(p, encoding="utf-8").read().split()) if os.path.exists(p) else set()


def noter(rid, etape):
    p = os.path.join(REGIONS, rid, "cache", "etapes.txt")
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "a", encoding="utf-8").write(etape + "\n")


def lancer(cmd, env=None):
    e = dict(os.environ, PYTHONIOENCODING="utf-8")
    e.update(env or {})
    r = subprocess.run(cmd, cwd=RACINE, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    if r.returncode != 0 or "Traceback" in r.stdout:
        raise RuntimeError("\n".join(r.stdout.splitlines()[-6:]))
    return r.stdout


def ville(oaci, rid, nom, rayon):
    fait = faites(rid)
    d = os.path.join("assets", "regions", rid)
    if "donnees" not in fait:
        lancer([sys.executable, "-u", os.path.join(ICI, "nouvelle_ville.py"), oaci, rid, nom, "--rayon", str(rayon)])
        noter(rid, "donnees")
    if "relief" not in fait:
        lancer([EXE, "--exporter-relief", os.path.join(d, "cache", "relief.bin")], {"ACADEMIE_REGION": rid})
        noter(rid, "relief")
    if "open_buildings" not in fait:
        # Bâtiments absents d'OSM (Google Open Buildings), avant les chunks.
        lancer([sys.executable, "-u", os.path.join(ICI, "open_buildings.py"), rid])
        noter(rid, "open_buildings")
    base = [BLENDER, "-b", "--factory-startup", "--python", os.path.join("tools", "blender", "osm_vers_glb.py"), "--", "--region", d, "--tous"]
    if "chunks" not in fait:
        lancer(base)
        noter(rid, "chunks")
    if "maisons" not in fait:
        lancer(base + ["--maisons"])
        noter(rid, "maisons")


def main():
    voulues = set(sys.argv[1:])
    echecs = []
    for v in VILLES:
        if voulues and v[1] not in voulues:
            continue
        try:
            print(f"== {v[2]} ({v[0]})", flush=True)
            ville(*v)
            print(f"   {v[2]} : terminée", flush=True)
        except Exception as e:  # une ville en échec n'arrête pas les autres
            echecs.append(v[2])
            print(f"   {v[2]} : ÉCHEC\n{e}", flush=True)
    print("BILAN :", "tout est fait" if not echecs else "échecs : " + ", ".join(echecs), flush=True)
    return 1 if echecs else 0


if __name__ == "__main__":
    sys.exit(main())
