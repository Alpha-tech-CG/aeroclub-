import { prisma } from "@/lib/prisma";
import { refreshPendingPayment } from "@/lib/payments/settle";
import { logActivity } from "@/lib/activity";

/**
 * Webhook des opérateurs mobile money (MTN MoMo : PUT/POST, Airtel : POST).
 *
 * Le contenu reçu n'est jamais cru sur parole : on n'en retient que la référence
 * de la transaction, puis on interroge l'opérateur (API authentifiée) pour
 * connaître le statut réel avant de valider la réservation.
 */
async function handle(request: Request, operateur: string) {
  let body: Record<string, unknown> = {};
  try {
    body = await request.json();
  } catch {
    return Response.json({ ok: false }, { status: 400 });
  }

  // MTN : { externalId, financialTransactionId, status… } — Airtel : { transaction: { id, status_code… } }
  const transaction = body.transaction as { id?: string } | undefined;
  const reference = operateur === "mtn" ? String(body.externalId ?? body.referenceId ?? "") : String(transaction?.id ?? "");
  if (!reference) return Response.json({ ok: false }, { status: 400 });

  const payment = await prisma.payment.findFirst({ where: { reference } });
  if (!payment) {
    await logActivity({ category: "PAIEMENT", action: "webhook_reference_inconnue", level: "WARN", detail: `${operateur} : ${reference.slice(0, 40)}` });
    return Response.json({ ok: true });
  }
  await refreshPendingPayment(payment.id);
  return Response.json({ ok: true });
}

export async function POST(request: Request, { params }: { params: Promise<{ operateur: string }> }) {
  const { operateur } = await params;
  if (operateur !== "mtn" && operateur !== "airtel") return Response.json({ ok: false }, { status: 404 });
  return handle(request, operateur);
}

export async function PUT(request: Request, { params }: { params: Promise<{ operateur: string }> }) {
  const { operateur } = await params;
  if (operateur !== "mtn") return Response.json({ ok: false }, { status: 404 });
  return handle(request, operateur);
}
