import Link from "next/link";
import { requireRole } from "@/lib/auth";

const LINKS = [
  { href: "/eleve", label: "Tableau de bord" },
  { href: "/eleve/cours", label: "Cours" },
  { href: "/eleve/reservation", label: "Réservation" },
  { href: "/eleve/progression", label: "Progression" },
];

export default async function EleveLayout({ children }: { children: React.ReactNode }) {
  await requireRole("ELEVE");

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
