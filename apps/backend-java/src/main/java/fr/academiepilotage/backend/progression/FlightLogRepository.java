package fr.academiepilotage.backend.progression;

import java.util.List;
import org.springframework.data.jpa.repository.JpaRepository;

public interface FlightLogRepository extends JpaRepository<FlightLog, Long> {
    /** Carnet de vol d'un pilote, du plus récent au plus ancien. */
    List<FlightLog> findByUsernameOrderByCreatedAtDesc(String username);
}
