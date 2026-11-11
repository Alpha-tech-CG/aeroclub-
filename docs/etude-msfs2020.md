# Étude : comment est construit Microsoft Flight Simulator 2020, et ce qu'APV peut en tirer

*Académie de Pilotage Virtuelle (APV), base FCBB (Brazzaville). Étude rédigée le 11/11/2026.*

> **Règle de l'étude (méthode « clean room »).** On étudie ce que MSFS *fait* et *comment c'est organisé*,
> à partir de sources publiques (documentation du SDK, articles, presse technique). On ne copie
> ni code, ni fichiers `.cfg` d'avions, ni modèles, ni textures, ni sons, ni noms commerciaux.
> Les noms de fichiers MSFS cités ici servent à expliquer une architecture, pas de format à imiter tel quel.
> Méthode reprise du skill `replica-recon` : sources d'abord, périmètre, matrice, « ce qui ne se copie pas », dimensionnement.

---

## 0. En une page

MSFS 2020 (Asobo Studio pour Microsoft, sorti en août 2020) repose sur **cinq blocs** bien séparés :

1. **Un moteur maison** (C++, DirectX 11 puis DirectX 12 en option) qui fait tourner la boucle de jeu, le rendu et le streaming.
2. **Un modèle de vol piloté par des données** : chaque avion est décrit par des fichiers texte
   (`flight_model.cfg`, `engines.cfg`, `systems.cfg`…). Le moteur découpe l'avion en **surfaces**
   aérodynamiques et calcule les forces sur chacune.
3. **Un monde streamé depuis le cloud** : imagerie et relief Bing Maps (plusieurs pétaoctets sur Azure),
   bâtiments générés par IA (Blackshark.ai), photogrammétrie sur quelques centaines de villes, cache disque.
4. **Une couche « contenu »** : avions, cockpits et instruments sont des *paquets* (glTF + config + instruments
   en HTML/JS ou en WebAssembly), qui lisent et écrivent l'état de la simulation via des **SimVars**.
5. **Des services en ligne** : météo réelle (Meteoblue), trafic réel, multijoueur, voix ATC synthétisées, boutique.

**Ce qu'APV doit retenir :** l'idée centrale de MSFS n'est pas sa photogrammétrie, c'est **la séparation stricte
entre un noyau de simulation, des données qui décrivent les avions, un bus de variables partagé et un rendu
qui ne fait qu'afficher**. Notre projet a déjà le bon squelette (crate `fdm` sans rendu, client Bevy,
backend Java). Les prochaines étapes rentables sont : **pas de temps fixe**, **avions décrits par fichiers**,
**un bus de variables type SimVars**, puis **un monde en tuiles autour de Brazzaville** avec des données libres.
Le « monde entier streamé » est hors de portée et, pour une école de pilotage hors ligne, inutile.

---

## 1. Sources publiques utilisées

| # | Source | Ce qu'elle apporte |
| --- | --- | --- |
| 1 | [SDK MSFS : `flight_model.cfg` – section AERODYNAMICS](https://docs.flightsimulator.com/html/Content_Configuration/SimObjects/Aircraft_SimO/flight_model/aerodynamics.htm) | paramètres aéro, modèle « legacy » vs « modern » |
| 2 | [SDK MSFS : tutoriel « Defining a flight model »](https://docs.flightsimulator.com/html/Samples_And_Tutorials/Tutorials/Defining_A_Flight_Model.htm) | démarche de réglage d'un avion |
| 3 | [SDK MSFS 2024 : Basic aerodynamics](https://docs.flightsimulator.com/msfs2024/html/7_Samples_Tutorials/Tutorials/Tuning_The_Flight_Model/Basic_Aerodynamics.htm) et [Aircraft geometry](https://docs.flightsimulator.com/msfs2024/retail/samples-tutorials/tutorials/tuning-the-flight-model/geometry/aircraft-geometry/) | surfaces, géométrie simplifiée (doc 2024, même principe) |
| 4 | [SDK MSFS : WASM gauges](https://docs.flightsimulator.com/html/mergedProjects/How_To_Make_An_Aircraft/Contents/Instruments/Creating_WASM_Gauges.htm) et [JavaScript / Coherent](https://docs.flightsimulator.com/html/Programming_Tools/JavaScript/JavaScript.htm) | instruments en WebAssembly ou HTML/JS |
| 5 | [MSFS Avionics Framework (dépôt public Microsoft)](https://microsoft.github.io/msfs-avionics-mirror/docs/getting-started/creating-your-first-component) | organisation d'un instrument « glass cockpit » |
| 6 | [Asobo – « Designing Terrain System » (L. Fuentes, PDF)](https://www.asobostudio.com/files/inline-images/Designing_Terrain_System_Fuentes_Lionel.pdf) | conception du système de terrain (présentation technique) |
| 7 | [Game Developer – « Head in the cloud »](https://www.gamedeveloper.com/game-platforms/head-in-the-cloud-i-flight-simulator-i-s-cutting-edge-tech-today-and-tomorrow) | streaming Azure, données Bing |
| 8 | [TechCrunch – Blackshark.ai](https://techcrunch.com/2020/08/17/meet-the-startup-that-helped-microsoft-build-the-world-of-flight-simulator) | 1,5 milliard de bâtiments générés par IA depuis l'imagerie 2D |
| 9 | [Microsoft Game Dev blog](https://developer.microsoft.com/en-us/games/blog/microsoft-flight-simulator-the-future-of-game-development/) et [Xbox Wire](https://news.xbox.com/en-us/?p=125901) | vue d'ensemble, données du monde |
| 10 | [Meteoblue – météo en direct dans MSFS](https://www.meteoblue.com/en/blog/article/show/40088_meteoblue+live+weather+data+in+Microsoft+Flight+Simulator) | origine de la météo réelle |
| 11 | [PC Gamer – nuages volumétriques](https://www.pcgamer.com/flight-simulators-volumetric-clouds-are-stunning-in-new-images-and-in-motion) | rendu des nuages |
| 12 | [Wikipedia – MSFS 2020](https://www.wikipedia.com/wiki/Microsoft_Flight_Simulator_2020) | chronologie, mises à jour (DX12, DLSS…) |

*Limites :* une partie de la doc en ligne est désormais celle de MSFS 2024 ; les principes décrits (surfaces,
fichiers cfg, SimVars, WASM) sont les mêmes que pour 2020, mais certains détails ont pu évoluer. Les chiffres
de volume de données varient selon les sources (« plus de 2 Po » à « 2,5 Po ») : ordre de grandeur seulement.

---

## 2. L'architecture de MSFS, expliquée simplement

```text
                        ┌───────────────────────── SERVICES EN LIGNE (Azure) ─────────────────────────┐
                        │ imagerie+relief Bing │ photogrammétrie │ météo Meteoblue │ trafic réel │ MP  │
                        │ voix ATC (synthèse vocale) │ boutique / Content Manager │ comptes Xbox      │
                        └───────────────▲───────────────────────────▲──────────────────────────────────┘
                                        │ streaming + cache disque  │
┌───────────────────────────────────────┴───────────────────────────┴──────────────────────────────────┐
│                                 MOTEUR ASOBO (C++, DX11 / DX12)                                      │
│                                                                                                      │
│   ┌──────────────┐   ┌────────────────────┐   ┌──────────────────┐   ┌───────────────────────────┐  │
│   │ Entrées      │──►│ SIMULATION         │◄─►│ SimVars          │◄─►│ Contenu avion             │  │
│   │ (joystick…)  │   │ modèle de vol      │   │ (bus de          │   │ instruments HTML/JS (Coh.)│  │
│   └──────────────┘   │ moteurs, systèmes  │   │  variables       │   │ instruments/modules WASM  │  │
│                      │ météo, sol, IA     │   │  nommées+unités) │   │ « model behaviors » (XML) │  │
│                      └─────────┬──────────┘   └───────▲──────────┘   └───────────────────────────┘  │
│                                │                      │                                             │
│   ┌────────────────────────────▼───────┐       ┌──────┴──────────┐                                  │
│   │ MONDE : tuiles terrain (quadtree), │       │ SimConnect      │◄── programmes externes            │
│   │ LOD, bâtiments, végétation, aéroports│     │ (API client)    │    (cockpits maison, outils…)     │
│   └────────────────────────────┬───────┘       └─────────────────┘                                  │
│                                ▼                                                                     │
│   RENDU PBR : atmosphère, nuages volumétriques, ombres, cockpit 3D ; AUDIO (Wwise)                    │
└──────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 2.1 Moteur et boucle de jeu

- Moteur **propriétaire d'Asobo** (C++). Rendu **DirectX 11** à la sortie, **DirectX 12** ajouté en bêta en 2021,
  puis upscaling (DLSS / FSR) en 2022.
- La boucle se résume à : *lire les entrées → avancer la simulation (vol, systèmes, météo, trafic) → mettre à jour
  le monde (charger/décharger des tuiles) → rendre l'image → jouer le son*. Le streaming et la décompression
  tournent sur d'autres threads.
- Point faible connu à la sortie : beaucoup de travail sur le **thread principal**, donc des performances
  souvent limitées par le CPU dans les grandes villes et avec des avions complexes. Plusieurs mises à jour ont
  surtout servi à mieux répartir le travail.
- **Leçon pour APV :** la simulation doit avoir son propre rythme (pas de temps fixe) et ne jamais attendre le
  réseau ou le disque. On le fait déjà pour le backend (thread dédié dans `net.rs`) ; il faut le faire aussi pour
  le chargement du terrain.

### 2.2 Modèle de vol : aérodynamique, moteur, systèmes

**Deux modèles coexistent dans MSFS 2020 :**

| | Modèle « legacy » (hérité de FSX) | Modèle « modern » |
| --- | --- | --- |
| Principe | coefficients globaux + tables (CL selon l'incidence, dérivées de stabilité) | l'avion est découpé en **surfaces** (aile en segments, stabilisateur, dérive, fuselage) ; pour chaque surface, vent relatif local → incidence locale → forces |
| Effets obtenus | doivent être ajoutés à la main (par ex. amortissement en tangage) | sortent naturellement du calcul (amortissement, effet du dérapage, décrochage d'une aile, souffle…) |
| Réglage | on règle chaque coefficient | les coefficients globaux du cfg deviennent des **cibles** que le moteur répartit sur les surfaces |

**Comment un avion est décrit (fichiers texte du paquet avion) :**

| Fichier | Contenu (en résumé) |
| --- | --- |
| `aircraft.cfg` | identité, variantes/livrées, renvois vers les autres fichiers |
| `flight_model.cfg` | masse et centrage, réservoirs, géométrie (surfaces d'aile/empennages, longueur et diamètre du fuselage), coefficients aéro et tables, volets, points de contact (roues, saumons, queue) |
| `engines.cfg` | type de moteur (piston, turbopropulseur, réacteur), puissance, hélice (diamètre, tables de rendement), démarrage |
| `systems.cfg` | électricité (batteries, alternateurs, bus, circuits), éclairage, pitot/statique, freins, autopilote… |
| `cockpit.cfg`, `cameras.cfg`, `panel.cfg` | instruments, vues caméra, déclaration des écrans/jauges |
| `sound.xml` + banques son | sons liés à des variables (régime, vitesse, contact sol) |

**SimVars : le « bus » de la simulation.** Tout l'état est exposé sous forme de variables nommées avec unités,
par familles : `A:` (variables avion, ex. vitesse indiquée en nœuds), `L:` (variables locales créées par un avion),
`K:` (événements/commandes, ex. « sortir les volets »), `E:` (environnement), puis `B:` (événements d'entrée, ajoutés
plus tard). Les instruments, les animations du modèle 3D, les sons et les programmes externes lisent tous ce même bus.
C'est ce qui rend le système extensible.

**Leçon pour APV :** notre `fdm` correspond aujourd'hui au **modèle « legacy »** (dérivées de stabilité globales),
ce qui est le bon point de départ. Les deux évolutions qui comptent :
1. **sortir les coefficients du code** (`Aircraft::cessna_172()`) vers des fichiers de données par avion ;
2. passer, plus tard, à un **modèle par surfaces simplifié** (théorie des bandes : 6 à 10 tronçons par aile +
   empennages), qui donne gratuitement le décrochage dissymétrique et la vrille prévus en « Phase 2 » de la spec.

### 2.3 Streaming du monde : terrain, tuiles, photogrammétrie, LOD, cache

- **Données :** imagerie aérienne et relief Bing Maps, hébergés sur Azure (plusieurs pétaoctets).
  La vraie **photogrammétrie** (maillages 3D scannés) ne couvre que quelques centaines de villes.
  Ailleurs, **Blackshark.ai** a généré environ 1,5 milliard de bâtiments par IA à partir de l'imagerie 2D
  (avec des erreurs visibles, reconnues par l'éditeur). La végétation est placée de façon procédurale à partir
  de la classification du sol.
- **Découpage :** la planète est découpée en **tuiles hiérarchiques** (quadtree) : chaque tuile se subdivise en
  4 tuiles plus détaillées. Près de la caméra on charge les niveaux fins, au loin les niveaux grossiers (LOD).
- **Cache :** un *rolling cache* sur disque garde ce qui a déjà été téléchargé ; un *manual cache* permet de
  pré-télécharger une région pour voler hors ligne. Sans réseau, le jeu retombe sur un monde de base installé
  localement (moins détaillé).
- **Aéroports :** environ 37 000 aéroports générés automatiquement, plus des aéroports faits main par Asobo
  et par des tiers.
- **Leçon pour APV :** la spec (hors ligne, packs régionaux, chunks de 4 km) est **déjà le bon modèle** : c'est
  l'équivalent du *manual cache* de MSFS, mais produit par nous. On reprend le quadtree, le LOD par distance
  et le cache disque, sans le cloud.

### 2.4 Météo et atmosphère

- **Météo réelle** fournie par **Meteoblue** (modèles + observations), puis mélange avec les METAR des aéroports.
  Préréglages (ciel clair, orages…) et météo personnalisée par couches (vent, température, pression, nuages,
  précipitations).
- La météo **agit sur le vol** : vent par couches, turbulence, ascendances thermiques et dynamiques,
  givrage, densité de l'air.
- **Atmosphère :** ciel physique (diffusion de la lumière par l'air et les particules), brume selon la distance.
- **Leçon pour APV :** notre `fdm` a déjà vent par altitude, rafales, givrage par couche et ISA. Il manque
  surtout le **lien visuel** (nuages, brume, ciel) et un **format de météo** commun aux scénarios.

### 2.5 Rendu

- **PBR** (matériaux métal/rugosité, comme glTF), éclairage physique, ombres en cascades, anti-aliasing temporel.
- **Nuages volumétriques** calculés par *ray marching* (on avance pas à pas dans un volume de densité),
  éclairés par le soleil, ce qui coûte cher sur le GPU (c'est un réglage majeur des presets).
- Cycle jour/nuit complet, éclairage des villes la nuit, effets de pluie sur le pare-brise.
- **Leçon pour APV :** Bevy fournit déjà le PBR, les ombres, le brouillard volumétrique et le bloom.
  Un ciel physique et des nuages simples sont faisables ; des nuages volumétriques de qualité MSFS
  demandent un vrai travail de shader : à garder pour plus tard, avec un repli simple (couches/sprites).

### 2.6 Avions et cockpits

- **Modèles 3D en glTF** (avec extensions maison pour les matériaux), plusieurs LOD, cockpit 3D séparé,
  animations des gouvernes, du train, de l'hélice pilotées par les SimVars (« model behaviors », écrits en XML).
- **Instruments :**
  - jauges classiques et écrans « glass » écrits en **HTML/CSS/JavaScript**, affichés par un moteur web embarqué
    (Coherent GT) sur des textures du cockpit ;
  - ou code **C/C++ compilé en WebAssembly** (WASM) pour les avions complexes (performances, protection du code).
- Tout cela est livré sous forme de **paquets** (dossier *Community*, fichiers de manifeste) construits par l'outil
  de l'SDK.
- **Leçon pour APV :** pour nous, inutile d'embarquer un moteur web. Les instruments se dessinent **en Rust**
  dans une texture (Bevy sait rendre vers une texture) et se lisent depuis le bus de variables. Notre six-pack
  2D en surimpression est la bonne V1 ; la V2 le place sur un tableau de bord 3D.

### 2.7 SimConnect et le SDK de modules

- **SimConnect** est une API client : un programme externe (ou un module WASM) déclare les variables qui
  l'intéressent, demande à les recevoir à une certaine fréquence, et peut envoyer des événements
  (« mettre les gaz à 50 % »). C'est ce qui permet les cockpits maison, les applications d'instructeur,
  les enregistreurs de vol, les outils de cartes.
- **Leçon pour APV :** pour une école, c'est **très** intéressant : un **poste instructeur** (déclencher une panne,
  changer le vent, suivre l'élève sur une carte) n'est rien d'autre qu'un client de ce type.
  Une petite API locale (WebSocket ou UDP) sur notre bus de variables suffit.

### 2.8 Audio

- Moteur audio **Wwise** (Audiokinetic) : sons organisés en banques, déclenchés et modulés par les SimVars
  (régime moteur, vitesse, contact des roues, vent), audio 3D (intérieur/extérieur du cockpit).
- **Leçon pour APV :** notre son moteur synthétisé (aucun fichier, zéro problème de licence) est un bon choix.
  À ajouter : vent selon la vitesse, roulage, alarme de décrochage, et la spatialisation (Bevy audio ou Kira).

### 2.9 Multijoueur, ATC, trafic, IA

- **Multijoueur** via des serveurs Azure (tous les joueurs / groupes privés).
- **ATC** : arbre de dialogue par menus, voix **synthétisées** (synthèse vocale Azure), clairances standard.
- **Trafic** : trafic IA généré, et trafic réel issu de données de vols en direct.
- **IA** : surtout dans la *production* du monde (bâtiments générés par apprentissage automatique) et dans
  la synthèse vocale ; le copilote et le trafic restent des automates classiques.
- **Leçon pour APV :** la spec a raison : **pas de multijoueur avant un solo stable.** Le multijoueur qui a du
  sens pour une école est **instructeur + élève** (2 à 10 personnes), pas un monde massif. Un ATC simplifié
  scripté (phraséologie FR/EN de Brazzaville) avec synthèse vocale hors ligne a beaucoup plus de valeur
  pédagogique qu'un trafic mondial.

---

## 3. Ce qu'on ne peut pas (et ne doit pas) reproduire

| Élément MSFS | Pourquoi c'est hors de portée ou interdit | Ce qu'on fait à la place |
| --- | --- | --- |
| Monde entier streamé (pétaoctets Bing/Azure) | données sous licence Microsoft, coût d'hébergement énorme | une région FCBB de 50 à 100 km, en pack hors ligne |
| Photogrammétrie Bing, bâtiments Blackshark | données et technologies propriétaires | bâtiments procéduraux depuis OSM, modèles Blender pour l'aéroport |
| Imagerie Bing / Google | redistribution interdite | Sentinel-2 (10 m, libre avec mention) ou textures procédurales par type de sol |
| Météo Meteoblue en direct | contrat commercial | scénarios météo hors ligne ; plus tard, METAR publics en option |
| Trafic réel en direct | flux commerciaux | quelques avions IA scriptés autour de FCBB |
| Moteur web Coherent GT, Wwise | licences commerciales (Wwise est gratuit sous un seuil de budget, à vérifier) | instruments en Rust ; audio Bevy/Kira |
| Avions, cockpits, sons, `.cfg` d'Asobo | œuvres protégées, CLUF du SDK | nos propres avions (Blender), nos propres coefficients |
| Marques (« Cessna », « Piper », « Diamond ») | marques déposées | à terme, noms génériques ou autorisation (cf. spec §10) |

---

## 4. Où en est APV (état au 11/11/2026)

> **Mis à jour le 12/11/2026 :** pas de temps fixe, bus de variables, manette configurable, avions
> en fichiers, vols de référence et ciel/brume sont faits. Détail et écarts restants :
> [`mise-a-jour-architecture-2026-11.md`](mise-a-jour-architecture-2026-11.md).

| Bloc | Existant | Observation |
| --- | --- | --- |
| Noyau de vol `fdm` | 6 DDL, dérivées de stabilité, décrochage, ISA, vent par couche + rafales, givrage, carburant, pannes, électrique, trim, effet de sol, QNH, 3 avions, tests unitaires | équivalent du modèle « legacy » ; **les coefficients sont dans le code Rust** |
| Pas de temps | `step_with_terrain(dt)` appelé dans `Update` avec le `dt` de l'image (plafonné à 1/20 s), découpé en sous-pas de 1/240 s | stable, mais **dépend de la fréquence d'image** : pas déterministe, pas rejouable |
| Monde | 1 tuile de 4 km, relief par fonction mathématique, piste, taxiways, PAPI, terminal en cubes | pas de streaming, pas de vraies données, coordonnées en `f32` |
| Rendu | Bevy 0.15 / wgpu, lumière directionnelle avec ombres, cycle horaire | pas de ciel physique, pas de nuages, pas de presets graphiques |
| Instruments | six-pack 2D en surimpression, guidage ILS, HUD | bonne V1 |
| Audio | son moteur synthétisé | bon choix de licence |
| Entrées | clavier | **manette prioritaire dans la spec, pas encore là** |
| Interface / jeu | pages, compte, formation, quiz, carnet, carrière, missions, tableau de bord | plus avancé que nécessaire à ce stade par rapport au monde et au vol |
| Backend Java | auth JWT + code de confirmation, catalogue, mises à jour, progression, leçons | équivalent de la partie « comptes / Content Manager » de MSFS |

---

## 5. Tableau de synthèse : MSFS fait → nous pouvons faire

Priorité : **P0** tout de suite, **P1** prochain trimestre, **P2** plus tard, **—** hors périmètre.
Difficulté : **S** quelques jours, **M** quelques semaines, **L** un trimestre, **XL** hors de portée.

| Domaine | MSFS fait | APV peut faire | Priorité | Difficulté |
| --- | --- | --- | --- | --- |
| Boucle | simulation découplée du rendu | `FixedUpdate` Bevy à 120 Hz pour `fdm`, interpolation de l'affichage | P0 | S |
| Données avion | `flight_model.cfg`, `engines.cfg`, `systems.cfg` | `aircraft/<code>/avion.toml` (masse, géométrie, aéro, moteur, systèmes) lu par `fdm` | P0 | S–M |
| Bus d'état | SimVars (`A:`, `L:`, `K:`) | registre `SimVars` (nom, unité, valeur) + événements, rempli par `fdm` après chaque pas | P0 | M |
| Entrées | joysticks, palonniers, remappage | manette Xbox/PS (Bevy/gilrs), courbes, zones mortes, remappage en TOML | P0 | S–M |
| Vérification | équipes de test, pilotes réels | « vols de référence » automatiques comparés au manuel de vol (Vs, Vy, taux de montée, distance de décollage) | P0 | S |
| Modèle de vol | modèle par surfaces | théorie des bandes (segments d'aile + empennages) derrière une option, en gardant le modèle actuel | P1 | L |
| Moteur | tables puissance/hélice | puissance selon densité et régime, hélice à pas fixe par table, mélange | P1 | M |
| Systèmes | électricité, pitot, freins, autopilote | bus électrique décrit par fichier, panne pitot/statique, autopilote PID (cap, altitude) | P1 | M |
| Sol | points de contact, roulage | train à ressorts-amortisseurs, frottement, roulette de nez orientable | P1 | M |
| Terrain | quadtree mondial streamé | tuiles 4 km en quadtree, LOD par distance, chargement asynchrone, cache disque | P1 | L |
| Précision | grand monde en double précision | origine flottante (recentrage du monde autour de l'avion) | P1 | M |
| Données monde | Bing + IA | Copernicus DEM 30 m, OSM (routes, fleuve Congo, bâtiments), ESA WorldCover, Sentinel-2 en option | P1 | M |
| Outils monde | pipeline interne Asobo | convertisseur Java/Kotlin (spec §4) : DEM+OSM → tuiles binaires → pack régional | P1 | L |
| Aéroport | 37 000 aéroports, éditeur | FCBB fait main (Blender + OSM), 2-3 terrains secondaires simplifiés | P1 | M |
| Ciel | atmosphère physique | ciel procédural + brume selon la distance (Bevy) | P1 | S–M |
| Nuages | volumétriques ray-marchés | V1 couches de sprites/impostors ; V2 volumétrique basse résolution | P2 | M → L |
| Météo | Meteoblue en direct, couches | format de météo par scénario (vent, nuages, visibilité, QNH) partagé entre `fdm` et rendu | P1 | S–M |
| Avion 3D | glTF PBR, LOD, cockpit 3D | modèles Blender en glTF, gouvernes animées par le bus de variables | P1 | M–L |
| Instruments | HTML/JS, WASM | dessin en Rust dans une texture, placée dans le cockpit 3D | P2 | M |
| Audio | Wwise, 3D | vent, roulage, alarme décrochage, spatialisation | P1 | S–M |
| API externe | SimConnect | WebSocket local : **poste instructeur**, carte, enregistreur | P2 | M |
| Replay / débriefing | relecture des vols | enregistrement de l'état à pas fixe, relecture + courbes (très utile en école) | P2 | M |
| Presets graphiques | Low → Ultra | distance de vue, ombres, nuages, résolution de rendu | P1 | S |
| Contenu / mises à jour | Content Manager, Marketplace | backend Java : catalogue + mises à jour différentielles de packs (déjà amorcé) | P1 | M |
| ATC | ATC complet, voix Azure | phraséologie scriptée FCBB, synthèse vocale hors ligne | P2 | M |
| Trafic | IA + trafic réel | quelques avions scriptés | P2 | M |
| Multijoueur | serveurs Azure, monde partagé | instructeur + élève en réseau local / serveur Java | P2 | L |
| Monde entier, photogrammétrie, météo et trafic réels | cloud mondial | — | — | XL |

---

## 6. Feuille de route proposée

Ordre fixé par la spec : **stabilité > performance > gameplay > graphismes**. Chaque étape se termine par un
critère vérifiable (« fini quand »). Les durées sont indicatives pour une très petite équipe.

### Étape 0 — Fondations techniques (2 à 3 semaines)

Objectif : rendre le cœur fiable, mesurable et pilotable à la manette.

- Faire tourner `fdm` dans **`FixedUpdate` à 120 Hz** ; le rendu interpole entre deux états.
- Créer un **registre de variables** (`SimVars`) dans un petit crate partagé : nom, unité, valeur ; `fdm` le remplit,
  le HUD, les instruments, le son et le carnet de vol le lisent. Événements (`Flaps+`, `MasterToggle`…) dans
  l'autre sens.
- **Manette** + remappage des commandes dans un fichier de configuration.
- **Vols de référence** dans `cargo test -p fdm` : vitesse de décrochage, montée à Vy, décollage, comparés à des
  valeurs de manuel de vol, avec tolérance.
- Profilage (Tracy via Bevy) et compteur FPS dans le HUD de debug.

*Fini quand :* un vol complet au gamepad donne le même résultat à 30, 60 et 144 FPS ; les tests de référence passent.

### Étape 1 — Avions pilotés par les données (3 à 4 semaines)

- Format `avion.toml` par avion (masse et centrage, géométrie, aéro, moteur, systèmes, points de contact).
  Les trois avions actuels y migrent ; `Aircraft::from_code` lit les fichiers.
- Moteur piston plus réaliste (puissance selon densité, hélice par table), système électrique décrit par fichier.
- Train et roulage (ressorts-amortisseurs, roulette de nez), freins différentiels.
- Autopilote basique (maintien de cap et d'altitude) : exigé en Phase 1 de la spec.
- Le backend sert ces fichiers comme contenu versionné (le catalogue existe déjà).

*Fini quand :* ajouter un avion ne demande **aucune ligne de Rust** ; les tests de référence passent pour chaque avion.

### Étape 2 — Région FCBB réelle (6 à 10 semaines)

- **Outil de conversion** (Java/Kotlin comme prévu par la spec, ou Rust) :
  Copernicus DEM 30 m + OSM + ESA WorldCover → tuiles de 4 km (hauteurs, type de sol, routes, bâtiments)
  → **pack régional** compressé avec un manifeste versionné.
- Client : gestionnaire de tuiles en **quadtree**, chargement **asynchrone**, LOD par distance (0–2, 2–10, 10–50, > 50 km
  comme la spec §8.2), déchargement des tuiles lointaines, **origine flottante**.
- Fleuve Congo et Kinshasa en face (repères visuels majeurs), FCBB modélisé dans Blender.
- Vérifier et documenter chaque licence (fichier `LICENCES-DONNEES.md` dans le pack).

*Fini quand :* on décolle de FCBB et on vole 50 km dans toutes les directions sans saccade, hors ligne, à 60 FPS
sur un PC moyen.

### Étape 3 — Ciel, météo et rendu (4 à 6 semaines)

- Ciel procédural et brume (Bevy ≥ 0.16 propose une diffusion atmosphérique : à évaluer lors de la montée de version).
- Format de **météo par scénario** commun au vol et à l'affichage (vent par couche, plafond, visibilité, QNH, givrage).
- Nuages V1 (couches/sprites), pluie, presets graphiques Low → Ultra.
- Avion 3D Blender (glTF PBR, LOD, gouvernes animées par le bus de variables). C'est la « phase rendu HD » déjà prévue.

*Fini quand :* un scénario « plafond bas + vent de travers » est lisible visuellement **et** ressenti dans le pilotage.

### Étape 4 — Outils de l'école (4 à 6 semaines)

- **Enregistrement et relecture** des vols (état à pas fixe), avec courbes pour le débriefing (taux de chute, vitesse,
  écart d'axe).
- **API locale** sur le bus de variables (WebSocket) puis **poste instructeur** : pannes, météo, position, carte de suivi.
- Audio complet (vent, roulage, alarme de décrochage), cockpit 3D avec instruments en texture.

*Fini quand :* un instructeur peut, depuis un second écran, déclencher une panne moteur et revoir le poser de l'élève.

### Étape 5 — Vie autour de l'aéroport (plus tard)

- ATC simplifié scripté pour FCBB (phraséologie, synthèse vocale hors ligne), quelques avions IA.
- Modèle de vol par surfaces (vrille, décrochage dissymétrique) derrière une option.
- Multijoueur **instructeur + élève**, seulement quand le solo est stable (spec §16).

---

## 7. Dimensionnement honnête

- **MSFS complet :** XL, des centaines de personnes et une infrastructure cloud mondiale. Hors de portée, et ce n'est pas
  le but.
- **Tranche APV visée (étapes 0 à 4) :** L, soit environ un trimestre et demi à deux trimestres de travail concentré
  pour une à deux personnes.
- **Les trois parties les plus dures :** le streaming de tuiles sans saccade (étape 2), la chaîne d'outils de données
  monde avec des licences propres (étape 2), et des nuages crédibles sans écrouler les FPS (étape 3).
- **Le meilleur rapport valeur/effort pour une école :** pas de temps fixe + avions en fichiers + manette (étapes 0–1),
  puis relecture des vols et poste instructeur (étape 4). C'est là qu'APV peut faire **mieux** que MSFS pour son public :
  MSFS est un simulateur généraliste, APV est un outil de formation.

---

## 8. Conventions recommandées (inspirées de MSFS, écrites pour nous)

- **Unités SI partout dans `fdm`** (déjà le cas) ; conversion en nœuds/pieds seulement à l'affichage, via le bus de variables.
- **Un avion = un dossier** : `avion.toml`, `modele.glb`, `sons/`, `instruments.toml`, `LICENCE.md`.
- **Un pack = un manifeste** versionné (nom, version, empreintes des fichiers, licences), servi par le backend Java.
- **Le rendu ne calcule jamais la physique** et la physique ne connaît jamais le rendu (règle déjà appliquée).
- **Tout ce qui touche au disque ou au réseau est asynchrone.**
