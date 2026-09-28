# Académie de Pilotage Virtuelle — Fonctionnalités par profil

> Document de spécification fonctionnelle.  
> Version MVP — 23 septembre 2026.

---

## Vue d'ensemble

Ce document décrit l'ensemble des fonctionnalités attendues pour chaque profil utilisateur de la plateforme :

- **Élève**
- **Instructeur humain**
- **IA instructeur**
- **Administrateur**

Chaque section détaille les capacités, actions et accès associés au profil.

---

## 1. Profil : Élève

### 1.1 Théorie et apprentissage

- Consulter la liste des modules de cours disponibles.
- Accéder au contenu d'un module (texte, images, vidéos, schémas).
- Télécharger ou lire des fiches pédagogiques associées aux modules.
- Marquer un module comme « lu » ou « en cours ».
- Passer un QCM à la fin de chaque module.
- Voir le score obtenu au QCM (nombre de bonnes réponses, pourcentage).
- Consulter le détail des réponses (questions, réponses choisies, bonnes réponses, explications).
- Repasser un QCM en cas d'échec (selon les règles définies).
- Suivre sa progression globale :
  - Modules complétés / modules totaux.
  - QCM réussis / QCM totaux.
  - Pourcentage de progression par parcours (PPL/LAPL, modules libres).
- Consulter un résumé de progression sur le tableau de bord.

### 1.2 Réservation et paiement

- Consulter le calendrier des créneaux disponibles (vue jour / semaine).
- Filtrer les créneaux par :
  - Type (avec instructeur / sans instructeur).
  - Durée (30 min, 1 h, etc.).
  - Exercice (circuit, décollage, atterrissage, etc.).
- Voir le statut d'un créneau (disponible, réservé, complet, annulé).
- Réserver un créneau :
  - Sélectionner date et heure.
  - Choisir le type de vol et l'exercice.
  - Confirmer la réservation.
- Payer l'heure de vol :
  - Choisir la méthode de paiement (mobile money, carte, etc.).
  - Saisir les informations de paiement.
  - Confirmer le paiement.
- Recevoir une confirmation de réservation et de paiement (email, notification, écran).
- Consulter l'historique de ses réservations :
  - Date, heure, type de vol, exercice.
  - Statut (à venir, effectué, annulé).
  - Montant payé.
- Consulter l'historique de ses paiements.
- Annuler un créneau (selon les règles de délai et de remboursement).
- Demander le déplacement d'un créneau (si fonctionnalité activée).

### 1.3 Vol et pratique

- Accéder à la page « Mes vols » depuis le tableau de bord.
- Voir la liste des vols à venir avec un bouton « Voler » activable au début du créneau.
- Lancer une session de vol :
  - Cliquer sur « Voler ».
  - Attendre la préparation de la session (message « Session en cours de préparation »).
  - Être redirigé vers l'interface de vol une fois la session prête.
- Configurer ses commandes avant le vol :
  - Choisir le type de contrôle (joystick USB, clavier/souris, inclinaison téléphone).
  - Tester et calibrer les commandes (si nécessaire).
- Piloter l'avion pendant la session :
  - Voir le flux vidéo du simulateur en temps réel (WebRTC).
  - Contrôler l'avion (gauchissement, tangage, lacet, puissance, volets, etc.).
  - Accéder aux instruments de bord (anémomètre, altimètre, horizon artificiel, etc.).
- Recevoir des alertes en temps réel de l'IA instructeur :
  - Alertes visuelles (messages, couleurs, icônes).
  - Alertes sonores (bips, messages vocaux, si activé).
  - Types d'alertes :
    - Approche du décrochage.
    - Vitesse trop faible / trop élevée.
    - Inclinaison excessive.
    - Assiette dangereuse.
    - Oubli de checklist (volets, train, mélange, etc.).
    - Pente d'approche incorrecte.
- Effectuer des exercices guidés :
  - Suivre les consignes affichées (décollage, circuit, atterrissage, etc.).
  - Recevoir des indications contextuelles (si mode « assisté » activé).
- Terminer le vol :
  - Atterrir et rouler jusqu'au parking.
  - Cliquer sur « Terminer le vol » (ou fin automatique à la fin du créneau).
  - Être redirigé vers la page de débriefing.

### 1.4 Débriefing et progression

- Accéder au débriefing automatique après chaque vol.
- Consulter un résumé du vol :
  - Date et heure.
  - Durée.
  - Exercice réalisé.
  - Conditions (météo, piste, etc., si configuré).
- Voir les points forts identifiés par l'IA.
- Voir les erreurs et axes d'amélioration identifiés par l'IA.
- Visualiser la télémétrie du vol sous forme de courbes :
  - Altitude en fonction du temps.
  - Vitesse indiquée en fonction du temps.
  - Assiette et inclinaison en fonction du temps.
  - Puissance moteur en fonction du temps.
- Revoir le vol en mode « rejeu » (si fonctionnalité implémentée) :
  - Lecture vidéo synchronisée avec la télémétrie.
  - Possibilité de mettre en pause, avancer, reculer.
- Recevoir des recommandations de l'IA :
  - Modules de théorie à revoir.
  - Exercices à refaire.
  - Conseils spécifiques (gestion de la vitesse, de l'assiette, etc.).
- Consulter une fiche de progression automatique générée après le vol.
- Accéder à l'historique de tous ses débriefings.
- Voir les validations d'étapes clés par un instructeur humain :
  - Premier décollage validé.
  - Premier circuit validé.
  - Premier atterrissage validé.
  - Etc.
- Consulter un carnet de progression global :
  - Nombre total d'heures de vol.
  - Nombre de vols effectués.
  - Compétences validées (liste).
  - Commentaires et remarques des instructeurs.
- Exporter ou imprimer son carnet de progression (PDF, si activé).

---

## 2. Profil : Instructeur humain

### 2.1 Gestion des élèves

- Accéder à la liste de ses élèves assignés.
- Rechercher un élève par nom, prénom ou identifiant.
- Consulter le profil d'un élève :
  - Informations de base (nom, prénom, contact).
  - Date d'inscription.
  - Statut (actif, inactif, suspendu).
- Consulter la progression d'un élève :
  - Modules de théorie complétés.
  - QCM réussis / échoués.
  - Heures de vol effectuées.
  - Étapes clés validées / non validées.
- Consulter l'historique des vols d'un élève :
  - Liste des vols avec date, durée, exercice, résultat.
  - Accès aux débriefings et télémétries.
- Ajouter des notes internes sur un élève (visibles uniquement par les instructeurs et admins).

### 2.2 Double commande et vols en direct

- Voir la liste des vols en cours avec ses élèves.
- Rejoindre une session de vol en tant qu'instructeur :
  - Cliquer sur « Rejoindre le vol ».
  - Être connecté au même flux vidéo que l'élève.
  - Pouvoir communiquer en audio avec l'élève (micro / haut-parleur).
- Voir les mêmes instruments et indications que l'élève.
- Prendre le contrôle des commandes :
  - Mode « observation » : l'instructeur voit mais ne contrôle pas.
  - Mode « double commande » : l'instructeur peut reprendre partiellement ou totalement le contrôle.
  - Indication claire pour l'élève lorsque l'instructeur prend le contrôle.
- Annoter le vol en temps réel :
  - Ajouter des marqueurs sur la télémétrie (ex. : « ici, vitesse trop élevée »).
  - Ajouter des commentaires vocaux ou textuels pendant le vol.
- Terminer sa participation au vol :
  - Quitter la session tout en laissant l'élève continuer (si configuré).
  - Ou terminer le vol pour l'élève (en cas de problème de sécurité).

### 2.3 Validation et évaluation

- Accéder à la liste des vols nécessitant une validation.
- Consulter le débriefing automatique d'un vol.
- Visualiser la télémétrie et le rejeu du vol.
- Ajouter des commentaires personnalisés sur le débriefing :
  - Points forts.
  - Points à améliorer.
  - Recommandations spécifiques.
- Valider ou invalider des étapes clés pour un élève :
  - Premier décollage.
  - Premier circuit.
  - Premier atterrissage.
  - Atterrissage par vent de travers.
  - Etc.
- Définir des objectifs pédagogiques pour un élève :
  - Objectifs à court terme (prochain vol, prochaine semaine).
  - Objectifs à moyen terme (prochain mois).
- Signaler un problème de comportement ou de sécurité :
  - Ajouter un signalement au profil de l'élève.
  - Notifier l'administration si nécessaire.
- Consulter l'historique des validations et évaluations faites pour chaque élève.

### 2.4 Planification

- Définir ses disponibilités pour les créneaux avec instructeur :
  - Jours et heures de disponibilité.
  - Types d'exercices qu'il accepte de superviser.
- Consulter son planning :
  - Vols à venir avec ses élèves.
  - Créneaux libres.
  - Créneaux annulés.
- Recevoir des notifications :
  - Rappel de vol à venir (email, notification interne).
  - Annulation ou modification d'un créneau.
  - Nouveau vol réservé avec un élève.
- Demander l'ouverture ou la fermeture de créneaux spécifiques (selon règles administratives).

---

## 3. Profil : IA instructeur

### 3.1 Surveillance du vol (temps réel)

- Analyser en continu la télémétrie du vol (plusieurs fois par seconde).
- Paramètres surveillés (minimum) :
  - Position (latitude, longitude).
  - Altitude.
  - Vitesse indiquée.
  - Cap.
  - Assiette (tangage).
  - Inclinaison (roulis).
  - Incidence (angle d'attaque).
  - Régime moteur (RPM).
  - Positions des commandes (manche, palonnier, manette des gaz).
  - Positions des volets, train, freins, etc.
- Détecter les situations dangereuses ou anormales :
  - Approche du décrochage (vitesse faible, incidence élevée).
  - Vitesse hors plage normale pour la phase de vol.
  - Inclinaison excessive (risque de perte de contrôle).
  - Assiette dangereuse (nez trop haut / trop bas).
  - Pente d'approche trop forte ou trop faible.
  - Oubli de checklist (volets, train, mélange, pompe, etc.).
  - Configurations incohérentes (train sorti à haute vitesse, etc.).
- Déclencher des alertes en temps réel :
  - Alertes visuelles dans l'interface élève (messages, couleurs, icônes).
  - Alertes sonores (bips, messages vocaux, si activé).
  - Niveaux d'alerte (information, avertissement, danger).
- Enregistrer les événements marquants pour le débriefing :
  - Heure et position de chaque alerte.
  - Paramètres de vol au moment de l'alerte.
  - Contexte (phase de vol, exercice en cours).

### 3.2 Débriefing et accompagnement (hors vol)

- Générer automatiquement un débriefing structuré après chaque vol :
  - Résumé du vol (durée, exercice, conditions).
  - Chronologie des événements marquants.
  - Liste des alertes déclenchées.
- Identifier les points forts :
  - Bonnes pratiques respectées.
  - Phases de vol bien exécutées.
  - Progression par rapport aux vols précédents.
- Identifier les erreurs et axes d'amélioration :
  - Erreurs récurrentes.
  - Phases de vol problématiques.
  - Paramètres mal gérés (vitesse, assiette, etc.).
- Produire des explications pédagogiques :
  - Explications ancrées dans les contenus validés de l'académie.
  - Références aux modules de théorie pertinents.
  - Conseils concrets pour s'améliorer.
- Répondre aux questions de théorie de l'élève (via API LLM) :
  - Questions sur les instruments.
  - Questions sur les procédures.
  - Questions sur la météorologie, la navigation, etc.
- Recommander des modules ou exercices à revoir :
  - En fonction des erreurs commises.
  - En fonction des objectifs pédagogiques de l'élève.
- Générer des fiches de progression automatiques :
  - Résumé des compétences travaillées.
  - Évaluation qualitative (bien, moyen, à améliorer).
  - Recommandations pour la suite.

### 3.3 Support à l'instructeur humain

- Pré-remplir des débriefings que l'instructeur peut annoter et modifier.
- Mettre en évidence les vols ou élèves nécessitant une attention particulière :
  - Vols avec nombreuses alertes.
  - Élèves avec erreurs récurrentes.
  - Progression anormalement lente ou rapide.
- Fournir des statistiques agrégées aux instructeurs et admins :
  - Taux de réussite par exercice.
  - Erreurs fréquentes par type d'exercice.
  - Distribution des alertes par catégorie.
- Suggérer des objectifs pédagogiques pour les élèves (à valider par l'instructeur).

---

## 4. Profil : Administrateur

### 4.1 Gestion des comptes

- Accéder à la liste de tous les comptes (élèves, instructeurs, admins).
- Rechercher un compte par nom, prénom, email ou identifiant.
- Filtrer la liste par rôle, statut ou date d'inscription.
- Créer un nouveau compte :
  - Saisir les informations de base (nom, prénom, email, mot de passe).
  - Assigner un rôle (élève, instructeur, admin).
  - Assigner des permissions spécifiques (si nécessaire).
- Modifier un compte existant :
  - Informations personnelles.
  - Rôle et permissions.
  - Statut (actif, inactif, suspendu).
- Suspendre ou désactiver un compte.
- Supprimer un compte (avec confirmation et journalisation).
- Réinitialiser le mot de passe d'un compte.
- Consulter les logs d'activité d'un compte :
  - Connexions (date, heure, IP).
  - Actions sensibles (paiements, modifications, etc.).

### 4.2 Gestion des contenus pédagogiques

- Accéder à la liste des modules de cours.
- Créer un nouveau module :
  - Titre, description, objectif pédagogique.
  - Contenu (texte, images, vidéos, schémas).
  - Ordre dans le parcours.
- Modifier un module existant.
- Supprimer ou archiver un module.
- Créer des fiches pédagogiques associées aux modules.
- Accéder à la liste des QCM.
- Créer un nouveau QCM :
  - Titre, module associé.
  - Questions (texte, image, schéma).
  - Réponses possibles (une ou plusieurs bonnes réponses).
  - Explications pour chaque réponse.
  - Score minimum de réussite.
- Modifier un QCM existant.
- Supprimer ou archiver un QCM.
- Organiser les modules et QCM en parcours :
  - Parcours PPL/LAPL complet.
  - Parcours libres (thèmes spécifiques).
  - Conditions de progression (ordre, scores minimums).
- Définir les conditions de réussite globales :
  - Nombre minimum de modules complétés.
  - Nombre minimum de QCM réussis.
  - Nombre minimum d'heures de vol par type d'exercice.

### 4.3 Gestion des créneaux et ressources

- Accéder à la liste des créneaux de vol.
- Créer des types de créneaux :
  - Avec instructeur / sans instructeur.
  - Durée (30 min, 1 h, etc.).
  - Exercices associés.
  - Prix par type.
- Modifier les paramètres d'un type de créneau.
- Supprimer ou archiver un type de créneau.
- Définir les règles de réservation :
  - Délai minimum avant un créneau.
  - Délai maximum d'annulation.
  - Nombre maximum de réservations par élève.
  - Politiques de remboursement.
- Gérer les disponibilités des instructeurs :
  - Valider ou modifier les disponibilités soumises par les instructeurs.
  - Ouvrir ou fermer des créneaux en fonction des ressources.
- Superviser l'état des instances GPU :
  - Voir les instances actives / inactives.
  - Voir le nombre de sessions par instance.
  - Accéder aux métriques de performance (CPU, GPU, mémoire, réseau).
- Configurer les règles d'allocation des ressources GPU :
  - Nombre maximum de sessions par instance.
  - Seuils d'allumage et d'extinction automatique.
  - Priorités entre types de créneaux.

### 4.4 Gestion des paiements

- Configurer les méthodes de paiement disponibles :
  - Mobile money (opérateurs à définir).
  - Carte bancaire.
  - Autres (selon contexte local).
- Configurer les devises acceptées (FCFA, EUR, etc.).
- Consulter l'historique des transactions :
  - Par élève, par date, par montant, par statut.
- Consulter le détail d'une transaction :
  - Montant, devise, méthode de paiement.
  - Statut (réussi, échoué, remboursé).
  - Créneau associé.
- Gérer les remboursements et avoirs :
  - Initier un remboursement.
  - Ajouter un avoir sur un compte.
  - Justifier le remboursement (motif).
- Exporter des rapports financiers :
  - Chiffre d'affaires par période.
  - Heures de vol vendues par type.
  - Revenus par méthode de paiement.
  - Remboursements et avoirs.

### 4.5 Supervision technique

- Accéder à un tableau de bord technique :
  - Nombre d'utilisateurs connectés.
  - Nombre de sessions de vol actives.
  - État des instances GPU.
  - Taux d'erreur global.
- Consulter les métriques de performance :
  - Latence moyenne élève–GPU.
  - FPS moyens par session.
  - Taux de perte de paquets.
  - Utilisation CPU / GPU / mémoire.
- Accéder aux logs système :
  - Logs backend (API, base de données).
  - Logs des instances GPU.
  - Logs des sessions de vol.
- Consulter les alertes techniques :
  - Instances GPU hors ligne.
  - Sessions en erreur.
  - Problèmes de paiement.
  - Problèmes de sécurité.
- Gérer les versions des composants :
  - Version du frontend.
  - Version du backend.
  - Version des conteneurs de simulateur.
- Configurer les paramètres de sécurité :
  - Politique de mots de passe.
  - Durée des sessions.
  - Restrictions d'accès par IP (si nécessaire).

### 4.6 Données et conformité

- Accéder à la liste des données personnelles stockées par utilisateur.
- Exporter les données personnelles d'un utilisateur (format lisible).
- Supprimer les données personnelles d'un utilisateur (sur demande ou obligation légale).
- Anonymiser les données de vol pour les statistiques agrégées.
- Configurer les durées de conservation des données :
  - Logs de connexion.
  - Télémétrie des vols.
  - Débriefings et évaluations.
- Archiver ou purger les données selon les règles définies.
- Consulter les statistiques d'usage globales :
  - Nombre total d'élèves inscrits.
  - Nombre de vols effectués par période.
  - Modules les plus consultés.
  - Taux de réussite aux QCM par module.

---

## 5. Matrice récapitulative

| Fonctionnalité                              | Élève | Instructeur | IA instructeur | Administrateur |
|---------------------------------------------|-------|-------------|----------------|----------------|
| Consulter les modules de cours              | ✅    | ✅          | —              | ✅             |
| Passer des QCM                              | ✅    | —           | —              | ✅             |
| Réserver un créneau de vol                  | ✅    | —           | —              | ✅             |
| Payer une heure de vol                      | ✅    | —           | —              | ✅             |
| Lancer et piloter une session de vol        | ✅    | ✅          | —              | —              |
| Recevoir des alertes en temps réel          | ✅    | ✅          | ✅             | —              |
| Accéder au débriefing automatique           | ✅    | ✅          | ✅             | —              |
| Visualiser la télémétrie du vol             | ✅    | ✅          | ✅             | —              |
| Valider des étapes clés                     | —     | ✅          | —              | —              |
| Annoter et commenter les débriefings        | —     | ✅          | —              | —              |
| Générer des débriefings automatiques        | —     | —           | ✅             | —              |
| Détecter les situations dangereuses         | —     | —           | ✅             | —              |
| Gérer les comptes utilisateurs              | —     | —           | —              | ✅             |
| Gérer les contenus pédagogiques             | —     | —           | —              | ✅             |
| Gérer les créneaux et ressources GPU        | —     | —           | —              | ✅             |
| Gérer les paiements et rapports financiers  | —     | —           | —              | ✅             |
| Superviser la technique et les performances | —     | —           | —              | ✅             |
| Gérer les données et la conformité          | —     | —           | —              | ✅             |

---

## 6. Notes et évolutions possibles

- Certaines fonctionnalités peuvent être limitées ou désactivées dans le MVP (ex. : rejeu 3D, objectifs pédagogiques avancés).
- Des fonctionnalités supplémentaires pourront être ajoutées dans les versions suivantes :
  - Vols en groupe avec plusieurs élèves.
  - ATC vocal simulé.
  - Application mobile native.
  - Abonnements et offres entreprises.
  - Intégration avec des organismes de formation agréés.

---

*Document à jour au 23 septembre 2026.*
