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
          className="w-full rounded-md border border-black/10 bg-transparent p-3 text-sm outline-none focus:border-blue-600 dark:border-white/10"
        />
        <div className="flex flex-wrap items-center gap-2">
          <button type="submit" disabled={pending} className="rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700 disabled:opacity-50">
            {pending ? "Recherche…" : "Demander"}
          </button>
          <span className="text-xs text-black/50 dark:text-white/50">Exemples :</span>
          {EXAMPLES.map((q) => (
            <button
              key={q}
              type="submit"
              name="example"
              value={q}
              formNoValidate
              className="rounded-full border border-black/10 px-2.5 py-0.5 text-xs hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10"
            >
              {q}
            </button>
          ))}
        </div>
      </form>

      {state?.error && <p className="rounded-md bg-red-500/10 px-3 py-2 text-sm text-red-600">{state.error}</p>}

      {state?.result && (
        <div className="space-y-3 rounded-lg border border-blue-500/30 bg-blue-500/5 p-4 text-sm">
          <p className="text-xs uppercase tracking-wide text-black/50 dark:text-white/50">
            {state.result.mode === "LLM" ? "Réponse de l'IA instructeur (ancrée sur les cours)" : "Passages de cours pertinents"}
          </p>
          <p className="whitespace-pre-line">{state.result.answer}</p>
          {state.result.sources.length > 0 && (
            <ol className="space-y-2">
              {state.result.sources.map((s, i) => (
                <li key={i} className="rounded-md border border-black/10 bg-white/60 p-3 dark:border-white/10 dark:bg-black/20">
                  <p className="text-xs font-medium">
                    [{i + 1}]{" "}
                    <Link href={`/eleve/cours/${s.slug}`} className="text-blue-600 hover:underline">
                      {s.title}
                    </Link>
                  </p>
                  <p className="mt-1 whitespace-pre-line text-black/70 dark:text-white/70">{s.excerpt}</p>
                </li>
              ))}
            </ol>
          )}
          <p className="text-xs text-black/50 dark:text-white/50">
            L&apos;IA instructeur ne remplace pas un instructeur qualifié ; en cas de doute, posez la question lors de votre prochain vol.
          </p>
        </div>
      )}
    </div>
  );
}
