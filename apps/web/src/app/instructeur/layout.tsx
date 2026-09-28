import { requireRole } from "@/lib/auth";
import { SectionNav } from "@/components/client-ui";

const LINKS = [
  { href: "/instructeur", label: "Tableau de bord" },
  { href: "/instructeur/eleves", label: "Élèves" },
  { href: "/instructeur/vols", label: "Vols à valider" },
  { href: "/instructeur/planning", label: "Planning" },
  { href: "/instructeur/statistiques", label: "Statistiques IA" },
];

export default async function InstructeurLayout({ children }: { children: React.ReactNode }) {
  await requireRole("INSTRUCTEUR");

  return (
    <div className="mx-auto max-w-6xl px-4 py-8">
      <SectionNav links={LINKS} />
      {children}
    </div>
  );
}
