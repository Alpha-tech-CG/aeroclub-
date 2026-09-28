# Journal des décisions techniques

> Ajouter une entrée à chaque choix structurant. Le détail des décisions du
> MVP initial est dans [../memoire.md](../memoire.md) §5 ; ce fichier prend
> le relais pour les décisions futures, pour ne pas faire grossir
> `memoire.md` indéfiniment.

## 2026-09-23 — Démarrage du projet

Voir memoire.md §5 pour le détail : Next.js 16 full-stack, Prisma 6.19.3 +
SQLite (Postgres visé en prod), auth maison (jose + bcryptjs), Markdown
maison minimal, vol simulé (télémétrie synthétique + vrai moteur de règles,
pas de vidéo WebRTC réelle).

## 2026-09-24 → 28 — Fonctionnalités par profil

- **Modèle de vol dans le navigateur** (`lib/flight-model.ts`) en attendant le streaming
  GPU : rend le vol réellement pilotable (clavier, Gamepad API, DeviceOrientation) et
  produit une télémétrie qui traverse le vrai pipeline (envoi par lots, moteur de règles
  serveur, débriefing). Il sera supprimé quand le flux WebRTC FlightGear sera branché.
- **Moteur de règles partagé client/serveur** : alerte immédiate dans le cockpit, alertes
  faisant foi enregistrées côté serveur, avec anti-répétition (`AlertTracker`).
- **Débriefing IA déterministe et structuré** (`lib/debrief.ts`, JSON dans `Flight.aiReport`)
  plutôt qu'un LLM : reproductible, gratuit, ancré sur les modules. Le LLM (Claude, SDK
  officiel, `claude-opus-5`) sert aux questions de théorie, avec repli extractif sans clé.
- **Paramètres admin en base** (`Setting`, une ligne JSON par section, valeurs par défaut
  dans le code) et un formulaire générique `SettingsForm`.
- **Temps réel par interrogation** (toutes les 1,5–2 s) plutôt que WebSocket pour la double
  commande : suffisant pour la démo, sans infrastructure supplémentaire.
- **Journal d'activité unique** (`ActivityLog`) pour connexions, actions sensibles, GPU,
  sécurité et emails simulés ; il alimente la supervision technique.

## 2026-09-28 — Streaming réel, paiement réel, déploiement

- **Selkies-GStreamer (image nvidia-egl-desktop) + FlightGear**, un conteneur par élève,
  piloté par l'API Docker en TLS mutuel. Choix de l'image EGL : pas de serveur X sur l'hôte.
- **Pont de session en Python (aiohttp)** dans le conteneur : lit le property tree via le
  protocole générique UDP (5 Hz), écrit les commandes via telnet, et sert de proxy
  authentifié devant Selkies (jeton dans le chemin `/t/<jeton>/` : les cookies tiers sont
  bloqués dans une iframe). Le moteur de règles reste sur la plateforme.
- **OVH : shelve/unshelve** plutôt que stop/start (une instance arrêtée reste facturée).
- **Priorités GPU par places réservées** (pas de préemption d'une session en cours) +
  plafond d'instances allumées + file d'attente.
- **Audio instructeur ↔ élève en WebRTC pair-à-pair** avec signalisation par la base et
  TURN coturn (identifiants éphémères HMAC), sans serveur de signalisation dédié.
- **Paiement** : MTN MoMo et Airtel Money, validation seulement après vérification du
  statut auprès de l'opérateur (le contenu des webhooks n'est jamais cru sur parole) ;
  finalisation idempotente (mise à jour conditionnelle).
- **PostgreSQL en production** via un schéma généré (`prisma/postgres`) à partir du
  schéma SQLite de développement, pour garder un seul schéma source.
- **Tâches planifiées par un simple appel HTTP** (`/api/cron`, conteneur curl) plutôt qu'un
  ordonnanceur intégré : sans état, idempotent, facile à surveiller.
