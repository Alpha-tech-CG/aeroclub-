package fr.academiepilotage.backend.auth;

import fr.academiepilotage.backend.security.JwtService;
import fr.academiepilotage.backend.user.Role;
import fr.academiepilotage.backend.user.User;
import fr.academiepilotage.backend.user.UserRepository;
import jakarta.validation.Valid;
import jakarta.validation.constraints.AssertTrue;
import jakarta.validation.constraints.Email;
import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.NotNull;
import jakarta.validation.constraints.Past;
import jakarta.validation.constraints.Pattern;
import jakarta.validation.constraints.Size;
import java.security.SecureRandom;
import java.text.Normalizer;
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.Period;
import java.util.Locale;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.security.authentication.AuthenticationManager;
import org.springframework.security.authentication.BadCredentialsException;
import org.springframework.security.authentication.UsernamePasswordAuthenticationToken;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.server.ResponseStatusException;

/**
 * Comptes élèves : inscription (avec confirmation par code e-mail ou SMS),
 * connexion par e-mail, rafraîchissement et déconnexion.
 *
 * <pre>
 * POST /register  -> 202 : compte créé NON confirmé, code envoyé
 * POST /verify    -> 200 : code correct, compte confirmé, jetons renvoyés
 * POST /resend    -> 202 : nouveau code (au plus un par minute)
 * POST /login     -> 200 ; 403 si le compte n'est pas encore confirmé
 * </pre>
 */
@RestController
@RequestMapping("/api/auth")
public class AuthController {

    private static final SecureRandom RANDOM = new SecureRandom();

    private final UserRepository users;
    private final PasswordEncoder encoder;
    private final AuthenticationManager authManager;
    private final JwtService jwt;
    private final RefreshTokenService refreshService;
    private final VerificationService verification;
    private final int minAge;

    public AuthController(
            UserRepository users,
            PasswordEncoder encoder,
            AuthenticationManager authManager,
            JwtService jwt,
            RefreshTokenService refreshService,
            VerificationService verification,
            @Value("${app.registration.min-age:15}") int minAge) {
        this.users = users;
        this.encoder = encoder;
        this.authManager = authManager;
        this.jwt = jwt;
        this.refreshService = refreshService;
        this.verification = verification;
        this.minAge = minAge;
    }

    public record RegisterRequest(
            @NotBlank(message = "Le prénom est obligatoire.") @Size(max = 80) String firstName,
            @NotBlank(message = "Le nom est obligatoire.") @Size(max = 80) String lastName,
            @NotBlank(message = "L'e-mail est obligatoire.") @Email(message = "E-mail invalide.") @Size(max = 200)
                    String email,
            @NotBlank(message = "Le téléphone est obligatoire.")
                    @Pattern(regexp = "^\\+?[0-9][0-9 .-]{6,18}[0-9]$", message = "Numéro de téléphone invalide.")
                    String phone,
            @NotNull(message = "La date de naissance est obligatoire.")
                    @Past(message = "La date de naissance doit être passée.")
                    LocalDate birthDate,
            @NotBlank(message = "L'adresse est obligatoire.") @Size(max = 255) String address,
            @NotBlank @Size(min = 8, max = 100, message = "Le mot de passe doit faire au moins 8 caractères.")
                    String password,
            @NotBlank(message = "Confirmez le mot de passe.") String passwordConfirm,
            @NotNull(message = "Choisissez l'envoi du code par e-mail ou SMS.") VerificationChannel channel,
            @AssertTrue(message = "Le consentement au traitement des données est requis.") boolean consent) {}

    /** {@code username} accepte l'e-mail (ou l'identifiant technique). */
    public record LoginRequest(@NotBlank String username, @NotBlank String password) {}

    public record VerifyRequest(
            @NotBlank @Email String email,
            @NotBlank @Pattern(regexp = "^\\s*\\d{6}\\s*$", message = "Le code comporte 6 chiffres.") String code) {}

    public record ResendRequest(@NotBlank @Email String email, VerificationChannel channel) {}

    public record AuthResponse(String token, String refreshToken, String username, String role, String displayName) {}

    /** Réponse « compte créé, en attente de confirmation ». */
    public record PendingVerification(
            String email, VerificationChannel channel, String destination, long expiresInSeconds, String message) {}

    public record RefreshRequest(@NotBlank String refreshToken) {}

    @PostMapping("/register")
    @Transactional
    public ResponseEntity<PendingVerification> register(@Valid @RequestBody RegisterRequest req) {
        if (!req.password().equals(req.passwordConfirm())) {
            throw new ResponseStatusException(HttpStatus.BAD_REQUEST, "Les mots de passe ne correspondent pas.");
        }
        if (Period.between(req.birthDate(), LocalDate.now()).getYears() < minAge) {
            throw new ResponseStatusException(HttpStatus.BAD_REQUEST,
                    "Il faut avoir au moins " + minAge + " ans pour créer un compte.");
        }
        String email = req.email().trim().toLowerCase(Locale.ROOT);
        if (users.existsByEmailIgnoreCase(email)) {
            throw new ResponseStatusException(HttpStatus.CONFLICT, "Un compte existe déjà avec cet e-mail.");
        }
        User u = new User();
        u.setUsername(newUsername(req.firstName(), req.lastName()));
        u.setFirstName(req.firstName().trim());
        u.setLastName(req.lastName().trim());
        u.setEmail(email);
        u.setPhone(req.phone().trim());
        u.setBirthDate(req.birthDate());
        u.setAddress(req.address().trim());
        u.setConsentAt(Instant.now());
        u.setPasswordHash(encoder.encode(req.password()));
        u.setRole(Role.PILOTE);
        u.setVerified(false);
        users.save(u);
        // Si l'envoi échoue, la transaction est annulée : pas de compte orphelin.
        Instant expires = verification.issue(u, req.channel());
        return ResponseEntity.status(HttpStatus.ACCEPTED).body(pending(u, req.channel(), expires,
                "Compte créé ! Saisissez le code de confirmation reçu."));
    }

    @PostMapping("/verify")
    public AuthResponse verify(@Valid @RequestBody VerifyRequest req) {
        User u = users.findByEmailIgnoreCase(req.email().trim())
                .orElseThrow(() -> new ResponseStatusException(HttpStatus.BAD_REQUEST, "Code incorrect."));
        if (u.isVerified()) {
            throw new ResponseStatusException(HttpStatus.CONFLICT, "Compte déjà confirmé : connectez-vous.");
        }
        verification.verify(u, req.code());
        return tokensFor(u);
    }

    @PostMapping("/resend")
    public ResponseEntity<PendingVerification> resend(@Valid @RequestBody ResendRequest req) {
        User u = users.findByEmailIgnoreCase(req.email().trim()).orElse(null);
        if (u == null || u.isVerified()) {
            // Réponse neutre : ne révèle pas si un compte en attente existe.
            return ResponseEntity.status(HttpStatus.ACCEPTED).body(new PendingVerification(
                    req.email(), req.channel(), "", 0,
                    "Si un compte en attente existe, un nouveau code a été envoyé."));
        }
        VerificationChannel ch = req.channel() != null ? req.channel() : VerificationChannel.EMAIL;
        Instant expires = verification.issue(u, ch);
        return ResponseEntity.status(HttpStatus.ACCEPTED).body(pending(u, ch, expires, "Nouveau code envoyé."));
    }

    @PostMapping("/login")
    public AuthResponse login(@Valid @RequestBody LoginRequest req) {
        String login = req.username().trim();
        String username = login.contains("@")
                ? users.findByEmailIgnoreCase(login).map(User::getUsername)
                        .orElseThrow(() -> new BadCredentialsException("inconnu"))
                : login;
        // Lève BadCredentialsException (-> 401) si les identifiants sont mauvais.
        authManager.authenticate(new UsernamePasswordAuthenticationToken(username, req.password()));
        User u = users.findByUsername(username).orElseThrow();
        if (!u.isVerified()) {
            throw new ResponseStatusException(HttpStatus.FORBIDDEN,
                    "Compte non confirmé : saisissez le code reçu par e-mail ou SMS.");
        }
        return tokensFor(u);
    }

    /** Échange un jeton de rafraîchissement valide contre un nouveau jeton d'accès. */
    @PostMapping("/refresh")
    public AuthResponse refresh(@Valid @RequestBody RefreshRequest req) {
        RefreshToken rt = refreshService.validate(req.refreshToken())
                .orElseThrow(() -> new ResponseStatusException(
                        HttpStatus.UNAUTHORIZED, "Jeton de rafraîchissement invalide ou expiré"));
        User u = users.findByUsername(rt.getUsername())
                .orElseThrow(() -> new ResponseStatusException(HttpStatus.UNAUTHORIZED, "Compte introuvable"));
        // On réémet un jeton d'accès et on conserve le même refresh token.
        return new AuthResponse(jwt.generateToken(u.getUsername()), rt.getToken(), u.getUsername(),
                u.getRole().name(), u.getDisplayName());
    }

    /** Déconnexion : révoque le jeton de rafraîchissement. */
    @PostMapping("/logout")
    public ResponseEntity<Void> logout(@Valid @RequestBody RefreshRequest req) {
        refreshService.revoke(req.refreshToken());
        return ResponseEntity.noContent().build();
    }

    private PendingVerification pending(User u, VerificationChannel ch, Instant expires, String message) {
        String dest = ch == VerificationChannel.SMS ? Masking.phone(u.getPhone()) : Masking.email(u.getEmail());
        long secs = Math.max(0, Duration.between(Instant.now(), expires).toSeconds());
        return new PendingVerification(u.getEmail(), ch, dest, secs, message);
    }

    /** Identifiant technique unique (≤ 40 car.) : « prenom.nom-1234 ». */
    private String newUsername(String first, String last) {
        String base = slug(first) + "." + slug(last);
        if (base.length() > 34) {
            base = base.substring(0, 34);
        }
        String candidate;
        do {
            candidate = base + "-" + String.format("%04d", RANDOM.nextInt(10_000));
        } while (users.existsByUsername(candidate));
        return candidate;
    }

    private static String slug(String s) {
        String n = Normalizer.normalize(s.trim().toLowerCase(Locale.ROOT), Normalizer.Form.NFD)
                .replaceAll("\\p{M}", "")
                .replaceAll("[^a-z0-9]+", "");
        return n.isEmpty() ? "eleve" : n;
    }

    private AuthResponse tokensFor(User u) {
        String access = jwt.generateToken(u.getUsername());
        String refresh = refreshService.create(u.getUsername()).getToken();
        return new AuthResponse(access, refresh, u.getUsername(), u.getRole().name(), u.getDisplayName());
    }
}
