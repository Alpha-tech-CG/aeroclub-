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
/// 8 000 ft en mètres.
const PIEDS_8000: f32 = 2438.4;
/// Volets 10° (le braquage est normalisé sur 30°).
const VOLETS_10: f32 = 1.0 / 3.0;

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
    passage_15m_m: f32,
    atterrissage_m: f32,
    montee_fpm: f32,
    montee_8000_fpm: f32,
    vmax_kt: f32,
    vmax_8000_kt: f32,
    plane_fpm: f32,
    finesse: f32,
}

fn mesurer() -> Mesures {
    let vs_lisse = vitesse_decrochage(0.0);
    let vs_volets = vitesse_decrochage(1.0);

    // Décollage court du manuel : volets 10°, plein gaz, rotation à 51 kt,
    // puis montée à 57 kt ; roulage, puis distance au passage des 15 m (50 ft).
    let mut sim = Simulation::new(c172(), State::on_ground());
    let x0 = sim.state.position.x;
    let z0 = sim.state.altitude();
    let (mut roulage, mut passage) = (None, None);
    let mut ap = Autopilot::new();
    for _ in 0..(120 * 120) {
        let kt = sim.telemetry.airspeed * MS_TO_KT;
        let c = if roulage.is_none() {
            let elevator = if kt > 51.0 { 0.45 } else { 0.0 };
            Controls { throttle: 1.0, elevator, flaps: VOLETS_10, ..Controls::default() }
        } else {
            ap.commande(&sim, &Mode::Vitesse(57.0), 1.0, VOLETS_10)
        };
        sim.step(DT, c);
        if roulage.is_none() && !sim.telemetry.on_ground && kt > 40.0 {
            roulage = Some(sim.state.position.x - x0);
            ap.pitch_base = sim.state.pitch_deg();
        }
        if roulage.is_some() && sim.state.altitude() - z0 > 15.24 {
            passage = Some(sim.state.position.x - x0);
            break;
        }
    }
    let roulage_m = roulage.expect("pas de décollage en 120 s");
    let passage_15m_m = passage.expect("15 m jamais atteints");

    // Atterrissage : posé à 47 kt pleins volets, réduit, freinage maximal.
    let mut st = State::on_ground();
    st.velocity.x = 47.0 / MS_TO_KT;
    let mut sim = Simulation::new(c172(), st);
    let x0 = sim.state.position.x;
    for _ in 0..(60 * 120) {
        sim.step(DT, Controls { throttle: 0.0, flaps: 1.0, brake: 1.0, elevator: -0.2, ..Controls::default() });
        if sim.state.velocity.x < 0.3 {
            break;
        }
    }
    let atterrissage_m = sim.state.position.x - x0;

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

    // Même montée à 8 000 ft (72 kt) : la puissance chute avec l'air raréfié.
    let mut sim = Simulation::new(c172(), State::level_flight(PIEDS_8000, 37.0));
    let mut ap = Autopilot::new();
    for i in 0..(90 * 120) {
        if i == 60 * 120 {
            alt0 = sim.state.altitude();
        }
        let c = ap.commande(&sim, &Mode::Vitesse(72.0), 1.0, 0.0);
        sim.step(DT, c);
    }
    let montee_8000_fpm = (sim.state.altitude() - alt0) / 30.0 * MS_TO_FPM;

    // Vitesse max en palier, plein gaz, à 300 m.
    let mut sim = Simulation::new(c172(), State::level_flight(300.0, 50.0));
    let mut ap = Autopilot::new();
    for _ in 0..(240 * 120) {
        let c = ap.commande(&sim, &Mode::Altitude(300.0), 1.0, 0.0);
        sim.step(DT, c);
    }
    let vmax_kt = sim.telemetry.airspeed * MS_TO_KT;

    // Vitesse vraie plein gaz en palier à 8 000 ft (≈ 2 700 tr/min, ~80 %).
    let mut sim = Simulation::new(c172(), State::level_flight(PIEDS_8000, 55.0));
    let mut ap = Autopilot::new();
    for _ in 0..(300 * 120) {
        let c = ap.commande(&sim, &Mode::Altitude(PIEDS_8000), 1.0, 0.0);
        sim.step(DT, c);
    }
    let vmax_8000_kt = sim.telemetry.airspeed * MS_TO_KT;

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
        passage_15m_m,
        atterrissage_m,
        montee_fpm,
        montee_8000_fpm,
        vmax_kt,
        vmax_8000_kt,
        plane_fpm: descente / 60.0 * MS_TO_FPM,
        finesse: horiz / descente.max(1e-3),
    }
}

/// (mesure, valeur, référence du manuel, plage acceptée).
///
/// Références : manuel de vol (POH) du Cessna 172S, 2 550 lb (1 157 kg),
/// atmosphère standard, vent nul, piste sèche en dur.
/// - Décrochage : 48 / 40 kt *indiqués* (lisse / volets 30°), soit ≈ 53 / 48 kt
///   en vitesse vraie (erreur de l'anémomètre aux grands angles).
/// - Décollage court, volets 10° : roulage 960 ft (293 m), 15 m passés à
///   1 630 ft (497 m).
/// - Atterrissage court, volets 30° : roulage 575 ft (175 m).
/// - Montée max : 730 ft/min au niveau de la mer, 405 ft/min à 8 000 ft.
/// - Vitesse max au niveau de la mer 126 kt ; à 8 000 ft, 2 700 tr/min ≈ 124 kt vrais.
/// - Plané : 68 kt, ≈ 1,5 NM par 1 000 ft (finesse ≈ 9).
/// Plages : ±10 % (±12 % pour les distances, sensibles à la technique).
fn tableau(m: &Mesures) -> Vec<(&'static str, f32, f32, (f32, f32))> {
    fn plage(r: f32, tol: f32) -> (f32, f32) {
        (r * (1.0 - tol), r * (1.0 + tol))
    }
    vec![
        ("décrochage lisse (kt)", m.vs_lisse, 53.0, plage(53.0, 0.10)),
        ("décrochage pleins volets (kt)", m.vs_volets, 48.0, plage(48.0, 0.10)),
        ("roulage au décollage (m)", m.roulage_m, 293.0, plage(293.0, 0.12)),
        ("décollage, passage des 15 m (m)", m.passage_15m_m, 497.0, plage(497.0, 0.12)),
        ("roulage à l'atterrissage (m)", m.atterrissage_m, 175.0, plage(175.0, 0.12)),
        ("montée max, niveau mer (ft/min)", m.montee_fpm, 730.0, plage(730.0, 0.10)),
        ("montée max, 8 000 ft (ft/min)", m.montee_8000_fpm, 405.0, plage(405.0, 0.12)),
        ("vitesse max, niveau mer (kt)", m.vmax_kt, 126.0, plage(126.0, 0.06)),
        ("vitesse max, 8 000 ft (kt vrais)", m.vmax_8000_kt, 124.0, plage(124.0, 0.06)),
        ("taux de descente en plané (ft/min)", m.plane_fpm, 750.0, plage(750.0, 0.10)),
        ("finesse en plané", m.finesse, 9.0, plage(9.0, 0.10)),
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
