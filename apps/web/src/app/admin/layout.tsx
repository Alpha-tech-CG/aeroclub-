import Link from "next/link";
import { requireRole } from "@/lib/auth";

const LINKS = [
  { href: "/admin", label: "Tableau de bord" },
  { href: "/admin/cours", label: "Cours" },
  { href: "/admin/creneaux", label: "Créneaux" },
  { href: "/admin/utilisateurs", label: "Utilisateurs" },
];

export default async function AdminLayout({ children }: { children: React.ReactNode }) {
  await requireRole("ADMIN");

  return (
    <div className="mx-auto max-w-5xl px-4 py-8">
      <nav className="mb-8 flex gap-4 border-b border-black/10 pb-3 text-sm dark:border-white/10">
        {LINKS.map((l) => (
          <Link key={l.href} href={l.href} className="hover:underline">
            {l.label}
          </Link>
        ))}
      </nav>
      {children}
    </div>
  );
}
