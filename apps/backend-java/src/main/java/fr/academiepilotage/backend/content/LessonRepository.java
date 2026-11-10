package fr.academiepilotage.backend.content;

import java.util.List;
import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;

public interface LessonRepository extends JpaRepository<Lesson, Long> {
    /** Toutes les leçons, dans l'ordre du cursus (module puis position). */
    List<Lesson> findAllByOrderByModuleAscOrderIndexAsc();

    Optional<Lesson> findByCode(String code);
}
