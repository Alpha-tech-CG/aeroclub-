"""Packs de carte téléchargeables (chunks 3D d'une région, hors du dépôt git).

Les chunks générés par Blender (assets/regions/<id>/chunks/) pèsent des
centaines de Mo : ils ne sont pas versionnés. On les distribue en packs zip,
un par phase de progression, que le joueur télécharge une fois puis utilise
hors ligne.

    # Créer le pack de la phase 1 de Brazzaville → dist/brazzaville-phase1.zip
    python tools/pack_region.py creer assets/regions/brazzaville --phase 1

    # Installer un pack (vérifie chaque fichier avant d'écrire)
    python tools/pack_region.py installer dist/brazzaville-phase1.zip

    # Vérifier les packs installés (fichiers présents et intacts)
    python tools/pack_region.py verifier assets/regions/brazzaville

Contenu d'un pack : manifest.json (région, phase, liste des fichiers avec
taille et SHA-256, attribution), LICENCE.md, chunks/<cx>_<cy>/lod{0,1,2}.glb.
Les données dérivent d'OpenStreetMap : le pack est sous ODbL 1.0 et doit
rester accompagné de l'attribution « © contributeurs OpenStreetMap ».
"""

import argparse
import datetime
import hashlib
import json
import os
import sys
import zipfile

# Console Windows : accents sans erreur d'encodage.
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

sys.path.insert(0, os.path.dirname(__file__))
from osm_telecharger import Repere  # même grille de chunks

FORMAT = 1
ATTRIBUTION = "Bâtiments, routes et zones : © contributeurs OpenStreetMap, ODbL 1.0"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def chunks_de_phase(region_dir, phase):
    region = json.load(open(os.path.join(region_dir, "region.json"), encoding="utf-8"))
    zones = json.load(open(os.path.join(region_dir, "zones.json"), encoding="utf-8"))["zones"]
    prog = json.load(open(os.path.join(region_dir, "..", "progression.json"), encoding="utf-8"))
    ids = {z for p in prog["phases"] if p["numero"] == phase for z in p["zones"]}
    rep = Repere(region)
    return region, sorted({c for z in zones if z["id"] in ids and z["niveau_detail"] >= 2
                           for c in rep.chunks_de_bbox(z["bbox"])})


def creer(a):
    region, chunks = chunks_de_phase(a.region, a.phase)
    rid = region["id"]
    os.makedirs(a.sortie, exist_ok=True)
    out = os.path.join(a.sortie, f"{rid}-phase{a.phase}.zip")
    fichiers, manquants = [], []
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for cx, cy in chunks:
            for lod in range(3):
                rel = f"chunks/{cx}_{cy}/lod{lod}.glb"
                src = os.path.join(a.region, rel)
                if not os.path.exists(src):
                    manquants.append(rel)
                    continue
                data = open(src, "rb").read()
                z.writestr(rel, data)
                fichiers.append({"chemin": rel, "octets": len(data), "sha256": sha256(data)})
        lic = os.path.join(a.region, "LICENCE.md")
        if os.path.exists(lic):
            z.write(lic, "LICENCE.md")
        manifest = {
            "format": FORMAT,
            "region": rid,
            "phase": a.phase,
            "cree_le": datetime.date.today().isoformat(),
            "attribution": ATTRIBUTION,
            "licence": "ODbL-1.0",
            "fichiers": fichiers,
        }
        z.writestr("manifest.json", json.dumps(manifest, ensure_ascii=False, indent=1))
    brut = sum(f["octets"] for f in fichiers)
    print(f"pack : {out}")
    print(f"  {len(fichiers)} fichiers, {brut / 1e6:.0f} Mo bruts -> {os.path.getsize(out) / 1e6:.0f} Mo compressés")
    if manquants:
        print(f"  ATTENTION : {len(manquants)} fichier(s) absent(s) (chunks vides ou pas encore générés) :")
        for m in manquants[:12]:
            print("   ", m)


def installer(a):
    with zipfile.ZipFile(a.pack) as z:
        m = json.loads(z.read("manifest.json"))
        if m.get("format") != FORMAT:
            raise SystemExit(f"format de pack inconnu : {m.get('format')}")
        dest = os.path.join(a.assets, "regions", m["region"])
        # Vérifie tout AVANT d'écrire quoi que ce soit.
        contenus = {}
        for f in m["fichiers"]:
            rel = f["chemin"]
            if rel.startswith(("/", "\\")) or ".." in rel.replace("\\", "/").split("/"):
                raise SystemExit(f"chemin refusé dans le pack : {rel}")
            data = z.read(rel)
            if len(data) != f["octets"] or sha256(data) != f["sha256"]:
                raise SystemExit(f"fichier corrompu : {rel}")
            contenus[rel] = data
        for rel, data in contenus.items():
            path = os.path.join(dest, rel)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            open(path, "wb").write(data)
        os.makedirs(os.path.join(dest, "packs"), exist_ok=True)
        open(os.path.join(dest, "packs", f"phase{m['phase']}.json"), "w", encoding="utf-8").write(
            json.dumps(m, ensure_ascii=False, indent=1))
    print(f"installé : {len(contenus)} fichiers dans {os.path.normpath(dest)} (phase {m['phase']})")
    print(f"  {m['attribution']}")


def verifier(a):
    packs = os.path.join(a.region, "packs")
    if not os.path.isdir(packs):
        print("aucun pack installé")
        return 1
    ok = True
    for nom in sorted(os.listdir(packs)):
        m = json.load(open(os.path.join(packs, nom), encoding="utf-8"))
        bad = [f["chemin"] for f in m["fichiers"]
               if not os.path.exists(os.path.join(a.region, f["chemin"]))
               or sha256(open(os.path.join(a.region, f["chemin"]), "rb").read()) != f["sha256"]]
        print(f"{nom} : {len(m['fichiers']) - len(bad)}/{len(m['fichiers'])} fichiers intacts")
        for b in bad[:10]:
            print("   manquant ou modifié :", b)
        ok &= not bad
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("creer")
    c.add_argument("region")
    c.add_argument("--phase", type=int, required=True)
    c.add_argument("--sortie", default="dist")
    i = sub.add_parser("installer")
    i.add_argument("pack")
    i.add_argument("--assets", default="assets")
    v = sub.add_parser("verifier")
    v.add_argument("region")
    a = ap.parse_args()
    return {"creer": creer, "installer": installer, "verifier": verifier}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main() or 0)
