# Vols encadrés en fichiers

Chaque fichier `*.toml` de ce dossier est un vol encadré. Les missions sont
triées par `ordre`. Pour créer ou modifier un exercice, aucune compilation :

- **Pendant le développement** : modifier les fichiers ici (relancer le jeu).
- **Jeu installé** : déposer un fichier dans
  `%APPDATA%\academie-pilotage\missions\`. Une mission de même `id` remplace
  la mission livrée ; un nouvel `id` ajoute une mission au programme.

Une faute (clé inconnue, clairance mal écrite, mission sans poser…) est
signalée dans le journal du jeu, et la mission est ignorée.

## En-tête

| Clé | Sens |
|---|---|
| `id` | identifiant unique (les sauvegardes s'en servent : ne pas le changer) |
| `ordre` | place dans le programme (10, 20, 30…) |
| `phase`, `titre`, `briefing`, `theorie` | textes affichés |
| `cours` | leçons à valider avant le vol (codes du programme théorique) |
| `recompense_xp`, `recompense_credits` | récompenses |
| `avion_code`, `avion_nom` | facultatif (Diam's PI 01 par défaut) |
| `vent = { depuis = 140, kt = 12 }` | facultatif : vent imposé |
| `depart_finale = { distance_m = 9000, hauteur_m = 470, kt = 90 }` | facultatif : départ en finale 05 |
| `depart_parking = true` | facultatif : départ au parking de l'aéroclub |
| `panne_a = 2` | facultatif : panne moteur au début de l'exercice n° 2 (0 = le premier) |
| `piste = "23"` | facultatif : piste en service pendant le vol ("05" par défaut ; pas d'exercice `ils` en 23) |

## Exercices (`[[objectif]]`, dans l'ordre)

Chaque exercice a un `libelle` (texte affiché) et un `type` :

| `type` | Valeurs |
|---|---|
| `decoller` | — |
| `altitude` | `ft` |
| `cap` | `deg`, `tol` |
| `palier` | `alt` (ft), `tol` (ft), `s` (secondes tenues) |
| `montee`, `descente`, `vol_lent`, `plane` | `kt`, `tol`, `s` |
| `virage` | `incl` (°), `tol`, `tour` (degrés à tourner) |
| `decrochage` | `perte` (ft maximum) |
| `remise_de_gaz` | `h` (ft sol) |
| `survol` | `lat`, `lon`, `r` (m) |
| `ils` | `s` (secondes établi sur l'ILS 05) |
| `moteur_en_marche`, `point_arret` | — |
| `radio` | `clairances = ["roulage", "decollage", …]` |
| `eloignement` | `m` (mètres du terrain) |
| `poser` | `taux_max` (ft/min) — **toujours le dernier exercice** |

Clairances radio : `roulage`, `decollage`, `vent_arriere`, `atterrissage`,
`sortie_zone`, `retour`, `mayday`, `remise_gaz`, `attente_depart`, `continuer`.
