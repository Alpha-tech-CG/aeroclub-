import { requireRole } from "@/lib/auth";

export default async function InstructeurLayout({ children }: { children: React.ReactNode }) {
  await requireRole("INSTRUCTEUR");

  return <div className="mx-auto max-w-6xl space-y-6 px-4 py-6 sm:px-6 lg:px-8">{children}</div>;
}
