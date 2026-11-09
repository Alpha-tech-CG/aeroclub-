import type { IconName } from "@/components/Icon";

export type NavLink = { href: string; label: string; icon: IconName };

/**
 * Navigation des espaces, affichée dans le rail latéral inspiré d'AlphaLab.
 */
export const NAV: Record<"ELEVE" | "INSTRUCTEUR" | "ADMIN", { links: NavLink[]; cta: { href: string; label: string; icon: IconName } }> = {
  ELEVE: {
    links: [
      { href: "/eleve", label: "Tableau de bord", icon: "home-2-bold" },
      { href: "/eleve/cours", label: "Mes cours", icon: "book-2-bold" },
      { href: "/eleve/holygraph", label: "Holy Graph", icon: "radar-bold" },
      { href: "/eleve/progression", label: "Progression", icon: "diploma-verified-bold" },
      { href: "/eleve/vols", label: "Mes vols", icon: "plain-2-bold" },
      { href: "/eleve/reservation", label: "Réservations", icon: "calendar-bold" },
      { href: "/eleve/carnet", label: "Carnet de vol", icon: "chart-square-bold" },
      { href: "/eleve/assistant", label: "Assistant IA", icon: "magic-stick-3-bold" },
      { href: "/eleve/paiements", label: "Paiements", icon: "card-send-bold" },
    ],
    cta: { href: "/eleve/vols", label: "Cockpit Live", icon: "play-circle-bold" },
  },
  INSTRUCTEUR: {
    links: [
      { href: "/instructeur", label: "Tableau de bord", icon: "home-2-bold" },
      { href: "/instructeur/eleves", label: "Élèves", icon: "users-group-rounded-bold" },
      { href: "/instructeur/vols", label: "Vols à valider", icon: "pen-bold" },
      { href: "/instructeur/planning", label: "Planning", icon: "calendar-bold" },
      { href: "/instructeur/statistiques", label: "Statistiques", icon: "chart-square-bold" },
    ],
    cta: { href: "/instructeur", label: "Vols en direct", icon: "headphones-round-sound-bold" },
  },
  ADMIN: {
    links: [
      { href: "/admin", label: "Tableau de bord", icon: "home-2-bold" },
      { href: "/admin/utilisateurs", label: "Comptes", icon: "users-group-rounded-bold" },
      { href: "/admin/cours", label: "Cours & QCM", icon: "book-2-bold" },
      { href: "/admin/parcours", label: "Parcours", icon: "diploma-verified-bold" },
      { href: "/admin/creneaux", label: "Créneaux", icon: "calendar-bold" },
      { href: "/admin/gpu", label: "Instances GPU", icon: "radar-bold" },
      { href: "/admin/paiements", label: "Paiements", icon: "card-send-bold" },
      { href: "/admin/technique", label: "Technique", icon: "compass-bold" },
      { href: "/admin/donnees", label: "Données", icon: "history-bold" },
    ],
    cta: { href: "/admin/gpu", label: "Supervision", icon: "radar-bold" },
  },
};
