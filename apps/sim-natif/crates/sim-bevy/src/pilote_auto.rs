//! Outil de démonstration : vol complet Brazzaville → Pointe-Noire piloté par
//! un pilote automatique, sur la vraie physique (`ACADEMIE_PILOTE=dossier`,
//! avec `ACADEMIE_VOL=parking`, `ACADEMIE_REGION=brazzaville`).
//!
//! Parking de l'aéroclub → roulage sur les taxiways réels (ceux du trafic IA)
//! → point d'arrêt → alignement → décollage → montée → croisière sur la route
//! (vallée du Niari, Mayombe) → appel de la tour de Pointe-Noire → descente →
//! approche dans l'axe sur un plan de 3° → arrondi → atterrissage → freinage.
//! Les appels radio se font aux mêmes moments qu'un pilote (touche Tab simulée).
//!
//! Le temps est accéléré en croisière seulement (jamais au sol, au décollage
//! ni en approche). Photos à chaque étape et `journal.tsv` dans le dossier.

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

use crate::aerodrome::{ned_to_rwy, rwy_to_ned, thr05};
use crate::flight::{FlightInput, Sim};

/// Route en croisière (lat, lon) après la sortie de Brazzaville.
const ROUTE: [(f64, f64); 4] = [(-4.2300, 14.2000), (-4.2231, 13.2864), (-4.1700, 12.7000), (-4.5000, 12.2500)];
/// Altitude de croisière (m, au-dessus de la mer) : 5 500 ft, au-dessus du Mayombe.
const CROISIERE_M: f32 = 1_676.0;
/// Accélération du temps en croisière.
const ACCELERE: f32 = 6.0;
/// Pente d'approche (tan 3°).
const PENTE: f32 = 0.0524;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Parking,
    Roulage,
    PointArret,
    Alignement,
    Decollage,
    Croisiere,
    Approche,
    Arrondi,
    Freinage,
    Arrete,
}

#[derive(Resource)]
struct Pilote {
    phase: Phase,
    t: f32,
    t_phase: f32,
    /// Points de roulage (repère piste absolu : le long, travers), index courant.
    chemin: Vec<(f32, f32, f32)>,
    i: usize,
    route: usize,
    /// Prises de vue faites (nom → déjà faite).
    photos: Vec<&'static str>,
    journal: f32,
    prec: (f32, f32, f32),
    appels: Vec<&'static str>,
    toucher: Option<(f32, f32, f32)>,
    fin: f32,
}

impl Default for Pilote {
    fn default() -> Self {
        // `ACADEMIE_PILOTE_PHASE=croisiere` : démarre en croisière (essais d'arrivée).
        let croisiere = std::env::var("ACADEMIE_PILOTE_PHASE").as_deref() == Ok("croisiere");
        Self {
            phase: if croisiere { Phase::Croisiere } else { Phase::Parking },
            t: 0.0,
            t_phase: 0.0,
            chemin: Vec::new(),
            i: 0,
            route: if croisiere { ROUTE.len() - 1 } else { 0 },
            photos: Vec::new(),
            journal: 0.0,
            prec: (0.0, 0.0, 0.0),
            appels: Vec::new(),
            toucher: None,
            fin: 0.0,
        }
    }
}

pub(crate) struct PilotePlugin;

impl Plugin for PilotePlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("ACADEMIE_PILOTE").is_err() {
            return;
        }
        app.init_resource::<Pilote>()
            .add_systems(FixedUpdate, piloter.before(crate::flight::step_flight).run_if(in_state(crate::pages::AppState::Flight)))
            .add_systems(Update, (temps, photos).run_if(in_state(crate::pages::AppState::Flight)));
    }
}

fn ecart(cible: f32, actuel: f32) -> f32 {
    (cible - actuel + 540.0).rem_euclid(360.0) - 180.0
}

/// Cap (°) du point (n, e) vers (n2, e2).
fn cap_vers(n: f32, e: f32, n2: f32, e2: f32) -> f32 {
    (e2 - e).atan2(n2 - n).to_degrees().rem_euclid(360.0)
}

/// Commandes en vol : assiette et inclinaison visées → (profondeur, ailerons).
fn tenir(assiette: f32, inclinaison: f32, tangage: f32, roulis: f32, q: f32, p: f32) -> (f32, f32) {
    let profondeur = (0.04 * (assiette - tangage) - 0.012 * q + 0.03).clamp(-0.4, 0.4);
    let ailerons = (0.006 * (inclinaison - roulis) - 0.003 * p).clamp(-0.25, 0.25);
    (profondeur, ailerons)
}

/// Appel radio, une fois par étape : le pilote affiche d'abord la bonne
/// fréquence (bouton de la radio), puis appuie sur l'alternat (Tab simulé).
fn appeler(pi: &mut Pilote, radio: &mut crate::radio::Radio, quoi: &'static str, freq: f32) {
    if !pi.appels.contains(&quoi) {
        pi.appels.push(quoi);
        if (radio.freq - freq).abs() > 0.01 {
            radio.freq = freq;
            info!("pilote : radio sur {freq:.1}");
        }
        crate::radio::touches_auto(&[KeyCode::Tab]);
        info!("pilote : appel radio « {quoi} »");
    }
}

#[allow(clippy::too_many_arguments)]
fn piloter(time: Res<Time>, sim: Res<Sim>, mut input: ResMut<FlightInput>, mut pi: ResMut<Pilote>, piste: Res<crate::aerodrome::Piste>, mut radio: ResMut<crate::radio::Radio>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let pi = &mut *pi;
    let radio = &mut *radio;
    let org = crate::radio::organisme();
    pi.t += dt;
    pi.t_phase += dt;
    let st = &sim.0.state;
    let tel = &sim.0.telemetry;
    let kt = tel.airspeed * 1.943_84;
    let gs_kt = Vec2::new(st.velocity.x, st.velocity.y).length() * 1.943_84;
    let (cap, tangage, roulis) = (st.heading_deg(), st.pitch_deg(), st.roll_deg());
    let q = (tangage - pi.prec.0) / dt;
    let p = (roulis - pi.prec.1) / dt;
    let r = ecart(cap, pi.prec.2) / dt;
    pi.prec = (tangage, roulis, cap);
    let (n, e) = (st.position.x, st.position.y);
    let alt = st.altitude();
    let sol = crate::world::ground_height(n, e);
    let hauteur = alt - sol;
    let region = crate::region::r().id.clone();
    input.flaps = 0.0;
    input.parking = false;
    let passer = |pi: &mut Pilote, ph: Phase| {
        info!("pilote : {:?} → {:?} ({:.0} s)", pi.phase, ph, pi.t);
        pi.phase = ph;
        pi.t_phase = 0.0;
    };

    // Au sol : suivi de points (vitesse sol, palonnier), freinage au besoin.
    let suivre_sol = |input: &mut FlightInput, cible: (f32, f32), v_kt: f32| -> f32 {
        let (cn, ce) = rwy_to_ned(cible.0, cible.1);
        let err = ecart(cap_vers(n, e, cn, ce), cap);
        let efficacite = (1.0 + (gs_kt / 30.0).powi(2)).recip();
        input.rudder = ((0.09 * err - 0.03 * r) * efficacite).clamp(-0.8, 0.8);
        input.aileron = (-0.01 * roulis).clamp(-0.2, 0.2);
        input.elevator = -0.05;
        // Allure de roulage réelle (15–20 kt en ligne droite), ralentir dans les virages.
        let v = if err.abs() > 30.0 { v_kt.min(8.0) } else { (v_kt * 1.4).min(20.0) };
        input.throttle = (0.14 + 0.06 * (v - gs_kt)).clamp(0.0, 0.55);
        input.parking = gs_kt > v + 5.0;
        ((cn - n).powi(2) + (ce - e).powi(2)).sqrt()
    };

    match pi.phase {
        Phase::Parking => {
            input.throttle = 0.0;
            input.parking = true;
            if pi.t > 4.0 {
                appeler(pi, radio, "demande de roulage", org.sol);
            }
            // Roulage dès l'autorisation (ou au bout de 25 s).
            if (radio.a(crate::radio::clairance::ROULAGE) && pi.t > 8.0) || pi.t > 25.0 {
                let place = crate::aerodrome::places_parking()[0];
                let points: Vec<crate::circulation_aerienne::P> = if *piste == crate::aerodrome::Piste::P23 {
                    let mut v = crate::circulation_aerienne::roulage_aller_23(place);
                    v.extend_from_slice(crate::circulation_aerienne::ALIGNEMENT_23);
                    v
                } else {
                    let mut v = crate::circulation_aerienne::roulage_aller(place);
                    v.extend_from_slice(crate::circulation_aerienne::ALIGNEMENT);
                    v
                };
                pi.chemin = points.iter().map(|q| (q.a, q.l, q.kt.max(4.0))).collect();
                pi.i = 1;
                passer(pi, Phase::Roulage);
            }
        }
        Phase::Roulage | Phase::Alignement if pi.i >= pi.chemin.len() => {
            // Fin du demi-tour : on finit de s'aligner au pas, gaz seulement dans l'axe.
            let (a, l) = ned_to_rwy(n, e);
            let (a, _) = piste.local(a, l);
            let devant = piste.local(a + 250.0, 0.0);
            suivre_sol(&mut input, devant, 6.0);
            if ecart(piste.cap(), cap).abs() < 10.0 {
                info!("pilote : aligné, cap {cap:.0}");
                passer(pi, Phase::Decollage);
            }
        }
        Phase::Roulage | Phase::Alignement => {
            let (a, l, v) = pi.chemin[pi.i];
            let d = suivre_sol(&mut input, (a, l), v);
            // Point atteint, ou dépassé de peu (il est derrière l'avion) — jamais
            // pendant l'alignement, où les points du demi-tour sont serrés.
            let (cn, ce) = rwy_to_ned(a, l);
            let derriere = pi.phase == Phase::Roulage && ecart(cap_vers(n, e, cn, ce), cap).abs() > 100.0;
            if d < 10.0 || (derriere && d < 35.0) {
                pi.i += 1;
                // Point d'arrêt : le dernier point du roulage, avant l'alignement.
                if pi.phase == Phase::Roulage && pi.i < pi.chemin.len() && pi.chemin[pi.i - 1].2 <= 4.0 && pi.i > 3 {
                    passer(pi, Phase::PointArret);
                }
                // (fin du chemin : alignement final ci-dessus)
            }
        }
        Phase::PointArret => {
            input.throttle = 0.0;
            input.parking = true;
            appeler(pi, radio, "prêt au départ", org.tour);
            if (radio.a(crate::radio::clairance::DECOLLAGE) && pi.t_phase > 4.0) || pi.t_phase > 30.0 {
                passer(pi, Phase::Alignement);
            }
        }
        Phase::Decollage => {
            let (_, lat) = ned_to_rwy(n, e);
            let lat = lat * piste.signe();
            let err = ecart(piste.cap() - (lat * 0.6).clamp(-10.0, 10.0), cap);
            if tel.on_ground {
                let efficacite = (1.0 + (kt / 30.0).powi(2)).recip();
                input.rudder = ((0.09 * err - 0.03 * r) * efficacite).clamp(-0.6, 0.6);
                input.aileron = (-0.01 * roulis - 0.003 * p).clamp(-0.2, 0.2);
                input.elevator = if kt > 55.0 { (0.05 * (9.0 - tangage) - 0.015 * q).clamp(-0.4, 0.6) } else { -0.05 };
                input.throttle = (pi.t_phase / 3.0).clamp(0.0, 1.0);
            } else {
                input.rudder = 0.0;
                let (pr, ai) = tenir(if kt < 65.0 { 4.0 } else { 8.0 }, (1.2 * err).clamp(-10.0, 10.0), tangage, roulis, q, p);
                (input.elevator, input.aileron) = (pr, ai);
                input.throttle = 1.0;
                if hauteur > 150.0 {
                    passer(pi, Phase::Croisiere);
                }
            }
        }
        Phase::Croisiere => {
            // Cap sur le point de route, ou vers Pointe-Noire une fois sa région active.
            let (cible_n, cible_e) = if region == "pointe-noire" {
                // Entrée dans l'axe, 12 km avant le seuil de la piste en service.
                let (a0, l0) = piste.local(thr05() - 12_000.0, 0.0);
                rwy_to_ned(a0, l0)
            } else {
                let (la, lo) = ROUTE[pi.route.min(ROUTE.len() - 1)];
                crate::region::geo_to_local(la, lo)
            };
            let d = ((cible_n - n).powi(2) + (cible_e - e).powi(2)).sqrt();
            if region != "pointe-noire" && d < 3_000.0 && pi.route + 1 < ROUTE.len() {
                pi.route += 1;
                info!("pilote : point de route {} atteint", pi.route);
            }
            // Sortie de zone de Brazzaville, annoncée à la Tour.
            if region == "brazzaville" && hauteur > 450.0 {
                appeler(pi, radio, "sortie de zone", org.tour);
            }
            // Pointe-Noire en vue : on lui annonce l'arrivée sur sa fréquence.
            if let Some(v) = crate::radio::voisin(n, e) {
                if v.region.id == "pointe-noire" && v.km < 70.0 {
                    appeler(pi, radio, "arrivée Pointe-Noire", v.org.tour);
                }
            }
            // Descente : plan de 3° vers l'entrée d'axe, jamais sous 600 m sol.
            let mut cible_alt = CROISIERE_M;
            if region == "pointe-noire" {
                let elev = crate::world::field_elev();
                cible_alt = cible_alt.min(elev + 480.0 + d * PENTE);
                if d < 2_500.0 {
                    passer(pi, Phase::Approche);
                }
            }
            let err = ecart(cap_vers(n, e, cible_n, cible_e), cap);
            let assiette = (2.0 + 0.012 * (cible_alt - alt)).clamp(-5.0, 9.0);
            let (pr, ai) = tenir(if kt < 65.0 { assiette.min(3.0) } else { assiette }, (1.2 * err - 0.3 * r).clamp(-25.0, 25.0), tangage, roulis, q, p);
            (input.elevator, input.aileron, input.rudder) = (pr, ai, 0.0);
            input.throttle = if cible_alt - alt > 60.0 { 1.0 } else { (0.62 + 0.02 * (100.0 - kt)).clamp(0.2, 0.85) };
        }
        Phase::Approche => {
            // Repère de la piste en service : seuil en `thr05()`, atterrissage vers +le long.
            let (a, l) = ned_to_rwy(n, e);
            let (a, l) = piste.local(a, l);
            let dist = (thr05() - a).max(0.0);
            let elev = crate::world::field_elev();
            // Axe : on revient dessus (correction plafonnée), plan de 3° à 15 m au seuil.
            let cap_axe = piste.cap() - (0.035 * l).clamp(-35.0, 35.0);
            let err = ecart(cap_axe, cap);
            let plan = elev + 15.0 + dist * PENTE;
            let v_cible = if dist > 3_000.0 { 78.0 } else { 68.0 };
            input.flaps = if dist < 8_000.0 { 0.66 } else { 0.33 };
            let assiette = (0.5 + 0.08 * (plan - alt) - 0.15 * (v_cible - kt).min(0.0) * 0.0).clamp(-6.0, 7.0);
            let (pr, ai) = tenir(assiette, (1.4 * err - 0.3 * r).clamp(-20.0, 20.0), tangage, roulis, q, p);
            (input.elevator, input.aileron, input.rudder) = (pr, ai, 0.0);
            input.throttle = (0.38 + 0.05 * (v_cible - kt) + 0.004 * (plan - alt)).clamp(0.0, 1.0);
            if dist < 3_500.0 {
                appeler(pi, radio, "finale", org.tour);
            } else if dist < 9_000.0 {
                appeler(pi, radio, "arrivée dans l'axe", org.tour);
            }
            if hauteur < 9.0 && dist < 600.0 {
                passer(pi, Phase::Arrondi);
            }
        }
        Phase::Arrondi => {
            let (a, l) = ned_to_rwy(n, e);
            let (_, l) = piste.local(a, l);
            let err = ecart(piste.cap() - (0.05 * l).clamp(-8.0, 8.0), cap);
            input.flaps = 0.66;
            input.throttle = 0.0;
            let (pr, ai) = tenir(4.5, (1.0 * err).clamp(-5.0, 5.0), tangage, roulis, q, p);
            (input.elevator, input.aileron) = (pr, ai);
            input.rudder = (0.02 * err).clamp(-0.3, 0.3);
            if tel.on_ground {
                let (a, l) = ned_to_rwy(n, e);
                pi.toucher = Some((piste.local(a, l).0 - thr05(), piste.local(a, l).1, kt));
                info!("pilote : toucher des roues à {:.0} m du seuil, {:+.1} m de l'axe, {:.0} kt", pi.toucher.unwrap().0, pi.toucher.unwrap().1, kt);
                passer(pi, Phase::Freinage);
            }
        }
        Phase::Freinage => {
            let (a, l) = ned_to_rwy(n, e);
            let (_, l) = piste.local(a, l);
            let err = ecart(piste.cap() - (0.6 * l).clamp(-10.0, 10.0), cap);
            let efficacite = (1.0 + (gs_kt / 30.0).powi(2)).recip();
            input.rudder = ((0.09 * err - 0.03 * r) * efficacite).clamp(-0.6, 0.6);
            input.aileron = 0.0;
            input.elevator = -0.1;
            input.throttle = 0.0;
            input.flaps = 0.66;
            // Freinage dosé : par impulsions sous 45 kt, continu à l'arrêt.
            input.parking = gs_kt < 45.0 && (gs_kt < 8.0 || (pi.t * 3.0).fract() < 0.5);
            if gs_kt < 1.0 {
                passer(pi, Phase::Arrete);
            }
        }
        Phase::Arrete => {
            input.throttle = 0.0;
            input.parking = true;
            pi.fin += dt;
        }
    }

    // Journal (toutes les 5 s de vol).
    pi.journal += dt;
    if pi.journal >= 5.0 {
        pi.journal = 0.0;
        let (lat, lon) = crate::region::local_to_geo(n, e);
        let ligne = format!(
            "{:.0}\t{:?}\t{region}\t{lat:.4}\t{lon:.4}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\n",
            pi.t, pi.phase, alt * 3.2808, hauteur * 3.2808, kt, gs_kt, cap
        );
        let dossier = std::env::var("ACADEMIE_PILOTE").unwrap_or_default();
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dossier}/journal.tsv")) {
            let _ = f.write_all(ligne.as_bytes());
        }
    }
}

/// Temps accéléré en croisière seulement (loin du sol et des terrains).
fn temps(pi: Res<Pilote>, sim: Res<Sim>, mut virt: ResMut<Time<Virtual>>) {
    let st = &sim.0.state;
    let hauteur = st.altitude() - crate::world::ground_height(st.position.x, st.position.y);
    // Loin des terrains : à plus de 8 km de Maya-Maya, à plus de 35 km de Pointe-Noire.
    let (n, e) = (st.position.x, st.position.y);
    let terrain_km = (n.powi(2) + e.powi(2)).sqrt() / 1000.0;
    let loin = match crate::region::r().id.as_str() {
        "brazzaville" => terrain_km > 8.0,
        "pointe-noire" => terrain_km > 35.0,
        _ => true,
    };
    let v = if pi.phase == Phase::Croisiere && hauteur > 600.0 && loin { ACCELERE } else { 1.0 };
    if (virt.relative_speed() - v).abs() > 0.01 {
        virt.set_relative_speed(v);
        info!("pilote : temps × {v}");
    }
}

/// Photos aux étapes clés ; le jeu se ferme 15 s après l'arrêt complet.
fn photos(mut commands: Commands, mut pi: ResMut<Pilote>, sim: Res<Sim>, mut exit: EventWriter<AppExit>) {
    let dossier = std::env::var("ACADEMIE_PILOTE").unwrap_or_default();
    let hauteur_ft = {
        let st = &sim.0.state;
        (st.altitude() - crate::world::ground_height(st.position.x, st.position.y)) * 3.2808
    };
    let moments: [(&'static str, bool); 10] = [
        ("01_parking", pi.phase == Phase::Parking && pi.t > 3.0),
        ("02_roulage", pi.phase == Phase::Roulage && pi.t_phase > 40.0),
        ("03_point_arret", pi.phase == Phase::PointArret && pi.t_phase > 2.0),
        ("04_decollage", pi.phase == Phase::Decollage && !sim.0.telemetry.on_ground),
        ("05_montee", pi.phase == Phase::Croisiere && hauteur_ft > 2_500.0),
        ("06_croisiere", pi.phase == Phase::Croisiere && pi.route >= 2),
        ("07_mayombe", pi.phase == Phase::Croisiere && pi.route >= 3),
        ("08_approche", pi.phase == Phase::Approche && pi.t_phase > 20.0),
        ("09_courte_finale", pi.phase == Phase::Approche && hauteur_ft < 300.0),
        ("10_arret", pi.phase == Phase::Arrete && pi.fin > 2.0),
    ];
    for (nom, ok) in moments {
        if ok && !pi.photos.contains(&nom) {
            pi.photos.push(nom);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dossier}/{nom}.png")));
            info!("pilote : photo {nom}");
        }
    }
    if pi.fin > 15.0 {
        exit.send(AppExit::Success);
    }
}
