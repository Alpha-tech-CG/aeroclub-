"use client";

import { useEffect } from "react";
import { useRouter } from "next/navigation";
import { checkPaymentAction } from "@/actions/booking-actions";

/** Paiement mobile money en attente de validation sur le téléphone de l'élève : suivi toutes les 4 s. */
export default function PaymentPending({ bookingId, method }: { bookingId: string; method: string }) {
  const router = useRouter();
  useEffect(() => {
    let stop = false;
    const tick = async () => {
      try {
        const res = await checkPaymentAction(bookingId);
        if (stop) return;
        if (res.status !== "EN_ATTENTE") {
          router.replace(`/eleve/reservation/${bookingId}?${res.status === "REUSSI" ? "ok=paiement_confirme" : "erreur=paiement_refuse"}`);
          router.refresh();
          return;
        }
      } catch {
        // réseau instable : on réessaie
      }
      if (!stop) setTimeout(tick, 4000);
    };
    const id = setTimeout(tick, 3000);
    return () => {
      stop = true;
      clearTimeout(id);
    };
  }, [bookingId, router]);

  return (
    <div className="flex items-center gap-3 rounded-2xl border border-amber-500/30 bg-amber-500/5 p-4 text-sm">
      <div className="h-6 w-6 shrink-0 animate-spin rounded-full border-2 border-amber-500 border-t-transparent" />
      <p>
        Demande de paiement envoyée : validez-la sur votre téléphone ({method === "AIRTEL_MONEY" ? "Airtel Money" : "MTN MoMo"}, code secret). Cette page se met à
        jour automatiquement.
      </p>
    </div>
  );
}
