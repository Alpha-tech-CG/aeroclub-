import type { Metadata } from "next";
import { Inter, JetBrains_Mono } from "next/font/google";
import NavBar from "@/components/NavBar";
import { getCurrentUser } from "@/lib/auth";
import "./globals.css";

const inter = Inter({ variable: "--font-inter", subsets: ["latin"] });
const jetbrains = JetBrains_Mono({ variable: "--font-jetbrains", subsets: ["latin"] });

export const metadata: Metadata = {
  title: "APV Flight Academy — Académie de Pilotage Virtuelle",
  description:
    "Apprenez à piloter depuis Brazzaville : théorie, simulateur streamé et suivi pédagogique, dans votre navigateur.",
};

export default async function RootLayout({ children }: { children: React.ReactNode }) {
  const user = await getCurrentUser();

  return (
    <html lang="fr" className={`dark ${inter.variable} ${jetbrains.variable} h-full antialiased`}>
      <body className="flex min-h-full flex-col overflow-x-hidden bg-[#12151a] text-slate-200">
        <NavBar user={user} />
        <main className={`flex-1 ${user ? "lg:ml-[68px]" : ""}`}>{children}</main>
        <footer className={`mt-8 border-t border-[#282f38] px-4 py-5 text-center text-xs text-slate-500 print:hidden ${user ? "lg:ml-[68px]" : ""}`}>
          APV Flight Academy — préparation au pilotage, pas une formation certifiée. Les heures de simulateur ne comptent pas pour une licence
          PPL/LAPL.
        </footer>
      </body>
    </html>
  );
}
