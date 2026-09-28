/**
 * Référentiels pédagogiques partagés (client + serveur) : exercices de vol,
 * étapes clés validées par un instructeur, et correspondance entre types
 * d'alerte de l'IA instructeur et modules de théorie à revoir.
 */

export const EXERCISES = {
  DECOLLAGE: { label: "Décollage", consigne: "Alignement, mise en puissance, rotation à 55 kt, montée initiale à 75 kt." },
  CIRCUIT: { label: "Tour de piste", consigne: "Décollage, montée à 1000 ft, vent arrière, étape de base, finale, atterrissage." },
  ATTERRISSAGE: { label: "Atterrissage", consigne: "Approche stabilisée à 65 kt volets sortis, arrondi, toucher sur le train principal." },
  VIRAGES: { label: "Virages en palier", consigne: "Virages à 30° d'inclinaison en maintenant altitude et vitesse." },
  VOL_LENT: { label: "Vol lent et décrochage", consigne: "Réduction progressive de vitesse, reconnaissance des signes précurseurs du décrochage." },
  LIBRE: { label: "Vol libre", consigne: "Vol libre autour de Brazzaville, en respectant les limites de l'avion." },
} as const;

export type ExerciseKey = keyof typeof EXERCISES;
export const EXERCISE_KEYS = Object.keys(EXERCISES) as ExerciseKey[];

export function exerciseLabel(key: string) {
  return EXERCISES[key as ExerciseKey]?.label ?? key;
}

export function parseExercises(csv: string): ExerciseKey[] {
  return csv
    .split(",")
    .map((s) => s.trim())
    .filter((s): s is ExerciseKey => s in EXERCISES);
}

/** Étapes clés : seule une validation par un instructeur humain les rend officielles au sein de l'académie. */
export const SKILLS = {
  PREMIER_DECOLLAGE: "Premier décollage",
  PREMIER_CIRCUIT: "Premier tour de piste",
  PREMIER_ATTERRISSAGE: "Premier atterrissage",
  VIRAGES_30: "Virages à 30° maîtrisés",
  DECROCHAGE: "Récupération de décrochage",
  VENT_TRAVERS: "Atterrissage par vent de travers",
  CIRCUIT_AUTONOME: "Tour de piste en autonomie",
} as const;

export type SkillKey = keyof typeof SKILLS;
export const SKILL_KEYS = Object.keys(SKILLS) as SkillKey[];

export function skillLabel(key: string) {
  return SKILLS[key as SkillKey] ?? key;
}

/** Type d'alerte → libellé, module de théorie à revoir et conseil concret. */
export const ALERT_TYPES: Record<string, { label: string; moduleSlug: string; conseil: string; competence: string }> = {
  DECROCHAGE_IMMINENT: {
    label: "Approche du décrochage",
    moduleSlug: "principes-du-vol",
    conseil: "Surveillez l'anémomètre en permanence en approche et en montée : rendez la main (assiette à piquer) et ajoutez de la puissance dès que la vitesse passe sous 60 kt.",
    competence: "Gestion de la vitesse",
  },
  VITESSE_HORS_PLAGE: {
    label: "Vitesse hors plage",
    moduleSlug: "instruments-de-base",
    conseil: "Associez une assiette et une puissance à chaque phase de vol (montée 75 kt, palier 95 kt, approche 65 kt) et ajustez la puissance avant de corriger l'assiette.",
    competence: "Gestion de la vitesse",
  },
  VITESSE_FAIBLE_PHASE: {
    label: "Vitesse trop faible pour la phase",
    moduleSlug: "effets-primaires-des-commandes",
    conseil: "En montée, gardez 70–80 kt : si la vitesse chute, diminuez l'assiette plutôt que de tirer sur le manche.",
    competence: "Gestion de la vitesse",
  },
  INCLINAISON_EXCESSIVE: {
    label: "Inclinaison excessive",
    moduleSlug: "effets-primaires-des-commandes",
    conseil: "Limitez l'inclinaison à 30° en tour de piste : regardez l'horizon extérieur et contrôlez avec l'horizon artificiel.",
    competence: "Contrôle de l'inclinaison",
  },
  INCIDENCE_ELEVEE: {
    label: "Incidence élevée",
    moduleSlug: "principes-du-vol",
    conseil: "Une incidence élevée précède le décrochage : relâchez la pression arrière sur le manche.",
    competence: "Gestion de l'assiette",
  },
  ASSIETTE_DANGEREUSE: {
    label: "Assiette dangereuse",
    moduleSlug: "effets-primaires-des-commandes",
    conseil: "Gardez l'assiette entre -10° et +15° : utilisez des mouvements de manche doux et progressifs.",
    competence: "Gestion de l'assiette",
  },
  PENTE_APPROCHE: {
    label: "Pente d'approche incorrecte",
    moduleSlug: "decollage-atterrissage",
    conseil: "Visez un taux de descente de 400 à 700 ft/min en finale : ajustez la puissance pour corriger le plan, l'assiette pour la vitesse.",
    competence: "Approche et atterrissage",
  },
  CHECKLIST_OUBLIEE: {
    label: "Oubli de checklist",
    moduleSlug: "circuit-aerodrome",
    conseil: "Récitez la checklist à voix haute avant chaque phase (avant décollage, vent arrière, finale) : mélange plein riche, volets, phare, pompe.",
    competence: "Procédures et checklists",
  },
  CONFIGURATION_INCOHERENTE: {
    label: "Configuration incohérente",
    moduleSlug: "circuit-aerodrome",
    conseil: "Ne sortez les volets qu'en dessous de 85 kt (arc blanc de l'anémomètre).",
    competence: "Procédures et checklists",
  },
  ATTERRISSAGE_DUR: {
    label: "Atterrissage dur",
    moduleSlug: "decollage-atterrissage",
    conseil: "À 15–20 ft, réduisez tout et cabrez progressivement pour un arrondi : le taux de descente au toucher doit rester sous 300 ft/min.",
    competence: "Approche et atterrissage",
  },
};

export function alertLabel(type: string) {
  return ALERT_TYPES[type]?.label ?? type;
}

export const COMPETENCES = [
  "Gestion de la vitesse",
  "Gestion de l'assiette",
  "Contrôle de l'inclinaison",
  "Approche et atterrissage",
  "Procédures et checklists",
] as const;

export const PAYMENT_METHODS: Record<string, string> = {
  MTN_MOMO: "MTN Mobile Money",
  AIRTEL_MONEY: "Airtel Money",
  CARTE: "Carte bancaire",
  AVOIR: "Avoir",
};

export const FLIGHT_PHASES: Record<string, string> = {
  SOL: "Au sol",
  DECOLLAGE: "Décollage",
  MONTEE: "Montée",
  CROISIERE: "Palier",
  DESCENTE: "Descente",
  APPROCHE: "Approche",
  ATTERRISSAGE: "Atterrissage",
};
