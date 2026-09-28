import type { Tone } from "@/components/ui";

/** Libellés et couleurs des différents statuts affichés dans l'interface. */

type L = Record<string, { label: string; tone: Tone }>;

export const PROGRESSION_STATUS: L = {
  NON_COMMENCE: { label: "À commencer", tone: "gray" },
  EN_COURS: { label: "En cours", tone: "amber" },
  LU: { label: "Lu", tone: "amber" },
  FAIT: { label: "QCM réussi", tone: "blue" },
  VALIDE_INSTRUCTEUR: { label: "Validé par un instructeur", tone: "green" },
};

export const BOOKING_STATUS: L = {
  EN_ATTENTE_PAIEMENT: { label: "En attente de paiement", tone: "amber" },
  PAYE: { label: "Payé — à venir", tone: "green" },
  ANNULE: { label: "Annulé", tone: "gray" },
  TERMINE: { label: "Effectué", tone: "blue" },
};

export const PAYMENT_STATUS: L = {
  EN_ATTENTE: { label: "En attente", tone: "amber" },
  REUSSI: { label: "Réussi", tone: "green" },
  ECHOUE: { label: "Échoué", tone: "red" },
  REMBOURSE: { label: "Remboursé", tone: "gray" },
};

export const FLIGHT_STATUS: L = {
  PLANIFIE: { label: "Planifié", tone: "gray" },
  PREPARATION: { label: "Préparation", tone: "amber" },
  EN_COURS: { label: "En vol", tone: "green" },
  TERMINE: { label: "Terminé", tone: "blue" },
  ANNULE: { label: "Annulé", tone: "gray" },
};

export const SLOT_STATUS: L = {
  OUVERT: { label: "Disponible", tone: "green" },
  RESERVE: { label: "Complet", tone: "amber" },
  ANNULE: { label: "Annulé", tone: "gray" },
  TERMINE: { label: "Terminé", tone: "blue" },
};

export const USER_STATUS: L = {
  ACTIF: { label: "Actif", tone: "green" },
  INACTIF: { label: "Inactif", tone: "gray" },
  SUSPENDU: { label: "Suspendu", tone: "red" },
};

export const ROLE_LABEL: Record<string, string> = { ELEVE: "Élève", INSTRUCTEUR: "Instructeur", ADMIN: "Administrateur" };

export const EVALUATION_TONE: Record<string, Tone> = { BIEN: "green", MOYEN: "amber", A_AMELIORER: "red" };

export const NOTE_CATEGORY: L = {
  GENERAL: { label: "Commentaire", tone: "gray" },
  POINT_FORT: { label: "Point fort", tone: "green" },
  A_AMELIORER: { label: "À améliorer", tone: "amber" },
  RECOMMANDATION: { label: "Recommandation", tone: "blue" },
  MARQUEUR: { label: "Pendant le vol", tone: "blue" },
};

export const GPU_STATUS: L = {
  ETEINTE: { label: "Éteinte", tone: "gray" },
  DEMARRAGE: { label: "Démarrage", tone: "amber" },
  ACTIVE: { label: "Active", tone: "green" },
  ERREUR: { label: "Erreur", tone: "red" },
};
