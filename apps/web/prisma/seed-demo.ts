/**
 * Données de démonstration complémentaires (types de créneaux, fiches
 * pédagogiques, instance GPU, élève avec historique de vols) — appelé par
 * prisma/seed.ts après la création des comptes et des modules.
 */
import type { PrismaClient, User } from "@prisma/client";
import { generateSyntheticFlight } from "../src/lib/flight-simulation";
import { buildAiReport, reportToText } from "../src/lib/debrief";

/** Objectif pédagogique et fiche imprimable de chaque module (contenu validé de l'académie). */
export const MODULE_EXTRAS: Record<string, { objective: string; fiche: string }> = {
  "principes-du-vol": {
    objective: "Savoir expliquer les quatre forces et les conditions du décrochage.",
    fiche: `## À retenir

- Quatre forces : portance, poids, traction, traînée.
- En palier stabilisé : portance = poids, traction = traînée.
- Le décrochage dépend de l'**incidence** (angle critique ≈ 16°), pas seulement de la vitesse.
- La vitesse de décrochage augmente en virage (facteur de charge) et diminue volets sortis.

## Réflexe

- Alarme de décrochage : rendre la main, puissance plein gaz, ailes à plat.`,
  },
  "instruments-de-base": {
    objective: "Lire les six instruments de base et connaître les vitesses caractéristiques du Cessna 172.",
    fiche: `## Les six instruments

- Anémomètre : arc blanc (volets) 33–85 kt, arc vert 44–129 kt, arc jaune 129–163 kt, trait rouge Vne 163 kt.
- Horizon artificiel : assiette et inclinaison.
- Altimètre : calé au QFE en tour de piste (hauteur au-dessus de la piste).
- Variomètre : vitesse verticale en ft/min.
- Conservateur de cap et indicateur de virage.

## Vitesses du C172

- Rotation 55 kt · montée 74 kt · palier ≈ 95 kt · approche 65 kt.`,
  },
  "effets-primaires-des-commandes": {
    objective: "Associer chaque commande à son effet primaire et coordonner les virages.",
    fiche: `## Effets primaires

- Manche avant/arrière (profondeur) : tangage, donc assiette.
- Manche à gauche/droite (ailerons) : roulis, donc inclinaison.
- Palonnier (direction) : lacet, coordination du virage.
- Manette des gaz : puissance.

## Règle d'or

- L'assiette règle la vitesse, la puissance règle la trajectoire (en approche).`,
  },
  "circuit-aerodrome": {
    objective: "Décrire et réaliser un tour de piste standard avec ses checklists.",
    fiche: `## Tour de piste (FCBB piste 23)

- Montée initiale dans l'axe jusqu'à 500 ft, virage vent traversier.
- Vent arrière à 1000 ft QFE, 90–95 kt : checklist vent arrière (mélange, volets, phare).
- Étape de base : réduction, 10° de volets.
- Finale : volets 30°, 65 kt, 500 ft/min.

## Checklist avant décollage

- Mélange plein riche · volets 0–10° · compensateur au neutre · commandes libres.`,
  },
  "decollage-atterrissage": {
    objective: "Maîtriser la rotation, l'approche stabilisée et l'arrondi.",
    fiche: `## Décollage

- Plein gaz progressif, axe au palonnier, rotation à 55 kt, montée à 74 kt.

## Atterrissage

- Finale stabilisée : 65 kt, 500 ft/min, volets sortis.
- À 15–20 ft : réduction totale et arrondi progressif.
- Toucher sur le train principal à moins de 300 ft/min.`,
  },
};

const TYPE_SPECS = [
  { name: "Vol avec instructeur — 45 min", withInstructor: true, durationMin: 45, priceCents: 1_500_000, exercises: "DECOLLAGE,CIRCUIT,ATTERRISSAGE,VIRAGES,VOL_LENT", priority: 1 },
  { name: "Vol solo — 30 min", withInstructor: false, durationMin: 30, priceCents: 800_000, exercises: "CIRCUIT,VIRAGES,LIBRE", priority: 0 },
  { name: "Vol découverte — 1 h", withInstructor: true, durationMin: 60, priceCents: 2_500_000, exercises: "DECOLLAGE,CIRCUIT,ATTERRISSAGE,VIRAGES,VOL_LENT,LIBRE", priority: 1 },
];

/** Types de créneaux de référence (production et démo). */
export async function seedSlotTypes(prisma: PrismaClient) {
  const types = [];
  for (const spec of TYPE_SPECS) {
    const existing = await prisma.slotType.findFirst({ where: { name: spec.name } });
    types.push(existing ?? (await prisma.slotType.create({ data: spec })));
  }
  return types;
}

export async function seedDemo(prisma: PrismaClient, instructeur: User, passwordHash: string) {
  const [typeInstr, typeSolo] = await seedSlotTypes(prisma);
  await prisma.slot.updateMany({ where: { slotTypeId: null }, data: { slotTypeId: typeInstr.id } });

  // Créneaux : les 7 prochains jours, 9h / 13h / 16h avec instructeur + 11h en solo (Brazzaville = UTC+1)
  const today = new Date();
  today.setUTCHours(0, 0, 0, 0);
  const plan = [
    [9, typeInstr],
    [11, typeSolo],
    [13, typeInstr],
    [16, typeInstr],
  ] as const;
  for (let day = 1; day <= 7; day++) {
    for (const [hour, type] of plan) {
      const startsAt = new Date(today);
      startsAt.setUTCDate(startsAt.getUTCDate() + day);
      startsAt.setUTCHours(hour - 1, 0, 0, 0);
      const endsAt = new Date(startsAt.getTime() + type.durationMin * 60_000);
      const exists = await prisma.slot.findFirst({ where: { startsAt, slotTypeId: type.id } });
      if (!exists) {
        await prisma.slot.create({ data: { startsAt, endsAt, slotTypeId: type.id, instructorId: type.withInstructor ? instructeur.id : null } });
      }
    }
  }

  // Instance GPU déclarée (éteinte : l'orchestrateur la « démarre » au premier vol)
  await prisma.gpuInstance.upsert({ where: { name: "gpu-l4-01" }, update: {}, create: { name: "gpu-l4-01", region: "GRA", maxSessions: 3 } });

  // Deuxième élève avec un historique (QCM, 3 vols débriefés) pour les vues instructeur / admin / statistiques
  const eleve2 = await prisma.user.upsert({
    where: { email: "eleve2@academie-pilotage.cg" },
    update: { assignedInstructorId: instructeur.id },
    create: {
      email: "eleve2@academie-pilotage.cg",
      name: "Grâce Mabiala",
      role: "ELEVE",
      phone: "06 555 12 34",
      passwordHash,
      assignedInstructorId: instructeur.id,
      createdAt: new Date(Date.now() - 20 * 86_400_000),
    },
  });
  if ((await prisma.flight.count({ where: { userId: eleve2.id } })) > 0) return eleve2;

  const modules = await prisma.module.findMany({ include: { quiz: true }, orderBy: { order: "asc" } });
  for (const [i, m] of modules.slice(0, 3).entries()) {
    if (!m.quiz) continue;
    const passed = i !== 2;
    await prisma.quizAttempt.create({
      data: { quizId: m.quiz.id, userId: eleve2.id, scorePct: passed ? 100 : 67, correct: passed ? 3 : 2, total: 3, passed, answers: "{}" },
    });
    if (passed) await prisma.progressionStep.create({ data: { userId: eleve2.id, stepKey: m.slug, status: "FAIT" } });
  }

  const previous: Array<{ alertTypes: string[]; alertCount: number }> = [];
  const exercises = ["DECOLLAGE", "CIRCUIT", "CIRCUIT"];
  for (let k = 0; k < 3; k++) {
    const startsAt = new Date(Date.now() - (10 - k * 3) * 86_400_000);
    const slot = await prisma.slot.create({
      data: { startsAt, endsAt: new Date(startsAt.getTime() + 45 * 60_000), slotTypeId: typeInstr.id, instructorId: instructeur.id, status: "TERMINE" },
    });
    const booking = await prisma.booking.create({
      data: { userId: eleve2.id, slotId: slot.id, exercise: exercises[k], status: "TERMINE", priceCents: typeInstr.priceCents },
    });
    await prisma.payment.create({
      data: {
        bookingId: booking.id,
        provider: k === 1 ? "AIRTEL_MONEY" : "MTN_MOMO",
        payerPhone: "06•••••34",
        status: "REUSSI",
        amountCents: typeInstr.priceCents,
        reference: `DEMO-${k + 1}`,
        createdAt: new Date(startsAt.getTime() - 86_400_000),
      },
    });

    const { telemetry, alerts } = generateSyntheticFlight(1000 + k * 7);
    const report = buildAiReport({ exercise: exercises[k], weather: "CAVOK, vent 250/08 kt", runway: "FCBB piste 23", telemetry, alerts, previous: [...previous] });
    previous.unshift({ alertTypes: [...new Set(alerts.map((a) => a.type))], alertCount: alerts.length });

    const flight = await prisma.flight.create({
      data: {
        bookingId: booking.id,
        userId: eleve2.id,
        instructorId: instructeur.id,
        exercise: exercises[k],
        status: "TERMINE",
        controlMode: "CLAVIER",
        preparingAt: startsAt,
        startedAt: startsAt,
        endedAt: new Date(startsAt.getTime() + 6 * 60_000),
        endedBy: "ELEVE",
        aiReport: JSON.stringify(report),
        reviewedAt: k < 2 ? new Date(startsAt.getTime() + 3_600_000) : null,
      },
    });
    await prisma.telemetrySample.createMany({ data: telemetry.map((p) => ({ flightId: flight.id, ...p })) });
    await prisma.alertEvent.createMany({ data: alerts.map((a) => ({ flightId: flight.id, ...a })) });
    await prisma.debriefNote.create({ data: { flightId: flight.id, authorType: "IA", content: reportToText(report) } });
    if (k < 2) {
      await prisma.debriefNote.create({
        data: {
          flightId: flight.id,
          authorType: "INSTRUCTEUR",
          authorId: instructeur.id,
          category: k === 0 ? "POINT_FORT" : "A_AMELIORER",
          content:
            k === 0
              ? "Bonne mise en puissance et rotation propre. On passe au tour de piste complet."
              : "Inclinaison trop forte en dernier virage : visez 20 à 25° maximum.",
        },
      });
    }
  }

  await prisma.skillValidation.create({
    data: { userId: eleve2.id, skillKey: "PREMIER_DECOLLAGE", validated: true, instructorId: instructeur.id, comment: "Rotation et montée initiale maîtrisées." },
  });
  await prisma.objective.create({
    data: { studentId: eleve2.id, authorId: instructeur.id, text: "Prochain vol : tour de piste avec inclinaison ≤ 30°.", horizon: "COURT", status: "ACTIF" },
  });
  await prisma.studentNote.create({
    data: { studentId: eleve2.id, authorId: instructeur.id, content: "Élève motivée, un peu brusque aux commandes. Insister sur la douceur." },
  });
  return eleve2;
}
