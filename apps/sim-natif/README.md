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
├── crates/
│   ├── fdm/        ← LE CŒUR : modèle de vol (physique), zéro rendu, testé
│   ├── sim-bevy/   ← client Bevy + wgpu (cible spec) : terrain 3D, avion, caméras, HUD
│   └── sim-app/    ← ancien prototype macroquad (conservé comme référence)
└── Cargo.toml      ← workspace
```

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
| Refaire le plein | R |
| Panne / redémarrage moteur | K |
| Conditions givrantes (on/off) | I |
| Dégivrer | H |
| Interrupteur général (master) | M |
| Trim (piqueur / cabreur) | [ / ] |
| Calage altimétrique QNH | , / . |
| Pause | Échap |

*(Démarrage à l'arrêt sur la piste, frein de parking serré : Z pour les gaz, puis ↓ pour cabrer.)*

## Écran de sélection (au lancement)

Au démarrage, un menu liste les **avions** et **scénarios** du catalogue
(récupérés du backend, ou liste locale par défaut en mode hors ligne). On choisit
avec **↑/↓** (avion) et **←/→** (scénario), puis **Entrée** lance le vol. Tant
que le menu est ouvert, les commandes et la physique sont gelées ; l'avion et le
scénario choisis s'affichent ensuite au HUD.

## Salle de classe (formation, dans le jeu)

La touche **T** ouvre la **salle de classe** : le programme (leçons par module,
servies par le backend ou en secours local hors ligne), la lecture du cours avec
l'exercice pratique lié, et un **quiz jouable** (**Entrée** pour le lancer,
touches **1–4** pour répondre, correction et note immédiates, seuil 70 %).
Objectif : apprendre la théorie et voler au même endroit — tout dans le jeu.

**Connexion & progression** : au lancement, un **écran de login** demande
l'identifiant et le mot de passe (Tab change de champ, Entrée se connecte — le
compte est créé s'il n'existe pas, **Échap** = jouer en invité). Pour un
auto-login de dev, définir `ACADEMIE_USER` + `ACADEMIE_PASS` dans l'environnement.
Une fois connecté, chaque **vol** (à l'atterrissage) et chaque **quiz** sont
envoyés au backend, et l'en-tête de la salle de classe affiche l'élève et son
**% d'avancement**. Sans backend / en invité, le jeu reste jouable (progression
non enregistrée).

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
  rendu 2D en surimpression) et **guidage ILS** : approche cap Nord avec croix
  localizer/glide sur l'horizon, ligne LOC/GS au HUD, et **feux PAPI** (rouge/
  blanc selon la pente) près du seuil.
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
