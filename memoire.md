# Mémoire du projet — Académie de Pilotage Virtuelle

> Ce fichier dit où en est le projet, ce qui a été construit, ce qui est
> simulé, et quoi faire ensuite. À lire avant de reprendre le travail
> (humain ou IA). Mis à jour à chaque étape significative.

**Dernière mise à jour :** 28 septembre 2026 (streaming, paiement réel, déploiement)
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
├── docs/deploiement.md         ← mise en production (VPS, machines GPU, paiement) + points à valider en Phase 1
├── infra/
│   ├── plateforme/             ← docker-compose du VPS : plateforme, PostgreSQL, Caddy, coturn (TURN), cron ; .env.example
│   ├── simulateur/             ← image de session : Selkies-GStreamer + FlightGear (c172p) + pont Python
│   │   └── pont/pont.py        ← télémétrie FlightGear → plateforme, commandes → FlightGear, proxy du flux par jeton
│   └── gpu-host/               ← installer.sh (Docker, NVIDIA, API Docker TLS, Caddy des ports de session), relief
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
            ├── orchestrator.ts      ← allocation GPU + cycle de vie des sessions (modes demo / docker / ovh)
            ├── sim/                 ← docker.ts (API Docker TLS), ovh.ts (API OVH signée), bridge-auth.ts
            ├── telemetry-ingest.ts  ← ingestion FDR + moteur de règles serveur (navigateur ou pont FlightGear)
            ├── payments/            ← providers.ts (MTN MoMo, Airtel Money), settle.ts (validation idempotente)
            ├── cron.ts              ← rappels, allumage anticipé, veille GPU, paiements en attente, sessions abandonnées
            ├── webrtc.ts, email.ts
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

**Tâches planifiées en dev :** `npm run cron` (appelle `/api/cron` chaque minute avec
`CRON_SECRET` du `.env`). **Modes :** `SIMULATEUR_MODE` (demo | docker | ovh) et
`PAIEMENT_MODE` (demo | reel) — démo par défaut ; toutes les variables de production sont
documentées dans `infra/plateforme/.env.example`.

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
- **GpuInstance** (+ identifiant OVH, adresse, métriques réelles) · **RtcSignal** (signalisation audio WebRTC) · **Notification** · **ActivityLog** · **Setting**
- Vol en streaming : `Flight.streamUrl / controlUrl / simPort / bridgeTokenHash / simReadyAt / lastTelemetryAt` ; créneau : `Slot.weather / runway` ; rappels : `Booking.reminder24hAt / reminder1hAt`

SQLite en dev ; **PostgreSQL en production** (changer `provider` et `DATABASE_URL`).

---

## 4. Ce qui est réel vs ce qui est simulé

| Fonctionnalité | État | Détail |
| --- | --- | --- |
| Comptes, rôles, sessions, journal, sécurité | **Réel** | |
| Cours, fiches, QCM, parcours (QCM prérequis avant chaque exercice), conditions en heures par exercice | **Réel** | Prérequis : `EXERCISE_PREREQUIS` (lib/referentiel.ts), désactivable par l'admin |
| Réservation, règles, déplacement, annulation/remboursement, météo par créneau | **Réel** | Météo transmise à FlightGear (METAR) |
| Paiement MTN MoMo / Airtel Money | **Réel, non testé en conditions réelles** | `PAIEMENT_MODE=reel` : requestToPay / collections, webhook + suivi, validation idempotente. Démo par défaut. Carte bancaire : aucun prestataire intégré |
| Emails | **Réel si SMTP_URL** | Sinon tracés dans le journal |
| Rappels de vol J-1 / H-1, allumage anticipé, veille GPU, sessions abandonnées | **Réel** | `/api/cron` chaque minute |
| Orchestrateur GPU | **Réel, non testé sur machine GPU** | Modes docker (API Docker TLS) et ovh (unshelve/shelve) ; priorités, plafond d'instances, file d'attente. Mode démo par défaut |
| Conteneur simulateur (FlightGear + Selkies) | **Écrit, non construit ni testé sur GPU** | `infra/simulateur` ; points à valider listés dans docs/deploiement.md §4 |
| Pont de session (télémétrie, commandes, proxy par jeton) | **Réel, testé** | Testé contre la plateforme avec un FlightGear et un Selkies simulés : 185 échantillons ingérés, alertes, signal « prêt », commandes telnet, prise de commandes instructeur, jetons refusés |
| Cockpit en streaming | **Réel, non testé avec un vrai flux** | iframe Selkies + alertes plateforme + inclinaison/commandes à l'écran par WebSocket |
| Vol en mode démo | **Remplaçant** | Modèle de vol C172 simplifié dans le navigateur |
| Moteur de règles IA, débriefing structuré, Q&R théorie | **Réel** | |
| Double commande | **Réel (streaming), stabilisation (démo)** | L'instructeur pilote au clavier/joystick via le pont ; conflit possible avec le joystick de l'élève à valider |
| Audio instructeur ↔ élève | **Réel, non testé à deux navigateurs** | WebRTC pair-à-pair + TURN coturn (identifiants éphémères) |
| Métriques GPU | **Réelles en docker/ovh** (nvidia-smi, i/s FlightGear) | Simulées en démo ; latence/pertes : statistiques Selkies |
| Rejeu | **Partiel** | Instruments + alertes + marqueurs ; pas de vidéo |

---

## 5. Couverture de FONCTIONNALITES_PAR_PROFIL.md et du cahier des charges

Les 7 écarts relevés le 28/09 sont comblés : QCM requis avant la pratique (§7 du cahier),
rappels de vol, heures minimum par exercice, priorités et allumage anticipé GPU, devises
vérifiées, archivage obligatoire avant purge + rapport financier par jour/semaine/mois
exportable, conditions météo par créneau.

Restent volontairement hors code : permissions spécifiques par compte (3 rôles au MVP),
paiement par carte (prestataire à choisir), API de décaissement pour rembourser
automatiquement sur mobile money, rejeu 3D / vidéo, ATC vocal (hors MVP).

---

## 6. Vérifications effectuées (28/09/2026)

- `tsc`, `eslint`, `next build` propres ; test HTTP de toutes les pages par rôle.
- Navigateur (mode démo) : réservation, QCM bloquant, file d'attente → préparation →
  commandes → cockpit → débriefing ; double commande ; assistant théorie.
- Pont Python réel contre la plateforme (FlightGear et Selkies simulés) : voir tableau §4.
- `/api/cron` : clé obligatoire, rappel H-1 envoyé une seule fois.
- **Non vérifiable ici** : construction de l'image simulateur, FlightGear sous Selkies, API
  OVH/Docker réelles, opérateurs mobile money, audio à deux navigateurs — voir docs/deploiement.md §4.

---

## 7. Prochaines étapes

1. **Phase 1 (preuve technique)** : instance OVH L4-90, `infra/gpu-host/installer.sh`,
   construire l'image `infra/simulateur`, passer `SIMULATEUR_MODE=docker`, dérouler la liste
   de validation de docs/deploiement.md §4 (latence depuis Brazzaville, sessions par GPU…).
2. **Mise en ligne du VPS** : `infra/plateforme` (docker-compose), comptes marchands MTN MoMo
   et Airtel Money (sandbox puis production), SMTP.
3. Pilote avec 10 à 20 élèves (Phase 5).

## Suivi et petites dettes techniques

- Recherches textuelles sensibles à la casse sous PostgreSQL (`contains`) : ajouter `mode: "insensitive"` au passage en production.
- `npm audit` : vulnérabilités dans des dépendances transitives de l'outillage.
- Prisma : migrer la config seed vers `prisma.config.ts` avec Prisma 7.

---

## 8. Questions ouvertes héritées du cahier des charges

- Région d'hébergement OVH la plus proche en latence depuis Brazzaville ?
- Nombre de sessions FlightGear fluides par GPU L4 ?
- Fournisseur mobile money à intégrer en premier ?
- LLM retenu et coût par débriefing ? (Claude branché pour les questions de théorie, à confirmer)
- Laminar Research autorise-t-il le streaming à distance de X-Plane Pro ?
