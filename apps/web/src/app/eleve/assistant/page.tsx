import { isLlmConfigured } from "@/lib/theory-assistant";
import { PageHeader, Notice } from "@/components/ui";
import TheoryAssistant from "@/components/TheoryAssistant";

export default function AssistantPage() {
  const llm = isLlmConfigured();
  return (
    <div className="max-w-3xl space-y-6">
      <PageHeader
        title="Questions de théorie à l'IA instructeur"
        subtitle="Instruments, procédures, météo, navigation… Les réponses s'appuient uniquement sur les cours validés de l'académie."
      />
      {!llm && (
        <Notice tone="gray">
          Mode hors-ligne : aucune clé d&apos;API LLM n&apos;est configurée sur ce serveur, l&apos;assistant renvoie les passages de cours
          les plus pertinents. Avec <code>ANTHROPIC_API_KEY</code>, Claude rédige une réponse à partir de ces mêmes passages.
        </Notice>
      )}
      <TheoryAssistant />
    </div>
  );
}
