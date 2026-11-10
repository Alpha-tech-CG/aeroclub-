package fr.academiepilotage.backend.progression;

import jakarta.validation.Valid;
import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.PositiveOrZero;
import java.util.List;
import java.util.Objects;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.security.core.userdetails.UserDetails;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * Carnet de vol et progression du pilote connecté. Routes protégées (JWT) : un
 * pilote ne voit et n'écrit que ses propres vols (identifiés par son username).
 */
@RestController
@RequestMapping("/api/me/flights")
public class ProgressionController {

    private final FlightLogRepository repo;

    public ProgressionController(FlightLogRepository repo) {
        this.repo = repo;
    }

    public record RecordFlightRequest(
            @NotBlank String aircraftCode,
            String scenarioCode,
            @PositiveOrZero double durationMinutes,
            Double landingSinkFpm) {}

    public record FlightLogView(
            Long id,
            String aircraftCode,
            String scenarioCode,
            double durationMinutes,
            Double landingSinkFpm,
            String at) {}

    public record Stats(long flights, double totalHours, Double bestLandingFpm, long scenariosCompleted) {}

    @PostMapping
    public FlightLogView record(
            @AuthenticationPrincipal UserDetails pilote,
            @Valid @RequestBody RecordFlightRequest req) {
        FlightLog log = new FlightLog();
        log.setUsername(pilote.getUsername());
        log.setAircraftCode(req.aircraftCode());
        log.setScenarioCode(req.scenarioCode());
        log.setDurationMinutes(req.durationMinutes());
        log.setLandingSinkFpm(req.landingSinkFpm());
        repo.save(log);
        return view(log);
    }

    @GetMapping
    public List<FlightLogView> list(@AuthenticationPrincipal UserDetails pilote) {
        return repo.findByUsernameOrderByCreatedAtDesc(pilote.getUsername())
                .stream()
                .map(this::view)
                .toList();
    }

    @GetMapping("/stats")
    public Stats stats(@AuthenticationPrincipal UserDetails pilote) {
        List<FlightLog> logs = repo.findByUsernameOrderByCreatedAtDesc(pilote.getUsername());
        double minutes = logs.stream().mapToDouble(FlightLog::getDurationMinutes).sum();
        Double best = logs.stream()
                .map(FlightLog::getLandingSinkFpm)
                .filter(Objects::nonNull)
                .min(Double::compareTo)
                .orElse(null);
        long scenarios = logs.stream()
                .map(FlightLog::getScenarioCode)
                .filter(s -> s != null && !s.isBlank())
                .distinct()
                .count();
        double hours = Math.round(minutes / 6.0) / 10.0; // minutes -> heures, 1 décimale
        return new Stats(logs.size(), hours, best, scenarios);
    }

    private FlightLogView view(FlightLog l) {
        return new FlightLogView(
                l.getId(),
                l.getAircraftCode(),
                l.getScenarioCode(),
                l.getDurationMinutes(),
                l.getLandingSinkFpm(),
                l.getCreatedAt().toString());
    }
}
