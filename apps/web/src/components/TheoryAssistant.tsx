"use client";

import Link from "next/link";
import { useActionState } from "react";
import { askTheoryAction } from "@/actions/quiz-actions";

const EXAMPLES = [
  "Pourquoi un avion décroche-t-il ?",
  "À quoi servent les volets ?",
  "Comment se déroule un tour de piste ?",
  "Que m'indique l'anémomètre ?",
];

export default function TheoryAssistant() {
  const [state, formAction, pending] = useActionState(askTheoryAction, undefined);

  return (
    <div className="space-y-5">
      <form action={formAction} className="space-y-2">
        <label htmlFor="question" className="text-sm font-medium">
          Votre question
        </label>
        <textarea
          id="question"
          name="question"
          rows={3}
          required
          maxLength={500}
          defaultValue={state?.question}
          placeholder="Ex. : quelle est la vitesse de rotation au décollage ?"
          className="w-full rounded-xl border border-slate-800 bg-transparent p-3 text-sm outline-none focus:border-sky-500"
        />
        <div className="flex flex-wrap items-center gap-2">
          <button type="submit" disabled={pending} className="rounded-xl bg-sky-500 px-4 py-2 text-sm font-medium text-white hover:bg-sky-600 disabled:opacity-50">
            {pending ? "Recherche…" : "Demander"}
          </button>
          <span className="text-xs text-slate-400">Exemples :</span>
          {EXAMPLES.map((q) => (
            <button
              key={q}
              type="submit"
              name="example"
              value={q}
              formNoValidate
              className="rounded-full border border-slate-800 px-2.5 py-0.5 text-xs hover:bg-slate-800"
            >
              {q}
            </button>
          ))}
        </div>
      </form>

      {state?.error && <p className="rounded-xl bg-red-500/10 px-3 py-2 text-sm text-red-400">{state.error}</p>}

      {state?.result && (
        <div className="space-y-3 rounded-2xl border border-sky-500/30 bg-sky-500/5 p-4 text-sm">
          <p className="text-xs uppercase tracking-wide text-slate-400">
            {state.result.mode === "LLM" ? "Réponse de l'IA instructeur (ancrée sur les cours)" : "Passages de cours pertinents"}
          </p>
          <p className="whitespace-pre-line">{state.result.answer}</p>
          {state.result.sources.length > 0 && (
            <ol className="space-y-2">
              {state.result.sources.map((s, i) => (
                <li key={i} className="rounded-xl border border-slate-800 bg-slate-950/60 p-3">
                  <p className="text-xs font-medium">
                    [{i + 1}]{" "}
                    <Link href={`/eleve/cours/${s.slug}`} className="text-sky-400 hover:underline">
                      {s.title}
                    </Link>
                  </p>
                  <p className="mt-1 whitespace-pre-line text-slate-300">{s.excerpt}</p>
                </li>
              ))}
            </ol>
          )}
          <p className="text-xs text-slate-400">
            L&apos;IA instructeur ne remplace pas un instructeur qualifié ; en cas de doute, posez la question lors de votre prochain vol.
          </p>
        </div>
      )}
    </div>
  );
}
