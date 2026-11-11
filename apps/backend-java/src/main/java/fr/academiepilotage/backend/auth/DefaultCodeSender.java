package fr.academiepilotage.backend.auth;

import fr.academiepilotage.backend.user.User;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.beans.factory.ObjectProvider;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.http.MediaType;
import org.springframework.mail.SimpleMailMessage;
import org.springframework.mail.javamail.JavaMailSender;
import org.springframework.stereotype.Component;
import org.springframework.util.LinkedMultiValueMap;
import org.springframework.util.MultiValueMap;
import org.springframework.web.client.RestClient;

/**
 * Envoi réel du code :
 *
 * <ul>
 *   <li><b>E-mail</b> via SMTP dès que {@code spring.mail.host} est configuré
 *       (variables MAIL_HOST, MAIL_PORT, MAIL_USERNAME, MAIL_PASSWORD).
 *   <li><b>SMS</b> via Twilio dès que {@code app.sms.provider=twilio} et ses
 *       identifiants sont fournis (TWILIO_ACCOUNT_SID, TWILIO_AUTH_TOKEN,
 *       TWILIO_FROM).
 * </ul>
 *
 * <p>Sans fournisseur configuré (développement), le code est écrit dans le
 * journal du serveur, signalé comme tel : à ne jamais utiliser en production.
 */
@Component
public class DefaultCodeSender implements CodeSender {

    private static final Logger log = LoggerFactory.getLogger(DefaultCodeSender.class);

    private final ObjectProvider<JavaMailSender> mail;
    private final String mailHost;
    private final String mailFrom;
    private final String smsProvider;
    private final String twilioSid;
    private final String twilioToken;
    private final String twilioFrom;

    public DefaultCodeSender(
            ObjectProvider<JavaMailSender> mail,
            @Value("${spring.mail.host:}") String mailHost,
            @Value("${app.mail.from:no-reply@apv-flight-academy.local}") String mailFrom,
            @Value("${app.sms.provider:none}") String smsProvider,
            @Value("${app.sms.twilio.account-sid:}") String twilioSid,
            @Value("${app.sms.twilio.auth-token:}") String twilioToken,
            @Value("${app.sms.twilio.from:}") String twilioFrom) {
        this.mail = mail;
        this.mailHost = mailHost;
        this.mailFrom = mailFrom;
        this.smsProvider = smsProvider;
        this.twilioSid = twilioSid;
        this.twilioToken = twilioToken;
        this.twilioFrom = twilioFrom;
    }

    @Override
    public void send(User user, VerificationChannel channel, String code) {
        String text = "Bonjour " + user.getFirstName() + ",\n\n"
                + "Votre code de confirmation APV Flight Academy est : " + code + "\n"
                + "Il expire dans 10 minutes. Si vous n'êtes pas à l'origine de cette demande, ignorez ce message.";
        switch (channel) {
            case EMAIL -> sendEmail(user, text, code);
            case SMS -> sendSms(user, code);
        }
    }

    private void sendEmail(User user, String text, String code) {
        JavaMailSender sender = mail.getIfAvailable();
        if (mailHost.isBlank() || sender == null) {
            devLog(user, VerificationChannel.EMAIL, code);
            return;
        }
        SimpleMailMessage msg = new SimpleMailMessage();
        msg.setFrom(mailFrom);
        msg.setTo(user.getEmail());
        msg.setSubject("Votre code de confirmation — APV Flight Academy");
        msg.setText(text);
        sender.send(msg);
        log.info("Code de confirmation envoyé par e-mail à {}", Masking.email(user.getEmail()));
    }

    private void sendSms(User user, String code) {
        boolean twilio = "twilio".equalsIgnoreCase(smsProvider)
                && !twilioSid.isBlank() && !twilioToken.isBlank() && !twilioFrom.isBlank();
        if (!twilio) {
            devLog(user, VerificationChannel.SMS, code);
            return;
        }
        MultiValueMap<String, String> form = new LinkedMultiValueMap<>();
        form.add("To", user.getPhone().replace(" ", ""));
        form.add("From", twilioFrom);
        form.add("Body", "APV Flight Academy : votre code de confirmation est " + code + " (valable 10 min).");
        String basic = Base64.getEncoder()
                .encodeToString((twilioSid + ":" + twilioToken).getBytes(StandardCharsets.UTF_8));
        RestClient.create()
                .post()
                .uri("https://api.twilio.com/2010-04-01/Accounts/{sid}/Messages.json", twilioSid)
                .header("Authorization", "Basic " + basic)
                .contentType(MediaType.APPLICATION_FORM_URLENCODED)
                .body(form)
                .retrieve()
                .toBodilessEntity();
        log.info("Code de confirmation envoyé par SMS à {}", Masking.phone(user.getPhone()));
    }

    private void devLog(User user, VerificationChannel channel, String code) {
        String dest = channel == VerificationChannel.EMAIL
                ? Masking.email(user.getEmail())
                : Masking.phone(user.getPhone());
        log.warn("[DEV — aucun fournisseur {} configuré, rien n'est envoyé] Code de confirmation pour {} : {}",
                channel, dest, code);
    }
}
