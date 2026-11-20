import Image from "next/image";
import Icon from "@/components/Icon";

/** Mise en page des pages de connexion / inscription : visuel cockpit à gauche, formulaire à droite. */
export default function AuthShell({ kicker, title, subtitle, children }: { kicker: string; title: string; subtitle: string; children: React.ReactNode }) {
  return (
    <div className="mx-auto max-w-6xl px-4 py-8 sm:px-6 lg:py-12">
      <div className="grid overflow-hidden rounded-[2rem] border border-slate-800 bg-[#0B132B] shadow-2xl lg:grid-cols-2">
        <div className="relative hidden min-h-[34rem] lg:block">
          <Image src="/images/cockpit.jpeg" alt="" fill priority sizes="50vw" className="object-cover" />
          <div className="absolute inset-0 bg-gradient-to-t from-[#030712] via-[#030712]/40 to-transparent" />
          <div className="absolute inset-x-0 bottom-0 space-y-4 p-8">
            <span className="inline-flex items-center gap-2 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 font-mono text-[11px] text-emerald-300 backdrop-blur-md">
              <span className="size-2 animate-pulse rounded-full bg-emerald-400" /> SIMULATEUR EN LIGNE · FCBB
            </span>
            <p className="max-w-sm text-2xl font-extrabold leading-tight text-white">Votre cockpit, où que vous soyez.</p>
            <ul className="space-y-2 text-sm text-slate-200">
              {[
                ["book-2-bold", "Théorie PPL(A) et QCM, même en 3G"],
                ["plain-bold", "Diam's PI 01 streamé depuis nos serveurs GPU"],
                ["magic-stick-3-bold", "IA instructeur et débriefing après chaque vol"],
              ].map(([icon, text]) => (
                <li key={text} className="flex items-center gap-2.5">
                  <Icon name={icon as "book-2-bold"} className="text-sky-400" /> {text}
                </li>
              ))}
            </ul>
          </div>
        </div>
        <div className="flex flex-col justify-center p-6 sm:p-10">
          <p className="mb-1 text-xs font-semibold text-sky-400">{kicker}</p>
          <h1 className="text-2xl font-extrabold tracking-tight text-white sm:text-3xl">{title}</h1>
          <p className="mb-7 mt-1 text-sm text-slate-400">{subtitle}</p>
          {children}
        </div>
      </div>
    </div>
  );
}
