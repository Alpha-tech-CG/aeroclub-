//! Vols de référence : on fait VOLER le modèle (pilote automatique de test) et
//! on compare ses performances aux ordres de grandeur publiés pour un
//! monomoteur école de type Cessna 172 (niveau de la mer, atmosphère standard,
//! masse max ≈ 1 100 kg). Recommandé par `docs/etude-msfs2020.md` §6 (étape 0).
//!
//! Ce ne sont pas des données constructeur exactes : les tolérances sont larges
//! et servent de garde-fou. Si un réglage d'avion (fichier `avion.toml`) ou une
//! évolution du modèle fait sortir une valeur de sa plage, le test le dit.
//!
//! `cargo test -p fdm --test vols_de_reference -- --nocapture` affiche les mesures.

use fdm::{Aircraft, Controls, Simulation, State};

const DT: f32 = 1.0 / 120.0;
const MS_TO_KT: f32 = 1.943_84;
const MS_TO_FPM: f32 = 196.850_4;

fn c172() -> Aircraft {
    Aircraft::from_toml(include_str!("../../../assets/aircraft/C172/avion.toml"))
        .expect("avion.toml du C172")
        .aircraft
}

/// Pilote automatique de test : ailes à plat, et profondeur pour tenir soit
/// une altitude (palier), soit une vitesse (montée, plané).
struct Autopilot {
    pitch_base: f32,
}

enum Mode {
    Altitude(f32),
    Vitesse(f32),
}

impl Autopilot {
    fn new() -> Self {
        Self { pitch_base: 2.0 }
    }

    fn commande(&mut self, sim: &Simulation, mode: &Mode, throttle: f32, flaps: f32) -> Controls {
        let s = &sim.state;
        let vs = s.vertical_speed();
        let pitch = s.pitch_deg();
        let kt = sim.telemetry.airspeed * MS_TO_KT;
        let pitch_cmd = match *mode {
            Mode::Altitude(alt) => {
                let vs_cmd = (0.4 * (alt - s.altitude())).clamp(-4.0, 4.0);
                self.pitch_base += 0.6 * (vs_cmd - vs) * DT;
                self.pitch_base + 1.2 * (vs_cmd - vs)
            }
            Mode::Vitesse(v) => {
                // Trop lent → on rend la main (nez plus bas).
                self.pitch_base += 0.08 * (kt - v) * DT;
                self.pitch_base + 0.4 * (kt - v)
            }
        }
        .clamp(-15.0, 20.0);
        let q = s.ang_vel.y;
        let p = s.ang_vel.x;
        Controls {
            elevator: (0.06 * (pitch_cmd - pitch) - 0.4 * q).clamp(-1.0, 1.0),
            aileron: (-0.04 * s.roll_deg() - 0.15 * p).clamp(-1.0, 1.0),
            rudder: 0.0,
            throttle,
            flaps,
            brake: 0.0,
        }
    }
}

/// Vitesse (kt) à laquelle l'alarme de décrochage se déclenche, moteur réduit,
/// en tenant l'altitude jusqu'à ce que l'aile décroche.
fn vitesse_decrochage(flaps: f32) -> f32 {
    let mut sim = Simulation::new(c172(), State::level_flight(300.0, 40.0));
    let mut ap = Autopilot::new();
    for _ in 0..(120 * 120) {
        let c = ap.commande(&sim, &Mode::Altitude(300.0), 0.0, flaps);
        sim.step(DT, c);
        if sim.telemetry.stalled {
            return sim.telemetry.airspeed * MS_TO_KT;
        }
    }
    panic!("pas de décrochage en 120 s");
}

struct Mesures {
    vs_lisse: f32,
    vs_volets: f32,
    roulage_m: f32,
    montee_fpm: f32,
    vmax_kt: f32,
    plane_fpm: f32,
    finesse: f32,
}

fn mesurer() -> Mesures {
    let vs_lisse = vitesse_decrochage(0.0);
    let vs_volets = vitesse_decrochage(1.0);

    // Décollage : plein gaz, rotation à 55 kt, distance jusqu'au décollage.
    let mut sim = Simulation::new(c172(), State::on_ground());
    let x0 = sim.state.position.x;
    let mut roulage = None;
    for _ in 0..(90 * 120) {
        let kt = sim.telemetry.airspeed * MS_TO_KT;
        let elevator = if kt > 55.0 { 0.45 } else { 0.0 };
        sim.step(DT, Controls { throttle: 1.0, elevator, ..Controls::default() });
        if !sim.telemetry.on_ground && kt > 40.0 {
            roulage = Some(sim.state.position.x - x0);
            break;
        }
    }
    let roulage_m = roulage.expect("pas de décollage en 90 s");

    // Montée à Vy (74 kt), plein gaz : taux moyen sur 30 s après stabilisation.
    let mut sim = Simulation::new(c172(), State::level_flight(150.0, 38.0));
    let mut ap = Autopilot::new();
    let mut alt0 = 0.0;
    for i in 0..(90 * 120) {
        if i == 60 * 120 {
            alt0 = sim.state.altitude();
        }
        let c = ap.commande(&sim, &Mode::Vitesse(74.0), 1.0, 0.0);
        sim.step(DT, c);
    }
    let montee_fpm = (sim.state.altitude() - alt0) / 30.0 * MS_TO_FPM;

    // Vitesse max en palier, plein gaz, à 300 m.
    let mut sim = Simulation::new(c172(), State::level_flight(300.0, 50.0));
    let mut ap = Autopilot::new();
    for _ in 0..(240 * 120) {
        let c = ap.commande(&sim, &Mode::Altitude(300.0), 1.0, 0.0);
        sim.step(DT, c);
    }
    let vmax_kt = sim.telemetry.airspeed * MS_TO_KT;

    // Plané moteur coupé à 68 kt : finesse = distance horizontale / hauteur perdue.
    let mut sim = Simulation::new(c172(), State::level_flight(1500.0, 35.0));
    sim.fail_engine();
    let mut ap = Autopilot::new();
    let (mut descente, mut horiz) = (0.0, 0.0);
    for i in 0..(120 * 120) {
        let c = ap.commande(&sim, &Mode::Vitesse(68.0), 0.0, 0.0);
        sim.step(DT, c);
        if i >= 60 * 120 {
            descente += sim.state.velocity.z * DT; // NED : z positif vers le bas
            horiz += (sim.state.velocity.x.powi(2) + sim.state.velocity.y.powi(2)).sqrt() * DT;
        }
    }
    Mesures {
        vs_lisse,
        vs_volets,
        roulage_m,
        montee_fpm,
        vmax_kt,
        plane_fpm: descente / 60.0 * MS_TO_FPM,
        finesse: horiz / descente.max(1e-3),
    }
}

/// (mesure, valeur, référence réelle approx., plage acceptée).
/// Vitesses de décrochage en vitesse VRAIE (CAS) : le manuel donne 48 / 40 kt
/// *indiqués*, soit ≈ 53 / 48 kt réels (erreur de l'anémomètre aux grands angles).
/// Plages à ±15 % autour de la référence depuis le recalage du 12/11/2026.
fn tableau(m: &Mesures) -> Vec<(&'static str, f32, f32, (f32, f32))> {
    vec![
        ("décrochage lisse (kt)", m.vs_lisse, 53.0, (45.0, 61.0)),
        ("décrochage pleins volets (kt)", m.vs_volets, 48.0, (40.0, 55.0)),
        ("roulage au décollage (m)", m.roulage_m, 290.0, (245.0, 335.0)),
        ("montée à Vy 74 kt (ft/min)", m.montee_fpm, 730.0, (620.0, 840.0)),
        ("vitesse max en palier (kt)", m.vmax_kt, 125.0, (106.0, 144.0)),
        ("taux de descente en plané (ft/min)", m.plane_fpm, 750.0, (640.0, 860.0)),
        ("finesse en plané", m.finesse, 9.0, (7.7, 10.3)),
    ]
}

#[test]
fn performances_dans_les_plages() {
    let m = mesurer();
    println!("\n=== Vols de référence C172 ===");
    println!("{:<36} {:>8} {:>9} {:>7}   plage", "mesure", "modèle", "référence", "écart");
    let mut hors = Vec::new();
    for (nom, v, reference, (lo, hi)) in tableau(&m) {
        let ecart = (v - reference) / reference * 100.0;
        println!("{nom:<36} {v:>8.1} {reference:>9.1} {ecart:>+6.0} %   {lo}–{hi}");
        if !(lo..=hi).contains(&v) {
            hors.push(format!("{nom} = {v:.1} (plage {lo}–{hi})"));
        }
    }
    assert!(hors.is_empty(), "hors plage : {}", hors.join(" ; "));
}
