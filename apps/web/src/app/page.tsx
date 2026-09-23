import Link from "next/link";

const MODULES = [
  "Principes du vol",
  "Instruments de base",
  "Effets primaires des commandes",
  "Circuit d'aérodrome",
  "Décollage et atterrissage",
];

export default function HomePage() {
  return (
    <div className="mx-auto max-w-5xl px-4 py-12 space-y-16">
      <section className="space-y-6 text-center">
        <p className="text-sm font-medium text-blue-600">Brazzaville · Afrique centrale francophone</p>
        <h1 className="text-4xl font-bold tracking-tight sm:text-5xl">
          Apprenez à piloter, depuis votre navigateur
        </h1>
        <p className="mx-auto max-w-2xl text-lg text-black/70 dark:text-white/70">
          Un simulateur de vol ultra réaliste tourne sur nos serveurs et s&apos;affiche en streaming chez vous.
          Théorie, vol pratique et suivi pédagogique au même endroit — pas besoin d&apos;aéroclub ni de PC puissant.
        </p>
        <div className="flex justify-center gap-3">
          <Link
            href="/inscription"
            className="rounded-md bg-blue-600 px-5 py-2.5 text-white hover:bg-blue-700"
          >
            Commencer gratuitement
          </Link>
          <Link
            href="/connexion"
            className="rounded-md border border-black/10 px-5 py-2.5 hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10"
          >
            J&apos;ai déjà un compte
          </Link>
        </div>
      </section>

      <section className="grid gap-6 sm:grid-cols-3">
        <div className="rounded-lg border border-black/10 p-5 dark:border-white/10">
          <h2 className="font-semibold">Cours et QCM</h2>
          <p className="mt-2 text-sm text-black/70 dark:text-white/70">
            Des modules de théorie PPL/LAPL pensés pour fonctionner en 3G/4G, même sur téléphone d&apos;entrée de
            gamme.
          </p>
        </div>
        <div className="rounded-lg border border-black/10 p-5 dark:border-white/10">
          <h2 className="font-semibold">Vol en simulateur streamé</h2>
          <p className="mt-2 text-sm text-black/70 dark:text-white/70">
            Cessna 172 sur FlightGear, streamé depuis nos serveurs GPU. Joystick, clavier ou inclinaison du
            téléphone.
          </p>
        </div>
        <div className="rounded-lg border border-black/10 p-5 dark:border-white/10">
          <h2 className="font-semibold">IA instructeur</h2>
          <p className="mt-2 text-sm text-black/70 dark:text-white/70">
            Alertes en temps réel, débriefing après chaque vol, fiche de progression validée par un instructeur
            humain.
          </p>
        </div>
      </section>

      <section className="space-y-4">
        <h2 className="text-xl font-semibold">Programme du MVP</h2>
        <ol className="grid gap-2 sm:grid-cols-2">
          {MODULES.map((m, i) => (
            <li
              key={m}
              className="flex items-center gap-3 rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10"
            >
              <span className="flex h-6 w-6 items-center justify-center rounded-full bg-blue-600 text-xs font-semibold text-white">
                {i + 1}
              </span>
              {m}
            </li>
          ))}
        </ol>
      </section>

      <section className="rounded-lg border border-amber-500/30 bg-amber-500/5 p-5 text-sm text-black/70 dark:text-white/70">
        <p>
          <strong>Positionnement réglementaire :</strong> cette plateforme est une préparation au pilotage, pas une
          formation officielle. Les heures de simulateur ne comptent pas pour une licence PPL/LAPL. L&apos;IA
          instructeur ne valide aucune progression officielle ; seul un instructeur humain qualifié le peut.
        </p>
      </section>
    </div>
  );
}
