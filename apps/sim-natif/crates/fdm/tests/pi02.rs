//! Vols de contrôle du Diam's PI 02 « Mamba » (monomoteur rapide de 300 ch,
//! quatre places, train tricycle) : on le fait voler et on vérifie qu'il se
//! range bien au-dessus du PI 01 dans des ordres de grandeur crédibles pour
//! sa classe (avions de tourisme rapides à moteur de 300 ch).
//!
//! `cargo test -p fdm --test pi02 -- --nocapture` affiche les mesures.

use fdm::{Aircraft, Controls, Simulation, State};

const DT: f32 = 1.0 / 120.0;
const MS_TO_KT: f32 = 1.943_84;
const MS_TO_FPM: f32 = 196.850_4;

fn pi02() -> Aircraft {
    Aircraft::from_toml(include_str!("../../../assets/aircraft/PI02/avion.toml")).expect("avion.toml du PI 02").aircraft
}

struct Autopilot {
    pitch_base: f32,
}

enum Mode {
    Altitude(f32),
    Vitesse(f32),
}

impl Autopilot {
    fn commande(&mut self, sim: &Simulation, mode: &Mode, throttle: f32, flaps: f32) -> Controls {
        let s = &sim.state;
        let vs = s.vertical_speed();
        let kt = sim.telemetry.airspeed * MS_TO_KT;
        let pitch_cmd = match *mode {
            Mode::Altitude(alt) => {
                let vs_cmd = (0.4 * (alt - s.altitude())).clamp(-4.0, 4.0);
                self.pitch_base += 0.6 * (vs_cmd - vs) * DT;
                self.pitch_base + 1.2 * (vs_cmd - vs)
            }
            Mode::Vitesse(v) => {
                self.pitch_base += 0.08 * (kt - v) * DT;
                self.pitch_base + 0.4 * (kt - v)
            }
        }
        .clamp(-15.0, 20.0);
        Controls {
            elevator: (0.06 * (pitch_cmd - s.pitch_deg()) - 0.4 * s.ang_vel.y).clamp(-1.0, 1.0),
            aileron: (-0.04 * s.roll_deg() - 0.15 * s.ang_vel.x).clamp(-1.0, 1.0),
            rudder: 0.0,
            throttle,
            flaps,
            brake: 0.0,
        }
    }
}

fn decrochage(flaps: f32) -> f32 {
    let mut sim = Simulation::new(pi02(), State::level_flight(300.0, 45.0));
    let mut ap = Autopilot { pitch_base: 2.0 };
    for _ in 0..(120 * 120) {
        let c = ap.commande(&sim, &Mode::Altitude(300.0), 0.0, flaps);
        sim.step(DT, c);
        if sim.telemetry.stalled {
            return sim.telemetry.airspeed * MS_TO_KT;
        }
    }
    panic!("pas de décrochage en 120 s");
}

fn vmax(alt: f32) -> f32 {
    let mut sim = Simulation::new(pi02(), State::level_flight(alt, 70.0));
    let mut ap = Autopilot { pitch_base: 1.0 };
    for _ in 0..(300 * 120) {
        let c = ap.commande(&sim, &Mode::Altitude(alt), 1.0, 0.0);
        sim.step(DT, c);
    }
    sim.telemetry.airspeed * MS_TO_KT
}

fn montee(kt: f32) -> f32 {
    let mut sim = Simulation::new(pi02(), State::level_flight(150.0, kt / MS_TO_KT));
    let mut ap = Autopilot { pitch_base: 4.0 };
    let mut alt0 = 0.0;
    for i in 0..(90 * 120) {
        if i == 60 * 120 {
            alt0 = sim.state.altitude();
        }
        let c = ap.commande(&sim, &Mode::Vitesse(kt), 1.0, 0.0);
        sim.step(DT, c);
    }
    (sim.state.altitude() - alt0) / 30.0 * MS_TO_FPM
}

fn finesse(kt: f32) -> f32 {
    let mut sim = Simulation::new(pi02(), State::level_flight(1500.0, kt / MS_TO_KT));
    sim.fail_engine();
    let mut ap = Autopilot { pitch_base: 0.0 };
    let (mut descente, mut horiz) = (0.0, 0.0);
    for i in 0..(120 * 120) {
        let c = ap.commande(&sim, &Mode::Vitesse(kt), 0.0, 0.0);
        sim.step(DT, c);
        if i >= 60 * 120 {
            descente += sim.state.velocity.z * DT;
            horiz += (sim.state.velocity.x.powi(2) + sim.state.velocity.y.powi(2)).sqrt() * DT;
        }
    }
    horiz / descente.max(1e-3)
}

fn roulage() -> f32 {
    let mut sim = Simulation::new(pi02(), State::on_ground());
    let x0 = sim.state.position.x;
    for _ in 0..(120 * 120) {
        let kt = sim.telemetry.airspeed * MS_TO_KT;
        let elevator = if kt > 65.0 { 0.45 } else { 0.0 };
        sim.step(DT, Controls { throttle: 1.0, elevator, ..Controls::default() });
        if !sim.telemetry.on_ground && kt > 50.0 {
            return sim.state.position.x - x0;
        }
    }
    panic!("pas de décollage en 120 s");
}

#[test]
fn pi02_vole_dans_sa_classe() {
    let m = [
        // (mesure, valeur, plage) — repères : monomoteurs rapides de 300 ch.
        ("décrochage lisse (kt vrais)", decrochage(0.0), (56.0, 70.0)),
        ("décrochage pleins volets (kt vrais)", decrochage(1.0), (50.0, 63.0)),
        ("roulage au décollage (m)", roulage(), (250.0, 480.0)),
        ("montée à 100 kt (ft/min)", montee(100.0), (950.0, 1500.0)),
        ("vitesse max à 300 m (kt)", vmax(300.0), (165.0, 190.0)),
        ("vitesse max à 2 400 m (kt vrais)", vmax(2400.0), (160.0, 195.0)),
        ("finesse en plané (105 kt)", finesse(105.0), (9.0, 13.0)),
    ];
    println!("\n=== Vols de contrôle PI 02 ===");
    let mut hors = Vec::new();
    for (nom, v, (lo, hi)) in m {
        println!("{nom:<38} {v:>8.1}   {lo}–{hi}");
        if !(lo..=hi).contains(&v) {
            hors.push(format!("{nom} = {v:.1} (attendu {lo}–{hi})"));
        }
    }
    assert!(hors.is_empty(), "hors plage : {hors:?}");
}
