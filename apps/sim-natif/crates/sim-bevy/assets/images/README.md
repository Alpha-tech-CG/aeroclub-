# Images embarquées

| Fichier | Usage | Provenance | Statut des droits |
| --- | --- | --- | --- |
| `cockpit.png` | fond de l'accueil et du panneau de connexion / inscription (`src/portail.rs`) | copie convertie en PNG de `apps/web/public/images/cockpit.jpeg` (même visuel que les pages web), fournie par le propriétaire du projet | ⚠️ **à vérifier avant toute diffusion** : licence d'origine non documentée, et l'image montre un marquage de constructeur (« AIRBUS A330 ») |

Pourquoi un PNG : Bevy lit le PNG sans dépendance supplémentaire (le JPEG
demanderait d'activer une fonctionnalité et de télécharger un décodeur).
L'image est intégrée au binaire (`include_bytes!`) et recadrée à l'affichage
façon `object-cover` (aucune déformation, quelle que soit la taille de fenêtre).

Avant une version publique ou commerciale, il faut soit obtenir/consigner ici
une licence autorisant la redistribution dans un jeu commercial, soit remplacer
l'image (ex. capture de notre propre rendu une fois la phase « rendu HD »
terminée). Il suffit de remplacer `cockpit.png` : le code s'adapte à sa taille.
