"use client";

import { useFormStatus } from "react-dom";

/** Bouton d'envoi avec état « en cours » et confirmation optionnelle. */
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
      onClick={(event) => {
        if (confirm && !window.confirm(confirm)) event.preventDefault();
      }}
    >
      {pending ? pendingLabel : children}
    </button>
  );
}

export function PrintButton({ label = "Imprimer / exporter en PDF" }: { label?: string }) {
  return (
    <button
      type="button"
      onClick={() => window.print()}
      className="inline-flex items-center gap-2 rounded-lg border border-[#282f38] bg-[#1a1e24] px-4 py-2.5 text-sm font-medium text-slate-200 transition-colors hover:bg-[#222830]"
    >
      {label}
    </button>
  );
}
