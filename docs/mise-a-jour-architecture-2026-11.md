# Mise à jour du simulateur d'après l'étude MSFS 2020 — ce qui existait, ce qui manquait, ce qui a changé

*APV, simulateur natif `apps/sim-natif`. Mise à jour du 12/11/2026, faite à partir de
[`etude-msfs2020.md`](etude-msfs2020.md) (étape 0 et partie « données » de l'étape 1 de sa feuille de route).*

---

## 1. En bref

| | Avant | Après |
| --- | --- | --- |
| Organisation du client | `main.rs` de **1 539 lignes** qui faisait tout | **12 modules** d'un seul rôle chacun, `main.rs` de ~130 lignes |
| Pas de simulation | lié à la fréquence d'image (résultat différent à 30 ou 144 i/s) | **pas fixe 120 Hz** + affichage interpolé |
| État de la simulation | chaque écran lisait `fdm` et convertissait lui-même | **bus de variables** nommées avec unités (`SimVars`) |
| Commandes | touches écrites dans le code | **`controls.toml`** : clavier, manette, axes, zone morte, courbe |
| Avions | coefficients **dans le code Rust** | fichiers **`avion.toml`** ; ajouter un avion = déposer un dossier |
| Vérification du vol | tests unitaires seulement | + **vols de référence** comparés à un vrai C172 |
| Rendu | ciel uni, **vue coupée à 1 km**, pas de brume | ciel en dégradé, **vue à 60 km**, brume, HDR, ombres en cascades, préréglages |
| Bugs visibles | voir §4 | corrigés |

Tests : **39** tests `fdm` + **1** vol de référence + **4** tests du client, tous verts. Aucun avertissement de compilation.

---

## 2. Nouvelle structure

```text
apps/sim-natif/
├── assets/aircraft/              ← NOUVEAU : un dossier par avion
│   ├── C172/avion.toml
│   ├── PA28/avion.toml
│   └── DA40/avion.toml
├── crates/fdm/                   ← modèle de vol (aucun rendu)
│   ├── src/lib.rs                   physique 6 DDL
│   ├── src/fichier.rs            ← NOUVEAU : lecture/validation des avion.toml
│   └── tests/vols_de_reference.rs← NOUVEAU : performances vs C172 réel
└── crates/sim-bevy/src/          ← client de jeu
    ├── main.rs        assemblage : plugins, ordre des systèmes (était tout le jeu)
    ├── flight.rs      pont vers fdm : pas fixe 120 Hz, pose interpolée, commandes, poser
    ├── simvars.rs     NOUVEAU — bus de variables (32 variables nommées + unités)
    ├── input.rs       clavier + manette → commandes, lu dans controls.toml
    ├── fleet.rs       NOUVEAU — la flotte, lue dans les avion.toml
    ├── world.rs       terrain, aérodrome, PAPI, soleil, jour/nuit
    ├── aircraft_view.rs  l'avion à l'écran + feux de navigation
    ├── camera.rs      caméra poursuite / cockpit
    ├── render.rs      NOUVEAU — ciel, brume, sol lointain, HDR, ombres, préréglages, F3
    ├── instruments.rs six-pack 2D + ILS
    ├── hud.rs         HUD texte (lit le bus)
    ├── audio.rs       son moteur synthétisé
    └── pages.rs, portail.rs, dashboard.rs, career.rs, net.rs  (interface, carrière, backend : inchangés sur le fond)
```

Correspondance avec l'architecture MSFS de l'étude (§2) :

```text
 Entrées (input.rs) ──SimCommand──► SIMULATION (flight.rs → fdm, 120 Hz) ──► SimVars (simvars.rs)
        ▲ controls.toml                    ▲ avion.toml (fleet.rs)              │
                                                                               ▼
                         HUD · instruments · son · (demain : poste instructeur, enregistreur)
 MONDE (world.rs) ──► RENDU (render.rs, aircraft_view.rs, camera.rs) : n'affiche que l'état
```

Règles respectées : la physique ne connaît pas le rendu ; le rendu ne calcule pas la physique ;
unités SI dans `fdm`, conversions (kt, ft, ft/min) **une seule fois**, dans le bus.

---

## 3. Ce qui manquait → ce qui a été fait (détail)

### 3.1 Pas de temps fixe (étude §2.1, P0)
- **Manquait :** `step_flight` utilisait le temps de l'image (plafonné à 1/20 s) : un même vol
  ne donnait pas le même résultat selon le PC, rien n'était rejouable.
- **Fait :** la physique tourne dans `FixedUpdate` à **120 Hz** (`flight::SIM_HZ`), découpée par
  `fdm` en sous-pas de 1/240 s. L'avion et la caméra sont affichés à une **pose interpolée**
  entre les deux derniers pas (`FlightPose`) : fluide à toute fréquence d'image. Le trim et le
  calage QNH sont appliqués au même pas. La détection du poser tourne aussi au pas fixe
  (un rebond d'un seul pas n'est plus manqué).

### 3.2 Bus de variables « SimVars » (étude §2.2, P0)
- **Manquait :** HUD, instruments, son et carrière allaient chacun chercher dans `fdm` et
  refaisaient leurs conversions d'unités.
- **Fait :** `simvars.rs` publie après chaque pas **32 variables** nommées avec unité et
  description (`avion.vitesse_air` kt, `avion.vario` ft/min, `elec.sous_tension`, `givre.quantite` %,
  `atterrissage.dernier_taux`…). Le **HUD lit désormais uniquement le bus**. Dans l'autre sens,
  les actions ponctuelles passent par l'événement `SimCommand`. C'est la base du futur poste
  instructeur et de l'enregistreur de vol (étude §2.7, étape 4).

### 3.3 Manette et commandes configurables (P0)
- **Manquait :** affectations figées dans le code ; manette sans réglage.
- **Fait :** `controls.toml` créé au premier lancement dans `%APPDATA%\academie-pilotage\`
  (commenté). 23 actions affectables au clavier et à la manette, 3 axes inversables,
  **zone morte** et **courbe** des sticks. Nom inconnu → valeur par défaut + avertissement.

### 3.4 Avions décrits par fichiers (étude §2.2, P0)
- **Manquait :** `Aircraft::cessna_172()` etc. dans `fdm/src/lib.rs` ; ajouter un avion = coder.
- **Fait :** format `avion.toml` (13 sections, unités SI, commentaires). Clés inconnues **refusées**
  (une faute de frappe ne passe pas en silence), valeurs **validées** (masses positives, `cm_alpha < 0`,
  incidence de décrochage plausible). Un test garantit que les 3 fichiers redonnent **exactement**
  les avions d'avant. La flotte se charge depuis le jeu, le dépôt et
  `%APPDATA%\academie-pilotage\avions\` (avions ajoutés par l'utilisateur).

### 3.5 Vols de référence (étude §6 étape 0, P0)
Le modèle **vole réellement** sous un pilote automatique de test, et le résultat est comparé à
l'ordre de grandeur d'un C172 réel (niveau de la mer, masse max) :

| Mesure | Modèle | C172 réel ≈ | Écart | Plage du test |
| --- | ---: | ---: | ---: | --- |
| Décrochage lisse | 57,6 kt | 48 kt | **+20 %** | 42–62 |
| Décrochage pleins volets | 44,8 kt | 40 kt | +12 % | 35–50 |
| Roulage au décollage | 243 m | 290 m | −16 % | 180–400 |
| Montée à Vy (74 kt) | 905 ft/min | 730 ft/min | **+24 %** | 500–1000 |
| Vitesse max en palier | 138,6 kt | 125 kt | +11 % | 110–145 |
| Descente en plané | 592 ft/min | 750 ft/min | −21 % | 450–1000 |
| Finesse en plané | 11,6 | 9 | **+29 %** | 7–13 |

Lecture : le modèle est **crédible mais un peu trop performant** (monte et plane trop bien,
va un peu trop vite) et **décroche un peu trop tôt**. Les plages du test protègent contre une
régression ; les écarts sont les réglages à faire (§5). Lancer :
`cargo test -p fdm --test vols_de_reference -- --nocapture`.

### 3.6 Rendu (étude §2.5, P1 « ciel + brume », « presets »)
- **Manquait :** la caméra coupait à **1 000 m** (valeur par défaut de Bevy) → le terrain
  s'arrêtait net à l'horizon ; ciel = une couleur unie ; aucune brume ; terrain de 4 km.
- **Fait :**
  - portée de vue **60 km** ; terrain de **12 km** dont le relief retombe au bord de la zone
    jouable, et **sol lointain** au-delà (plus de falaise ni de vide) ;
  - **dôme de ciel** en dégradé horizon → zénith qui suit l'heure (aube orangée, nuit) ;
  - **brume** de la couleur exacte de l'horizon (visibilité 18 km) : le lointain se fond dans le ciel ;
  - rendu **HDR** + tonemapping TonyMcMapface + **bloom** (feux, balise) ;
  - **ombres en cascades** (nettes près de l'avion, présentes jusqu'à 3 km) ;
  - **préréglages Bas / Moyen / Haut** (ombres, anticrénelage, bloom) dans Options ;
  - **F3** : images par seconde et temps d'image.

![Vol en approche : avant / après](images/maj-2026-11-vol-air-avant-apres.png)
![Au parking : avant / après](images/maj-2026-11-vol-sol-avant-apres.png)

---

## 4. Bugs trouvés et corrigés en route

| Bug | Cause | Correction |
| --- | --- | --- |
| « DÉCROCHAGE » affiché avion **arrêté au parking** | `fdm` signalait un décrochage dès 1 m/s de vent relatif : un vent de travers de 3 m/s suffisait | décrochage seulement **en vol** et au-dessus de 5 m/s (+ test) |
| **−10 points à chaque mission** | conséquence du bug précédent : la mission démarre au sol → « décrochage détecté » | corrigé avec le précédent |
| Disque noir qui **déborde** du tableau de bord | horizon artificiel = grande carte masquée par un anneau noir plus grand que le panneau | ciel/sol recalculés à chaque image, **découpés au cadran** : plus de masque |
| Panneau de mission **vide** affiché en vol libre | le panneau existait toujours, seul son texte était vidé | panneau masqué quand il n'y a pas de mission |
| Bord du monde visible à ~1 km | portée de caméra par défaut (1 000 m) | portée 60 km + brume + sol lointain |
| Écran noir en HDR *(introduit puis corrigé pendant la mise à jour)* | caméra des instruments non HDR par-dessus la caméra 3D HDR | les deux caméras partagent HDR et anticrénelage |

---

## 5. Ce qui reste à faire pour le « rendu attendu », par ordre de rentabilité

| # | Amélioration | Pourquoi | Effort |
| --- | --- | --- | --- |
| 1 | **Avion 3D Blender** (glTF PBR, gouvernes et hélice animées depuis le bus de variables) | c'est aujourd'hui le défaut le plus visible : un avion en cubes | M (dépend des modèles Blender) |
| 2 | **Aérodrome FCBB** modélisé (piste texturée, marquages réels, aérogare, végétation) | premier plan de chaque vol | M |
| 3 | **Textures de terrain** par type de sol (savane, forêt, fleuve Congo) au lieu des couleurs par sommet | le sol est uniforme et « plastique » | M |
| 4 | **Nuages V1** (couches de sprites éclairés) + pluie | le ciel est vide | M |
| 5 | **Données réelles autour de Brazzaville** (Copernicus DEM 30 m + OSM) en tuiles | relief et repères réels (fleuve, Kinshasa) | L |
| 6 | **Réglage du modèle de vol** sur les vols de référence : traînée d'hélice en moulinet moteur coupé (finesse 11,6 → ~9), poussée qui baisse avec la densité, CL max effectif (décrochage 57,6 → ~50 kt) | réalisme du pilotage, utile pour la formation | S–M |
| 7 | Instruments **dans un cockpit 3D** (dessinés en texture) + vue intérieure | immersion | M |
| 8 | Sauvegarder le préréglage graphique, ajouter la distance de vue et la visibilité météo par scénario | confort, liens météo/rendu | S |
| 9 | Faire lire le bus aussi aux **instruments** et au **son** (aujourd'hui seul le HUD le lit) | cohérence, prépare le poste instructeur | S |

Le point 6 n'a **pas** été appliqué : modifier l'aérodynamique change le ressenti en vol, cela
mérite ta validation. Les vols de référence permettent de le faire proprement (on règle les
`avion.toml`, on relance les mesures).

---

## 4 bis. Recalage du modèle de vol (12/11/2026, point 6 du §5 — fait)

Diagnostic à partir des formules du modèle, puis vérification par les vols de référence :

| Écart constaté | Vraie cause | Correction |
| --- | --- | --- |
| Décrochage « +20 % » | la référence (48 / 40 kt) était une vitesse **indiquée** ; la vitesse vraie d'un C172 est ≈ 53 / 48 kt | référence corrigée, avion inchangé |
| Montée +24 %, vitesse max +11 % | la poussée de l'hélice baissait trop lentement avec la vitesse (nulle à 160 m/s) | `vitesse_poussee_nulle_ms` 160 → **120** (PA28, DA40 : même facteur 0,75) |
| Plané trop long (finesse 11,6) | l'hélice moteur réduit ne freinait pas | **traînée de moulinet** : ½ρV² × surface du disque × 0,15 × (1 − gaz) |
| (non mesuré) | la poussée ne dépendait pas de l'altitude | poussée × densité relative de l'air (moteur atmosphérique) |

Résultat (C172, tolérances resserrées à ±15 %) :

| Mesure | Avant | Après | C172 réel ≈ |
| --- | ---: | ---: | ---: |
| Décrochage lisse (vitesse vraie) | 57,6 kt | 57,4 kt | 53 kt |
| Décrochage pleins volets | 44,8 kt | 44,9 kt | 48 kt |
| Roulage au décollage | 243 m | 258 m | 290 m |
| Montée à Vy | 905 ft/min | **691 ft/min** | 730 ft/min |
| Vitesse max en palier | 138,6 kt | **123,0 kt** | 125 kt |
| Descente en plané | 592 ft/min | **761 ft/min** | 750 ft/min |
| Finesse en plané | 11,6 | **9,0** | 9 |

Fichiers : `fdm/src/lib.rs` (physique), `fdm/src/fichier.rs` (nouvelles clés
`surface_disque_helice_m2`, `trainee_moulinet`, avec valeurs par défaut),
`assets/aircraft/*/avion.toml`. Le C421 (hélices à pas variable, non calibré) garde sa
poussée et reçoit seulement la traînée de moulinet. Deux tests ajoutés (moulinet,
altitude) ; le test de décollage fait désormais sa rotation à 55 kt et non à un instant fixe.

Ressenti en vol : l'avion monte et accélère un peu moins, et **plane moins loin moteur
réduit** — les approches et les exercices de panne moteur sont plus réalistes.

---

## 5 bis. Modèles 3D d'avions (ajout du 12/11/2026)

Source : archive `OIP.zip` fournie par l'utilisateur (modèles Sketchfab). Licences vérifiées une par une :

| Modèle | Licence | Décision |
| --- | --- | --- |
| Cessna 421 Golden Eagle (helijah) | **CC-BY 4.0** — commercial permis, crédit obligatoire | **intégré**, distribuable : nouvel avion `C421` de la flotte |
| Cessna 182 Skylane (VTX) | CC-BY-NC-SA 4.0 — **non commercial** | **développement uniquement** : apparence du C172, dans `assets/dev-only/` (exclu de git) |
| KA350, C-17A, C-17A cockpit (VTX), C-27J (xlisov) | CC-BY-NC(-SA) | non utilisés (non commercial) |
| Cockpit Skyhawk (FBX), cockpit Boeing 757 | aucune licence fournie | non utilisés (licence inconnue) |

Fonctionnement :
- chaque avion peut avoir un `modele.toml` à côté de son `avion.toml` : fichier glTF, échelle,
  rotation, décalage, position des feux, pièces animées, **`distribuable`**, crédit ;
- le jeu charge le modèle de l'avion choisi et masque les formes simples ; si le fichier manque
  (ex. dossier `dev-only` absent sur une autre machine), il revient aux formes simples ;
- sur le C182 : **ailerons, profondeur, dérive** suivent les commandes ; l'**hélice** tourne avec le
  régime et passe de la pale au disque flou ;
- **Options** affiche les crédits des modèles (exigé par CC-BY) ; un modèle non distribuable
  provoque un avertissement au lancement.

**À faire avant toute diffusion :** remplacer l'apparence du C172 (modèle Blender à nous, ou
licence commerciale demandée à VTX), et revoir les noms de marques (« Cessna », spec §10).
Le C182 fait 222 000 triangles / 60 Mo : prévoir des niveaux de détail pour les PC moyens.

---

## 6. Ampleur des changements

- Client : `main.rs` découpé en 12 modules (code déplacé tel quel, puis modifié par endroits).
- Nouveaux fichiers : `simvars.rs`, `fleet.rs`, `render.rs`, `fdm/src/fichier.rs`,
  `fdm/tests/vols_de_reference.rs`, 3 × `avion.toml`.
- Dépendance ajoutée : `toml` 0.8 (lecture des fichiers de configuration et d'avions).
- Outils de dev : `ACADEMIE_PAGE=vol|tableau|planifier`, `ACADEMIE_VOL=air`,
  `ACADEMIE_CAPTURE=fichier.png`, `ACADEMIE_SCROLL`, `ACADEMIE_SEARCH`.
