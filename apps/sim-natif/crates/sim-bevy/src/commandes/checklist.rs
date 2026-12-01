//! Check-list du C172S jouable dans le cockpit (F1) : avant mise en route,
//! mise en route (moteur à injection : amorçage à la pompe électrique) et
//! avant décollage (point fixe). Rédigée par nous d'après l'ordre des
//! check-listes publiques du C172S ; aucun texte de manuel recopié.
//!
//! Chaque item « à faire » a sa commande dans le cockpit et se coche tout seul
//! quand l'état réel de l'avion le satisfait (simulation, commandes, cabine) ;
//! les items « à voir » (hélice dégagée, instruments…) s'annoncent avec Entrée.
//! Maj+Entrée revient d'un item. On suit l'ordre : seul l'item courant se coche.

use bevy::prelude::*;

use super::EtatCabine;
use crate::flight::{FlightInput, Sim};
use crate::pages::{AppState, UiFonts};
use fdm::{FuelSelector, Magnetos};

pub(crate) struct ChecklistPlugin;

impl Plugin for ChecklistPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Checklist::depuis_env())
            .add_systems(OnEnter(AppState::Flight), spawn_ui)
            .add_systems(Update, (clavier, suivre, maj_ui).chain().run_if(in_state(AppState::Flight)));
    }
}

/// Ce que l'item demande de constater.
#[derive(Clone, Copy)]
enum Verif {
    /// Coché quand l'état de l'avion le satisfait.
    Etat(fn(&Ctx) -> bool),
    /// À voir / annoncer : Entrée.
    Annonce,
}

pub(crate) struct Item {
    section: &'static str,
    /// « Quoi … réponse » comme sur la carte papier.
    quoi: &'static str,
    reponse: &'static str,
    /// Où est la commande (aide).
    ou: &'static str,
    verif: Verif,
}

/// Ce qui a été fait au fil de la check-list (séquences qu'un simple état ne dit pas).
#[derive(Default, Clone, Debug)]
pub(crate) struct Memo {
    /// Secondes de pompe ON + mixture riche + bus alimenté (amorçage).
    pub(crate) amorce_s: f32,
    /// Butées des commandes atteintes au sol : cabrer, piquer, gauche, droite, palonnier G/D.
    pub(crate) debattements: [bool; 6],
    /// Essai magnétos : passé par L puis R au régime du point fixe.
    pub(crate) essai_l: bool,
    pub(crate) essai_r: bool,
    /// Le régime du point fixe a été atteint.
    pub(crate) point_fixe: bool,
}

/// Contexte de vérification.
pub(crate) struct Ctx<'a> {
    sim: &'a fdm::Simulation,
    input: &'a FlightInput,
    cab: &'a EtatCabine,
    memo: &'a Memo,
    rpm: f32,
}

fn tourne(c: &Ctx) -> bool {
    c.sim.engine_running
}

/// La check-list du C172S, dans l'ordre.
pub(crate) const ITEMS: &[Item] = &[
    // ---------------- AVANT MISE EN ROUTE ----------------
    Item { section: "AVANT MISE EN ROUTE", quoi: "Visite prévol", reponse: "FAITE", ou: "tour de l'avion", verif: Verif::Annonce },
    Item { section: "AVANT MISE EN ROUTE", quoi: "Verrou de commandes", reponse: "RETIRÉ", ou: "goupille à drapeau rouge, colonne du manche gauche", verif: Verif::Etat(|c| !c.cab.blocage) },
    Item { section: "AVANT MISE EN ROUTE", quoi: "Portes", reponse: "FERMÉES, VERROUILLÉES", ou: "poignées des deux portes", verif: Verif::Etat(|c| c.cab.portes == [true; 2]) },
    Item { section: "AVANT MISE EN ROUTE", quoi: "Sièges, ceintures", reponse: "RÉGLÉS, BOUCLÉES", ou: "boucles entre les sièges", verif: Verif::Etat(|c| c.cab.ceintures == [true; 2]) },
    Item { section: "AVANT MISE EN ROUTE", quoi: "Frein de parking", reponse: "SERRÉ", ou: "poignée en T sous le tableau, à gauche", verif: Verif::Etat(|c| c.input.parking) },
    Item { section: "AVANT MISE EN ROUTE", quoi: "Disjoncteurs", reponse: "ENFONCÉS", ou: "rangées sous les instruments", verif: Verif::Annonce },
    Item {
        section: "AVANT MISE EN ROUTE",
        quoi: "Équipements électriques",
        reponse: "OFF",
        ou: "bascules FUEL PUMP, LAND, TAXI, PITOT HEAT",
        verif: Verif::Etat(|c| !c.sim.fuel_pump && !c.input.phares && !c.input.feux.roulage && !c.input.feux.pitot),
    },
    Item { section: "AVANT MISE EN ROUTE", quoi: "Master avionique", reponse: "OFF", ou: "bascule AVIONICS BUS1/BUS2", verif: Verif::Etat(|c| !c.sim.avionics_on) },
    Item { section: "AVANT MISE EN ROUTE", quoi: "Sélecteur carburant", reponse: "BOTH", ou: "au plancher, entre les sièges", verif: Verif::Etat(|c| c.sim.fuel_selector == FuelSelector::Both) },
    Item { section: "AVANT MISE EN ROUTE", quoi: "Robinet coupe-carburant", reponse: "OUVERT (enfoncé)", ou: "bouton rouge au pied du piédestal", verif: Verif::Etat(|c| !c.sim.fuel_shutoff) },
    // ---------------- MISE EN ROUTE ----------------
    Item { section: "MISE EN ROUTE", quoi: "Gaz", reponse: "OUVERTS DE 6 mm", ou: "bouton noir ; ~10 %", verif: Verif::Etat(|c| (0.04..=0.2).contains(&c.input.throttle)) },
    Item { section: "MISE EN ROUTE", quoi: "Mixture", reponse: "ÉTOUFFOIR", ou: "bouton rouge, tiré", verif: Verif::Etat(|c| c.sim.mixture <= fdm::MIXTURE_CUTOFF) },
    Item { section: "MISE EN ROUTE", quoi: "Hélice", reponse: "DÉGAGÉE", ou: "regarder dehors, annoncer « hélice ! »", verif: Verif::Annonce },
    Item { section: "MISE EN ROUTE", quoi: "Master ALT / BAT", reponse: "ON", ou: "double bascule rouge", verif: Verif::Etat(|c| c.sim.master_on && c.sim.master_alt) },
    Item { section: "MISE EN ROUTE", quoi: "Feu anticollision", reponse: "ON", ou: "bascule BCN", verif: Verif::Etat(|c| c.input.feux.balise) },
    Item { section: "MISE EN ROUTE", quoi: "Pompe carburant", reponse: "ON", ou: "bascule FUEL PUMP", verif: Verif::Etat(|c| c.sim.fuel_pump) },
    Item {
        section: "MISE EN ROUTE",
        quoi: "Mixture plein riche 3 à 5 s",
        reponse: "AMORÇAGE",
        ou: "pompe ON, pousser la mixture",
        verif: Verif::Etat(|c| c.memo.amorce_s >= 3.0),
    },
    Item { section: "MISE EN ROUTE", quoi: "Mixture", reponse: "ÉTOUFFOIR", ou: "tirer le bouton rouge", verif: Verif::Etat(|c| c.sim.mixture <= fdm::MIXTURE_CUTOFF) },
    Item { section: "MISE EN ROUTE", quoi: "Pompe carburant", reponse: "OFF", ou: "bascule FUEL PUMP", verif: Verif::Etat(|c| !c.sim.fuel_pump) },
    Item {
        section: "MISE EN ROUTE",
        quoi: "Clé de magnétos",
        reponse: "START, puis mixture RICHE",
        ou: "tenir la clé sur START ; mixture poussée dès que le moteur part",
        verif: Verif::Etat(|c| tourne(c) && c.sim.magnetos == Magnetos::Both && c.sim.mixture > 0.9),
    },
    Item { section: "MISE EN ROUTE", quoi: "Pression d'huile", reponse: "DANS LE VERT (30 s)", ou: "jauge OIL PRESS", verif: Verif::Annonce },
    Item { section: "MISE EN ROUTE", quoi: "Charge (alternateur)", reponse: "VÉRIFIÉE", ou: "voyant / ampèremètre", verif: Verif::Etat(|c| c.sim.telemetry.alternator_on) },
    Item { section: "MISE EN ROUTE", quoi: "Feux de navigation", reponse: "SELON BESOIN", ou: "bascule NAV", verif: Verif::Annonce },
    Item { section: "MISE EN ROUTE", quoi: "Master avionique", reponse: "ON", ou: "bascule AVIONICS", verif: Verif::Etat(|c| c.sim.avionics_on) },
    Item { section: "MISE EN ROUTE", quoi: "Radios, transpondeur", reponse: "RÉGLÉS", ou: "pile radio", verif: Verif::Annonce },
    Item { section: "MISE EN ROUTE", quoi: "Volets", reponse: "RENTRÉS", ou: "levier FLAPS sur 0°", verif: Verif::Etat(|c| c.input.flaps < 0.05) },
    // ---------------- AVANT DÉCOLLAGE ----------------
    Item { section: "AVANT DÉCOLLAGE", quoi: "Frein de parking", reponse: "SERRÉ", ou: "poignée en T", verif: Verif::Etat(|c| c.input.parking) },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Portes et ceintures", reponse: "VÉRIFIÉES", ou: "", verif: Verif::Etat(|c| c.cab.portes == [true; 2] && c.cab.ceintures == [true; 2]) },
    Item {
        section: "AVANT DÉCOLLAGE",
        quoi: "Commandes de vol",
        reponse: "LIBRES, DANS LE BON SENS",
        ou: "manche aux 4 butées, palonnier à gauche et à droite",
        verif: Verif::Etat(|c| c.memo.debattements.iter().all(|b| *b)),
    },
    Item {
        section: "AVANT DÉCOLLAGE",
        quoi: "Instruments, calage altimétrique",
        reponse: "RÉGLÉS (QNH)",
        ou: "bouton de l'altimètre",
        verif: Verif::Etat(|c| (c.sim.qnh_set() - c.sim.qnh_actual()).abs() < 1.0),
    },
    Item {
        section: "AVANT DÉCOLLAGE",
        quoi: "Carburant",
        reponse: "BOTH, QUANTITÉ VÉRIFIÉE",
        ou: "sélecteur et jauges",
        verif: Verif::Etat(|c| c.sim.fuel_selector == FuelSelector::Both && c.sim.fuel_l > 20.0),
    },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Mixture", reponse: "PLEIN RICHE", ou: "bouton rouge enfoncé", verif: Verif::Etat(|c| c.sim.mixture > 0.9) },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Compensateur", reponse: "DÉCOLLAGE", ou: "index de trim sur TAKE OFF", verif: Verif::Etat(|c| c.sim.trim().abs() < 0.1) },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Gaz", reponse: "1 800 tr/min", ou: "compte-tours", verif: Verif::Etat(|c| tourne(c) && (1650.0..=1950.0).contains(&c.rpm)) },
    Item {
        section: "AVANT DÉCOLLAGE",
        quoi: "Magnétos",
        reponse: "ESSAI L, R, puis BOTH",
        ou: "clé : chute ≤ 150 tr/min, écart ≤ 50",
        verif: Verif::Etat(|c| c.memo.essai_l && c.memo.essai_r && c.sim.magnetos == Magnetos::Both && tourne(c)),
    },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Dépression, huile, charge", reponse: "DANS LE VERT", ou: "jauges", verif: Verif::Annonce },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Ralenti", reponse: "VÉRIFIÉ", ou: "gaz réduits à fond", verif: Verif::Etat(|c| tourne(c) && c.input.throttle < 0.03) },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Gaz", reponse: "1 000 tr/min", ou: "compte-tours", verif: Verif::Etat(|c| tourne(c) && (850.0..=1250.0).contains(&c.rpm)) },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Frein de friction des gaz", reponse: "RÉGLÉ", ou: "écrou cannelé de la manette", verif: Verif::Annonce },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Feux à éclats, phare", reponse: "ON", ou: "bascules STROBE, LAND", verif: Verif::Etat(|c| c.input.feux.strobe && c.input.phares) },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Réchauffage Pitot", reponse: "SELON BESOIN", ou: "bascule PITOT HEAT", verif: Verif::Annonce },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Volets", reponse: "0 à 10°", ou: "levier FLAPS", verif: Verif::Etat(|c| c.input.flaps < 0.4) },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Briefing départ", reponse: "FAIT", ou: "panne au décollage : réduire, freiner…", verif: Verif::Annonce },
    Item { section: "AVANT DÉCOLLAGE", quoi: "Frein de parking", reponse: "DESSERRÉ", ou: "poignée en T repoussée", verif: Verif::Etat(|c| !c.input.parking) },
];

#[derive(Resource)]
pub(crate) struct Checklist {
    pub(crate) visible: bool,
    /// Item courant (= nombre d'items faits).
    pub(crate) courant: usize,
    pub(crate) memo: Memo,
    /// Version affichée (évite de reconstruire l'interface à chaque image).
    rendu: Option<(bool, usize)>,
}

impl Checklist {
    fn depuis_env() -> Self {
        // `ACADEMIE_CHECKLIST=n` : check-list affichée, à l'item n (captures).
        let n = std::env::var("ACADEMIE_CHECKLIST").ok().and_then(|v| v.parse::<usize>().ok());
        Self { visible: n.is_some(), courant: n.unwrap_or(0).min(ITEMS.len()), memo: Memo::default(), rendu: None }
    }
}

/// F1 : afficher / masquer ; Entrée : annoncer l'item « à voir » ; Maj+Entrée : revenir.
fn clavier(keys: Res<ButtonInput<KeyCode>>, mut cl: ResMut<Checklist>) {
    if keys.just_pressed(KeyCode::F1) {
        cl.visible = !cl.visible;
    }
    if !cl.visible {
        return;
    }
    let maj = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        if maj {
            cl.courant = cl.courant.saturating_sub(1);
        } else if let Some(Item { verif: Verif::Annonce, .. }) = ITEMS.get(cl.courant) {
            cl.courant += 1;
        }
    }
}

/// Mémorise les séquences (amorçage, débattements, essai magnétos) et coche
/// l'item courant quand l'avion le satisfait.
fn suivre(time: Res<Time>, sim: Res<Sim>, input: Res<FlightInput>, cab: Res<EtatCabine>, mut cl: ResMut<Checklist>) {
    let s = &sim.0;
    let dt = time.delta_secs().min(0.1);
    let kt = s.telemetry.airspeed * 1.943_84;
    let rpm = crate::instruments::engine_rpm(crate::flight::puissance_moteur(s), input.throttle, kt, s.telemetry.on_ground);
    let m = &mut cl.memo;
    // Amorçage : pompe ON, bus alimenté, mixture riche, carburant ouvert.
    if s.fuel_pump && s.electrical_on() && s.mixture > 0.5 && !s.fuel_shutoff && s.engine_fed() {
        m.amorce_s += dt;
    }
    if s.telemetry.on_ground {
        for (k, ok) in [input.elevator > 0.9, input.elevator < -0.9, input.aileron < -0.9, input.aileron > 0.9, input.rudder < -0.9, input.rudder > 0.9]
            .into_iter()
            .enumerate()
        {
            m.debattements[k] |= ok;
        }
    }
    if s.engine_running && (1650.0..=1950.0).contains(&rpm) {
        m.point_fixe = true;
    }
    if m.point_fixe && s.engine_running {
        m.essai_l |= s.magnetos == Magnetos::Left;
        m.essai_r |= s.magnetos == Magnetos::Right;
    }
    let Some(item) = ITEMS.get(cl.courant) else { return };
    if let Verif::Etat(f) = item.verif {
        let ctx = Ctx { sim: s, input: &input, cab: &cab, memo: &cl.memo, rpm };
        if f(&ctx) {
            cl.courant += 1;
        }
    }
}

#[derive(Component)]
struct ChecklistUi;

fn spawn_ui(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(90.0),
            right: Val::Px(16.0),
            width: Val::Px(470.0),
            padding: UiRect::all(Val::Px(12.0)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(3.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.97, 0.95, 0.86, 0.93)),
        BorderRadius::all(Val::Px(6.0)),
        Visibility::Hidden,
        StateScoped(AppState::Flight),
        ChecklistUi,
    ));
}

/// Carte cartonnée : section courante, items faits (cochés), item courant en
/// surbrillance avec l'emplacement de la commande, items suivants.
fn maj_ui(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    mut cl: ResMut<Checklist>,
    mut q: Query<(Entity, &mut Visibility), With<ChecklistUi>>,
) {
    let Ok((e, mut vis)) = q.get_single_mut() else { return };
    let montrer = cl.visible;
    vis.set_if_neq(if montrer { Visibility::Inherited } else { Visibility::Hidden });
    if !montrer || cl.rendu == Some((montrer, cl.courant)) {
        return;
    }
    cl.rendu = Some((montrer, cl.courant));
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    let encre = Color::srgb(0.10, 0.10, 0.12);
    let gris = Color::srgb(0.45, 0.45, 0.45);
    let vert = Color::srgb(0.10, 0.45, 0.18);
    commands.entity(e).despawn_descendants().with_children(|c| {
        let courant = cl.courant;
        let section = ITEMS.get(courant).map(|i| i.section).unwrap_or("CHECK-LIST TERMINÉE");
        c.spawn((Text::new(format!("C172S — {section}")), police(18.0), TextColor(Color::srgb(0.55, 0.05, 0.04))));
        // Fenêtre : 3 items faits avant, puis l'item courant et les suivants de la section.
        let debut = ITEMS.iter().position(|i| i.section == section).unwrap_or(ITEMS.len());
        let fin = ITEMS.iter().rposition(|i| i.section == section).map(|k| k + 1).unwrap_or(ITEMS.len());
        let de = courant.saturating_sub(3).max(debut);
        for (k, it) in ITEMS.iter().enumerate().take(fin.min(de + 14)).skip(de) {
            let (marque, coul) = if k < courant {
                ("✓", vert)
            } else if k == courant {
                ("▶", encre)
            } else {
                ("  ", gris)
            };
            let points = ".".repeat(46usize.saturating_sub(it.quoi.chars().count() + it.reponse.chars().count()).max(2));
            c.spawn((Text::new(format!("{marque} {} {points} {}", it.quoi, it.reponse)), police(if k == courant { 16.0 } else { 14.5 }), TextColor(coul)));
            if k == courant {
                let aide = match it.verif {
                    Verif::Annonce => format!("   {} — Entrée pour annoncer", it.ou),
                    Verif::Etat(_) => format!("   {}", it.ou),
                };
                if !aide.trim().is_empty() {
                    c.spawn((Text::new(aide), police(13.0), TextColor(Color::srgb(0.25, 0.30, 0.55))));
                }
            }
        }
        c.spawn((
            Text::new(format!("{} / {} — F1 masquer · Entrée annoncer · Maj+Entrée revenir", courant.min(ITEMS.len()), ITEMS.len())),
            police(12.0),
            TextColor(gris),
        ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_ok(sim: &fdm::Simulation, input: &FlightInput, cab: &EtatCabine, memo: &Memo, rpm: f32, k: usize) -> bool {
        match ITEMS[k].verif {
            Verif::Etat(f) => f(&Ctx { sim, input, cab, memo, rpm }),
            Verif::Annonce => true,
        }
    }

    /// Joue toute la check-list sur la simulation, commande par commande,
    /// comme le ferait le pilote dans le cockpit.
    #[test]
    fn check_list_complete_jouable() {
        use super::super::{actionner, Commande, Cote};
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        sim.cold_and_dark();
        let mut input = FlightInput { feux: crate::flight::Feux::eteints(), phares: false, parking: false, ..FlightInput::default() };
        let mut cab = EtatCabine::garee();
        let mut memo = Memo::default();
        let mut k = 0;
        let pas = |sim: &mut fdm::Simulation, input: &FlightInput, s: f32| {
            for _ in 0..(s * 60.0) as usize {
                sim.step(1.0 / 60.0, crate::flight::vers_controles(input));
            }
        };
        let rpm = |sim: &fdm::Simulation, input: &FlightInput| {
            crate::instruments::engine_rpm(crate::flight::puissance_moteur(sim), input.throttle, sim.telemetry.airspeed * 1.943_84, sim.telemetry.on_ground)
        };
        // Avance tant que les items courants sont satisfaits (ou à annoncer).
        let avancer = |k: &mut usize, sim: &fdm::Simulation, input: &FlightInput, cab: &EtatCabine, memo: &Memo| {
            let r = rpm(sim, input);
            while *k < ITEMS.len() && ctx_ok(sim, input, cab, memo, r, *k) {
                *k += 1;
            }
        };
        let a = |c: Commande, sim: &mut fdm::Simulation, input: &mut FlightInput, cab: &mut EtatCabine| actionner(c, false, sim, input, cab);
        // Avant mise en route.
        a(Commande::Blocage, &mut sim, &mut input, &mut cab);
        a(Commande::Porte(Cote::G), &mut sim, &mut input, &mut cab);
        a(Commande::Porte(Cote::D), &mut sim, &mut input, &mut cab);
        a(Commande::Ceinture(Cote::G), &mut sim, &mut input, &mut cab);
        a(Commande::Ceinture(Cote::D), &mut sim, &mut input, &mut cab);
        a(Commande::FreinParking, &mut sim, &mut input, &mut cab);
        avancer(&mut k, &sim, &input, &cab, &memo);
        assert_eq!(ITEMS[k].section, "MISE EN ROUTE", "avant mise en route : bloqué à « {} »", ITEMS[k].quoi);
        // Mise en route : gaz 6 mm, mixture étouffoir (déjà), master, balise, pompe.
        a(Commande::Gaz, &mut sim, &mut input, &mut cab);
        a(Commande::Bat, &mut sim, &mut input, &mut cab);
        a(Commande::Alt, &mut sim, &mut input, &mut cab);
        a(Commande::Balise, &mut sim, &mut input, &mut cab);
        a(Commande::Pompe, &mut sim, &mut input, &mut cab);
        avancer(&mut k, &sim, &input, &cab, &memo);
        assert_eq!(ITEMS[k].quoi, "Mixture plein riche 3 à 5 s");
        // Amorçage : mixture riche 4 s, pompe ON.
        a(Commande::Mixture, &mut sim, &mut input, &mut cab);
        memo.amorce_s += 4.0;
        pas(&mut sim, &input, 4.0);
        avancer(&mut k, &sim, &input, &cab, &memo);
        a(Commande::Mixture, &mut sim, &mut input, &mut cab);
        a(Commande::Pompe, &mut sim, &mut input, &mut cab);
        avancer(&mut k, &sim, &input, &cab, &memo);
        assert_eq!(ITEMS[k].quoi, "Clé de magnétos");
        // Démarreur, mixture poussée, clé relâchée sur BOTH.
        sim.magnetos = Magnetos::Start;
        sim.set_mixture(1.0);
        pas(&mut sim, &input, 2.5);
        sim.magnetos = Magnetos::Both;
        pas(&mut sim, &input, 1.0);
        assert!(sim.engine_running, "le moteur doit tourner");
        avancer(&mut k, &sim, &input, &cab, &memo);
        a(Commande::Avionique, &mut sim, &mut input, &mut cab);
        avancer(&mut k, &sim, &input, &cab, &memo);
        assert_eq!(ITEMS[k].section, "AVANT DÉCOLLAGE", "mise en route : bloqué à « {} »", ITEMS[k].quoi);
        // Avant décollage : débattements, QNH, point fixe, essai magnétos…
        memo.debattements = [true; 6];
        let q = sim.qnh_actual();
        sim.set_qnh(q);
        avancer(&mut k, &sim, &input, &cab, &memo);
        assert_eq!(ITEMS[k].quoi, "Gaz", "bloqué à « {} »", ITEMS[k].quoi);
        // Gaz au régime du point fixe (cherché comme le pilote, au compte-tours).
        input.throttle = 0.0;
        while rpm(&sim, &input) < 1800.0 && input.throttle < 1.0 {
            input.throttle += 0.01;
        }
        pas(&mut sim, &input, 1.0);
        memo.point_fixe = true;
        avancer(&mut k, &sim, &input, &cab, &memo);
        for m in [Magnetos::Left, Magnetos::Both, Magnetos::Right, Magnetos::Both] {
            sim.magnetos = m;
            pas(&mut sim, &input, 1.0);
            assert!(sim.engine_running, "essai magnéto {m:?}");
        }
        memo.essai_l = true;
        memo.essai_r = true;
        avancer(&mut k, &sim, &input, &cab, &memo);
        input.throttle = 0.0;
        pas(&mut sim, &input, 1.0);
        avancer(&mut k, &sim, &input, &cab, &memo);
        while rpm(&sim, &input) < 1000.0 {
            input.throttle += 0.01;
        }
        avancer(&mut k, &sim, &input, &cab, &memo);
        a(Commande::Strobe, &mut sim, &mut input, &mut cab);
        a(Commande::Phare, &mut sim, &mut input, &mut cab);
        avancer(&mut k, &sim, &input, &cab, &memo);
        a(Commande::FreinParking, &mut sim, &mut input, &mut cab);
        avancer(&mut k, &sim, &input, &cab, &memo);
        assert_eq!(k, ITEMS.len(), "check-list bloquée à « {} »", ITEMS.get(k).map(|i| i.quoi).unwrap_or("?"));
    }

    #[test]
    fn chaque_item_a_sa_commande() {
        for it in ITEMS {
            assert!(!it.quoi.is_empty() && !it.reponse.is_empty());
            if let Verif::Etat(_) = it.verif {
                assert!(!it.ou.is_empty() || it.quoi.contains("ceintures"), "item sans commande : {}", it.quoi);
            }
        }
    }
}
