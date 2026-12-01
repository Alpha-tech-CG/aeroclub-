//! Vol (engine/flight) : pont entre le jeu et le modèle de vol `fdm` — état de la
//! simulation, pas de simulation, toucher des roues, commandes directes (plein,
//! panne, givre, master, trim, QNH).
//!
//! La physique avance à pas FIXE (`SIM_HZ`, planifiée dans `FixedUpdate`) : le
//! résultat d'un vol ne dépend plus de la fréquence d'image, et l'affichage
//! interpole entre deux pas (`FlightPose`).


use bevy::prelude::*;
use fdm::{Controls, Simulation, State, Weather};

use crate::input::{cycle_flaps, SimCommand};
use crate::world::*;
use crate::{career, net, pages};

/// Outil de dev : `ACADEMIE_VOL=air` démarre en finale piste 05 (4 km du
/// seuil, 250 m, 50 m/s, cap 050) au lieu d'être aligné au seuil 05.
pub(crate) fn dev_start_state() -> State {
    // `ACADEMIE_DEPART=lat,lon,hauteur_m,cap` : en palier n'importe où (captures).
    if let Ok(v) = std::env::var("ACADEMIE_DEPART") {
        let x: Vec<f64> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        if let [lat, lon, h, cap] = x[..] {
            let (n, e) = crate::region::geo_to_local(lat, lon);
            // `ACADEMIE_DEPART_SOL=1` : hauteur comptée depuis le sol local (vues de rue).
            let zero = if std::env::var("ACADEMIE_DEPART_SOL").is_ok() { crate::world::terrain_height(n, e) } else { field_elev() };
            // `ACADEMIE_DEPART_VITESSE=m/s` (défaut 50) : ex. 8 m/s roues au sol
            // (hauteur 1,48 avec `ACADEMIE_DEPART_SOL=1`) pour un essai de roulage.
            let v: f32 = std::env::var("ACADEMIE_DEPART_VITESSE").ok().and_then(|x| x.parse().ok()).unwrap_or(50.0);
            let mut s = State::level_flight(zero + h as f32, v);
            let psi = (cap as f32).to_radians();
            s.position.x = n;
            s.position.y = e;
            s.orientation = Quat::from_rotation_z(psi);
            s.velocity = Vec3::new(psi.cos() * v, psi.sin() * v, 0.0);
            return s;
        }
    }
    // `ACADEMIE_VOL=parking` : au parking de l'aéroclub (roulage, trafic).
    if std::env::var("ACADEMIE_VOL").as_deref() == Ok("parking") {
        return crate::aerodrome::parking_aeroclub_state();
    }
    // `ACADEMIE_VOL=courte` : courte finale, gaz réduits (essai du poser et
    // de l'enchaînement atterrissage → débriefing).
    if std::env::var("ACADEMIE_VOL").as_deref() == Ok("courte") {
        return crate::aerodrome::final_approach_state(500.0, 25.0, 33.0);
    }
    if std::env::var("ACADEMIE_VOL").as_deref() == Ok("air") && std::env::var("ACADEMIE_PISTE").as_deref() == Ok("23") {
        crate::aerodrome::final_approach_state_piste(crate::aerodrome::Piste::P23, 4000.0, 250.0, 50.0)
    } else if std::env::var("ACADEMIE_VOL").as_deref() == Ok("air") {
        crate::aerodrome::final_approach_state(4000.0, 250.0, 50.0)
    } else if std::env::var("ACADEMIE_PISTE").as_deref() == Ok("23") {
        crate::aerodrome::runway_start_state_piste(crate::aerodrome::Piste::P23)
    } else {
        crate::aerodrome::runway_start_state()
    }
}

/// Commandes de départ cohérentes avec `dev_start_state` (gaz de croisière en l'air).
pub(crate) fn dev_start_input() -> FlightInput {
    let mut i = FlightInput::default();
    if std::env::var("ACADEMIE_VOL").as_deref() == Ok("air") || std::env::var("ACADEMIE_DEPART").is_ok() {
        i.throttle = 0.65;
        i.parking = false;
    }
    if std::env::var("ACADEMIE_VOL").as_deref() == Ok("courte") {
        i.throttle = 0.0;
        i.parking = false;
        i.flaps = 0.66;
    }
    if std::env::var("ACADEMIE_FROID").is_ok() || std::env::var("ACADEMIE_PREVOL").is_ok() {
        i.feux = Feux::eteints();
        i.phares = false;
        i.parking = true;
    }
    // `ACADEMIE_VUE=cockpit|satellite` : démarre en vue intérieure ou satellite.
    match std::env::var("ACADEMIE_VUE").as_deref() {
        Ok("cockpit") => i.cockpit_view = true,
        Ok("satellite") => i.satellite_view = true,
        _ => {}
    }
    i
}

/// Météo par défaut : vent du Sud-Ouest qui forcit avec l'altitude, turbulence
/// douce, et une couche givrante vers 1500–2800 m au-dessus du terrain. Partagée entre le démarrage
/// et le rechargement d'avion depuis le menu.
pub(crate) fn default_weather() -> Weather {
    // Couche givrante = couche des cumulus de `decor.rs` (base 1 500 m sol).
    Weather::from_bearing(230.0, 3.0, 4.0, 0.12, field_elev() + 1500.0, field_elev() + 2800.0, 0.5)
}

// ---------------------------------------------------------------------------
// Conversion de repère NED -> Bevy (Est = X, altitude = Y, Nord = Z).
// ---------------------------------------------------------------------------
pub(crate) fn ned_to_bevy(v: [f32; 3]) -> Vec3 {
    // x = Est, y = haut, z = Sud : une vraie rotation du repère NED (pas une
    // symétrie), sinon le monde s'affiche en miroir (gauche ↔ droite).
    Vec3::new(v[1], -v[2], -v[0])
}

/// Commandes du pilote → commandes du modèle de vol.
///
/// Le jeu compte le palonnier « à droite = + » (clavier, manette, instructeur),
/// alors que `fdm` suit la convention aéronautique (déflexion positive de la
/// direction = nez à GAUCHE, `cn_dr < 0`) : on inverse ici, sinon le palonnier
/// droit fait partir le nez à gauche.
pub(crate) fn vers_controles(input: &FlightInput) -> Controls {
    Controls {
        elevator: input.elevator,
        aileron: input.aileron,
        rudder: -input.rudder,
        throttle: input.throttle,
        flaps: input.flaps,
        brake: if input.parking { 1.0 } else { 0.0 },
    }
}

// ---------------------------------------------------------------------------
// Ressources & composants.
// ---------------------------------------------------------------------------
#[derive(Resource)]
pub(crate) struct Sim(pub(crate) Simulation);

/// État des commandes + options (train, frein de parking, caméra). La pause
/// est désormais une page à part (`AppState::Pause`).
#[derive(Resource)]
pub(crate) struct FlightInput {
    pub(crate) elevator: f32,
    pub(crate) aileron: f32,
    pub(crate) rudder: f32,
    pub(crate) throttle: f32,
    pub(crate) flaps: f32,
    pub(crate) parking: bool,
    pub(crate) gear_down: bool,
    pub(crate) cockpit_view: bool,
    /// Vue satellite : caméra verticale au-dessus de l'avion, Nord en haut.
    pub(crate) satellite_view: bool,
    /// Phares d'atterrissage et de roulage (touche L).
    pub(crate) phares: bool,
    /// Trim en cours d'ajustement : +1 cabreur, -1 piqueur, 0 rien.
    pub(crate) trim_cmd: f32,
    /// Calage altimétrique en cours d'ajustement : +1 monte, -1 baisse.
    pub(crate) qnh_cmd: f32,
    /// Sélecteur OBS du NAV 2 et repère de cap en cours de rotation (+1 / -1).
    pub(crate) obs_cmd: f32,
    pub(crate) bug_cmd: f32,
    /// Rose de l'ADF en cours de rotation (+1 / -1).
    pub(crate) adf_cmd: f32,
    /// Interrupteurs de feux et réchauffage Pitot (le phare d'atterrissage est `phares`).
    pub(crate) feux: Feux,
    /// Touche de démarreur maintenue (clé tenue sur START) — clavier ou souris.
    pub(crate) demarreur: bool,
    pub(crate) demarreur_souris: bool,
    /// Mixture en cours de réglage (+1 enrichir / -1 appauvrir).
    pub(crate) mixture_cmd: f32,
}

/// Interrupteurs du tableau inférieur qui ne concernent pas le modèle de vol.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Feux {
    pub(crate) balise: bool,
    pub(crate) roulage: bool,
    pub(crate) nav: bool,
    pub(crate) strobe: bool,
    pub(crate) pitot: bool,
}

impl Default for Feux {
    fn default() -> Self {
        Self { balise: true, roulage: false, nav: true, strobe: true, pitot: false }
    }
}

impl Feux {
    /// Tout éteint (avion « froid et sombre »).
    pub(crate) fn eteints() -> Self {
        Self { balise: false, roulage: false, nav: false, strobe: false, pitot: false }
    }
}

/// Puissance effective du moteur (0 arrêté … 1 plein régime disponible) :
/// combustion entretenue × panne éventuelle × mixture. Lancement au démarreur : 0,08.
pub(crate) fn puissance_moteur(sim: &Simulation) -> f32 {
    let t = &sim.telemetry;
    if t.engine_running {
        sim.engine_power() * fdm::mixture_power(sim.mixture)
    } else if t.cranking {
        0.08
    } else {
        0.0
    }
}

impl Default for FlightInput {
    fn default() -> Self {
        Self {
            elevator: 0.0,
            aileron: 0.0,
            rudder: 0.0,
            throttle: 0.0,
            flaps: 0.0,
            parking: true, // on démarre frein de parking serré
            gear_down: true,
            cockpit_view: false,
            satellite_view: false,
            phares: true,
            trim_cmd: 0.0,
            qnh_cmd: 0.0,
            obs_cmd: 0.0,
            bug_cmd: 0.0,
            adf_cmd: 0.0,
            feux: Feux::default(),
            demarreur: false,
            demarreur_souris: false,
            mixture_cmd: 0.0,
        }
    }
}

/// Suivi du dernier atterrissage (taux de chute au toucher des roues).
#[derive(Resource)]
pub(crate) struct Landing {
    pub(crate) prev_ground: bool,
    pub(crate) last_sink_fpm: Option<f32>,
    /// Temps écoulé en vol depuis le dernier décollage (s).
    pub(crate) air_secs: f32,
}

impl Default for Landing {
    fn default() -> Self {
        // On démarre déjà au sol : pas de faux « poser » à l'image 1.
        Self { prev_ground: true, last_sink_fpm: None, air_secs: 0.0 }
    }
}

// ---------------------------------------------------------------------------
// Pas de simulation FIXE (120 Hz), indépendant de la fréquence d'image.
// ---------------------------------------------------------------------------
/// Fréquence du pas de simulation (Hz). `fdm` le redécoupe en sous-pas de 1/240 s.
pub(crate) const SIM_HZ: f64 = 120.0;

/// Pose de l'avion (position, orientation Bevy) aux deux derniers pas fixes :
/// l'affichage interpole entre les deux, donc reste fluide à toute fréquence
/// d'image alors que la physique avance toujours du même pas.
#[derive(Resource, Default)]
pub(crate) struct FlightPose {
    prev: Option<(Vec3, Quat)>,
    curr: Option<(Vec3, Quat)>,
    /// Relèvement d'affichage (m) : écart entre la surface VISIBLE sous l'avion
    /// (piste, photo HD, chaussée…) et le sol de la physique, effacé en montée
    /// (`collision::maj_rehausse`). Avion, caméra et cockpit le partagent.
    pub(crate) rehausse: f32,
}

fn pose_of(sim: &Sim) -> (Vec3, Quat) {
    let st = &sim.0.state;
    let pos = ned_to_bevy(st.position_arr());
    let rot = Transform::IDENTITY.looking_to(ned_to_bevy(st.forward()), ned_to_bevy(st.up_dir())).rotation;
    (pos, rot)
}

impl FlightPose {
    /// Pose à afficher : interpolation entre les deux derniers pas (`alpha` ∈ [0,1]).
    pub(crate) fn render(&self, sim: &Sim, alpha: f32) -> (Vec3, Quat) {
        let (p, q) = self.render_physique(sim, alpha);
        (p + Vec3::Y * self.rehausse, q)
    }

    /// Pose de la physique seule (sans le relèvement d'affichage).
    pub(crate) fn render_physique(&self, sim: &Sim, alpha: f32) -> (Vec3, Quat) {
        match (self.prev, self.curr) {
            (Some((p0, q0)), Some((p1, q1))) => {
                // Grand saut (nouveau vol, téléportation) : pas d'interpolation.
                if p0.distance(p1) > 50.0 {
                    (p1, q1)
                } else {
                    (p0.lerp(p1, alpha), q0.slerp(q1, alpha))
                }
            }
            _ => pose_of(sim),
        }
    }
}

/// Avance la simulation d'un pas fixe (planifié dans `FixedUpdate`).
pub(crate) fn step_flight(time: Res<Time>, input: Res<FlightInput>, mut sim: ResMut<Sim>, mut pose: ResMut<FlightPose>) {
    // Outil de capture : `ACADEMIE_FIGE=1` immobilise l'avion (le monde vit).
    let dt = if std::env::var("ACADEMIE_FIGE").is_ok() { 0.0 } else { time.delta_secs() };
    // Commandes continues (trim, calage altimétrique), au même pas que la physique.
    if input.trim_cmd != 0.0 {
        sim.0.adjust_trim(0.5 * dt * input.trim_cmd);
    }
    if input.qnh_cmd != 0.0 {
        sim.0.adjust_qnh(8.0 * dt * input.qnh_cmd);
    }
    if input.mixture_cmd != 0.0 {
        let m = sim.0.mixture + 0.4 * dt * input.mixture_cmd;
        sim.0.set_mixture(m);
    }
    // Clé lâchée sur START : ressort, retour sur BOTH.
    if sim.0.magnetos == fdm::Magnetos::Start && !(input.demarreur || input.demarreur_souris) {
        sim.0.magnetos = fdm::Magnetos::Both;
    }
    let controls = vers_controles(&input);
    pose.prev = Some(pose.curr.unwrap_or_else(|| pose_of(&sim)));
    // Outil de capture : `ACADEMIE_FIGER=1` laisse l'avion immobile là où
    // `ACADEMIE_DEPART` l'a posé (vues d'un lieu précis).
    if std::env::var("ACADEMIE_FIGER").is_ok() {
        pose.curr = Some(pose_of(&sim));
        return;
    }
    sim.0.step_with_terrain(dt, controls, ground_height);
    pose.curr = Some(pose_of(&sim));
}

/// Applique les actions ponctuelles du pilote (`SimCommand`, voir `input.rs`).
pub(crate) fn apply_commands(
    mut events: EventReader<SimCommand>,
    mut input: ResMut<FlightInput>,
    mut sim: ResMut<Sim>,
) {
    for c in events.read() {
        match c {
            SimCommand::FlapsCycle => input.flaps = cycle_flaps(input.flaps),
            SimCommand::GearToggle => input.gear_down = !input.gear_down,
            SimCommand::ParkingToggle => input.parking = !input.parking,
            SimCommand::ViewCockpit => {
                input.cockpit_view = true;
                input.satellite_view = false;
            }
            SimCommand::ViewExterior => {
                input.cockpit_view = false;
                input.satellite_view = false;
            }
            SimCommand::ViewToggle => {
                input.cockpit_view = !input.cockpit_view;
                input.satellite_view = false;
            }
            SimCommand::LandingLights => input.phares = !input.phares,
            SimCommand::ViewSatellite => {
                input.satellite_view = !input.satellite_view;
                input.cockpit_view = false;
            }
            // Plein payant, au sol : géré par `carburant.rs`.
            SimCommand::Refuel => {}
            // Infos du lieu survolé : gérées par `carte::maj_poi`.
            SimCommand::PoiInfo => {}
            // Robinet carburant : BOTH → LEFT → RIGHT → OFF.
            SimCommand::FuelSelectorCycle => {
                let next = sim.0.fuel_selector.next();
                sim.0.set_fuel_selector(next);
            }
            // Panne moteur / redémarrage : entraînement au plané.
            SimCommand::EngineToggle => {
                if sim.0.engine_power() > 0.0 {
                    sim.0.fail_engine();
                } else {
                    sim.0.restart_engine();
                }
            }
            SimCommand::IcingToggle => {
                let on = sim.0.icing_rate() > 0.0;
                sim.0.set_icing(if on { 0.0 } else { 1.0 });
            }
            SimCommand::Deice => sim.0.deice(),
            // M : les deux côtés du master ensemble (BAT + ALT).
            SimCommand::MasterToggle => {
                let on = !sim.0.master_on();
                sim.0.set_master(on);
                sim.0.master_alt = on;
            }
            SimCommand::MasterBat => {
                let on = !sim.0.master_on;
                sim.0.master_on = on;
                if !on {
                    sim.0.master_alt = false;
                }
            }
            SimCommand::MasterAlt => {
                sim.0.master_alt = !sim.0.master_alt;
                if sim.0.master_alt {
                    sim.0.master_on = true;
                }
            }
            SimCommand::Avionics => sim.0.avionics_on = !sim.0.avionics_on,
            SimCommand::FuelPump => sim.0.fuel_pump = !sim.0.fuel_pump,
            SimCommand::FuelShutoff => sim.0.fuel_shutoff = !sim.0.fuel_shutoff,
            SimCommand::MagnetosNext => sim.0.magnetos = sim.0.magnetos.next(),
            SimCommand::MagnetosPrev => sim.0.magnetos = sim.0.magnetos.prev(),
            SimCommand::Beacon => input.feux.balise = !input.feux.balise,
            SimCommand::TaxiLight => input.feux.roulage = !input.feux.roulage,
            SimCommand::NavLights => input.feux.nav = !input.feux.nav,
            SimCommand::Strobes => input.feux.strobe = !input.feux.strobe,
            SimCommand::PitotHeat => input.feux.pitot = !input.feux.pitot,
            // Gérées par les instruments, les cartes et le rejeu (modules dédiés
            // qui lisent l'événement `SimCommand`).
            SimCommand::DgSync
            | SimCommand::VacuumFailure
            | SimCommand::PanelZoom
            | SimCommand::CarteVol
            | SimCommand::CarteApproche
            | SimCommand::ProfilVertical
            | SimCommand::Rejeu
            | SimCommand::RejeuPause => {}
        }
    }
    // Dès qu'on met les gaz, on relâche le frein de parking.
    if input.throttle > 0.05 {
        input.parking = false;
    }
}

/// Détecte le toucher des roues, mémorise le taux de chute (ft/min) et, si le
/// vol a duré, l'enregistre au backend (carnet de vol / progression).
pub(crate) fn detect_landing(
    sim: Res<Sim>,
    time: Res<Time>,
    sel: Res<pages::Selection>,
    session: Res<net::Session>,
    mut landing: ResMut<Landing>,
    mut career: ResMut<career::Career>,
) {
    let now = sim.0.telemetry.on_ground;
    if !now {
        landing.air_secs += time.delta_secs();
    }
    if now && !landing.prev_ground {
        // vertical_speed() est positif vers le haut ; au poser il est négatif.
        let sink = (-sim.0.state.vertical_speed() * 196.850_4).max(0.0);
        // Un rebond pendant la course au décollage (roues en l'air un instant)
        // n'est pas un atterrissage : on ne l'affiche pas.
        if landing.air_secs > 3.0 {
            landing.last_sink_fpm = Some(sink);
        }
        // On n'enregistre qu'un vrai vol (pas un rebond au roulage).
        if landing.air_secs > 10.0 {
            let code = if sel.chosen_aircraft_code.is_empty() {
                "C172"
            } else {
                &sel.chosen_aircraft_code
            };
            session.record_flight(
                code,
                &sel.chosen_scenario,
                (landing.air_secs / 60.0) as f64,
                Some(sink as f64),
            );
            // Carnet local (heures, vols, récence) : marche aussi hors ligne.
            career.log_flight((landing.air_secs / 60.0) as f64);
        }
        landing.air_secs = 0.0;
    }
    landing.prev_ground = now;
}

/// Outil de dev : `ACADEMIE_AVION=<CODE>` choisit l'avion au démarrage, et
/// `ACADEMIE_COMMANDES=ailerons,profondeur,direction` (valeurs −1..1) tient les
/// gouvernes braquées (vérification visuelle des animations par capture).
pub(crate) fn dev_start_aircraft(mut sel: ResMut<crate::pages::Selection>, mut sim: ResMut<Sim>) {
    if let Ok(code) = std::env::var("ACADEMIE_AVION") {
        let code = code.to_ascii_uppercase();
        let state = sim.0.state;
        sim.0 = Simulation::new(crate::fleet::aircraft(&code), state).with_weather(default_weather());
        sel.chosen_aircraft_code = code;
    }
    // `ACADEMIE_CARBURANT=gauche,droite,ROBINET` (litres, BOTH/LEFT/RIGHT/OFF).
    if let Ok(v) = std::env::var("ACADEMIE_CARBURANT") {
        let p: Vec<&str> = v.split(',').map(str::trim).collect();
        if let [l, r, robinet] = p[..] {
            sim.0.set_tanks(l.parse().unwrap_or(0.0), r.parse().unwrap_or(0.0));
            let s = match robinet.to_ascii_uppercase().as_str() {
                "LEFT" => fdm::FuelSelector::Left,
                "RIGHT" => fdm::FuelSelector::Right,
                "OFF" => fdm::FuelSelector::Off,
                _ => fdm::FuelSelector::Both,
            };
            sim.0.set_fuel_selector(s);
        }
    }
}

pub(crate) fn dev_hold_controls(mut input: ResMut<FlightInput>) {
    let Ok(v) = std::env::var("ACADEMIE_COMMANDES") else { return };
    let x: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    if let [a, e, r] = x[..] {
        input.aileron = a;
        input.elevator = e;
        input.rudder = r;
    }
}

#[cfg(test)]
mod tests_commandes {
    use super::*;

    /// Cap après 1 s de vol avec ces commandes du pilote.
    fn cap_apres(input: FlightInput) -> f32 {
        let mut sim = Simulation::new(fdm::Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        let c = vers_controles(&input);
        for _ in 0..60 {
            sim.step(1.0 / 60.0, c);
        }
        sim.state.heading_deg()
    }

    #[test]
    fn palonnier_droit_nez_a_droite() {
        let avec = |rudder: f32| FlightInput { throttle: 0.6, parking: false, rudder, ..FlightInput::default() };
        let droite = cap_apres(avec(0.5));
        let gauche = cap_apres(avec(-0.5));
        // Cap 0 au départ : à droite il augmente (0..180), à gauche il passe sous 360.
        assert!(droite > 1.0 && droite < 180.0, "palonnier droit : cap {droite}");
        assert!(gauche > 180.0 && gauche < 359.0, "palonnier gauche : cap {gauche}");
    }
}
