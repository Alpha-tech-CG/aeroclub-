/**
 * Rendu Markdown minimal et sûr pour le contenu des modules de cours.
 *
 * Le contenu est toujours échappé avant transformation : seules les
 * balises que cette fonction génère elle-même peuvent apparaître dans le
 * HTML final, ce qui évite l'injection même si le texte source contient
 * des caractères `<`/`>`.
 */
export function renderModuleMarkdown(source: string): string {
  const escaped = escapeHtml(source);
  const lines = escaped.split("\n");

  const htmlParts: string[] = [];
  let listBuffer: string[] = [];

  const flushList = () => {
    if (listBuffer.length > 0) {
      htmlParts.push(`<ul class="list-disc pl-5 space-y-1">${listBuffer.join("")}</ul>`);
      listBuffer = [];
    }
  };

  for (const rawLine of lines) {
    const line = rawLine.trim();

    if (line.startsWith("## ")) {
      flushList();
      htmlParts.push(`<h2 class="mt-6 mb-2 text-lg font-semibold">${inline(line.slice(3))}</h2>`);
    } else if (line.startsWith("- ")) {
      listBuffer.push(`<li>${inline(line.slice(2))}</li>`);
    } else if (line.length === 0) {
      flushList();
    } else {
      flushList();
      htmlParts.push(`<p class="leading-relaxed">${inline(line)}</p>`);
    }
  }
  flushList();

  return htmlParts.join("\n");
}

function inline(text: string): string {
  return text.replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>");
}

function escapeHtml(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}
