import Link from "next/link";
import AuthForm from "@/components/AuthForm";
import { registerAction } from "@/actions/auth-actions";

export default function InscriptionPage() {
  return (
    <div className="mx-auto max-w-sm px-4 py-16">
      <h1 className="mb-6 text-2xl font-bold">Créer un compte élève</h1>
      <AuthForm
        action={registerAction}
        submitLabel="Créer mon compte"
        fields={[
          { name: "name", label: "Nom complet", type: "text", autoComplete: "name" },
          { name: "email", label: "Email", type: "email", autoComplete: "email" },
          { name: "password", label: "Mot de passe (8 caractères min.)", type: "password", autoComplete: "new-password" },
        ]}
      />
      <p className="mt-4 text-sm text-black/60 dark:text-white/60">
        Déjà un compte ?{" "}
        <Link href="/connexion" className="text-blue-600 hover:underline">
          Connectez-vous
        </Link>
      </p>
    </div>
  );
}
