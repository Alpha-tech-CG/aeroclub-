package fr.academiepilotage.backend.auth;

/** Masque une adresse e-mail ou un numéro pour l'affichage et les journaux. */
public final class Masking {

    private Masking() {}

    /** « jean.dupont@mail.cg » -> « j***@mail.cg ». */
    public static String email(String email) {
        if (email == null || !email.contains("@")) {
            return "***";
        }
        int at = email.indexOf('@');
        return email.charAt(0) + "***" + email.substring(at);
    }

    /** « +242 06 123 45 67 » -> « +242 ••• ••67 » (garde l'indicatif et 2 chiffres). */
    public static String phone(String phone) {
        if (phone == null) {
            return "***";
        }
        String digits = phone.replaceAll("[^0-9+]", "");
        if (digits.length() < 4) {
            return "***";
        }
        String end = digits.substring(digits.length() - 2);
        String start = digits.startsWith("+") ? digits.substring(0, Math.min(4, digits.length() - 2)) : "";
        return (start + " ••• ••" + end).trim();
    }
}
