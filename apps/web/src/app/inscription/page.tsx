import Link from "next/link";
import AuthForm from "@/components/AuthForm";
import AuthShell from "@/components/AuthShell";
import { registerAction } from "@/actions/auth-actions";

export default function InscriptionPage() {
  return (
    <AuthShell kicker="Nouvel élève pilote" title="Créez votre compte" subtitle="Accès immédiat aux cours de théorie ; réservez votre premier vol quand vous êtes prêt.">
      <AuthForm
        action={registerAction}
        submitLabel="Créer mon compte"
        fields={[
          { name: "name", label: "Nom complet", type: "text", autoComplete: "name" },
          { name: "email", label: "E-mail", type: "email", autoComplete: "email" },
          { name: "password", label: "Mot de passe (8 caractères min.)", type: "password", autoComplete: "new-password" },
        ]}
      />
      <p className="mt-6 text-center text-sm text-slate-400">
        Déjà un compte ?{" "}
        <Link href="/connexion" className="font-semibold text-sky-400 hover:underline">
          Connectez-vous
        </Link>
      </p>
    </AuthShell>
  );
}
