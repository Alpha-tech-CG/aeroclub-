package fr.academiepilotage.backend.catalog;

import java.util.List;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/** Catalogue public : avions et scénarios disponibles. */
@RestController
@RequestMapping("/api/catalog")
public class CatalogController {

    private final AircraftRepository aircraft;
    private final ScenarioRepository scenarios;

    public CatalogController(AircraftRepository aircraft, ScenarioRepository scenarios) {
        this.aircraft = aircraft;
        this.scenarios = scenarios;
    }

    @GetMapping("/aircraft")
    public List<Aircraft> aircraft() {
        return aircraft.findAll();
    }

    @GetMapping("/scenarios")
    public List<Scenario> scenarios() {
        return scenarios.findAll();
    }
}
