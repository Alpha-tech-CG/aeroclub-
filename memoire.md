# Mémoire du projet — Académie de Pilotage Virtuelle

> Ce fichier dit où en est le projet, ce qui a été construit, ce qui est
> simulé, et quoi faire ensuite. À lire avant de reprendre le travail
> (humain ou IA). Mis à jour à chaque étape significative.

**Dernière mise à jour :** 23 septembre 2026
**Cahier des charges de référence :** [CONTEXTE_ARCHITECTURE.md](CONTEXTE_ARCHITECTURE.md) (racine du dossier)

---

## 1. Où sont les choses

```
aeroclub/
├── CONTEXTE_ARCHITECTURE.md   ← cahier des charges original (ne pas modifier sans repasser par le client)
├── memoire.md                  ← ce fichier
├── .claude/launch.json         ← config pour prévisualiser le site (npm run dev sur apps/web)
├── docs/
│   └── decisions.md            ← journal des choix techniques et pourquoi
└── apps/
    └── web/                    ← LE PROJET : plateforme Next.js (frontend + backend + base de données)
        ├── prisma/
        │   ├── schema.prisma   ← modèle de données complet (voir §3)
        │   └── seed.ts         ← données de démo (comptes, 5 modules + QCM, créneaux)
        ├── src/
        │   ├── app/            ← pages (App Router Next.js), par rôle : /, /connexion, /inscription,
        │   │                     /eleve/*, /instructeur/*, /admin/*
        │   ├── actions/        ← server actions (auth, quiz, réservation, vol, progression, admin)
        │   ├── components/     ← NavBar, AuthForm, FlightCockpit
        │   └── lib/             ← prisma.ts, auth.ts (sessions JWT), flight-simulation.ts (IA instructeur), markdown.ts
        └── dev.db               ← base SQLite locale (générée, pas dans git)
```

**Un seul projet pour l'instant : `apps/web`.** C'est une application Next.js
complète (frontend élève/instructeur/admin + API interne via server actions
+ base de données) qui couvre la **Phase 2 de la feuille de route**
(« Plateforme de base »). Les phases 1, 3 et 4 (streaming GPU réel, IA
instructeur en temps réel branchée sur un vrai LLM, paiement mobile money
réel) ne sont **pas** dans ce dépôt — voir §4 « Ce qui est simulé ».

---

## 2. Démarrer le projet

```bash
cd apps/web
npm install          # si besoin
npx prisma generate  # régénère le client Prisma après un changement de schéma
npm run db:seed       # (re)peuple la base avec les comptes et modules de démo
npm run dev            # démarre le site sur http://localhost:3000
```

Ou, depuis Claude Code / l'outil de preview intégré : le serveur `aeroclub-web`
est déjà déclaré dans `.claude/launch.json` (port 3000).

**Comptes de démonstration** (mot de passe pour tous : `motdepasse123`) :

| Rôle | Email |
| --- | --- |
| Élève | eleve@academie-pilotage.cg |
| Instructeur | instructeur@academie-pilotage.cg |
| Administrateur | admin@academie-pilotage.cg |

**Réinitialiser complètement la base :** `npm run db:reset` (⚠️ efface tout,
relance les migrations et le seed).

---

## 3. Modèle de données (Prisma / SQLite en dev)

Voir [apps/web/prisma/schema.prisma](apps/web/prisma/schema.prisma) pour le détail. Grandes entités :

- **User** (rôle ELEVE / INSTRUCTEUR / ADMIN)
- **Module** + **Quiz** + **Question** + **Option** + **QuizAttempt** (théorie et QCM)
- **Slot** (créneau) → **Booking** (réservation) → **Payment** (paiement)
- **Flight** (vol) → **TelemetrySample** (FDR) + **AlertEvent** (alertes IA) + **DebriefNote** (IA ou instructeur)
- **ProgressionStep** (fiche de progression, clé = slug du module, validée par un instructeur humain)

En développement : SQLite (`dev.db`, fichier local, pas versionné). **En
production, il faudra passer à PostgreSQL** sur le VPS (voir
CONTEXTE_ARCHITECTURE.md §4.1) — changer `provider` dans `schema.prisma` et
`DATABASE_URL`, puis rejouer les migrations.

---

## 4. Ce qui est réel vs ce qui est simulé

| Fonctionnalité | État | Détail |
| --- | --- | --- |
| Comptes, rôles, sessions | **Réel** | JWT signé (jose) dans un cookie httpOnly, mots de passe hachés (bcrypt) |
| Cours (5 modules théorie MVP) + QCM | **Réel** | Contenu texte, QCM avec seuil de réussite, tentatives enregistrées |
| Fiche de progression | **Réel** | Mise à jour automatique au QCM réussi, validation manuelle par un instructeur |
| Réservation de créneaux | **Réel** | Création/annulation, transaction pour éviter le double-booking |
| Paiement mobile money | **Simulé** | `payBookingAction` marque le paiement REUSSI immédiatement. Pas d'appel à un vrai fournisseur (MTN MoMo / Airtel Money) — voir §6 |
| Session de vol (cockpit, vidéo) | **Simulé** | `FlightCockpit.tsx` affiche un minuteur, pas de flux WebRTC réel. Aucune instance GPU / FlightGear connectée depuis ce dépôt |
| Télémétrie de vol (FDR) | **Synthétique mais réaliste** | `generateSyntheticFlight()` génère un tour de piste plausible (positions, vitesse, altitude, assiette…) pour que le reste du pipeline soit démontrable |
| Moteur de règles IA instructeur | **Réel** | `evaluateRules()` dans `lib/flight-simulation.ts` : vraie logique de détection (décrochage, survitesse, inclinaison excessive, incidence élevée) appliquée à chaque échantillon. Ce code tournerait tel quel en production, branché sur la vraie télémétrie FlightGear |
| Débriefing texte | **Gabarit déterministe** | `generateDebriefText()` construit un texte à partir des alertes réelles, sans appel LLM. Signature prête pour brancher une vraie API LLM plus tard (voir §6) |
| Orchestrateur GPU (allumage instance, conteneurs Docker) | **Absent** | Non commencé — nécessite un compte OVH Public Cloud et des tests de charge réels (Phase 1 de la feuille de route) |

---

## 5. Décisions techniques prises (et pourquoi)

- **Next.js 16 (App Router) + TypeScript + Tailwind v4**, un seul projet
  full-stack plutôt qu'un frontend/backend séparés : plus simple à faire
  tourner et déployer pour du solo/petite équipe, tout en gardant le code
  organisé (`actions/`, `lib/`) pour extraire un vrai backend plus tard si
  besoin (ex. quand l'orchestrateur GPU deviendra un service à part).
- **Prisma 6.19.3 (pas 7/8)** : au moment de la création du projet, Prisma 7
  imposait déjà un changement de config majeur (URL de connexion sortie du
  schéma, adaptateurs obligatoires) encore en RC/rodage. La 6.19.3 est la
  dernière version stable avec la config `schema.prisma` classique —
  plus sûr pour un MVP. À réévaluer une fois Prisma 7 stabilisé.
- **SQLite en dev, Postgres visé en prod** : évite d'installer un serveur
  Postgres localement pour itérer vite ; le changement de `provider` dans
  `schema.prisma` est la seule chose à faire pour migrer.
- **Auth maison (jose + bcryptjs)** plutôt qu'une lib type NextAuth/Auth.js :
  peu de rôles (3), pas de OAuth nécessaire au MVP, et ça évite une
  dépendance supplémentaire à suivre. À reconsidérer si on ajoute une
  connexion Google/Facebook plus tard.
- **Markdown maison minimal** (`lib/markdown.ts`) au lieu d'une lib comme
  `react-markdown` : le contenu des modules ne nécessite que titres, listes
  et gras ; la fonction échappe tout le HTML avant transformation, donc pas
  de risque d'injection même avec une dépendance en moins.
- **Le vol est un chrono, pas une vidéo** : implémenter le vrai pipeline
  WebRTC + FlightGear + GPU dépasse ce qu'un dépôt de code peut démontrer
  sans infrastructure OVH réelle. La télémétrie synthétique + le vrai
  moteur de règles permettent de valider tout le reste du parcours
  (stockage FDR, alertes, débriefing, progression) sans attendre la Phase 1.

---

## 6. Prochaines étapes recommandées (dans l'ordre de la feuille de route)

1. **Éditeur de QCM admin.** Aujourd'hui les questions/réponses ne se créent
   que via `prisma/seed.ts`. Ajouter un formulaire admin pour créer des
   questions/options serait la suite naturelle de `/admin/cours`.
2. **Paiement mobile money réel.** Remplacer `payBookingAction` par un vrai
   appel à un fournisseur (MTN MoMo ou Airtel Money — à choisir, voir
   question ouverte du cahier des charges §12), avec confirmation par
   webhook plutôt qu'immédiate.
3. **Débriefing par LLM réel.** Brancher `generateDebriefText()` sur une
   vraie API LLM, avec les contenus validés de l'académie en contexte
   (RAG sur les modules de cours), en gardant le moteur de règles
   déterministe pour la détection temps réel (ne jamais faire décider le
   LLM en temps réel — voir CONTEXTE_ARCHITECTURE.md §6).
4. **Preuve technique GPU (Phase 1 de la feuille de route).** Complètement
   séparée de ce dépôt : provisionner une instance OVH L4-90, y déployer
   FlightGear + JSBSim + Selkies-GStreamer en conteneur Docker, mesurer la
   latence réelle depuis Brazzaville. Une fois validé, un service
   `orchestrateur` (Node/TS, appelant l'API OVH + Docker) remplacera le
   `startFlightAction` actuel pour allumer une vraie session au lieu de
   créer juste une ligne en base.
5. **Postgres + déploiement VPS.** Passer `schema.prisma` sur `postgresql`,
   configurer `DATABASE_URL` de prod, et déployer `apps/web` sur le VPS OVH
   prévu pour la plateforme (CONTEXTE_ARCHITECTURE.md §4.2).

## Suivi et petites dettes techniques

- `npm audit` signale des vulnérabilités « high » dans des dépendances
  transitives de la chaîne d'outils (pas de code applicatif touché) — à
  revérifier avant la mise en production.
- Prisma affiche un avertissement de dépréciation sur `package.json#prisma`
  (config seed) : sans gravité en v6, mais à migrer vers `prisma.config.ts`
  lors du passage à Prisma 7.
- `AUTH_SECRET` dans `apps/web/.env` est une valeur de développement — en
  générer une vraie (`openssl rand -base64 32`) avant tout déploiement.

---

## 7. Questions ouvertes héritées du cahier des charges

Toujours sans réponse (voir CONTEXTE_ARCHITECTURE.md §12) — à trancher avant
les phases correspondantes, pas bloquant pour la suite du développement :

- Région d'hébergement OVH la plus proche en latence depuis Brazzaville ?
- Nombre de sessions FlightGear fluides par GPU L4 ?
- Fournisseur mobile money à intégrer en premier ?
- LLM retenu et coût par débriefing ?
- Laminar Research autorise-t-il le streaming à distance de X-Plane Pro ?
