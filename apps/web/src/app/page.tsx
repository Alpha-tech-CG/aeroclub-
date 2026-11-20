import Image from "next/image";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getCurrentUser, homeForRole } from "@/lib/auth";
import Icon, { type IconName } from "@/components/Icon";

const FEATURES: Array<{ icon: IconName; title: string; text: string; tone: string }> = [
  {
    icon: "book-2-bold",
    title: "Cours et QCM",
    text: "Cours courts, fiches de révision et QCM.",
    tone: "border-teal-400/20 bg-teal-400/10 text-teal-300",
  },
  {
    icon: "plain-bold",
    title: "Simulateur streamé",
    text: "Entraînez-vous dans un Diam's PI 01 depuis votre navigateur.",
    tone: "border-teal-400/20 bg-teal-400/10 text-teal-300",
  },
  {
    icon: "magic-stick-3-bold",
    title: "IA instructeur",
    text: "Suivez vos progrès et recevez un retour après le vol.",
    tone: "border-teal-400/20 bg-teal-400/10 text-teal-300",
  },
];

export default async function HomePage() {
  const user = await getCurrentUser();
  if (user) redirect(homeForRole(user.role));

  return (
    <div className="mx-auto max-w-6xl space-y-10 px-4 pb-12 pt-8 sm:px-6 lg:px-8">
      {/* Héros */}
      <section className="relative overflow-hidden rounded-2xl border border-[#282f38]">
        <Image src="/images/cockpit.jpeg" alt="" fill priority sizes="100vw" className="object-cover" />
        <div className="absolute inset-0 bg-gradient-to-r from-[#12151a] via-[#12151a]/90 to-[#12151a]/35" />
        <div className="relative max-w-2xl space-y-5 px-6 py-12 sm:px-10 sm:py-16">
          <span className="inline-flex items-center rounded-md bg-[#00d0bf]/10 px-2.5 py-1 text-xs font-medium text-teal-300">
            Brazzaville · Maya-Maya
          </span>
          <h1 className="text-4xl font-bold leading-tight tracking-tight text-white sm:text-5xl">
            Apprenez à piloter,
            <span className="block text-teal-300">depuis votre navigateur.</span>
          </h1>
          <p className="max-w-lg text-base leading-relaxed text-slate-300">
            Apprenez les bases, entraînez-vous sur simulateur et suivez votre progression avec un instructeur.
          </p>
          <div className="flex flex-wrap gap-3">
            <Link
              href="/inscription"
              className="inline-flex items-center gap-2 rounded-lg bg-[#00d0bf] px-5 py-3 text-sm font-semibold text-[#06231f] transition-colors hover:bg-[#00b8a8]"
            >
              Commencer
            </Link>
            <Link
              href="/connexion"
              className="inline-flex items-center rounded-lg border border-[#3a4454] px-5 py-3 text-sm font-medium text-slate-200 transition-colors hover:bg-white/5"
            >
              J&apos;ai déjà un compte
            </Link>
          </div>
        </div>
      </section>

      {/* Atouts */}
      <section className="grid gap-3 md:grid-cols-3">
        {FEATURES.map((f) => (
          <div key={f.title} className="flex items-start gap-3 rounded-xl border border-[#282f38] bg-[#1a1e24] p-4">
            <span className={`flex size-9 shrink-0 items-center justify-center rounded-lg border ${f.tone}`}>
              <Icon name={f.icon} size={19} />
            </span>
            <div>
              <h2 className="text-sm font-semibold text-white">{f.title}</h2>
              <p className="mt-1 text-sm leading-relaxed text-slate-400">{f.text}</p>
            </div>
          </div>
        ))}
      </section>

      <section className="rounded-xl border border-[#282f38] bg-[#1a1e24] p-5 sm:p-6">
        <h2 className="text-lg font-semibold text-white">Un parcours simple</h2>
        <ol className="mt-4 grid gap-4 text-sm sm:grid-cols-3">
          {[
            ["01", "Apprendre", "Cours et QCM pour acquérir les bases."],
            ["02", "S'entraîner", "Réservez un vol sur simulateur."],
            ["03", "Progresser", "Consultez le débriefing avec votre instructeur."],
          ].map(([number, title, description]) => (
            <li key={number} className="flex gap-3">
              <span className="font-mono text-xs text-teal-300">{number}</span>
              <span>
                <strong className="block font-medium text-slate-100">{title}</strong>
                <span className="mt-1 block leading-relaxed text-slate-400">{description}</span>
              </span>
            </li>
          ))}
        </ol>
      </section>

      <p className="text-xs leading-relaxed text-slate-500">
        Cette plateforme prépare au pilotage mais ne constitue pas une formation certifiée. Les heures sur simulateur ne comptent pas pour une licence PPL/LAPL.
      </p>
    </div>
  );
}
