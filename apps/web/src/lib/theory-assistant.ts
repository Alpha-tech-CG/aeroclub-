import "server-only";
import Anthropic from "@anthropic-ai/sdk";
import { prisma } from "@/lib/prisma";

/**
 * IA instructeur — réponses aux questions de théorie de l'élève.
 *
 * 1. Recherche (RAG simple) : les modules de cours validés de l'académie
 *    sont découpés en passages, notés par mots-clés, les meilleurs passages
 *    servent de contexte.
 * 2. Si une clé ANTHROPIC_API_KEY est configurée, Claude rédige la réponse
 *    en s'appuyant UNIQUEMENT sur ces passages (CONTEXTE_ARCHITECTURE.md §6 :
 *    réponses ancrées dans les contenus validés). Sinon, la réponse est
 *    extractive : les passages pertinents sont renvoyés tels quels.
 *
 * Hors vol uniquement : le LLM ne prend jamais de décision en temps réel.
 */

const MODEL = "claude-opus-5";

export type TheorySource = { slug: string; title: string; excerpt: string };
export type TheoryAnswer = { answer: string; sources: TheorySource[]; mode: "LLM" | "EXTRACTIF" };

const STOPWORDS = new Set(
  "le la les un une des de du d l et ou a au aux en dans sur pour par avec sans est sont que qui quoi quel quelle quels quelles comment pourquoi quand ce cet cette ces se sa son ses il elle on nous vous ils elles je tu me te y ne pas plus faut faire fait avion".split(" ")
);

function normalize(text: string) {
  return text
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9 ]+/g, " ");
}

function tokens(text: string) {
  return normalize(text)
    .split(/\s+/)
    .filter((w) => w.length > 2 && !STOPWORDS.has(w))
    // Radicalisation légère : « décroche », « décrochage », « décrocher » → « decroc »
    .map((w) => (w.endsWith("s") && w.length > 4 ? w.slice(0, -1) : w).slice(0, 6));
}

export async function searchCourseContent(question: string, limit = 4): Promise<TheorySource[]> {
  const modules = await prisma.module.findMany({ where: { archived: false } });
  const queryTokens = new Set(tokens(question));
  if (queryTokens.size === 0) return [];

  const scored: Array<TheorySource & { score: number }> = [];
  for (const mod of modules) {
    const chunks = `${mod.content}\n\n${mod.fiche ?? ""}`.split(/\n\s*\n/).filter((c) => c.trim().length > 40);
    const titleTokens = new Set(tokens(mod.title));
    for (const chunk of chunks) {
      const chunkTokens = tokens(chunk);
      let score = 0;
      for (const t of chunkTokens) if (queryTokens.has(t)) score += 1;
      for (const t of queryTokens) if (titleTokens.has(t)) score += 2;
      if (score > 0) {
        scored.push({
          slug: mod.slug,
          title: mod.title,
          excerpt: chunk.replace(/\*\*/g, "").replace(/^## /gm, "").trim(),
          score: score / Math.sqrt(chunkTokens.length + 5),
        });
      }
    }
  }
  return scored
    .sort((a, b) => b.score - a.score)
    .slice(0, limit)
    .map(({ slug, title, excerpt }) => ({ slug, title, excerpt }));
}

export function isLlmConfigured() {
  return Boolean(process.env.ANTHROPIC_API_KEY);
}

export async function answerTheoryQuestion(question: string): Promise<TheoryAnswer> {
  const sources = await searchCourseContent(question);

  if (sources.length === 0) {
    return {
      answer:
        "Je n'ai trouvé aucun passage des cours de l'académie qui réponde à cette question. Reformulez-la avec d'autres mots, ou posez-la à votre instructeur lors du prochain vol.",
      sources: [],
      mode: "EXTRACTIF",
    };
  }

  if (!isLlmConfigured()) {
    return {
      answer: "Voici les passages des cours de l'académie qui répondent le mieux à votre question :",
      sources,
      mode: "EXTRACTIF",
    };
  }

  try {
    const client = new Anthropic();
    const context = sources.map((s, i) => `[${i + 1}] Module « ${s.title} »\n${s.excerpt}`).join("\n\n");
    const response = await client.beta.messages.create({
      model: MODEL,
      max_tokens: 2000,
      betas: ["server-side-fallback-2026-07-01"],
      fallbacks: "default",
      output_config: { effort: "low" },
      system:
        "Tu es l'IA instructeur de l'Académie de Pilotage Virtuelle (Brazzaville), qui prépare des élèves débutants au pilotage sur le Diam's PI 01 (avion école de la marque Diam's). Réponds en français, simplement, en 150 mots maximum. Appuie-toi uniquement sur les extraits de cours fournis et cite-les par leur numéro entre crochets. Si les extraits ne suffisent pas pour répondre, dis-le et conseille d'en parler à l'instructeur. Rappelle si utile que la plateforme est une préparation au pilotage, pas une formation certifiée.",
      messages: [{ role: "user", content: `Extraits de cours :\n\n${context}\n\nQuestion de l'élève : ${question}` }],
    });

    if (response.stop_reason === "refusal") {
      return { answer: "Je ne peux pas répondre à cette question. Voici les passages de cours les plus proches :", sources, mode: "EXTRACTIF" };
    }
    const text = response.content
      .map((b) => (b.type === "text" ? b.text : ""))
      .join("")
      .trim();
    return { answer: text || "Réponse vide.", sources, mode: "LLM" };
  } catch (error) {
    console.error("Assistant théorie : appel LLM impossible, repli extractif", error);
    return {
      answer: "L'assistant IA est momentanément indisponible. Voici les passages des cours qui répondent le mieux :",
      sources,
      mode: "EXTRACTIF",
    };
  }
}
