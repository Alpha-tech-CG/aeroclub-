"use server";

import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { prisma } from "@/lib/prisma";
import { requireRole } from "@/lib/auth";

export async function addInstructorNoteAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");

  const flightId = String(formData.get("flightId"));
  const content = String(formData.get("content") ?? "").trim();
  if (!content) redirect(`/instructeur/vols/${flightId}`);

  await prisma.debriefNote.create({
    data: {
      flightId,
      authorType: "INSTRUCTEUR",
      authorId: instructor.id,
      content,
    },
  });

  revalidatePath(`/instructeur/vols/${flightId}`);
  redirect(`/instructeur/vols/${flightId}`);
}

export async function validateProgressionStepAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");

  const stepId = String(formData.get("stepId"));
  const flightId = String(formData.get("flightId"));

  const step = await prisma.progressionStep.findUnique({ where: { id: stepId } });
  if (step && step.status === "FAIT") {
    await prisma.progressionStep.update({
      where: { id: stepId },
      data: { status: "VALIDE_INSTRUCTEUR", validatedAt: new Date() },
    });
  }

  void instructor;
  revalidatePath(`/instructeur/vols/${flightId}`);
  redirect(`/instructeur/vols/${flightId}`);
}
