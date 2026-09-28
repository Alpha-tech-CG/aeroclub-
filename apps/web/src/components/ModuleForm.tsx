import { saveModuleAction } from "@/actions/admin-actions";
import { btnPrimary, inputClass, labelClass } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import type { Module } from "@prisma/client";

const HELP = "Syntaxe : ## titre, ### sous-titre, - liste, **gras**, ![légende](https://…/schema.png) pour une image ou un schéma, @[titre](https://…/video.mp4) pour une vidéo, [lien](https://…).";

export default function ModuleForm({ module, nextOrder }: { module?: Module; nextOrder: number }) {
  return (
    <form action={saveModuleAction} className="space-y-4">
      {module && <input type="hidden" name="id" value={module.id} />}
      <div className="grid gap-3 sm:grid-cols-[1fr_160px_120px]">
        <label className="space-y-1">
          <span className={labelClass}>Titre</span>
          <input name="title" required defaultValue={module?.title} className={inputClass} />
        </label>
        <label className="space-y-1">
          <span className={labelClass}>Parcours</span>
          <select name="parcours" defaultValue={module?.parcours ?? "PPL_LAPL"} className={inputClass}>
            <option value="PPL_LAPL">PPL/LAPL</option>
            <option value="LIBRE">Module libre</option>
          </select>
        </label>
        <label className="space-y-1">
          <span className={labelClass}>Ordre</span>
          <input name="order" type="number" defaultValue={module?.order ?? nextOrder} className={inputClass} />
        </label>
      </div>
      <label className="block space-y-1">
        <span className={labelClass}>Description (résumé)</span>
        <input name="summary" required defaultValue={module?.summary} className={inputClass} />
      </label>
      <label className="block space-y-1">
        <span className={labelClass}>Objectif pédagogique</span>
        <input name="objective" defaultValue={module?.objective ?? ""} placeholder="Ex. : savoir expliquer les quatre forces" className={inputClass} />
      </label>
      <label className="block space-y-1">
        <span className={labelClass}>Contenu du cours</span>
        <textarea name="content" required rows={14} defaultValue={module?.content} className={`${inputClass} font-mono`} />
        <span className="text-xs text-black/50 dark:text-white/50">{HELP}</span>
      </label>
      <label className="block space-y-1">
        <span className={labelClass}>Fiche pédagogique (résumé imprimable / téléchargeable par l&apos;élève)</span>
        <textarea name="fiche" rows={8} defaultValue={module?.fiche ?? ""} className={`${inputClass} font-mono`} />
      </label>
      <SubmitButton className={btnPrimary}>Enregistrer le module</SubmitButton>
    </form>
  );
}
