import { requireRole } from "@/lib/auth";

export default async function AdminLayout({ children }: { children: React.ReactNode }) {
  await requireRole("ADMIN");

  return <div className="mx-auto max-w-6xl space-y-6 px-4 py-6 sm:px-6 lg:px-8">{children}</div>;
}
