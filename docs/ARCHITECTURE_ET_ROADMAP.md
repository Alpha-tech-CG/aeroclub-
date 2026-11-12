# Académie de Pilotage Virtuelle — Architecture & Feuille de route

> Document de référence pour développer le projet comme un **centre de formation
> au pilotage** (théorie en salle + pratique au simulateur), au niveau de
> réalisme de X-Plane / MSFS pour le vol et d'un monde ouvert soigné pour
> l'ambiance. À lire en premier sur une nouvelle machine.

## 0. Cadre légal & éthique (à respecter absolument)

- **Pas de reverse engineering des logiciels commerciaux** : on ne décompile ni
  X-Plane, ni MSFS, ni GTA, et on n'extrait **aucun** de leurs assets (modèles,
  textures, sons, livrées, données). C'est illégal et contraire à leurs CGU.
- **On apprend des *techniques*, pas du code** : sources publiques (conférences
  GDC, SDK officiels, documentation, articles, papiers de recherche) et surtout
  **FlightGear** (open-source, licence GPL) qu'on peut lire librement.
- **Assets uniquement sous licence** autorisant la redistribution dans un jeu
  (CC0/CC-BY compatibles, achats commerciaux, ou créations maison). Jamais
  d'images Google Maps/3D Tiles, de modèles Sketchfab sans licence, de sons non
  libres, ni de marques/livrées réelles sans autorisation.
- **Vie privée** : pas de données personnelles sans consentement explicite.

---

## 1. Vision du produit

Deux faces d'un même produit, reliées par le backend :

1. **Simulateur de vol** (pratique) — client natif Rust/Bevy, réaliste.
2. **Centre de formation** (théorie) — cours structurés « comme en salle de
   classe » (aérodynamique, météo, navigation, réglementation, systèmes), avec
   exercices pratiques dans le simulateur et **suivi de progression** par élève.

> **Décision (2026-11-10) : tout se passe DANS LE JEU.** La théorie (cours,
> salle de classe, quiz) est intégrée au client Bevy `sim-bevy`, pas dans une
> app web. L'app web `apps/web` est **mise de côté** (non supprimée). Le backend
> sert les leçons/quiz/progression ; le jeu les affiche et fonctionne aussi hors
> ligne avec un contenu local de secours (comme le catalogue).

Le fil conducteur pédagogique : un **cursus** inspiré du PPL (Private Pilot
Licence) — leçons théoriques → briefing → exercice en vol → débriefing noté →
progression enregistrée.

---

## 2. Comment fonctionnent les « vrais » simulateurs et jeux (savoir public)

### 2.1 Le modèle de vol (FDM)
- **X-Plane** : *blade element theory* — l'aile et les surfaces sont découpées
  en petits éléments ; la force de chacun est calculée à partir du flux local,
  puis sommée. Très émergent (gère des configurations inhabituelles).
- **MSFS (Asobo)** : surfaces aéro modernes, proche d'une approche semi-CFD,
  tables de coefficients enrichies.
- **Notre approche actuelle** : *dérivées de stabilité* (coefficients globaux
  CL, CD, Cm, Cl, Cn…). Plus simple, suffisant pour un vol crédible, et c'est le
  socle classique de l'aéronautique. Évolution possible vers le blade element.
- Points communs : intégration à pas fixe court (sous-pas), repère corps/monde,
  atmosphère ISA, train/sol, vent.

### 2.2 Le rendu
- **Pipeline moderne** : PBR (Physically Based Rendering), *forward+* ou
  *deferred*, GPU-driven, ombres (cascaded shadow maps), post-traitement
  (tonemapping, bloom, SSAO, anti-aliasing), ciel atmosphérique (modèle de
  diffusion type Hosek-Wilkie / Rayleigh-Mie), nuages volumétriques.
- **Streaming de monde ouvert (façon GTA/RAGE)** : le monde est découpé en
  cellules chargées/déchargées selon la proximité ; hiérarchie de **LOD**
  (niveaux de détail) ; chargement **asynchrone** des assets pour ne pas geler
  la boucle de jeu.
- **MSFS** : terrain mondial par streaming (données satellite + photogrammétrie
  via le cloud) ; météo et trafic en temps réel via services en ligne.
- **Pipeline d'art** : modélisation (Blender/Maya) → export **glTF/glb** →
  matériaux PBR → moteur. C'est exactement la bascule prévue (phase Blender).

### 2.3 Données du monde réel
- **Relief** : modèles numériques de terrain (**DEM**) libres — p. ex. SRTM,
  Copernicus DEM. On en déduit le maillage du terrain.
- **Aéroports / navigation** : attention aux licences. Des jeux de données
  ouverts existent (OurAirports, OpenStreetMap) mais à vérifier au cas par cas.

### 2.4 Audio
- Audio **spatialisé 3D**, sources multiples (moteur, vent, alarmes : avertisseur
  de décrochage, train), modulées par l'état. Notre son moteur synthétisé est
  déjà un bon départ (zéro problème de licence).

### 2.5 Architecture logicielle
- **ECS** (Entity-Component-System) — c'est ce que fait Bevy nativement.
- Séparation nette **moteur de vol / rendu / entrées / UI / réseau** — déjà en
  place chez nous (crate `fdm` sans aucune dépendance de rendu).
- **Data-driven** : avions, scénarios, leçons décrits en données (fichiers/BD),
  pas en dur — permet d'ajouter du contenu sans recompiler.

---

## 3. Ce qu'on a DÉJÀ construit (inventaire)

### 3.1 Moteur de vol `apps/sim-natif/crates/fdm` (Rust, 35 tests ✅)
Corps rigide 6 DDL, aérodynamique par dérivées de stabilité, décrochage,
atmosphère ISA, hélice, train d'atterrissage + réaction sol sur relief. Systèmes
ajoutés et **testés** :
- Vent & turbulence (forces sur la vitesse-air), **météo par zones** (vent qui
  forcit avec l'altitude, couche givrante).
- **Carburant** (consommation, masse variable, panne sèche).
- **Pannes moteur** (totale/partielle, indépendantes du carburant).
- **Givrage** (portance ↓, traînée ↑, masse ↑).
- **Système électrique** (batterie, alternateur, master).
- **Trim** de profondeur, **effet de sol**, **altimètre QNH**.
- **3 avions** aux coefficients distincts (C172, PA-28, DA40).

### 3.2 Client `apps/sim-natif/crates/sim-bevy` (Bevy + wgpu)
Fenêtre 3D, terrain en relief procédural, avion en primitives, caméras
cockpit/externe, cycle jour/nuit, HUD complet, **six-pack d'instruments** (2D),
**guidage ILS + PAPI**, **son moteur synthétisé réactif**, **feux de navigation**
liés à l'électrique, **menu de sélection** (catalogue), **liaison backend**,
support **manette**. (Ancien client macroquad `sim-app` conservé en référence.)

### 3.3 Backend `apps/backend-java` (Spring Boot 3.3, **compilé & testé en vrai**)
Auth **JWT** (register/login, BCrypt), catalogue (avions/scénarios), **mises à
jour différentielles** d'assets, **carnet de vol / progression**. H2 par défaut,
profil PostgreSQL. Tous les endpoints vérifiés en direct (health, auth, 403 sur
route protégée, catalogue, flights/stats, manifest).

### 3.4 App web `apps/web` (Next.js)
Plateforme web existante (à repositionner comme portail du centre de formation /
théorie, cf. §5).

---

## 4. Ce qui nous MANQUE pour un rendu « ultra réaliste » et un produit pro

### 4.1 Rendu (priorité de la phase « autre PC »)
- **Vrais modèles 3D** (Blender → glTF/glb) : avion détaillé + cockpit 3D
  intérieur, bâtiments, véhicules, à la place des cubes.
- **Matériaux PBR + textures** (albedo, normal, roughness, metallic, AO).
- **Ciel atmosphérique** réaliste (diffusion), **nuages** (couches / volumétrique),
  **soleil/lune**, étoiles la nuit.
- **Éclairage & ombres** de qualité, **post-traitement** (bloom, tonemapping,
  SSAO, TAA/FXAA), **effet météo** (pluie/neige, brume).
- **Terrain réel** depuis DEM (SRTM/Copernicus) + textures satellite libres ;
  **streaming de chunks + LOD** pour couvrir une grande zone sans tout charger.
- **Cockpit 3D** avec instruments 3D fonctionnels (remplacer la surimpression 2D).
  *Fait (nov. 2026)* : tableau « classique » de C172 modélisé par script
  (`apps/sim-natif/tools/blender/cockpit_c172.py` → `cockpit.glb`, `manche.glb`) :
  auvent rembourré, pile radio à afficheurs lumineux, magnétos, master rouge,
  interrupteurs, mixture, console (trim, robinet), compas ; volants animés,
  manette des gaz et levier de volets mobiles ; le six-pack (écran du jeu) est
  posé dans la plaque d'instruments. Reste : aiguilles 3D, sièges, portes.
- **Feux de l'avion** *(fait)* : navigation rouge/verte/blanche, anticollision
  rouge, strobes à double éclat, phare d'atterrissage (touche L, faisceau réel
  la nuit) ; ils n'éclairent pas le sol en plein jour. Avion à l'échelle réelle
  du C172 (envergure 11,0 m). Le modèle extérieur actuel (C182, CC BY-NC-SA)
  reste réservé au développement : un C172 distribuable est à modéliser.
- **Eau**, reflets, détails de piste (marquages PBR, feux volumétriques).

### 4.2 Physique & systèmes (approfondissement)
- Souffle hélice sur l'empennage, décrochage asymétrique / vrille, fidélité
  train/freins, séquence de démarrage moteur réaliste.
- Plus d'avions ; systèmes avancés pour appareils plus gros (hydraulique,
  pressurisation) si un jour on dépasse l'aviation légère.
- Évolution possible du FDM vers le *blade element* (plus émergent).

### 4.3 Contenu pédagogique (le « centre de formation »)
- **Module cours théoriques** : leçons structurées (aérodynamique, météo,
  navigation, réglementation, systèmes, procédures), présentées « comme en salle
  de classe » (diapos, schémas, vidéos, voix).
- **Quiz / examens** par module, **cursus** progressif (déblocage), **briefing /
  débriefing** autour de chaque exercice de vol.
- **Suivi élève** : étendre le carnet de vol existant aux leçons et quiz réussis
  (le backend a déjà `flight_log` + stats ; ajouter `lesson`/`quiz_result`).
- **Mode instructeur** éventuel (suivi de plusieurs élèves).

### 4.4 Plateforme & qualité (rendre « pro »)
- **Données plutôt que code en dur** : charger avions/scénarios/leçons depuis le
  backend (on a déjà le catalogue + la liaison).
- **Mise à jour du client** : implémenter côté client le téléchargement du
  **manifeste différentiel** (le backend le sert déjà) pour livrer assets et
  contenus sans réinstaller.
- **Authentification côté client** (login → token) pour enregistrer vols/leçons.
- **CI** (GitHub Actions) : `cargo test`, `cargo clippy`, build backend Maven,
  à chaque push. **Tests client** et **tests backend** (MockMvc).
- **Pipeline d'assets** (dossier source, conventions, vérif de licence).
- **Packaging/installeur** du client (Windows en priorité), gestion des
  **options graphiques** (qualité/perf), **remappage des commandes**, profils.
- **Télémétrie opt-in** uniquement, avec consentement.

---

## 5. Où construire quoi (répartition proposée)

| Besoin | Où | Pourquoi |
| --- | --- | --- |
| Vol, rendu, cockpit, monde | `sim-bevy` (Rust/Bevy) | temps réel, GPU, glTF+PBR natifs |
| Moteur de vol | `fdm` (Rust) | pur, testable, réutilisable |
| Comptes, catalogue, progression, updates, cursus | `backend-java` | services, BD, sécurité |
| Cours théoriques, quiz, salle de classe | **`sim-bevy` (dans le jeu)** | tout au même endroit : apprendre et voler sans quitter le jeu |
| Contenu (leçons, scénarios, données avions) | BD backend + fichiers | data-driven, mise à jour sans recompiler |

> `apps/web` (Next.js) est mise de côté : aucune fonctionnalité pédagogique n'y
> sera développée. Le centre de formation vit entièrement dans le client Bevy.

Bevy charge nativement le **glTF** et gère le **PBR** : la bascule « vrai rendu »
se fait **sans changer de moteur**, en remplaçant les primitives par des modèles
et en activant matériaux/éclairage/post-traitement.

---

## 6. Feuille de route par phases

1. **Finir la logique** (en cours) : compléter le backend (refresh tokens,
   cursus/leçons, lier le client au carnet), stabiliser le client.
2. **GitHub** : créer le dépôt, pousser, mettre en place la **CI**. (gh est déjà
   connecté au compte `Alpha-tech-CG` ; aucun remote pour l'instant.)
3. **Modélisation Blender** : avion + cockpit + éléments de décor → glTF/glb
   (licences vérifiées), intégrés dans `sim-bevy`.
4. **Vrai rendu HD** : matériaux PBR, ciel atmosphérique, nuages, ombres,
   post-traitement, terrain réel (DEM) + streaming/LOD.
5. **Centre de formation DANS LE JEU** : écran « salle de classe » dans `sim-bevy`
   (liste des modules/leçons, lecture du cours, quiz jouable), relié au backend
   pour le contenu et la progression ; briefing/débriefing autour des exercices.
6. **Finition pro** : options graphiques, packaging/installeur, updater client,
   tests & CI complets, pipeline d'assets.

---

## 7. Prochaines actions concrètes (court terme)

- [x] Backend : cursus/leçons + quiz auto-corrigés + progression (`lesson`,
      `quiz_question`, `lesson_progress`) — compilé et testé en direct.
- [ ] **Client : écran « salle de classe » DANS LE JEU** (liste des leçons,
      lecture du cours, quiz jouable), via le module `net` → backend, avec
      contenu local de secours hors ligne.
- [x] Client : authentification (compte de dev) + enregistrement des vols et des
      quiz au backend ; en-tête salle de classe avec % d'avancement.
- [ ] Client : écran de login (saisie identifiants) au lieu d'un compte de dev.
- [ ] Backend : refresh tokens.
- [ ] Client : lecture du manifeste de mise à jour (téléchargement différentiel).
- [ ] Créer le dépôt GitHub et pousser, ajouter la CI (tests Rust + build Maven).
- [ ] Préparer le dossier `assets/` et les conventions (puis Blender sur l'autre PC).
