package fr.academiepilotage.backend.content;

import java.util.List;
import org.springframework.http.HttpStatus;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.server.ResponseStatusException;

/**
 * Catalogue public des leçons théoriques (le « programme » du centre). La
 * consultation du cours est libre ; seul le suivi de progression (valider une
 * leçon, passer un quiz) demande un compte — voir SyllabusController.
 */
@RestController
@RequestMapping("/api/catalog/lessons")
public class LessonController {

    private final LessonRepository lessons;
    private final QuizQuestionRepository questions;

    public LessonController(LessonRepository lessons, QuizQuestionRepository questions) {
        this.lessons = lessons;
        this.questions = questions;
    }

    public record LessonSummary(
            String code, String module, String title, int orderIndex, String summary, String scenarioCode) {}

    public record LessonDetail(
            String code,
            String module,
            String title,
            int orderIndex,
            String summary,
            String content,
            String scenarioCode,
            boolean hasQuiz) {}

    /** Question renvoyée SANS la bonne réponse (pour passer le quiz). */
    public record QuizQuestionView(int index, String prompt, List<String> choices) {}

    @GetMapping
    public List<LessonSummary> list() {
        return lessons.findAllByOrderByModuleAscOrderIndexAsc().stream()
                .map(l -> new LessonSummary(
                        l.getCode(), l.getModule(), l.getTitle(), l.getOrderIndex(),
                        l.getSummary(), l.getScenarioCode()))
                .toList();
    }

    @GetMapping("/{code}")
    public LessonDetail detail(@PathVariable String code) {
        Lesson l = lessons.findByCode(code)
                .orElseThrow(() -> new ResponseStatusException(HttpStatus.NOT_FOUND, "Leçon inconnue : " + code));
        boolean hasQuiz = !questions.findByLessonCodeOrderByOrderIndexAsc(code).isEmpty();
        return new LessonDetail(
                l.getCode(), l.getModule(), l.getTitle(), l.getOrderIndex(),
                l.getSummary(), l.getContent(), l.getScenarioCode(), hasQuiz);
    }

    @GetMapping("/{code}/quiz")
    public List<QuizQuestionView> quiz(@PathVariable String code) {
        List<QuizQuestion> qs = questions.findByLessonCodeOrderByOrderIndexAsc(code);
        if (qs.isEmpty()) {
            throw new ResponseStatusException(HttpStatus.NOT_FOUND, "Pas de quiz pour la leçon : " + code);
        }
        return qs.stream()
                .map(q -> new QuizQuestionView(
                        q.getOrderIndex(), q.getPrompt(), List.of(q.getChoices().split("\\|"))))
                .toList();
    }
}
