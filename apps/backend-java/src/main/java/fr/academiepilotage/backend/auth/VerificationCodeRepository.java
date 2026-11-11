package fr.academiepilotage.backend.auth;

import java.util.List;
import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;

public interface VerificationCodeRepository extends JpaRepository<VerificationCode, Long> {

    /** Dernier code émis pour ce compte (consommé ou non). */
    Optional<VerificationCode> findTopByUsernameOrderByCreatedAtDescIdDesc(String username);

    List<VerificationCode> findByUsernameAndConsumedFalse(String username);
}
