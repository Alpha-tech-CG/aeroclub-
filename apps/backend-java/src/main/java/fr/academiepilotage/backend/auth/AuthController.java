package fr.academiepilotage.backend.auth;

import fr.academiepilotage.backend.security.JwtService;
import fr.academiepilotage.backend.user.Role;
import fr.academiepilotage.backend.user.User;
import fr.academiepilotage.backend.user.UserRepository;
import jakarta.validation.Valid;
import jakarta.validation.constraints.Email;
import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.Size;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.security.authentication.AuthenticationManager;
import org.springframework.security.authentication.UsernamePasswordAuthenticationToken;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.server.ResponseStatusException;

/** Création de compte et connexion. Renvoie un JWT à présenter ensuite. */
@RestController
@RequestMapping("/api/auth")
public class AuthController {

    private final UserRepository users;
    private final PasswordEncoder encoder;
    private final AuthenticationManager authManager;
    private final JwtService jwt;
    private final RefreshTokenService refreshService;

    public AuthController(
            UserRepository users,
            PasswordEncoder encoder,
            AuthenticationManager authManager,
            JwtService jwt,
            RefreshTokenService refreshService) {
        this.users = users;
        this.encoder = encoder;
        this.authManager = authManager;
        this.jwt = jwt;
        this.refreshService = refreshService;
    }

    public record RegisterRequest(
            @NotBlank @Size(min = 3, max = 40) String username,
            @NotBlank @Size(min = 8, max = 100) String password,
            @Email String email) {}

    public record LoginRequest(
            @NotBlank String username,
            @NotBlank String password) {}

    public record AuthResponse(String token, String refreshToken, String username, String role) {}

    public record RefreshRequest(@NotBlank String refreshToken) {}

    @PostMapping("/register")
    public ResponseEntity<AuthResponse> register(@Valid @RequestBody RegisterRequest req) {
        if (users.existsByUsername(req.username())) {
            return ResponseEntity.status(HttpStatus.CONFLICT).build();
        }
        User u = new User();
        u.setUsername(req.username());
        u.setPasswordHash(encoder.encode(req.password()));
        u.setEmail(req.email()); // facultatif, consentement explicite attendu
        u.setRole(Role.PILOTE);
        users.save(u);
        return ResponseEntity.ok(tokensFor(u));
    }

    @PostMapping("/login")
    public AuthResponse login(@Valid @RequestBody LoginRequest req) {
        // Lève BadCredentialsException (-> 401) si les identifiants sont mauvais.
        authManager.authenticate(
                new UsernamePasswordAuthenticationToken(req.username(), req.password()));
        User u = users.findByUsername(req.username()).orElseThrow();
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
        return new AuthResponse(jwt.generateToken(u.getUsername()), rt.getToken(), u.getUsername(), u.getRole().name());
    }

    /** Déconnexion : révoque le jeton de rafraîchissement. */
    @PostMapping("/logout")
    public ResponseEntity<Void> logout(@Valid @RequestBody RefreshRequest req) {
        refreshService.revoke(req.refreshToken());
        return ResponseEntity.noContent().build();
    }

    private AuthResponse tokensFor(User u) {
        String access = jwt.generateToken(u.getUsername());
        String refresh = refreshService.create(u.getUsername()).getToken();
        return new AuthResponse(access, refresh, u.getUsername(), u.getRole().name());
    }
}
