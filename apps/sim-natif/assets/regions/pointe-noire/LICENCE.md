# Région de Pointe-Noire — données

- `eau.bin` (océan, lagunes, lacs : grille de distance au rivage), `aerodrome.json`
  (FCPP : piste, voies, aires), `routes.bin`, `marches.json`, `maisons.bin` et les
  chunks 3D sont dérivés d'OpenStreetMap :

  > © contributeurs OpenStreetMap — https://www.openstreetmap.org/copyright
  > Données sous licence Open Database License (ODbL) 1.0.

  Régénération : `tools/eau_region.py`, `tools/aerodrome_osm.py`,
  `tools/routes_region.py`, `tools/marches_region.py`, `tools/blender/osm_vers_glb.py`.

- `sol.jpg` (couleurs du sol vues du ciel) : mosaïque de scènes Copernicus
  Sentinel-2 L2A (liste dans `sol.json`), servies par AWS Open Data :

  > Contains modified Copernicus Sentinel data 2024–2026.

  Régénération : `tools/sol_region.py`. Aucune image Google.

- `mnt.bin` (relief) : Copernicus DEM GLO-90, servi par AWS Open Data :

  > Copernicus DEM — produced using Copernicus WorldDEM-90 © DLR e.V. 2010-2014
  > and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by
  > the European Union and ESA; all rights reserved.

  Utilisation libre, y compris commerciale. Régénération : `tools/mnt_region.py`.
