# Photographier les avions pour la génération 3D

Les modèles 3D des avions (C172, PA-28, Beechcraft, DA40…) seront générés par IA
(Tripo, « Multi-vues → 3D ») à partir de **tes propres photos**, prises à
Maya-Maya. Tes photos t'appartiennent : aucun problème de droits d'auteur, ce
qui n'est pas le cas des photos trouvées sur internet.

## Ce qu'il faut pour chaque avion

Quatre photos au minimum, l'avion **entier** dans le cadre, à environ **15 à
25 m** de distance, l'appareil tenu à **hauteur de l'aile** (pas plus haut) :

| N° | Vue                       | Comment                                                        |
|----|---------------------------|----------------------------------------------------------------|
| 1  | **Avant**                 | Face au nez, dans l'axe, hélice visible                        |
| 2  | **Côté gauche**           | Bien perpendiculaire au fuselage (le profil exact)             |
| 3  | **Arrière**               | Dans l'axe, derrière la queue                                  |
| 4  | **Côté droit**            | Perpendiculaire, comme la n° 2                                 |
| 5  | Trois-quarts avant gauche | Facultative, aide pour le capot et le pare-brise               |
| 6  | Trois-quarts arrière droit| Facultative, aide pour l'empennage                             |

## Conditions

- **Ciel couvert ou soleil derrière toi** : pas de contre-jour, peu d'ombres
  dures, pas de reflets sur le pare-brise si possible.
- **Avion seul** : personne devant ou dessus, pas d'autre avion derrière qui se
  confond avec lui, pas de housse ni de cales visibles si possible.
- **Même avion pour toutes les vues** d'une série (même livrée).
- Format : JPG ou PNG, la plus grande taille possible (pas de zoom numérique).

## Autorisations et vie privée

- Demande l'accord du propriétaire de l'avion ou de l'aéroclub, et respecte les
  règles de sécurité de la zone (accès au tarmac autorisé seulement).
- Évite les personnes et les visages dans le cadre.
- Les **immatriculations** (TN-…) et les logos seront **remplacés** dans le jeu
  (livrée « Académie », immatriculation fictive) : inutile de les cacher sur la
  photo, mais on ne les gardera pas.

## Ensuite

1. Dépose les photos dans `C:\Users\miche\Pictures\avions\<TYPE>\` (par exemple
   `C172\avant.jpg`, `C172\gauche.jpg`…).
2. Claude les envoie à Tripo (vue multiple, modèle **H2.5** : seul exportable
   avec l'offre gratuite, 40 crédits par avion), télécharge le GLB, puis :
   `blender -b -P tools/blender/importer_ia.py -- --entree <glb> --type C172`
   (dimensions réelles, orientation, origine au centre de gravité, disque
   d'hélice, feux) → `assets/dev-only/aircraft/C172/` qui remplace alors le
   modèle du dépôt **en développement seulement**.

## Licence : à régler avant de vendre le jeu

- Offre **gratuite** Tripo : modèles **publics** et **non commerciaux** →
  développement seulement (`distribuable = false`).
- Pour la version commerciale : régénérer (ou relicencier) avec une offre
  **Pro** ou supérieure (modèles privés, usage commercial).
- Les **marques** Cessna, Piper, Beechcraft… et l'apparence de leurs avions
  appartiennent à leurs constructeurs : les simulateurs commerciaux obtiennent
  en général une **licence** auprès d'eux. Sans licence, prévoir des noms
  génériques dans la version vendue. À vérifier avec un juriste.
