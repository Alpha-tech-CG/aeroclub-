package fr.academiepilotage.backend.progression;

import fr.academiepilotage.backend.content.Lesson;
import fr.academiepilotage.backend.content.LessonRepository;
import fr.academiepilotage.backend.content.QuizQuestion;
import fr.academiepilotage.backend.content.QuizQuestionRepository;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.stream.Collectors;
import org.springframework.http.HttpStatus;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.security.core.userdetails.UserDetails;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.server.ResponseStatusException;

/**
 * Cursus de l'élève connecté (routes JWT) : état d'avancement, validation d'une
 * leçon et passage de quiz auto-corrigés. Chaque élève ne voit que son cursus.
 */
@RestController
@RequestMapping("/api/me")
public class SyllabusController {

    /** Score minimal pour valider un quiz. */
    private static final int PASS_SCORE = 70;

    private final LessonRepository lessons;
    private final QuizQuestionRepository questions;
    private final LessonProgressRepository progress;

    public SyllabusController(
            LessonRepository lessons,
            QuizQuestionRepository questions,
            LessonProgressRepository progress) {
        this.lessons = lessons;
        this.questions = questions;
        this.progress = progress;
    }

    public record LessonProgressView(String lessonCode, boolean completed, Integer quizScore) {}

    public record QuizSubmission(List<Integer> answers) {}

    public record QuizResult(String lessonCode, int score, int correct, int total, boolean passed) {}

    public record SyllabusItem(
            String code, String module, String title, String scenarioCode, boolean completed, Integer quizScore) {}

    public record Syllabus(int progressPercent, long completed, long total, List<SyllabusItem> items) {}

    @PostMapping("/lessons/{code}/complete")
    public LessonProgressView complete(@AuthenticationPrincipal UserDetails pilote, @PathVariable String code) {
        requireLesson(code);
        LessonProgress lp = upsert(pilote.getUsername(), code);
        lp.setCompleted(true);
        progress.save(lp);
        return new LessonProgressView(lp.getLessonCode(), lp.isCompleted(), lp.getQuizScore());
    }

    @PostMapping("/lessons/{code}/quiz")
    public QuizResult submitQuiz(
            @AuthenticationPrincipal UserDetails pilote,
            @PathVariable String code,
            @RequestBody QuizSubmission submission) {
        requireLesson(code);
        List<QuizQuestion> qs = questions.findByLessonCodeOrderByOrderIndexAsc(code);
        if (qs.isEmpty()) {
            throw new ResponseStatusException(HttpStatus.NOT_FOUND, "Pas de quiz pour la leçon : " + code);
        }
        List<Integer> answers = submission.answers() == null ? List.of() : submission.answers();
        int correct = 0;
        for (int i = 0; i < qs.size(); i++) {
            Integer given = i < answers.size() ? answers.get(i) : null;
            if (given != null && given == qs.get(i).getCorrectIndex()) {
                correct++;
            }
        }
        int total = qs.size();
        int score = (int) Math.round(100.0 * correct / total);
        boolean passed = score >= PASS_SCORE;

        LessonProgress lp = upsert(pilote.getUsername(), code);
        // On garde le meilleur score obtenu.
        if (lp.getQuizScore() == null || score > lp.getQuizScore()) {
            lp.setQuizScore(score);
        }
        if (passed) {
            lp.setCompleted(true);
        }
        progress.save(lp);
        return new QuizResult(code, score, correct, total, passed);
    }

    @GetMapping("/syllabus")
    public Syllabus syllabus(@AuthenticationPrincipal UserDetails pilote) {
        List<Lesson> all = lessons.findAllByOrderByModuleAscOrderIndexAsc();
        Map<String, LessonProgress> mine = progress.findByUsername(pilote.getUsername()).stream()
                .collect(Collectors.toMap(LessonProgress::getLessonCode, Function.identity(), (a, b) -> a));

        List<SyllabusItem> items = all.stream()
                .map(l -> {
                    LessonProgress p = mine.get(l.getCode());
                    boolean done = p != null && p.isCompleted();
                    Integer sc = p != null ? p.getQuizScore() : null;
                    return new SyllabusItem(l.getCode(), l.getModule(), l.getTitle(), l.getScenarioCode(), done, sc);
                })
                .toList();

        long completed = items.stream().filter(SyllabusItem::completed).count();
        int percent = all.isEmpty() ? 0 : (int) Math.round(100.0 * completed / all.size());
        return new Syllabus(percent, completed, all.size(), items);
    }

    private void requireLesson(String code) {
        lessons.findByCode(code)
                .orElseThrow(() -> new ResponseStatusException(HttpStatus.NOT_FOUND, "Leçon inconnue : " + code));
    }

    private LessonProgress upsert(String username, String lessonCode) {
        return progress.findByUsernameAndLessonCode(username, lessonCode).orElseGet(() -> {
            LessonProgress lp = new LessonProgress();
            lp.setUsername(username);
            lp.setLessonCode(lessonCode);
            return lp;
        });
    }
}
