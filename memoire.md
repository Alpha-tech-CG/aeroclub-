# Mémoire du projet — Académie de Pilotage Virtuelle

> Ce fichier dit où en est le projet, ce qui a été construit, ce qui est
> simulé, et quoi faire ensuite. À lire avant de reprendre le travail
> (humain ou IA). Mis à jour à chaque étape significative.

**Dernière mise à jour :** 28 septembre 2026
**Cahier des charges de référence :** [CONTEXTE_ARCHITECTURE.md](CONTEXTE_ARCHITECTURE.md) (architecture, feuille de route)
**Spécification fonctionnelle :** [FONCTIONNALITES_PAR_PROFIL.md](FONCTIONNALITES_PAR_PROFIL.md) (fonctionnalités élève / instructeur / IA / admin) — couverture détaillée au §5 ci-dessous

---

## 1. Où sont les choses

```
aeroclub/
├── CONTEXTE_ARCHITECTURE.md   ← cahier des charges original (ne pas modifier sans repasser par le client)
├── FONCTIONNALITES_PAR_PROFIL.md ← spécification fonctionnelle par profil
├── memoire.md                  ← ce fichier
├── .claude/launch.json         ← preview : npm run dev sur apps/web (port 3000, autoPort si occupé)
├── docs/decisions.md           ← journal des choix techniques et pourquoi
└── apps/web/                   ← LE PROJET : plateforme Next.js 16 (frontend + backend + base)
    ├── prisma/
    │   ├── schema.prisma       ← modèle de données (voir §3)
    │   ├── seed.ts             ← comptes, 5 modules + QCM
    │   └── seed-demo.ts        ← types de créneaux, fiches, créneaux 7 jours, instance GPU, élève avec historique
    └── src/
        ├── app/                ← pages : /, /connexion, /inscription, /notifications,
        │                         /eleve/*, /instructeur/*, /admin/* (+ route handlers d'export)
        ├── actions/            ← server actions : auth, quiz, booking, flight, instructor, admin, notification
        ├── components/         ← ui.tsx (primitives), client-ui.tsx, Instruments, TelemetryCharts,
        │                         FlightReplay, DebriefReport, LiveFlight, SkillPanel, SettingsForm…
        │   └── flight/          ← FlightSession (préparation → commandes → cockpit), input.ts, audio.ts
        └── lib/
            ├── flight-simulation.ts ← MOTEUR DE RÈGLES IA (réel) + détection de phase + tour de piste synthétique
            ├── flight-model.ts      ← modèle de vol C172 simplifié exécuté dans le navigateur (remplaçant démo)
            ├── debrief.ts           ← débriefing IA structuré (points forts, axes, compétences, recommandations)
            ├── theory-assistant.ts  ← questions de théorie : recherche dans les cours + Claude optionnel
            ├── ai-support.ts        ← élèves à surveiller, stats agrégées, objectifs suggérés
            ├── orchestrator.ts      ← allocation GPU (règles réelles, machines BOUCHONNÉES)
            ├── settings.ts          ← paramètres admin (table Setting, valeurs par défaut)
            ├── booking-rules.ts, course-rules.ts, progress.ts, finance.ts, usage-stats.ts
            ├── activity.ts          ← journal d'activité + notifications internes
            └── referentiel.ts, labels.ts, format.ts, telemetry.ts, markdown.ts, auth.ts, prisma.ts
```

---

## 2. Démarrer le projet

```bash
cd apps/web
npm install
npx prisma migrate dev   # applique les migrations (dont 20260924…_fonctionnalites_par_profil)
npm run db:seed          # (re)peuple la base — additif, sans effacer
npm run dev              # http://localhost:3000
```

Comptes de démonstration (mot de passe : `motdepasse123`) :

| Rôle | Email |
| --- | --- |
| Élève (nouveau) | eleve@academie-pilotage.cg |
| Élève avec historique (3 vols, QCM, validations) | eleve2@academie-pilotage.cg |
| Instructeur | instructeur@academie-pilotage.cg |
| Administrateur | admin@academie-pilotage.cg |

`npm run db:reset` efface tout (Prisma demande une confirmation explicite
quand c'est lancé par une IA : ne le faire qu'avec l'accord de l'utilisateur).

**Assistant théorie avec LLM :** ajouter `ANTHROPIC_API_KEY=…` dans
`apps/web/.env` (modèle `claude-opus-5`, SDK `@anthropic-ai/sdk`). Sans clé,
l'assistant renvoie les passages de cours pertinents (mode extractif).

---

## 3. Modèle de données (Prisma / SQLite en dev)

- **User** (+ statut ACTIF/INACTIF/SUSPENDU, téléphone, dernière connexion, anonymisation, instructeur référent)
- **Module** (+ objectif, fiche pédagogique, parcours PPL_LAPL/LIBRE, archivage) · **ModuleView** (stats de consultation)
- **Quiz** (+ archivage) · **Question** (+ image) · **Option** (+ explication, plusieurs bonnes réponses possibles) · **QuizAttempt** (réponses multiples)
- **ProgressionStep** (NON_COMMENCE / EN_COURS / LU / FAIT / VALIDE_INSTRUCTEUR)
- **SkillValidation** (étapes clés pratiques, historique des validations/invalidations)
- **StudentNote** (notes internes, signalements) · **Objective** (objectifs pédagogiques, suggérés par l'IA ou fixés)
- **SlotType** (avec/sans instructeur, durée, prix, exercices, priorité GPU) · **Slot** · **Booking** (exercice, plusieurs par créneau dans le temps) · **Payment** (plusieurs par réservation, méthode, remboursement) · **CreditEntry** (avoirs)
- **Availability** (disponibilités / demandes de fermeture des instructeurs, validées par l'admin)
- **Flight** (exercice, mode de commande, double commande, conditions, instance GPU, rapport IA JSON, revue instructeur) · **TelemetrySample** (+ vitesse verticale, mélange, positions des commandes, phase) · **AlertEvent** (+ phase, position, paramètres) · **DebriefNote** (+ catégorie, marqueur temporel)
- **GpuInstance** · **Notification** · **ActivityLog** · **Setting**

SQLite en dev ; **PostgreSQL en production** (changer `provider` et `DATABASE_URL`).

---

## 4. Ce qui est réel vs ce qui est simulé

| Fonctionnalité | État | Détail |
| --- | --- | --- |
| Comptes, rôles, statuts, sessions, journal de connexion (IP) | **Réel** | JWT (jose), bcrypt ; durée de session, longueur de mot de passe, IP admin configurables |
| Cours, fiches, QCM multi-réponses, correction détaillée, règles de tentatives, ordre du parcours | **Réel** | Éditeur admin complet (modules, fiches, questions) |
| Réservation (calendrier jour/semaine, filtres, règles de délai, max réservations, déplacement, annulation + remboursement/avoir) | **Réel** | |
| Paiement mobile money / carte | **Simulé** | `payBookingAction` : pas d'appel fournisseur ; numéro finissant par 0000 = refus. Aucune donnée de carte saisie |
| Emails | **Simulé** | Notifications internes réelles ; les « emails » sont tracés dans le journal (catégorie EMAIL) |
| Orchestrateur GPU (allumage, conteneurs, extinction, capacité) | **Bouchon** | Règles d'allocation réelles, état en base, aucune machine OVH pilotée |
| Métriques GPU / latence / FPS | **Simulées** | `simulatedMetrics()` — clairement étiquetées « simulé » dans l'admin |
| Vol : flux vidéo WebRTC | **Absent** | Remplacé par un modèle de vol C172 simplifié dans le navigateur (`flight-model.ts`), pilotable au clavier, joystick (Gamepad API, réel) ou inclinaison du téléphone (DeviceOrientation, réel) |
| Télémétrie FDR (2 Hz, envoyée toutes les 2 s, tolérante aux coupures) | **Réel** (source démo) | Si un vol n'a presque pas de télémétrie, un tour de piste synthétique est enregistré et signalé |
| Moteur de règles IA (décrochage, vitesse, inclinaison, assiette, pente d'approche, checklists, configuration, atterrissage dur) | **Réel** | Exécuté côté navigateur (alerte immédiate, bips, voix) ET côté serveur (alertes enregistrées, anti-répétition) |
| Débriefing IA structuré, fiche de progression auto, recommandations, comparaison aux vols précédents | **Réel, déterministe** | `lib/debrief.ts`, ancré sur les modules de l'académie |
| Questions de théorie à l'IA | **Réel** | Recherche dans les cours + Claude si `ANTHROPIC_API_KEY` |
| Double commande | **Partiel** | Instruments/alertes relayés (~2 s), modes observation/double commande, prise de commandes (stabilisation automatique chez l'élève), marqueurs, fin de vol par l'instructeur. **Pas d'audio ni de vidéo partagée** (attend WebRTC) |
| Rejeu | **Partiel** | Rejeu instruments + alertes + marqueurs synchronisés ; pas de vidéo |
| Export PDF (carnet, fiches) | **Via le navigateur** | Pages imprimables (« Imprimer / exporter en PDF ») + fiche .txt |

---

## 5. Couverture de FONCTIONNALITES_PAR_PROFIL.md

**Élève** — tout le §1 est couvert : cours (texte, images, vidéos, schémas), fiches
imprimables/téléchargeables, marquer lu/en cours, QCM + score + correction détaillée +
règles de reprise, progression par parcours ; calendrier jour/semaine filtrable, statuts,
réservation avec exercice, paiement (méthode + numéro), confirmation (écran + notification),
historiques réservations/paiements, annulation selon règles, déplacement ; « Mes vols »,
bouton Voler (fenêtre de créneau), préparation, configuration/calibration des commandes,
cockpit avec instruments, alertes visuelles/sonores/vocales, mode assisté, fin manuelle ou
automatique ; débriefing complet (résumé, conditions, points forts, erreurs, courbes,
rejeu, recommandations, fiche auto, historique, validations, carnet imprimable).

**Instructeur** — §2 couvert : élèves assignés + recherche, profil, progression, QCM, heures,
étapes clés, historique des vols, notes internes ; vols en cours, rejoindre, observation /
double commande, prise de commandes signalée à l'élève, marqueurs, quitter / terminer le vol ;
vols à valider (priorisés par l'IA), débriefing pré-rempli annotable par catégorie,
validation/invalidation d'étapes, objectifs court/moyen terme, signalement + notification
admin, historique ; disponibilités, planning, demandes d'ouverture/fermeture, notifications.
*Manque : audio instructeur ↔ élève et commentaires vocaux (WebRTC).*

**IA instructeur** — §3 couvert (voir tableau §4) : paramètres surveillés, niveaux
INFO/ATTENTION/DANGER, événements horodatés avec position et paramètres, débriefing
structuré, chronologie, points forts / erreurs / récurrences, explications ancrées dans
les modules, Q&R théorie, recommandations, fiches, pré-remplissage instructeur, élèves à
surveiller, statistiques agrégées, objectifs suggérés (à valider).
*Le train et la pompe n'existent pas sur un C172 à train fixe : les checklists surveillées
sont mélange et volets.*

**Administrateur** — §4 couvert : comptes (recherche/filtres, création, modification,
statut, suppression confirmée et journalisée, réinitialisation de mot de passe, journal) ;
contenus (modules, fiches, QCM, archivage, parcours, conditions de réussite) ; créneaux
(types, prix, règles, disponibilités, ouverture/fermeture, supervision et règles GPU) ;
paiements (méthodes, devises, historique filtrable, détail, remboursement/avoir motivé,
rapports + export CSV) ; supervision technique (tableau de bord, métriques simulées,
journaux, alertes, versions, sécurité) ; données (inventaire, export JSON, effacement,
vols anonymisés CSV, conservation + purge, statistiques d'usage).
*« Permissions spécifiques » par compte : non implémenté (3 rôles suffisent au MVP).*

---

## 6. Vérifications effectuées (28/09/2026)

- `tsc`, `eslint`, `next build` : propres (48 routes).
- Test HTTP de toutes les pages pour chaque rôle : 200 ; accès interdits → redirection.
- Parcours navigateur : réservation → refus de paiement → paiement → Voler → préparation →
  configuration → vol au clavier → alertes temps réel (inclinaison, incidence) →
  télémétrie et alertes enregistrées côté serveur → instructeur rejoint, double commande,
  prise de commandes, marqueur → bannière et message vus par l'élève → fin du vol →
  débriefing IA (courbes, rejeu, marqueur). Assistant théorie (mode extractif) vérifié.
- Corrigés pendant le test : simulation ralentie à faible fréquence d'image (sous-pas),
  durée de vol faussée par une session abandonnée, écart d'hydratation des instruments SVG,
  recherche de l'assistant sans radicalisation.

---

## 7. Prochaines étapes recommandées

1. **Preuve technique GPU (Phase 1)** : instance OVH L4-90, FlightGear + JSBSim +
   Selkies-GStreamer en conteneur, latence mesurée depuis Brazzaville. Remplacer ensuite
   le bouchon `lib/orchestrator.ts` (API OVH + Docker) et le modèle de vol navigateur par le
   flux WebRTC ; la télémétrie viendra du property tree FlightGear vers `pushTelemetryAction`
   (le moteur de règles et le débriefing restent inchangés).
2. **Audio / vidéo instructeur** (WebRTC) pour la double commande complète.
3. **Paiement mobile money réel** (MTN MoMo ou Airtel Money) avec confirmation par webhook.
4. **Emails réels** (brancher `notify(..., { email: true })` sur un service d'envoi).
5. **Débriefing rédigé par LLM** (optionnel) à partir de `AiReport`, en gardant le moteur de règles déterministe.
6. **PostgreSQL + déploiement VPS**, vraie valeur de `AUTH_SECRET`, désactiver
   « Voler hors créneau » (paramètre admin, activé pour la démo).
7. Tâche planifiée (cron) pour `sweepIdleInstances()` et la purge des données (aujourd'hui
   déclenchées à l'ouverture des pages admin / manuellement).

## Suivi et petites dettes techniques

- `npm audit` : vulnérabilités « high » dans des dépendances transitives de l'outillage.
- Prisma : avertissement `package.json#prisma` (seed) — migrer vers `prisma.config.ts` avec Prisma 7.
- Instructeurs : accès à tous les élèves en lecture (filtre « mes élèves » par défaut) — à restreindre si besoin.

---

## 8. Questions ouvertes héritées du cahier des charges

- Région d'hébergement OVH la plus proche en latence depuis Brazzaville ?
- Nombre de sessions FlightGear fluides par GPU L4 ?
- Fournisseur mobile money à intégrer en premier ?
- LLM retenu et coût par débriefing ? (Claude branché pour les questions de théorie, à confirmer)
- Laminar Research autorise-t-il le streaming à distance de X-Plane Pro ?
