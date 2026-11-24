//! Outil de développement : vol de convoyage automatique Brazzaville → Pointe-Noire.
//!
//! `ACADEMIE_CONVOYAGE=dossier` (avec `ACADEMIE_FIGER=1`, `ACADEMIE_VOL=air`,
//! `ACADEMIE_VUE=cockpit`) promène l'avion le long d'une route réelle, en accéléré
//! (ni physique ni pilote : la trajectoire est imposée), à travers les vraies
//! bascules de région. Tous les 30 km il s'arrête quelques secondes, le temps que
//! le décor se charge, enregistre la vue cockpit et la vue satellite, et note dans
//! `journal.tsv` la position, la région, le sol et la pire image depuis l'arrêt
//! précédent. Le jeu se ferme à l'arrivée.
//!
//! `ACADEMIE_CONVOYAGE_CONTINU=<m/s>` : vol SANS AUCUN arrêt ni capture, à cette
//! vitesse, pour juger la fluidité à l'œil ; `continu.tsv` liste les images lentes.

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

use crate::flight::{FlightInput, Sim};

/// Route (lat, lon) : Maya-Maya, vallée du Niari par Nkayi et Dolisie, traversée
/// du Mayombe, puis finale de la piste 17 de Pointe-Noire.
const ROUTE: [(f64, f64); 7] = [
    (-4.2517, 15.2530),
    (-4.2300, 14.2000),
    (-4.2231, 13.2864),
    (-4.1700, 12.7000),
    (-4.5000, 12.2500),
    (-4.7200, 11.8610),
    (-4.8046, 11.8838),
];
/// Vitesse d'avancement entre deux arrêts (m/s) : accélérée.
const VITESSE: f32 = 700.0;
const CROISIERE_M: f32 = 1_500.0;
const ENTRE_ARRETS_M: f32 = 30_000.0;
/// Attente (s) avant la vue cockpit, puis avant la vue satellite.
const ATTENTE_COCKPIT: f32 = 7.0;
const ATTENTE_SATELLITE: f32 = 3.0;

#[derive(Default, PartialEq)]
enum Etat {
    #[default]
    Vol,
    Cockpit(f32),
    Satellite(f32),
}

#[derive(Resource, Default)]
struct Convoi {
    d: f32,
    prochain: f32,
    n: u32,
    etat: Etat,
    pire_image: f32,
    fin: bool,
    parti: bool,
}

pub(crate) struct ConvoyagePlugin;

impl Plugin for ConvoyagePlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("ACADEMIE_CONVOYAGE").is_err() {
            return;
        }
        app.init_resource::<Convoi>()
            .add_systems(FixedUpdate, avancer.before(crate::flight::step_flight).run_if(in_state(crate::pages::AppState::Flight)))
            .add_systems(Update, mesurer);
    }
}

fn mesurer(
    time: Res<Time<Real>>,
    mut c: ResMut<Convoi>,
    generation: Res<crate::monde::Generation>,
    mut vue: Local<crate::monde::Generation>,
    mut depuis: Local<f32>,
) {
    let dt = time.delta_secs();
    c.pire_image = c.pire_image.max(dt);
    if *vue != *generation {
        *vue = *generation;
        *depuis = 0.0;
    }
    *depuis += dt;
    // Saccades après une bascule de région, image par image.
    if *depuis < 8.0 && generation.0 > 0 && dt > 0.033 {
        info!("saccade bascule {} : +{:.2} s, image de {:.0} ms", generation.0, *depuis, dt * 1000.0);
    }
    // Vol continu : toutes les images lentes du trajet, bascule ou non.
    if dt > 0.05 && std::env::var("ACADEMIE_CONVOYAGE_CONTINU").is_ok() {
        use std::io::Write;
        let dossier = std::env::var("ACADEMIE_CONVOYAGE").unwrap_or_default();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dossier}/continu.tsv")) {
            let _ = writeln!(f, "{:.1}	{}	{:.2}	{:.0}", c.d / 1000.0, generation.0, *depuis, dt * 1000.0);
        }
    }
}

fn metres(a: (f64, f64), b: (f64, f64)) -> f32 {
    (crate::transition::distance_km(a, b) * 1000.0) as f32
}

fn longueur() -> f32 {
    ROUTE.windows(2).map(|w| metres(w[0], w[1])).sum()
}

/// Point de la route à `d` m du départ.
fn point(d: f32) -> (f64, f64) {
    let mut reste = d.max(0.0);
    for w in ROUTE.windows(2) {
        let l = metres(w[0], w[1]);
        if reste <= l {
            let t = (reste / l) as f64;
            return (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
        }
        reste -= l;
    }
    ROUTE[ROUTE.len() - 1]
}

/// Altitude de consigne : montée, croisière, descente vers le seuil.
fn altitude(d: f32, total: f32) -> f32 {
    let depart = 319.0;
    if d < 20_000.0 {
        depart + (CROISIERE_M - depart) * d / 20_000.0
    } else if total - d < 35_000.0 {
        90.0 + (CROISIERE_M - 90.0) * ((total - d) / 35_000.0).max(0.0)
    } else {
        CROISIERE_M
    }
}

#[allow(clippy::too_many_arguments)]
fn avancer(
    time: Res<Time>,
    mut commands: Commands,
    mut c: ResMut<Convoi>,
    mut sim: ResMut<Sim>,
    mut input: ResMut<FlightInput>,
    mut exit: EventWriter<AppExit>,
) {
    let total = longueur();
    let dt = time.delta_secs();
    let dossier = std::env::var("ACADEMIE_CONVOYAGE").unwrap_or_default();
    let continu = std::env::var("ACADEMIE_CONVOYAGE_CONTINU").ok().and_then(|v| v.parse::<f32>().ok());
    // `ACADEMIE_CONVOYAGE_DEBUT=<km>` : départ en cours de route (mesures ciblées).
    if !c.parti {
        c.parti = true;
        if let Some(km) = std::env::var("ACADEMIE_CONVOYAGE_DEBUT").ok().and_then(|v| v.parse::<f32>().ok()) {
            c.d = (km * 1000.0).min(total);
            c.prochain = c.d;
        }
    }
    if let Some(v) = continu {
        c.d = (c.d + v * dt).min(total);
        if c.d >= total {
            exit.send(AppExit::Success);
        }
    }
    match c.etat {
        _ if continu.is_some() => {}
        Etat::Vol => {
            c.d = (c.d + VITESSE * dt).min(total);
            if c.d >= c.prochain || c.d >= total {
                c.etat = Etat::Cockpit(ATTENTE_COCKPIT);
            }
        }
        Etat::Cockpit(t) if t > dt => c.etat = Etat::Cockpit(t - dt),
        Etat::Cockpit(_) => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dossier}/{:02}_cockpit.png", c.n)));
            input.satellite_view = true;
            c.etat = Etat::Satellite(ATTENTE_SATELLITE);
        }
        Etat::Satellite(t) if t > dt => c.etat = Etat::Satellite(t - dt),
        Etat::Satellite(_) => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dossier}/{:02}_carte.png", c.n)));
            input.satellite_view = false;
            let (lat, lon) = point(c.d);
            let (n, e) = crate::region::geo_to_local(lat, lon);
            let ligne = format!(
                "{}\t{:.0}\t{lat:.4}\t{lon:.4}\t{}\t{:.0}\t{:.0}\t{:.0}\n",
                c.n,
                c.d / 1000.0,
                crate::region::r().id,
                sim.0.state.altitude(),
                crate::world::terrain_height(n, e),
                c.pire_image * 1000.0
            );
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dossier}/journal.tsv")) {
                let _ = f.write_all(ligne.as_bytes());
            }
            c.pire_image = 0.0;
            c.n += 1;
            c.prochain = c.d + ENTRE_ARRETS_M;
            if c.d >= total {
                if c.fin {
                    exit.send(AppExit::Success);
                }
                c.fin = true;
                c.etat = Etat::Cockpit(1.0);
            } else {
                c.etat = Etat::Vol;
            }
        }
    }
    // Pose imposée, dans le repère de la région active (qui change en route).
    let (lat, lon) = point(c.d);
    let (n, e) = crate::region::geo_to_local(lat, lon);
    let (av_lat, av_lon) = point((c.d + 3_000.0).min(total));
    let (an, ae) = crate::region::geo_to_local(av_lat, av_lon);
    let cap = if c.d + 10.0 < total { (ae - e).atan2(an - n) } else { 166.0_f32.to_radians() };
    let sol = crate::world::terrain_height(n, e);
    let alt = altitude(c.d, total).max(sol + 120.0);
    let st = &mut sim.0.state;
    st.position = Vec3::new(n, e, -alt);
    st.orientation = Quat::from_rotation_z(cap) * Quat::from_rotation_y(2.0_f32.to_radians());
    st.velocity = Vec3::new(cap.cos() * 60.0, cap.sin() * 60.0, 0.0);
    st.ang_vel = Vec3::ZERO;
    sim.0.engine_running = true;
    sim.0.engine_power = 1.0;
    sim.0.master_on = true;
    sim.0.avionics_on = true;
    input.throttle = 0.65;
}
