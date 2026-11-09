//! sim-app — fenêtre 3D + instruments, par-dessus le coeur physique `fdm`.
//!
//! Ce binaire ne contient AUCUNE physique : il lit les commandes clavier, les
//! passe au simulateur `fdm`, puis dessine l'avion, le sol et le tableau de
//! bord. C'est la séparation classique d'un vrai simulateur : un moteur de vol
//! d'un côté, un moteur de rendu de l'autre.

use fdm::{Aircraft, Controls, Simulation, State};
use macroquad::prelude::*;

// Facteurs de conversion vers les unités de l'aéronautique.
const MS_TO_KT: f32 = 1.943_84; // m/s -> noeuds
const M_TO_FT: f32 = 3.280_84; // mètres -> pieds
const MS_TO_FPM: f32 = 196.850_4; // m/s -> pieds/minute

/// Repère monde NED (X Nord, Y Est, Z Bas) -> repère d'affichage (Y en haut).
fn to_render(v: [f32; 3]) -> Vec3 {
    // x_affichage = Est, y_affichage = altitude (-Bas), z_affichage = Nord
    vec3(v[1], -v[2], v[0])
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Académie de Pilotage — Simulateur natif (prototype)".to_owned(),
        window_width: 1280,
        window_height: 760,
        high_dpi: true,
        ..Default::default()
    }
}

struct Input {
    elevator: f32,
    aileron: f32,
    rudder: f32,
    throttle: f32,
}

impl Input {
    fn new() -> Self {
        Self { elevator: 0.0, aileron: 0.0, rudder: 0.0, throttle: 0.6 }
    }

    /// Fait tendre une commande vers `target` à vitesse `rate`.
    fn approach(value: f32, target: f32, rate: f32) -> f32 {
        if value < target {
            (value + rate).min(target)
        } else {
            (value - rate).max(target)
        }
    }

    fn update(&mut self, dt: f32) -> Controls {
        let rate = 1.8 * dt;

        // Tangage : ↑ piquer (-), ↓ cabrer (+), recentrage sinon.
        let e_tgt = if is_key_down(KeyCode::Down) {
            1.0
        } else if is_key_down(KeyCode::Up) {
            -1.0
        } else {
            0.0
        };
        self.elevator = Self::approach(self.elevator, e_tgt, rate);

        // Roulis : → droite (+), ← gauche (-).
        let a_tgt = if is_key_down(KeyCode::Right) {
            1.0
        } else if is_key_down(KeyCode::Left) {
            -1.0
        } else {
            0.0
        };
        self.aileron = Self::approach(self.aileron, a_tgt, rate);

        // Lacet : D droite (+), A gauche (-).
        let r_tgt = if is_key_down(KeyCode::D) {
            1.0
        } else if is_key_down(KeyCode::A) {
            -1.0
        } else {
            0.0
        };
        self.rudder = Self::approach(self.rudder, r_tgt, rate);

        // Gaz : W plus, S moins (ne se recentre pas).
        if is_key_down(KeyCode::W) {
            self.throttle = (self.throttle + 0.5 * dt).min(1.0);
        }
        if is_key_down(KeyCode::S) {
            self.throttle = (self.throttle - 0.5 * dt).max(0.0);
        }

        Controls {
            elevator: self.elevator,
            aileron: self.aileron,
            rudder: self.rudder,
            throttle: self.throttle,
        }
    }
}

fn reset_sim() -> Simulation {
    Simulation::new(Aircraft::cessna_172(), State::level_flight(300.0, 52.0))
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut sim = reset_sim();
    let mut input = Input::new();
    let mut paused = false;

    loop {
        // --- 1. Entrées ---
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::R) {
            sim = reset_sim();
            input = Input::new();
        }
        if is_key_pressed(KeyCode::Space) {
            paused = !paused;
        }

        let dt = get_frame_time().min(1.0 / 20.0); // borne : évite les sauts si lag
        let controls = input.update(dt);

        // --- 2. Physique ---
        if !paused {
            sim.step(dt, controls);
        }
        // Au contact du sol : petit "crash reset" pédagogique.
        if sim.state.altitude() <= 0.0 {
            sim = reset_sim();
            input = Input::new();
        }

        // --- 3. Rendu 3D ---
        let plane = to_render(sim.state.position_arr());
        let fwd = to_render(sim.state.forward()).normalize_or_zero();
        let up = to_render(sim.state.up_dir()).normalize_or_zero();
        let right = to_render(sim.state.right_dir()).normalize_or_zero();

        clear_background(Color::new(0.52, 0.70, 0.95, 1.0)); // ciel

        let cam = Camera3D {
            position: plane - fwd * 24.0 + up * 7.0,
            up,
            target: plane + fwd * 6.0,
            ..Default::default()
        };
        set_camera(&cam);

        // Sol : grand plan vert qui suit l'avion horizontalement.
        draw_plane(
            vec3(plane.x, 0.0, plane.z),
            vec2(3000.0, 3000.0),
            None,
            Color::new(0.30, 0.52, 0.28, 1.0),
        );

        // Repères au sol (pylônes) sur une grille, pour percevoir vitesse/altitude.
        let step = 150.0;
        let gx = (plane.x / step).round() * step;
        let gz = (plane.z / step).round() * step;
        for i in -8..=8 {
            for j in -8..=8 {
                let x = gx + i as f32 * step;
                let z = gz + j as f32 * step;
                draw_cube(vec3(x, 6.0, z), vec3(3.0, 12.0, 3.0), None, Color::new(0.75, 0.75, 0.78, 1.0));
            }
        }

        // L'avion, dessiné comme une croix orientée (fuselage, ailes, dérive).
        let nose = plane + fwd * 4.0;
        let tail = plane - fwd * 4.0;
        draw_line_3d(tail, nose, WHITE); // fuselage
        draw_line_3d(plane - right * 5.5, plane + right * 5.5, SKYBLUE); // ailes
        draw_line_3d(tail, tail + up * 2.2, ORANGE); // dérive
        draw_line_3d(tail - right * 2.0, tail + right * 2.0, ORANGE); // stab. horizontal
        draw_cube(plane, vec3(1.2, 1.0, 1.2), None, YELLOW); // fuselage central

        // --- 4. Instruments (2D, par-dessus) ---
        set_default_camera();
        draw_hud(&sim, &input, paused);

        next_frame().await;
    }
}

fn draw_hud(sim: &Simulation, input: &Input, paused: bool) {
    let s = &sim.state;
    let t = &sim.telemetry;

    // Bandeau semi-transparent.
    draw_rectangle(0.0, 0.0, 320.0, 250.0, Color::new(0.0, 0.0, 0.0, 0.45));

    let mut y = 28.0;
    let mut line = |label: &str, value: String| {
        draw_text(label, 16.0, y, 22.0, LIGHTGRAY);
        draw_text(&value, 150.0, y, 22.0, WHITE);
        y += 26.0;
    };
    line("Vitesse", format!("{:>5.0} kt", t.airspeed * MS_TO_KT));
    line("Altitude", format!("{:>5.0} ft", s.altitude() * M_TO_FT));
    line("Vario", format!("{:>5.0} ft/min", s.vertical_speed() * MS_TO_FPM));
    line("Cap", format!("{:>5.0} °", s.heading_deg()));
    line("Assiette", format!("{:>5.1} °", s.pitch_deg()));
    line("Inclinaison", format!("{:>5.1} °", s.roll_deg()));
    line("Incidence", format!("{:>5.1} °", t.alpha.to_degrees()));
    line("Gaz", format!("{:>5.0} %", input.throttle * 100.0));

    // Alerte de décrochage.
    if t.stalled {
        draw_text("DÉCROCHAGE", 16.0, 238.0, 30.0, RED);
    } else if paused {
        draw_text("PAUSE", 16.0, 238.0, 30.0, YELLOW);
    }

    // Aide commandes, en bas.
    let help = "Tangage ↑/↓   Roulis ←/→   Lacet A/D   Gaz W/S   Pause Espace   Reset R   Quitter Échap";
    draw_text(help, 16.0, screen_height() - 18.0, 20.0, Color::new(1.0, 1.0, 1.0, 0.85));

    // Réticule central + repère d'horizon simplifié.
    let (cx, cy) = (screen_width() / 2.0, screen_height() / 2.0);
    draw_line(cx - 14.0, cy, cx + 14.0, cy, 2.0, Color::new(0.0, 0.0, 0.0, 0.6));
    draw_line(cx, cy - 10.0, cx, cy + 10.0, 2.0, Color::new(0.0, 0.0, 0.0, 0.6));
}
