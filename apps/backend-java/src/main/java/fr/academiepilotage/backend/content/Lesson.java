package fr.academiepilotage.backend.content;

import jakarta.persistence.Column;
import jakarta.persistence.Entity;
import jakarta.persistence.GeneratedValue;
import jakarta.persistence.GenerationType;
import jakarta.persistence.Id;
import jakarta.persistence.Table;

/**
 * Une leçon théorique du cursus : rattachée à un module, avec un contenu de
 * cours et, en option, un scénario pratique à voler dans le simulateur.
 */
@Entity
@Table(name = "lesson")
public class Lesson {

    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;

    @Column(nullable = false, unique = true, length = 40)
    private String code;

    /** Module du cursus (ex. AERODYNAMIQUE, METEO, NAVIGATION, SYSTEMES, PROCEDURES). */
    @Column(nullable = false, length = 40)
    private String module;

    @Column(nullable = false, length = 120)
    private String title;

    @Column(name = "order_index", nullable = false)
    private int orderIndex;

    @Column(length = 500)
    private String summary;

    @Column(length = 4000)
    private String content;

    /** Scénario pratique associé (code du catalogue), facultatif. */
    @Column(name = "scenario_code", length = 32)
    private String scenarioCode;

    public Long getId() {
        return id;
    }

    public String getCode() {
        return code;
    }

    public void setCode(String code) {
        this.code = code;
    }

    public String getModule() {
        return module;
    }

    public void setModule(String module) {
        this.module = module;
    }

    public String getTitle() {
        return title;
    }

    public void setTitle(String title) {
        this.title = title;
    }

    public int getOrderIndex() {
        return orderIndex;
    }

    public void setOrderIndex(int orderIndex) {
        this.orderIndex = orderIndex;
    }

    public String getSummary() {
        return summary;
    }

    public void setSummary(String summary) {
        this.summary = summary;
    }

    public String getContent() {
        return content;
    }

    public void setContent(String content) {
        this.content = content;
    }

    public String getScenarioCode() {
        return scenarioCode;
    }

    public void setScenarioCode(String scenarioCode) {
        this.scenarioCode = scenarioCode;
    }
}
