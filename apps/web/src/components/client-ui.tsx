"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useFormStatus } from "react-dom";

/** Bouton d'envoi avec état « en cours » et confirmation optionnelle (suppressions, actions irréversibles). */
export function SubmitButton({
  children,
  className,
  confirm,
  pendingLabel = "Veuillez patienter…",
  name,
  value,
}: {
  children: React.ReactNode;
  className?: string;
  confirm?: string;
  pendingLabel?: string;
  name?: string;
  value?: string;
}) {
  const { pending } = useFormStatus();
  return (
    <button
      type="submit"
      name={name}
      value={value}
      disabled={pending}
      className={className}
      onClick={(e) => {
        if (confirm && !window.confirm(confirm)) e.preventDefault();
      }}
    >
      {pending ? pendingLabel : children}
    </button>
  );
}

/** Navigation secondaire d'un espace (élève / instructeur / admin), lien actif mis en évidence. */
export function SectionNav({ links }: { links: Array<{ href: string; label: string }> }) {
  const pathname = usePathname();
  // Le premier lien (accueil de l'espace) n'est actif que sur sa page exacte
  const active = links
    .filter((l, i) => pathname === l.href || (i > 0 && pathname.startsWith(l.href + "/")))
    .sort((a, b) => b.href.length - a.href.length)[0];
  return (
    <nav className="mb-8 flex gap-1 overflow-x-auto border-b border-black/10 pb-2 text-sm dark:border-white/10 print:hidden">
      {links.map((l) => (
        <Link
          key={l.href}
          href={l.href}
          className={`whitespace-nowrap rounded-md px-3 py-1.5 ${
            active?.href === l.href ? "bg-blue-600 text-white" : "hover:bg-black/5 dark:hover:bg-white/10"
          }`}
        >
          {l.label}
        </Link>
      ))}
    </nav>
  );
}

export function PrintButton({ label = "Imprimer / exporter en PDF" }: { label?: string }) {
  return (
    <button
      type="button"
      onClick={() => window.print()}
      className="rounded-md border border-black/10 px-4 py-2 text-sm hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10"
    >
      {label}
    </button>
  );
}
