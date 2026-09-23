import type { Metadata } from "next";
import { Geist, Geist_Mono } from "next/font/google";
import NavBar from "@/components/NavBar";
import "./globals.css";

const geistSans = Geist({
  variable: "--font-geist-sans",
  subsets: ["latin"],
});

const geistMono = Geist_Mono({
  variable: "--font-geist-mono",
  subsets: ["latin"],
});

export const metadata: Metadata = {
  title: "Académie de Pilotage Virtuelle",
  description:
    "Apprenez à piloter depuis Brazzaville : théorie, simulateur streamé et suivi pédagogique, dans votre navigateur.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html
      lang="fr"
      className={`${geistSans.variable} ${geistMono.variable} h-full antialiased`}
    >
      <body className="min-h-full flex flex-col bg-white text-black dark:bg-neutral-950 dark:text-white">
        <NavBar />
        <main className="flex-1">{children}</main>
        <footer className="border-t border-black/10 px-4 py-6 text-center text-xs text-black/50 dark:border-white/10 dark:text-white/50">
          Académie de Pilotage Virtuelle — préparation au pilotage, pas une formation certifiée. Les heures de
          simulateur ne comptent pas pour une licence PPL/LAPL.
        </footer>
      </body>
    </html>
  );
}
