import { getCurrentUser } from "@/lib/auth";
import { studentProgress } from "@/lib/progress";
import { getSetting } from "@/lib/settings";
import StudentRadarGraph from "@/components/StudentRadarGraph";

export const metadata = { title: "Holy Graph — APV Flight Academy" };

export default async function StudentHolyGraphPage() {
  const user = (await getCurrentUser())!;
  const [progress, { ordreStrict }] = await Promise.all([studentProgress(user.id), getSetting("qcm")]);
  const modules = progress.modules.filter((module) => module.parcours === "PPL_LAPL");
  const lockedSlugs = new Set<string>();
  let previousModuleLocked = false;

  for (const courseModule of modules) {
    if (ordreStrict && previousModuleLocked) lockedSlugs.add(courseModule.slug);
    if (courseModule.hasQuiz && !courseModule.passed && courseModule.status !== "VALIDE_INSTRUCTEUR") {
      previousModuleLocked = true;
    }
  }

  return <StudentRadarGraph modules={modules} progress={progress.parcoursPct} lockedSlugs={lockedSlugs} />;
}
