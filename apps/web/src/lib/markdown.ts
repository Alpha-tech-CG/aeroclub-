/**
 * Rendu Markdown minimal et sûr pour le contenu des modules de cours.
 *
 * Le contenu est toujours échappé avant transformation : seules les
 * balises que cette fonction génère elle-même peuvent apparaître dans le
 * HTML final, ce qui évite l'injection même si le texte source contient
 * des caractères `<`/`>`. Les URL d'images, de vidéos et de liens sont
 * limitées à http(s) et aux chemins relatifs du site.
 *
 * Syntaxe prise en charge : `## titre`, `### sous-titre`, `- liste`,
 * `**gras**`, `![légende](url)` (image ou schéma), `@[vidéo](url)`
 * (fichier .mp4/.webm, ou lien vers une vidéo externe), `[texte](url)`.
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
    const image = line.match(/^!\[([^\]]*)\]\(([^)\s]+)\)$/);
    const video = line.match(/^@\[([^\]]*)\]\(([^)\s]+)\)$/);

    if (line.startsWith("### ")) {
      flushList();
      htmlParts.push(`<h3 class="mt-4 mb-1 font-semibold">${inline(line.slice(4))}</h3>`);
    } else if (line.startsWith("## ")) {
      flushList();
      htmlParts.push(`<h2 class="mt-6 mb-2 text-lg font-semibold">${inline(line.slice(3))}</h2>`);
    } else if (image && safeUrl(image[2])) {
      flushList();
      htmlParts.push(
        `<figure class="my-3"><img src="${image[2]}" alt="${image[1]}" loading="lazy" class="max-w-full rounded-md border border-black/10" />${
          image[1] ? `<figcaption class="mt-1 text-xs opacity-60">${image[1]}</figcaption>` : ""
        }</figure>`
      );
    } else if (video && safeUrl(video[2])) {
      flushList();
      htmlParts.push(
        /\.(mp4|webm)(\?|$)/i.test(video[2])
          ? `<figure class="my-3"><video src="${video[2]}" controls preload="none" class="w-full rounded-md"></video><figcaption class="mt-1 text-xs opacity-60">${video[1]}</figcaption></figure>`
          : `<p><a href="${video[2]}" target="_blank" rel="noopener noreferrer" class="text-blue-600 underline">▶ ${video[1] || "Voir la vidéo"}</a></p>`
      );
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

function safeUrl(url: string) {
  return /^https?:\/\//i.test(url) || (url.startsWith("/") && !url.startsWith("//"));
}

function inline(text: string): string {
  return text
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (m, label: string, url: string) =>
      safeUrl(url) ? `<a href="${url}" class="text-blue-600 underline" target="_blank" rel="noopener noreferrer">${label}</a>` : m
    );
}

function escapeHtml(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}
