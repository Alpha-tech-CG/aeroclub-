//! sim-app — fenêtre 3D + instruments, par-dessus le coeur physique `fdm`.
//!
//! Ce binaire ne contient AUCUNE physique : il lit les commandes clavier, les
//! passe au simulateur `fdm`, puis dessine l'avion, la piste, le sol et le
//! tableau de bord. C'est la séparation classique d'un vrai simulateur : un
//! moteur de vol d'un côté, un moteur de rendu de l'autre.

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

/// État des commandes, avec retour au neutre pour les axes qui se recentrent.
struct Input {
    elevator: f32,
    aileron: f32,
    rudder: f32,
    throttle: f32,
    flaps: f32,
}

impl Input {
    fn new() -> Self {
        // On démarre moteur coupé, à l'arrêt sur la piste.
        Self { elevator: 0.0, aileron: 0.0, rudder: 0.0, throttle: 0.0, flaps: 0.0 }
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
        let e_tgt = (is_key_down(KeyCode::Down) as i32 - is_key_down(KeyCode::Up) as i32) as f32;
        self.elevator = Self::approach(self.elevator, e_tgt, rate);

        // Roulis : → droite (+), ← gauche (-).
        let a_tgt = (is_key_down(KeyCode::Right) as i32 - is_key_down(KeyCode::Left) as i32) as f32;
        self.aileron = Self::approach(self.aileron, a_tgt, rate);

        // Lacet : D droite (+), A gauche (-).
        let r_tgt = (is_key_down(KeyCode::D) as i32 - is_key_down(KeyCode::A) as i32) as f32;
        self.rudder = Self::approach(self.rudder, r_tgt, rate);

        // Gaz : W plus, S moins (ne se recentre pas).
        if is_key_down(KeyCode::W) {
            self.throttle = (self.throttle + 0.5 * dt).min(1.0);
        }
        if is_key_down(KeyCode::S) {
            self.throttle = (self.throttle - 0.5 * dt).max(0.0);
        }

        // Volets : F sortir, V rentrer.
        if is_key_down(KeyCode::F) {
            self.flaps = (self.flaps + 0.6 * dt).min(1.0);
        }
        if is_key_down(KeyCode::V) {
            self.flaps = (self.flaps - 0.6 * dt).max(0.0);
        }

        Controls {
            elevator: self.elevator,
            aileron: self.aileron,
            rudder: self.rudder,
            throttle: self.throttle,
            flaps: self.flaps,
            // Freins : B maintenu.
            brake: if is_key_down(KeyCode::B) { 1.0 } else { 0.0 },
        }
    }
}

fn reset_sim() -> Simulation {
    // On démarre à l'arrêt sur la piste : au joueur de mettre les gaz et décoller.
    Simulation::new(Aircraft::cessna_172(), State::on_ground())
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

        // Piste : bande grise orientée Nord-Sud (axe Z d'affichage), à l'origine.
        draw_plane(vec3(0.0, 0.05, 0.0), vec2(15.0, 600.0), None, Color::new(0.18, 0.18, 0.20, 1.0));
        // Marques d'axe de piste (traits blancs réguliers).
        for i in -10..=10 {
            let z = i as f32 * 25.0;
            draw_line_3d(vec3(0.0, 0.07, z), vec3(0.0, 0.07, z + 12.0), WHITE);
        }

        // Repères au sol (pylônes) sur une grille, pour percevoir vitesse/altitude.
        let step = 150.0;
        let gx = (plane.x / step).round() * step;
        let gz = (plane.z / step).round() * step;
        for i in -8..=8 {
            for j in -8..=8 {
                let x = gx + i as f32 * step;
                let z = gz + j as f32 * step;
                if x.abs() < 20.0 {
                    continue; // ne pas planter de pylônes sur la piste
                }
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
        draw_attitude(&sim.state);

        next_frame().await;
    }
}

fn draw_hud(sim: &Simulation, input: &Input, paused: bool) {
    let s = &sim.state;
    let t = &sim.telemetry;

    draw_rectangle(0.0, 0.0, 330.0, 278.0, Color::new(0.0, 0.0, 0.0, 0.45));

    let mut y = 28.0;
    let mut line = |label: &str, value: String| {
        draw_text(label, 16.0, y, 22.0, LIGHTGRAY);
        draw_text(&value, 160.0, y, 22.0, WHITE);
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
    line("Volets", format!("{:>5.0} %", input.flaps * 100.0));

    // États : décrochage / au sol / pause.
    if t.stalled {
        draw_text("DÉCROCHAGE", 16.0, 268.0, 28.0, RED);
    } else if t.on_ground {
        draw_text("AU SOL", 16.0, 268.0, 26.0, Color::new(0.6, 0.9, 0.6, 1.0));
    }
    if paused {
        draw_text("PAUSE", 200.0, 268.0, 26.0, YELLOW);
    }

    let help = "Tangage ↑/↓   Roulis ←/→   Lacet A/D   Gaz W/S   Volets F/V   Freins B   Pause Espace   Reset R   Quitter Échap";
    draw_text(help, 16.0, screen_height() - 16.0, 19.0, Color::new(1.0, 1.0, 1.0, 0.85));
}

/// Horizon artificiel simplifié (bas-droite) : ligne d'horizon qui s'incline
/// avec le roulis et se décale avec l'assiette, + symbole avion fixe.
fn draw_attitude(s: &State) {
    let size = 150.0;
    let bx = screen_width() - size - 20.0;
    let by = screen_height() - size - 20.0;
    let cx = bx + size / 2.0;
    let cy = by + size / 2.0;

    draw_rectangle(bx, by, size, size, Color::new(0.05, 0.05, 0.09, 0.75));

    let roll = s.roll_deg().to_radians();
    let pitch = s.pitch_deg().clamp(-38.0, 38.0);
    let ppd = 1.8; // pixels par degré d'assiette

    let along = vec2(roll.cos(), roll.sin()); // le long des ailes (écran)
    let updown = vec2(-roll.sin(), roll.cos()); // vers le bas-écran quand l'assiette monte
    let center = vec2(cx, cy);
    let hc = center + updown * (pitch * ppd); // centre de la ligne d'horizon
    let half = size * 0.46;

    // Échelons d'assiette (±10°, ±20°) pour donner le sens du tangage.
    for mark in [-20.0, -10.0, 10.0, 20.0] {
        let rc = center + updown * ((pitch - mark) * ppd);
        let len = if (mark as i32).abs() == 10 { half * 0.45 } else { half * 0.28 };
        let a = rc - along * len;
        let b = rc + along * len;
        draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(1.0, 1.0, 1.0, 0.5));
    }

    // Ligne d'horizon.
    let p1 = hc - along * half;
    let p2 = hc + along * half;
    draw_line(p1.x, p1.y, p2.x, p2.y, 2.0, SKYBLUE);

    // Symbole avion fixe (repère de l'appareil).
    draw_line(cx - 24.0, cy, cx - 8.0, cy, 3.0, YELLOW);
    draw_line(cx + 8.0, cy, cx + 24.0, cy, 3.0, YELLOW);
    draw_circle(cx, cy, 2.5, YELLOW);

    draw_rectangle_lines(bx, by, size, size, 2.0, Color::new(0.6, 0.6, 0.65, 1.0));
    draw_text("Horizon", bx + 6.0, by + 18.0, 18.0, Color::new(1.0, 1.0, 1.0, 0.7));
}
