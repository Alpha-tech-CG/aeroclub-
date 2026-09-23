import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { addInstructorNoteAction, validateProgressionStepAction } from "@/actions/progression-actions";

const SEVERITY_COLOR: Record<string, string> = {
  DANGER: "border-red-500/30 bg-red-500/5 text-red-600",
  ATTENTION: "border-amber-500/30 bg-amber-500/5 text-amber-600",
  INFO: "border-blue-500/30 bg-blue-500/5 text-blue-600",
};

const STATUS_LABEL: Record<string, string> = {
  NON_COMMENCE: "Non commencé",
  EN_COURS: "En cours",
  FAIT: "QCM réussi — en attente de validation",
  VALIDE_INSTRUCTEUR: "Validé",
};

export default async function InstructorFlightPage({ params }: { params: Promise<{ flightId: string }> }) {
  const { flightId } = await params;

  const flight = await prisma.flight.findUnique({
    where: { id: flightId },
    include: {
      user: true,
      alerts: { orderBy: { t: "asc" } },
      debriefNotes: { orderBy: { createdAt: "asc" }, include: { author: true } },
      telemetry: { orderBy: { t: "asc" } },
    },
  });
  if (!flight) notFound();

  const progressionSteps = await prisma.progressionStep.findMany({
    where: { userId: flight!.userId },
    orderBy: { createdAt: "asc" },
  });

  const aiNote = flight!.debriefNotes.find((n) => n.authorType === "IA");
  const instructorNotes = flight!.debriefNotes.filter((n) => n.authorType === "INSTRUCTEUR");
  const durationS = flight!.telemetry.at(-1)?.t ?? 0;

  return (
    <div className="max-w-3xl space-y-8">
      <div>
        <h1 className="text-2xl font-bold">Vol de {flight!.user.name}</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          {flight!.aircraft} · {Math.round(durationS / 60)} min · {flight!.alerts.length} alerte(s)
        </p>
      </div>

      {aiNote && (
        <section className="space-y-2">
          <h2 className="font-semibold">Débriefing IA</h2>
          <div className="whitespace-pre-line rounded-lg border border-blue-500/30 bg-blue-500/5 p-4 text-sm">
            {aiNote.content}
          </div>
        </section>
      )}

      {flight!.alerts.length > 0 && (
        <section className="space-y-2">
          <h2 className="font-semibold">Alertes</h2>
          <div className="space-y-2">
            {flight!.alerts.map((a) => (
              <div key={a.id} className={`rounded-md border px-3 py-2 text-sm ${SEVERITY_COLOR[a.severity]}`}>
                <span className="font-mono text-xs opacity-70">
                  t+{Math.round(a.t)}s · {a.type}
                </span>
                <p>{a.message}</p>
              </div>
            ))}
          </div>
        </section>
      )}

      <section className="space-y-3">
        <h2 className="font-semibold">Vos notes</h2>
        {instructorNotes.map((n) => (
          <div key={n.id} className="rounded-md border border-black/10 p-3 text-sm dark:border-white/10">
            {n.content}
          </div>
        ))}
        <form action={addInstructorNoteAction} className="space-y-2">
          <input type="hidden" name="flightId" value={flight!.id} />
          <textarea
            name="content"
            required
            rows={4}
            placeholder="Ajouter une note de débriefing pour l'élève…"
            className="w-full rounded-md border border-black/10 bg-transparent p-3 text-sm outline-none focus:border-blue-600 dark:border-white/10"
          />
          <button
            type="submit"
            className="rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700"
          >
            Ajouter la note
          </button>
        </form>
      </section>

      <section className="space-y-3">
        <h2 className="font-semibold">Validation de progression</h2>
        <div className="space-y-2">
          {progressionSteps.map((step) => (
            <div
              key={step.id}
              className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10"
            >
              <span>{step.stepKey}</span>
              <div className="flex items-center gap-3">
                <span className="text-black/60 dark:text-white/60">{STATUS_LABEL[step.status]}</span>
                {step.status === "FAIT" && (
                  <form action={validateProgressionStepAction}>
                    <input type="hidden" name="stepId" value={step.id} />
                    <input type="hidden" name="flightId" value={flight!.id} />
                    <button
                      type="submit"
                      className="rounded-md bg-green-600 px-3 py-1 text-xs font-medium text-white hover:bg-green-700"
                    >
                      Valider
                    </button>
                  </form>
                )}
              </div>
            </div>
          ))}
          {progressionSteps.length === 0 && (
            <p className="text-sm text-black/60 dark:text-white/60">
              Cet élève n&apos;a pas encore réussi de QCM.
            </p>
          )}
        </div>
      </section>
    </div>
  );
}
