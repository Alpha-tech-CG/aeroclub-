package fr.academiepilotage.backend.content;

import java.util.List;
import org.springframework.data.jpa.repository.JpaRepository;

public interface QuizQuestionRepository extends JpaRepository<QuizQuestion, Long> {
    List<QuizQuestion> findByLessonCodeOrderByOrderIndexAsc(String lessonCode);
}
