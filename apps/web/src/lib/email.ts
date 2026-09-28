import "server-only";
import nodemailer from "nodemailer";

/**
 * Envoi d'emails transactionnels (confirmations, rappels de vol, remboursements).
 * SMTP_URL (ex. smtps://utilisateur:motdepasse@smtp.fournisseur.com:465) et
 * EMAIL_FROM (ex. "Académie de Pilotage <no-reply@academie-pilotage.cg>").
 * Sans SMTP_URL, les emails sont seulement tracés dans le journal (catégorie EMAIL).
 */
let transport: ReturnType<typeof nodemailer.createTransport> | null = null;

export function emailConfigured() {
  return Boolean(process.env.SMTP_URL);
}

export async function sendEmail(to: string, subject: string, text: string, link?: string) {
  if (!process.env.SMTP_URL) return false;
  transport ??= nodemailer.createTransport(process.env.SMTP_URL);
  const url = link && process.env.PLATFORM_URL ? `${process.env.PLATFORM_URL.replace(/\/$/, "")}${link}` : null;
  await transport.sendMail({
    from: process.env.EMAIL_FROM ?? "Académie de Pilotage Virtuelle <no-reply@academie-pilotage.cg>",
    to,
    subject,
    text: `${text}${url ? `\n\n${url}` : ""}\n\n— Académie de Pilotage Virtuelle (préparation au pilotage, pas une formation certifiée)`,
  });
  return true;
}
