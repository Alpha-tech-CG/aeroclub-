import Link from "next/link";
import AuthForm from "@/components/AuthForm";
import { loginAction } from "@/actions/auth-actions";

export default function ConnexionPage() {
  return (
    <div className="mx-auto max-w-sm px-4 py-16">
      <h1 className="mb-6 text-2xl font-bold">Connexion</h1>
      <AuthForm
        action={loginAction}
        submitLabel="Se connecter"
        fields={[
          { name: "email", label: "Email", type: "email", autoComplete: "email" },
          { name: "password", label: "Mot de passe", type: "password", autoComplete: "current-password" },
        ]}
      />
      <p className="mt-4 text-sm text-black/60 dark:text-white/60">
        Pas encore de compte ?{" "}
        <Link href="/inscription" className="text-blue-600 hover:underline">
          Inscrivez-vous
        </Link>
      </p>
      <p className="mt-6 rounded-md bg-black/5 p-3 text-xs text-black/60 dark:bg-white/5 dark:text-white/60">
        Comptes de démonstration : admin@academie-pilotage.cg · instructeur@academie-pilotage.cg ·
        eleve@academie-pilotage.cg — mot de passe : motdepasse123
      </p>
    </div>
  );
}
