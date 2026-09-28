import { saveSettingsAction } from "@/actions/admin-actions";
import { getSetting, type SettingsSection } from "@/lib/settings";
import { btnPrimary, inputClass } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

export type FieldSpec =
  | { key: string; label: string; type: "number"; suffix?: string; help?: string }
  | { key: string; label: string; type: "boolean"; help?: string }
  | { key: string; label: string; type: "text"; help?: string; placeholder?: string }
  | { key: string; label: string; type: "select"; options: Array<[string, string]>; help?: string }
  | { key: string; label: string; type: "list"; help?: string }
  | { key: string; label: string; type: "map-boolean" | "map-number"; itemLabels: Record<string, string>; help?: string };

/**
 * Formulaire de paramètres générique : lit la section en base et poste vers
 * `saveSettingsAction`, qui convertit chaque champ selon le type de la valeur
 * par défaut (lib/settings.ts).
 */
export default async function SettingsForm({ section, fields, back }: { section: SettingsSection; fields: FieldSpec[]; back?: string }) {
  const values = (await getSetting(section)) as Record<string, unknown>;

  return (
    <form action={saveSettingsAction} className="space-y-3 rounded-lg border border-black/10 p-4 text-sm dark:border-white/10">
      <input type="hidden" name="section" value={section} />
      {back && <input type="hidden" name="back" value={back} />}
      {fields.map((f) => {
        const v = values[f.key];
        return (
          <div key={f.key} className="space-y-1">
            {f.type === "boolean" ? (
              <label className="flex items-center gap-2">
                <input type="checkbox" name={f.key} defaultChecked={Boolean(v)} /> {f.label}
              </label>
            ) : f.type === "map-boolean" || f.type === "map-number" ? (
              <fieldset>
                <legend className="font-medium">{f.label}</legend>
                <div className="mt-1 flex flex-wrap gap-3">
                  {Object.entries(f.itemLabels).map(([k, label]) => {
                    const item = (v as Record<string, unknown>)?.[k];
                    return f.type === "map-boolean" ? (
                      <label key={k} className="flex items-center gap-1">
                        <input type="checkbox" name={`${f.key}.${k}`} defaultChecked={Boolean(item)} /> {label}
                      </label>
                    ) : (
                      <label key={k} className="flex items-center gap-1">
                        {label}
                        <input type="number" min={0} step="any" name={`${f.key}.${k}`} defaultValue={Number(item ?? 0)} className="w-16 rounded border border-black/10 bg-transparent px-1 py-0.5 dark:border-white/10" />
                      </label>
                    );
                  })}
                </div>
              </fieldset>
            ) : (
              <label className="block space-y-1">
                <span className="font-medium">{f.label}</span>
                <span className="flex items-center gap-2">
                  {f.type === "select" ? (
                    <select name={f.key} defaultValue={String(v)} className={inputClass}>
                      {f.options.map(([val, label]) => (
                        <option key={val} value={val}>
                          {label}
                        </option>
                      ))}
                    </select>
                  ) : (
                    <input
                      name={f.key}
                      type={f.type === "number" ? "number" : "text"}
                      min={f.type === "number" ? 0 : undefined}
                      step={f.type === "number" ? "any" : undefined}
                      defaultValue={Array.isArray(v) ? v.join(", ") : String(v ?? "")}
                      placeholder={f.type === "text" ? f.placeholder : undefined}
                      className={inputClass}
                    />
                  )}
                  {f.type === "number" && f.suffix && <span className="whitespace-nowrap text-xs">{f.suffix}</span>}
                </span>
              </label>
            )}
            {f.help && <p className="text-xs text-black/50 dark:text-white/50">{f.help}</p>}
          </div>
        );
      })}
      <SubmitButton className={btnPrimary}>Enregistrer</SubmitButton>
    </form>
  );
}
