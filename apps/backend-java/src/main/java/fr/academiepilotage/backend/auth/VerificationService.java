package fr.academiepilotage.backend.auth;

import fr.academiepilotage.backend.user.User;
import fr.academiepilotage.backend.user.UserRepository;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.security.SecureRandom;
import java.time.Duration;
import java.time.Instant;
import java.util.HexFormat;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.http.HttpStatus;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.web.server.ResponseStatusException;

/**
 * Émission et contrôle des codes de confirmation de compte.
 *
 * <p>Code à 6 chiffres tiré au hasard (SecureRandom), stocké sous forme
 * d'empreinte, valable {@code ttl}, au plus {@code maxAttempts} essais, et pas
 * plus d'un envoi par {@code resendCooldown} (anti-abus).
 */
@Service
public class VerificationService {

    private static final SecureRandom RANDOM = new SecureRandom();

    private final VerificationCodeRepository codes;
    private final UserRepository users;
    private final CodeSender sender;
    private final Duration ttl;
    private final Duration resendCooldown;
    private final int maxAttempts;

    public VerificationService(
            VerificationCodeRepository codes,
            UserRepository users,
            CodeSender sender,
            @Value("${app.verification.ttl:PT10M}") Duration ttl,
            @Value("${app.verification.resend-cooldown:PT60S}") Duration resendCooldown,
            @Value("${app.verification.max-attempts:5}") int maxAttempts) {
        this.codes = codes;
        this.users = users;
        this.sender = sender;
        this.ttl = ttl;
        this.resendCooldown = resendCooldown;
        this.maxAttempts = maxAttempts;
    }

    public Duration ttl() {
        return ttl;
    }

    /** Génère, enregistre et envoie un nouveau code (les précédents sont annulés). */
    @Transactional
    public Instant issue(User user, VerificationChannel channel) {
        codes.findTopByUsernameOrderByCreatedAtDescIdDesc(user.getUsername()).ifPresent(last -> {
            Duration since = Duration.between(last.getCreatedAt(), Instant.now());
            if (since.compareTo(resendCooldown) < 0) {
                long wait = resendCooldown.minus(since).toSeconds() + 1;
                throw new ResponseStatusException(HttpStatus.TOO_MANY_REQUESTS,
                        "Patientez " + wait + " s avant de demander un nouveau code.");
            }
        });
        for (VerificationCode old : codes.findByUsernameAndConsumedFalse(user.getUsername())) {
            old.setConsumed(true);
        }
        String code = String.format("%06d", RANDOM.nextInt(1_000_000));
        VerificationCode vc = new VerificationCode();
        vc.setUsername(user.getUsername());
        vc.setChannel(channel);
        vc.setCodeHash(hash(user.getUsername(), code));
        vc.setExpiresAt(Instant.now().plus(ttl));
        codes.save(vc);
        sender.send(user, channel, code);
        return vc.getExpiresAt();
    }

    /** Vérifie le code ; en cas de succès, le compte est confirmé. */
    @Transactional(noRollbackFor = ResponseStatusException.class)
    public void verify(User user, String code) {
        VerificationCode vc = codes.findTopByUsernameOrderByCreatedAtDescIdDesc(user.getUsername())
                .filter(c -> !c.isConsumed())
                .orElseThrow(() -> new ResponseStatusException(HttpStatus.BAD_REQUEST,
                        "Aucun code en attente : demandez un nouveau code."));
        if (vc.getExpiresAt().isBefore(Instant.now())) {
            throw new ResponseStatusException(HttpStatus.GONE, "Code expiré : demandez un nouveau code.");
        }
        if (vc.getAttempts() >= maxAttempts) {
            throw new ResponseStatusException(HttpStatus.TOO_MANY_REQUESTS,
                    "Trop d'essais : demandez un nouveau code.");
        }
        boolean ok = MessageDigest.isEqual(
                vc.getCodeHash().getBytes(StandardCharsets.US_ASCII),
                hash(user.getUsername(), code.trim()).getBytes(StandardCharsets.US_ASCII));
        if (!ok) {
            vc.setAttempts(vc.getAttempts() + 1);
            codes.save(vc);
            int left = maxAttempts - vc.getAttempts();
            throw new ResponseStatusException(HttpStatus.BAD_REQUEST, left > 0
                    ? "Code incorrect (" + left + " essai" + (left > 1 ? "s" : "") + " restant" + (left > 1 ? "s" : "") + ")."
                    : "Code incorrect. Trop d'essais : demandez un nouveau code.");
        }
        vc.setConsumed(true);
        codes.save(vc);
        user.setVerified(true);
        users.save(user);
    }

    private static String hash(String username, String code) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            return HexFormat.of().formatHex(md.digest((username + ":" + code).getBytes(StandardCharsets.UTF_8)));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}
