# Images embarquées

| Fichier | Usage | Provenance | Statut des droits |
| --- | --- | --- | --- |
| `cockpit.png` | fond de l'accueil et du panneau de connexion / inscription (`src/portail.rs`) | **capture du jeu lui-même** (2026-11-22) : cockpit du Diam's PI 01 en approche sur Maya-Maya à 17 h 36, rendu Haut, prise avec `ACADEMIE_SANS_UI=1 ACADEMIE_PAGE=vol ACADEMIE_VOL=air ACADEMIE_VUE=cockpit ACADEMIE_HEURE=17.6 ACADEMIE_HEURE_FIGE=1 ACADEMIE_GRAPHISMES=haut`, recadrée en 1264 × 848 | ✅ œuvre propre, aucun droit tiers. Remplace l'ancienne photo d'un cockpit d'Airbus A330 (licence inconnue, marque visible), retirée pour la diffusion |

Pourquoi un PNG : Bevy lit le PNG sans dépendance supplémentaire (le JPEG
demanderait d'activer une fonctionnalité et de télécharger un décodeur).
L'image est intégrée au binaire (`include_bytes!`) et recadrée à l'affichage
façon `object-cover` (aucune déformation, quelle que soit la taille de fenêtre).

Pour la remplacer par une plus belle capture (après la phase « rendu HD »), il suffit de remplacer `cockpit.png` : le code s'adapte à sa taille.
