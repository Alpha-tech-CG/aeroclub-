package fr.academiepilotage.backend.auth;

import java.time.Instant;
import java.util.Optional;
import java.util.UUID;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.stereotype.Service;

/** Création, validation et révocation des jetons de rafraîchissement. */
@Service
public class RefreshTokenService {

    private final RefreshTokenRepository repo;
    private final long refreshMs;

    public RefreshTokenService(
            RefreshTokenRepository repo,
            @Value("${app.jwt.refresh-ms}") long refreshMs) {
        this.repo = repo;
        this.refreshMs = refreshMs;
    }

    /** Émet un nouveau jeton de rafraîchissement pour l'utilisateur. */
    public RefreshToken create(String username) {
        RefreshToken rt = new RefreshToken();
        rt.setToken(UUID.randomUUID().toString() + "-" + UUID.randomUUID());
        rt.setUsername(username);
        rt.setExpiresAt(Instant.now().plusMillis(refreshMs));
        rt.setRevoked(false);
        return repo.save(rt);
    }

    /** Renvoie le jeton s'il est valide (existant, non révoqué, non expiré). */
    public Optional<RefreshToken> validate(String token) {
        return repo.findByToken(token)
                .filter(t -> !t.isRevoked() && t.getExpiresAt().isAfter(Instant.now()));
    }

    /** Révoque un jeton (déconnexion). */
    public void revoke(String token) {
        repo.findByToken(token).ifPresent(t -> {
            t.setRevoked(true);
            repo.save(t);
        });
    }
}
