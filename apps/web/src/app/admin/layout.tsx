import { requireRole } from "@/lib/auth";
import { SectionNav } from "@/components/client-ui";

const LINKS = [
  { href: "/admin", label: "Tableau de bord" },
  { href: "/admin/utilisateurs", label: "Comptes" },
  { href: "/admin/cours", label: "Cours & QCM" },
  { href: "/admin/parcours", label: "Parcours" },
  { href: "/admin/creneaux", label: "Créneaux" },
  { href: "/admin/gpu", label: "Instances GPU" },
  { href: "/admin/paiements", label: "Paiements" },
  { href: "/admin/technique", label: "Technique" },
  { href: "/admin/donnees", label: "Données" },
];

export default async function AdminLayout({ children }: { children: React.ReactNode }) {
  await requireRole("ADMIN");

  return (
    <div className="mx-auto max-w-6xl px-4 py-8">
      <SectionNav links={LINKS} />
      {children}
    </div>
  );
}
