package fr.academiepilotage.backend.progression;

import jakarta.persistence.Column;
import jakarta.persistence.Entity;
import jakarta.persistence.GeneratedValue;
import jakarta.persistence.GenerationType;
import jakarta.persistence.Id;
import jakarta.persistence.Index;
import jakarta.persistence.Table;
import java.time.Instant;

/**
 * Une entrée de carnet de vol d'un pilote : avion, scénario, durée et qualité du
 * toucher. Permet de suivre la progression (heures, scénarios réussis).
 *
 * <p>Vie privée : ces données sont celles du compte lui-même, créées à sa
 * demande (enregistrer son vol). On ne stocke rien d'autre que le nécessaire.
 */
@Entity
@Table(name = "flight_log", indexes = @Index(name = "idx_flight_log_user", columnList = "username"))
public class FlightLog {

    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;

    @Column(nullable = false, length = 40)
    private String username;

    @Column(name = "aircraft_code", nullable = false, length = 16)
    private String aircraftCode;

    @Column(name = "scenario_code", length = 32)
    private String scenarioCode;

    @Column(name = "duration_minutes", nullable = false)
    private double durationMinutes;

    /** Taux de chute au toucher (ft/min) ; null si pas d'atterrissage noté. */
    @Column(name = "landing_sink_fpm")
    private Double landingSinkFpm;

    @Column(name = "created_at", nullable = false)
    private Instant createdAt = Instant.now();

    public Long getId() {
        return id;
    }

    public String getUsername() {
        return username;
    }

    public void setUsername(String username) {
        this.username = username;
    }

    public String getAircraftCode() {
        return aircraftCode;
    }

    public void setAircraftCode(String aircraftCode) {
        this.aircraftCode = aircraftCode;
    }

    public String getScenarioCode() {
        return scenarioCode;
    }

    public void setScenarioCode(String scenarioCode) {
        this.scenarioCode = scenarioCode;
    }

    public double getDurationMinutes() {
        return durationMinutes;
    }

    public void setDurationMinutes(double durationMinutes) {
        this.durationMinutes = durationMinutes;
    }

    public Double getLandingSinkFpm() {
        return landingSinkFpm;
    }

    public void setLandingSinkFpm(Double landingSinkFpm) {
        this.landingSinkFpm = landingSinkFpm;
    }

    public Instant getCreatedAt() {
        return createdAt;
    }

    public void setCreatedAt(Instant createdAt) {
        this.createdAt = createdAt;
    }
}
