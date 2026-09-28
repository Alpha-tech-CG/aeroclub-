import { PrismaClient } from "@prisma/client";
import bcrypt from "bcryptjs";
import { MODULE_EXTRAS, seedDemo, seedSlotTypes } from "./seed-demo";

const prisma = new PrismaClient();

const MODULES: Array<{
  slug: string;
  title: string;
  summary: string;
  content: string;
  order: number;
  questions: Array<{
    text: string;
    explanation: string;
    options: Array<{ text: string; isCorrect: boolean }>;
  }>;
}> = [
  {
    slug: "principes-du-vol",
    title: "Principes du vol",
    summary: "Les quatre forces, la portance, et pourquoi un avion vole.",
    order: 1,
    content: `## Les quatre forces

Un avion en vol est soumis à quatre forces : la **portance**, le **poids**, la **traction** et la **traînée**.

- La portance est générée par l'écoulement de l'air autour du profil de l'aile.
- Elle augmente avec la vitesse et l'angle d'incidence, jusqu'au décrochage.
- En vol stabilisé, portance = poids et traction = traînée.

## Le décrochage

Le décrochage survient quand l'angle d'incidence dépasse l'angle critique, quelle que soit la vitesse. La vitesse de décrochage augmente avec le facteur de charge (virage incliné) et diminue avec la sortie des volets.`,
    questions: [
      {
        text: "Qu'est-ce qui provoque le décrochage d'une aile ?",
        explanation:
          "Le décrochage est dû au dépassement de l'angle d'incidence critique, pas directement à une vitesse trop faible.",
        options: [
          { text: "Un angle d'incidence trop élevé", isCorrect: true },
          { text: "Une vitesse insuffisante, dans tous les cas", isCorrect: false },
          { text: "Un régime moteur trop faible", isCorrect: false },
          { text: "Une altitude trop élevée", isCorrect: false },
        ],
      },
      {
        text: "En vol stabilisé en palier, que peut-on dire des forces en présence ?",
        explanation: "En palier stabilisé, la portance équilibre le poids et la traction équilibre la traînée.",
        options: [
          { text: "La portance équilibre le poids", isCorrect: true },
          { text: "La traction est toujours supérieure à la traînée", isCorrect: false },
          { text: "Le poids équilibre la traînée", isCorrect: false },
          { text: "Aucune de ces réponses", isCorrect: false },
        ],
      },
      {
        text: "Sortir les volets a pour effet, en général, de :",
        explanation: "Les volets augmentent la portance et diminuent la vitesse de décrochage, au prix d'une traînée accrue.",
        options: [
          { text: "Diminuer la vitesse de décrochage", isCorrect: true },
          { text: "Augmenter la vitesse de décrochage", isCorrect: false },
          { text: "N'avoir aucun effet sur la portance", isCorrect: false },
          { text: "Supprimer la traînée", isCorrect: false },
        ],
      },
    ],
  },
  {
    slug: "instruments-de-base",
    title: "Les instruments de base",
    summary: "Anémomètre, altimètre, horizon artificiel, conservateur de cap.",
    order: 2,
    content: `## Les instruments essentiels

- **Anémomètre (ASI)** : vitesse indiquée (IAS), en nœuds.
- **Altimètre** : altitude, calée sur le QNH.
- **Horizon artificiel** : assiette (tangage et roulis).
- **Conservateur de cap** : cap magnétique stabilisé par gyroscope.
- **Variomètre** : vitesse verticale, en pieds/minute.
- **Indicateur de virage et de dérapage** : qualité de la coordination du virage.

## Le scan visuel

Un bon pilote balaie régulièrement ses instruments plutôt que de fixer un seul paramètre — c'est la base de la conduite du vol aux instruments comme en vol à vue.`,
    questions: [
      {
        text: "Sur quoi se cale l'altimètre pour indiquer l'altitude par rapport au sol au décollage ?",
        explanation: "Le QNH est la pression ramenée au niveau de la mer, utilisée pour caler l'altimètre.",
        options: [
          { text: "Le QNH", isCorrect: true },
          { text: "La température extérieure", isCorrect: false },
          { text: "Le régime moteur", isCorrect: false },
          { text: "La vitesse indiquée", isCorrect: false },
        ],
      },
      {
        text: "Que mesure l'anémomètre ?",
        explanation: "L'anémomètre mesure la pression dynamique de l'air, convertie en vitesse indiquée (IAS).",
        options: [
          { text: "La vitesse indiquée (IAS)", isCorrect: true },
          { text: "L'altitude", isCorrect: false },
          { text: "Le cap magnétique", isCorrect: false },
          { text: "L'assiette", isCorrect: false },
        ],
      },
    ],
  },
  {
    slug: "effets-primaires-des-commandes",
    title: "Effets primaires des commandes",
    summary: "Manche, palonnier, manette des gaz : que fait chaque commande ?",
    order: 3,
    content: `## Les trois axes

- **Le manche latéral** commande les ailerons → l'axe de **roulis**.
- **Le manche longitudinal** commande la gouverne de profondeur → l'axe de **tangage**.
- **Le palonnier** commande la gouverne de direction → l'axe de **lacet**.
- **La manette des gaz** commande la puissance moteur, donc indirectement la vitesse et le taux de montée.

## Effets secondaires

Un virage aux ailerons seuls provoque un lacet inverse : le palonnier est nécessaire pour coordonner le virage et éviter le dérapage.`,
    questions: [
      {
        text: "Quelle commande agit principalement sur l'axe de tangage ?",
        explanation: "Le manche en avant/arrière commande la gouverne de profondeur, qui agit sur le tangage.",
        options: [
          { text: "Le manche (avant/arrière)", isCorrect: true },
          { text: "Le palonnier", isCorrect: false },
          { text: "La manette des gaz", isCorrect: false },
          { text: "Les volets", isCorrect: false },
        ],
      },
      {
        text: "Pourquoi utilise-t-on le palonnier pendant un virage aux ailerons ?",
        explanation: "Pour compenser le lacet inverse induit par les ailerons et garder le virage coordonné (bille au centre).",
        options: [
          { text: "Pour coordonner le virage et éviter le dérapage", isCorrect: true },
          { text: "Pour monter plus vite", isCorrect: false },
          { text: "Pour freiner l'avion", isCorrect: false },
          { text: "Ce n'est jamais nécessaire", isCorrect: false },
        ],
      },
    ],
  },
  {
    slug: "circuit-aerodrome",
    title: "Le circuit d'aérodrome",
    summary: "Les étapes du tour de piste : départ, vent traversier, vent arrière, base, finale.",
    order: 4,
    content: `## Les étapes du circuit

1. **Montée initiale** dans l'axe de piste après le décollage.
2. **Vent traversier** : virage à 90° de l'axe.
3. **Vent arrière** : parallèle à la piste, en palier, sens opposé.
4. **Étape de base** : virage vers l'axe de piste, début de descente.
5. **Finale** : alignement avec la piste, configuration atterrissage stabilisée.

## Bonnes pratiques

- Annoncer chaque étape à la radio (ou à l'IA instructeur en entraînement).
- Vérifier la checklist avant chaque phase clé (avant décollage, avant atterrissage).
- Garder une vitesse stabilisée en finale (Vref).`,
    questions: [
      {
        text: "Dans quel ordre se déroule un circuit d'aérodrome standard ?",
        explanation: "L'ordre classique est : montée initiale, vent traversier, vent arrière, étape de base, finale.",
        options: [
          { text: "Montée initiale, vent traversier, vent arrière, base, finale", isCorrect: true },
          { text: "Finale, base, vent arrière, vent traversier, montée initiale", isCorrect: false },
          { text: "Vent arrière, montée initiale, finale, base, vent traversier", isCorrect: false },
          { text: "Base, finale, montée initiale, vent traversier, vent arrière", isCorrect: false },
        ],
      },
      {
        text: "Que doit-on vérifier avant l'atterrissage ?",
        explanation: "La checklist avant atterrissage (configuration, vitesse stabilisée) est essentielle à la sécurité.",
        options: [
          { text: "La checklist avant atterrissage", isCorrect: true },
          { text: "Rien, l'IA instructeur s'en charge", isCorrect: false },
          { text: "Uniquement le carburant", isCorrect: false },
          { text: "Uniquement le cap", isCorrect: false },
        ],
      },
    ],
  },
  {
    slug: "decollage-atterrissage",
    title: "Décollage et atterrissage",
    summary: "Phases critiques : mise en puissance, rotation, arrondi, toucher des roues.",
    order: 5,
    content: `## Décollage

1. Alignement piste, checklist avant décollage complète.
2. Mise en puissance maximale, contrôle des paramètres moteur.
3. Rotation à la vitesse recommandée (Vr).
4. Montée initiale à Vy (vitesse de meilleur taux de montée).

## Atterrissage

1. Approche stabilisée en finale, vitesse Vref.
2. Réduction progressive de la puissance.
3. Arrondi juste avant le contact, réduction du taux de descente.
4. Toucher des roues principales en premier, puis roulette de nez.

Un atterrissage manqué (remise de gaz) doit toujours être envisagé si l'approche n'est pas stabilisée.`,
    questions: [
      {
        text: "Que signifie « Vr » ?",
        explanation: "Vr (vitesse de rotation) est la vitesse à laquelle le pilote cabre l'avion pour décoller.",
        options: [
          { text: "La vitesse de rotation au décollage", isCorrect: true },
          { text: "La vitesse maximale de l'avion", isCorrect: false },
          { text: "La vitesse de décrochage volets sortis", isCorrect: false },
          { text: "La vitesse de croisière", isCorrect: false },
        ],
      },
      {
        text: "Que faire si l'approche n'est pas stabilisée en finale ?",
        explanation: "La sécurité impose d'envisager une remise de gaz plutôt que de forcer un atterrissage non stabilisé.",
        options: [
          { text: "Envisager une remise de gaz", isCorrect: true },
          { text: "Forcer l'atterrissage coûte que coûte", isCorrect: false },
          { text: "Couper le moteur", isCorrect: false },
          { text: "Sortir tous les volets d'un coup", isCorrect: false },
        ],
      },
    ],
  },
];

/** SEED_DEMO=0 (production) : contenus et types de créneaux seulement, aucun compte de démonstration. */
const DEMO = process.env.SEED_DEMO !== "0";

async function main() {
  for (const mod of MODULES) {
    const created = await prisma.module.upsert({
      where: { slug: mod.slug },
      update: {
        title: mod.title,
        summary: mod.summary,
        content: mod.content,
        order: mod.order,
        ...MODULE_EXTRAS[mod.slug],
      },
      create: {
        slug: mod.slug,
        title: mod.title,
        summary: mod.summary,
        content: mod.content,
        order: mod.order,
        ...MODULE_EXTRAS[mod.slug],
      },
    });

    const existingQuiz = await prisma.quiz.findUnique({ where: { moduleId: created.id } });
    if (!existingQuiz) {
      await prisma.quiz.create({
        data: {
          moduleId: created.id,
          passingScore: 80,
          questions: {
            create: mod.questions.map((q, i) => ({
              text: q.text,
              explanation: q.explanation,
              order: i,
              options: { create: q.options },
            })),
          },
        },
      });
    }
  }

  if (!DEMO) {
    await seedSlotTypes(prisma);
    console.log("Seed de production terminé (modules, QCM, types de créneaux). Créez l'administrateur : npm run admin:creer");
    return;
  }

  // Comptes de démonstration (mot de passe connu : jamais en production)
  const passwordHash = await bcrypt.hash("motdepasse123", 10);

  const admin = await prisma.user.upsert({
    where: { email: "admin@academie-pilotage.cg" },
    update: {},
    create: {
      email: "admin@academie-pilotage.cg",
      name: "Administrateur",
      role: "ADMIN",
      passwordHash,
    },
  });

  const instructeur = await prisma.user.upsert({
    where: { email: "instructeur@academie-pilotage.cg" },
    update: {},
    create: {
      email: "instructeur@academie-pilotage.cg",
      name: "Instructeur Moya",
      role: "INSTRUCTEUR",
      passwordHash,
    },
  });

  const eleve = await prisma.user.upsert({
    where: { email: "eleve@academie-pilotage.cg" },
    update: { assignedInstructorId: instructeur.id },
    create: {
      email: "eleve@academie-pilotage.cg",
      name: "Élève Démo",
      role: "ELEVE",
      passwordHash,
      assignedInstructorId: instructeur.id,
    },
  });


  // Types de créneaux, créneaux des 7 prochains jours, instance GPU, élève avec historique de vols
  const eleve2 = await seedDemo(prisma, instructeur, passwordHash);

  console.log("Seed terminé.");
  console.log({ admin: admin.email, instructeur: instructeur.email, eleve: eleve.email, eleve2: eleve2.email });
  console.log("Mot de passe pour tous les comptes de démo : motdepasse123");
}

main()
  .catch((e) => {
    console.error(e);
    process.exit(1);
  })
  .finally(async () => {
    await prisma.$disconnect();
  });
