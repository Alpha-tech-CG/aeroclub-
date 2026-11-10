package fr.academiepilotage.backend.progression;

import java.util.List;
import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;

public interface LessonProgressRepository extends JpaRepository<LessonProgress, Long> {
    List<LessonProgress> findByUsername(String username);

    Optional<LessonProgress> findByUsernameAndLessonCode(String username, String lessonCode);
}
