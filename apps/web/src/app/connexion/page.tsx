import Link from "next/link";
import AuthForm from "@/components/AuthForm";
import AuthShell from "@/components/AuthShell";
import { loginAction } from "@/actions/auth-actions";

export default function ConnexionPage() {
  return (
    <AuthShell kicker="Espace pilote" title="Bon retour à bord" subtitle="Connectez-vous pour reprendre votre formation.">
      <AuthForm
        action={loginAction}
        submitLabel="Se connecter"
        fields={[
          { name: "email", label: "E-mail", type: "email", autoComplete: "email" },
          { name: "password", label: "Mot de passe", type: "password", autoComplete: "current-password" },
        ]}
      />
      <p className="mt-6 text-center text-sm text-slate-400">
        Pas encore de compte ?{" "}
        <Link href="/inscription" className="font-semibold text-sky-400 hover:underline">
          Créer un compte élève
        </Link>
      </p>
      {process.env.NODE_ENV !== "production" && (
        <p className="mt-8 rounded-2xl border border-dashed border-slate-800 bg-slate-950/50 p-4 text-[11px] leading-relaxed text-slate-500">
          <span className="font-bold text-slate-400">Comptes de démonstration (dev)</span> : eleve2@, eleve@, instructeur@, admin@academie-pilotage.cg — mot de passe
          motdepasse123
        </p>
      )}
    </AuthShell>
  );
}
