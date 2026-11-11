package fr.academiepilotage.backend.auth;

import static org.assertj.core.api.Assertions.assertThat;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.doAnswer;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

import fr.academiepilotage.backend.user.User;
import fr.academiepilotage.backend.user.UserRepository;
import java.time.LocalDate;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.AutoConfigureMockMvc;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.http.MediaType;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders;

/** Parcours complet : inscription -> code -> confirmation -> connexion. */
@SpringBootTest(properties = "app.verification.resend-cooldown=PT0S")
@AutoConfigureMockMvc
class RegistrationFlowTest {

    @Autowired
    MockMvc mvc;

    @Autowired
    UserRepository users;

    @MockBean
    CodeSender sender;

    /** Dernier code « envoyé » (capturé au lieu d'un vrai e-mail / SMS). */
    final AtomicReference<String> lastCode = new AtomicReference<>();

    @BeforeEach
    void captureCodes() {
        doAnswer(inv -> {
            lastCode.set(inv.getArgument(2));
            return null;
        }).when(sender).send(any(User.class), any(VerificationChannel.class), any(String.class));
    }

    static String registerJson(String email, String birth, String pass, String confirm, String channel, boolean consent) {
        return """
                {"firstName":"Jean","lastName":"Mabiala","email":"%s","phone":"+242 06 123 45 67",
                 "birthDate":"%s","address":"12 avenue de la Paix, Brazzaville",
                 "password":"%s","passwordConfirm":"%s","channel":"%s","consent":%s}
                """.formatted(email, birth, pass, confirm, channel, consent);
    }

    String post(String path, String json, int expected) throws Exception {
        return mvc.perform(MockMvcRequestBuilders.post(path).contentType(MediaType.APPLICATION_JSON).content(json))
                .andExpect(status().is(expected))
                .andReturn().getResponse().getContentAsString(java.nio.charset.StandardCharsets.UTF_8);
    }

    @Test
    void inscriptionPuisConfirmationPuisConnexion() throws Exception {
        String email = "jean.flow@example.cg";
        mvc.perform(MockMvcRequestBuilders.post("/api/auth/register").contentType(MediaType.APPLICATION_JSON)
                        .content(registerJson(email, "2000-04-12", "motdepasse1", "motdepasse1", "EMAIL", true)))
                .andExpect(status().isAccepted())
                .andExpect(jsonPath("$.destination").value("j***@example.cg"))
                .andExpect(jsonPath("$.channel").value("EMAIL"));
        assertThat(lastCode.get()).matches("\\d{6}");

        // Non confirmé : connexion refusée.
        post("/api/auth/login", "{\"username\":\"" + email + "\",\"password\":\"motdepasse1\"}", 403);

        // Mauvais code : refusé, essais restants indiqués.
        String wrong = lastCode.get().equals("000000") ? "111111" : "000000";
        String body = post("/api/auth/verify", "{\"email\":\"" + email + "\",\"code\":\"" + wrong + "\"}", 400);
        assertThat(body).contains("essais restants");

        // Bon code : jetons + nom affiché.
        mvc.perform(MockMvcRequestBuilders.post("/api/auth/verify").contentType(MediaType.APPLICATION_JSON)
                        .content("{\"email\":\"" + email + "\",\"code\":\"" + lastCode.get() + "\"}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.token").isNotEmpty())
                .andExpect(jsonPath("$.displayName").value("Jean Mabiala"));

        // Connexion par e-mail désormais acceptée.
        post("/api/auth/login", "{\"username\":\"" + email.toUpperCase() + "\",\"password\":\"motdepasse1\"}", 200);
        User u = users.findByEmailIgnoreCase(email).orElseThrow();
        assertThat(u.isVerified()).isTrue();
        assertThat(u.getConsentAt()).isNotNull();
        assertThat(u.getUsername()).startsWith("jean.mabiala-");
    }

    @Test
    void codeParSms() throws Exception {
        mvc.perform(MockMvcRequestBuilders.post("/api/auth/register").contentType(MediaType.APPLICATION_JSON)
                        .content(registerJson("sms@example.cg", "1999-01-01", "motdepasse1", "motdepasse1", "SMS", true)))
                .andExpect(status().isAccepted())
                .andExpect(jsonPath("$.channel").value("SMS"))
                .andExpect(jsonPath("$.destination").value("+242 ••• ••67"));
        org.mockito.Mockito.verify(sender).send(any(User.class), eq(VerificationChannel.SMS), any(String.class));
    }

    @Test
    void renvoiInvalideLAncienCode() throws Exception {
        String email = "renvoi@example.cg";
        post("/api/auth/register", registerJson(email, "1995-06-30", "motdepasse1", "motdepasse1", "EMAIL", true), 202);
        String first = lastCode.get();
        post("/api/auth/resend", "{\"email\":\"" + email + "\",\"channel\":\"EMAIL\"}", 202);
        String second = lastCode.get();
        if (!first.equals(second)) {
            post("/api/auth/verify", "{\"email\":\"" + email + "\",\"code\":\"" + first + "\"}", 400);
        }
        post("/api/auth/verify", "{\"email\":\"" + email + "\",\"code\":\"" + second + "\"}", 200);
    }

    @Test
    void refusDesDonneesIncoherentes() throws Exception {
        // Mots de passe différents.
        String b = post("/api/auth/register",
                registerJson("a@example.cg", "2000-01-01", "motdepasse1", "autrechose1", "EMAIL", true), 400);
        assertThat(b).contains("ne correspondent pas");
        // Pas de consentement.
        b = post("/api/auth/register",
                registerJson("b@example.cg", "2000-01-01", "motdepasse1", "motdepasse1", "EMAIL", false), 400);
        assertThat(b).contains("consentement");
        // Trop jeune.
        String young = LocalDate.now().minusYears(10).toString();
        b = post("/api/auth/register",
                registerJson("c@example.cg", young, "motdepasse1", "motdepasse1", "EMAIL", true), 400);
        assertThat(b).contains("au moins 15 ans");
        // E-mail déjà utilisé.
        post("/api/auth/register", registerJson("d@example.cg", "2000-01-01", "motdepasse1", "motdepasse1", "EMAIL", true), 202);
        b = post("/api/auth/register",
                registerJson("D@example.cg", "2000-01-01", "motdepasse1", "motdepasse1", "EMAIL", true), 409);
        assertThat(b).contains("existe déjà");
    }

    @Test
    void tropDEssaisBloqueLeCode() throws Exception {
        String email = "essais@example.cg";
        post("/api/auth/register", registerJson(email, "2000-01-01", "motdepasse1", "motdepasse1", "EMAIL", true), 202);
        String wrong = lastCode.get().equals("000000") ? "111111" : "000000";
        for (int i = 0; i < 5; i++) {
            post("/api/auth/verify", "{\"email\":\"" + email + "\",\"code\":\"" + wrong + "\"}", 400);
        }
        // Même le bon code est refusé après 5 échecs.
        post("/api/auth/verify", "{\"email\":\"" + email + "\",\"code\":\"" + lastCode.get() + "\"}", 429);
    }
}
