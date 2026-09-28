import { requireRole } from "@/lib/auth";
import { SectionNav } from "@/components/client-ui";

const LINKS = [
  { href: "/eleve", label: "Tableau de bord" },
  { href: "/eleve/cours", label: "Cours" },
  { href: "/eleve/assistant", label: "Questions à l'IA" },
  { href: "/eleve/reservation", label: "Réserver" },
  { href: "/eleve/vols", label: "Mes vols" },
  { href: "/eleve/progression", label: "Progression" },
  { href: "/eleve/carnet", label: "Carnet" },
  { href: "/eleve/paiements", label: "Paiements" },
];

export default async function EleveLayout({ children }: { children: React.ReactNode }) {
  await requireRole("ELEVE");

  return (
    <div className="mx-auto max-w-6xl px-4 py-8">
      <SectionNav links={LINKS} />
      {children}
    </div>
  );
}
