//! Vol de démonstration (`ACADEMIE_DEMO=1`) : un pilote automatique simple
//! tient l'avion du joueur, depuis l'alignement piste 05 : roulage dans l'axe,
//! rotation à 55 kt, montée, puis tour de Brazzaville par points tournants
//! (tours de Mpila, Nabemba, Corniche, mémorial, basilique, stade), retour
//! vers Maya-Maya. Sert aux captures de contrôle (« comment s'affiche le
//! monde ») et, plus tard, aux démonstrations de l'instructeur.
//!
//! Outils associés :
//! - `ACADEMIE_DEMO_CAPTURES=t1,t2,…` (s depuis le début du vol) et
//!   `ACADEMIE_DEMO_DOSSIER=…` : une capture à chaque instant, puis le jeu se ferme ;
//! - `ACADEMIE_DEMO_VUES=0:cockpit,20:ext,…` : vue cockpit ou extérieure selon le temps ;
//! - le journal donne toutes les 2 s : phase, vitesse, hauteur, cap, assiette.

use bevy::prelude::*;

use crate::flight::{FlightInput, Sim};
use crate::pages::AppState;
use crate::world::FIELD_ELEV_M;

/// Points tournants (lat, lon) et leur nom.
const PARCOURS: &[(&str, f64, f64)] = &[
    ("tours jumelles de Mpila", -4.247738, 15.304038),
    ("tour Nabemba", -4.27216, 15.2895),
    ("pont haubané de la Corniche", -4.285433, 15.269197),
    ("mémorial de Brazza", -4.27849, 15.27938),
    ("basilique Sainte-Anne", -4.26837, 15.28453),
    ("stade Massamba-Débat", -4.2734, 15.24872),
    ("retour Maya-Maya", -4.2450, 15.2420),
];

/// Hauteur de croisière (ft au-dessus du terrain).
const HAUTEUR_FT: f32 = 1200.0;

#[derive(Resource, Default)]
struct Demo {
    t: f32,
    point: usize,
    tangage_prec: f32,
    roulis_prec: f32,
    cap_prec: f32,
    journal: f32,
    captures_faites: usize,
}

pub(crate) struct DemoPlugin;

impl Plugin for DemoPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("ACADEMIE_DEMO").is_err() {
            return;
        }
        app.init_resource::<Demo>()
            .add_systems(Update, (piloter.after(crate::input::read_input), captures).run_if(in_state(AppState::Flight)));
    }
}

/// Écart de cap signé (°), de `actuel` vers `cible`.
fn ecart_cap(cible: f32, actuel: f32) -> f32 {
    (cible - actuel + 540.0).rem_euclid(360.0) - 180.0
}

#[allow(clippy::too_many_arguments)]
fn piloter(time: Res<Time>, sim: Res<Sim>, mut input: ResMut<FlightInput>, mut d: ResMut<Demo>) {
    let dt = time.delta_secs();
    if dt <= 0.0 || dt > 0.2 {
        return;
    }
    d.t += dt;
    let st = &sim.0.state;
    let tel = &sim.0.telemetry;
    let kt = tel.airspeed * 1.943_84;
    let hauteur_ft = (st.altitude() - FIELD_ELEV_M) * 3.280_84;
    let (cap, tangage, roulis) = (st.heading_deg(), st.pitch_deg(), st.roll_deg());
    let q = (tangage - d.tangage_prec) / dt;
    let p = (roulis - d.roulis_prec) / dt;
    let r = ecart_cap(cap, d.cap_prec) / dt;
    (d.tangage_prec, d.roulis_prec, d.cap_prec) = (tangage, roulis, cap);

    input.parking = false;
    input.flaps = 0.0;
    let au_sol = tel.on_ground;

    // Cap visé : axe de piste au sol et en montée initiale, puis points tournants.
    let (n, e) = (st.position.x, st.position.y);
    let mut nom = "axe de piste";
    let cap_vise = if au_sol || hauteur_ft < 500.0 {
        let (_, lat) = crate::aerodrome::ned_to_rwy(n, e);
        // Revenir sur l'axe : on vise un peu à gauche si l'on est à droite.
        crate::aerodrome::RWY_HDG_DEG - (lat * 0.6).clamp(-10.0, 10.0)
    } else {
        let i = d.point.min(PARCOURS.len() - 1);
        let (nm, la, lo) = PARCOURS[i];
        nom = nm;
        let (pn, pe) = crate::region::geo_to_local(la, lo);
        let (dn, de) = (pn - n, pe - e);
        if (dn * dn + de * de).sqrt() < 600.0 && d.point + 1 < PARCOURS.len() {
            d.point += 1;
            info!("démo : point « {nm} » passé, cap sur « {} »", PARCOURS[d.point].0);
        }
        de.atan2(dn).to_degrees().rem_euclid(360.0)
    };
    let err_cap = ecart_cap(cap_vise, cap);

    d.journal += dt;
    let journal = d.journal >= if au_sol { 1.0 } else { 2.0 };
    if journal {
        d.journal = 0.0;
        let (along, lat) = crate::aerodrome::ned_to_rwy(n, e);
        info!(
            "démo t={:.0}s : {}{} | {:.0} kt, {:.0} ft sol, cap {:.0}→{:.0}, assiette {:.1}°, inclinaison {:.1}°, piste {:.0}/{:+.1} m",
            d.t, if au_sol { "AU SOL " } else { "" }, nom, kt, hauteur_ft, cap, cap_vise, tangage, roulis, along, lat
        );
    }

    let l = Lecture { kt, hauteur_ft, tangage, roulis, q, p, r, err_cap, t: d.t };
    let c = if au_sol { loi_sol(&l) } else { loi_vol(&l, HAUTEUR_FT) };
    (input.elevator, input.aileron, input.rudder, input.throttle) = (c.0, c.1, c.2, c.3);
}

/// Ce que lit le pilote automatique (unités pilote : kt, ft, °, °/s).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lecture {
    pub(crate) kt: f32,
    pub(crate) hauteur_ft: f32,
    pub(crate) tangage: f32,
    pub(crate) roulis: f32,
    /// Vitesses de tangage, de roulis, de lacet (°/s).
    pub(crate) q: f32,
    pub(crate) p: f32,
    pub(crate) r: f32,
    /// Cap visé − cap (°).
    pub(crate) err_cap: f32,
    /// Temps depuis le début du vol (s).
    pub(crate) t: f32,
}

/// Au sol : gaz progressifs, axe tenu au palonnier (dont l'efficacité croît
/// comme le carré de la vitesse : gain réduit d'autant), rotation à 55 kt.
/// Renvoie (profondeur, ailerons, palonnier, gaz).
pub(crate) fn loi_sol(l: &Lecture) -> (f32, f32, f32, f32) {
    let efficacite = (1.0 + (l.kt / 30.0).powi(2)).recip();
    let palonnier = ((0.09 * l.err_cap - 0.03 * l.r) * efficacite).clamp(-0.6, 0.6);
    let ailerons = (-0.01 * l.roulis - 0.003 * l.p).clamp(-0.2, 0.2);
    let profondeur = if l.kt > 55.0 { (0.05 * (9.0 - l.tangage) - 0.015 * l.q).clamp(-0.4, 0.6) } else { -0.05 };
    (profondeur, ailerons, palonnier, (l.t / 4.0).clamp(0.0, 1.0))
}

/// En vol : assiette pour la montée ou le palier, inclinaison pour le cap,
/// avec amortissement (les gouvernes de ce modèle sont très efficaces).
pub(crate) fn loi_vol(l: &Lecture, hauteur_cible_ft: f32) -> (f32, f32, f32, f32) {
    loi_vol_gains(l, hauteur_cible_ft, GAINS)
}

type Gains = (f32, f32, f32, f32, f32, f32);

fn loi_vol_gains(l: &Lecture, hauteur_cible_ft: f32, g: Gains) -> (f32, f32, f32, f32) {
    let montee = l.hauteur_ft < hauteur_cible_ft - 80.0;
    let mut assiette = if montee { 9.0 } else { (2.5 + 0.006 * (hauteur_cible_ft - l.hauteur_ft)).clamp(-3.0, 8.0) };
    if l.kt < 65.0 {
        assiette = assiette.min(4.0); // jamais lent près du décrochage
    }
    let gaz = if montee { 1.0 } else { (0.62 + 0.01 * (95.0 - l.kt)).clamp(0.45, 0.85) };
    let profondeur = (g.0 * (assiette - l.tangage) - g.1 * l.q + 0.03).clamp(-0.4, 0.4);
    // Inclinaison voulue : proportionnelle à l'écart de cap, freinée par le taux de virage.
    let inclinaison = (g.2 * l.err_cap - g.3 * l.r).clamp(-25.0, 25.0);
    let ailerons = (g.4 * (inclinaison - l.roulis) - g.5 * l.p).clamp(-0.25, 0.25);
    (profondeur, ailerons, 0.0, gaz)
}

/// Gains (profondeur : P, D ; cap : P, D ; ailerons : P, D).
const GAINS: Gains = (0.04, 0.012, 1.2, 0.0, 0.006, 0.003);

/// Captures programmées et vues selon le temps du vol.
fn captures(
    time: Res<Time>,
    mut d: ResMut<Demo>,
    mut input: ResMut<FlightInput>,
    mut commands: Commands,
    mut exit: EventWriter<AppExit>,
) {
    let t = d.t;
    if let Ok(v) = std::env::var("ACADEMIE_DEMO_VUES") {
        let mut vue = None;
        for tok in v.split(',') {
            if let Some((ts, nom)) = tok.split_once(':') {
                if ts.trim().parse::<f32>().is_ok_and(|x| x <= t) {
                    vue = Some(nom.trim().to_string());
                }
            }
        }
        if let Some(vue) = vue {
            input.cockpit_view = vue == "cockpit";
            input.satellite_view = false;
        }
    }
    let Ok(liste) = std::env::var("ACADEMIE_DEMO_CAPTURES") else { return };
    let instants: Vec<f32> = liste.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let dossier = std::env::var("ACADEMIE_DEMO_DOSSIER").unwrap_or_else(|_| ".".into());
    if let Some(&ti) = instants.get(d.captures_faites) {
        if t >= ti {
            use bevy::render::view::screenshot::{save_to_disk, Screenshot};
            let chemin = format!("{dossier}/demo_{:03.0}s.png", ti);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(chemin));
            d.captures_faites += 1;
        }
    } else if instants.last().is_some_and(|&l| t > l + 3.0) {
        exit.send(AppExit::Success);
    }
    let _ = time;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecart_de_cap_par_le_plus_court() {
        assert_eq!(ecart_cap(10.0, 350.0), 20.0);
        assert_eq!(ecart_cap(350.0, 10.0), -20.0);
        assert_eq!(ecart_cap(90.0, 90.0), 0.0);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::flight::{vers_controles, FlightInput};

    /// Simule la loi de vol sur le modèle : cap 090 pendant 40 s, puis 000.
    /// Renvoie (inclinaison max, écart de cap final, inclinaison max des 15 dernières s, hauteur finale ft).
    fn simuler(g: Gains) -> (f32, f32, f32, f32) {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::level_flight(FIELD_ELEV_M + 366.0, 44.0));
        let (mut tp, mut rp, mut cp) = (0.0f32, 0.0f32, 0.0f32);
        let (mut max_incl, mut fin_incl) = (0.0f32, 0.0f32);
        let dt = 1.0 / 60.0;
        let mut err = 0.0;
        for k in 0..(60 * 80) {
            let t = k as f32 * dt;
            let st = &sim.state;
            let (cap, tg, rl) = (st.heading_deg(), st.pitch_deg(), st.roll_deg());
            let vise = if t < 40.0 { 90.0 } else { 0.0 };
            err = ecart_cap(vise, cap);
            let l = Lecture {
                kt: sim.telemetry.airspeed * 1.943_84,
                hauteur_ft: (st.altitude() - FIELD_ELEV_M) * 3.280_84,
                tangage: tg,
                roulis: rl,
                q: (tg - tp) / dt,
                p: (rl - rp) / dt,
                r: ecart_cap(cap, cp) / dt,
                err_cap: err,
                t,
            };
            (tp, rp, cp) = (tg, rl, cap);
            let c = loi_vol_gains(&l, 1200.0, g);
            let input = FlightInput { elevator: c.0, aileron: c.1, rudder: c.2, throttle: c.3, parking: false, ..FlightInput::default() };
            sim.step(dt, vers_controles(&input));
            if k > 30 {
                max_incl = max_incl.max(rl.abs());
            }
            if t > 65.0 {
                fin_incl = fin_incl.max(rl.abs());
            }
        }
        (max_incl, err, fin_incl, (sim.state.altitude() - FIELD_ELEV_M) * 3.280_84)
    }

    #[test]
    #[ignore]
    fn balayage_des_gains() {
        let mut res = Vec::new();
        for kc in [0.5f32, 0.8, 1.2] {
            for dc in [0.0f32, 0.5, 1.0, 2.0] {
                for ka in [0.006f32, 0.012, 0.02] {
                    for da in [0.001f32, 0.003, 0.006] {
                        let g = (0.04, 0.012, kc, dc, ka, da);
                        let (m, e, f, h) = simuler(g);
                        let score = e.abs() + 3.0 * f + (m - 25.0).max(0.0) * 2.0 + (h - 1200.0).abs() / 50.0;
                        res.push((score, g, m, e, f, h));
                    }
                }
            }
        }
        res.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (sc, g, m, e, f, h) in res.iter().take(8) {
            println!("BAL {sc:6.2} gains {g:?} → incl max {m:.1}, écart {e:.1}, incl fin {f:.1}, h {h:.0}");
        }
    }

    #[test]
    fn loi_de_vol_vire_sans_osciller() {
        let (max_incl, err, fin_incl, h) = simuler(GAINS);
        println!("LOI inclinaison max {max_incl:.1}°, écart final {err:.1}°, inclinaison finale {fin_incl:.1}°, hauteur {h:.0} ft");
        assert!(max_incl < 32.0, "inclinaison max {max_incl}");
        assert!(err.abs() < 6.0, "cap non atteint : {err}");
        assert!(fin_incl < 6.0, "oscillation entretenue : {fin_incl}");
        assert!((h - 1200.0).abs() < 200.0, "hauteur {h}");
    }
}
