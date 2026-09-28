import { validateSkillAction } from "@/actions/instructor-actions";
import type { StudentProgress } from "@/lib/progress";
import { fmtDate } from "@/lib/format";
import { skillLabel } from "@/lib/referentiel";
import { Badge, btnSmall } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

/** Validation / invalidation des étapes clés d'un élève par un instructeur humain. */
export default function SkillPanel({
  studentId,
  skills,
  back,
  flightId,
}: {
  studentId: string;
  skills: StudentProgress["skills"];
  back: string;
  flightId?: string;
}) {
  return (
    <div className="space-y-2">
      {skills.map((s) => (
        <form
          key={s.key}
          action={validateSkillAction}
          className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-black/10 px-3 py-2 text-sm dark:border-white/10"
        >
          <input type="hidden" name="studentId" value={studentId} />
          <input type="hidden" name="skillKey" value={s.key} />
          <input type="hidden" name="back" value={back} />
          {flightId && <input type="hidden" name="flightId" value={flightId} />}
          <span className="min-w-48">
            {skillLabel(s.key)}{" "}
            {s.latest ? (
              <Badge tone={s.latest.validated ? "green" : "amber"}>
                {s.latest.validated ? "Validée" : "À retravailler"} · {fmtDate.format(s.latest.createdAt)}
              </Badge>
            ) : (
              <Badge>Non évaluée</Badge>
            )}
          </span>
          <span className="flex flex-1 flex-wrap items-center justify-end gap-2">
            <input
              name="comment"
              placeholder="Commentaire (facultatif)"
              className="min-w-40 flex-1 rounded-md border border-black/10 bg-transparent px-2 py-1 text-xs dark:border-white/10"
            />
            <SubmitButton name="validated" value="1" className={`${btnSmall} border-green-600 text-green-700 dark:text-green-300`}>
              Valider
            </SubmitButton>
            <SubmitButton name="validated" value="0" className={btnSmall}>
              Invalider
            </SubmitButton>
          </span>
        </form>
      ))}
    </div>
  );
}
