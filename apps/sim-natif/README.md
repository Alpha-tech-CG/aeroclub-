# sim-natif — moteur de vol natif (prototype)

Version « inspirée de X-Plane / MSFS » du simulateur de l'Académie de Pilotage,
écrite en **Rust**. Le but n'est pas de cloner ces logiciels mais de construire
notre propre moteur, et surtout de **comprendre comment un simulateur fonctionne
réellement**.

> ⚠️ Prototype. Ce n'est pas (encore) un jeu fini : c'est la fondation — un vrai
> modèle de vol 6 degrés de liberté et une fenêtre 3D pour le piloter.

## Structure

```
apps/sim-natif/
├── assets/aircraft/<CODE>/avion.toml ← les avions, en fichiers (C172, PA28, DA40, C421)
├── assets/aircraft/<CODE>/modele.toml← leur modèle 3D (glTF), crédit et licence
├── assets/dev-only/  ← modèles sous licence NON commerciale : local seulement, hors git
├── tools/          ← génération des images de l'interface (Python)
├── crates/
│   ├── fdm/        ← LE CŒUR : modèle de vol (physique), zéro rendu, testé
│   │   ├── src/lib.rs, src/fichier.rs (lecture des avion.toml)
│   │   └── tests/vols_de_reference.rs (performances comparées à un C172 réel)
│   ├── sim-bevy/   ← client Bevy + wgpu (cible spec), un module par rôle :
│   │     main.rs (assemblage) · flight.rs (pont fdm, pas fixe 120 Hz) ·
│   │     simvars.rs (bus de variables) · input.rs (clavier/manette, controls.toml) ·
│   │     fleet.rs (flotte d'avions) · world.rs (terrain, aérodrome, jour/nuit) ·
│   │     aircraft_view.rs · camera.rs · render.rs (ciel, brume, HDR, préréglages) ·
│   │     instruments.rs · hud.rs · audio.rs · pages.rs / portail.rs / dashboard.rs /
│   │     career.rs (interface, carrière) · net.rs (backend)
│   └── sim-app/    ← ancien prototype macroquad (conservé comme référence)
└── Cargo.toml      ← workspace
```

Architecture et choix détaillés : [`docs/etude-msfs2020.md`](../../docs/etude-msfs2020.md) et
[`docs/mise-a-jour-architecture-2026-11.md`](../../docs/mise-a-jour-architecture-2026-11.md).

> La spécification (`nouvelle restructurtaion.txt`) vise un moteur **Bevy + wgpu**.
> `sim-bevy` est le client aligné sur cette cible ; `sim-app` (macroquad) reste
> comme première maquette. Les deux réutilisent le **même** crate `fdm`.

La séparation est volontaire et reproduit celle d'un vrai simulateur : d'un côté
le **moteur de vol** (forces, moments, intégration), de l'autre le **rendu**. On
peut faire évoluer la physique sans toucher au graphisme, et tester la physique
toute seule (`cargo test -p fdm`, instantané, sans ouvrir de fenêtre).

## Ce que fait déjà le modèle (`fdm`)

- Corps rigide **6 degrés de liberté** (3 translations + 3 rotations).
- Aérodynamique par **dérivées de stabilité** (portance, traînée, force latérale,
  moments de roulis/tangage/lacet) — les mêmes grandeurs qu'un vrai FDM.
- **Décrochage** modélisé (la portance s'effondre au-delà de l'incidence critique).
- **Atmosphère ISA** (la densité de l'air baisse avec l'altitude).
- **Vent & turbulence** : les forces se calculent sur la **vitesse-air**
  (vitesse sol − vent), pas sur le déplacement sol. Vent debout/arrière/travers
  et rafales déterministes (testés).
- **Météo par zones** : le vent **forcit avec l'altitude** et le givrage n'existe
  que dans une **couche** (ex. 1500–2800 m) — pas des valeurs globales (testé).
- Hélice : poussée qui chute avec la vitesse.
- **Trois avions** aux coefficients distincts : **Cessna 172**, **Piper PA-28**
  (plus traînant/lent) et **Diamond DA40** (plus lisse/rapide). Le choix au menu
  charge réellement l'avion → le comportement de vol change (testé).
- **Avions décrits par fichiers** : `assets/aircraft/<CODE>/avion.toml` (masse,
  géométrie, aéro, moteur, train, carburant). Ajouter un avion = déposer un
  dossier, ici ou dans `%APPDATA%/academie-pilotage/avions/` : aucune ligne de Rust.
- **Vols de référence** : `cargo test -p fdm --test vols_de_reference -- --nocapture`
  fait voler le C172 (décrochage, décollage, montée, vitesse max, plané) et
  affiche l'écart avec un vrai C172.
- **Carburant** : réservoir qui se vide selon le régime, masse qui diminue
  (l'avion s'allège), et **panne sèche** qui coupe le moteur (testé). Jauge au
  HUD, **R** pour refaire le plein.
- **Pannes moteur** : régime moteur coupable (panne totale ou partielle),
  indépendant du carburant (testé) ; **K** pour couper/redémarrer et s'entraîner
  au plané.
- **Givrage** : en conditions givrantes le givre s'accumule, **réduit la
  portance**, **augmente la traînée** et alourdit l'avion ; réversible par
  sublimation ou dégivreur (testé). **I** conditions givrantes, **H** dégivrer.
- **Système électrique** : batterie + alternateur (entraîné par le moteur) +
  master (**M**). Bus coupé (master off ou batterie vide moteur arrêté) → les
  **instruments s'éteignent** et les **feux de navigation** (rouge/vert/blanc +
  balise clignotante) s'éteignent côté client (testé côté fdm).
- **Trim** : compensateur de profondeur qui décale le neutre pour tenir une
  assiette mains lâchées (testé). **[** piqueur, **]** cabreur.
- **Effet de sol** : près du sol (modèle de McCormick selon hauteur/envergure),
  la traînée induite chute → l'avion « flotte » à l'arrondi (testé, automatique).
- **Altimètre QNH** : calage altimétrique réglable ; l'altitude affichée dépend
  du calage, avec une erreur si mal réglé (testé). **,** / **.** pour ajuster.

## Lancer

```bash
cd apps/sim-natif
cargo test -p fdm      # vérifie la physique (rapide)
cargo run -p sim-bevy  # client Bevy/wgpu (1re compilation longue : ~15 min)
cargo run -p sim-app   # ancien client macroquad (léger, compile vite)
```

## Commandes — client Bevy (mapping de la spec)

| Action | Touches |
| --- | --- |
| Tangage (piquer / cabrer) | ↑ / ↓ |
| Roulis (gauche / droite) | ← / → |
| Lacet (palonnier) | Q / E |
| Gaz (plus / moins) | Z / X |
| Volets (crantés) | F |
| Train (sorti/rentré) | G |
| Frein de parking | Espace |
| Vue cockpit / externe | C / V |
| Regarder autour (cockpit) | clic droit maintenu + souris, clic molette = devant |
| Refaire le plein | R |
| Robinet carburant (BOTH → LEFT → RIGHT → OFF) | T |
| Infos du lieu survolé (POI) | P |
| Panne / redémarrage moteur | K |
| Conditions givrantes (on/off) | I |
| Dégivrer | H |
| Interrupteur général (master) | M |
| Trim (piqueur / cabreur) | [ / ] |
| Calage altimétrique QNH | , / . |
| Menu pause (reprendre / menu principal) | Échap |

*(Démarrage à l'arrêt au seuil de la piste 05 de FCBB, cap 050, frein de parking serré : Z pour les gaz, puis ↓ pour cabrer.)*

Toutes ces touches, les boutons de manette, les axes, la zone morte et la courbe
des sticks se modifient dans `%APPDATA%/academie-pilotage/controls.toml` (créé au
premier lancement, commenté). **F3** affiche les images par seconde ; **Options →
Graphismes** choisit Bas / Moyen / Haut.

Outils de développement : `ACADEMIE_PAGE=vol|tableau|planifier` ouvre directement
une page, `ACADEMIE_VOL=air` démarre en finale piste 05 (4 km, 250 m), `ACADEMIE_VUE=cockpit`
(+ `ACADEMIE_REGARD=lacet,tangage`) en vue intérieure, `ACADEMIE_CARBURANT=20,70,LEFT`
(litres gauche, droite, robinet), `ACADEMIE_DEPART=lat,lon,hauteur,cap` (en vol n'importe où), `ACADEMIE_CAPTURE=x.png`
enregistre une capture puis ferme le jeu.

## Navigation : une page à la fois

L'interface est faite de **pages distinctes** (un état Bevy par page, créée en
entrant et détruite en sortant, fond opaque) — jamais deux écrans superposés.
Le HUD et les instruments n'existent que pendant le vol. **Échap** revient
toujours à la page précédente.

```text
Accueil ─► Connexion / Création de compte (ou invité)
                │
                ▼
          Tableau de bord ─┬─ Cours théoriques ► Leçon ► Quiz
          (barre d'icônes  ├─ Vols encadrés ► Briefing ──► Vol ──► Débriefing
           à gauche sur    ├─ Calendrier (planifier, lancer) ──► Vol
           chaque page)    ├─ Carnet de vol (profil, statistiques, derniers vols)
                           ├─ Vol libre (avion, scénario) ──► Vol ◄─► Pause
                           └─ Paramètres (son, graphismes, compte, commandes, crédits)
```

Après la connexion, toutes les pages suivent la structure du site Alpha Academy
(`alphalab-portal`) avec le contenu APV : barre d'icônes, barre du haut avec
recherche, colonne centrale, sections en capitales, cartes, pastilles d'état. Elles
se pilotent **à la souris** (molette pour défiler) ; **Échap** revient en arrière.
Code : `dashboard.rs` (coque commune + tableau de bord) et `screens.rs` (autres pages).

- **Accueil** (« APV Flight Academy », comme les pages web) : bandeau station
  FCBB, en-tête, photo cockpit, boutons *Commencer gratuitement* / *J'ai déjà un
  compte*, chiffres clés. Souris ou clavier (Entrée : connexion, N : nouveau
  compte, G : invité).
- **Création de compte** : prénom, nom, e-mail, téléphone, date de naissance
  (JJ/MM/AAAA), adresse, mot de passe + confirmation, choix de l'envoi du code
  (**e-mail ou SMS**) et **case de consentement obligatoire**. Contrôles
  immédiats (champ vide, e-mail, date, 8 caractères, mots de passe
  identiques), puis le serveur crée le compte **non confirmé** et envoie un
  code à 6 chiffres.
- **Confirmation** : page de saisie du code (« envoyé par SMS au +242 ••• ••67 »),
  *Renvoyer le code*, *Recevoir par SMS / par e-mail*. Code valable 10 min,
  5 essais, un envoi par minute. Une fois confirmé, l'élève est connecté.
- **Connexion** : par **e-mail** + mot de passe. Un compte pas encore confirmé
  est redirigé vers la page du code.
- Souris ou clavier partout (Tab / Maj+Tab change de champ, Espace coche,
  Entrée valide, Échap revient). Les messages d'erreur viennent du serveur
  (e-mail déjà utilisé, code incorrect, âge minimum…). La pastille indique
  l'état réel du serveur.
- Dev : auto-login avec `ACADEMIE_USER` + `ACADEMIE_PASS` ; ouvrir directement
  une page avec `ACADEMIE_PAGE=connexion`, `inscription` ou `code`. Sans
  fournisseur d'e-mail/SMS configuré côté backend, **le code s'affiche dans la
  console du backend** (ligne `[DEV — aucun fournisseur … configuré]`).
- **Cours théoriques** (modèle « Curriculum ») : une colonne par module, cartes de
  leçon avec code et état (À faire, En cours, Validée). **Leçon** (modèle « Module ») :
  en-tête à liseré or, contenu, exercice en vol associé, accès au quiz. **Quiz** :
  réponses cliquables, « Valider (k/n) », résultat coloré, correction, seuil 70 %.
- **Vols encadrés** : cartes de mission, **briefing** (objectifs détaillés, cours
  conseillé), départ ou planification ; **débriefing** noté après l'atterrissage.
- **Calendrier** : formulaire « Nouveau vol » (activité, avion, jour, heure), vols à
  venir avec Lancer / Annuler.
- **Vol libre** : cartes d'avions (modèle 3D ou formes simples), scénarios, Décoller.
- **Carnet de vol** (modèle « Profil ») : niveau, vols, heures, meilleur poser et
  derniers vols (serveur si connecté, sinon carnet local).
- Dev : `ACADEMIE_PAGE=tableau|cours|missions|planifier|carnet|parametres|libre|debrief|vol`,
  `ACADEMIE_LECON=<code>` (+ `ACADEMIE_QUIZ=1`), `ACADEMIE_MISSION=<n>`, et
  `ACADEMIE_ACTES="quiz:1;rep:0:2;valider"` pour rejouer des clics.

Une fois connecté, chaque **vol** (à l'atterrissage) et chaque **quiz** sont
envoyés au backend. En invité / sans backend, le jeu reste jouable (progression
non enregistrée).

Polices : **Inter** (pages) et **FiraMono** (HUD), sous licence SIL OFL 1.1,
embarquées dans le binaire (voir `crates/sim-bevy/assets/fonts/`). La police par
défaut de Bevy ne couvrait que l'ASCII : les accents s'affichaient en carrés.

## Liaison backend (optionnelle)

Au lancement, `sim-bevy` interroge le backend Java ([`../backend-java`](../backend-java))
**sur un thread dédié** pour récupérer le catalogue (avions / scénarios) et la
version d'assets. La boucle de jeu n'est jamais bloquée ; si le backend est
injoignable, le jeu reste **jouable hors ligne** et le HUD l'indique. L'URL par
défaut est `http://localhost:8080`, surchargable :

```bash
ACADEMIE_BACKEND_URL=http://mon-serveur:8080 cargo run -p sim-bevy
```

## Feuille de route (jalons de la spec)

- ✅ **Jalon 1 (en cours)** : vol au-dessus d'une région — fenêtre Bevy/wgpu, avion
  3D, terrain relief, caméras cockpit/externe, contrôles clavier, HUD. *(fait, à
  enrichir : manette, ciel atmosphérique, cycle jour/nuit, chunks + LOD)*
- ✅ **Jalon 2** : aéroport & atterrissage — taxiways, terminal, feux de piste,
  détection du toucher (taux de chute noté), **son moteur synthétisé** (suit le
  régime réel : se coupe en panne moteur / panne sèche, moulinet hélice en
  plané ; aucun fichier audio externe → zéro problème de licence), **instruments
  de cockpit** (le « six-pack » :
  anémomètre, horizon artificiel, altimètre 2 aiguilles, variomètre, compas —
  rendu 2D en surimpression) et **guidage ILS** : approche piste 05 avec croix
  localizer/glide sur l'horizon, ligne LOC/GS au HUD, et **feux PAPI** (rouge/
  blanc selon la pente) au point de visée.
- ✅ **Cockpit 3D** (`cockpit.rs`) : vue pilote place gauche (champ 70°), tableau
  de bord avec les **vrais instruments** (la caméra des instruments rend dans une
  texture, réutilisée par le bandeau de la vue extérieure), auvent, capot,
  montants de pare-brise, aile haute et hauban visibles par les vitres, deux
  manches qui suivent ailerons et profondeur, regard libre à la souris. Le
  modèle extérieur est masqué en vue intérieure.
- ✅ **Tableau de bord type Cessna 172** (`instruments.rs`) : six-pack sur deux
  rangées — anémomètre (arcs blanc/vert/jaune, trait rouge VNE 163 kt), horizon
  artificiel (échelle d'inclinaison, croix ILS), altimètre chiffré / bille-aiguille
  (maquette au taux standard 3°/s + bille de dérapage), conservateur de cap à rose
  chiffrée, variomètre — plus compte-tours (arc vert 2 100–2 700 tr/min) et jauge
  carburant. En vue extérieure, le tableau est réduit en bas à droite.
- ✅ **Deux réservoirs + robinet carburant** (`fdm`) : réservoirs d'aile gauche et
  droit, robinet BOTH / LEFT / RIGHT / OFF (touche T), consommation sur le(s)
  réservoir(s) choisi(s), ~12 s de carburant dans les canalisations avant l'arrêt
  du moteur (robinet fermé ou réservoir choisi vide, même si l'autre est plein).
  Jauge double G/D au tableau avec la position du robinet, HUD et SimVars
  `carburant.gauche` / `carburant.droite` / `carburant.selecteur`.
- ✅ **Carte jouable par chunks** (`carte.rs`, voir [`../../docs/carte-regions.md`](../../docs/carte-regions.md)) :
  POI et zones en JSON (Brazzaville et Pointe-Noire, coordonnées OSM/Wikipedia,
  jamais Google), bâtiments et routes **OpenStreetMap** convertis par Blender
  (`tools/blender/osm_vers_glb.py`) en chunks de 3 km × 3 LOD, chargés selon la
  distance (LOD agressif, culling, hystérésis), monuments séparés (GLB ou forme
  simple), POI interactifs (touche P), ouverture de la carte en 5 phases.
  Les chunks (234 Mo pour Brazzaville phase 1) sont **hors du dépôt** : packs
  zip par phase (`tools/pack_region.py creer|installer|verifier`, 75 Mo).
- ✅ **Région de Brazzaville réelle** (`region.rs`, `tools/gen_region.py`) :
  fleuve Congo et Pool Malebo (île Mbamou comprise) tracés d'après
  **OpenStreetMap** (© contributeurs OpenStreetMap, ODbL — crédit dans
  Paramètres), berges qui descendent du plateau (319 m) au fleuve (271 m),
  amerrissage possible ; relief détaillé sur 48 × 36 km. Brazzaville et Kinshasa
  procédurales (~55 000 bâtiments regroupés par tuiles de 3 km, centres
  d'affaires plus hauts au Plateau et à Gombe, bâtiments bas sous les axes
  d'approche) et **tour Nabemba** (106 m) à sa vraie position.
- ✅ **Aérodrome FCBB (Brazzaville Maya-Maya)** (`aerodrome.rs`, `decor.rs`) :
  piste **05/23 de 3 300 m × 45 m** orientée au 050°, marquages OACI (seuils,
  numéros, point de visée, zone de toucher, axe, bords), feux de bord/seuil/
  extrémité, PAPI 4 boîtiers à gauche, taxiway parallèle (ancienne piste) avec
  points d'attente, aire de trafic, aérogare, tour, hangars de l'aéroclub,
  caserne, manche à air. Textures procédurales avec mipmaps (asphalte, béton,
  savane), ~2 500 arbres hors trouées d'approche, cumulus à 1 500–1 900 m.
  Le relief est aplani sous tout l'aérodrome (même fonction pour la physique).
  Terrain à l'**élévation réelle, 319 m / 1 048 ft** : au sol, l'altimètre
  affiche ≈ 1 050 ft ; les objectifs d'altitude des missions sont relevés
  d'autant (2 000 / 2 500 / 3 500 ft). Disposition des bâtiments simplifiée. Repère d'affichage corrigé : `ned_to_bevy` est désormais
  une vraie rotation (z Bevy = Sud) — l'ancien repère affichait le monde en miroir.
- 🟡 **Jalon 3 (fondation posée)** : backend **Java** dans
  [`../backend-java`](../backend-java) — Spring Boot, auth JWT, catalogue
  (avions/scénarios), endpoint de mises à jour différentielles, H2 par défaut +
  profil PostgreSQL. *(à compiler/étoffer : migrations Flyway, progression, CI)*
- ⬜ **Jalon 4** : monde étendu — plusieurs régions, packs régionaux, LOD avancé,
  villes procédurales, météo dynamique, missions.

Physique (`fdm`) : ✅ vent/turbulence, ✅ carburant (masse variable, panne sèche),
✅ pannes moteur (totale/partielle), ✅ givrage, ✅ système électrique, ✅ trim,
✅ effet de sol, ✅ météo par zones, ✅ altimètre QNH. À approfondir : effet de
souffle hélice, départ en vrille — cf. §6.3 « Phase 2 » de la spec.

## Pourquoi Rust + ce découpage ?

- `fdm` ne dépend que de l'algèbre vectorielle (`glam`) : rapide à compiler,
  facile à tester, réutilisable (y compris compilable en WebAssembly plus tard).
- Rust donne les performances d'un moteur natif sans les pièges mémoire du C++.
- macroquad d'abord (léger, compile vite) pour avoir une image qui vole
  rapidement ; Bevy ensuite pour l'ambition « vrai jeu ».
