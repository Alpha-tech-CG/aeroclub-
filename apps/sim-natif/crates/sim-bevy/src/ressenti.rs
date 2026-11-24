//! Ressenti du vol : ce que le corps du pilote perçoit, rendu à l'écran (tête
//! qui bouge en vue cockpit) et dans les mains (vibreur de la manette).
//!
//! - **G** : facteur de charge mesuré sur la variation de vitesse de l'avion ;
//!   la tête s'enfonce sous les G positifs, se soulève sous les G négatifs, et
//!   part de côté quand le virage n'est pas coordonné (bille décentrée).
//! - **Turbulence et thermiques** : secousses aléatoires.
//! - **Roulage** : grondement selon la vitesse, plus fort sur l'herbe.
//! - **Toucher des roues** : un choc proportionnel au taux de chute.
//! - **Avant le décrochage** : vibrations (buffeting), l'avertissement réel.
//! - **Moteur** : légère vibration, plus marquée au démarrage.

use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;

use crate::flight::{FlightInput, Sim};

/// État du ressenti (lu par la caméra).
#[derive(Resource, Default)]
pub(crate) struct Ressenti {
    /// Facteur de charge vertical (G) et latéral, filtrés.
    pub(crate) nz: f32,
    pub(crate) ny: f32,
    /// Décalage de la tête (repère avion, m) et sa vitesse (ressort amorti).
    tete: Vec3,
    tete_v: Vec3,
    /// Secousses en cours (position, m ; rotation tangage/roulis, rad).
    pub(crate) secousse: Vec3,
    pub(crate) secousse_rot: Vec2,
    v_prec: Option<Vec3>,
    au_sol_prec: bool,
    /// Distance roulée au sol (m), pour les joints de dalles.
    parcouru: f32,
    t: f32,
    /// Choc du toucher des roues (0..1), qui s'amortit.
    choc: f32,
    vibreur: f32,
}

impl Ressenti {
    /// Décalage total de l'œil (repère avion) à ajouter en vue cockpit.
    pub(crate) fn oeil(&self) -> Vec3 {
        self.tete + self.secousse
    }
}

pub(crate) struct RessentiPlugin;

impl Plugin for RessentiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ressenti>().add_systems(Update, (ressentir, vibreur).chain().before(crate::camera::update_camera));
    }
}

/// Facteur de charge (vertical, latéral) à partir de deux vitesses (NED, m/s)
/// séparées de `dt`, l'avion orienté par `orientation` (repère avion → NED,
/// x avant, y droite, z bas).
pub(crate) fn facteur_charge(v0: Vec3, v1: Vec3, dt: f32, orientation: Quat) -> (f32, f32) {
    let a = (v1 - v0) / dt.max(1e-4);
    // Force spécifique ressentie = accélération − pesanteur (NED : z vers le bas).
    let f = a - Vec3::new(0.0, 0.0, 9.81);
    let corps = orientation.inverse() * f;
    (-corps.z / 9.81, corps.y / 9.81)
}

/// Bruit lisse dans [-1, 1] (somme de sinus incommensurables).
fn bruit(t: f32, graine: f32) -> f32 {
    0.5 * (t * 1.7 + graine).sin() + 0.3 * (t * 3.1 + graine * 2.3).sin() + 0.2 * (t * 5.9 + graine * 4.1).sin()
}

#[allow(clippy::too_many_arguments)]
fn ressentir(time: Res<Time>, sim: Res<Sim>, input: Res<FlightInput>, mut r: ResMut<Ressenti>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    r.t += dt;
    let st = &sim.0.state;
    let tel = &sim.0.telemetry;
    // Image de chargement (plus de 0,1 s) : rien de ressenti, on repart propre.
    if dt > 0.1 {
        r.v_prec = Some(st.velocity);
        r.au_sol_prec = tel.on_ground;
        return;
    }
    // G : mesurés sur la variation de vitesse, filtrés (pas de pic d'une image).
    // Un saut de vitesse énorme = avion replacé (situation, nouveau vol) : ce
    // n'est pas une accélération ressentie.
    let teleporte = r.v_prec.is_some_and(|v0| (st.velocity - v0).length() > 12.0);
    let (nz, ny) = match r.v_prec {
        Some(v0) if !teleporte => facteur_charge(v0, st.velocity, dt, st.orientation),
        _ => (1.0, 0.0),
    };
    if teleporte {
        r.tete = Vec3::ZERO;
        r.tete_v = Vec3::ZERO;
        r.au_sol_prec = tel.on_ground;
    }
    r.v_prec = Some(st.velocity);
    let k = (dt * 6.0).min(1.0);
    r.nz += (nz.clamp(-2.0, 5.0) - r.nz) * k;
    r.ny += (ny.clamp(-1.5, 1.5) - r.ny) * k;
    if r.nz == 0.0 && r.ny == 0.0 {
        r.nz = 1.0;
    }

    // Tête : ressort amorti vers la position imposée par les G (Bevy : y haut, x droite).
    let cible = Vec3::new((-r.ny * 0.035).clamp(-0.05, 0.05), (-(r.nz - 1.0) * 0.022).clamp(-0.07, 0.04), 0.0);
    let acc = (cible - r.tete) * 60.0 - r.tete_v * 11.0;
    r.tete_v += acc * dt;
    let v = r.tete_v;
    r.tete = (r.tete + v * dt).clamp(Vec3::splat(-0.08), Vec3::splat(0.06));

    // Toucher des roues : choc selon le taux de chute.
    let kt = tel.airspeed * 1.943_84;
    let vz = -st.velocity.z; // m/s, + vers le haut
    if tel.on_ground && !r.au_sol_prec {
        let choc = ((-vz) / 3.0).clamp(0.15, 1.0);
        r.choc = r.choc.max(choc);
        r.tete_v.y -= 0.35 * choc;
    }
    r.au_sol_prec = tel.on_ground;
    r.choc = (r.choc - dt * 2.5).max(0.0);

    // Secousses : turbulence/thermiques en vol, roulage au sol, buffeting, moteur.
    let t = r.t;
    let turbulence = if tel.on_ground { 0.0 } else { (sim.0.turbulence + sim.0.thermique).min(1.5) };
    let p = sim.0.state.position;
    let herbe = tel.on_ground && !crate::aerodrome::sur_revetement(p.x, p.y, 0.0);
    // Roulage : selon la vitesse SOL (le vent ne fait pas vibrer les roues), dès
    // qu'on avance ; joints des dalles de béton tous les 15 m, mottes sur l'herbe.
    let gs_kt = Vec2::new(st.velocity.x, st.velocity.y).length() * 1.943_84;
    let roulage = if tel.on_ground && gs_kt > 0.5 { (0.45 + gs_kt / 25.0).min(1.6) * if herbe { 2.0 } else { 1.0 } } else { 0.0 };
    if tel.on_ground && gs_kt > 0.5 {
        let avant = r.parcouru;
        r.parcouru += gs_kt / 1.943_84 * dt;
        let pas = if herbe { 4.0 + 3.0 * bruit(r.parcouru * 0.1, 29.0).abs() } else { 15.0 };
        if (r.parcouru / pas).floor() != (avant / pas).floor() {
            let joint = (0.05 + gs_kt / 120.0).min(0.25) * if herbe { 1.8 } else { 1.0 };
            r.choc = r.choc.max(joint);
            r.tete_v.y -= 0.12 * joint;
        }
    }
    let alpha_dec = sim.0.aircraft.alpha_stall;
    let buffet = if tel.on_ground { 0.0 } else { ((tel.alpha / alpha_dec - 0.85) / 0.15).clamp(0.0, 1.0) };
    let moteur = if tel.cranking { 1.0 } else if tel.engine_running { 0.15 + 0.2 * input.throttle } else { 0.0 };

    let lent = Vec3::new(bruit(t * 2.2, 1.0), bruit(t * 2.6, 7.0), 0.0) * 0.006 * turbulence;
    let grondement = Vec3::new(bruit(t * 23.0, 3.0), bruit(t * 29.0, 5.0), 0.0) * 0.0045 * roulage;
    let tremble = Vec3::new(0.0, bruit(t * 41.0, 9.0), 0.0) * (0.003 * buffet + 0.0006 * moteur);
    let choc = Vec3::new(0.0, bruit(t * 37.0, 11.0), 0.0) * 0.012 * r.choc;
    r.secousse = lent + grondement + tremble + choc;
    r.secousse_rot = Vec2::new(bruit(t * 2.0, 13.0), bruit(t * 1.7, 17.0)) * 0.006 * turbulence
        + Vec2::new(bruit(t * 19.0, 19.0), bruit(t * 17.0, 23.0)) * 0.0015 * (2.0 * buffet)
        // Au roulage, le nez pompe et l'avion se dandine sur ses amortisseurs.
        + Vec2::new(bruit(t * 6.0, 31.0), bruit(t * 4.5, 37.0)) * 0.0035 * roulage;

    // `ACADEMIE_RESSENTI_JOURNAL=1` : valeurs toutes les demi-secondes (essais).
    if std::env::var("ACADEMIE_RESSENTI_JOURNAL").is_ok() && (r.t * 2.0).floor() != ((r.t - dt) * 2.0).floor() {
        info!(
            "ressenti : {:.2} G, latéral {:+.2} G, tête {:+.3} m, secousse {:.4} m, choc {:.2}, buffeting {:.2}, roulage {:.2}, {:.0} kt",
            r.nz, r.ny, r.tete.y, r.secousse.length(), r.choc, buffet, roulage, kt
        );
    }
    r.vibreur = (0.35 * roulage + 0.9 * buffet + r.choc + 0.25 * turbulence + if tel.cranking { 0.4 } else { 0.0 }).min(1.0);
}

/// Vibreur de la manette : roulage, toucher, buffeting, turbulence, démarreur.
fn vibreur(
    time: Res<Time>,
    r: Res<Ressenti>,
    in_flight: Res<crate::pages::InFlight>,
    gamepads: Query<Entity, With<Gamepad>>,
    mut ev: EventWriter<GamepadRumbleRequest>,
    mut minuterie: Local<f32>,
) {
    *minuterie -= time.delta_secs();
    if *minuterie > 0.0 || !in_flight.0 {
        return;
    }
    *minuterie = 0.1;
    let f = r.vibreur;
    if f < 0.03 {
        return;
    }
    for gamepad in &gamepads {
        ev.send(GamepadRumbleRequest::Add {
            gamepad,
            intensity: GamepadRumbleIntensity { strong_motor: (f * f).min(1.0), weak_motor: f.min(1.0) },
            duration: std::time::Duration::from_millis(130),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palier_un_g_et_virage_a_60_degres_deux_g() {
        // Palier : vitesse constante, ailes à plat → 1 G.
        let v = Vec3::new(50.0, 0.0, 0.0);
        let (nz, ny) = facteur_charge(v, v, 0.02, Quat::IDENTITY);
        assert!((nz - 1.0).abs() < 1e-3 && ny.abs() < 1e-3);
        // Virage en palier à 60° d'inclinaison : accélération centripète
        // horizontale = g·tan 60° → 2 G sous le siège.
        let phi = 60f32.to_radians();
        let ac = 9.81 * phi.tan();
        let rot = Quat::from_rotation_x(phi); // roulis à droite (x avant)
        let v1 = v + Vec3::new(0.0, ac * 0.02, 0.0);
        let (nz, ny) = facteur_charge(v, v1, 0.02, rot);
        assert!((nz - 2.0).abs() < 0.02, "{nz}");
        assert!(ny.abs() < 0.02, "virage coordonné : bille au centre ({ny})");
    }

    #[test]
    fn chute_libre_zero_g() {
        let v0 = Vec3::new(50.0, 0.0, 0.0);
        let v1 = v0 + Vec3::new(0.0, 0.0, 9.81 * 0.1);
        let (nz, _) = facteur_charge(v0, v1, 0.1, Quat::IDENTITY);
        assert!(nz.abs() < 1e-3);
    }
}
