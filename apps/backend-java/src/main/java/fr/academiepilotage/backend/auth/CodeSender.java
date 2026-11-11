package fr.academiepilotage.backend.auth;

import fr.academiepilotage.backend.user.User;

/** Envoie un code de confirmation à l'élève (e-mail ou SMS). */
public interface CodeSender {
    void send(User user, VerificationChannel channel, String code);
}
