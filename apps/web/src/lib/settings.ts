import "server-only";
import { prisma } from "@/lib/prisma";

/**
 * Paramètres de la plateforme modifiables par l'administrateur.
 *
 * Stockés en base (table Setting, une ligne JSON par section) ; les valeurs
 * par défaut ci-dessous s'appliquent tant qu'une section n'a pas été
 * enregistrée. Fusion superficielle : une clé ajoutée ici plus tard prend
 * automatiquement sa valeur par défaut sur une base existante.
 */
export const DEFAULT_SETTINGS = {
  reservation: {
    delaiMinReservationH: 1, // on ne peut pas réserver un créneau qui commence dans moins de N heures
    delaiAnnulationH: 24, // annulation « dans les délais » jusqu'à N heures avant le créneau
    maxReservationsActives: 3,
    remboursementPct: 100, // annulation dans les délais
    remboursementTardifPct: 0, // annulation hors délais
    modeRemboursement: "AVOIR" as "AVOIR" | "REMBOURSEMENT",
    deplacementActive: true,
    // Démo MVP : autorise « Voler » en dehors de la fenêtre du créneau (sinon : 10 min avant → fin du créneau)
    volHorsCreneau: true,
    // Parcours pédagogique (CONTEXTE_ARCHITECTURE.md §7) : QCM réussis avant la pratique de l'exercice
    qcmRequisAvantVol: true,
  },
  qcm: {
    delaiEntreTentativesMin: 0,
    maxTentativesParJour: 5,
    ordreStrict: false, // un module n'est accessible que si le QCM du précédent est réussi
  },
  parcours: {
    minModules: 5,
    minQcm: 5,
    minHeuresVol: 3,
    // Heures minimum au simulateur par type d'exercice
    minHeuresParExercice: { DECOLLAGE: 0.5, CIRCUIT: 1, ATTERRISSAGE: 0.5 } as Record<string, number>,
  },
  paiement: {
    methodes: { MTN_MOMO: true, AIRTEL_MONEY: true, CARTE: false } as Record<string, boolean>,
    devises: ["XAF", "EUR"],
    deviseParDefaut: "XAF",
  },
  gpu: {
    maxSessionsParInstance: 3,
    maxInstances: 2, // plafond budgétaire : instances L4 allumées simultanément
    placesReserveesPrioritaires: 1, // places gardées libres pour les créneaux de priorité la plus haute
    allumageAnticipeMin: 10,
    extinctionApresInactiviteMin: 15,
  },
  securite: {
    longueurMinMotDePasse: 8,
    dureeSessionH: 168,
    ipAutoriseesAdmin: "", // liste séparée par des virgules ; vide = pas de restriction
  },
  notifications: {
    rappel24h: true,
    rappel1h: true,
  },
  conservation: {
    logsConnexionJours: 365,
    telemetrieJours: 730,
    debriefingsJours: 1825,
  },
};

export type Settings = typeof DEFAULT_SETTINGS;
export type SettingsSection = keyof Settings;

export async function getSettings(): Promise<Settings> {
  const rows = await prisma.setting.findMany();
  const result = structuredClone(DEFAULT_SETTINGS) as Settings;
  for (const row of rows) {
    if (!(row.key in result)) continue;
    try {
      const stored = JSON.parse(row.value);
      const key = row.key as SettingsSection;
      Object.assign(result[key], stored);
    } catch {
      // valeur corrompue : on garde la valeur par défaut
    }
  }
  return result;
}

export async function getSetting<K extends SettingsSection>(key: K): Promise<Settings[K]> {
  const row = await prisma.setting.findUnique({ where: { key } });
  const base = structuredClone(DEFAULT_SETTINGS[key]);
  if (!row) return base;
  try {
    return Object.assign(base, JSON.parse(row.value));
  } catch {
    return base;
  }
}

export async function saveSetting<K extends SettingsSection>(key: K, value: Settings[K]) {
  await prisma.setting.upsert({
    where: { key },
    update: { value: JSON.stringify(value) },
    create: { key, value: JSON.stringify(value) },
  });
}
