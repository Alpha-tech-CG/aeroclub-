"use client";

import { useActionState } from "react";
import { resetPasswordAction } from "@/actions/admin-actions";

/** Réinitialisation : le mot de passe provisoire n'est affiché qu'une fois, jamais stocké en clair ni mis dans l'URL. */
export default function ResetPasswordForm({ userId }: { userId: string }) {
  const [state, action, pending] = useActionState(resetPasswordAction, undefined);
  return (
    <form
      action={action}
      className="space-y-2"
      onSubmit={(e) => {
        if (!window.confirm("Générer un nouveau mot de passe provisoire ? L'ancien ne fonctionnera plus.")) e.preventDefault();
      }}
    >
      <input type="hidden" name="userId" value={userId} />
      <button disabled={pending} className="rounded-md border border-black/10 px-4 py-2 text-sm hover:bg-black/5 disabled:opacity-50 dark:border-white/10 dark:hover:bg-white/10">
        {pending ? "Génération…" : "Réinitialiser le mot de passe"}
      </button>
      {state?.password && (
        <p className="rounded-md bg-green-500/10 p-3 text-sm">
          Mot de passe provisoire : <code className="font-mono font-semibold">{state.password}</code>
          <br />
          <span className="text-xs">Communiquez-le à l&apos;utilisateur par un canal sûr ; il ne sera plus affiché.</span>
        </p>
      )}
      {state?.error && <p className="text-sm text-red-600">{state.error}</p>}
    </form>
  );
}
