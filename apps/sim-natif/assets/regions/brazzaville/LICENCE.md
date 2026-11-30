# Région de Brazzaville — données

`eau.bin` (surfaces d'eau du fleuve Congo et du Pool Malebo, grille de distance
au rivage) est dérivé d'OpenStreetMap :

> © contributeurs OpenStreetMap — https://www.openstreetmap.org/copyright
> Données sous licence Open Database License (ODbL) 1.0.

La grille est une base de données dérivée, elle aussi sous ODbL 1.0. Le jeu qui
l'affiche doit citer « © contributeurs OpenStreetMap » (fait dans
Paramètres → Crédits). Régénération : `tools/gen_region.py` (requête Overpass
dans l'en-tête du script).

`sol.jpg` (couleurs du sol vues du ciel) est dérivé d'une image Copernicus
Sentinel-2 L2A (scène S2B_33MWR_20220611_0_L2A, servie par AWS Open Data) :

> Contains modified Copernicus Sentinel data 2022.

Les données Sentinel sont libres et gratuites, y compris pour un usage
commercial (politique de données Copernicus). Régénération :
`tools/sentinel_sol.py`. Aucune image Google n'est utilisée.

`routes.bin` (réseau routier de la circulation), `aerodrome.json` (piste,
voies de circulation et aires de trafic de FCBB) et `marches.json` (marchés)
sont aussi dérivés d'OpenStreetMap (© contributeurs OpenStreetMap, ODbL 1.0) ;
régénération : `tools/routes_region.py`, `tools/aerodrome_osm.py`,
`tools/marches_region.py`.

L'imagerie aérienne haute définition (Maxar, CC BY-NC 4.0) n'est PAS ici :
elle reste dans `assets/dev-only/` (développement uniquement, jamais versionnée).

## Bâtiments Google Open Buildings

Les bâtiments absents d'OpenStreetMap (chunks 3D et `maisons.bin`) viennent de
Google Open Buildings v3 (contours détectés sur images satellite, publiés sous
double licence CC BY 4.0 / ODbL 1.0 ; on retient l'ODbL, comme OSM) :

> Bâtiments : Google Open Buildings v3 — https://sites.research.google/gr/open-buildings/

Seuls les contours vectoriels publiés sont utilisés (aucune image ni tuile
Google). Les détections en double avec OSM sont écartées. Régénération :
`tools/open_buildings.py` puis `tools/blender/osm_vers_glb.py` (`--sans-open-buildings`
pour revenir aux seuls bâtiments OSM).
