# Académie de Pilotage Virtuelle — Contexte et architecture

> Document de référence pour toute personne (ou IA) qui travaille sur le projet.
> Version MVP — 23 septembre 2026.

---

## 1. Contexte

L'Académie de Pilotage Virtuelle est une plateforme web d'apprentissage du pilotage qui réunit théorie, pratique en simulateur et suivi pédagogique au même endroit.

**Le problème :** apprendre à piloter coûte cher et demande soit un aéroclub, soit un PC puissant avec un simulateur (X-Plane, MSFS). En Afrique centrale francophone, les deux sont rares.

**La solution :** un simulateur ultra réaliste qui tourne sur nos serveurs GPU et s'affiche en streaming dans le navigateur de l'élève. L'élève n'a besoin que d'un navigateur et d'une connexion correcte, même sur un ordinateur modeste ou un téléphone.

**Marché cible au lancement :** Brazzaville et l'Afrique centrale francophone. Langue : français.

### Positionnement réglementaire

- La plateforme est une **préparation au pilotage**, pas une formation officielle.
- Les heures de simulateur **ne comptent pas** pour une licence PPL/LAPL (pas de certification FSTD).
- L'accès à l'examen officiel passe par un organisme agréé (ATO/DTO) : on vise des **partenariats**.
- L'IA instructeur ne valide aucune progression officielle ; seul un instructeur humain qualifié le peut.

---

## 2. Objectifs du MVP

1. Prouver qu'un vol streamé depuis Brazzaville est pilotable (latence < 100 ms, 30 i/s minimum).
2. Offrir un parcours complet : cours → QCM → vol → débriefing → progression.
3. Valider le modèle économique : heure de vol facturée à l'élève, coût GPU maîtrisé.
4. Obtenir une démo solide pour négocier avec Laminar Research (X-Plane) et des ATO/DTO.

### Périmètre

| Inclus dans le MVP | Reporté |
| --- | --- |
| FlightGear streamé (Cessna 172) | X-Plane / MSFS |
| Zone de vol : Brazzaville et environs | Autres régions |
| Premiers modules de théorie PPL/LAPL | Programme complet |
| QCM + fiches de progression | Examens blancs certifiés |
| IA instructeur (alertes + débriefing) | ATC vocal complet |
| Double commande avec instructeur humain | Multijoueur, vols en groupe |
| Réservation de créneaux | Application mobile native |
| Paiement de l'heure de vol (mobile money) | Abonnements, offres entreprises |
| Joystick USB, clavier/souris, inclinaison téléphone | Retour de force, cockpits physiques |

---

## 3. Rôles

| Rôle | Responsabilités |
| --- | --- |
| **Élève** | Cours, QCM, réservation et paiement d'heures de vol, vols, débriefings, progression |
| **Instructeur humain** | Double commande, annotation des débriefings, validation des étapes clés |
| **IA instructeur** | Surveillance du vol, alertes, explications, débriefing, questions de théorie |
| **Administrateur** | Contenus, comptes, créneaux, serveurs GPU, paiements |

---

## 4. Architecture générale

Principe : **un VPS bon marché porte la plateforme, une instance GPU facturée à l'heure porte les simulateurs.** Le GPU n'est allumé que pendant les créneaux réservés.

```mermaid
flowchart LR
    E[Navigateur élève] -->|HTTPS : site, cours, QCM| V[VPS OVH<br/>Plateforme]
    E <-->|WebRTC : vidéo + commandes| G[Instance GPU L4<br/>Conteneurs simulateur]
    V -->|Allume / éteint, lance / arrête| G
    G -->|Télémétrie du vol| V
    I[Instructeur] <-->|WebRTC : double commande + audio| G
    V -->|Requêtes| L[API LLM]
```

### 4.1 Composants

| Composant | Hébergement | Rôle |
| --- | --- | --- |
| **Frontend web** | VPS | Interface élève, instructeur, admin ; lecteur WebRTC ; capture des commandes |
| **API backend** | VPS | Comptes, cours, QCM, réservations, paiements, progression |
| **Orchestrateur** | VPS | Pilote l'API OVH (instance GPU) et Docker (conteneurs de session) |
| **Service IA instructeur** | VPS + API LLM | Moteur de règles temps réel, débriefings, questions-réponses |
| **Base de données** | VPS | Utilisateurs, contenus, vols, télémétrie, résultats |
| **Conteneur simulateur** | Instance GPU | FlightGear + JSBSim + Selkies-GStreamer, un par élève en vol |

### 4.2 Hébergement

- **Plateforme :** VPS OVH classique (pas de GPU nécessaire).
- **Simulateurs :** instance OVH Public Cloud **L4-90** (1 GPU NVIDIA L4, 24 Go VRAM, 22 vCPU, 90 Go RAM).
- **Facturation GPU :** à l'heure au lancement (≈ 1,44 €/h). Le mensuel est irréversible : ne le choisir que si l'occupation est proche de 24h/24.
- **Trafic sortant :** gratuit chez OVH, ce qui est essentiel pour le streaming vidéo.
- **Région :** à choisir après mesure de latence réelle depuis Brazzaville.

---

## 5. Simulateur et streaming

### 5.1 Conteneur de session

Chaque élève en vol = **un conteneur Docker** sur l'instance GPU.

- **Simulateur :** FlightGear (Linux), modèle de vol JSBSim, avion Cessna 172 (c172p).
- **Streaming :** Selkies-GStreamer (open source, WebRTC).
- **Encodage :** matériel NVENC, 720p, 30 à 60 i/s, débit adaptatif.
- **Partage GPU :** NVIDIA Container Toolkit ; objectif 2 à 4 sessions par L4 (à valider par test de charge).
- **Démarrage :** session prête en moins de 30 s.
- **Isolation :** aucune donnée partagée entre conteneurs.

### 5.2 Cycle de vie d'une session

```mermaid
sequenceDiagram
    participant E as Élève
    participant V as Plateforme (VPS)
    participant G as Instance GPU
    E->>V: Clique « Voler » (créneau réservé et payé)
    V->>G: Allume l'instance si éteinte
    V->>G: Lance un conteneur de session
    G-->>V: Session prête (adresse WebRTC)
    V-->>E: Connexion au flux
    E<<->>G: Vidéo + commandes (WebRTC)
    G->>V: Télémétrie en continu
    E->>V: Fin du vol (ou fin du créneau)
    V->>G: Arrête le conteneur
    V->>G: Éteint l'instance si plus aucune session
```

### 5.3 Commandes

- **Matériel USB** (joystick, manche, palonnier, manette des gaz) : Gamepad API du navigateur (WebHID si besoin).
- **Sans matériel :** clavier et souris ; sur téléphone, inclinaison de l'appareil (DeviceOrientation).
- **Transport :** canal de données WebRTC vers le conteneur, injecté dans FlightGear.

---

## 6. IA instructeur

Deux couches distinctes :

| Couche | Technologie | Moment | Rôle |
| --- | --- | --- | --- |
| **Moteur de règles** | Code déterministe | Temps réel | Détecte les situations dangereuses et déclenche les alertes |
| **LLM** | API externe | Après l'alerte, hors vol | Explique, débriefe, répond aux questions de théorie |

**Règles importantes :**

- Le LLM **ne prend aucune décision en temps réel** (latence trop élevée).
- Les réponses du LLM sont **ancrées dans les contenus validés** de l'académie (manuels, checklists, procédures).
- Exemples d'alertes : approche du décrochage, vitesse hors plage, inclinaison excessive, oubli de checklist.

### Télémétrie (FDR)

- Lecture des paramètres via le *property tree* de FlightGear, plusieurs fois par seconde.
- Paramètres minimum : position, altitude, vitesse indiquée, cap, assiette, inclinaison, incidence, régime moteur, positions des commandes, volets.
- Stockage par vol, utilisé pour le débriefing, le rejeu 3D et les courbes.

---

## 7. Parcours pédagogique

```mermaid
flowchart LR
    A[Cours] --> B[QCM]
    B -->|Réussi| C[Vol pratique]
    B -->|Échoué| A
    C --> D[Débriefing IA]
    D --> E[Fiche de progression]
    E -->|Étape clé| F[Validation instructeur]
```

**Modules du MVP :** principes du vol, instruments de base, effets primaires des commandes, circuit d'aérodrome, décollage et atterrissage.

**Contrainte :** la partie théorie doit fonctionner en 3G/4G et sur téléphone d'entrée de gamme.

---

## 8. Exigences non fonctionnelles

| Exigence | Cible |
| --- | --- |
| Latence aller-retour élève – GPU | < 100 ms |
| Débit pour voler | ~5 à 10 Mbit/s stables (à confirmer en test) |
| Fluidité | ≥ 30 images/s |
| Navigateurs | Chrome, Edge, Firefox, Safari récents |
| Sécurité | HTTPS partout, mots de passe hachés, sessions isolées |
| Données personnelles | Accès limité, suppression sur demande |

---

## 9. Licences et logiciels

| Élément | Licence | Coût |
| --- | --- | --- |
| FlightGear + JSBSim | Open source | 0 € |
| Selkies-GStreamer | Open source | 0 € |
| NVIDIA Container Toolkit | Gratuit | 0 € |
| X-Plane 12 Pro (phase suivante) | Commerciale, une clé par machine | 1 000 $ par serveur ; streaming à faire confirmer par écrit par Laminar Research |

---

## 10. Budget d'infrastructure (repères)

| Poste | Hypothèse | Coût estimé |
| --- | --- | --- |
| Instance GPU L4-90 | 8 h/jour × 30 jours = 240 h | ≈ 345 €/mois (≈ 226 000 FCFA) |
| Même instance 24h/24 | 730 h | ≈ 1 050 €/mois (≈ 690 000 FCFA) |
| Trafic sortant | Inclus | 0 € |
| VPS plateforme | Offre OVH | À chiffrer |
| API LLM | Selon volume | À chiffrer |

Capacité d'une instance : 3 sessions × 8 h × 30 jours = **720 heures de vol/mois**.
Taux de change : 1 € = 655,957 FCFA. Prix à reconfirmer dans l'espace client OVH.

---

## 11. Feuille de route

| Phase | Durée | Livrable | Condition pour continuer |
| --- | --- | --- | --- |
| 1. Preuve technique | 3–4 sem. | FlightGear streamé depuis L4, piloté depuis Brazzaville | Latence et fluidité OK |
| 2. Plateforme de base | 6–8 sem. | Comptes, cours, QCM, réservation, progression | Parcours complet testable |
| 3. IA instructeur | 4–6 sem. | Alertes, télémétrie, rejeu 3D, débriefing | Débriefings utiles selon un instructeur |
| 4. Double commande + paiement | 3–4 sem. | Instructeur en ligne, paiement mobile money | Premier vol payé |
| 5. Pilote | 4 sem. | 10 à 20 élèves testeurs | Retours et taux de réservation mesurés |

---

## 12. Questions ouvertes

- Quelle région d'hébergement donne la meilleure latence réelle depuis Brazzaville ?
- Combien de sessions FlightGear fluides tiennent sur un seul GPU L4 ?
- Quel fournisseur de paiement mobile money intégrer en premier ?
- Quel LLM et quel coût par débriefing ?
- Laminar Research autorise-t-il le streaming à distance avec la licence Pro ?
