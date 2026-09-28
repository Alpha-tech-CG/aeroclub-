# Déploiement — plateforme + simulateurs streamés

Architecture (CONTEXTE_ARCHITECTURE.md §4) : **un VPS** porte la plateforme, **des
instances GPU OVH L4-90** portent les simulateurs, allumées seulement quand des vols
sont réservés.

```
Navigateur élève ──HTTPS──> VPS (Caddy → plateforme Next.js → PostgreSQL, coturn, cron)
      │                          │  API Docker (TLS mutuel) + API OVH (shelve/unshelve)
      └──WebRTC (Selkies)──> Machine GPU (Caddy :8100… → pont de session → Selkies + FlightGear)
                                 └── pont ──télémétrie HTTPS──> plateforme (/api/sim/…)
```

## 1. VPS plateforme

Prérequis : VPS Ubuntu avec Docker, un nom de domaine (ex. `academie-pilotage.cg`)
pointant vers son IP, ports 80, 443, 3478 (UDP/TCP) et 49160–49400/UDP ouverts.

```bash
cd infra/plateforme
cp .env.example .env          # renseigner chaque variable (secrets : openssl rand -hex 32)
mkdir -p certs-docker         # recevra les certificats clients des machines GPU (étape 2)
docker compose up -d --build
# Contenus (modules, QCM, types de créneaux) sans comptes de démonstration :
docker compose exec -e SEED_DEMO=0 plateforme npx tsx prisma/seed.ts
# Premier administrateur :
docker compose exec -e ADMIN_PASSWORD='…12 caractères min…' plateforme npm run admin:creer -- admin@academie-pilotage.cg "Prénom Nom"
```

Puis dans l'admin : **Créneaux** → désactiver « Mode démo : autoriser Voler en dehors
de la fenêtre du créneau », **Technique** → vérifier SMTP et tâches planifiées.

La base PostgreSQL est créée par `prisma/postgres/migrations/0_init` au premier
démarrage. Après une modification de `prisma/schema.prisma` : `npm run db:postgres:sync`,
puis générer une migration incrémentale contre la base de production (voir
`scripts/postgres-schema.mjs`).

## 2. Machines GPU (OVH Public Cloud L4-90)

1. Créer l'instance L4-90 (image Ubuntu avec pilote NVIDIA), dans la région retenue
   après mesure de latence depuis Brazzaville (question ouverte §12).
2. DNS : `gpu-l4-01.sim.academie-pilotage.cg` → IP de l'instance.
3. Sur l'instance :
   ```bash
   git clone … && cd aeroclub
   docker build -t ghcr.io/academie-pilotage/simulateur:latest infra/simulateur   # ou docker pull si publiée
   sudo NOM=gpu-l4-01 DOMAINE_SIM=sim.academie-pilotage.cg IP_PLATEFORME=<IP du VPS> infra/gpu-host/installer.sh
   ```
   Le script installe Docker + NVIDIA Container Toolkit, ouvre l'API Docker en TLS
   mutuel au seul VPS, configure Caddy (HTTPS) sur les ports de session et précharge
   le relief FlightGear autour de FCBB.
4. Copier `infra/gpu-host/certs-client/{ca,cert,key}.pem` dans `infra/plateforme/certs-docker/` sur le VPS.
5. Admin → **Instances GPU** → déclarer `gpu-l4-01` (adresse `gpu-l4-01.sim.academie-pilotage.cg`,
   identifiant OVH de l'instance en mode `ovh`).
6. Mode `ovh` : mettre l'instance en réserve (**shelve**) depuis l'admin ; la plateforme la
   réveillera à la demande. ⚠️ Une instance simplement « arrêtée » reste facturée chez OVH.

## 3. Paiement mobile money

- **MTN MoMo** (momodeveloper.mtn.com) : souscrire au produit *Collections*, créer
  l'API user / API key, déclarer l'URL de rappel `https://<domaine>/api/paiements/mtn/callback`.
  Tester d'abord avec `MTN_MOMO_TARGET_ENV=sandbox` (devise EUR imposée par le bac à sable).
- **Airtel Money** (developers.airtel.africa) : application *Collection*, pays CG,
  URL de rappel `https://<domaine>/api/paiements/airtel/callback`.
- `PAIEMENT_MODE=reel`. Les remboursements sont enregistrés dans la plateforme ; le virement
  retour se fait depuis le portail marchand de l'opérateur (API de décaissement non intégrée).

## 4. Validation à faire lors de la Phase 1 (preuve technique)

Tout le code est en place, mais ces points ne peuvent être vérifiés que sur une vraie machine GPU :

| À vérifier | Où agir si besoin |
| --- | --- |
| Latence élève–GPU < 100 ms, ≥ 30 i/s depuis Brazzaville (3G/4G, fibre) | Région OVH ; `SELKIES_VIDEO_BITRATE`, résolution dans `lib/orchestrator.ts` |
| Nombre de sessions fluides par L4 (objectif 2 à 4) | Admin → règles GPU « sessions max par instance » |
| Démarrage de FlightGear dans le bureau Selkies (`vglrun`, plein écran, sans menu) | `infra/simulateur/lancer-flightgear.sh` |
| Chemins relatifs du client web Selkies derrière le préfixe `/t/<jeton>/` | `infra/simulateur/pont/pont.py` (proxy) |
| Partage du flux avec l'instructeur (deux clients sur la même session Selkies) | Option de partage Selkies ; sinon vue instruments seule |
| Double commande : conflit entre le joystick de l'élève (via Selkies) et les commandes de l'instructeur | `stabilizer_loop` / `controls_ws` du pont |
| Signe des propriétés FlightGear (profondeur), hauteur sol et vitesse verticale | `FIELDS` / `to_sample` du pont, `apv-telemetrie.xml` |
| Temps de réveil d'une instance OVH (unshelve) et allumage anticipé | Admin → « allumage anticipé » |

## 5. Mode démo (sans infrastructure)

`SIMULATEUR_MODE=demo` et `PAIEMENT_MODE=demo` (valeurs par défaut) : tout le parcours
fonctionne sans GPU ni opérateur, le vol se pilote dans le navigateur (modèle de vol
simplifié) et les paiements sont simulés. C'est le mode utilisé en développement.
