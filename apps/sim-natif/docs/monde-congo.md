# Monde « Congo continu » — plan de chantier

Demande du 2026-11-22 : après Brazzaville, faire Pointe-Noire et les autres
aéroports et aérodromes du Congo « comme Brazzaville », dans **un seul Congo
continu** (on décolle de Maya-Maya et on se pose vraiment à Pointe-Noire, à
~390 km), avec **toutes les villes au niveau de détail de Brazzaville**.

## Point de départ (constaté dans le code)

- Tout le jeu est construit autour de FCBB : repère local en mètres (nord, est)
  depuis Maya-Maya (`region::LAT0/LON0`), relief **procédural** autour d'un
  plateau à 319 m (`world::terrain_height`, `FIELD_ELEV_M`, 79 usages), grille du
  fleuve embarquée (`eau.bin`), piste 05/23 en constantes (`aerodrome::RWY_*`,
  132 usages dans 36 fichiers), routes/marchés/maisons de Brazzaville embarqués
  ou lus à chemin fixe, Tour/Sol/ATIS/METAR de FCBB.
- La physique (`fdm`) travaille en f32 dans ce repère local : au-delà de
  ~100 km de l'origine, la précision (quelques cm) et le relief procédural ne
  tiennent plus. Il faut donc **changer d'origine en vol**.

## Architecture retenue : régions reliées, origine flottante

1. **Registre des régions** (`assets/regions/<id>/region.json`) : une région =
   une ville avec son aérodrome principal, son origine (lat, lon) et ses données
   (OSM, sol Sentinel-2, eau, routes, maisons, marchés, chunks 3D).
2. **Région active** : une ressource interchangeable à l'exécution ; tous les
   modules lisent la piste, l'altitude du terrain, l'eau, les routes… de la
   région active au lieu de constantes.
3. **Relief réel du pays** : Copernicus DEM GLO-90 (libre, usage commercial
   autorisé avec mention) rééchantillonné pour tout le Congo, plus fin autour
   des villes ; couverture du sol ESA WorldCover (CC BY 4.0) pour les couleurs
   et la végétation entre les villes ; côte et fleuves depuis OSM.
4. **Changement d'origine en vol** : quand l'avion s'approche d'une autre
   région, on recalcule sa position dans le repère de la nouvelle région (via
   lat/lon), on décharge l'ancienne et on charge la nouvelle. Entre deux villes,
   le sol vient du relief national en tuiles chargées autour de l'avion.
5. **Aérodromes** : piste(s), voies, aires depuis OSM (`aerodrome_osm.py`),
   à défaut OurAirports ; balisage, panneaux, Tour/Sol, ATIS et METAR par
   terrain ; vols et missions au départ de n'importe quel terrain.

## Étapes (chacune livrée testée, Brazzaville inchangée)

| # | Étape | Livrable vérifiable |
| --- | --- | --- |
| M1 | Région active interchangeable | Brazzaville identique (tests + captures) ; `ACADEMIE_REGION=` choisit la région au départ |
| M2 | Pointe-Noire complète (pipeline généralisé : OSM, Sentinel, océan, FCPP, routes, maisons, marchés, chunks Blender) | décollage et tour de piste à FCPP, ville au sol comme Brazzaville |
| M3 | Relief national + tuiles + changement d'origine en vol | vol FCBB → FCPP sans coupure |
| M4 | Autres villes : Dolisie, Oyo-Ollombo, Owando, Ouesso, Impfondo, Djambala, Ewo, Makoua, Sibiti, Mossendjo… puis les pistes de brousse | chaque ville survolée et terrain utilisable |
| M5 | Radio, ATIS, METAR, missions et choix du terrain de départ par aérodrome | vol libre au départ de chaque terrain |

## État (2026-11-22)

- **M1 fait** : `region::r()` (région active, lue une fois), `region.json` porte
  l'origine, l'altitude, la grille d'eau, les centres urbains, la piste mesurée,
  la disposition de l'aérodrome, l'indicatif ATC, le nom du terrain et la
  couleur de l'eau ; tout le code lit ces données (piste, QFU calculés, Tour/Sol,
  ATIS, METAR, carte d'approche…). Départ : `ACADEMIE_REGION=<id>` ou
  Paramètres → « Région de départ » (pris en compte au lancement suivant).
- **M2 Pointe-Noire** : eau avec océan (`tools/eau_region.py`), sol Sentinel-2
  en mosaïque (`tools/sol_region.py`), **relief réel** Copernicus DEM
  (`tools/mnt_region.py`, lu par `world::terrain_height`), FCPP depuis OSM
  (piste 17/35), disposition déduite (parking dans l'aire, points d'arrêt au
  croisement des voies), chunks Blender, maisons, routes, marchés.
  Trafic aérien IA désactivé hors Brazzaville (trajectoires propres à FCBB).
- Brazzaville garde son relief procédural tant que ses chunks ne sont pas
  regénérés sur le DEM (étape M3).
- Pointe-Noire complète : 30 chunks (488 Mo), 206 816 maisons, 10 633 voies dont
  21 rond-points, monuments maison (aérogare Agostinho-Neto, hôtel de ville,
  stade Franco-Anselmi, raffinerie CORAF, portiques du port, gare).
- **M3, première version** : relief national (`tools/mnt_national.py` →
  `regions/congo/mnt_national.bin`, 1/240°, lu par `terrain_height` hors des
  villes et par la physique), tuiles de relief lointain + mer
  (`relief_lointain.rs`), bascule de région à mi-chemin (`transition.rs` →
  `monde.rs`) **à chaud, sans relance** : planning `ConstruireMonde` rejoué,
  entités `Regional` retirées, avion / caméras / nuages / route recalés dans le
  nouveau repère, ressources régionales refaites ; région suivante préchargée
  dans un fil à part 60 km avant (fichiers + sol satellite) ; relief détaillé et
  ville procédurale construits progressivement (plus proches d'abord). Gel
  mesuré : ~0,3 s (3 s avant). `ACADEMIE_PROFIL_MONDE=1` chronomètre chaque
  constructeur. À faire : couleurs du sol lointain d'après imagerie, Brazzaville
  sur DEM (chunks à régénérer), ATIS/METAR/radio qui changent avec la région.
- Couche nuageuse : `meteo::Reglages::{sommet_m, trous}` (nuageux 1 100–1 800 m
  fragmenté, orageux 900–3 200 m couvert, brume jusqu'à 1 500 m) ; dans la
  couche : blanc ; au-dessus : ciel bleu, mer de nuages (`DessusCouche`).

Pipeline d'une nouvelle ville `<id>` (dans `apps/sim-natif`) :

```text
region.json (origine, eau{est0,nord0,cellule,nx,ny}, centres_urbains, indicatif_atc…)
zones.json / pois.json / progression.json (phases)
python tools/eau_region.py assets/regions/<id>
python tools/sol_region.py assets/regions/<id>
python tools/mnt_region.py assets/regions/<id>
python tools/osm_telecharger.py assets/regions/<id> --phase N --detail-min 1
python tools/aerodrome_osm.py assets/regions/<id>
ACADEMIE_REGION=<id> target/release/sim-bevy.exe --exporter-relief assets/regions/<id>/cache/relief.bin
python tools/open_buildings.py <id>   # bâtiments absents d'OSM (Google Open Buildings v3, ODbL)
blender -b --factory-startup --python tools/blender/osm_vers_glb.py -- --region assets/regions/<id> --tous
blender … --tous --maisons ; python tools/routes_region.py … ; python tools/marches_region.py …
```

## Règles de données (inchangées)

OSM (ODbL), Copernicus (Sentinel-2, DEM), ESA WorldCover (CC BY 4.0),
OurAirports et Natural Earth (domaine public). Jamais Google, jamais les
cartes AIP/VAC (on n'en reprend que des faits, redessinés).
