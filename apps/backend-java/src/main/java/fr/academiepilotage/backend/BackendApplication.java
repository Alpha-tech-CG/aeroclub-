package fr.academiepilotage.backend;

import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;

/**
 * Point d'entrée du backend de l'Académie de Pilotage (Jalon 3).
 *
 * <p>Service web Spring Boot : comptes (JWT), catalogue (avions / scénarios) et
 * mises à jour différentielles des assets. Aucune logique temps réel ici — le
 * moteur de vol et le rendu vivent dans le client Rust {@code sim-bevy}.
 */
@SpringBootApplication
public class BackendApplication {
    public static void main(String[] args) {
        SpringApplication.run(BackendApplication.class, args);
    }
}
