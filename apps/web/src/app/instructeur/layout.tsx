import Link from "next/link";
import { requireRole } from "@/lib/auth";

export default async function InstructeurLayout({ children }: { children: React.ReactNode }) {
  await requireRole("INSTRUCTEUR");

  return (
    <div className="mx-auto max-w-5xl px-4 py-8">
      <nav className="mb-8 flex gap-4 border-b border-black/10 pb-3 text-sm dark:border-white/10">
        <Link href="/instructeur" className="hover:underline">
          Vols à débriefer
        </Link>
      </nav>
      {children}
    </div>
  );
}
