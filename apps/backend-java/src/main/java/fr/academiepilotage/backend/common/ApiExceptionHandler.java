package fr.academiepilotage.backend.common;

import java.time.Instant;
import java.util.Map;
import java.util.stream.Collectors;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.http.HttpStatus;
import org.springframework.http.HttpStatusCode;
import org.springframework.http.ResponseEntity;
import org.springframework.http.converter.HttpMessageNotReadableException;
import org.springframework.mail.MailException;
import org.springframework.security.authentication.BadCredentialsException;
import org.springframework.validation.FieldError;
import org.springframework.web.bind.MethodArgumentNotValidException;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.RestControllerAdvice;
import org.springframework.web.client.RestClientException;
import org.springframework.web.server.ResponseStatusException;

/**
 * Transforme les exceptions courantes en réponses JSON propres, avec un
 * {@code message} en français directement affichable par le client.
 */
@RestControllerAdvice
public class ApiExceptionHandler {

    private static final Logger log = LoggerFactory.getLogger(ApiExceptionHandler.class);

    @ExceptionHandler(MethodArgumentNotValidException.class)
    public ResponseEntity<Map<String, Object>> onValidation(MethodArgumentNotValidException ex) {
        String details = ex.getBindingResult().getFieldErrors().stream()
                .map(FieldError::getDefaultMessage)
                .distinct()
                .collect(Collectors.joining(" "));
        return body(HttpStatus.BAD_REQUEST, details);
    }

    @ExceptionHandler(HttpMessageNotReadableException.class)
    public ResponseEntity<Map<String, Object>> onUnreadable(HttpMessageNotReadableException ex) {
        return body(HttpStatus.BAD_REQUEST, "Requête illisible (vérifiez le format de la date : AAAA-MM-JJ).");
    }

    @ExceptionHandler(BadCredentialsException.class)
    public ResponseEntity<Map<String, Object>> onBadCredentials(BadCredentialsException ex) {
        return body(HttpStatus.UNAUTHORIZED, "E-mail ou mot de passe incorrect.");
    }

    @ExceptionHandler(ResponseStatusException.class)
    public ResponseEntity<Map<String, Object>> onStatus(ResponseStatusException ex) {
        HttpStatusCode code = ex.getStatusCode();
        String reason = ex.getReason() != null ? ex.getReason() : "Erreur";
        return body(code, reason);
    }

    /** Échec du fournisseur d'e-mail ou de SMS. */
    @ExceptionHandler({MailException.class, RestClientException.class})
    public ResponseEntity<Map<String, Object>> onSendFailure(RuntimeException ex) {
        log.error("Envoi du code de confirmation impossible", ex);
        return body(HttpStatus.BAD_GATEWAY,
                "Impossible d'envoyer le code pour le moment. Réessayez ou choisissez l'autre canal.");
    }

    private ResponseEntity<Map<String, Object>> body(HttpStatusCode status, String message) {
        String reason = status instanceof HttpStatus hs ? hs.getReasonPhrase() : String.valueOf(status.value());
        return ResponseEntity.status(status).body(Map.of(
                "timestamp", Instant.now().toString(),
                "status", status.value(),
                "error", reason,
                "message", message));
    }
}
