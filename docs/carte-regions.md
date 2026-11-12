# Carte jouable : Brazzaville, puis Pointe-Noire

Ce document décrit comment la carte 3D est fabriquée, stockée et chargée par le
jeu, entièrement **hors ligne** une fois les données téléchargées.

## Règles de données (non négociables)

| Règle | Comment c'est respecté |
| --- | --- |
| Pas d'images satellite Google, pas de tracé depuis Google Maps, aucune donnée Google redistribuée | Aucune requête vers Google dans les outils ni le jeu. Google Maps ne sert qu'à regarder, à la main, où sont les choses. |
| Données libres ou sous licence commerciale uniquement | Géométrie : **OpenStreetMap** (ODbL 1.0) via l'API Overpass. Coordonnées des aéroports : Wikipedia. Le reste est généré par nos propres outils. |
| Attribution ODbL | « © contributeurs OpenStreetMap » dans Paramètres → Crédits (`fleet::credits`) et dans `assets/regions/*/LICENCE.md`. |
| Mode hors ligne | Le jeu ne télécharge jamais rien : il lit `assets/regions/` (JSON + GLB). À défaut de fichiers, les JSON de Brazzaville sont embarqués dans le binaire. |

Chaque POI porte un champ `source` (`osm:way/50491968`, `Wikipedia …`) pour
retrouver l'origine de ses coordonnées.

## Arborescence

```text
apps/sim-natif/
├── assets/regions/
│   ├── schemas/poi.schema.json, zone.schema.json   formats JSON
│   ├── progression.json                            5 phases d'ouverture de la carte
│   ├── brazzaville/
│   │   ├── region.json, zones.json, pois.json      données (versionnées)
│   │   ├── eau.bin, LICENCE.md                     fleuve (grille OSM)
│   │   ├── chunks/<cx>_<cy>/lod{0,1,2}.glb         sortie Blender (pack téléchargeable)
│   │   └── cache/                                  OSM brut + relief (ignorés par git)
│   └── pointe-noire/ region.json, zones.json, pois.json
├── assets/monuments/<id>.glb                       monuments modélisés à part (à venir)
├── tools/osm_telecharger.py                        OSM → cache, par chunk
├── tools/blender/osm_vers_glb.py                   cache → GLB (3 LOD)
└── crates/sim-bevy/src/carte.rs                    chargement, LOD, culling, POI, progression
```

## Formats

- **POI** (`pois.json`) : `id`, `nom`, `type`, `latitude`, `longitude`,
  `altitude` (null = sol du jeu), `description`, `importance` (1–5), `modele`
  (GLB du monument ou null), `zone`, + `hauteur_m`, `interactif`, `source`.
- **Zone** (`zones.json`) : `id`, `nom`, `bbox` [lat_min, lon_min, lat_max,
  lon_max], `niveau_detail` (0 procédural … 3 OSM + monuments), `terrain`,
  `densite_batiments`, `densite_vegetation`, `routes_principales`, `phase`.

Les schémas complets sont dans `assets/regions/schemas/`. Un test Rust vérifie
les deux villes (ids uniques, zones existantes, bbox valides, importance 1–5).

## Chunks et LOD

- Grille de **3 km** dans le repère local de la région (mètres depuis
  l'aéroport : Est, Nord), `(cx, cy) = (floor(est/3000), floor(nord/3000))`,
  la même pour le script de téléchargement, Blender et le jeu.
- **LOD agressif** : LOD 0 (< 2,5 km de la caméra) = empreintes OSM, toutes les
  routes, sols de zones en mailles de 40 m, arbres ; LOD 1 (< 6 km) = boîtes des
  bâtiments ≥ 80 m², routes jusqu'aux tertiaires, mailles de 120 m ; LOD 2
  (< 14 km) = boîtes ≥ 400 m², grands axes, mailles de 300 m ; au-delà : rien
  (la ville procédurale et le relief restent). Hystérésis de 300 m.
- **Culling** : par distance (chunks retirés au-delà de 14 km) + frustum par
  le moteur. L'ancien LOD reste 1,5 s le temps que le nouveau se charge.
- Un chunk OSM chargé **masque la tuile procédurale** de la même case.
- Les objets sont posés sur le relief du jeu : `sim-bevy --exporter-relief`
  écrit `cache/relief.bin`, que Blender lit (même sol au centimètre près).

## Monuments et POI interactifs

- Un POI avec `hauteur_m` devient un **monument** : son GLB (`modele`) s'il
  existe, sinon une forme simple selon son type (tour vitrée, basilique avec
  clocher et toit vert, stade en anneau, mausolée sur socle, gare…). Les
  monuments sont donc modélisés **séparément** et remplacés sans toucher aux chunks.
- En vol, le POI pertinent le plus proche s'affiche en haut de l'écran (nom,
  distance, cap) ; **P** affiche sa description et sa zone.

## Progression (`progression.json`)

| Phase | Contenu | Condition |
| --- | --- | --- |
| 1 | Brazzaville centre (aéroport, Plateau, Poto-Poto, Bacongo, Mpila, fleuve) | dès le départ |
| 2 | Brazzaville périphérie (Ouenzé, Talangaï, Mfilou, Djiri, Djoué) + repères de Kinshasa | 600 XP + mission « circuit » |
| 3 | Pointe-Noire centre (aéroport, centre, port, Côte Sauvage, Lumumba) | 1 500 XP + « circuit », « montée » |
| 4 | Pointe-Noire périphérie (Loandjili, Ngoyo, raffinerie) | 2 500 XP + les 3 missions |
| 5 | Corridor Brazzaville – Pointe-Noire (RN1, CFCO) | 4 000 XP + les 3 missions |

Zone verrouillée : relief + ville procédurale seulement (pas de chunks OSM, ni
de monuments), et le panneau POI indique ce qu'il faut pour la débloquer.

## Commandes

```bash
# 1. Télécharger OSM (une fois, en ligne) — phase 1 de Brazzaville
python tools/osm_telecharger.py assets/regions/brazzaville --phase 1
# 2. Relief du jeu pour Blender
cargo run -p sim-bevy -- --exporter-relief assets/regions/brazzaville/cache/relief.bin
# 3. Générer les GLB (hors ligne)
blender -b --factory-startup --python tools/blender/osm_vers_glb.py -- --region assets/regions/brazzaville --tous
```

## Ce qui n'existe pas (encore)

- **Pont sur le Congo** : aucun pont ne franchit le fleuve entre Brazzaville et
  Kinshasa (le pont route-rail est un projet). Le grand pont haubané de
  Brazzaville est le **pont du 15 Août 1960**, sur la Corniche, le long du
  fleuve : il est modélisé. Autres ponts réels (OSM) : Djoué, Centenaire.
- **Pointe-Noire jouable** : les données (POI, zones, phases) sont prêtes, mais
  le monde (relief côtier, océan, piste 17/35 de FCPP) reste à construire. Le
  repère du jeu est centré sur FCBB ; Pointe-Noire aura sa propre origine
  (aéroport FCPP) pour garder la précision des flottants.
- **Phase 5** : le trajet de ~400 km entre les villes demande une origine
  flottante (recentrage du monde) et un relief à grande échelle.
- **Monuments modélisés** : les GLB de `assets/monuments/` sont à créer sous
  Blender ; en attendant, les formes simples s'affichent.

## Monuments modélisés (`tools/blender/monuments.py`)

| Monument | Modèle | Sources |
| --- | --- | --- |
| Tour Nabemba | cylindre Ø 30 m, 30 étages à bandeaux blancs / vitrage sombre, socle rond, 106 m | Wikipedia (hauteur, étages), empreinte OSM (Ø), allure vue du ciel |
| Basilique Sainte-Anne | croix latine, nef 85 m, transept 45 m, murs 14 m, toit très pentu bleu-vert, tour carrée + flèche à 8 pans, croix à 83 m | Wikipedia (dimensions, tuiles vertes), empreinte OSM (axe au 059°) |
| Mausolée Marien Ngouabi | esplanade dallée rose, bâtiment blanc 41 × 19 m, toit sombre à deux dômes | empreinte OSM (axe au 066°), allure vue du ciel |
| Mémorial Savorgnan de Brazza | bâtiment néoclassique en marbre, portique à 8 colonnes, statue de 6 m | Wikipedia (style, statue), empreinte OSM |
| Stade Massamba-Débat | ovale 228 × 216 m, pelouse, piste, gradins jusqu'à 22 m, tribune couverte | empreinte OSM (axe au 038°) |
| Gare de Pointe-Noire | corps 69 × 21 m, toit de tuiles, tour d'horloge | empreinte OSM (axe au 131°) |
| Basilique Sainte-Anne (refaite d'après photos) | toit de tuiles turquoise très pentu jusqu'à 6 m du sol, rangée d'arcs en ogive en pierre, murs crème, façade triangulaire en pierre et ogive orange, tour carrée + flèche à lucarnes, chevet pyramidal | photos fournies, Wikipedia, OSM |
| Tours jumelles de Mpila (Hilton) | deux tours de ~140 m en verre bleu, plan arrondi 60 × 42 m, bandeaux sombres aux tiers, couronne vitrée (restaurant tournant), socle de 5 niveaux | OSM (empreintes, 30 niveaux), presse Hilton (≈ 140 m, restaurant au 30ᵉ) |
| Pont du 15 Août 1960 (Corniche) | ouvrage de 894 m sur piles, partie haubanée 49 + 81 + 285 + 81 + 49 m, deux pylônes blancs, deux nappes de haubans | OSM (tracé), Wikipedia / Structurae / Setec (travées) ; hauteur des pylônes estimée |
| Aérogare de Maya-Maya | façade vitrée vert d'eau incurvée côté pistes, toit blanc en berceaux, 3 passerelles (remplace le bloc procédural) | OSM (251 × 134 m, axe 050°), photo aérienne fournie |
| Cathédrale du Sacré-Cœur | nef de brique 57 × 27 m, façade à deux tours carrées (panneaux ajourés blancs, balustrades), flèche blanche | OSM (way 731643099), photo fournie |
| Stade Massamba-Débat (refait) | gradins en secteurs rouge / bleu / jaune / vert, tribune Ouest couverte d'un toit blanc | vue satellite fournie |

Les photos servent de **référence visuelle** : les formes sont remodelées à la main
(scripts Blender), aucune photo n'est copiée ni utilisée comme texture (droits
d'auteur). Un pont (`type: pont`) est posé à l'altitude de son tablier
(`altitude` du POI) et remplace la chaussée OSM du pont, pas les maisons voisines.

Chaque POI à modèle porte `cap_deg` (orientation de l'axe long) ; le script des
chunks retire les bâtiments OSM correspondants (source `osm:way/…` ou rayon
d'exclusion par type) pour ne pas les doubler. Les formes restent simples
(quelques centaines de faces) : à affiner à la main sous Blender si besoin.

**Piège rencontré** : les coordonnées Wikipedia de la tour Nabemba sont à
~44 m de son empreinte OSM ; le modèle se retrouvait à côté de la tour OSM
(deux tours). Règle : pour un monument, prendre la position de l'empreinte OSM
et la citer en `source` (`osm:way/…`), ce qui garantit aussi son retrait des chunks.

**Phase 1 générée** : 16 chunks, ~180 000 bâtiments OSM, 234 Mo de GLB
(jusqu'à 22 Mo par chunk en LOD 0).

## Packs de carte (hors du dépôt git)

Les chunks ne sont **pas versionnés** (`.gitignore` : `assets/regions/*/chunks/`,
`cache/`, `packs/`, `dist/`). Ils se distribuent en **packs zip par phase**,
téléchargés une fois puis utilisés hors ligne :

```bash
python tools/pack_region.py creer assets/regions/brazzaville --phase 1     # → dist/brazzaville-phase1.zip
python tools/pack_region.py installer dist/brazzaville-phase1.zip         # vérifie puis copie dans assets/
python tools/pack_region.py verifier assets/regions/brazzaville            # fichiers présents et intacts
```

- Contenu : `manifest.json` (région, phase, chaque fichier avec taille et
  SHA-256, attribution ODbL), `LICENCE.md`, `chunks/<cx>_<cy>/lod{0,1,2}.glb`.
- L'installation vérifie **tout** le pack (tailles, SHA-256, chemins sans `..`)
  avant d'écrire, puis note le manifeste dans `assets/regions/<id>/packs/`.
- Brazzaville phase 1 : 45 fichiers, 234 Mo → **75 Mo** compressés.
- Sans pack installé, le jeu reste jouable : relief, sol satellite, fleuve,
  ville procédurale et monuments (qui, eux, sont versionnés : 0,7 Mo).
- Pour régénérer au lieu de télécharger : `osm_telecharger.py` → relief →
  Blender (voir « Commandes » ci-dessus).
- À faire : héberger les packs (serveur de mises à jour du backend Java, qui
  sait déjà servir des mises à jour différentielles) et les télécharger depuis
  le jeu ; compresser les maillages (meshopt / Draco) pour réduire encore.

## Rendu haute définition (imagerie aérienne 30 cm)

Objectif : le rendu d'un vrai vol, comme MSFS, c'est-à-dire **l'imagerie aérienne
réelle sous la ville**, et non des modèles faits main.

| Élément | Où | Détail |
| --- | --- | --- |
| Imagerie | `tools/maxar_hd.py` | mosaïque **Maxar 2019 Kinshasa-Brazzaville, 30 cm/pixel** (OpenAerialMap, HOT), tuiles zoom 17 → une image 2048 px par chunk (≈ 1,6 m/pixel, marge de 96 m), voile atténué |
| Sol HD | `hd.rs` | maillage drapé sur le relief **affiché** (+0,6 m, pas de 40 m), y compris le fleuve (vraie eau, bancs de sable, berges), chargé en tâche de fond pour les chunks à < 4,5 km |
| Toits HD | `hd.rs` + UV Blender | toits OSM texturés par l'image du chunk (UV planes) : vraies couleurs vues d'en haut |
| Moteur | `render.rs` | préréglage Haut : occlusion ambiante (SSAO) + SMAA |

| Imagerie fine | `tools/maxar_hd.py --fin`, `hd.rs` | sous-tuiles de 1 km (3 × 3 par chunk) en 2048 px depuis le zoom 18 (≈ 0,5 m/pixel), drapées 10 cm au-dessus de la couche du chunk, à moins de 1,3 km de la caméra |
| Toits nets | `osm_vers_glb.py`, `hd.rs` | chaque toit est rattaché à sa sous-tuile fine (matériau `toit_…@i_j`) et porte un 2ᵉ jeu d'UV (TEXCOORD_1) cadré sur elle (marge 30 m) ; le jeu lui donne l'image fine dès qu'elle est chargée, sinon celle du chunk |
| Façades | `decor.rs`, `facades.rs`, `osm_vers_glb.py` | murs en matériaux `mur_k` (maisons ≤ 8 m) ou `facade_k` (immeubles), UV de façade (travée 3 m × étage 3,2 m) dans le 2ᵉ jeu d'UV ; textures procédurales (fenêtre à grille + soubassement latérite / baie vitrée à meneaux + nez de dalle) teintées par la couleur du mur |
| Piétons | `tools/marches_region.py` → `marches.json`, `pietons.rs` | 9 marchés OSM : étals bâchés et foule (tissus wax, pagnes, bassines sur la tête) sur les trottoirs des rues à moins de 80 m — les halles OSM couvrent le marché lui-même ; à Maya-Maya, passagers devant l'aérogare, agents de piste en gilet orange et véhicules de service (tracteurs à bagages, citerne, follow-me) ; visibles sous 400 m sol, animés à moins de 900 m |
| Arbres réels (dev) | `tools/arbres_hd.py`, `arbres.rs` | houppiers détectés sur l'imagerie fine (indice de vert, couleur sombre, texture ombrée ≠ pelouse lisse, un arbre par maximum local, rayon = distance au bord de la tache) : 281 000 arbres sur le centre ; un arbre 3D (tronc + houppier aplati) à chaque emplacement, maillage fusionné par chunk construit en tâche de fond, chargé à moins de 2,2 km. Données dérivées de l'imagerie NC → `assets/dev-only/` |
| Circulation | `tools/routes_region.py` → `routes.bin`, `trafic.rs` | 6 152 voies OSM (1 781 km, 435 Ko, versionné, ODbL) ; jusqu'à 1 500 véhicules (voitures, taxis verts, minibus, camions) dans un rayon de 1,5 km autour de la caméra, conduite à droite, vitesse selon la classe de route, enchaînement aux carrefours, nombre selon l'heure (pointes 7 h–9 h 30 et 16 h 30–19 h 30), phares la nuit, masqués au-dessus de 1 200 m sol |

**⚠ Licence : CC BY-NC 4.0 = NON COMMERCIALE.** Les images vont dans
`assets/dev-only/` (ignoré par git), ne sont jamais mises dans un pack et le jeu
s'en passe s'il ne les trouve pas (sol Sentinel-2). **Avant toute diffusion**,
acheter une imagerie sous licence commerciale permettant la redistribution dans
un jeu (Maxar, Airbus Pléiades/Pléiades Neo, Planet SkySat…) : même chaîne,
seule la source des tuiles change.

Limites actuelles : murs des bâtiments non texturés (couleur unie), arbres
procéduraux, ombres de la photo qui ne suivent pas le soleil du jeu.

## Vue satellite et vraies couleurs

- **Sol** : image couleur vraie **Copernicus Sentinel-2** (scène
  S2B_33MWR_20220611, 11/06/2022, sans nuages, 10 m/pixel), reprojetée sur la
  région par `tools/sentinel_sol.py` → `assets/regions/brazzaville/sol.jpg`
  (3,2 Mo, mipmaps calculées au chargement). Licence : données Copernicus
  libres, usage commercial compris, mention « Contains modified Copernicus
  Sentinel data 2022 » (dans les crédits). EOX « Sentinel-2 cloudless » a été
  écarté : non commercial.
- **Vue satellite** en vol : touche **B** (caméra à la verticale de l'avion,
  Nord en haut), molette = altitude de 150 m à 8 km.
- **Toits** : maisons à toit en tôle à deux pentes ; palette calibrée à l'œil
  sur la vue satellite (tôle rouillée foncée dominante, tôle galvanisée, toits
  clairs, rouges, bleus, verts), tirée au hasard par bâtiment. Immeubles et
  bâtiments d'activité : toits plats gris, clairs ou beige.
- **Rues** : grands axes goudronnés, rues de quartier en terre (sauf
  revêtement indiqué dans OSM). Plus d'aplats de couleur par zone (le sol
  satellite les remplace ; `--sols` pour les remettre).
- **Ce qu'on ne fait pas** : relever la couleur de CHAQUE maison sur une image
  satellite. Avec Google c'est interdit (règle du projet et conditions de
  Google) ; Sentinel-2 est trop grossier (10 m) pour voir un toit. Pour des
  toits exacts, il faudrait une imagerie très haute résolution sous licence
  commerciale (Maxar, Airbus Pléiades…) ou des photos de drone propres.
- **Aérodrome recalé sur l'imagerie 30 cm** (`tools/aerodrome_osm.py` →
  `aerodrome.json`) : piste mesurée sur l'image (bandes de bord à −24 / +20 m de
  l'axe OSM, seuils à ±1 646 m) → centre 275,5 m N / 0,8 m O du point de
  référence, cap 050,07°, 3 292 m. Voies de circulation (38) et aires de trafic
  (8) tracées depuis la géométrie OSM (ODbL) au lieu des rectangles faits main ;
  feux bleus le long des voies réelles. Sur l'aérodrome, la photo HD est plaquée
  à +12/14 cm (roues, feux de piste et PAPI au-dessus) et les routes OSM y sont
  coupées. Vérifié : feux de seuil sur les bandes de seuil réelles, avion
  aligné sur l'axe réel.

## Captures

![Bacongo en LOD 0 : bâtiments et rues OSM, parc boisé, POI du stade](images/carte-osm-bacongo.png)
![Finale 05 : chunks OSM au premier plan, ville procédurale au loin](images/carte-osm-finale.png)
![Toits en tôle à deux pentes sur sol Sentinel-2, aérodrome recalé](images/carte-toits-satellite.png)
![Vue satellite (touche B) au-dessus de FCBB](images/carte-vue-satellite-fcbb.png)
![Basilique Sainte-Anne (flèche) et tour Nabemba (bandeaux) sur le Plateau](images/carte-monuments-plateau.png)
![Pont haubané du 15 Août sur la Corniche](images/carte-m_pont.png)
![Tours jumelles de Mpila](images/carte-m_tours.png)
![Basilique Sainte-Anne refaite d'après photos](images/carte-m_basilique.png)
![Aérogare de Maya-Maya](images/carte-m_aerogare.png)

## Performances (mesurées le 12/11/2026)

Machine de test : GPU **intégré** AMD Radeon (Vulkan), build `--release`, survol
de l'ouest de Brazzaville à 80 m sol, toute la ville chargée (chunks OSM, imagerie
HD, arbres, circulation, piétons). Outil : `ACADEMIE_PERF=secondes`
(+ `ACADEMIE_GRAPHISMES=bas|moyen|haut`, `ACADEMIE_SANS=chunks,hd,arbres,trafic,pietons`,
`ACADEMIE_FENETRE=LxH`).

| Préréglage | Avant | Après optimisation |
| --- | --- | --- |
| Haut (ombres, SSAO, SMAA, bloom) | 11,6 i/s | 17,8 i/s |
| Moyen (ombres, MSAA ×2) | 13,5 i/s | 20,3 i/s |
| Bas | 24,5 i/s | **32,7 i/s** |

Diagnostic : le nombre d'images ne dépend pas de la taille de la fenêtre, et
remonte à 59 i/s en regardant le ciel → la limite est la **géométrie dessinée**
(et redessinée dans chaque cascade d'ombre). Optimisations faites :

- niveaux de détail plus courts (LOD 0 < 1,2 km, LOD 1 < 3,5 km, LOD 2 < 10 km) ;
- ombres du bâti des chunks seulement en LOD 0 et en préréglage Haut ; relief
  sans ombre ; 3 cascades jusqu'à 1,5 km (au lieu de 4 jusqu'à 3 km) ;
- relief découpé en tuiles de 3 km (culling par frustum) au lieu d'un seul
  maillage de 540 000 triangles ;
- arbres par sous-tuile de 1 km chargés à moins de 1,2 km, houppier à 5 pans ;
  imagerie fine à moins de 1 km ;
- **préréglage par défaut selon la carte graphique** : Bas sur GPU intégré,
  Haut sur GPU dédié (modifiable dans Options).

Prochaine étape pour aller plus loin : découper aussi les chunks OSM en
sous-tuiles (culling fin), fusionner les matériaux de toits et murs (moins
d'appels de dessin), instancier véhicules et piétons.

## Ville la nuit

| Élément | Où | Détail |
| --- | --- | --- |
| Fenêtres allumées | `decor.rs`, `facades.rs` | textures de façade en atlas de 8 travées × 8 étages (le matériau les répète tous les 24 × 25,6 m) + masque émissif : ~45 % des fenêtres de maisons, ~35 % des bureaux allumées, en ampoule chaude, néon ou lueur de télévision ; intensité selon l'heure |
| Lampadaires | `eclairage.rs` | 8 617 lampes au sodium (orangées) le long des voies OSM principales (tous les 32 m des deux côtés sur les grands axes, 40–55 m d'un côté ailleurs), un maillage par tuile de 3 km ; projecteurs de 25 m sur le pourtour des aires de trafic de Maya-Maya |
| Heure | `world.rs` | `nuit(h)` : allumage entre 17 h 45 et 18 h 45, extinction entre 5 h 45 et 6 h 30. Dev : `ACADEMIE_HEURE=22`, `ACADEMIE_HEURE_FIGE=1` |

Performances : la nuit est plus légère que le jour (moins visible) : 43 i/s en Bas
sur GPU intégré.

## Balisage lumineux de FCBB (`balisage.rs`)

Disposition réglementaire OACI (Annexe 14, piste avec approche de précision CAT I),
pas un relevé exact de FCBB — 1 522 feux :

| Feux | Disposition |
| --- | --- |
| Bords de piste | blancs tous les 60 m, jaunes sur les 600 derniers mètres (sens 05) |
| Axe de piste | tous les 15 m, blancs ; alternés rouge/blanc de 900 à 300 m de la fin, rouges sur les 300 derniers m |
| Zone de toucher (05) | barrettes de 3 feux blancs de part et d'autre de l'axe, tous les 30 m sur 900 m |
| Seuil 05 / extrémité | rangée verte + barres de flanc / rangée rouge (feux omnidirectionnels : sens préférentiel 05) |
| Rampe d'approche | 05 : barrettes de 5 feux tous les 30 m sur 900 m, barre transversale à 300 m ; 23 : 420 m |
| Voies de circulation (OSM) | axe vert tous les 30 m, bords bleus tous les 60 m |
| PAPI 05 | 4 boîtiers rouge/blanc selon la pente |

Un vrai feu se voit à des kilomètres : la taille affichée de chaque feu grandit avec
la distance pour garder ~2,5 pixels à l'écran (« light points »). Allumés jour et
nuit (pâles de jour, éclatants de nuit).
